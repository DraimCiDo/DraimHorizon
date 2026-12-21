//! Public vanilla-sidebar suppression; custom cards retain their independent renderer.
use crate::{
    chat_feed::{self, AuctionNotice},
    client_host::RemoteSession,
    client_state,
    economy::Preferences,
};
use mod_api::{ClientChatReceivedEvent, ClientHost};
use std::{
    collections::VecDeque,
    io::Read,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};

const ID: &str = "draimhorizon";
const SIDEBAR: &str = "minecraft:scoreboard_sidebar";
const SETTINGS_LIMIT: u64 = 8192;
const REFRESH: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    path: Option<PathBuf>,
    preferences: Preferences,
    checked: Option<Instant>,
    worker: Option<(PathBuf, mpsc::Receiver<Preferences>)>,
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    f(&mut STATE.get_or_init(|| Mutex::new(State::default()))
        .lock().unwrap_or_else(|e| e.into_inner()))
}

fn read_preferences_from(reader: impl Read) -> Preferences {
    let mut raw = String::new();
    if reader.take(SETTINGS_LIMIT + 1).read_to_string(&mut raw).is_err()
        || raw.len() > SETTINGS_LIMIT as usize {
        return Preferences::default();
    }
    Preferences::decode(raw.trim()).unwrap_or_default()
}

fn read_preferences(path: &Path) -> Preferences {
    std::fs::File::open(path).map(read_preferences_from).unwrap_or_default()
}

impl State {
    fn observe(&mut self, path: PathBuf) {
        if self.path.as_ref() != Some(&path) {
            self.path = Some(path);
            self.preferences = Preferences::default();
            self.checked = None;
            // A previous instance's read may finish, but cannot update this instance.
            // Keep at most one worker alive even if the instance changes repeatedly.
        }
    }

