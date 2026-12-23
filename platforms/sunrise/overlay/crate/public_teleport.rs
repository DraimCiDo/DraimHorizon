//! Teleport and trade request cards on the public Sunrise path, as the native teleport view
//! draws them: up to three cards at the top of the HUD with Accept/Decline and a 60 s bar. Only
//! an exact server request creates a card; a click while the chat screen is open queues the
//! answer, which the next client tick sends as a command on Horizon SMP.
use crate::{
    gui_canvas::{self, Canvas, HostMeasure},
    language::Language,
    teleport as model,
    ui_canvas::Ui,
    ui_style::{self as style, Icon},
};
use mod_api::{ClientHost, DrawContext, HudMode, ScreenView};
use std::{
    collections::VecDeque,
    sync::{Mutex, OnceLock},
    time::Instant,
};

const ID: &str = "draimhorizon";
const LIFETIME_MS: u64 = 60_000;
const COMMAND_LIMIT: usize = 4;
const COMMAND_TTL: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    account: u128,
    server: String,
    epoch: u64,
}

fn live_owner(host: &dyn ClientHost) -> Option<Owner> {
    if !host.on(ID) { return None; }
    let server = host.client_session().client_server()?;
    let address = server.address?;
    if server.integrated_local || !crate::runtime::is_horizon_smp(&address) { return None; }
    let player = host.local_player()?;
    Some(Owner { account: player.uuid(), server: address.to_owned(), epoch: player.entity().epoch().get() })
}

struct Answer {
    owner: Owner,
    command: String,
    at: Instant,
}

struct State {
    owner: Option<Owner>,
    requests: model::Requests,
    clock: Instant,
    hits: Vec<([f32; 4], u64, bool)>,
    viewport: [f32; 2],
    commands: VecDeque<Answer>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            owner: None,
            requests: model::Requests::default(),
            clock: Instant::now(),
            hits: Vec::new(),
            viewport: [0.0; 2],
            commands: VecDeque::new(),
        }
    }
}

impl State {
    fn observe(&mut self, next: Option<Owner>) {
        if self.owner != next {
            *self = Self { owner: next, ..Self::default() };
        }
    }
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    f(&mut STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner()))
}

fn now(s: &State) -> u64 {
    s.clock.elapsed().as_millis() as u64
}

pub fn reset() {
    state(|s| *s = State::default());
}

pub fn typed(command: &str) {
    let words: Vec<_> = command.split_whitespace().collect();
    state(|s| match words.as_slice() {
        [verb, name] if ["tpaccept", "tpaaccept", "tpdeny", "tpadeny"].contains(verb) => {
            s.requests.entries.retain(|r| r.trade || !r.name.eq_ignore_ascii_case(name))
        }
        ["trade", answer, name] if ["accept", "deny"].contains(answer) => {
            s.requests.entries.retain(|r| !r.trade || !r.name.eq_ignore_ascii_case(name))
        }
        _ => {}
    });
}

/// A server line: true when it is an exact request, which now has a card.
pub fn capture(host: &dyn ClientHost, line: &str) -> bool {
    let owner = live_owner(host);
    state(|s| {
        s.observe(owner);
        if s.owner.is_none() { return false; }
        let now = now(s);
        s.requests.capture(line, now)
    })
}

/// The client tick: sends the chosen answers, only while still on Horizon SMP.
pub fn tick(host: &mut dyn ClientHost) {
    let owner = live_owner(&*host);
    let commands = state(|s| {
        s.observe(owner);
        s.commands.drain(..).collect::<Vec<_>>()
    });
    for answer in commands {
        // Recheck immediately before each effect, outside the state mutex.
        if answer.at.elapsed() > COMMAND_TTL || live_owner(&*host).as_ref() != Some(&answer.owner) {
            continue;
        }
        if let Err(error) = host.send_chat(&format!("/{}", answer.command)) {
            eprintln!("[DraimHorizon] request answer not sent: {error}");
        }
    }
}

