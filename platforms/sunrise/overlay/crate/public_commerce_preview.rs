use crate::{
    client_host::RemoteSession, client_state, economy, public_chat, public_chat_view,
    public_economy, runtime, ui_style as style,
};
use mod_api::{
    ClientHost, DrawContext, ItemStack, MenuClick, MenuRef, MenuSlotKind, MouseButton, ScreenView,
};
use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const OPEN_WINDOW: Duration = Duration::from_secs(8);
const REVIEW_WINDOW: Duration = Duration::from_secs(6);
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

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    active: Option<Container>,
    review: Option<Review>,
    review_press: Option<Option<Review>>,
    review_sent: Option<Container>,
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
    state(|s| *s = State::default());
}

fn clear_window() {
    state(|s| {
        s.active = None;
        s.pending = None;
        s.review = None;
        s.review_sent = None;
    });
}

pub fn closing(screen: &ScreenView<'_>) {
    if screen.id == "inventory" {
        clear_window();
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
    auction_page(t).then_some(Kind::Auction)
}

fn auction_page(title: &str) -> bool {
    fn parse(title: &str) -> Option<(u32, u32)> {
        let (page, balance) = title.strip_prefix("Auction House · ")?.split_once(' ')?;
        let (page, last) = page.split_once('/')?;
        economy::money(balance.trim().strip_suffix('c')?)?;
        Some((page.parse().ok()?, last.parse().ok()?))
    }
    parse(title).is_some_and(|(page, last)| page > 0 && page <= last)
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
    if screen.id != "inventory" || !state(|s| s.pending.is_some() || s.active.is_some()) {
        return None;
    }
    let Some(container) = current_container(host, screen) else {
        clear_window();
        return None;
    };
    let now = Instant::now();
    state(|s| {
        if s.active.as_ref() == Some(&container) {
            return Some(container);
        }
        s.active = None;
        s.review = None;
        s.review_sent = None;
        if s.pending
            .take()
            .is_some_and(|p| p.accepts(&container.session, container.kind, now))
        {
            s.active = Some(container.clone());
            Some(container)
        } else {
            None
        }
    })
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

fn item_hover(rects: &[Option<[f32; 4]>], cursor: [f32; 2], kind: Kind) -> Option<usize> {
    if rects.len() != STORAGE + 36 {
        return None;
    }
    let mut hits = rects
        .iter()
        .enumerate()
        .filter(|(_, rect)| rect.is_some_and(|r| style::contains(r, cursor)));
    let (slot, rect) = hits.next()?;
    if hits.next().is_some()
        || !goods_slot(kind, slot)
        || !rect.is_some_and(|r| r[2] == 16.0 && r[3] == 16.0)
    {
        return None;
    }
    Some(slot)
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
            economy::duration(one_field(lore, "Ends in ")?)?;
            if !economy::valid_seller(seller) {
                return None;
            }
            Some(Details::Lot {
                price,
                seller: seller.to_owned(),
                count,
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
    (window.kind == Kind::Auction && auction_page(&window.title))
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
            s.review.as_ref().is_some_and(|shown| {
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

pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) {
    let Some(window) = activate(host, screen) else {
        return;
    };
    if !review_enabled(host) {
        clear_window();
        return;
    }
    let held = state(|s| s.review.take());
    if !matches!(window.menu.carried(host), Some(None)) {
        return;
    }
    let Some(kinds) = window.menu.slot_kinds(host) else {
        return;
    };
    let Some(boxes) = window.menu.slot_boxes(host) else {
        return;
    };
    let hover = item_hover(&boxes, screen.mouse, window.kind);
    if (hover.is_none() && held.is_none()) || !top_slots(&kinds) || !identified(host, &window) {
        return;
    }
    let observed = hover.and_then(|slot| {
        let stack = window.menu.slot(host, slot).flatten()?;
        let preview = preview(host, &stack, window.kind)?;
        Some((slot, stack, preview))
    });
    let enabled = !state(|s| s.review_sent.as_ref() == Some(&window));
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
        assert!(auction_page("Auction House · 1/5            0c"));
        assert!(!auction_page("Auction House"));
        assert!(!auction_page("Review Listing #787           0c"));
        assert!(!auction_page("Auction House · 1/5 0c confirmation"));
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
