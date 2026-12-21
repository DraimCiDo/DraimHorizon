//! Chat on the public Sunrise path: the server's lines enter the same feed the native adapter keeps,
//! through `client_chat_received`, so "global chat off", tabs, `/r` and the local history behave as
//! they do on Horizon, and lines are translated in the background for the cards as on Horizon.
use crate::{
    chat_archive as archive, chat_feed as model, chat_preferences as options, chat_priority,
    language::Language,
    outgoing::TranslationTargets,
    relay_transport::translation::{Translator, valid_deepl_key},
    translation_plan as plan,
    translation_text::TargetLanguage,
};
use mod_api::{
    ClientChatReceivedEvent, ClientHost, CommandArgumentValue, CommandInvocation, Text,
    text::TextContent,
};
use serde_json::{Map, Value, json};
use std::{
    ops::ControlFlow,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// The mod's `sunrise-mod.toml` id.
const ID: &str = "draimhorizon";
/// How often the history is saved while a session runs.
const SAVE_EVERY: Duration = Duration::from_secs(2);
/// A failed translation is offered again after this long.
pub const TRANSLATION_RETRY_MS: u64 = 15_000;
/// Translation keys of a whispered player message, which the feed reads by component.
const WHISPER_KEYS: [&str; 2] = [
    "commands.message.display.incoming",
    "commands.message.display.outgoing",
];

#[derive(Clone)]
pub struct Settings {
    pub language: Language,
    pub preferences: options::Preferences,
    pub priority: chat_priority::Preferences,
    /// The card chat replaces the vanilla chat; off leaves vanilla's.
    pub modern: bool,
    pub translate: bool,
    pub translation: TranslationTargets,
    pub appearance: crate::ui_style::Preferences,
    pub outgoing_enabled: bool,
    /// The player's own DeepL key, kept local; never shown or logged.
    deepl_key: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            preferences: options::Preferences::default(),
            priority: chat_priority::Preferences::default(),
            modern: true,
            translate: true,
            translation: TranslationTargets::load(None, None, Language::default()),
            appearance: crate::ui_style::Preferences::default(),
            outgoing_enabled: true,
            deepl_key: None,
        }
    }
}

impl Settings {
    /// The saved values, one file a key as the native adapter writes them. A missing or broken
    /// file keeps that value's default, as there.
    fn read(read: impl Fn(&str) -> Option<String>) -> Self {
        let language = Language::from_code(read("language").as_deref().unwrap_or_default());
        // As on Horizon: the saved targets, else the legacy per-direction codes migrated from the
        // interface language. The migrated value is not written back here; the menu saves it.
        let translation = read("translation_preferences")
            .and_then(|raw| TranslationTargets::decode(&raw).ok())
            .unwrap_or_else(|| {
                TranslationTargets::load(
                    read("chat_incoming_language").as_deref(),
                    read("chat_outgoing_language").as_deref(),
                    language,
                )
            });
        Self {
            language,
            translation,
            appearance: read("appearance")
                .and_then(|raw| crate::ui_style::Preferences::decode(&raw).ok())
                .unwrap_or_default(),
            outgoing_enabled: read("chat_outgoing_en").as_deref() != Some("false"),
            deepl_key: read("deepl_api_key").filter(|key| valid_deepl_key(key)),
            preferences: read("chat_preferences")
                .and_then(|raw| options::Preferences::decode(&raw).ok())
                .unwrap_or_default(),
            priority: read("chat_priority")
                .and_then(|raw| chat_priority::Preferences::decode(&raw).ok())
                .unwrap_or_default(),
            modern: read("chat_modern").as_deref() != Some("false"),
            translate: read("chat_translate").as_deref() != Some("false"),
        }
    }
}

pub struct State {
    pub feed: model::Feed,
    translator: Option<Translator>,
    translation_language: TargetLanguage,
    /// Bumped with every new translator so a stale gate never survives a policy change.
    translator_generation: u64,
    pub plan: plan::Plan,
    pub tabs: model::Tabs,
    pub settings: Settings,
    pub started: Instant,
    loaded: bool,
    /// Lower-case names of pinned friends, refreshed on capture.
    pub friends: Vec<String>,
    archive: Option<archive::Worker>,
    archive_scope: Option<String>,
    archive_generation: u64,
    archive_loading: bool,
    archive_snapshot: Option<Value>,
    archive_saved: Instant,
}

