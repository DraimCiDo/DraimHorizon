use crate::{
    client_host::RemoteSession, client_state, economy, public_chat, public_chat_view,
    public_economy, runtime, ui_style as style,
};
use mod_api::{
    ClientHost, DrawContext, ItemStack, MenuClick, MenuRef, MenuSlotKind, MouseButton, ScreenView,
};
use std::{
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const OPEN_WINDOW: Duration = Duration::from_secs(8);
const REVIEW_WINDOW: Duration = Duration::from_secs(6);
const PAGE_WINDOW: Duration = Duration::from_secs(2);
const CATALOGUE_REFRESH: Duration = Duration::from_millis(250);
const CATALOGUE_HEADER: f32 = 34.0;
const CATALOGUE_ROW: f32 = 44.0;
const STORAGE: usize = 54;
const GOODS: usize = 45;
const LORE_LIMIT: usize = 24;
const TEXT_LIMIT: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Market,
    Auction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Session {
    scope: String,
    started: Instant,
    epoch: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Container {
    session: Session,
    menu: MenuRef,
    title: String,
    kind: Kind,
}

struct Pending {
    session: Session,
    kind: Kind,
    at: Instant,
}

impl Pending {
    fn accepts(&self, session: &Session, kind: Kind, now: Instant) -> bool {
        &self.session == session
            && self.kind == kind
            && now
                .checked_duration_since(self.at)
                .is_some_and(|age| age <= OPEN_WINDOW)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrow {
    Previous,
    Next,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArrowLayout {
    Plain,
    Numbered,
}

impl Arrow {
    fn slot(self) -> usize {
        match self {
            Self::Previous => 47,
            Self::Next => 51,
        }
    }

    fn destination(self, (page, pages): (u32, u32)) -> Option<(u32, u32)> {
        let target = match self {
            Self::Previous => page.checked_sub(1)?,
            Self::Next => page.checked_add(1)?,
        };
        (target != 0 && target <= pages).then_some((target, pages))
    }

    fn reverse(self) -> Self {
        match self {
            Self::Previous => Self::Next,
            Self::Next => Self::Previous,
        }
    }

    fn layout(self, item: &str, title: &str, count: u32, destination: u32) -> Option<ArrowLayout> {
        let (en, ru) = match self {
            Self::Previous => ("Previous page", "Предыдущая страница"),
            Self::Next => ("Next page", "Следующая страница"),
        };
        match item {
            "minecraft:arrow" if title == en || title == ru => Some(ArrowLayout::Plain),
            "minecraft:spectral_arrow"
                if count == 1
                    && title
                        .strip_prefix(en)
                        .and_then(|suffix| suffix.strip_prefix(" · "))
                        .is_some_and(|number| number == destination.to_string()) =>
            {
                Some(ArrowLayout::Numbered)
            }
            _ => None,
        }
    }
}

struct Route {
    source: Container,
    expected: (u32, u32),
    reverse: Arrow,
    layout: ArrowLayout,
    at: Instant,
}

impl Route {
    fn fresh(&self, now: Instant) -> bool {
        now.checked_duration_since(self.at)
            .is_some_and(|age| age <= PAGE_WINDOW)
    }

    fn accepts(&self, target: &Container, now: Instant) -> bool {
        self.fresh(now)
            && target.session == self.source.session
            && target.menu != self.source.menu
            && target.kind == Kind::Auction
            && auction_page(&target.title) == Some(self.expected)
    }

    fn return_arrow(&self) -> Option<(Arrow, ArrowLayout, u32)> {
        auction_page(&self.source.title).map(|(page, _)| (self.reverse, self.layout, page))
    }
}

struct Press {
    route: Route,
    arrow: Arrow,
    stack: ItemStack,
    revision: i32,
    mouse: [f32; 2],
}

enum Navigation {
    Pressed(Press),
    AwaitOpen(Route),
    Opening(Route),
    Candidate(Route, Container),
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    active: Option<Container>,
    navigation: Option<Navigation>,
    catalogue_only: bool,
    review: Option<Review>,
    review_press: Option<Option<Review>>,
    review_sent: Option<Container>,
    catalogue: Option<Catalogue>,
}

impl State {
    fn forget_observations(&mut self) {
        self.active = None;
        self.catalogue_only = false;
        self.review = None;
        self.review_sent = None;
        self.catalogue = None;
        if self.review_press.is_some() {
            // A consumed press still owns its release, but its captured target is gone.
            self.review_press = Some(None);
        }
    }

    fn clear_window(&mut self) {
        self.forget_observations();
        self.pending = None;
        self.navigation = None;
    }

    fn await_page(&mut self, route: Route, confirmed: bool) {
        if confirmed && self.active.as_ref() == Some(&route.source) {
            self.clear_window();
            self.navigation = Some(Navigation::AwaitOpen(route));
        }
    }

    fn opened_packet(&mut self, session: Option<&Session>, now: Instant) {
        self.forget_observations();
        self.navigation = match self.navigation.take() {
            Some(Navigation::AwaitOpen(route))
                if route.fresh(now) && session == Some(&route.source.session) =>
            {
                Some(Navigation::Opening(route))
            }
            // An unsupported or intervening OpenScreen never lends its grant to a later one.
            _ => None,
        };
    }

    fn initialized(&mut self, window: Option<Container>, now: Instant) {
        self.navigation = match (self.navigation.take(), window) {
            (Some(Navigation::Opening(route)), Some(window)) if route.accepts(&window, now) => {
                Some(Navigation::Candidate(route, window))
            }
            (Some(Navigation::AwaitOpen(route)), Some(window))
                if route.fresh(now) && window == route.source =>
            {
                Some(Navigation::AwaitOpen(route))
            }
            (Some(Navigation::Candidate(route, bound)), Some(window))
                if route.fresh(now) && bound == window =>
            {
                Some(Navigation::Candidate(route, bound))
            }
            _ => None,
        };
    }

    fn activate(
        &mut self,
        window: Container,
        now: Instant,
        verified_page: bool,
    ) -> Option<Container> {
        if self.active.as_ref() == Some(&window) {
            return Some(window);
        }
        self.forget_observations();
        if let Some(Navigation::Candidate(route, bound)) = &self.navigation {
            if bound == &window && route.accepts(&window, now) {
                if !verified_page {
                    return None; // Slots can arrive after OpenScreen.
                }
                self.navigation = None;
                self.active = Some(window.clone());
                self.catalogue_only = true;
                return Some(window);
            }
            self.navigation = None;
        }
        if self
            .pending
            .take()
            .is_some_and(|p| p.accepts(&window.session, window.kind, now))
        {
            self.active = Some(window.clone());
            Some(window)
        } else {
            None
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

fn session(host: &dyn ClientHost) -> Option<Session> {
    if crate::TEST_PREVIEW || !host.on(runtime::ID) || !public_chat::on_horizon(host) {
        return None;
    }
    let player = host.local_player()?;
    let server = host.client_session().client_server()?.address?;
    let epoch = player.entity().epoch().get();
    let remote = RemoteSession {
        address: server.to_owned(),
        uuid: player.uuid(),
        name: String::new(),
    };
    let scope = remote.scope();
    client_state::state(|c| {
        (c.scope == scope && c.own == remote.uuid).then(|| Session {
            scope,
            started: c.started,
            epoch,
        })
    })
}

fn command_kind(command: &str) -> Option<Kind> {
    match command.trim() {
        "market" | "shop" => Some(Kind::Market),
        "ah" => Some(Kind::Auction),
        _ => None,
    }
}

pub fn submitted(host: &dyn ClientHost, command: &str) {
    let pending = command_kind(command).and_then(|kind| {
        let session = session(host)?;
        let prefs = public_economy::preferences();
        (prefs.flag("enabled") && prefs.flag("overlay")).then_some(Pending {
            session,
            kind,
            at: Instant::now(),
        })
    });
    state(|s| {
        *s = State {
            pending,
            ..State::default()
        };
    });
}

pub fn reset() {
    *market() = None;
    state(|s| *s = State::default());
}

fn clear_window() {
    state(State::clear_window);
}

pub fn closing(screen: &ScreenView<'_>) {
    state(|s| {
        if screen.id == "inventory" || s.navigation.is_some() {
            s.clear_window();
        }
    });
}

pub fn packet(host: &dyn ClientHost, kind: &str) {
    match kind {
        "minecraft:open_screen" => {
            let session = state(|s| matches!(s.navigation, Some(Navigation::AwaitOpen(_))))
                .then(|| session(host))
                .flatten();
            state(|s| s.opened_packet(session.as_ref(), Instant::now()));
        }
        "minecraft:container_close" | "minecraft:mount_screen_open" | "minecraft:respawn" => {
            clear_window();
        }
        _ => {}
    }
}

pub fn shown(host: &dyn ClientHost, screen: &ScreenView<'_>) {
    if state(|s| s.navigation.is_some()) {
        let window = current_container(host, screen);
        state(|s| s.initialized(window, Instant::now()));
    }
}

fn title_kind(title: &str) -> Option<Kind> {
    let t = title.trim();
    match t.to_lowercase().as_str() {
        "market" | "shop" | "рынок" | "маркет" | "магазин" => {
            return Some(Kind::Market);
        }
        "auction house" | "аукцион" | "аукционный дом" => {
            return Some(Kind::Auction);
        }
        _ => {}
    }
    auction_page(t).map(|_| Kind::Auction)
}

fn auction_page(title: &str) -> Option<(u32, u32)> {
    let (page, balance) = title.strip_prefix("Auction House · ")?.split_once(' ')?;
    let (page, last) = page.split_once('/')?;
    economy::money(balance.trim().strip_suffix('c')?)?;
    let (page, last) = (page.parse::<u32>().ok()?, last.parse::<u32>().ok()?);
    (page > 0 && page <= last).then_some((page, last))
}

fn bounded_text(text: &str) -> Option<String> {
    (text.len() <= TEXT_LIMIT).then(|| runtime::strip_formatting(text).trim().to_owned())
}

fn current_container(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Option<Container> {
    if screen.id != "inventory"
        || screen.mod_screen.is_some()
        || screen.menu != Some("minecraft:generic_9x6")
    {
        return None;
    }
    let session = session(host)?;
    let title = bounded_text(&host.text_string(screen.title?))?;
    let kind = title_kind(&title)?;
    let menu = host.local_player()?.container_menu(host)?;
    Some(Container {
        session,
        menu,
        title,
        kind,
    })
}

fn activate(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Option<Container> {
    if screen.id != "inventory"
        || !state(|s| {
            s.pending.is_some()
                || s.active.is_some()
                || matches!(s.navigation, Some(Navigation::Candidate(..)))
        })
    {
        return None;
    }
    let Some(container) = current_container(host, screen) else {
        clear_window();
        return None;
    };
    let now = Instant::now();
    let reverse = state(|s| match &s.navigation {
        Some(Navigation::Candidate(route, bound))
            if bound == &container && route.accepts(bound, now) =>
        {
            route.return_arrow()
        }
        _ => None,
    });
    let verified = reverse.is_some_and(|(arrow, layout, page)| {
        container.menu.state_id(host).is_some_and(|revision| {
            container
                .menu
                .slot_kinds(host)
                .is_some_and(|kinds| top_slots(&kinds))
                && identified(host, &container)
                && arrow_stack(host, container.menu, arrow, page)
                    .is_some_and(|(_, seen)| seen == layout)
                && catalogue_current(host, screen, &container, revision)
        })
    });
    state(|s| s.activate(container, now, verified))
}

fn top_slots(kinds: &[MenuSlotKind]) -> bool {
    if kinds.len() != STORAGE + 36
        || !kinds[..STORAGE]
            .iter()
            .all(|kind| *kind == MenuSlotKind::Storage)
    {
        return false;
    }
    let mut player = 0u64;
    for kind in &kinds[STORAGE..] {
        let MenuSlotKind::Player(slot @ 0..=35) = *kind else {
            return false;
        };
        player |= 1 << slot;
    }
    player == (1 << 36) - 1
}

fn name(host: &dyn ClientHost, stack: &ItemStack) -> Option<String> {
    let value = stack
        .custom_name(host)
        .ok()?
        .or(stack.item_name(host).ok()?);
    bounded_text(&host.text_string(&value?))
}

fn marker(
    host: &dyn ClientHost,
    menu: MenuRef,
    slot: usize,
    item: &str,
    check: impl FnOnce(&str) -> bool,
) -> bool {
    menu.slot(host, slot).flatten().is_some_and(|stack| {
        stack.item().id(host) == Some(item) && name(host, &stack).is_some_and(|name| check(&name))
    })
}

fn identified(host: &dyn ClientHost, window: &Container) -> bool {
    let menu = window.menu;
    if !marker(host, menu, 53, "minecraft:barrier", |s| {
        matches!(s, "Close" | "Закрыть")
    }) {
        return false;
    }
    match window.kind {
        Kind::Market => {
            marker(host, menu, 48, "minecraft:gold_ingot", |s| {
                s.strip_prefix("Balance:")
                    .or_else(|| s.strip_prefix("Баланс:"))
                    .and_then(economy::amount)
                    .is_some()
            }) && marker(host, menu, 46, "minecraft:paper", |s| {
                s.contains("Movers over 24") || s.starts_with("Динамика")
            })
        }
        Kind::Auction => {
            marker(host, menu, 1, "minecraft:bell", |s| s == "Type")
                && marker(host, menu, 2, "minecraft:hopper", |s| s == "Category")
                && marker(host, menu, 4, "minecraft:book", |s| s == "Auction House")
        }
    }
}

fn arrow_stack(
    host: &dyn ClientHost,
    menu: MenuRef,
    arrow: Arrow,
    destination: u32,
) -> Option<(ItemStack, ArrowLayout)> {
    let stack = menu.slot(host, arrow.slot())??;
    let title = name(host, &stack)?;
    let layout = arrow.layout(stack.item().id(host)?, &title, stack.count(), destination)?;
    Some((stack, layout))
}

fn hovered_slot(rects: &[Option<[f32; 4]>], cursor: [f32; 2]) -> Option<usize> {
    if rects.len() != STORAGE + 36 {
        return None;
    }
    let mut hits = rects
        .iter()
        .enumerate()
        .filter(|(_, rect)| rect.is_some_and(|r| style::contains(r, cursor)));
    let (slot, rect) = hits.next()?;
    if hits.next().is_some() || !rect.is_some_and(|r| r[2] == 16.0 && r[3] == 16.0) {
        return None;
    }
    Some(slot)
}

fn item_hover(rects: &[Option<[f32; 4]>], cursor: [f32; 2], kind: Kind) -> Option<usize> {
    hovered_slot(rects, cursor).filter(|&slot| goods_slot(kind, slot))
}

fn goods_slot(kind: Kind, slot: usize) -> bool {
    slot < GOODS && (kind != Kind::Auction || ![1, 2, 4, 6].contains(&slot))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Details {
    Prices {
        buy: Option<economy::Coins>,
        sell: Option<economy::Coins>,
    },
    Lot {
        price: economy::Coins,
        seller: String,
        count: u32,
        ends: String,
    },
}

fn one_field<'a>(lines: &'a [String], prefix: &str) -> Option<&'a str> {
    let mut values = lines.iter().filter_map(|line| line.strip_prefix(prefix));
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn details(kind: Kind, count: u32, lore: &[String]) -> Option<Details> {
    if count == 0
        || count > 1_000_000
        || lore.len() > LORE_LIMIT
        || lore.iter().any(|line| line.len() > TEXT_LIMIT)
    {
        return None;
    }
    match kind {
        Kind::Market => {
            let quote = one_field(lore, "Price: ").or_else(|| one_field(lore, "Цена: "))?;
            let (buy, sell) = economy::quote_line(quote)?;
            (buy.is_some() || sell.is_some()).then_some(Details::Prices { buy, sell })
        }
        Kind::Auction => {
            if one_field(lore, "Left-click: ") != Some("review listing") {
                return None;
            }
            let price = economy::money(one_field(lore, "Buy Now · ")?.strip_suffix(" coins")?)?;
            let seller = one_field(lore, "Seller · ")?;
            let ends = one_field(lore, "Ends in ")?;
            economy::duration(ends)?;
            if !economy::valid_seller(seller) {
                return None;
            }
            Some(Details::Lot {
                price,
                seller: seller.to_owned(),
                count,
                ends: ends.to_owned(),
            })
        }
    }
}

fn panel_rect(
    size: [f32; 2],
    inventory: [f32; 4],
    cursor: [f32; 2],
    review: bool,
) -> Option<[f32; 4]> {
    let height = if review { 65.0 } else { 52.0 };
    if !size
        .iter()
        .chain(&inventory)
        .chain(&cursor)
        .all(|n| n.is_finite())
        || inventory[0] < 0.0
        || inventory[1] < 0.0
        || inventory[2] <= 0.0
        || inventory[0] + inventory[2] > size[0]
        || inventory[1] + height > size[1]
    {
        return None;
    }
    let [x, y, width, _] = inventory;
    let left = (x - 16.0).min(188.0);
    let right = (size[0] - x - width - 16.0).min(188.0);
    let right_of_cursor = cursor[0] <= x + width * 0.5;
    let left_panel = (left >= 112.0).then_some([x - 8.0 - left, y, left, height]);
    let right_panel = (right >= 112.0).then_some([x + width + 8.0, y, right, height]);
    if right_of_cursor {
        right_panel.or(left_panel)
    } else {
        left_panel.or(right_panel)
    }
}

#[derive(Clone)]
struct Preview {
    title: String,
    details: Details,
}

fn preview(host: &dyn ClientHost, stack: &ItemStack, kind: Kind) -> Option<Preview> {
    let lore = stack.lore(host).ok()?;
    if lore.len() > LORE_LIMIT {
        return None;
    }
    let lore = lore
        .iter()
        .map(|line| bounded_text(&host.text_string(line)))
        .collect::<Option<Vec<_>>>()?;
    let title = name(host, stack).filter(|s| !s.is_empty()).or_else(|| {
        let id = stack.item().id(host)?;
        bounded_text(id.strip_prefix("minecraft:").unwrap_or(id)).map(|id| id.replace('_', " "))
    })?;
    Some(Preview {
        title,
        details: details(kind, stack.count(), &lore)?,
    })
}

#[derive(Clone)]
struct Review {
    window: Container,
    revision: i32,
    slot: usize,
    stack: ItemStack,
    preview: Preview,
    hover: [f32; 2],
    inventory: [f32; 4],
    action: [f32; 4],
    observed: Instant,
}

fn fresh(observed: Instant, now: Instant) -> bool {
    now.checked_duration_since(observed)
        .is_some_and(|age| age <= REVIEW_WINDOW)
}

fn can_review(window: &Container, revision: Option<i32>) -> Option<i32> {
    (window.kind == Kind::Auction && auction_page(&window.title).is_some())
        .then_some(revision)
        .flatten()
}

fn review_button(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] + 5.0, rect[1] + 46.0, rect[2] - 10.0, 14.0]
}

fn deliberate_press(button: i32, modifiers: u32, double_click: bool) -> bool {
    button == 0 && modifiers == 0 && !double_click
}

fn review_enabled(host: &dyn ClientHost) -> bool {
    let prefs = public_economy::preferences();
    prefs.flag("enabled") && prefs.flag("overlay") && host.on(runtime::ID)
}

fn review_matches(host: &dyn ClientHost, screen: &ScreenView<'_>, r: &Review) -> bool {
    fresh(r.observed, Instant::now())
        && screen.rect == r.inventory
        && current_container(host, screen).as_ref() == Some(&r.window)
        && r.window.menu.state_id(host) == Some(r.revision)
}

fn target_matches(host: &dyn ClientHost, screen: &ScreenView<'_>, r: &Review) -> bool {
    if !review_enabled(host)
        || !review_matches(host, screen, r)
        || !matches!(r.window.menu.carried(host), Some(None))
        || r.window.menu.quick_craft_slot_count(host).is_some()
        || !goods_slot(Kind::Auction, r.slot)
        || !r
            .window
            .menu
            .slot_kinds(host)
            .is_some_and(|k| top_slots(&k))
        || !r
            .window
            .menu
            .slot_boxes(host)
            .is_some_and(|b| item_hover(&b, r.hover, Kind::Auction) == Some(r.slot))
        || !identified(host, &r.window)
    {
        return false;
    }
    r.window
        .menu
        .slot(host, r.slot)
        .flatten()
        .is_some_and(|stack| {
            stack.count() == r.stack.count()
                && stack.is_stackable_with(&r.stack)
                && preview(host, &stack, Kind::Auction).is_some()
        })
        && review_matches(host, screen, r)
}

pub fn page_pressed(
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    button: i32,
    modifiers: u32,
    double_click: bool,
) {
    let active = state(|s| {
        s.navigation = None;
        s.active.clone()
    });
    let Some(window) = active.filter(|window| window.kind == Kind::Auction) else {
        return;
    };
    if !deliberate_press(button, modifiers, double_click) || !review_enabled(host) {
        return;
    }
    let Some(revision) = window.menu.state_id(host) else {
        return;
    };
    if !catalogue_current(host, screen, &window, revision) {
        return;
    }
    let Some(slot) = window
        .menu
        .slot_boxes(host)
        .and_then(|boxes| hovered_slot(&boxes, screen.mouse))
    else {
        return;
    };
    let Some(arrow) = [Arrow::Previous, Arrow::Next]
        .into_iter()
        .find(|arrow| arrow.slot() == slot)
    else {
        return;
    };
    let Some(expected) = auction_page(&window.title).and_then(|page| arrow.destination(page))
    else {
        return;
    };
    let Some((stack, layout)) = arrow_stack(host, window.menu, arrow, expected.0) else {
        return;
    };
    if window.menu.quick_craft_slot_count(host).is_some()
        || !window
            .menu
            .slot_kinds(host)
            .is_some_and(|kinds| top_slots(&kinds))
        || !identified(host, &window)
        || !catalogue_current(host, screen, &window, revision)
    {
        return;
    }
    state(|s| {
        if s.active.as_ref() == Some(&window) {
            s.navigation = Some(Navigation::Pressed(Press {
                route: Route {
                    source: window,
                    expected,
                    reverse: arrow.reverse(),
                    layout,
                    at: Instant::now(),
                },
                arrow,
                stack,
                revision,
                mouse: screen.mouse,
            }));
        }
    });
}

pub fn page_post(host: &dyn ClientHost, screen: &ScreenView<'_>, handled: bool) {
    let Some(press) = state(|s| {
        if !matches!(s.navigation, Some(Navigation::Pressed(_))) {
            return None;
        }
        match s.navigation.take() {
            Some(Navigation::Pressed(press)) => Some(press),
            _ => None,
        }
    }) else {
        return;
    };
    let window = &press.route.source;
    let now = Instant::now();
    // Press.Post can also be handled by another widget. The stock click must have
    // moved the exact arrow into the previously empty cursor, on the same live revision.
    let confirmed = handled
        && press.route.fresh(now)
        && press.mouse == screen.mouse
        && review_enabled(host)
        && current_container(host, screen).as_ref() == Some(window)
        && window.menu.state_id(host) == Some(press.revision)
        && matches!(window.menu.slot(host, press.arrow.slot()), Some(None))
        && window.menu.carried(host).flatten().is_some_and(|stack| {
            stack.count() == press.stack.count() && stack.is_stackable_with(&press.stack)
        });
    state(|s| {
        s.await_page(
            Route {
                at: now,
                ..press.route
            },
            confirmed,
        )
    });
}

pub fn review_pressed(
    screen: &ScreenView<'_>,
    button: i32,
    modifiers: u32,
    double_click: bool,
) -> bool {
    if screen.id != "inventory" || button != 0 {
        return false;
    }
    state(|s| {
        let Some(r) = s
            .review
            .as_ref()
            .filter(|r| screen.rect == r.inventory && style::contains(r.action, screen.mouse))
        else {
            return false;
        };
        s.review_press = Some(deliberate_press(button, modifiers, double_click).then(|| r.clone()));
        true
    })
}

pub fn review_released(
    host: &mut dyn ClientHost,
    screen: &ScreenView<'_>,
    button: i32,
    modifiers: u32,
) -> bool {
    if button != 0 {
        return false;
    }
    let Some(press) = state(|s| s.review_press.take()) else {
        return false;
    };
    if let Some(r) = press.filter(|r| modifiers == 0 && style::contains(r.action, screen.mouse)) {
        let same_button = state(|s| {
            !s.catalogue_only
                && s.active.as_ref() == Some(&r.window)
                && s.review.as_ref().is_some_and(|shown| {
                    shown.window == r.window
                        && shown.revision == r.revision
                        && shown.slot == r.slot
                        && shown.action == r.action
                        && shown.stack.count() == r.stack.count()
                        && shown.stack.is_stackable_with(&r.stack)
                })
        });
        if same_button && target_matches(host, screen, &r) {
            let unused = state(|s| {
                if s.review_sent.as_ref() == Some(&r.window) {
                    return false;
                }
                s.review_sent = Some(r.window.clone());
                s.review = None;
                true
            });
            if unused {
                r.window.menu.click(
                    host,
                    &[MenuClick::Pickup {
                        slot: Some(r.slot),
                        button: MouseButton::Left,
                    }],
                );
            }
        }
    }
    true
}

#[derive(Clone)]
struct CatalogueLot {
    slot: usize,
    stack: ItemStack,
    preview: Preview,
}

struct Catalogue {
    window: Container,
    revision: i32,
    inventory: [f32; 4],
    rows: Arc<[CatalogueLot]>,
    checked: Instant,
    offset: usize,
    surface: Option<([f32; 4], usize)>,
}

fn catalogue_rect(size: [f32; 2], inventory: [f32; 4]) -> Option<([f32; 4], usize)> {
    let panel = panel_rect(
        size,
        inventory,
        [inventory[0] + inventory[2], inventory[1]],
        true,
    )?;
    let top = panel[1] + panel[3] + 8.0;
    let available = size[1] - top - 8.0 - CATALOGUE_HEADER;
    if !available.is_finite() || available < CATALOGUE_ROW {
        return None;
    }
    let count = ((available / CATALOGUE_ROW) as usize).min(GOODS);
    Some((
        [
            panel[0],
            top,
            panel[2],
            CATALOGUE_HEADER + count as f32 * CATALOGUE_ROW,
        ],
        count,
    ))
}

fn visible_goods_slot(boxes: &[Option<[f32; 4]>], inventory: [f32; 4], slot: usize) -> bool {
    if !goods_slot(Kind::Auction, slot) || !inventory.iter().all(|n| n.is_finite()) {
        return false;
    }
    let Some([x, y, w, h]) = boxes.get(slot).copied().flatten() else {
        return false;
    };
    x >= inventory[0]
        && y >= inventory[1]
        && x + w <= inventory[0] + inventory[2]
        && y + h <= inventory[1] + inventory[3]
        && item_hover(boxes, [x + w / 2.0, y + h / 2.0], Kind::Auction) == Some(slot)
}

fn catalogue_current(
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    window: &Container,
    revision: i32,
) -> bool {
    current_container(host, screen).as_ref() == Some(window)
        && window.menu.state_id(host) == Some(revision)
        && matches!(window.menu.carried(host), Some(None))
}

fn catalogue_rows(
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    window: &Container,
    revision: i32,
    boxes: &[Option<[f32; 4]>],
) -> Option<Arc<[CatalogueLot]>> {
    let mut rows = Vec::new();
    for slot in (0..GOODS).filter(|slot| visible_goods_slot(boxes, screen.rect, *slot)) {
        let Some(stack) = window.menu.slot(host, slot)? else {
            continue;
        };
        let Some(preview) = preview(host, &stack, Kind::Auction) else {
            continue;
        };
        rows.push(CatalogueLot {
            slot,
            stack,
            preview,
        });
    }
    catalogue_current(host, screen, window, revision).then(|| rows.into())
}

fn row_offset(offset: usize, total: usize, shown: usize, wheel: f64) -> usize {
    let last = total.saturating_sub(shown);
    if !wheel.is_finite() || wheel == 0.0 {
        return offset.min(last);
    }
    if wheel < 0.0 {
        offset.saturating_add(1).min(last)
    } else {
        offset.saturating_sub(1).min(last)
    }
}

pub fn catalogue_scrolled(host: &dyn ClientHost, screen: &ScreenView<'_>, wheel: f64) -> bool {
    if !wheel.is_finite() || wheel == 0.0 || screen.id != "inventory" || !review_enabled(host) {
        return false;
    }
    let Some((window, revision)) = state(|s| {
        let c = s.catalogue.as_ref()?;
        let (rect, _) = c.surface?;
        (screen.rect == c.inventory && style::contains(rect, screen.mouse))
            .then(|| (c.window.clone(), c.revision))
    }) else {
        return false;
    };
    if !catalogue_current(host, screen, &window, revision) {
        return false;
    }
    state(|s| {
        let Some(c) = s
            .catalogue
            .as_mut()
            .filter(|c| c.window == window && c.revision == revision && c.inventory == screen.rect)
        else {
            return false;
        };
        let Some((rect, shown)) = c.surface else {
            return false;
        };
        if !style::contains(rect, screen.mouse) {
            return false;
        }
        c.offset = row_offset(c.offset, c.rows.len(), shown, wheel);
        true
    })
}

fn draw_catalogue(
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    draw: &mut dyn DrawContext,
    window: &Container,
    boxes: &[Option<[f32; 4]>],
) {
    let prior = state(|s| s.catalogue.take());
    let Some((page, pages)) = auction_page(&window.title) else {
        return;
    };
    let Some(revision) = window.menu.state_id(host) else {
        return;
    };
    let language = public_chat::state(|s| s.settings.language);
    let mut cached = prior.filter(|c| c.window == *window);
    let now = Instant::now();
    public_chat_view::draw_on_screen(host, draw, |host, ui| {
        let Some((rect, capacity)) = catalogue_rect(ui.canvas.size(), screen.rect) else {
            return;
        };
        if !catalogue_current(host, screen, window, revision) {
            return;
        }
        let previous = cached.take();
        let offset = previous.as_ref().map_or(0, |p| p.offset);
        let fresh = previous.filter(|p| {
            p.revision == revision
                && p.inventory == screen.rect
                && now
                    .checked_duration_since(p.checked)
                    .is_some_and(|age| age < CATALOGUE_REFRESH)
        });
        let (rows, checked) = if let Some(p) = fresh {
            (p.rows, p.checked)
        } else {
            let Some(rows) = catalogue_rows(host, screen, window, revision, boxes) else {
                return;
            };
            (rows, now)
        };
        let offset = row_offset(offset, rows.len(), capacity, 0.0);
        let visible = rows.iter().skip(offset).take(capacity);
        if !visible.clone().all(|lot| {
            visible_goods_slot(boxes, screen.rect, lot.slot)
                && window
                    .menu
                    .slot(host, lot.slot)
                    .flatten()
                    .is_some_and(|stack| {
                        stack.count() == lot.stack.count() && stack.is_stackable_with(&lot.stack)
                    })
        }) || !catalogue_current(host, screen, window, revision)
        {
            return;
        }
        let [x, y, w, _] = rect;
        let width = w - 12.0;
        ui.rounded(rect, 3.0, 0xee172132);
        ui.text(
            &ui.clip(
                language.text("Лоты на странице", "Listings on this page"),
                width,
            ),
            [x + 6.0, y + 6.0],
            style::TEXT,
            0.9,
        );
        let subtitle = if rows.len() > capacity {
            format!(
                "{page}/{pages} · {}–{} / {}",
                offset + 1,
                (offset + capacity).min(rows.len()),
                rows.len()
            )
        } else {
            format!(
                "{page}/{pages} · {} {}",
                language.text("лот.", "lots"),
                rows.len()
            )
        };
        ui.text(
            &ui.clip(&subtitle, width),
            [x + 6.0, y + 18.0],
            style::MUTED,
            0.8,
        );
        if rows.len() > capacity {
            ui.text(
                &ui.clip(language.text("Колесо: список", "Wheel: scroll list"), width),
                [x + 6.0, y + 27.0],
                style::MUTED,
                0.65,
            );
        }
        if rows.is_empty() {
            ui.text(
                &ui.clip(
                    language.text("Нет проверенных лотов", "No verified listings"),
                    width,
                ),
                [x + 6.0, y + CATALOGUE_HEADER + 3.0],
                style::MUTED,
                0.8,
            );
        }
        for (i, lot) in visible.enumerate() {
            let row_y = y + CATALOGUE_HEADER + i as f32 * CATALOGUE_ROW;
            if style::contains([x, row_y, w, CATALOGUE_ROW], screen.mouse)
                && let Some([sx, sy, sw, sh]) = boxes[lot.slot]
            {
                ui.fill([x + 2.0, row_y, w - 4.0, CATALOGUE_ROW], 0x99394c62);
                for edge in [
                    [sx, sy, sw, 1.0],
                    [sx, sy + sh - 1.0, sw, 1.0],
                    [sx, sy, 1.0, sh],
                    [sx + sw - 1.0, sy, 1.0, sh],
                ] {
                    ui.fill(edge, 0xff000000 | style::GOOD);
                }
            }
            let Details::Lot {
                price,
                seller,
                count,
                ends,
            } = &lot.preview.details
            else {
                continue;
            };
            let fields = [
                format!("{count} × {}", lot.preview.title),
                format!(
                    "{} · {} {}",
                    language.text("Всего", "Total"),
                    economy::fmt(*price),
                    language.text("мон.", "coins")
                ),
                format!("{} · {seller}", language.text("Продавец", "Seller")),
                format!("{} · {ends}", language.text("Осталось", "Ends in")),
            ];
            for (row, label) in fields.iter().enumerate() {
                ui.text(
                    &ui.clip(label, width),
                    [x + 6.0, row_y + 2.0 + row as f32 * 10.0],
                    if row == 0 { style::TEXT } else { style::MUTED },
                    0.8,
                );
            }
        }
        let surface = (rows.len() > capacity).then_some((rect, capacity));
        state(|s| {
            s.catalogue = Some(Catalogue {
                window: window.clone(),
                revision,
                inventory: screen.rect,
                rows,
                checked,
                offset,
                surface,
            })
        });
    });
}

pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) {
    let Some(window) = activate(host, screen) else {
        return;
    };
    if !review_enabled(host) {
        clear_window();
        return;
    }
    let empty_cursor = matches!(window.menu.carried(host), Some(None));
    let held = state(|s| {
        if window.kind != Kind::Auction || !empty_cursor {
            s.catalogue = None;
        }
        s.review.take()
    });
    if !empty_cursor {
        return;
    }
    let (Some(kinds), Some(boxes)) = (window.menu.slot_kinds(host), window.menu.slot_boxes(host))
    else {
        state(|s| s.catalogue = None);
        return;
    };
    let hover = item_hover(&boxes, screen.mouse, window.kind);
    if !top_slots(&kinds)
        || !identified(host, &window)
    {
        state(|s| s.catalogue = None);
        return;
    }
    if window.kind == Kind::Auction {
        draw_catalogue(host, screen, draw, &window, &boxes);
    } else {
        read_market(host, screen, &window);
    }
    let observed = hover.and_then(|slot| {
        let stack = window.menu.slot(host, slot).flatten()?;
        let preview = preview(host, &stack, window.kind)?;
        Some((slot, stack, preview))
    });
    let enabled = state(|s| !s.catalogue_only && s.review_sent.as_ref() != Some(&window));
    let live_revision = enabled.then(|| window.menu.state_id(host)).flatten();
    let (preview, capture, anchor) = match observed {
        Some((slot, stack, preview)) => {
            let capture = can_review(&window, live_revision).map(|revision| Review {
                window: window.clone(),
                revision,
                slot,
                stack,
                preview: preview.clone(),
                hover: screen.mouse,
                inventory: screen.rect,
                action: [0.0; 4],
                observed: Instant::now(),
            });
            (preview, capture, screen.mouse)
        }
        None => {
            let Some(r) = held.filter(|r| enabled && review_matches(host, screen, r)) else {
                return;
            };
            (r.preview.clone(), Some(r.clone()), r.hover)
        }
    };
    let language = public_chat::state(|s| s.settings.language);
    let rows = match preview.details {
        Details::Prices { buy, sell } => {
            let price = |value: Option<economy::Coins>| {
                value.map(economy::fmt).unwrap_or_else(|| "—".into())
            };
            [
                format!(
                    "{} · {}",
                    language.text("Купить за шт.", "Buy each"),
                    price(buy)
                ),
                format!(
                    "{} · {}",
                    language.text("Продать за шт.", "Sell each"),
                    price(sell)
                ),
            ]
        }
        Details::Lot {
            price,
            seller,
            count,
            ..
        } => [
            format!(
                "{count} × · {} {}",
                economy::fmt(price),
                language.text("мон.", "coins")
            ),
            format!("{} · {seller}", language.text("Продавец", "Seller")),
        ],
    };
    public_chat_view::draw_on_screen(host, draw, |host, ui| {
        if current_container(host, screen).as_ref() != Some(&window) {
            return;
        }
        let usable = capture.as_ref().filter(|r| review_matches(host, screen, r));
        let size = ui.canvas.size();
        let card = usable
            .and_then(|_| panel_rect(size, screen.rect, anchor, true))
            .map(|rect| (rect, usable))
            .or_else(|| panel_rect(size, screen.rect, anchor, false).map(|rect| (rect, None)));
        let Some((rect, review)) = card else {
            return;
        };
        let [x, y, w, _] = rect;
        ui.rounded(rect, 3.0, 0xee172132);
        ui.text(
            &ui.clip(&preview.title, w - 12.0),
            [x + 6.0, y + 6.0],
            style::TEXT,
            1.0,
        );
        ui.text(
            &ui.clip(&rows[0], w - 12.0),
            [x + 6.0, y + 19.0],
            style::TEXT,
            1.0,
        );
        ui.text(
            &ui.clip(&rows[1], w - 12.0),
            [x + 6.0, y + 32.0],
            style::MUTED,
            1.0,
        );
        if let Some(r) = review {
            let action = review_button(rect);
            let fill = if style::contains(action, screen.mouse) {
                style::BORDER
            } else {
                style::RAISED
            };
            ui.rounded(action, 2.0, 0xff000000 | fill);
            ui.text(
                &ui.clip(
                    language.text("Открыть лот", "Review listing"),
                    action[2] - 8.0,
                ),
                [action[0] + 4.0, action[1] + 4.0],
                style::TEXT,
                0.85,
            );
            let mut shown = r.clone();
            shown.action = action;
            state(|s| s.review = Some(shown));
        } else {
            ui.text(
                language.text("Только просмотр", "Preview only"),
                [x + 6.0, y + 43.0],
                style::MUTED,
                0.75,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(now: Instant, scope: &str, epoch: u64, generation: u64, title: &str) -> Container {
        let player = mod_api::__private::game::player_ref(
            mod_api::EntityRef::new(mod_api::WorldEpoch::new(epoch), 1),
            42,
        );
        Container {
            session: Session {
                scope: scope.into(),
                started: now,
                epoch,
            },
            menu: mod_api::__private::game::menu_ref(player, 12, generation),
            title: title.into(),
            kind: Kind::Auction,
        }
    }

    fn forward(source: &Container, now: Instant) -> Route {
        Route {
            source: source.clone(),
            expected: Arrow::Next
                .destination(auction_page(&source.title).unwrap())
                .unwrap(),
            reverse: Arrow::Previous,
            layout: ArrowLayout::Numbered,
            at: now,
        }
    }

    #[test]
    fn verifies_exact_live_spectral_arrows_and_preserves_legacy_arrows() {
        let current = auction_page("Auction House · 2/5 0c").unwrap();
        let live_arrows = [
            (Arrow::Previous, 47, "Previous page · 1"),
            (Arrow::Next, 51, "Next page · 3"),
        ];
        for (arrow, slot, title) in live_arrows {
            let (page, _) = arrow.destination(current).unwrap();
            assert_eq!(arrow.slot(), slot);
            assert!(
                arrow.layout("minecraft:spectral_arrow", title, 1, page)
                    == Some(ArrowLayout::Numbered)
            );
            assert!(
                arrow
                    .reverse()
                    .layout("minecraft:spectral_arrow", title, 1, page)
                    .is_none()
            );
            assert!(arrow.layout("minecraft:arrow", title, 1, page).is_none());
        }
        for title in [
            "Next page · 9",
            "Next page · 2",
            "Next page · +3",
            "Next page · 03",
            "Next page · 3 extra",
            "Next page",
        ] {
            assert!(
                Arrow::Next
                    .layout("minecraft:spectral_arrow", title, 1, 3)
                    .is_none(),
                "{title}"
            );
        }
        assert!(
            Arrow::Next
                .layout("minecraft:spectral_arrow", "Next page · 3", 2, 3)
                .is_none()
        );
        assert!(
            Arrow::Next.layout("minecraft:arrow", "Next page", 1, 3) == Some(ArrowLayout::Plain)
        );
        assert!(
            Arrow::Previous.layout("minecraft:arrow", "Предыдущая страница", 1, 1)
                == Some(ArrowLayout::Plain)
        );
        assert!(Arrow::Previous.destination((1, 5)).is_none());
        assert!(Arrow::Next.destination((5, 5)).is_none());
    }

    #[test]
    fn manual_page_two_revalidates_exact_receiver_without_reusing_rows_or_review() {
        let now = Instant::now();
        let first = page(now, "server#account", 1, 21, "Auction House · 1/5 0c");
        let second = page(now, "server#account", 1, 23, "Auction House · 2/5 0c");
        let mut state = State {
            active: Some(first.clone()),
            review_sent: Some(first.clone()),
            review_press: Some(None),
            catalogue: Some(Catalogue {
                window: first.clone(),
                revision: 6,
                inventory: [1.0; 4],
                rows: Vec::new().into(),
                checked: now,
                offset: 3,
                surface: None,
            }),
            ..State::default()
        };
        let route = forward(&first, now);
        let (reverse, layout, source_page) = route.return_arrow().unwrap();
        assert_eq!(source_page, 1);
        assert!(
            reverse.layout(
                "minecraft:spectral_arrow",
                "Previous page · 2",
                1,
                source_page
            ) != Some(layout)
        );
        assert!(reverse.layout("minecraft:arrow", "Previous page", 1, source_page) != Some(layout));
        state.await_page(route, true);
        assert!(state.catalogue.is_none() && state.review_sent.is_none());
        assert!(matches!(state.review_press, Some(None)));
        state.opened_packet(Some(&first.session), now);
        state.initialized(Some(second.clone()), now);
        assert!(state.activate(second.clone(), now, false).is_none());
        assert!(state.catalogue.is_none());
        let verified = reverse.layout(
            "minecraft:spectral_arrow",
            "Previous page · 1",
            1,
            source_page,
        ) == Some(layout);
        assert_eq!(
            state.activate(second.clone(), now, verified),
            Some(second.clone())
        );
        assert!(state.catalogue_only);
        assert_eq!(
            state.activate(second, now, true).unwrap().title,
            "Auction House · 2/5 0c"
        );
        assert!(state.catalogue_only);
    }

    #[test]
    fn pagination_rejects_unhandled_effect_close_expiry_and_intervening_receiver() {
        let now = Instant::now();
        let first = page(now, "server#account", 1, 21, "Auction House · 1/5 0c");
        let second = page(now, "server#account", 1, 23, "Auction House · 2/5 0c");
        for refusal in 0..8 {
            let mut state = State {
                active: Some(first.clone()),
                ..State::default()
            };
            // Without a confirmed native pickup (including canceled/nonhandled input), nothing arms.
            if refusal != 0 {
                state.await_page(forward(&first, now), true);
            } else {
                state.await_page(forward(&first, now), false);
            }
            if refusal == 1 {
                state.clear_window();
            }
            let at = if refusal == 2 {
                now + PAGE_WINDOW + Duration::from_millis(1)
            } else {
                now
            };
            state.opened_packet(Some(&first.session), at);
            match refusal {
                3 => state.initialized(None, now),
                4 => state.initialized(
                    Some(page(now, "server#account", 1, 22, "Auction House · 3/5 0c")),
                    now,
                ),
                5 => state.initialized(Some(page(now, "other#account", 1, 23, &second.title)), now),
                6 => state.initialized(Some(first.clone()), now),
                7 => state.opened_packet(Some(&first.session), now),
                _ => {}
            }
            state.initialized(Some(second.clone()), now);
            assert!(
                state.activate(second.clone(), now, true).is_none(),
                "{refusal}"
            );
            assert!(state.catalogue.is_none());
        }
    }

    #[test]
    fn only_a_matching_recent_manual_command_arms_this_connection() {
        let now = Instant::now();
        let session = Session {
            scope: "realm#account".into(),
            started: now,
            epoch: 5,
        };
        let p = Pending {
            session: session.clone(),
            kind: Kind::Auction,
            at: now,
        };
        assert_eq!(command_kind(" ah "), Some(Kind::Auction));
        assert_eq!(command_kind("market"), Some(Kind::Market));
        for other in [
            "ah sell",
            "market iron_ingot",
            "marketplace",
            "auction",
            "AH",
        ] {
            assert_eq!(command_kind(other), None, "{other}");
        }
        assert!(p.accepts(&session, Kind::Auction, now + OPEN_WINDOW));
        assert!(!p.accepts(
            &session,
            Kind::Auction,
            now + OPEN_WINDOW + Duration::from_millis(1)
        ));
        assert!(!p.accepts(&session, Kind::Market, now));
        assert!(!p.accepts(
            &Session {
                epoch: 6,
                ..session.clone()
            },
            Kind::Auction,
            now
        ));
        assert!(!p.accepts(
            &Session {
                started: now + OPEN_WINDOW,
                ..session
            },
            Kind::Auction,
            now
        ));
    }

    #[test]
    fn recognized_titles_are_browse_screens_not_reviews_or_arbitrary_substrings() {
        assert_eq!(
            title_kind("Auction House · 1/5            0c"),
            Some(Kind::Auction)
        );
        assert_eq!(title_kind("Рынок"), Some(Kind::Market));
        for title in [
            "My Auction House",
            "Auction House · 5/1 0c",
            "Auction House · 1/5 0c extra",
            "Review Listing #787           0c",
            "Buy 16 for 11 coins",
            "Market Confirmation",
            "Ярмарка",
        ] {
            assert_eq!(title_kind(title), None, "{title}");
        }
    }

    #[test]
    fn preview_reads_only_exact_open_container_roles_and_unique_goods_slots() {
        let mut kinds = vec![MenuSlotKind::Storage; STORAGE];
        kinds.extend((0..36).map(MenuSlotKind::Player));
        assert!(top_slots(&kinds));
        kinds[0] = MenuSlotKind::Other;
        assert!(!top_slots(&kinds));
        kinds[0] = MenuSlotKind::Storage;
        kinds[STORAGE] = MenuSlotKind::Player(1);
        assert!(!top_slots(&kinds));

        let mut slots = vec![None; STORAGE + 36];
        slots[8] = Some([20.0, 20.0, 16.0, 16.0]);
        assert_eq!(item_hover(&slots, [21.0, 21.0], Kind::Auction), Some(8));
        slots[8] = None;
        slots[4] = Some([20.0, 20.0, 16.0, 16.0]);
        assert_eq!(item_hover(&slots, [21.0, 21.0], Kind::Auction), None);
        slots[4] = None;
        slots[STORAGE] = Some([20.0, 20.0, 16.0, 16.0]);
        assert_eq!(item_hover(&slots, [21.0, 21.0], Kind::Market), None);
        slots[8] = Some([20.0, 20.0, 16.0, 16.0]);
        assert_eq!(item_hover(&slots, [21.0, 21.0], Kind::Market), None);
    }

    #[test]
    fn observed_lore_uses_shared_amounts_without_partial_or_duplicate_lots() {
        let lines = |lines: &[&str]| {
            lines
                .iter()
                .map(|line| line.to_string())
                .collect::<Vec<_>>()
        };
        let mut lot = lines(&[
            "Buy Now · 1,500 coins",
            "Seller · nal3xon",
            "Ends in 1d 19h",
            "Left-click: review listing",
        ]);
        assert_eq!(
            details(Kind::Auction, 16, &lot),
            Some(Details::Lot {
                price: 150_000,
                seller: "nal3xon".into(),
                count: 16,
                ends: "1d 19h".into(),
            })
        );
        let mut ambiguous = lot.clone();
        ambiguous.push("Left-click: buy immediately".into());
        assert_eq!(details(Kind::Auction, 16, &ambiguous), None);
        lot.push("Buy Now · 1 coins".into());
        assert_eq!(details(Kind::Auction, 16, &lot), None);
        assert_eq!(
            details(
                Kind::Auction,
                16,
                &lines(&["Buy Now · 2 coins", "Seller · Alex"])
            ),
            None
        );
        let price = lines(&["Price: 2.5 coins each, to buy or sell"]);
        assert_eq!(
            details(Kind::Market, 1, &price),
            Some(Details::Prices {
                buy: Some(250),
                sell: Some(250)
            })
        );
        assert_eq!(
            details(Kind::Market, 1, &lines(&["Buy 2 for 3 coins"])),
            None
        );
        assert_eq!(
            details(
                Kind::Market,
                1,
                &lines(&["Price: 1 coins", "Price: 2 coins"])
            ),
            None
        );
    }

    #[test]
    fn review_requires_paged_auction_and_a_fresh_unmodified_press() {
        assert_eq!(
            auction_page("Auction House · 1/5            0c"),
            Some((1, 5))
        );
        assert_eq!(auction_page("Auction House"), None);
        assert_eq!(auction_page("Review Listing #787           0c"), None);
        assert_eq!(auction_page("Auction House · 1/5 0c confirmation"), None);
        assert!(deliberate_press(0, 0, false));
        assert!(!deliberate_press(1, 0, false));
        assert!(!deliberate_press(0, 1, false));
        assert!(!deliberate_press(0, 0, true));
        let now = Instant::now();
        assert!(fresh(now, now + REVIEW_WINDOW));
        assert!(!fresh(now, now + REVIEW_WINDOW + Duration::from_millis(1)));
        assert!(!fresh(now + Duration::from_millis(1), now));
    }

    #[test]
    fn review_button_is_outside_native_inventory_and_missing_on_compact_layouts() {
        let inventory = [200.0, 60.0, 176.0, 174.0];
        let right = panel_rect([640.0, 350.0], inventory, [210.0, 62.0], true).unwrap();
        let button = review_button(right);
        assert!(button[0] > inventory[0] + inventory[2]);
        assert!(button[1] + button[3] <= right[1] + right[3]);
        assert!(style::contains(button, [button[0] + 1.0, button[1] + 1.0]));
        assert!(!style::contains(button, [211.0, 63.0]));
        assert!(
            panel_rect(
                [320.0, 220.0],
                [72.0, 20.0, 176.0, 174.0],
                [100.0, 50.0],
                true
            )
            .is_none()
        );
    }

    #[test]
    fn catalogue_reads_only_unique_visible_storage_lot_slots() {
        let inventory = [200.0, 60.0, 176.0, 174.0];
        let mut boxes = vec![None; STORAGE + 36];
        boxes[8] = Some([210.0, 80.0, 16.0, 16.0]);
        boxes[4] = Some([230.0, 80.0, 16.0, 16.0]);
        boxes[46] = Some([250.0, 80.0, 16.0, 16.0]);
        boxes[STORAGE] = Some([270.0, 80.0, 16.0, 16.0]);
        assert!(visible_goods_slot(&boxes, inventory, 8));
        assert!(!visible_goods_slot(&boxes, inventory, 4));
        assert!(!visible_goods_slot(&boxes, inventory, 46));
        assert!(!visible_goods_slot(&boxes, inventory, STORAGE));
        boxes[STORAGE] = boxes[8];
        assert!(!visible_goods_slot(&boxes, inventory, 8));
        boxes[8] = Some([192.0, 80.0, 16.0, 16.0]);
        assert!(!visible_goods_slot(&boxes, inventory, 8));
    }

    #[test]
    fn catalogue_layout_and_wheel_do_not_change_server_pages() {
        let inventory = [200.0, 60.0, 176.0, 174.0];
        let (r, rows) = catalogue_rect([640.0, 350.0], inventory).unwrap();
        assert!(rows >= 3);
        assert!(r[0] + r[2] <= inventory[0] - 8.0);
        assert!(r[1] >= inventory[1] + 65.0);
        assert!(r[1] + r[3] <= 350.0);
        assert!(catalogue_rect([320.0, 220.0], [72.0, 20.0, 176.0, 174.0]).is_none());
        assert_eq!(row_offset(0, 40, 4, -999.0), 1);
        assert_eq!(row_offset(36, 40, 4, -1.0), 36);
        assert_eq!(row_offset(8, 3, 4, 0.0), 0);
        assert_eq!(row_offset(0, 40, 4, 1.0), 0);
        assert_eq!(row_offset(3, 40, 4, f64::NAN), 3);
    }

    #[test]
    fn preview_panel_fits_only_outside_the_inventory() {
        let inventory = [200.0, 60.0, 176.0, 174.0];
        let right = panel_rect([640.0, 350.0], inventory, [210.0, 62.0], false).unwrap();
        assert!(right[0] >= 384.0 && right[0] + right[2] <= 640.0);
        let left = panel_rect([640.0, 350.0], inventory, [360.0, 62.0], false).unwrap();
        assert!(left[0] + left[2] <= 192.0 && left[0] >= 0.0);
        assert!(
            panel_rect(
                [320.0, 220.0],
                [72.0, 20.0, 176.0, 174.0],
                [100.0, 50.0],
                false
            )
            .is_none()
        );
    }
}

#[derive(Clone)]
pub(crate) struct Controls {
    owner: Session,
    pub hud: bool,
    pub running: bool,
}

struct Market {
    owner: Session,
    book: economy::Book,
    hud: bool,
    queue: std::collections::VecDeque<String>,
    due: Instant,
    scan: Option<(MenuRef, i32, Instant)>,
}

fn market() -> std::sync::MutexGuard<'static, Option<Market>> {
    static MARKET: Mutex<Option<Market>> = Mutex::new(None);
    MARKET.lock().unwrap_or_else(|e| e.into_inner())
}

impl Market {
    fn new(owner: Session, hud: bool) -> Self {
        Self { owner, book: economy::Book::default(), hud, queue: Default::default(), due: Instant::now(), scan: None }
    }

    fn now(&self) -> u64 { self.owner.started.elapsed().as_millis() as u64 + 1 }

    fn controls(&self) -> Controls {
        Controls { owner: self.owner.clone(), hud: self.hud, running: !self.queue.is_empty() }
    }

    fn next(&mut self, now: Instant) -> Option<String> {
        if now < self.due { return None }
        if now.duration_since(self.due) > Duration::from_secs(30) { self.queue.clear(); }
        let item = self.queue.pop_front()?;
        self.due = now + Duration::from_secs(3);
        Some(format!("/worth {item}"))
    }

    fn line(&self, id: &str, language: crate::language::Language) -> Option<String> {
        let q = self.book.quotes.get(id)?;
        let age = self.now().saturating_sub(q.at) / 1000;
        if age >= 600 || (q.buy.is_none() && q.sell.is_none()) { return None }
        let price = |p: Option<economy::Coins>| p.map(economy::fmt).unwrap_or_else(|| "—".into());
        let item = id.strip_prefix("minecraft:").unwrap_or(id).replace('_', " ");
        Some(format!("{item} · {} / {} · {age}{}", price(q.buy), price(q.sell), language.text("с", "s")))
    }
}

fn input_id(id: &str) -> Option<String> {
    let name = id.strip_prefix("minecraft:")?;
    (!name.is_empty() && name.len() <= 100 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')).then(|| name.to_owned())
}

fn inventory(host: &dyn ClientHost) -> Option<(MenuRef, usize)> {
    let player = host.local_player()?;
    let menu = player.container_menu(host)?;
    let hand = player.selected_slot(host)?;
    (hand < 9 && menu.kind(host) == Some(None) && menu.slot_count(host) == Some(46)).then_some((menu, hand + 36))
}

pub(crate) fn prices(host: &dyn ClientHost, l: crate::language::Language, rows: &mut Vec<String>) -> Option<Controls> {
    let owner = session(host)?;
    let prefs = public_economy::preferences();
    if !prefs.flag("enabled") { return None }
    let mut guard = market();
    if guard.as_ref().is_none_or(|m| m.owner != owner) { *guard = Some(Market::new(owner, prefs.flag("hud"))); }
    let m = guard.as_ref()?;
    let mut entries: Vec<_> = m.book.quotes.iter().map(|(id, q)| (std::cmp::Reverse(q.at), id)).collect();
    entries.sort_unstable();
    rows.splice(0..0, entries.into_iter().filter_map(|(_, id)| m.line(id, l)).take(256));
    Some(m.controls())
}

pub(crate) fn change(host: &dyn ClientHost, c: Controls, hud: bool) -> Result<(), String> {
    let l = public_chat::settings(host).language;
    let err = l.text("Цены недоступны.", "Prices unavailable.").to_owned();
    if session(host).as_ref() != Some(&c.owner) || !public_economy::preferences().flag("enabled") { return Err(err) }
    let mut queue = std::collections::VecDeque::new();
    if !hud && !c.running {
        let (menu, hand) = inventory(host).ok_or_else(|| err.clone())?;
        for slot in std::iter::once(hand).chain(9..45) {
            if let Some(stack) = menu.slot(host, slot).flatten()
                && let Some(id) = stack.item().id(host).and_then(|id| input_id(&id))
                && !queue.contains(&id)
            {
                queue.push_back(id);
                if queue.len() == 8 { break }
            }
        }
        if queue.is_empty() { return Err(l.text("Инвентарь пуст.", "Inventory is empty.").into()) }
    }
    let mut guard = market();
    let Some(m) = guard.as_mut().filter(|m| m.owner == c.owner && c.hud == m.hud && c.running == !m.queue.is_empty()) else { return Err(err) };
    if hud { m.hud = !m.hud } else {
        m.queue = queue;
        m.due = m.due.max(Instant::now());
    }
    Ok(())
}

pub(crate) fn price_tick(host: &mut dyn ClientHost) {
    if market().is_none() { return }
    let owner = session(host);
    let enabled = public_economy::preferences().flag("enabled");
    let ready = host.playing() && host.window_focused() && !host.is_paused() && !host.reload_overlay_visible()
        && (host.observed_screen_id().is_none() || host.mod_screen() == Some(runtime::ID));
    let command = {
        let mut guard = market();
        let Some(m) = guard.as_mut() else { return };
        if !enabled || owner.as_ref() != Some(&m.owner) { *guard = None; return }
        if !ready { return }
        m.next(Instant::now())
    };
    if let Some(command) = command && host.send_chat(&command).is_err()
        && let Some(m) = market().as_mut() { m.queue.clear(); }
}

pub(crate) fn system_price(host: &dyn ClientHost, line: &str) {
    if line.len() > TEXT_LIMIT { return }
    let text = runtime::strip_formatting(line);
    if economy::quote_item(text.trim()).is_none() && economy::unsupported_item(text.trim()).is_none() { return }
    let Some(owner) = session(host) else { return };
    let prefs = public_economy::preferences();
    if !prefs.flag("enabled") { return }
    let mut guard = market();
    if guard.as_ref().is_none_or(|m| m.owner != owner) { *guard = Some(Market::new(owner, prefs.flag("hud"))); }
    if let Some(m) = guard.as_mut() {
        let now = m.now();
        m.book.server(&text, now);
    }
}

fn read_market(host: &dyn ClientHost, screen: &ScreenView<'_>, window: &Container) {
    let Some(rev) = window.menu.state_id(host) else { return };
    let now = Instant::now();
    if market().as_ref().is_some_and(|m| m.owner == window.session && m.scan.is_some_and(|(menu, r, at)|
        menu == window.menu && r == rev && now.duration_since(at) < Duration::from_secs(2))) { return }
    let mut quotes = Vec::new();
    for slot in 0..GOODS {
        if let Some(stack) = window.menu.slot(host, slot).flatten()
            && let Some(id) = stack.item().id(host)
            && input_id(&id).is_some()
            && let Some(Preview { details: Details::Prices { buy, sell }, .. }) = preview(host, &stack, Kind::Market)
        {
            quotes.push((id, buy, sell));
        }
    }
    if !catalogue_current(host, screen, window, rev) { return }
    let hud = public_economy::preferences().flag("hud");
    let mut guard = market();
    if guard.as_ref().is_none_or(|m| m.owner != window.session) { *guard = Some(Market::new(window.session.clone(), hud)); }
    if let Some(m) = guard.as_mut() {
        m.scan = Some((window.menu, rev, now));
        let at = m.now();
        for (id, buy, sell) in quotes { m.book.observe(&id, buy, sell, at, "/market"); }
    }
}

pub(crate) fn price_hud(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    use crate::{gui_canvas::{self, Canvas, HostMeasure}, ui_canvas::Ui};
    if !market().as_ref().is_some_and(|m| m.hud) || !host.playing() || host.hud_mode() != mod_api::HudMode::AllVisible
        || host.observed_screen_id().is_some() || host.reload_overlay_visible() { return }
    let (Some(owner), Some((menu, hand))) = (session(host), inventory(host)) else { return };
    let Some(id) = menu.slot(host, hand).flatten().and_then(|s| s.item().id(host)) else { return };
    let prefs = public_chat::settings(host);
    let Some(line) = market().as_ref().filter(|m| m.owner == owner).and_then(|m| m.line(&id, prefs.language)) else { return };
    let measure = HostMeasure(host);
    let _ = draw.draw_gui(&mut |canvas| {
        let size = canvas.size();
        if size[0] < 240.0 || size[1] < 160.0 { return Ok(()) }
        let mut recording = Canvas::new(size);
        let mut ui = Ui { canvas: &mut recording, measure: &measure, prefs: prefs.appearance };
        let width = (ui.width(&line) + 12.).min(size[0] - 16.);
        let x = (size[0] - width) / 2.;
        ui.rounded([x, 26., width, 16.], 4., 0xd0000000 | style::SURFACE);
        ui.text(&ui.clip(&line, width - 10.), [x+5., 30.], style::TEXT, 1.);
        gui_canvas::replay(&recording.finish(), canvas);
        Ok(())
    });
}

#[test]
fn price_requests_are_read_only_spaced_and_expire() {
    for s in ["minecraft:", "mod:item", "minecraft:foo bar", "minecraft:foo/ah", "minecraft:foo\nstop"] { assert!(input_id(s).is_none()); }
    let now = Instant::now();
    let mut m = Market::new(Session { scope: "a".into(), started: now, epoch: 1 }, false);
    m.queue = ["minecraft:stone", "minecraft:iron_ingot", "minecraft:glass"].into_iter().filter_map(input_id).collect();
    let start = m.due;
    assert_eq!(m.next(start).as_deref(), Some("/worth stone"));
    assert!(m.next(start + Duration::from_secs(2)).is_none());
    assert_eq!(m.next(start + Duration::from_secs(3)).as_deref(), Some("/worth iron_ingot"));
    assert!(m.next(start + Duration::from_secs(38)).is_none());
    assert!(m.queue.is_empty());
    assert!(m.book.server("stone: 3.01 coins each, to buy or sell.", 1));
    assert!(m.line("minecraft:stone", public_chat::state(|s| s.settings.language)).unwrap().contains("3.01 / 3.01"));
    m.owner.started = now - Duration::from_secs(601);
    assert!(m.line("minecraft:stone", public_chat::state(|s| s.settings.language)).is_none());
}
