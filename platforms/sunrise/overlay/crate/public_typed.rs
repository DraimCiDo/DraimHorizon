use crate::{outgoing, public_chat, public_chat_view, public_claims, public_claims_memory, public_outgoing, public_teleport, public_trust, runtime, typed_commands};
use mod_api::{ClientHost, ScreenView};
use std::sync::atomic::{AtomicBool, Ordering};

static CLOSE: AtomicBool = AtomicBool::new(false);

pub fn key(host: &mut dyn ClientHost, screen: &ScreenView<'_>, key: &str, repeat: bool) -> bool {
    if screen.id != "chat" || repeat || !typed_commands::ENTER_KEYS.contains(&key) {
        return false;
    }
    if !host.on(runtime::ID) {
        typed_commands::clear();
        return false;
    }
    let smp = public_chat::on_horizon(&*host);
    let team = public_chat_view::team_selected(&*host);
    let Some(line) = typed_commands::submitted(team) else {
        return team;
    };
    let queued = if let Some(command) = line.strip_prefix('/') {
        crate::public_commerce_preview::submitted(&*host, command);
        public_teleport::typed(command);
        public_trust::manual(command);
        public_claims::typed(command);
        public_claims_memory::typed(&*host, command);
        crate::public_claim_observations::typed(&*host, command);
        if let Some(body) = smp.then(|| outgoing::team_body(&line)).flatten() {
            public_outgoing::command_text(host, outgoing::TEAM_CHAT, body, false)
        } else {
            outgoing::whisper(&line).is_some_and(|(prefix, body)| {
                outgoing::bind_reply(prefix, None).as_deref() == Some(prefix)
                    && public_outgoing::command_text(host, prefix, body, false)
            })
        }
    } else if team {
        if !smp {
            return true;
        }
        public_outgoing::command_text(host, outgoing::TEAM_CHAT, &line, true)
    } else {
        false
    };
    if !queued {
        return false;
    }
    let _ = host.open_chat("");
    CLOSE.store(true, Ordering::Relaxed);
    true
}

pub fn tick(host: &mut dyn ClientHost) {
    if CLOSE.swap(false, Ordering::Relaxed)
        && host.observed_screen_id().is_some_and(|screen| screen.id == "chat")
    {
        host.close_screen();
    }
}

pub fn reset() {
    CLOSE.store(false, Ordering::Relaxed);
    typed_commands::clear();
    crate::public_commerce_preview::reset();
}