impl Default for State {
    fn default() -> Self {
        Self {
            feed: model::Feed::default(),
            translator: None,
            translation_language: TargetLanguage::default(),
            translator_generation: 0,
            plan: plan::Plan::default(),
            tabs: model::Tabs::default(),
            settings: Settings::default(),
            started: Instant::now(),
            loaded: false,
            friends: Vec::new(),
            archive: None,
            archive_scope: None,
            archive_generation: 0,
            archive_loading: false,
            archive_snapshot: None,
            archive_saved: Instant::now(),
        }
    }
}

impl State {
    fn important(&self, name: &str) -> bool {
        let friend = self.friends.iter().any(|f| f.eq_ignore_ascii_case(name));
        self.settings.priority.rule(name, friend).is_some()
    }

    fn shows(&self, entry: &model::Entry) -> bool {
        let important = entry.kind.is_chat() && self.important(&entry.name);
        !model::hidden_by_global_off(self.settings.preferences, entry.kind, important)
            && self.tabs.selected.shows_with_friends(entry, important)
    }

    /// Lines the card list shows: chat, system lines, and inline events.
    pub fn main_entry(&self, entry: &model::Entry) -> bool {
        let p = self.settings.preferences;
        entry.kind.is_chat()
            || entry.kind.is_system()
            || (p.notifications == options::NotificationStyle::Inline
                && match entry.kind {
                    model::Kind::Presence => p.presence,
                    model::Kind::Death => p.deaths,
                    _ => false,
                })
    }

    #[cfg(test)]
    fn capture(&mut self, line: &str, component: Option<(&Value, bool)>, show_players: bool) {
        self.record(line, component, None, false, show_players);
    }

    /// Record one line, keeping the reader's place while they scroll history.
    fn record(
        &mut self,
        line: &str,
        component: Option<(&Value, bool)>,
        staff: Option<model::StaffLine>,
        local: bool,
        show_players: bool,
    ) {
        let now = self.started.elapsed().as_millis() as u64;
        let preferences = self.settings.preferences;
        let anchor = (self.feed.scroll > 0)
            .then(|| {
                self.feed
                    .entries
                    .iter()
                    .rev()
                    .filter(|e| self.main_entry(e) && self.shows(e))
                    .nth(self.feed.scroll)
                    .map(|e| e.id)
            })
            .flatten();
        let added = match (component, staff) {
            (_, Some(staff)) => self.feed.push_smp_staff(line, staff, now, preferences),
            (Some((component, true)), None) => {
                self.feed.push_component(line, component, now, preferences)
            }
            (Some((component, false)), None) => {
                self.feed
                    .push_player_component(line, component, now, preferences)
            }
            (None, None) if local => self.feed.push_local(line, now, preferences),
            (None, None) => self.feed.push_with(line, now, preferences),
        };
        if added.is_some()
            && let Some(entry) = self.feed.entries.back()
        {
            let important = entry.kind.is_chat() && self.important(&entry.name);
            if !model::hidden_by_global_off(preferences, entry.kind, important)
                && entry.kind != model::Kind::Whisper(model::Whisper::Outgoing)
                && (entry.channel != model::Channel::Whisper || show_players)
            {
                let channel = entry.channel;
                self.tabs.record(channel);
                if important && !matches!(channel, model::Channel::Party | model::Channel::Team) {
                    self.tabs.record(model::Channel::Party);
                }
            }
        }
        if let Some(anchor) = anchor
            && let Some(position) = self
                .feed
                .entries
                .iter()
                .rev()
                .filter(|e| self.main_entry(e) && self.shows(e))
                .position(|e| e.id == anchor)
            && position > 0
        {
            self.feed.scroll = position;
        }
    }

    fn poll_archive(&mut self) {
        while let Some(result) = self.archive.as_ref().and_then(archive::Worker::poll) {
            if self.archive_scope.as_deref() != Some(&result.scope)
                || self.archive_generation != result.generation
            {
                continue;
            }
            self.archive_loading = false;
            if let Err(error) = result
                .entries
                .and_then(|v| self.feed.restore(&v, self.settings.preferences))
            {
                eprintln!("[DraimHorizon] {error}");
            }
        }
    }

