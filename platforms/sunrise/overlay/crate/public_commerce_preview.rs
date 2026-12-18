use crate::{
    client_host::RemoteSession, client_state, economy, public_chat, public_chat_view,
    public_economy, runtime, ui_style as style,
};
use mod_api::{ClientHost, DrawContext, ItemStack, MenuRef, MenuSlotKind, ScreenView};
use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const OPEN_WINDOW: Duration = Duration::from_secs(8);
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
        s.active = None;
        s.pending = pending;
    });
}

pub fn reset() {
    state(|s| *s = State::default());
}

pub fn closing(screen: &ScreenView<'_>) {
    if screen.id == "inventory" {
        reset();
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
    let (page, balance) = t.strip_prefix("Auction House · ")?.split_once(' ')?;
    let (page, last) = page.split_once('/')?;
    let page: u32 = page.parse().ok()?;
    let last: u32 = last.parse().ok()?;
    economy::money(balance.trim().strip_suffix('c')?)?;
    (page > 0 && page <= last).then_some(Kind::Auction)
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
        reset();
        return None;
    };
    let now = Instant::now();
    state(|s| {
        if s.active.as_ref() == Some(&container) {
            return Some(container);
        }
        s.active = None;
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
        || slot >= GOODS
        || !rect.is_some_and(|r| r[2] == 16.0 && r[3] == 16.0)
        || (kind == Kind::Auction && [1, 2, 4, 6].contains(&slot))
    {
        return None;
    }
    Some(slot)
}

#[derive(Debug, PartialEq, Eq)]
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
            if !lore.iter().any(|line| line == "Left-click: review listing") {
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

fn panel_rect(size: [f32; 2], inventory: [f32; 4], cursor: [f32; 2]) -> Option<[f32; 4]> {
    if !size
        .iter()
        .chain(&inventory)
        .chain(&cursor)
        .all(|n| n.is_finite())
        || inventory[0] < 0.0
        || inventory[1] < 0.0
        || inventory[2] <= 0.0
        || inventory[0] + inventory[2] > size[0]
        || inventory[1] + 52.0 > size[1]
    {
        return None;
    }
    let [x, y, width, _] = inventory;
    let left = (x - 16.0).min(188.0);
    let right = (size[0] - x - width - 16.0).min(188.0);
    let right_of_cursor = cursor[0] <= x + width * 0.5;
    let left_panel = (left >= 112.0).then_some([x - 8.0 - left, y, left, 52.0]);
    let right_panel = (right >= 112.0).then_some([x + width + 8.0, y, right, 52.0]);
    if right_of_cursor {
        right_panel.or(left_panel)
    } else {
        left_panel.or(right_panel)
    }
}

pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) {
    let Some(window) = activate(host, screen) else {
        return;
    };
    let prefs = public_economy::preferences();
    if !prefs.flag("enabled") || !prefs.flag("overlay") {
        reset();
        return;
    }
    if !matches!(window.menu.carried(host), Some(None)) {
        return;
    }
    let Some(kinds) = window.menu.slot_kinds(host) else {
        return;
    };
    let Some(boxes) = window.menu.slot_boxes(host) else {
        return;
    };
    if !top_slots(&kinds) {
        return;
    }
    let Some(slot) = item_hover(&boxes, screen.mouse, window.kind) else {
        return;
    };
    if !identified(host, &window) {
        return;
    }
    let Some(stack) = window.menu.slot(host, slot).flatten() else {
        return;
    };
    let Ok(lore) = stack.lore(host) else {
        return;
    };
    if lore.len() > LORE_LIMIT {
        return;
    }
    let Some(lore) = lore
        .iter()
        .map(|line| bounded_text(&host.text_string(line)))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    let Some(details) = details(window.kind, stack.count(), &lore) else {
        return;
    };
    let language = public_chat::state(|s| s.settings.language);
    let item = name(host, &stack)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let id = stack.item().id(host)?;
            bounded_text(id.strip_prefix("minecraft:").unwrap_or(id)).map(|id| id.replace('_', " "))
        })
        .unwrap_or_default();
    if item.is_empty() || current_container(host, screen).as_ref() != Some(&window) {
        return;
    }
    let rows = match details {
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
        let Some(rect) = panel_rect(ui.canvas.size(), screen.rect, screen.mouse) else {
            return;
        };
        let [x, y, w, _] = rect;
        ui.rounded(rect, 3.0, 0xee172132);
        ui.text(
            &ui.clip(&item, w - 12.0),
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
        ui.text(
            language.text("Только просмотр", "Preview only"),
            [x + 6.0, y + 43.0],
            style::MUTED,
            0.75,
        );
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
    fn preview_panel_fits_only_outside_the_inventory() {
        let inventory = [200.0, 60.0, 176.0, 174.0];
        let right = panel_rect([640.0, 350.0], inventory, [210.0, 62.0]).unwrap();
        assert!(right[0] >= 384.0 && right[0] + right[2] <= 640.0);
        let left = panel_rect([640.0, 350.0], inventory, [360.0, 62.0]).unwrap();
        assert!(left[0] + left[2] <= 192.0 && left[0] >= 0.0);
        assert!(panel_rect([320.0, 220.0], [72.0, 20.0, 176.0, 174.0], [100.0, 50.0]).is_none());
    }
}