    fn poll(&mut self) {
        let Some((path, receiver)) = &self.worker else { return; };
        match receiver.try_recv() {
            Ok(preferences) => {
                if self.path.as_ref() == Some(path) {
                    self.preferences = preferences;
                }
                self.worker = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => self.worker = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
}

/// Refresh from the same existing settings file, with disk reads on one bounded worker.
pub fn tick(host: &dyn ClientHost) {
    if !host.on(ID) { return; }
    let path = crate::data_storage::settings_data_dir(|| {
        host.instance_dir().join("sunrise-mods/.sunrise-mod-data").join(ID)
    }).join("economy");
    state(|s| {
        s.observe(path.clone());
        s.poll();
        if s.worker.is_some() || s.checked.is_some_and(|at| at.elapsed() < REFRESH) { return; }
        let (sender, receiver) = mpsc::sync_channel(1);
        let worker_path = path.clone();
        if std::thread::Builder::new().name("draimhorizon-economy-settings".into())
            .spawn(move || { let _ = sender.send(read_preferences(&worker_path)); }).is_ok() {
            s.worker = Some((path, receiver));
        }
        s.checked = Some(Instant::now());
    });
}

pub fn preferences() -> Preferences {
    state(|s| s.preferences.clone())
}

fn suppress(mod_on: bool, layer: &str, preferences: &Preferences) -> bool {
    layer == SIDEBAR && preferences.hide_sidebar(mod_on)
}

/// No file or network reads during drawing, and no cancellation of another HUD layer.
pub fn gui_layer(host: &dyn ClientHost, layer: &str) -> bool {
    if layer != SIDEBAR || !host.on(ID) { return false; }
    state(|s| suppress(true, layer, &s.preferences))
}

const RECEIPT_LIMIT: usize = 32;
const RECEIPT_BYTES: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ReceiptSession {
    scope: String,
    started: Instant,
    epoch: u64,
}

fn official_smp(address: &str) -> bool {
    let (name, port) = match address.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (address, None),
    };
    name.strip_suffix('.')
        .unwrap_or(name)
        .eq_ignore_ascii_case("play.playhorizon.dev")
        && matches!(port, None | Some("25565" | "24454"))
}

fn receipt_session(host: &dyn ClientHost) -> Option<ReceiptSession> {
    if crate::TEST_PREVIEW || !host.on(ID) {
        return None;
    }
    let server = host.client_session().client_server()?;
    let address = server.address?;
    if server.integrated_local || !official_smp(address) {
        return None;
    }
    let player = host.local_player()?;
    let remote = RemoteSession {
        address: address.to_owned(),
        uuid: player.uuid(),
        name: String::new(),
    };
    client_state::state(|state| {
        (state.scope == remote.scope() && state.own == remote.uuid).then(|| ReceiptSession {
            scope: state.scope.clone(),
            started: state.started,
            epoch: player.entity().epoch().get(),
        })
    })
}

#[derive(Default)]
struct Receipts {
    session: Option<ReceiptSession>,
    lines: VecDeque<String>,
}

impl Receipts {
    fn follow(&mut self, session: Option<ReceiptSession>) {
        if self.session != session {
            self.session = session;
            self.lines.clear();
        }
    }

    fn observe(&mut self, session: ReceiptSession, origin: ReceiptOrigin, line: &str) {
        self.follow(Some(session));
        if origin.server_system()
            && line.len() <= RECEIPT_BYTES
            && !line.chars().any(char::is_control)
            && matches!(chat_feed::auction_notice(line), Some(AuctionNotice::Sold))
        {
            let line = line.trim();
            if !self.lines.iter().any(|existing| existing == line) {
                if self.lines.len() == RECEIPT_LIMIT {
                    self.lines.pop_back();
                }
                self.lines.push_front(line.to_owned());
            }
        }
    }

    fn snapshot(&mut self, session: Option<ReceiptSession>) -> Option<Vec<String>> {
        self.follow(session);
        self.session.as_ref().map(|_| self.lines.iter().cloned().collect())
    }
}

fn receipts<T>(f: impl FnOnce(&mut Receipts) -> T) -> T {
    static RECEIPTS: OnceLock<Mutex<Receipts>> = OnceLock::new();
    f(&mut RECEIPTS
        .get_or_init(|| Mutex::new(Receipts::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner()))
}

#[derive(Clone, Copy)]
struct ReceiptOrigin {
    system: bool,
    overlay: bool,
    sender: u128,
    has_player_message: bool,
    has_chat_type: bool,
}

impl ReceiptOrigin {
    fn server_system(self) -> bool {
        self.system && !self.overlay && self.sender == 0 && !self.has_player_message && !self.has_chat_type
    }
}

pub fn observe_receipt(host: &dyn ClientHost, event: &ClientChatReceivedEvent<'_>, line: &str) {
    let origin = ReceiptOrigin {
        system: event.system,
        overlay: event.overlay,
        sender: event.sender,
        has_player_message: event.player_message.is_some(),
        has_chat_type: event.chat_type.is_some(),
    };
    if origin.server_system() && let Some(session) = receipt_session(host) {
        if !event.cancelled { crate::public_commerce_preview::system_price(host, line); }
        receipts(|book| book.observe(session, origin, line));
    }
}

pub fn recent_receipts(host: &dyn ClientHost) -> Option<Vec<String>> {
    let current = receipt_session(host);
    receipts(|book| book.snapshot(current))
}

pub fn reset_receipts() {
    receipts(|book| book.follow(None));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_keeps_unrelated_layers_and_disabled_owners() {
        let preferences = Preferences::default();
        assert!(suppress(true, SIDEBAR, &preferences));
        assert!(!suppress(false, SIDEBAR, &preferences));
        for layer in ["minecraft:chat", "minecraft:tab_list", "other:scoreboard_sidebar"] {
            assert!(!suppress(true, layer, &preferences));
        }
        for custom in [0, 1] {
            for enabled in [0, 1] {
                for hidden in [0, 1] {
                    let raw = format!(r#"{{"schema":1,"values":{{"custom_sidebar":{custom},"enabled":{enabled},"hide_sidebar":{hidden}}}}}"#);
                    let p = Preferences::decode(&raw).unwrap();
                    assert_eq!(suppress(true, SIDEBAR, &p), custom == 1 || (enabled == 1 && hidden == 1));
                }
            }
        }
    }

    #[test]
    fn a_delayed_settings_read_cannot_cross_instance_paths() {
        let mut state = State::default();
        state.observe(PathBuf::from("old/economy"));
        let (sender, receiver) = mpsc::sync_channel(1);
        state.worker = Some((PathBuf::from("old/economy"), receiver));
        state.observe(PathBuf::from("new/economy"));
        sender.send(Preferences::decode(r#"{"schema":1,"values":{"custom_sidebar":0}}"#).unwrap()).unwrap();
        state.poll();
        assert!(state.preferences.flag("custom_sidebar"));
        assert!(state.worker.is_none());
    }

    #[test]
    fn settings_reads_are_bounded_and_preserve_the_existing_decoder() {
        let valid = br#"{"schema":1,"values":{"custom_sidebar":0}}"#;
        assert!(!read_preferences_from(&valid[..]).flag("custom_sidebar"));
        let mut oversized = valid.to_vec();
        oversized.resize(16_384, b' ');
        let mut reader = std::io::Cursor::new(oversized);
        assert!(read_preferences_from(&mut reader).flag("custom_sidebar"));
        assert_eq!(reader.position(), SETTINGS_LIMIT + 1);
        assert!(read_preferences_from(&b"invalid json"[..]).flag("custom_sidebar"));
    }

    const SERVER: ReceiptOrigin = ReceiptOrigin {
        system: true,
        overlay: false,
        sender: 0,
        has_player_message: false,
        has_chat_type: false,
    };

    fn session(account: u128, started: Instant, epoch: u64) -> ReceiptSession {
        ReceiptSession { scope: format!("play.playhorizon.dev#{account:032x}"), started, epoch }
    }

    #[test]
    fn exact_smp_endpoints_only() {
        for address in ["play.playhorizon.dev", "PLAY.playhorizon.dev.:24454", "play.playhorizon.dev:25565"] {
            assert!(official_smp(address), "{address}");
        }
        for address in ["playhorizon.dev", "other.playhorizon.dev", "play.playhorizon.dev:1234",
            "play.playhorizon.dev.example", "play.playhorizon.dev..", "127.0.0.1:25565"] {
            assert!(!official_smp(address), "{address}");
        }
    }

    #[test]
    fn recent_receipts_accept_only_consistent_server_sales_and_deduplicate() {
        let owner = session(1, Instant::now(), 1);
        let mut book = Receipts::default();
        let receipt = "Alex bought your 1 book for 800 coins (24 coins fee, 776 coins net).";
        for origin in [
            ReceiptOrigin { system: false, ..SERVER },
            ReceiptOrigin { overlay: true, ..SERVER },
            ReceiptOrigin { sender: 42, ..SERVER },
            ReceiptOrigin { has_player_message: true, ..SERVER },
            ReceiptOrigin { has_chat_type: true, ..SERVER },
        ] {
            book.observe(owner.clone(), origin, receipt);
        }
        book.observe(owner.clone(), SERVER, "Alex bought your 1 book for 800 coins (24 coins fee, 775 coins net).");
        book.observe(owner.clone(), SERVER, "Listed #10: 1 book for 800 coins (800 each), 1h.");
        book.observe(owner.clone(), SERVER, &format!("\n{receipt}"));
        assert_eq!(book.snapshot(Some(owner.clone())), Some(Vec::new()));
        book.observe(owner.clone(), SERVER, receipt);
        book.observe(owner.clone(), SERVER, &format!(" {receipt} "));
        assert_eq!(book.snapshot(Some(owner)), Some(vec![receipt.to_owned()]));
    }

    #[test]
    fn reconnect_account_and_world_changes_never_reuse_receipts() {
        let now = Instant::now();
        let current = session(1, now, 1);
        let receipt = "Alex bought your 1 book for 800 coins.";
        for next in [session(1, now + Duration::from_secs(1), 1), session(2, now, 1), session(1, now, 2)] {
            let mut book = Receipts::default();
            book.observe(current.clone(), SERVER, receipt);
            assert_eq!(book.snapshot(Some(next.clone())), Some(Vec::new()));
            book.observe(next.clone(), SERVER, receipt);
            assert_eq!(book.snapshot(None), None);
            assert_eq!(book.snapshot(Some(next)), Some(Vec::new()));
        }
    }

    #[test]
    fn receipt_window_keeps_only_recent_distinct_text_in_server_arrival_order() {
        let owner = session(1, Instant::now(), 1);
        let mut book = Receipts::default();
        for index in 0..=RECEIPT_LIMIT {
            book.observe(owner.clone(), SERVER, &format!("Auction #{index} (1 book) sold to Alex for 800 coins."));
        }
        let lines = book.snapshot(Some(owner)).unwrap();
        assert_eq!(lines.len(), RECEIPT_LIMIT);
        assert!(lines[0].starts_with(&format!("Auction #{RECEIPT_LIMIT} ")));
        assert!(lines.last().unwrap().starts_with("Auction #1 "));
    }
}