    fn save_archive(&mut self, wait: bool) {
        if self.archive_loading {
            return;
        }
        let (Some(scope), Some(worker)) = (self.archive_scope.clone(), &self.archive) else {
            return;
        };
        self.archive_saved = Instant::now();
        if worker.failed() {
            self.archive_snapshot = None;
        }
        let snapshot = self.feed.archive();
        if self.archive_snapshot.as_ref() != Some(&snapshot)
            && worker.save(scope, snapshot.clone(), wait)
        {
            self.archive_snapshot = Some(snapshot);
        }
    }

    /// Save what the session holds before its feed is dropped.
    fn finish_archive(&mut self) {
        self.poll_archive();
        if self.archive_loading {
            if let (Some(worker), Some(scope)) = (&self.archive, &self.archive_scope)
                && !worker.merge(scope.clone(), self.feed.archive())
            {
                eprintln!("[DraimHorizon] Cannot queue pending chat history merge");
            }
            return;
        }
        self.save_archive(true);
    }

    fn reset(&mut self) {
        self.finish_archive();
        self.archive_scope = None;
        self.archive_snapshot = None;
        self.archive_loading = false;
        self.feed.clear();
        self.tabs = model::Tabs::default();
        self.plan.reset();
        self.translator = None;
    }

    fn follow_scope(&mut self, current: Option<String>) -> bool {
        if self.archive_scope == current {
            return false;
        }
        self.reset();
        self.archive_generation = self.archive_generation.wrapping_add(1);
        self.archive_scope = current;
        true
    }

    /// Take finished translations and offer new lines to the worker, as the native cards do
    /// each frame. The worker runs on its own threads; this only moves queued results.
    fn translate(&mut self, show_players: bool) {
        if !self.settings.translate {
            if self.translator.take().is_some() {
                self.plan.reset();
            }
            return;
        }
        let now = self.started.elapsed().as_millis() as u64;
        let target = self.settings.translation.incoming;
        if self.translation_language != target {
            self.translation_language = target;
            self.translator = None;
            self.plan.reset();
        }
        if self.translator.is_none() {
            self.translator_generation = self.translator_generation.wrapping_add(1);
            // A managed relay offers no shared DeepL key, so only the player's own key and Google.
            self.translator = Some(Translator::with_policy(
                target,
                self.settings.translation.policy(false),
                self.settings.deepl_key.clone(),
                None,
            ));
        }
        let worker = self.translator.as_ref().expect("created above");
        let mut changed = false;
        while let Some((id, value)) = worker.poll_translation() {
            if let Some(value) = value {
                if let Some(entry) = self.feed.entries.iter_mut().find(|e| e.id == id) {
                    if value.source_language.is_some() {
                        entry.source_language = value.source_language.clone();
                        changed = true;
                    }
                    // Unchanged, re-cased or already-target text is not a translation.
                    if !value.is_noop(&entry.original, target) {
                        self.feed.translate(id, value.text, target);
                    }
                }
                self.plan.finished(id);
            } else {
                self.plan.failed(id, now, TRANSLATION_RETRY_MS);
            }
        }
        if changed {
            self.feed.touch();
        }
        let p = self.settings.preferences;
        let events = p.notifications != options::NotificationStyle::Off && p.deaths;
        let gate = plan::Gate {
            feed_revision: self.feed.revision,
            show_players,
            death_events: events,
            target,
            translator: self.translator_generation,
        };
        let candidates = self
            .feed
            .entries
            .iter()
            .rev()
            .take(64)
            .filter(|e| {
                !e.archived
                    && (matches!(e.kind, model::Kind::Message | model::Kind::TeamMessage)
                        || (show_players && matches!(e.kind, model::Kind::Whisper(_)))
                        || (e.kind == model::Kind::Death && events))
                    && !e.has_translation(target)
            })
            .map(|e| (e.id, e.original.as_str()));
        self.plan.schedule(gate, now, candidates, |id, text| {
            worker.try_submit(id, text)
        });
    }