pub fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    let owner = live_owner(host);
    state(|s| s.observe(owner.clone()));
    if owner.is_none() || host.hud_mode() != HudMode::AllVisible {
        state(|s| s.hits.clear());
        return;
    }
    if state(|s| {
        let now = now(s);
        s.requests.prune(now);
        s.requests.entries.is_empty()
    }) {
        state(|s| s.hits.clear());
        return;
    }
    let language = crate::public_chat::state(|s| s.settings.language);
    let measure = HostMeasure(host);
    let prefs = crate::public_chat::settings(host).appearance;
    let cursor = host.cursor();
    let _ = draw.draw_gui(&mut |canvas| {
        let viewport = canvas.size();
        let mut recording = Canvas::new(viewport);
        let mut ui = Ui {
            canvas: &mut recording,
            measure: &measure,
            prefs,
        };
        // Font/texture reads during painting may call the host; never hold State across them.
        let (requests, at) = state(|s| {
            let now = now(s);
            (s.requests.entries.clone(), now)
        });
        let mut snapshot = model::Requests::default();
        snapshot.entries = requests;
        let hits = paint(&mut ui, &snapshot, at, cursor, language);
        if live_owner(host) != owner { return Ok(()); }
        state(|s| {
            if s.owner == owner { s.viewport = viewport; s.hits = hits; }
        });
        gui_canvas::replay(&recording.finish(), canvas);
        Ok(())
    });
}

/// The cards; returns each button's rectangle, request id and whether it accepts.
fn paint(
    ui: &mut Ui<'_>,
    requests: &model::Requests,
    now: u64,
    mouse: [f32; 2],
    language: Language,
) -> Vec<([f32; 4], u64, bool)> {
    let viewport = ui.canvas.size();
    let w = (viewport[0] - 16.0).clamp(220.0, 310.0);
    let x = (viewport[0] - w) * 0.5;
    let mut hits = Vec::new();
    for (i, r) in requests.entries.iter().take(3).enumerate() {
        let y = 8.0 + i as f32 * 54.0;
        let remain = LIFETIME_MS.saturating_sub(now.saturating_sub(r.at));
        ui.fill([x, y, w, 49.0], 0xeb182331);
        let icon = if r.trade {
            Icon::Transfer
        } else if r.here {
            Icon::Portal
        } else {
            Icon::Pin
        };
        ui.icon(
            icon,
            [x + 8.0, y + 5.0, 11.0, 11.0],
            ui.prefs.accent.color(),
        );
        let kind = match (r.trade, r.here, language) {
            (true, _, Language::Russian) => "Обмен",
            (false, true, Language::Russian) => "Телепорт к игроку",
            (false, false, Language::Russian) => "Телепорт",
            (true, _, Language::English) => "Trade",
            (false, true, Language::English) => "Teleport to",
            (false, false, Language::English) => "Teleport",
        };
        let title = format!(
            "{kind} · {} · {}{}",
            r.name,
            remain.div_ceil(1000),
            language.text("с", "s")
        );
        let title = ui.clip(&title, w - 34.0);
        ui.text(&title, [x + 26.0, y + 6.0], 0xe1e9f5, 1.0);
        for (j, accept, label) in [
            (0, true, language.text("Принять", "Accept")),
            (1, false, language.text("Отклонить", "Decline")),
        ] {
            let rect = [
                x + 8.0 + j as f32 * (w - 16.0) / 2.0,
                y + 21.0,
                (w - 20.0) / 2.0,
                18.0,
            ];
            ui.button(rect, label, false, mouse);
            hits.push((rect, r.id, accept));
        }
        ui.fill([x + 8.0, y + 44.0, w - 16.0, 2.0], 0xff2d3949);
        ui.fill(
            [
                x + 8.0,
                y + 44.0,
                (w - 16.0) * remain as f32 / LIFETIME_MS as f32,
                2.0,
            ],
            0xff87b6ea,
        );
    }
    hits
}

