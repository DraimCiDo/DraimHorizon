//! Public J menu. Friend actions keep the displayed account/server, UUID and peer key.
use crate::{
    claim_map,
    client_host::RemoteSession,
    client_state,
    language::Language,
    public_chat, public_chat_view, public_relay, public_schematic_panel as plans, public_translation_editor,
    relay_dispatch,
    ui_canvas::Ui,
    ui_style as style,
    visualization,
};
use mod_api::{ClientHost, DrawContext, ScreenView};
use std::{io::{Read, Write}, sync::Mutex, time::Instant};

const ID: &str = "draimhorizon";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    scope: String,
    started: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab { Friends, Requests, Find, Network, Chat, Helpers, Waypoints, MapClaims, Settings, Experiments, Teams, Schematics, Trading, Seed }

impl Tab {
    const ALL: [Self; 13] = [Self::Friends, Self::Requests, Self::Find, Self::Network, Self::Chat, Self::Helpers, Self::Waypoints, Self::MapClaims, Self::Experiments, Self::Teams, Self::Schematics, Self::Trading, Self::Seed];
    fn label(self, l: Language) -> &'static str {
        match self {
            Self::Friends => l.text("Друзья", "Friends"),
            Self::Requests => l.text("Заявки", "Requests"),
            Self::Find => l.text("Поиск", "Find"),
            Self::Network => l.text("Сеть", "Network"),
            Self::Chat => l.text("Чат", "Chat"),
            Self::Helpers => l.text("Помощники", "Helpers"),
            Self::Waypoints => l.text("Точки", "Points"),
            Self::MapClaims => l.text("Карта и приваты", "Map and claims"),
            Self::Settings => l.text("Настройки", "Settings"),
            Self::Experiments => l.text("Эксперименты", "Experiments"),
            Self::Teams => l.text("Команды SMP", "SMP Teams"),
            Self::Schematics => l.text("Схемы", "Schematics"),
            Self::Seed => l.text("Сид", "Seed"),
            Self::Trading => l.text("Торги", "Trading"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FriendAction { Invite, Accept, Decline, Remove }

#[derive(Clone, Debug)]
struct BoundAction {
    stamp: Stamp,
    uuid: u128,
    name: String,
    code: Option<String>,
    action: FriendAction,
}

impl BoundAction {
    fn matches(&self, stamp: &Option<Stamp>, uuid: u128, code: Option<&str>) -> bool {
        stamp.as_ref() == Some(&self.stamp) && uuid == self.uuid && code == self.code.as_deref()
    }
}

#[derive(Clone)]
struct BoundWaypoint { stamp: Stamp, epoch: u64, value: crate::waypoints::Waypoint }
impl BoundWaypoint {
    fn matches(&self, stamp: &Option<Stamp>, epoch: Option<u64>, points: &[crate::waypoints::Waypoint]) -> bool {
        stamp.as_ref() == Some(&self.stamp) && epoch == Some(self.epoch) && points.iter().any(|point| point == &self.value)
    }
}

#[derive(Clone)]
enum Action {
    Tab(Tab), Page(isize), Search, Close, Friend(BoundAction), Relay(bool), Auto(bool),
    Seed(crate::public_seed::Choice, u8, String),
    Prices(crate::public_commerce_preview::Controls, bool),
    TeamDraft(Stamp, &'static str),
    Setting(&'static str, bool), Language(Language), Languages, Confirm(BoundAction), CancelConfirm,
    CreateWaypoint(Stamp, u64), DeleteWaypoint(BoundWaypoint), ConfirmWaypoint(BoundWaypoint),
    EditWaypoint(BoundWaypoint),
    Ore(crate::experimental::Preferences),
    Map(MapChange),
    Share(plans::World, crate::public_share::Action),
    SchematicTools(bool),
    SchematicFiles(plans::World),
    SchematicCreate(plans::World, String),
    SchematicSelect(plans::World, crate::public_schematic_keys::MenuPlacement),
    SchematicTool(plans::World, plans::Tool),
    Click(crate::public_click::Choice, crate::public_click::Change),
}

#[derive(Clone)]
struct Row {
    uuid: u128,
    name: String,
    code: Option<String>,
    online: bool,
    changed: bool,
    incoming: bool,
    outgoing: bool,
}

struct Snapshot {
    stamp: Option<Stamp>,
    smp: bool,
    language: Language,
    rows: Vec<Row>,
    status: String,
    own_code: String,
    connected: bool,
    auto: bool,
    storage: bool,
    settings: public_chat::Settings,
    complete_roster: bool,
    helpers: Option<[bool; 3]>,
    click: Option<crate::public_click::Choice>,
    waypoints: Option<Vec<crate::waypoints::Waypoint>>,
    waypoint_epoch: Option<u64>,
    ore: Option<crate::experimental::Preferences>,
    ore_status: String,
    map: Option<MapSnapshot>,
    schematics: Option<plans::Snapshot>,
    seed: Option<(crate::public_seed::Choice, String)>,
    prices: Option<crate::public_commerce_preview::Controls>,
    receipts: Option<Vec<String>>,
}

struct Menu {
    scope: Option<String>,
    tab: Tab,
    query: String,
    page: usize,
    search: bool,
    schematic_tools: bool,
    schematic_files: bool,
    suspended: bool,
    feedback: String,
    confirm: Option<BoundAction>,
    waypoint_confirm: Option<BoundWaypoint>,
    draft: Option<crate::public_waypoint_editor::Draft>,
    hits: Vec<([f32; 4], Action)>,
}

impl Menu {
    fn new(scope: Option<String>) -> Self {
        Self { scope, tab: Tab::Friends, query: String::new(), page: 0, search: false, schematic_tools: false, schematic_files: false,
            suspended: false, feedback: String::new(), confirm: None, waypoint_confirm: None, draft: None, hits: Vec::new() }
    }
    fn page_by(&mut self, step: isize) {
        self.page = self.page.saturating_add_signed(step);
        self.hits.clear();
    }
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

fn menu<T>(f: impl FnOnce(&mut Option<Menu>) -> T) -> T {
    f(&mut MENU.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn reset() { menu(|m| *m = None); }

fn stamp(host: &dyn ClientHost) -> Option<Stamp> {
    if !host.on(ID) { return None; }
    let server = host.client_session().client_server()?;
    if server.integrated_local { return None; }
    let remote = RemoteSession { address: server.address?.to_owned(), uuid: host.local_player()?.uuid(), name: String::new() };
    client_state::state(|c| (c.scope == remote.scope() && c.own == remote.uuid)
        .then(|| Stamp { scope: c.scope.clone(), started: c.started }))
}

pub fn open(host: &mut dyn ClientHost) -> Option<i32> {
    open_at(host, Tab::Friends)
}

fn open_at(host: &mut dyn ClientHost, tab: Tab) -> Option<i32> {
    if !host.on(ID) { return None; }
    let scope = public_chat::session_scope(&*host);
    // Screen transitions can call other hooks, so no UI lock crosses the host call.
    if host.mod_screen_open(ID) {
        menu(|m| *m = Some(Menu { tab, ..Menu::new(scope) }));
        Some(1)
    } else { None }
}

pub(crate) fn edit_waypoint_from_map(
    host: &dyn ClientHost,
    owner: crate::public_waypoint_editor::Owner,
    original: crate::waypoints::Waypoint,
) -> bool {
    let actual = crate::public_waypoint_editor::owner(host);
    if host.mod_screen() != Some(ID) || actual.as_ref() != Some(&owner)
        || public_translation_editor::is_open()
    {
        return false;
    }
    let draft = crate::public_waypoint_editor::Draft::new(
        owner, Some(original), String::new(), [0.0; 3], String::new(),
    );
    let valid = client_state::state(|c| {
        c.scope == draft.owner.scope && c.started == draft.owner.started
            && c.waypoints.as_ref().is_some_and(|store| draft.current(actual.as_ref(), store))
    });
    if !valid {
        return false;
    }
    let scope = public_chat::session_scope(host);
    menu(|m| *m = Some(Menu { tab: Tab::Waypoints, draft: Some(draft), ..Menu::new(scope) }));
    true
}

pub fn tick(host: &mut dyn ClientHost) {
    let clicked = host.mod_key_mapping(ID, "menu").ok()
        .and_then(|key| key.consume_click(host).ok()).unwrap_or(false);
    if !crate::TEST_PREVIEW && host.mod_key_mapping(ID, "trades").ok()
        .and_then(|key| key.consume_click(host).ok()).unwrap_or(false)
        && host.on(ID) && host.playing() && host.observed_screen_id().is_none()
    {
        open_at(host, Tab::Trading);
    }
    let requested = crate::mod_entry::take_menu_request(host);
    if host.on(ID) && (requested || (clicked && host.playing() && host.observed_screen_id().is_none())) {
        open_at(host, if requested { Tab::Settings } else { Tab::Friends });
    }
    let quick = host.mod_key_mapping(ID, "waypoint").ok()
        .and_then(|key| key.consume_click(host).ok()).unwrap_or(false);
    if quick && host.on(ID) && host.playing() && host.observed_screen_id().is_none()
        && let Some(expected) = stamp(&*host)
        && let Some(epoch) = host.local_player().map(|p| p.entity().epoch().get())
        && open_at(host, Tab::Waypoints).is_some()
    {
        let _ = open_waypoint_editor(&*host, expected, epoch, None);
    }
    let scope = public_chat::session_scope(&*host);
    let invalid = menu(|m| m.as_ref().is_some_and(|m| m.scope != scope || !host.on(ID)));
    if invalid {
        reset();
        if host.mod_screen() == Some(ID) { host.mod_screen_close(ID); }
    }
    let owner = crate::public_waypoint_editor::owner(&*host);
    menu(|m| if let Some(m) = m {
        if m.draft.as_ref().is_some_and(|d| owner.as_ref() != Some(&d.owner)) {
            m.draft = None; m.hits.clear(); m.feedback.clear();
        }
    });
}

pub fn closing(screen: &ScreenView<'_>) {
    if screen.mod_screen == Some(ID) {
        menu(|m| {
            if m.as_ref().is_some_and(|m| !m.suspended) { *m = None; }
        });
    }
}

fn active(host: &dyn ClientHost, screen: &ScreenView<'_>) -> bool {
    host.on(ID) && screen.mod_screen == Some(ID) && !public_translation_editor::is_open()
        && menu(|m| m.as_ref().is_some_and(|m| m.scope == public_chat::session_scope(host)))
}

fn snapshot(host: &dyn ClientHost, tab: Tab) -> Snapshot {
    let settings = public_chat::settings(host);
    let language = settings.language;
    let expected = stamp(host);
    let (roster, complete_roster) = crate::public_session::players(host);
    let helpers = crate::public_inventory_helpers::settings(host);
    let click = crate::public_click::choice(host);
    let waypoint_epoch = host.local_player().map(|p| p.entity().epoch().get());
    let ore = crate::public_ore::settings();
    let ore_status = crate::public_ore::status(language);
    let schematics = (tab == Tab::Schematics).then(|| plans::snapshot(host)).flatten();
    let mut receipts = (tab == Tab::Trading).then(|| crate::public_economy::recent_receipts(host)).flatten();
    let seed = (tab == Tab::Seed && !crate::TEST_PREVIEW).then(|| {
        let scope = client_state::state(|c| c.scope.clone());
        let dim = host.local_player()?.dimension(host)?.to_string();
        (!scope.is_empty()).then(|| (crate::public_seed::choice(&scope), dim))
    }).flatten();
    let prices = receipts.as_mut().and_then(|rows| crate::public_commerce_preview::prices(host, language, rows));
    let map = if tab == Tab::MapClaims {
        map_owner(host).map(|owner| {
            let prefs = crate::public_minimap::preferences(host);
            let enabled = crate::runtime::with_state(|state| state.enabled);
            let visual = owner.remote.as_ref().and_then(|remote| client_state::state(|c| {
                (remote.scope == c.scope && remote.started == c.started && c.visual_writable)
                    .then(|| c.visual.clone())
            }));
            MapSnapshot { owner, prefs, enabled, visual }
        })
    } else { None };
    client_state::state(|c| {
        let current = expected.as_ref().is_some_and(|s| s.scope == c.scope && s.started == c.started);
        let mut rows = Vec::new();
        if current {
            let time = relay_dispatch::now(c);
            if let Some(p) = &mut c.party {
                let friends = p.friends();
                let requests = p.pending(time);
                let listed = |uuid, name: &str| roster.iter().any(|(id, n)| *id == uuid && n.eq_ignore_ascii_case(name));
                let code = |uuid| c.pins.as_ref().and_then(|pins| pins.get(&c.scope, uuid)).map(str::to_owned);
                match tab {
                    Tab::Friends => for f in friends {
                        let key = code(f.uuid);
                        let peers = c.peers.iter().filter(|peer| peer.uuid == f.uuid).collect::<Vec<_>>();
                        let online = c.connected && peers.len() == 1 && key.as_deref() == Some(peers[0].code.as_str())
                            && listed(f.uuid, &peers[0].name);
                        let changed = !peers.is_empty() && (peers.len() != 1 || key.as_deref() != Some(peers[0].code.as_str()));
                        rows.push(Row { uuid: f.uuid, name: f.name, code: key, online, changed, incoming: false, outgoing: false });
                    },
                    Tab::Requests => {
                        for f in requests {
                            let key = c.pending_codes.get(&f.uuid).cloned();
                            let online = c.connected && c.peers.iter().filter(|peer| peer.uuid == f.uuid).count() == 1
                                && c.peers.iter().any(|peer| peer.uuid == f.uuid && key.as_deref() == Some(peer.code.as_str())
                                    && listed(peer.uuid, &peer.name));
                            let changed = c.peers.iter().any(|peer| peer.uuid == f.uuid && key.as_deref() != Some(peer.code.as_str()));
                            rows.push(Row { uuid: f.uuid, name: f.name, code: key, online, changed, incoming: true, outgoing: false });
                        }
                        for peer in c.peers.iter().take(128) {
                            if !rows.iter().any(|row| row.uuid == peer.uuid) && p.awaiting(peer.uuid, time) {
                                rows.push(Row { uuid: peer.uuid, name: peer.name.clone(), code: c.pending_codes.get(&peer.uuid).cloned(),
                                    online: c.connected && listed(peer.uuid, &peer.name), changed: false, incoming: false, outgoing: true });
                            }
                        }
                    }
                    Tab::Find => for (uuid, name) in &roster {
                        if *uuid == c.own { continue; }
                        let peers = c.peers.iter().filter(|peer| peer.uuid == *uuid && peer.name.eq_ignore_ascii_case(name)).collect::<Vec<_>>();
                        let key = (peers.len() == 1 && c.peers.iter().filter(|p| p.uuid == *uuid).count() == 1)
                            .then(|| peers[0].code.clone());
                        let saved = code(*uuid);
                        let changed = saved.as_ref().is_some_and(|old| key.as_ref().is_some_and(|key| key != old));
                        let outgoing = p.awaiting(*uuid, time);
                        if !friends.iter().any(|f| f.uuid == *uuid) {
                            rows.push(Row { uuid: *uuid, name: name.clone(), online: c.connected && key.is_some(), code: key,
                                changed, incoming: false, outgoing });
                        }
                    },
                    _ => {}
                }
            }
        }
        rows.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        Snapshot { stamp: expected.filter(|_| current), smp: public_chat::on_horizon(host), language, rows,
            status: if current && (c.party.is_none() || c.pins.is_none()) {
                language.text("Хранилище друзей недоступно. Проверьте ошибку загрузки.", "Friends storage is unavailable. Check the startup error.").into()
            } else if current { c.network_status.text(language) } else { language.text("Войдите на сервер; ожидается профиль игрока.", "Join a server; waiting for your player profile.").into() },
            own_code: if current { c.own_code.clone() } else { String::new() },
            connected: current && c.connected, auto: c.auto_relay, storage: current && c.party.is_some() && c.pins.is_some(),
            waypoints: current.then(|| c.waypoints.as_ref().map(|store| store.all(&c.scope).into_iter().cloned().collect())).flatten(),
            settings, complete_roster, helpers, click, waypoint_epoch, ore, ore_status, map, schematics, seed, prices, receipts }
    })
}

fn button(ui: &mut Ui<'_>, hits: &mut Vec<([f32; 4], Action)>, rect: [f32; 4], label: &str,
          selected: bool, mouse: [f32; 2], action: Option<Action>) {
    ui.button(rect, label, selected, mouse);
    if let Some(action) = action { hits.push((rect, action)); }
}

fn paint(m: &mut Menu, s: &Snapshot, ui: &mut Ui<'_>, mouse: [f32; 2]) {
    let [width, height] = ui.canvas.size();
    let l = s.language;
    m.hits.clear();
    ui.rect([0.0, 0.0, width, height], 0xc0080d14);
    if width < 240.0 || height < 200.0 {
        ui.text(l.text("Уменьшите масштаб GUI. Esc: закрыть", "Reduce GUI scale. Esc: close"), [4.0, 8.0], style::TEXT, 1.0);
        return;
    }
    if let Some(draft) = &mut m.draft { draft.paint(ui, l, mouse); return; }
    let w = (width - 16.0).min(720.0);
    let x = ((width - w) * 0.5).floor();
    ui.rounded([x, 8.0, w, height - 16.0], 7.0, 0xf6000000 | style::BACKGROUND);
    ui.text(if crate::TEST_PREVIEW { "DraimHorizon Preview" } else { "DraimHorizon" }, [x + 8.0, 16.0], style::TEXT, 1.0);
    button(ui, &mut m.hits, [x + w - 64.0, 12.0, 56.0, 16.0], l.text("Закрыть", "Close"), false, mouse, Some(Action::Close));
    if let Some(action) = &m.confirm {
        let left = x + 8.0;
        let inner = w - 16.0;
        for (i, text) in [
            l.text("Подтвердите дружбу", "Confirm friendship"),
            action.name.as_str(),
            action.code.as_deref().unwrap_or(""),
            l.text("Обмен координатами и здоровьем.", "Share position and health."),
            l.text("Друзья видят общие приваты.", "Friends can see shared claims."),
            l.text("Сверьте код с игроком.", "Compare codes with the player."),
        ].into_iter().enumerate() {
            ui.text(&ui.clip(text, inner), [left, 58.0 + i as f32 * 16.0], style::TEXT, 1.0);
        }
        button(ui, &mut m.hits, [left, height - 42.0, (inner - 4.0) * 0.5, 20.0], l.text("Подтвердить", "Confirm"), false, mouse, Some(Action::Confirm(action.clone())));
        button(ui, &mut m.hits, [left + (inner + 4.0) * 0.5, height - 42.0, (inner - 4.0) * 0.5, 20.0], l.text("Отмена", "Cancel"), false, mouse, Some(Action::CancelConfirm));
        return;
    }
    if let Some(action) = &m.waypoint_confirm {
        let left = x + 8.0;
        let inner = w - 16.0;
        for (i, text) in [l.text("Удалить точку?", "Delete waypoint?"), action.value.name.as_str(), action.value.dimension.as_str()].into_iter().enumerate() {
            ui.text(&ui.clip(text, inner), [left, 58.0 + i as f32 * 16.0], style::TEXT, 1.0);
        }
        button(ui, &mut m.hits, [left, height - 42.0, (inner - 4.0) * 0.5, 20.0], l.text("Удалить", "Delete"), false, mouse, Some(Action::ConfirmWaypoint(action.clone())));
        button(ui, &mut m.hits, [left + (inner + 4.0) * 0.5, height - 42.0, (inner - 4.0) * 0.5, 20.0], l.text("Отмена", "Cancel"), false, mouse, Some(Action::CancelConfirm));
        return;
    }
    let accent = ui.prefs.accent.color();
    let gear = [x + w - 88.0, 12.0, 20.0, 16.0];
    button(ui, &mut m.hits, gear, "", m.tab == Tab::Settings, mouse, Some(Action::Tab(Tab::Settings)));
    ui.icon(style::Icon::Settings, [gear[0] + 4.0, 14.0, 12.0, 12.0], accent);
    let tab_count = Tab::ALL.len() - 2 * usize::from(crate::TEST_PREVIEW);
    let (left, inner, mut top) = if w >= 424.0 && height >= 252.0 {
        ui.rounded([x + 6.0, 34.0, 128.0, height - 48.0], 5.0, 0xff000000 | style::SURFACE);
        use style::Icon;
        let icons = [Icon::People, Icon::Clock, Icon::Search, Icon::Signal, Icon::Chat, Icon::Shield, Icon::Pin, Icon::Map, Icon::Gauge, Icon::People, Icon::FileBox, Icon::Coins, Icon::Map];
        let step = ((height - 55.0) / tab_count as f32).min(24.0);
        for (i, (tab, icon)) in Tab::ALL.into_iter().take(tab_count).zip(icons).enumerate() {
            let y = 40.0 + i as f32 * step;
            let rect = [x + 10.0, y, 120.0, step - 2.0];
            if m.tab == tab || style::contains(rect, mouse) {
                ui.rounded(rect, 4.0, 0xff000000 | style::RAISED);
            }
            let color = if m.tab == tab { accent } else { style::MUTED };
            ui.icon(icon, [rect[0] + 6.0, y + 4.0, 12.0, 12.0], color);
            ui.text(&ui.clip(tab.label(l), 92.0), [rect[0] + 23.0, y + 6.0], color, 1.0);
            m.hits.push((rect, Action::Tab(tab)));
        }
        ui.text(m.tab.label(l), [x + 146.0, 42.0], accent, 1.0);
        (x + 146.0, w - 160.0, 64.0)
    } else {
        let columns = tab_count.div_ceil(2);
        let tab_width = (w - 16.0) / columns as f32;
        for (i, tab) in Tab::ALL.into_iter().take(tab_count).enumerate() {
            let name = if tab == Tab::Schematics { l.text("Схемы", "Plans") } else { tab.label(l) };
            let label = ui.clip(name, tab_width - 4.0);
            button(ui, &mut m.hits, [x + 8.0 + (i % columns) as f32 * tab_width, 32.0 + (i / columns) as f32 * 22.0, tab_width - 2.0, 18.0], &label, m.tab == tab, mouse, Some(Action::Tab(tab)));
        }
        (x + 8.0, w - 16.0, 80.0)
    };
    if m.tab == Tab::Find {
        button(ui, &mut m.hits, [left, top, inner, 18.0], &format!("{}: {}{}", l.text("Имя", "Name"), m.query, if m.search { "_" } else { "" }), m.search, mouse, Some(Action::Search));
        top += 22.0;
    }
    let footer = height - 48.0;
    if m.tab == Tab::Settings {
        button(ui, &mut m.hits, [left, top, inner, 20.0], &format!("Language / Язык: {}", l.code().to_ascii_uppercase()), false, mouse, Some(Action::Language(l.other())));
        for (i, tab) in [Tab::Chat, Tab::Helpers, Tab::Network].into_iter().enumerate() {
            button(ui, &mut m.hits, [left, top + 24.0 * (i + 1) as f32, inner, 20.0], tab.label(l), false, mouse, Some(Action::Tab(tab)));
        }
    } else if m.tab == Tab::Teams {
        let Some(stamp) = s.stamp.as_ref().filter(|_| s.smp) else {
            ui.text(l.text("Доступно на Horizon SMP", "Available on Horizon SMP"), [left, top], style::MUTED, 1.0);
            return;
        };
        let hint = l.text("Проверьте команду в чате перед отправкой.", "Review the command in chat before sending.");
        ui.text(&ui.clip(hint, inner), [left, top], style::MUTED, 1.0);
        let half = inner * 0.5;
        let step = ((height - top - 34.0) / 4.0).clamp(16.0, 24.0);
        for (i, shortcut) in crate::runtime::TEAM_SHORTCUTS.iter().enumerate() {
            let label = ui.clip(l.text(shortcut.ru, shortcut.en), half - 12.0);
            let rect = [left + (i % 2) as f32 * half, top + 16.0 + (i / 2) as f32 * step, half - 3.0, step - 2.0];
            button(ui, &mut m.hits, rect, &label, false, mouse, Some(Action::TeamDraft(stamp.clone(), shortcut.draft)));
        }
    } else if m.tab == Tab::Waypoints {
        let Some(points) = &s.waypoints else {
            ui.text(&ui.clip(l.text("Хранилище точек недоступно.", "Waypoint storage unavailable."), inner), [left, top], style::MUTED, 1.0);
            return;
        };
        let label = ui.clip(&format!("{}: {}{}", l.text("Имя", "Name"), m.query, if m.search { "_" } else { "" }), inner - 72.0);
        button(ui, &mut m.hits, [left, top, inner - 64.0, 20.0], &label, m.search, mouse, Some(Action::Search));
        button(ui, &mut m.hits, [left + inner - 60.0, top, 60.0, 20.0], l.text("Здесь", "Here"), false, mouse,
            s.stamp.as_ref().zip(s.waypoint_epoch).filter(|_| points.len() < crate::waypoints::MAX_WAYPOINTS_PER_SERVER).map(|(stamp, epoch)| Action::CreateWaypoint(stamp.clone(), epoch)));
        top += 24.0;
        let per_page = ((footer - top) / 24.0).floor().max(1.0) as usize;
        let pages = points.len().div_ceil(per_page).max(1);
        m.page = m.page.min(pages - 1);
        if points.is_empty() {
            ui.text(&ui.clip(l.text("Нажмите «Здесь», чтобы добавить точку.", "Choose Here to add a waypoint."), inner), [left, top + 5.0], style::MUTED, 1.0);
        }
        for point in points.iter().skip(m.page * per_page).take(per_page) {
            if let Some((stamp, epoch)) = s.stamp.as_ref().zip(s.waypoint_epoch) {
                m.hits.push(([left, top, inner - 60.0, 22.0], Action::EditWaypoint(BoundWaypoint { stamp: stamp.clone(), epoch, value: point.clone() })));
            }
            ui.text(&ui.clip(&point.name, inner - 60.0), [left, top + 2.0], point.color, 1.0);
            let [px, py, pz] = point.position.map(|v| v.floor() as i64);
            ui.text(&ui.clip(&format!("{} · {px} {py} {pz}", point.dimension), inner - 60.0), [left, top + 12.0], style::MUTED, 1.0);
            button(ui, &mut m.hits, [left + inner - 56.0, top + 1.0, 56.0, 20.0], l.text("Удалить", "Delete"), false, mouse,
                s.stamp.as_ref().zip(s.waypoint_epoch).map(|(stamp, epoch)| Action::DeleteWaypoint(BoundWaypoint { stamp: stamp.clone(), epoch, value: point.clone() })));
            top += 24.0;
        }
        button(ui, &mut m.hits, [left, footer + 2.0, 48.0, 18.0], "<", false, mouse, (m.page > 0).then_some(Action::Page(-1)));
        ui.text(&format!("{}/{}", m.page + 1, pages), [left + 56.0, footer + 7.0], style::MUTED, 1.0);
        button(ui, &mut m.hits, [left + inner - 48.0, footer + 2.0, 48.0, 18.0], ">", false, mouse, (m.page + 1 < pages).then_some(Action::Page(1)));
    } else if matches!(m.tab, Tab::Friends | Tab::Requests | Tab::Find) {
        let query = m.query.to_ascii_lowercase();
        let rows = s.rows.iter().filter(|row| m.tab != Tab::Find || row.name.to_ascii_lowercase().contains(&query)).collect::<Vec<_>>();
        let capacity = ((footer - top - 4.0) / 44.0).floor().max(1.0) as usize;
        let pages = rows.len().div_ceil(capacity).max(1);
        m.page = m.page.min(pages - 1);
        if !s.storage {
            ui.text(&ui.clip(&s.status, inner), [left, top], style::MUTED, 1.0);
        } else if rows.is_empty() {
            let text = match m.tab {
                Tab::Friends => l.text("Пока нет друзей. Откройте Поиск.", "No friends yet. Open Find player."),
                Tab::Requests => l.text("Нет текущих заявок.", "No current requests."),
                _ => l.text("Совпадений нет.", "No matches."),
            };
            ui.text(&ui.clip(text, inner), [left, top], style::MUTED, 1.0);
        }
        for row in rows.into_iter().skip(m.page * capacity).take(capacity) {
            ui.fill([left, top, inner, 40.0], 0xff151a26);
            ui.text(&ui.clip(&row.name, inner - 112.0), [left + 4.0, top + 3.0], style::TEXT, 1.0);
            let status = if row.changed { l.text("Ключ изменился", "Identity changed") }
                else if row.outgoing { l.text("Заявка отправлена", "Request sent") }
                else if row.incoming { l.text("Входящая заявка", "Incoming request") }
                else if row.online { l.text("В сети", "Online") } else { l.text("Не в relay", "Offline in relay") };
            ui.text(&ui.clip(status, inner - 8.0), [left + 4.0, top + 16.0], if row.changed { style::BAD } else { style::MUTED }, 1.0);
            ui.text(&ui.clip(row.code.as_deref().unwrap_or("—"), inner - 8.0), [left + 4.0, top + 28.0], style::MUTED, 1.0);
            let bind = |action| s.stamp.as_ref().map(|stamp| Action::Friend(BoundAction { stamp: stamp.clone(), uuid: row.uuid, name: row.name.clone(), code: row.code.clone(), action }));
            let right = left + inner - 104.0;
            if m.tab == Tab::Friends {
                button(ui, &mut m.hits, [right, top + 2.0, 100.0, 12.0], l.text("Удалить", "Remove"), false, mouse, bind(FriendAction::Remove));
            } else if row.incoming && row.online {
                button(ui, &mut m.hits, [right, top + 2.0, 48.0, 12.0], l.text("Принять", "Accept"), false, mouse, bind(FriendAction::Accept));
                button(ui, &mut m.hits, [right + 52.0, top + 2.0, 48.0, 12.0], l.text("Отказ", "Decline"), false, mouse, bind(FriendAction::Decline));
            } else if m.tab == Tab::Find && row.online && !row.changed && !row.outgoing {
                button(ui, &mut m.hits, [right, top + 2.0, 100.0, 12.0], l.text("Пригласить", "Invite"), false, mouse, bind(FriendAction::Invite));
            }
            top += 44.0;
        }
        button(ui, &mut m.hits, [left, footer, 30.0, 16.0], "", false, mouse, Some(Action::Page(-1)));
        ui.icon(style::Icon::Back, [left + 10.0, footer + 3.0, 10.0, 10.0], style::TEXT);
        ui.text(&format!("{}/{}", m.page + 1, pages), [left + 36.0, footer + 4.0], style::MUTED, 1.0);
        button(ui, &mut m.hits, [left + inner - 30.0, footer, 30.0, 16.0], "", false, mouse, Some(Action::Page(1)));
        ui.icon(style::Icon::Next, [left + inner - 20.0, footer + 3.0, 10.0, 10.0], style::TEXT);
        let hint = if m.tab == Tab::Find {
            if s.complete_roster { l.text("Поиск по полному списку сервера.", "Searching the complete server list.") }
            else { l.text("Неполный список: до 80 игроков; ожидается снимок сервера.", "Partial list: up to 80 players; waiting for server snapshot.") }
        }
            else { l.text("Дружба разрешает обмен данными. Удаление отзывает доступ.", "Friendship permits sharing. Remove revokes access.") };
        ui.text(&ui.clip(hint, inner), [left, footer + 19.0], style::MUTED, 1.0);
    } else if m.tab == Tab::Network {
        ui.text(&ui.clip(&s.status, inner), [left, top], if s.connected { style::GOOD } else { style::TEXT }, 1.0);
        ui.text(l.text("Ваш код", "Your code"), [left, top + 14.0], style::MUTED, 1.0);
        ui.text(&s.own_code, [left, top + 28.0], style::MUTED, 1.0);
        top += 44.0;
        button(ui, &mut m.hits, [left, top, inner, 20.0], l.text("Повторить подключение", "Retry connection"), false, mouse, s.stamp.as_ref().map(|_| Action::Relay(true)));
        button(ui, &mut m.hits, [left, top + 24.0, inner, 20.0], l.text("Отключить relay", "Disconnect relay"), false, mouse, s.stamp.as_ref().map(|_| Action::Relay(false)));
        button(ui, &mut m.hits, [left, top + 48.0, inner, 20.0], &format!("{}: {}", l.text("Автоподключение", "Auto-connect"), on_off(l, s.auto)), s.auto, mouse, Some(Action::Auto(!s.auto)));
    } else if m.tab == Tab::Schematics {
        paint_schematics(m, s.schematics.as_ref(), ui, mouse, l, [left, top, inner, footer]);
    } else if m.tab == Tab::Seed {
        let Some((c, dim)) = &s.seed else {
            ui.text(l.text("Войдите в мир.", "Join a world."), [left, top], style::MUTED, 1.);
            return;
        };
        let input = format!("{}: {}{}", l.text("Сид", "Seed"), m.query, if m.search { "_" } else { "" });
        button(ui, &mut m.hits, [left, top, inner-68., 18.], &ui.clip(&input, inner-76.), m.search, mouse, Some(Action::Search));
        let apply = if m.query.is_empty() { l.text("Сброс", "Clear") } else { l.text("Задать", "Apply") };
        button(ui, &mut m.hits, [left+inner-64., top, 64., 18.], apply, false, mouse, Some(Action::Seed(c.clone(), 0, m.query.clone())));
        if c.seed.is_some() {
            let name = format!("{}: {}", l.text("Кандидаты", "Candidates"), crate::public_seed::label(c, dim, l));
            button(ui, &mut m.hits, [left, top+21., inner, 18.], &ui.clip(&name, inner-8.), false, mouse, Some(Action::Seed(c.clone(), 1, String::new())));
            let label = format!("{}: {}", l.text("Делиться сидом и точками", "Share seed and POIs"), on_off(l, c.sharing));
            button(ui, &mut m.hits, [left, top+42., inner, 18.], &label, c.sharing, mouse, Some(Action::Seed(c.clone(), 2, String::new())));
            ui.text(&ui.clip(l.text("M · СКМ — отметить находку", "M · Middle click to mark found"), inner), [left, top+64.], style::MUTED, 1.);
        } else {
            ui.text(&ui.clip(l.text("Только для текущего сеанса.", "Current session only."), inner), [left, top+24.], style::MUTED, 1.);
        }
    } else if m.tab == Tab::Trading {
        if let Some(c) = &s.prices {
            let w = (inner - 4.0) * 0.5;
            let label = if c.running { l.text("Остановить", "Stop") } else { l.text("Цены /worth ×8", "Check /worth ×8") };
            button(ui, &mut m.hits, [left, top, w, 18.0], label, c.running, mouse, Some(Action::Prices(c.clone(), false)));
            button(ui, &mut m.hits, [left+w+4.0, top, w, 18.0], &format!("HUD: {}", on_off(l, c.hud)), c.hud, mouse, Some(Action::Prices(c.clone(), true)));
            top += 22.0;
        }
        paint_receipts(m, s.receipts.as_deref(), ui, mouse, l, [left, top, inner, footer]);
    } else if m.tab == Tab::MapClaims {
        map_panel(m, s.map.as_ref(), ui, [left, top, inner, footer], l, mouse);
    } else if m.tab == Tab::Experiments {
        let Some(p) = s.ore else {
            ui.text(&ui.clip(l.text("Загрузка настроек…", "Loading settings…"), inner), [left, top], style::MUTED, 1.0);
            return;
        };
        ui.text(&ui.clip(&s.ore_status, inner), [left, top], style::MUTED, 1.0);
        top += 14.0;
        let allowed = crate::experimental::Preferences { allowed: !p.allowed, ..p };
        button(ui, &mut m.hits, [left, top, inner, 20.0], &format!("{}: {}", l.text("Подсветка руд (O)", "Ore highlight (O)"), on_off(l, p.allowed)), p.allowed, mouse, Some(Action::Ore(allowed)));
        top += 24.0;
        let half = (inner - 4.0) * 0.5;
        let lines = ((footer - top - 4.0) / 22.0).floor().max(1.0) as usize;
        let capacity = lines * 2;
        let kinds = crate::experimental::ORES.len();
        let pages = kinds.div_ceil(capacity).max(1);
        m.page = m.page.min(pages - 1);
        for (i, kind) in (0..kinds).skip(m.page * capacity).take(capacity).enumerate() {
            let ore = &crate::experimental::ORES[kind];
            let on = p.includes(kind);
            let next = crate::experimental::Preferences { ores: p.ores ^ (1 << kind), ..p };
            let label = format!("{}: {}", l.text(ore.label, ore.label_en), on_off(l, on));
            button(ui, &mut m.hits, [left + (i % 2) as f32 * (half + 4.0), top + (i / 2) as f32 * 22.0, half, 20.0], &label, on, mouse, Some(Action::Ore(next)));
        }
        button(ui, &mut m.hits, [left, footer, 30.0, 16.0], "", false, mouse, Some(Action::Page(-1)));
        ui.icon(style::Icon::Back, [left + 10.0, footer + 3.0, 10.0, 10.0], style::TEXT);
        ui.text(&format!("{}/{}", m.page + 1, pages), [left + 36.0, footer + 4.0], style::MUTED, 1.0);
        button(ui, &mut m.hits, [left + inner - 30.0, footer, 30.0, 16.0], "", false, mouse, Some(Action::Page(1)));
        ui.icon(style::Icon::Next, [left + inner - 20.0, footer + 3.0, 10.0, 10.0], style::TEXT);
        ui.text(&ui.clip(l.text("Только загруженные чанки; прогноз по сиду на Sunrise недоступен.", "Loaded chunks only; seed prediction is not available on Sunrise."), inner), [left, footer + 19.0], style::MUTED, 1.0);
    } else if m.tab == Tab::Helpers {
        if let Some([totem, fill, vines]) = s.helpers {
            let step = if height < 220.0 { 21.0 } else { 24.0 };
            for (i, (key, name, on)) in [
                ("auto_totem", l.text("Авто-тотем", "Auto Totem"), totem),
                ("auto_fill", l.text("Пополнение стека", "Hotbar refill"), fill),
                ("protect_glow_berries", l.text("Защита светящихся ягод", "Protect glow berries"), vines),
            ].into_iter().enumerate() {
                button(ui, &mut m.hits, [left, top + i as f32 * step, inner, 20.0],
                    &format!("{name}: {}", on_off(l, on)), on, mouse, Some(Action::Setting(key, !on)));
            }
            if let Some(c) = s.click {
                use crate::public_click::Change;
                let half = (inner - 4.0) * 0.5;
                let y = top + 3.0 * step;
                button(ui, &mut m.hits, [left, y, inner, 20.0],
                    &format!("{}: {}", l.text("Авто-клик", "Auto Click"), on_off(l, c.enabled)), c.enabled, mouse,
                    Some(Action::Click(c, Change::Toggle)));
                let side = if c.right { l.text("ПКМ", "Right click") } else { l.text("ЛКМ", "Left click") };
                button(ui, &mut m.hits, [left, y + step, half, 20.0], side, false, mouse, Some(Action::Click(c, Change::Button)));
                button(ui, &mut m.hits, [left + half + 4.0, y + step, half, 20.0],
                    &crate::autoclick::label(c.rate, l == Language::Russian), false, mouse, Some(Action::Click(c, Change::Rate)));
            }
        } else {
            ui.text(&ui.clip(l.text("Загрузка настроек…", "Loading settings…"), inner), [left, top], style::MUTED, 1.0);
        }
    } else {
        let step = ((height - 16.0 - top - 20.0) / 4.0).clamp(20.0, 24.0);
        for (i, (key, name, on)) in [
            ("chat_modern", l.text("Карточки чата", "Chat cards"), s.settings.modern),
            ("chat_translate", l.text("Перевод входящих", "Incoming translation"), s.settings.translate),
            ("chat_outgoing_en", l.text("Перевод исходящих", "Outgoing translation"), s.settings.outgoing_enabled),
        ].into_iter().enumerate() {
            button(ui, &mut m.hits, [left, top + i as f32 * step, inner, 20.0], &format!("{name}: {}", on_off(l, on)), on, mouse, Some(Action::Setting(key, !on)));
        }
        button(ui, &mut m.hits, [left, top + 3.0 * step, inner, 20.0], l.text("Языки перевода", "Translation languages"), false, mouse, Some(Action::Languages));
        button(ui, &mut m.hits, [left, top + 4.0 * step, inner, 20.0], &format!("Language / Язык: {}", l.code().to_ascii_uppercase()), false, mouse, Some(Action::Language(l.other())));
    }
    if !m.feedback.is_empty() {
        ui.tooltip(&m.feedback, [left, height - 54.0]);
    }
}

fn paint_receipts(
    m: &mut Menu,
    receipts: Option<&[String]>,
    ui: &mut Ui<'_>,
    mouse: [f32; 2],
    l: Language,
    rect: [f32; 4],
) {
    let [left, top, inner, footer] = rect;
    let hint = l.text("Покупка / продажа за шт. · Чеки", "Buy / sell per item · Receipts");
    let unavailable = l.text("Доступно на Horizon SMP.", "Available on Horizon SMP.");
    let empty = l.text("Откройте /market или запросите /worth.", "Open /market or request /worth.");
    let Some(rows) = receipts.filter(|rows| !rows.is_empty()) else {
        ui.text(&ui.clip(if receipts.is_some() { empty } else { unavailable }, inner),
            [left, top], style::MUTED, 1.0);
        return;
    };
    ui.text(&ui.clip(hint, inner), [left, top], style::MUTED, 1.0);
    let list_top = top + 16.0;
    let capacity = ((footer - list_top) / 18.0).floor().max(1.0) as usize;
    let pages = rows.len().div_ceil(capacity);
    m.page = m.page.min(pages - 1);
    let mut selected = None;
    for (index, line) in rows.iter().skip(m.page * capacity).take(capacity).enumerate() {
        let row = [left, list_top + 18.0 * index as f32, inner, 16.0];
        let hovered = style::contains(row, mouse);
        if hovered {
            selected = Some(line);
        }
        ui.rounded(row, 3.0, 0xff000000 | if hovered { style::RAISED } else { style::SURFACE });
        ui.text(&ui.clip(line, inner - 10.0), [left + 5.0, row[1] + 4.0], style::TEXT, 1.0);
    }
    if m.page > 0 {
        button(ui, &mut m.hits, [left, footer, 30.0, 16.0], "", false, mouse, Some(Action::Page(-1)));
        ui.icon(style::Icon::Back, [left + 10.0, footer + 3.0, 10.0, 10.0], style::TEXT);
    }
    ui.text(&format!("{}/{}", m.page + 1, pages), [left + 36.0, footer + 4.0], style::MUTED, 1.0);
    if m.page + 1 < pages {
        button(ui, &mut m.hits, [left + inner - 30.0, footer, 30.0, 16.0], "", false, mouse, Some(Action::Page(1)));
        ui.icon(style::Icon::Next, [left + inner - 20.0, footer + 3.0, 10.0, 10.0], style::TEXT);
    }
    if let Some(line) = selected {
        let max_width = inner - 10.0;
        let mut remaining = line.as_str();
        let mut detail = Vec::new();
        let lines = ((footer - list_top - 8.0) / 12.0).floor().clamp(1.0, 5.0) as usize;
        for index in 0..lines {
            if remaining.is_empty() { break; }
            if index + 1 == lines {
                detail.push(ui.clip(remaining, max_width));
                break;
            }
            let end = remaining.char_indices()
                .map(|(index, ch)| index + ch.len_utf8())
                .take_while(|&end| ui.width(&remaining[..end]) <= max_width)
                .last().unwrap_or(0);
            if end == 0 { break; }
            let limit = if end == remaining.len() {
                end
            } else {
                remaining[..end].rfind(char::is_whitespace).filter(|&index| index > 0).unwrap_or(end)
            };
            let (part, rest) = remaining.split_at(limit);
            detail.push(part.to_owned());
            remaining = rest.trim_start();
        }
        let total_height = 8.0 + detail.len() as f32 * 12.0;
        let detail_top = (mouse[1] - total_height - 5.0).max(list_top);
        ui.rounded([left, detail_top, inner, total_height], 3.0, 0xff000000 | style::BACKGROUND);
        for (index, line) in detail.iter().enumerate() {
            ui.text(line, [left + 5.0, detail_top + 4.0 + 12.0 * index as f32], style::TEXT, 1.0);
        }
    }
}

fn paint_schematics(
    m: &mut Menu, panel: Option<&plans::Snapshot>, ui: &mut Ui<'_>, mouse: [f32; 2],
    l: Language, [left, top, inner, footer]: [f32; 4],
) {
    let Some(panel) = panel else {
        ui.text(l.text("Войдите в мир.", "Join a world."), [left, top], style::MUTED, 1.0);
        return;
    };
    let files_available = !crate::TEST_PREVIEW && panel.world.placement_scope().is_some();
    let cols = if files_available { 3.0 } else { 2.0 };
    let width = (inner - (cols - 1.0) * 4.0) / cols;
    for (i, (name, tools)) in [(l.text("Размещения", "Placements"), false), (l.text("Инструменты", "Tools"), true)].into_iter().enumerate() {
        button(ui, &mut m.hits, [left + i as f32 * (width + 4.0), top, width, 18.0], name,
            !m.schematic_files && m.schematic_tools == tools, mouse, Some(Action::SchematicTools(tools)));
    }
    if files_available {
        button(ui, &mut m.hits, [left + 2.0 * (width + 4.0), top, width, 18.0],
            l.text("Файлы", "Files"), m.schematic_files, mouse, Some(Action::SchematicFiles(panel.world.clone())));
    }
    let top = top + 22.0;
    let rows = if m.schematic_files && files_available {
        match &panel.files {
            plans::Files::Ready(files) if !files.is_empty() => files.iter().map(|file| (
                format!("{} · {}", l.text("Разместить у ног", "Save at feet"), plans::label(file)),
                false, Some(Action::SchematicCreate(panel.world.clone(), file.clone())),
            )).collect(),
            files => {
                let text = match files {
                    plans::Files::Idle => l.text("Нажмите «Файлы» для обновления.", "Click Files to refresh."),
                    plans::Files::Loading => l.text("Читаю папку схем…", "Scanning the schematics folder…"),
                    plans::Files::Failed => l.text("Папка недоступна или содержит больше 256 записей.",
                        "The folder is unavailable or has more than 256 entries."),
                    plans::Files::Ready(_) => l.text("Нет локальных .litematic. Сохраните выделение или добавьте файл в папку schematics.",
                        "No local .litematic files. Save a selection or add the file to the schematics folder."),
                };
                ui.text(&ui.clip(text, inner), [left, top], style::MUTED, 1.0);
                return;
            }
        }
    } else if m.schematic_tools {
        let action = |tool| Some(Action::SchematicTool(panel.world.clone(), tool));
        let mut tools = vec![
            (l.text("Состояние проекции", "Preview status").into(), false, panel.selected.clone().and_then(|key| action(plans::Tool::Preview(key)))),
            (l.text("Сверить выбранную схему", "Verify selected schematic").into(), false, panel.selected.clone().and_then(|key| action(plans::Tool::Verify(key)))),
            (l.text("Первый угол здесь", "Set first corner here").into(), false, action(plans::Tool::FirstCorner)),
            (l.text("Второй угол здесь", "Set second corner here").into(), false, action(plans::Tool::SecondCorner)),
            (l.text("Сохранить выделение", "Save selection").into(), false, action(plans::Tool::Capture)),
            (l.text("Папки для картин", "Map Art folders").into(), false, action(plans::Tool::MapArtFolders)),
        ];
        tools.extend(crate::public_share::rows(&panel.world, panel.selected.clone(), l).into_iter()
            .map(|(text, action)| (text, false, Some(Action::Share(panel.world.clone(), action)))));
        tools
    } else {
        let Some(placements) = panel.placements.as_ref() else {
            let message = if panel.world.placement_scope().is_some() {
                l.text("Ожидаем список сохранённых схем.", "Waiting for saved placements.")
            } else {
                l.text("Одиночные размещения доступны в Sunrise Full.", "Single-player placements require Sunrise Full.")
            };
            ui.text(&ui.clip(message, inner), [left, top], style::MUTED, 1.0);
            return;
        };
        if placements.is_empty() {
            ui.text(&ui.clip(l.text("Нет видимых размещений в этом мире.", "No visible saved placements in this world."), inner), [left, top], style::MUTED, 1.0);
            return;
        }
        placements.iter().map(|p| {
            let [x, y, z] = p.value.origin;
            let name = plans::label(&p.value.file);
            (format!("{x}, {y}, {z} · {name}"), p.selected,
                Some(Action::SchematicSelect(panel.world.clone(), p.clone())))
        }).collect()
    };
    let capacity = ((footer - top) / 20.0).floor().max(1.0) as usize;
    let pages = rows.len().div_ceil(capacity).max(1);
    m.page = m.page.min(pages - 1);
    for (i, (text, selected, action)) in rows.into_iter().skip(m.page * capacity).take(capacity).enumerate() {
        let text = ui.clip(&text, inner - 10.0);
        button(ui, &mut m.hits, [left, top + i as f32 * 20.0, inner, 18.0], &text, selected, mouse, action);
    }
    if pages > 1 {
        button(ui, &mut m.hits, [left, footer, 30.0, 16.0], "", false, mouse,
            (m.page > 0).then_some(Action::Page(-1)));
        ui.icon(style::Icon::Back, [left + 10.0, footer + 3.0, 10.0, 10.0], style::TEXT);
        ui.text(&format!("{}/{}", m.page + 1, pages), [left + 36.0, footer + 4.0], style::MUTED, 1.0);
        button(ui, &mut m.hits, [left + inner - 30.0, footer, 30.0, 16.0], "", false, mouse,
            (m.page + 1 < pages).then_some(Action::Page(1)));
        ui.icon(style::Icon::Next, [left + inner - 20.0, footer + 3.0, 10.0, 10.0], style::TEXT);
    }
    let hint = if m.schematic_files && files_available {
        l.text("Сохранить проекцию, не ставя блоки. Нажмите «Файлы» для обновления.",
            "Save a preview without placing blocks. Click Files to refresh.")
    } else if m.schematic_tools {
        l.text("Картинка → черновик: /horizonmapart generate <имя файла>", "Image to draft: /horizonmapart generate <filename>")
    } else {
        l.text("Повторный выбор скрывает схему и её HUD.", "Select again to clear the placement and HUD.")
    };
    ui.text(&ui.clip(hint, inner), [left, footer + 18.0], style::MUTED, 1.0);
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MapOwner {
    account: u128,
    epoch: u64,
    dimension: String,
    remote: Option<Stamp>,
}

fn map_owner(host: &dyn ClientHost) -> Option<MapOwner> {
    if !host.on(ID) { return None; }
    let player = host.local_player()?;
    let server = host.client_session().client_server()?;
    let remote = if server.integrated_local { None } else { Some(stamp(host)?) };
    Some(MapOwner {
        account: player.uuid(),
        epoch: player.entity().epoch().get(),
        dimension: player.dimension(host)?.to_string(),
        remote,
    })
}

struct MapSnapshot {
    owner: MapOwner,
    prefs: claim_map::Preferences,
    enabled: bool,
    visual: Option<visualization::Settings>,
}

#[derive(Clone)]
enum MapChange {
    Preference(MapOwner, claim_map::Preferences, claim_map::Preferences),
    Enabled(MapOwner, bool),
    Visual(MapOwner, visualization::Settings, visualization::Settings),
}

fn change_map(host: &dyn ClientHost, change: MapChange) -> Result<(), String> {
    use crate::public_minimap::PreferencesError;
    let l = public_chat::settings(host).language;
    let changed = || l.text("Мир или настройки изменились. Повторите выбор.", "The world or settings changed. Select again.").to_owned();
    let failed = || l.text("Не удалось сохранить настройку. Прежнее значение сохранено.", "Could not save the setting. The previous value is retained.").to_owned();
    let owner = match &change {
        MapChange::Preference(owner, ..) | MapChange::Enabled(owner, ..) | MapChange::Visual(owner, ..) => owner,
    };
    if map_owner(host).as_ref() != Some(owner) { return Err(changed()); }
    match change {
        MapChange::Preference(_, expected, next) => crate::public_minimap::save_preferences(host, expected, next)
            .map_err(|error| match error {
                PreferencesError::Changed => changed(),
                PreferencesError::Unreadable => l.text("Настройки карты не прочитаны. Файл не изменён.", "Map preferences could not be read. The file was preserved.").into(),
                PreferencesError::Save => failed(),
            }),
        MapChange::Enabled(owner, expected) => {
            if owner.remote.is_none() { return Err(changed()); }
            crate::runtime::with_state(|state| {
                if state.enabled != expected { return Err(changed()); }
                state.enabled = !expected;
                Ok(())
            })
        }
        MapChange::Visual(owner, expected, next) => {
            let remote = owner.remote.ok_or_else(changed)?;
            client_state::state(|c| {
                if c.scope != remote.scope || c.started != remote.started || c.visual != expected {
                    return Err(changed());
                }
                if !c.visual_writable { return Err(failed()); }
                let path = c.root.join("visualization.json");
                let persisted = visualization::Settings::load(&path).map_err(|_| failed())?;
                if persisted != expected {
                    c.visual = persisted;
                    return Err(changed());
                }
                next.save(&path).map_err(|_| failed())?;
                c.visual = next;
                Ok(())
            })
        }
    }
}

fn next_value<T: Copy + PartialOrd>(values: &[T], current: T) -> T {
    values.iter().copied().find(|value| *value > current).unwrap_or(values[0])
}

fn flag_label(l: Language, name: &str, value: bool) -> String {
    format!("{name}: {}", on_off(l, value))
}

fn map_panel(
    m: &mut Menu, settings: Option<&MapSnapshot>, ui: &mut Ui<'_>,
    [left, top, inner, footer]: [f32; 4], l: Language, mouse: [f32; 2],
) {
    let Some(settings) = settings else {
        ui.text(l.text("Войдите в мир, чтобы настроить карту.", "Join a world to configure the map."), [left, top], style::MUTED, 1.0);
        return;
    };
    let p = settings.prefs;
    let owner = &settings.owner;
    let mut rows = Vec::new();
    let pref = |text, on, next| (text, on, MapChange::Preference(owner.clone(), p, next));
    rows.extend([
        pref(flag_label(l, l.text("Миникарта", "Minimap"), p.minimap), p.minimap, claim_map::Preferences { minimap: !p.minimap, ..p }),
        pref(flag_label(l, l.text("Координаты", "Coordinates"), p.coordinates), p.coordinates, claim_map::Preferences { coordinates: !p.coordinates, ..p }),
        pref(flag_label(l, l.text("Метки", "Markers"), p.marks), p.marks, claim_map::Preferences { marks: !p.marks, ..p }),
        pref(flag_label(l, l.text("Сетка", "Grid"), p.grid), p.grid, claim_map::Preferences { grid: !p.grid, ..p }),
        pref(flag_label(l, l.text("Свои на миникарте", "Own on minimap"), p.own), p.own, claim_map::Preferences { own: !p.own, ..p }),
        pref(flag_label(l, l.text("Друзья на миникарте", "Friends on minimap"), p.friends), p.friends, claim_map::Preferences { friends: !p.friends, ..p }),
        pref(flag_label(l, l.text("Рельеф", "Terrain shading"), p.shading), p.shading, claim_map::Preferences { shading: !p.shading, ..p }),
        pref(flag_label(l, l.text("Сохранять карту", "Save explored map"), p.remember), p.remember, claim_map::Preferences { remember: !p.remember, ..p }),
        pref(format!("{}: {}", l.text("Слой", "Layer"), p.layer.label_in(l)), false, claim_map::Preferences { layer: p.layer.next(), ..p }),
        pref(format!("{}: {}", l.text("Угол", "Corner"), [
            l.text("Слева сверху", "Top left"), l.text("Справа сверху", "Top right"),
            l.text("Слева снизу", "Bottom left"), l.text("Справа снизу", "Bottom right"),
        ][usize::from(p.corner % 4)]), false, claim_map::Preferences { corner: (p.corner + 1) % 4, ..p }),
        pref(format!("{}: {}", l.text("Размер", "Size"), p.size), false, claim_map::Preferences { size: next_value(&[64, 80, 96, 112, 128, 160, 192], p.size), ..p }),
        pref(format!("{}: {} {}", l.text("Масштаб", "Scale"), p.zoom, l.text("бл./пкс", "blocks/px")), false, claim_map::Preferences { zoom: next_value(&[0.5, 1.0, 1.5, 2.0, 3.0, 4.0], p.zoom), ..p }),
    ]);
    if !crate::TEST_PREVIEW {
        let modes = [l.text("Выкл.", "Off"), l.text("Все", "All"), l.text("Враждебные", "Hostile")];
        rows.push(pref(format!("{}: {}", l.text("Мобы", "Mobs"), modes[usize::from(p.mobs % 3)]),
            p.mobs != 0, claim_map::Preferences { mobs: (p.mobs % 3 + 1) % 3, ..p }));
    }
    if owner.remote.is_some() {
        rows.push((flag_label(l, l.text("3D-границы", "3D borders"), settings.enabled), settings.enabled, MapChange::Enabled(owner.clone(), settings.enabled)));
    }
    if let Some(v) = &settings.visual {
        let visual = |name, on, next| (flag_label(l, name, on), on, MapChange::Visual(owner.clone(), v.clone(), next));
        rows.extend([
            visual(l.text("Свои 3D-границы", "Own 3D borders"), v.own_visible, visualization::Settings { own_visible: !v.own_visible, ..v.clone() }),
            visual(l.text("3D-границы друзей", "Friends' 3D borders"), v.friends_visible, visualization::Settings { friends_visible: !v.friends_visible, ..v.clone() }),
            visual(l.text("Сквозь стены", "Through walls"), v.through_walls, visualization::Settings { through_walls: !v.through_walls, ..v.clone() }),
        ]);
    }

    let columns = if inner >= 320.0 { 2 } else { 1 };
    let rows_per_page = ((footer - top) / 22.0).floor().max(1.0) as usize;
    let capacity = columns * rows_per_page;
    let pages = rows.len().div_ceil(capacity).max(1);
    m.page = m.page.min(pages - 1);
    let width = (inner - (columns - 1) as f32 * 4.0) / columns as f32;
    for (i, (text, on, change)) in rows.into_iter().skip(m.page * capacity).take(capacity).enumerate() {
        let rect = [left + (i % columns) as f32 * (width + 4.0), top + (i / columns) as f32 * 22.0, width, 20.0];
        let text = ui.clip(&text, width - 10.0);
        button(ui, &mut m.hits, rect, &text, on, mouse, Some(Action::Map(change)));
    }
    if pages > 1 {
        button(ui, &mut m.hits, [left, footer, 30.0, 16.0], "", false, mouse,
            (m.page > 0).then_some(Action::Page(-1)));
        ui.icon(style::Icon::Back, [left + 10.0, footer + 3.0, 10.0, 10.0], style::TEXT);
        ui.text(&format!("{}/{}", m.page + 1, pages), [left + 36.0, footer + 4.0], style::MUTED, 1.0);
        button(ui, &mut m.hits, [left + inner - 30.0, footer, 30.0, 16.0], "", false, mouse,
            (m.page + 1 < pages).then_some(Action::Page(1)));
        ui.icon(style::Icon::Next, [left + inner - 20.0, footer + 3.0, 10.0, 10.0], style::TEXT);
    }
}

fn on_off(l: Language, on: bool) -> &'static str { if on { l.text("вкл.", "on") } else { l.text("выкл.", "off") } }

pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) -> bool {
    if !active(host, screen) { return false; }
    let tab = menu(|m| m.as_ref().map(|m| m.tab)).unwrap_or(Tab::Friends);
    let s = snapshot(host, tab);
    public_chat_view::draw_on_screen(host, draw, |_, ui| {
        menu(|m| if let Some(m) = m { m.suspended = false; paint(m, &s, ui, screen.mouse); });
    });
    true
}

fn save_ore(host: &dyn ClientHost, prefs: crate::experimental::Preferences) -> Result<(), String> {
    let l = public_chat::settings(host).language;
    let dir = crate::data_storage::settings_data_dir(|| host.instance_dir().join("sunrise-mods/.sunrise-mod-data").join(ID));
    let temp = dir.join("ore_experiment.tmp");
    std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&temp, crate::public_ore::encode(prefs)))
        .and_then(|()| std::fs::rename(&temp, dir.join("ore_experiment")))
        .map_err(|_| l.text("Не удалось сохранить настройку. Прежнее значение сохранено.", "Could not save the setting. The previous value is retained.").to_owned())?;
    crate::public_ore::configure(prefs);
    Ok(())
}

fn save_preference(host: &dyn ClientHost, key: &str, value: &str) -> Result<(), String> {
    let l = public_chat::settings(host).language;
    let error = || l.text("Не удалось сохранить настройку. Прежнее значение сохранено.", "Could not save the setting. The previous value is retained.").to_owned();
    let dir = crate::data_storage::settings_data_dir(|| host.instance_dir().join("sunrise-mods/.sunrise-mod-data").join(ID));
    let path = dir.join(key);
    let valid = |raw: &str| raw.len() <= 16 && match key {
        "language" => matches!(raw.trim(), "ru" | "en"),
        _ => matches!(raw.trim(), "true" | "false"),
    };
    let saved = std::fs::File::open(&path).and_then(|file| {
        let mut raw = String::new();
        file.take(17).read_to_string(&mut raw)?;
        Ok(raw)
    });
    match saved {
        Ok(raw) if !valid(&raw) => return Err(l.text("Существующая настройка повреждена; файл не изменён.", "The existing preference is invalid; its file was preserved.").into()),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(error()),
        _ => {}
    }
    std::fs::create_dir_all(&dir).map_err(|_| error())?;
    let pending = path.with_extension(format!("{}.pending", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&pending).map_err(|_| error())?;
    let result = (|| {
        file.write_all(value.as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&pending, &path)
    })();
    if result.is_err() { let _ = std::fs::remove_file(pending); }
    result.map_err(|_: std::io::Error| error())?;
    public_chat::reload_settings();
    if matches!(key, "auto_totem" | "auto_fill" | "protect_glow_berries") {
        crate::public_inventory_helpers::preference_saved(host, key, value == "true");
    }
    Ok(())
}

fn friend(host: &mut dyn ClientHost, action: BoundAction) -> Result<(), String> {
    let actual = stamp(&*host);
    let argument = client_state::state(|c| {
        if action.action == FriendAction::Remove {
            let key = c.pins.as_ref().and_then(|p| p.get(&c.scope, action.uuid));
            if !action.matches(&actual, action.uuid, key) || !c.party.as_ref().is_some_and(|p| p.friends().iter().any(|f| f.uuid == action.uuid)) { return None; }
            Some(format!("{:032x}", action.uuid))
        } else {
            let peer = c.peers.iter().find(|peer| action.matches(&actual, peer.uuid, Some(&peer.code)))?;
            (c.peers.iter().filter(|p| p.uuid == peer.uuid).count() == 1).then(|| peer.code.clone())
        }
    }).ok_or_else(|| public_chat::settings(&*host).language.text("Список или ключ изменился. Выберите игрока снова.", "The list or identity changed. Select the player again.").to_owned())?;
    let verb = match action.action { FriendAction::Invite => "invite", FriendAction::Accept => "accept", FriendAction::Decline => "decline", FriendAction::Remove => "remove" };
    public_relay::command(host, "friend", &format!("{verb} {argument}")).ok_or_else(|| public_chat::settings(&*host).language.text("Действие не выполнено. Проверьте связь и приглашение.", "Action failed. Check the connection and request.").to_owned())?;
    Ok(())
}

fn delete_waypoint(host: &mut dyn ClientHost, action: BoundWaypoint) -> Result<(), String> {
    let l = public_chat::settings(&*host).language;
    let changed = || l.text("Точка или мир изменились. Выберите действие снова.", "The waypoint or world changed. Select the action again.").to_owned();
    let actual = stamp(&*host);
    let epoch = host.local_player().map(|p| p.entity().epoch().get());
    let valid = client_state::state(|c| {
        let Some(expected) = &actual else { return false; };
        if c.scope != expected.scope || c.started != expected.started { return false; }
        let Some(store) = &c.waypoints else { return false; };
        let points = store.all(&c.scope).into_iter().cloned().collect::<Vec<_>>();
        action.matches(&actual, epoch, &points)
    });
    if !valid { return Err(changed()); }
    let args = format!("remove {}", action.value.id);
    if stamp(&*host) != actual || host.local_player().map(|p| p.entity().epoch().get()) != epoch { return Err(changed()); }
    public_relay::command(host, "wp", &args).ok_or_else(|| l.text("Не удалось сохранить точки. Прежние данные сохранены.", "Could not save waypoints. Previous data was retained.").to_owned())?;
    menu(|m| if let Some(m) = m { m.query.clear(); m.search = false; });
    Ok(())
}

fn open_waypoint_editor(host: &dyn ClientHost, expected: Stamp, epoch: u64, original: Option<crate::waypoints::Waypoint>) -> Result<(), String> {
    let language = public_chat::settings(host).language;
    let changed = || language.text("Точка или мир изменились. Выберите действие снова.", "The waypoint or world changed. Select the action again.").to_owned();
    let owner = crate::public_waypoint_editor::owner(host).ok_or_else(changed)?;
    if owner.scope != expected.scope || owner.started != expected.started || owner.epoch != epoch { return Err(changed()); }
    let player = host.local_player().ok_or_else(changed)?;
    let position = player.entity().position(host).ok_or_else(changed)?;
    let dimension = player.dimension(host).ok_or_else(changed)?.to_string();
    let name = menu(|m| m.as_ref().map(|m| m.query.clone())).unwrap_or_default();
    let name = if name.trim().is_empty() { language.text("Новая метка", "New waypoint").to_owned() } else { name };
    let draft = crate::public_waypoint_editor::Draft::new(owner.clone(), original, dimension, position, name);
    let valid = client_state::state(|c| c.scope == owner.scope && c.started == owner.started
        && c.waypoints.as_ref().is_some_and(|store| draft.current(Some(&owner), store)));
    if !valid { return Err(changed()); }
    menu(|m| if let Some(m) = m { m.draft = Some(draft); m.hits.clear(); m.search = false; });
    Ok(())
}

fn editor_action(host: &dyn ClientHost, action: Option<crate::public_waypoint_editor::Action>) {
    use crate::public_waypoint_editor::Action as EditorAction;
    let draft = menu(|m| m.as_ref().and_then(|m| m.draft.clone()));
    let Some(draft) = draft else { return; };
    let actual = crate::public_waypoint_editor::owner(host);
    if actual.as_ref() != Some(&draft.owner) { menu(|m| if let Some(m) = m { m.draft = None; m.hits.clear(); }); return; }
    match action {
        Some(EditorAction::Cancel) => menu(|m| if let Some(m) = m { m.draft = None; m.hits.clear(); }),
        Some(EditorAction::Save) => {
            let language = public_chat::settings(host).language;
            let result = crate::public_waypoint_editor::save(host, &draft, language);
            menu(|m| if let Some(m) = m { match result {
                Ok(()) => { m.draft = None; m.query.clear(); m.feedback.clear(); m.hits.clear(); }
                Err(error) => if let Some(d) = &mut m.draft { d.error = error; },
            }});
        }
        Some(EditorAction::Copy(text)) => { let _ = host.set_clipboard_text(&text); }
        Some(EditorAction::Paste) => {
            if let Some(text) = host.clipboard_text() { menu(|m| if let Some(d) = m.as_mut().and_then(|m| m.draft.as_mut()) {
                if d.owner == draft.owner && d.original == draft.original { d.insert(&text); }
            }); }
        }
        None => {}
    }
}

pub fn pressed(host: &mut dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    if !active(&*host, screen) { return false; }
    if button != 0 { return true; }
    let draft_action = menu(|m| m.as_mut().and_then(|m| m.draft.as_mut().map(|d| d.pressed(screen.mouse))));
    if let Some(action) = draft_action { editor_action(&*host, action); return true; }
    let action = menu(|m| m.as_ref()?.hits.iter().find(|(r, _)| style::contains(*r, screen.mouse)).map(|(_, action)| action.clone()));
    let Some(action) = action else { return true; };
    let mut notice = None;
    let result = match action {
        Action::Tab(tab) => { menu(|m| if let Some(m) = m { m.tab = tab; m.page = 0; m.search = false; m.schematic_tools = false; m.schematic_files = false; m.query.clear(); m.feedback.clear(); m.hits.clear(); }); Ok(()) }
        Action::Page(step) => { menu(|m| if let Some(m) = m { m.page_by(step); }); Ok(()) }
        Action::Search => { menu(|m| if let Some(m) = m { m.search = true; }); Ok(()) }
        Action::Close => { reset(); host.mod_screen_close(ID); Ok(()) }
        Action::Share(world, action) => {
            if crate::public_share::act(host, &world, action) { Ok(()) }
            else { Err(public_chat::settings(host).language.text("Проверьте друга и выбранную схему.", "Check the friend and selection.").into()) }
        }
        Action::Seed(c, action, value) => {
            if client_state::state(|s| s.scope == c.scope) && crate::public_seed::apply(&c, &value, action) {
                menu(|m| if let Some(m) = m { m.search = false; m.query.clear(); });
                Ok(())
            } else {
                Err(public_chat::settings(host).language.text("Проверьте мир и целочисленный сид.", "Check the world and numeric seed.").into())
            }
        }
        Action::Prices(c, hud) => crate::public_commerce_preview::change(host, c, hud),
        Action::TeamDraft(expected, draft) => {
            if stamp(&*host).as_ref() != Some(&expected) || !public_chat::on_horizon(&*host) {
                Err(public_chat::settings(&*host).language.text("Команды SMP недоступны.", "SMP commands are unavailable.").into())
            } else {
                host.mod_screen_close(ID);
                host.open_chat(draft).map_err(|error| error.to_string())
            }
        }
        Action::Friend(action) if matches!(action.action, FriendAction::Invite | FriendAction::Accept) => {
            menu(|m| if let Some(m) = m { m.confirm = Some(action); });
            Ok(())
        }
        Action::Friend(action) | Action::Confirm(action) => {
            menu(|m| if let Some(m) = m { m.confirm = None; });
            friend(host, action)
        }
        Action::CancelConfirm => { menu(|m| if let Some(m) = m { m.confirm = None; m.waypoint_confirm = None; }); Ok(()) }
        Action::DeleteWaypoint(action) => { menu(|m| if let Some(m) = m { m.waypoint_confirm = Some(action); }); Ok(()) }
        Action::ConfirmWaypoint(action) => {
            menu(|m| if let Some(m) = m { m.waypoint_confirm = None; });
            delete_waypoint(host, action)
        }
        Action::CreateWaypoint(stamp, epoch) => open_waypoint_editor(&*host, stamp, epoch, None),
        Action::EditWaypoint(action) => open_waypoint_editor(&*host, action.stamp.clone(), action.epoch, Some(action.value)),
        Action::Relay(on) => public_relay::command(host, "party", if on { "relay on" } else { "relay off" }).map(|_| ()).ok_or_else(|| public_chat::settings(&*host).language.text("Действие relay не выполнено.", "Relay action failed.").into()),
        Action::Auto(on) => crate::mod_entry::set_relay_autoconnect(host, on),
        Action::Click(expected, change) => crate::public_click::change(host, expected, change)
            .then_some(()).ok_or_else(|| public_chat::settings(host).language.text("Настройки изменились.", "Settings changed.").to_owned()),
        Action::Map(change) => change_map(&*host, change),
        Action::SchematicTools(tools) => {
            menu(|m| if let Some(m) = m { m.schematic_tools = tools; m.schematic_files = false; m.page = 0; });
            Ok(())
        }
        Action::SchematicFiles(expected) => {
            menu(|m| if let Some(m) = m { m.schematic_tools = false; m.schematic_files = true; m.page = 0; });
            plans::scan_files(&*host, &expected)
        }
        Action::SchematicCreate(expected, file) => plans::create(&*host, &expected, &file)
            .map(|message| notice = Some(message)),
        Action::SchematicSelect(expected, choice) => plans::select(&*host, &expected, &choice),
        Action::SchematicTool(expected, tool) => tool.run(host, &expected).map(|message| notice = Some(message)),
        Action::Setting(key, on) => save_preference(&*host, key, if on { "true" } else { "false" }),
        Action::Ore(prefs) => save_ore(&*host, prefs),
        Action::Language(language) => save_preference(&*host, "language", language.code()),
        Action::Languages => {
            menu(|m| if let Some(m) = m { m.suspended = true; });
            public_translation_editor::open(host);
            if !public_translation_editor::is_open() { menu(|m| if let Some(m) = m { m.suspended = false; }); }
            Ok(())
        }
    };
    menu(|m| if let Some(m) = m {
        m.feedback = result.err().or(notice).unwrap_or_default();
        m.hits.clear();
    });
    true
}

pub fn typed(host: &dyn ClientHost, screen: &ScreenView<'_>, c: char, modifiers: u32) -> bool {
    if !active(host, screen) { return false; }
    menu(|m| if let Some(m) = m {
        if let Some(d) = &mut m.draft { if modifiers & 2 == 0 && !c.is_control() { d.insert(&c.to_string()); } return; }
        if m.confirm.is_none() && m.waypoint_confirm.is_none() && matches!(m.tab, Tab::Find | Tab::Waypoints | Tab::Seed) && (m.tab != Tab::Seed || (c.is_ascii_digit() || c == '-') && m.query.len() < 20) && m.search && modifiers & 2 == 0 && !c.is_control() && m.query.chars().count() < 48 {
            m.query.push(c); m.page = 0; m.hits.clear();
        }
    });
    true
}

pub fn key(host: &dyn ClientHost, screen: &ScreenView<'_>, key: &str, modifiers: u32) -> bool {
    if !active(host, screen) { return false; }
    let draft_action = menu(|m| m.as_mut().and_then(|m| m.draft.as_mut().map(|d| d.key(key, modifiers))));
    if let Some(action) = draft_action { editor_action(host, action); return true; }
    if key == "key.keyboard.escape" {
        return menu(|m| m.as_mut().is_some_and(|m| {
            let cancelled = m.confirm.take().is_some() | m.waypoint_confirm.take().is_some();
            if cancelled { m.hits.clear(); }
            cancelled
        }));
    }
    menu(|m| if let Some(m) = m {
        if m.confirm.is_some() || m.waypoint_confirm.is_some() { return; }
        match key {
            "key.keyboard.backspace" if m.search => { m.query.pop(); m.page = 0; m.hits.clear(); }
            "key.keyboard.page.down" | "key.keyboard.down" => m.page_by(1),
            "key.keyboard.page.up" | "key.keyboard.up" => m.page_by(-1),
            _ => {}
        }
    });
    true
}

pub fn scrolled(host: &dyn ClientHost, screen: &ScreenView<'_>, amount: f64) -> bool {
    if !active(host, screen) { return false; }
    menu(|m| if let Some(m) = m {
        if m.confirm.is_none() && m.waypoint_confirm.is_none() && m.draft.is_none() { m.page_by(if amount > 0.0 { -1 } else if amount < 0.0 { 1 } else { 0 }); }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displayed_actions_cannot_follow_a_reordered_list_key_change_or_session_reset() {
        let current = Stamp { scope: "server#account".into(), started: Instant::now() };
        let action = BoundAction { stamp: current.clone(), uuid: 2, name: "Alex".into(), code: Some("a".repeat(24)), action: FriendAction::Accept };
        assert!(action.matches(&Some(current.clone()), 2, Some(&"a".repeat(24))));
        assert!(!action.matches(&Some(current.clone()), 3, Some(&"a".repeat(24))));
        assert!(!action.matches(&Some(current.clone()), 2, Some(&"b".repeat(24))));
        let another = Stamp { scope: "other#account".into(), ..current.clone() };
        assert!(!action.matches(&Some(another), 2, Some(&"a".repeat(24))));
        let reset = Stamp { started: current.started + std::time::Duration::from_secs(1), ..current };
        assert!(!action.matches(&Some(reset), 2, Some(&"a".repeat(24))));
    }

    #[test]
    fn compact_layout_search_paging_and_confirmation_keep_clicks_inside_the_viewport() {
        use crate::gui_canvas::{Canvas, Measure};
        struct Font;
        impl Measure for Font { fn width(&self, text: &str) -> f32 { text.chars().count() as f32 * 6.0 } }
        let stamp = Stamp { scope: "scope".into(), started: Instant::now() };
        let mut settings = public_chat::Settings::default();
        settings.language = Language::English;
        for (size, language) in [([240.0, 200.0], Language::English),
            ([240.0, 200.0], Language::Russian), ([640.0, 360.0], Language::English),
            ([640.0, 360.0], Language::Russian), ([440.0, 252.0], Language::Russian), ([1280.0, 720.0], Language::English)] {
            settings.language = language;
            for tab in Tab::ALL.into_iter().chain([Tab::Settings]) {
                let mut m = Menu::new(None);
                m.tab = tab;
                m.page = usize::MAX;
                m.query = "Player1".into();
                let mut s = Snapshot {
                    stamp: Some(stamp.clone()), language, smp: true,
                    rows: (0..12).map(|i| Row { uuid: i, name: format!("Player{i}"), code: Some("a".repeat(24)),
                        online: true, changed: false, incoming: tab == Tab::Requests, outgoing: false }).collect(),
                    status: "Connected".into(), own_code: "b".repeat(24), connected: true,
                    auto: true, storage: true, settings: settings.clone(), complete_roster: true, click: Some(crate::public_click::sample()), helpers: Some([true, false, true]),
                    waypoints: Some((0..64).map(|id| crate::waypoints::Waypoint { id, name: format!("Point{id}"), dimension: "minecraft:overworld".into(), position: [1.0, 64.0, -2.0], color: 0xffcc55, kind: crate::waypoints::MarkerKind::Pin }).collect()),
                    waypoint_epoch: Some(1),
                    ore: Some(crate::experimental::Preferences { allowed: true, ..Default::default() }), ore_status: "Ore highlight: off".into(),
                    map: Some(MapSnapshot { owner: MapOwner { account: 1, epoch: 1, dimension: "minecraft:overworld".into(), remote: Some(stamp.clone()) },
                        prefs: claim_map::Preferences::default(), enabled: false, visual: Some(visualization::Settings::default()) }),
                    schematics: (tab == Tab::Schematics).then(plans::sample),
                    seed: None, prices: None,
                    receipts: (tab == Tab::Trading).then(|| vec![
                        "Alex bought your 1 enchanted book for 800 coins (24 coins fee, 776 coins net).".into();
                        32
                    ]),
                };
                let mut canvas = Canvas::new(size);
                let mut ui = Ui { canvas: &mut canvas, measure: &Font, prefs: style::Preferences::default() };
                paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                assert!(m.hits.iter().all(|(r, _)| r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= size[0] && r[1] + r[3] <= size[1]));
                if tab == Tab::Find {
                    let actions = m.hits.iter().filter_map(|(_, a)| match a { Action::Friend(a) => Some(a), _ => None }).collect::<Vec<_>>();
                    assert!(!actions.is_empty());
                    assert!(actions.iter().all(|a| a.name.contains("Player1")));
                }
                if matches!(tab, Tab::Chat | Tab::Settings) {
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::Language(next) if *next == language.other())));
                }
                if matches!(tab, Tab::Chat | Tab::Helpers | Tab::Waypoints | Tab::MapClaims | Tab::Settings | Tab::Experiments | Tab::Schematics | Tab::Trading) {
                    for (i, (a, _)) in m.hits.iter().enumerate() {
                        for (b, _) in m.hits.iter().skip(i + 1) {
                            assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0]
                                || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]);
                        }
                    }
                }
                if tab == Tab::Schematics {
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::SchematicTools(true))));
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::SchematicSelect(..) | Action::SchematicTool(..))));
                    m.schematic_tools = true;
                    let mut controls = [0; 4];
                    for page in 0..4 {
                        m.page = page;
                        paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                        for (i, (a, action)) in m.hits.iter().enumerate() {
                            match action {
                                Action::SchematicTool(_, plans::Tool::FirstCorner) => controls[0] += 1,
                                Action::SchematicTool(_, plans::Tool::SecondCorner) => controls[1] += 1,
                                Action::SchematicTool(_, plans::Tool::Capture) => controls[2] += 1,
                                Action::SchematicTool(_, plans::Tool::MapArtFolders) => controls[3] += 1,
                                Action::SchematicTool(_, _) => panic!("a tool without a selected placement"),
                                _ => {}
                            }
                            assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[0] + a[2] <= size[0] && a[1] + a[3] <= size[1]);
                            for (b, _) in m.hits.iter().skip(i + 1) {
                                assert!(a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0]
                                    || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1]);
                            }
                        }
                        if !m.hits.iter().any(|(_, a)| matches!(a, Action::Page(1))) { break; }
                    }
                    assert_eq!(controls, [1; 4]);
                    m.schematic_tools = false;
                    m.schematic_files = true;
                    m.page = 0;
                    s.schematics.as_mut().unwrap().files = plans::Files::Ready(vec!["fixture.litematic".into()]);
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert_eq!(m.hits.iter().filter(|(_, action)| matches!(action,
                        Action::SchematicCreate(_, name) if name == "fixture.litematic")).count(),
                        usize::from(!crate::TEST_PREVIEW));
                    s.schematics = None;
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::SchematicTool(..))));
                }
                if tab == Tab::MapClaims {
                    let mut controls = [0; 3];
                    let mut jump = 0;
                    loop {
                        assert!(jump < 16);
                        m.page = jump;
                        paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                        for (_, action) in &m.hits {
                            match action {
                                Action::Map(MapChange::Preference(owner, before, after)) => {
                                    assert_eq!(owner, &s.map.as_ref().unwrap().owner);
                                    assert_ne!(before, after);
                                    assert_eq!(before.mob_hidden, after.mob_hidden);
                                    if before.mobs != after.mobs {
                                        assert!(!crate::TEST_PREVIEW);
                                        assert_eq!(after.mobs, (before.mobs + 1) % 3);
                                    }
                                    controls[0] += 1;
                                }
                                Action::Map(MapChange::Enabled(owner, false)) => {
                                    assert_eq!(owner, &s.map.as_ref().unwrap().owner);
                                    controls[1] += 1;
                                }
                                Action::Map(MapChange::Visual(owner, before, after)) => {
                                    assert_eq!(owner, &s.map.as_ref().unwrap().owner);
                                    assert_ne!(before, after);
                                    controls[2] += 1;
                                }
                                _ => {}
                            }
                        }
                        if !m.hits.iter().any(|(_, action)| matches!(action, Action::Page(1))) { break; }
                        jump += 1;
                    }
                    assert_eq!(controls, [if crate::TEST_PREVIEW { 12 } else { 13 }, 1, 3]);
                    let map = s.map.as_mut().unwrap();
                    map.owner.remote = None;
                    map.visual = None;
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::Map(MapChange::Enabled(..) | MapChange::Visual(..)))));
                    s.map = None;
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::Map(_))));
                }
                if tab == Tab::Helpers {
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::Setting("auto_totem", false))));
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::Setting("auto_fill", true))));
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::Setting("protect_glow_berries", false))));
                    assert_eq!(m.hits.iter().filter(|(_, a)| matches!(a, Action::Setting(_, _))).count(), 3);
                    assert_eq!(m.hits.iter().filter(|(_, a)| matches!(a, Action::Click(_, _))).count(), 3);
                    s.helpers = None;
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::Setting(_, _))));
                }
                if tab == Tab::Waypoints {
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::DeleteWaypoint(_))));
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::CreateWaypoint(_, _))));
                    s.waypoints.as_mut().unwrap().truncate(1);
                    m.query.clear();
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::CreateWaypoint(_, _))));
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::EditWaypoint(_))));
                    let point = s.waypoints.as_ref().unwrap()[0].clone();
                    m.waypoint_confirm = Some(BoundWaypoint { stamp: stamp.clone(), epoch: 1, value: point });
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::ConfirmWaypoint(_))));
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::CreateWaypoint(_, _) | Action::DeleteWaypoint(_))));
                    m.waypoint_confirm = None;
                    s.waypoints = None;
                    paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                    assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::CreateWaypoint(_, _) | Action::DeleteWaypoint(_))));
                }
                m.confirm = Some(BoundAction { stamp: stamp.clone(), uuid: 2, name: "Alex".into(), code: Some("a".repeat(24)), action: FriendAction::Accept });
                paint(&mut m, &s, &mut ui, [0.0, 0.0]);
                assert!(m.hits.iter().any(|(_, a)| matches!(a, Action::Confirm(_))));
                assert!(!m.hits.iter().any(|(_, a)| matches!(a, Action::Friend(_))));
                assert!(m.hits.iter().all(|(r, _)| r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= size[0] && r[1] + r[3] <= size[1]));
            }
        }
    }

    #[test]
    fn waypoint_confirmation_rejects_replaced_points_and_other_sessions() {
        let stamp = Stamp { scope: "server#account".into(), started: Instant::now() };
        let point = crate::waypoints::Waypoint { id: 1, name: "Home".into(), dimension: "minecraft:overworld".into(), position: [1.0, 64.0, 2.0], color: 0xffcc55, kind: crate::waypoints::MarkerKind::Home };
        let action = BoundWaypoint { stamp: stamp.clone(), epoch: 1, value: point.clone() };
        assert!(action.matches(&Some(stamp.clone()), Some(1), &[point.clone()]));
        assert!(!action.matches(&Some(stamp.clone()), Some(2), &[point.clone()]));
        assert!(!action.matches(&Some(stamp.clone()), None, &[point.clone()]));
        assert!(!action.matches(&None, Some(1), &[point.clone()]));
        assert!(!action.matches(&Some(Stamp { scope: "another#account".into(), ..stamp.clone() }), Some(1), &[point.clone()]));
        assert!(!action.matches(&Some(Stamp { started: stamp.started + std::time::Duration::from_secs(1), ..stamp.clone() }), Some(1), &[point.clone()]));
        assert!(!action.matches(&Some(stamp.clone()), Some(1), &[]));
        let mut changed = point.clone(); changed.position[0] += 1.0;
        assert!(!action.matches(&Some(stamp.clone()), Some(1), &[changed]));
        let mut changed = point; changed.name = "Other".into();
        assert!(!action.matches(&Some(stamp), Some(1), &[changed]));
    }
}
