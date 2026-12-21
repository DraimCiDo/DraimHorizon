use crate::{
    frame_bridge::{self, Scope},
    public_chat, public_claim_observations,
};
use mod_api::ClientHost;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

static CHAT: Mutex<Option<(Scope, u64)>> = Mutex::new(None);
static BAR: Mutex<Option<(Scope, Instant)>> = Mutex::new(None);

pub fn fresh(scope: Option<&Scope>, count: u64) -> usize {
    let mut last = CHAT.lock().unwrap_or_else(|e| e.into_inner());
    let previous = last.take();
    if crate::TEST_PREVIEW {
        return 0;
    }
    let Some(owner) = scope else { return 0 };
    *last = Some((owner.clone(), count));
    previous
        .filter(|(s, _)| s == owner)
        .map_or(0, |(_, n)| count.saturating_sub(n).min(16) as usize)
}

fn validation(value: &serde_json::Value, depth: u8, budget: &mut usize) -> bool {
    if depth > 8 || *budget == 0 {
        return false;
    }
    *budget -= 1;
    if value["translate"] == "chat.validation_error"
        && value["italic"] == true
        && value["color"] == "red"
    {
        return true;
    }
    ["with", "extra"].iter().any(|key| {
        value[*key]
            .as_array()
            .is_some_and(|a| a.iter().take(16).any(|v| validation(v, depth + 1, budget)))
    })
}

pub fn capture(component: &str, text: &str) {
    if text.len() <= 2048
        && component.len() <= 65536
        && component.contains("chat.validation_error")
        && let Ok(value) = serde_json::from_str(component)
        && validation(&value, 0, &mut 64)
    {
        let l = public_chat::state(|s| s.settings.language);
        public_chat::local(&format!(
            "[{}] {text}",
            l.text("Проверка чата", "Chat validation")
        ));
    }
}

pub(crate) fn packet(host: &dyn ClientHost, kind: &str) {
    if !crate::TEST_PREVIEW && kind == "minecraft:set_action_bar_text" {
        *BAR.lock().unwrap_or_else(|e| e.into_inner()) =
            frame_bridge::scope(host).map(|s| (s, Instant::now()));
    }
}

pub fn pending(scope: Option<&Scope>) -> bool {
    BAR.lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .is_some_and(|(s, at)| Some(&s) == scope && at.elapsed() < Duration::from_millis(500))
}

pub fn overlay(host: &dyn ClientHost, text: &str) {
    public_claim_observations::action_bar(host, text);
}

#[test]
fn validation_requires_the_decorated_error_and_ignores_plain_chat() {
    let mut text = serde_json::json!({"translate":"chat.type.text","with":["Alex",{"translate":"chat.validation_error","color":"red","italic":true}]});
    assert!(validation(&text, 0, &mut 64));
    text["with"][1]["italic"] = false.into();
    assert!(!validation(&text, 0, &mut 64));
    assert!(!validation(
        &serde_json::json!({"text":"chat.validation_error"}),
        0,
        &mut 64
    ));
}