    /// When the last translation failed, while it is still being retried.
    pub fn translation_failed_recently(&self) -> bool {
        let now = self.started.elapsed().as_millis() as u64;
        self.plan
            .failed_at()
            .is_some_and(|failed| now.saturating_sub(failed) < TRANSLATION_RETRY_MS)
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The public chat state. Never hold it across a host call that can re-enter the mod (sending
/// chat or commands): decide under the lock, release it, then act.
pub fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(State::default))
}

/// The mod's data folder, migrated from the legacy name as the shulker preview reads it.
fn data_dir(host: &dyn ClientHost) -> PathBuf {
    crate::data_storage::settings_data_dir(|| {
        host.instance_dir()
            .join("sunrise-mods/.sunrise-mod-data")
            .join(ID)
    })
}

fn load_settings(host: &dyn ClientHost) {
    if state(|s| s.loaded) {
        return;
    }
    let dir = data_dir(host);
    let settings = Settings::read(|key| {
        std::fs::read_to_string(dir.join(key))
            .ok()
            .map(|v| v.trim().to_owned())
    });
    state(|s| {
        if s.settings.translation != settings.translation
            || s.settings.deepl_key != settings.deepl_key
        {
            s.translator = None;
            s.plan.reset();
        }
        s.feed.reconfigure(settings.preferences);
        s.settings = settings;
        s.loaded = true;
    });
}

/// Forget the loaded settings so the next line reads the files again (after the menu saved them).
pub fn reload_settings() {
    state(|s| s.loaded = false);
}

pub fn settings(host: &dyn ClientHost) -> Settings {
    load_settings(host);
    state(|s| s.settings.clone())
}

/// The connection's scope: the remote server and the account, `None` in singleplayer.
pub fn session_scope(host: &dyn ClientHost) -> Option<String> {
    archive_scope(host)
}

/// The saved translation targets, the player's own DeepL key and the interface language.
pub fn translation_settings(
    host: &dyn ClientHost,
) -> (TranslationTargets, Option<String>, Language) {
    load_settings(host);
    state(|s| {
        (
            s.settings.translation,
            s.settings.deepl_key.clone(),
            s.settings.language,
        )
    })
}

/// The local history's key for this connection: the server and the account, as on Horizon.
/// `None` in singleplayer and before the player exists.
pub fn on_horizon(host: &dyn ClientHost) -> bool {
    host.client_session().client_server().is_some_and(|server| {
        !server.integrated_local && server.address.is_some_and(crate::runtime::is_horizon_smp)
    })
}

fn archive_scope(host: &dyn ClientHost) -> Option<String> {
    let server = host.client_session().client_server()?;
    let address = server.address?;
    if server.integrated_local || address.is_empty() {
        return None;
    }
    let uuid = host.local_player()?.uuid();
    Some(format!(
        "server:{}#{uuid:032x}",
        address.to_ascii_lowercase()
    ))
}

fn friends() -> Vec<String> {
    crate::client_state::state(|c| {
        c.party
            .as_ref()
            .map(|p| {
                p.friends()
                    .into_iter()
                    .map(|f| f.name.to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Once a client tick: follow the connection's history scope and save the feed every few seconds.
pub fn tick(host: &dyn ClientHost) {
    ACTIVE.store(host.on(ID), Ordering::Relaxed);
    if !host.on(ID) {
        state(State::reset);
        return;
    }
    load_settings(host);
    follow_scope(host);
    let show_players = host.chat_options().visibility == 0;
    state(|s| {
        s.poll_archive();
        if s.archive_saved.elapsed() >= SAVE_EVERY {
            s.save_archive(false);
        }
        s.translate(show_players);
    });
}

// Capture and commands can arrive before the first tick of a new account/server.
fn follow_scope(host: &dyn ClientHost) {
    let current = archive_scope(host);
    if state(|s| s.archive_scope == current) {
        return;
    }
    let root = host.config_dir().join("claim_borders").join("chat-history");
    state(|s| {
        if !s.follow_scope(current) {
            return;
        }
        if s.archive_scope.is_some() && s.archive.is_none() {
            match archive::Worker::new(root) {
                Ok(worker) => s.archive = Some(worker),
                Err(_) => eprintln!("[DraimHorizon] Cannot initialize local chat history"),
            }
        }
        if let (Some(worker), Some(scope)) = (&s.archive, &s.archive_scope) {
            s.archive_loading = worker.load(scope.clone(), s.archive_generation);
        }
    });
}

/// The level went away (disconnect, world change): save and drop the session's feed.
pub fn level_unload() {
    state(State::reset);
}

/// A pending merge may still be queued after level unload. Wait outside STATE.
pub fn finish() {
    let previous = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(mut chat) = previous {
        chat.finish_archive();
        if let Some(worker) = chat.archive && !worker.flush() {
            eprintln!("[DraimHorizon] Chat archive flush did not complete successfully");
        }
    }
}

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// A notice the client adds to chat itself, which `client_chat_received` does not report.
pub fn local(line: &str) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut guard) = STATE.try_lock() else {
        return;
    };
    if let Some(s) = guard.as_mut().filter(|s| s.loaded) {
        s.record(line, None, None, true, true);
    }
}

fn staff_at_ingress(
    host: &dyn ClientHost,
    event: &ClientChatReceivedEvent<'_>,
    line: &str,
    component: &Value,
) -> Option<model::StaffLine> {
    if crate::TEST_PREVIEW || !on_horizon(host) {
        return None;
    }
    if event.system {
        return if event.sender == 0 && event.player_message.is_none() {
            model::smp_staff_line(line, component, model::StaffOrigin::ServerSystem)
        } else {
            None
        };
    }
    let chat_type = event.chat_type?;
    let message = event.player_message?;
    if event.sender == 0 || !model::smp_staff_player_candidate(component, chat_type) {
        return None;
    }
    // A real player event supplies a UUID and a separate body, but the chat registry can
    // reorder decoration arguments. Confirm the player against the current Tab roster;
    // no visible row or an unavailable roster is not sufficient identity evidence.
    let tab = host.client_session().client_tab_list().ok()??;
    let unsigned = message
        .unsigned_content
        .as_ref()
        .map(|text| host.text_string(text));
    let mut marked = None;
    let _ = tab.visit_entries(&mut |row| {
        if row.uuid() != event.sender {
            return ControlFlow::Continue(());
        }
        marked = model::smp_staff_line(
            line,
            component,
            model::StaffOrigin::Player {
                chat_type,
                roster_name: row.name(),
                typed_body: &message.body,
                unsigned_body: unsigned.as_deref(),
            },
        );
        ControlFlow::Break(())
    });
    marked
}

/// A line from the server, before it shows. Returns true to drop it: public chat that
/// "global chat off" hides. Everything else is recorded and left to the game.
pub fn received(host: &dyn ClientHost, event: &ClientChatReceivedEvent<'_>) -> bool {
    let (system, overlay) = (event.system, event.overlay);
    if overlay && system && !event.cancelled && event.sender == 0 && event.player_message.is_none()
        && !crate::TEST_PREVIEW && host.on(ID)
    {
        crate::public_claim_observations::action_bar(host, &host.text_string(event.message));
    }
    if overlay || !host.on(ID) {
        return false;
    }
    load_settings(host);
    follow_scope(host);
    let line = host.text_string(event.message);
    crate::public_economy::observe_receipt(host, event, &line);
    crate::public_claim_observations::received(host, system, overlay, &line);
    crate::public_claims::observe(system, &line);
    if system {
        crate::public_trust::server(&line);
    }
    if !crate::TEST_PREVIEW { crate::public_claims_memory::observe(host, system, &line); }
    let component = text_json(event.message);
    let staff = staff_at_ingress(host, event, &line, &component);
    let whisper = !system
        && component["translate"]
            .as_str()
            .is_some_and(|key| WHISPER_KEYS.contains(&key));
    let friends = friends();
    state(|s| {
        s.friends = friends;
        let preferences = s.settings.preferences;
        let hidden = match &staff {
            Some(marked) => {
                model::hidden_by_global_off(preferences, marked.kind(), s.important(marked.name()))
            }
            None => model::line_hidden_by_global_off(preferences, &line, |name| s.important(name)),
        };
        if hidden {
            return true;
        }
        let claims = crate::public_claims::deliver(system, &line);
        let trust = crate::public_trust::deliver(&line);
        if system && (claims || trust) {
            return true;
        }
        // An exact server request becomes a card; a teleport request is not also a chat card,
        // as natively, while a trade request keeps its chat line.
        if system && let Some((_, accept, _)) = crate::teleport::parse(&line) {
            crate::public_teleport::capture(host, &line);
            if !accept.starts_with("trade ") {
                return false;
            }
        }
        let component = if system {
            Some((&component, true))
        } else if whisper {
            Some((&component, false))
        } else {
            None
        };
        // The game's Chat option decides what the client shows; it hid nothing that reached here.
        s.record(&line, component, staff, false, true);
        false
    })
}

/// `/r` and `/reply`: whisper the last player who whispered in this connection.
pub fn reply_command(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    if !host.on(ID) {
        return None;
    }
    load_settings(&*host);
    follow_scope(&*host);
    let body = invocation
        .arguments
        .iter()
        .find_map(|argument| match &argument.value {
            CommandArgumentValue::String(value) if argument.name == "message" => {
                Some(value.trim().to_owned())
            }
            _ => None,
        })
        .unwrap_or_default();
    let (language, sender) = state(|s| (s.settings.language, s.feed.last_whisper_sender.clone()));
    let notice = |host: &mut dyn ClientHost, ru: &str, en: &str| {
        let _ = host.chat_line(Text::literal(language.text(ru, en)));
        None
    };
    if body.is_empty() {
        return notice(
            host,
            "Использование /r <текст> или /reply <текст>",
            "Usage: /r <text> or /reply <text>",
        );
    }
    let Some(name) = sender.filter(|_| archive_scope(&*host).is_some()) else {
        return notice(
            host,
            "В этом подключении ещё не было входящих ЛС.",
            "No incoming whispers in this connection yet.",
        );
    };
    let message = format!("/msg {name} {body}");
    if message.encode_utf16().count() > 256 {
        return notice(
            host,
            "Слишком длинное личное сообщение.",
            "The private message is too long.",
        );
    }
    // With outgoing translation the text waits for the provider and goes out after `/msg name`,
    // bound now so a newer whisper cannot change the recipient.
    if crate::public_outgoing::command_text(host, &format!("/msg {name} "), &body, false) {
        return Some(1);
    }
    // No lock is held here: the command path runs every mod's command hooks.
    host.send_chat(&message).ok().map(|()| 1)
}

/// A component as the vanilla JSON the feed reads: `text`, `translate` with its `with`
/// arguments, and `extra` children. Other content keeps only its literal fallback.
pub fn text_json(text: &Text) -> Value {
    let mut value = Map::new();
    match &text.content {
        TextContent::Literal(literal) => {
            value.insert("text".into(), json!(literal));
        }
        TextContent::Translatable {
            key,
            fallback,
            arguments,
        } => {
            value.insert("translate".into(), json!(key));
            if !arguments.is_empty() {
                value.insert(
                    "with".into(),
                    Value::Array(arguments.iter().map(text_json).collect()),
                );
            }
            if let Some(fallback) = fallback {
                value.insert("fallback".into(), json!(fallback));
            }
        }
        _ => {
            value.insert("text".into(), json!(""));
        }
    }
    if !text.children.is_empty() {
        value.insert(
            "extra".into(),
            Value::Array(text.children.iter().map(text_json).collect()),
        );
    }
    Value::Object(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staff_label_is_cosmetic_for_global_and_friend_filters() {
        let mut state = State::default();
        let text = Text::translate(
            "chat.type.text",
            vec![Text::literal("[Mod] Alex"), Text::literal("test")],
        );
        let line = "<[Mod] Alex> test";
        let component = text_json(&text);
        state.record(
            line,
            None,
            model::smp_staff_line(
                line,
                &component,
                model::StaffOrigin::Player {
                    chat_type: "minecraft:chat",
                    roster_name: "Alex",
                    typed_body: "test",
                    unsigned_body: None,
                },
            ),
            false,
            true,
        );
        let entry = state.feed.entries.back().unwrap().clone();
        assert_eq!(entry.name, "Alex");
        assert_eq!(entry.staff, Some(model::Staff::Mod));
        state.settings.preferences.hide_global = true;
        assert!(!state.shows(&entry));
        state.friends.push("alex".into());
        assert!(state.shows(&entry));
    }

    #[test]
    fn a_new_account_or_server_cannot_reuse_chat_or_reply_targets_before_its_first_tick() {
        let mut state = State::default();
        assert!(state.follow_scope(Some("server:first#account-a".into())));
        let component = text_json(&whisper("commands.message.display.incoming", "Alex", "hi"));
        state.capture("Alex whispers to you: hi", Some((&component, false)), true);
        assert!(!state.follow_scope(Some("server:first#account-a".into())));
        assert_eq!(state.feed.entries.len(), 1);
        let generation = state.archive_generation;
        assert!(state.follow_scope(Some("server:first#account-b".into())));
        assert!(state.feed.entries.is_empty());
        assert_eq!(state.feed.last_whisper_sender, None);
        assert!(state.archive_generation > generation);
        state.capture("<Sam> new account", None, true);
        assert!(state.follow_scope(Some("server:second#account-b".into())));
        assert!(state.feed.entries.is_empty());
    }

    fn whisper(key: &str, name: &str, body: &str) -> Text {
        Text::translate(key, vec![Text::literal(name), Text::literal(body)])
    }

    #[test]
    fn components_keep_the_fields_the_feed_reads() {
        let value = text_json(&Text::literal("[Party] ").append(whisper(
            "commands.message.display.incoming",
            "Alex",
            "hi",
        )));
        assert_eq!(value["text"], "[Party] ");
        assert_eq!(
            value["extra"][0]["translate"],
            "commands.message.display.incoming"
        );
        assert_eq!(value["extra"][0]["with"][0]["text"], "Alex");
        assert_eq!(value["extra"][0]["with"][1]["text"], "hi");
    }

    #[test]
    fn a_whisper_component_names_the_reply_target() {
        let mut state = State::default();
        let component = text_json(&whisper("commands.message.display.incoming", "Alex", "hi"));
        state.capture("Alex whispers to you: hi", Some((&component, false)), true);
        assert_eq!(state.feed.last_whisper_sender.as_deref(), Some("Alex"));
        // A plain player line that only looks like a whisper does not.
        let mut spoofed = State::default();
        spoofed.capture("<Mallory> Bob whispers to you: hi", None, true);
        assert_eq!(spoofed.feed.last_whisper_sender, None);
    }

    #[test]
    fn saved_settings_keep_defaults_for_missing_or_broken_files() {
        let settings = Settings::read(|key| match key {
            "language" => Some("en".into()),
            "chat_modern" => Some("false".into()),
            "chat_preferences" => Some("not json".into()),
            "deepl_api_key" => Some("bad key with spaces".into()),
            _ => None,
        });
        assert_eq!(settings.language, Language::English);
        assert!(!settings.modern);
        assert!(settings.translate);
        // A malformed key is never handed to the provider.
        assert_eq!(settings.deepl_key, None);
        // Without saved targets, chat is read in the interface language, as on Horizon.
        assert_eq!(
            settings.translation.incoming,
            TargetLanguage::from(Language::English)
        );
        assert_eq!(
            settings.preferences.encode(),
            options::Preferences::default().encode()
        );
    }

    #[test]
    fn capture_counts_unread_tabs_and_keeps_the_history_place() {
        let mut state = State::default();
        for i in 0..5 {
            state.capture(&format!("<Alex> line {i}"), None, true);
        }
        state.feed.scroll = 2;
        let anchored = state
            .feed
            .entries
            .iter()
            .rev()
            .nth(2)
            .map(|e| e.id)
            .unwrap();
        state.capture("<Alex> newest", None, true);
        let now_at = state
            .feed
            .entries
            .iter()
            .rev()
            .nth(state.feed.scroll)
            .map(|e| e.id);
        assert_eq!(now_at, Some(anchored), "the reader keeps the same line");
        // "All" has no unread count; a whisper counts on its own tab.
        assert_eq!(state.tabs.unread(model::Channel::Whisper), 0);
        let component = text_json(&whisper(
            "commands.message.display.incoming",
            "Alex",
            "psst",
        ));
        state.capture(
            "Alex whispers to you: psst",
            Some((&component, false)),
            true,
        );
        assert_eq!(state.tabs.unread(model::Channel::Whisper), 1);
    }
}