/// A left click on the chat screen: true when it hit a card button, whose answer is queued.
pub fn pressed(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    let owner = live_owner(host);
    if owner.is_none() || screen.id != "chat" || screen.mod_screen.is_some() || button != 0 {
        state(|s| s.observe(owner));
        return false;
    }
    state(|s| {
        if s.owner != owner { s.observe(owner); return false; }
        if s.viewport != [screen.rect[2], screen.rect[3]] {
            return false;
        }
        let Some((_, id, accept)) = s
            .hits
            .iter()
            .find(|(rect, _, _)| style::contains(*rect, screen.mouse))
            .copied()
        else {
            return false;
        };
        let now = now(s);
        if s.commands.len() >= COMMAND_LIMIT { return true; }
        if let Some(command) = s.requests.choose(id, accept, now) {
            s.commands.push_back(Answer { owner: s.owner.clone().unwrap(), command, at: Instant::now() });
        }
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui_canvas::Measure;

    struct Fixed;
    impl Measure for Fixed {
        fn width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    #[test]
    fn account_server_world_and_disconnect_drop_requests_hits_and_queued_answers() {
        let first = Owner { account: 1, server: "horizon.example".into(), epoch: 2 };
        let mut account = first.clone(); account.account = 9;
        let mut server = first.clone(); server.server = "other.example".into();
        let mut world = first.clone(); world.epoch = 3;
        for next in [Some(account), Some(server), Some(world), None] {
            let mut s = State::default();
            s.observe(Some(first.clone()));
            s.requests.capture("Zen0g asks to teleport to you: /tpaccept Zen0g or /tpdeny Zen0g.", 0);
            s.hits.push(([0.0, 0.0, 20.0, 20.0], 1, true));
            s.commands.push_back(Answer { owner: first.clone(), command: "tpaccept Zen0g".into(), at: Instant::now() });
            s.observe(Some(first.clone()));
            assert_eq!(s.requests.entries.len(), 1);
            s.observe(next.clone());
            assert_eq!(s.owner, next);
            assert!(s.requests.entries.is_empty() && s.hits.is_empty() && s.commands.is_empty());
        }
    }

    #[test]
    fn cards_fit_a_minimum_gui_and_answer_the_exact_request() {
        let mut requests = model::Requests::default();
        assert!(requests.capture(
            "Zen0g asks to teleport to you: /tpaccept Zen0g or /tpdeny Zen0g.",
            0
        ));
        assert!(requests.capture(
            "Bob wants to trade with you: /trade accept Bob or /trade deny Bob (60 s).",
            0
        ));
        assert!(!requests.capture(
            "<Eve> Zen0g asks to teleport to you: /tpaccept Eve or /tpdeny Eve.",
            0
        ));
        for language in [Language::Russian, Language::English] {
            let screen = [320.0, 240.0];
            let mut canvas = Canvas::new(screen);
            let mut ui = Ui {
                canvas: &mut canvas,
                measure: &Fixed,
                prefs: style::Preferences::default(),
            };
            let hits = paint(&mut ui, &requests, 30_000, [0.0; 2], language);
            assert_eq!(hits.len(), 4, "two buttons per card");
            for (rect, _, _) in &hits {
                assert!(rect[0] >= 0.0 && rect[0] + rect[2] <= screen[0]);
                assert!(rect[1] >= 0.0 && rect[1] + rect[3] <= screen[1]);
            }
        }
        let teleport = requests.entries[0].id;
        assert_eq!(
            requests.choose(teleport, true, 1_000).as_deref(),
            Some("tpaccept Zen0g")
        );
        let trade = requests.entries[0].id;
        assert_eq!(
            requests.choose(trade, false, 1_000).as_deref(),
            Some("trade deny Bob")
        );
        assert!(requests.entries.is_empty());
    }
}
