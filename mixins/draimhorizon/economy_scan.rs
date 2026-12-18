// A scanner may click navigation only, never an item, buy/sell button or bid.
use claim_borders_relay_client::translation::Language;
use std::collections::{BTreeSet, VecDeque};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Market,
    Auction,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub slot: usize,
    pub item: String,
    /// The stack size the server shows (a lot's amount on the new auction pages).
    pub count: u32,
    pub name: String,
    pub lore: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Page {
    pub family: Kind,
    pub fingerprint: u64,
    pub buttons: Vec<Button>,
    /// "Auction House · 2/5" in the window title: this page and the page count.
    pub position: Option<(u32, u32)>,
    pub review_id: Option<u64>,
    /// The balance printed in the title, without its unit.
    pub balance: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Category,
    Goods,
    Listing,
    Preview,
    Back,
    Previous,
    Next,
    Close,
    Balance,
    News,
    Help,
    Mine,
    Mail,
    ClaimAll,
    Claim,
    Buy(u32),
    Sell(u32),
    SellAll,
    Chart(u8),
    Bid,
    Inspect,
}
impl Role {
    pub fn service(self) -> bool {
        !matches!(
            self,
            Self::Category
                | Self::Goods
                | Self::Listing
                | Self::Preview
                | Self::Claim
                | Self::Inspect
        )
    }
    pub fn transaction(self) -> bool {
        matches!(
            self,
            Self::Buy(_) | Self::Sell(_) | Self::SellAll | Self::Bid | Self::Claim | Self::ClaimAll
        )
    }
    pub fn navigation(self) -> bool {
        matches!(
            self,
            Self::Category
                | Self::Goods
                | Self::Back
                | Self::Previous
                | Self::Next
                | Self::Close
                | Self::Mine
                | Self::Mail
                | Self::Chart(_)
        )
    }
}
pub fn listing_text(b: &Button) -> Option<String> {
    // Encoded stacks carry the server's listing facts in their final lore lines.
    // A custom item name must not override those facts.
    if let Some(at) = b.lore.iter().rposition(|l| l.starts_with('#')) {
        let first = &b.lore[at];
        if first.split('·').count() == 4 {
            return Some(first.clone());
        }
        if let Some(lines) = b.lore.get(at..at + 4) {
            let text = lines.join(" · ");
            if text.len() <= 4096 {
                return Some(text);
            }
        }
    }
    if b.name.starts_with('#') && b.name.split('·').count() == 4 {
        Some(b.name.clone())
    } else {
        review_listing_text(b)
    }
}
/// Lot numbers the mod makes up for lots whose page does not show one; never sent to the server.
pub const SYNTHETIC_LOT: u64 = 1 << 62;
pub fn synthetic_lot(id: u64) -> bool {
    id >= SYNTHETIC_LOT
}
/// The current auction pages show each lot as lore ("Buy Now · 50 coins", "Seller · Alex",
/// "Ends in 1d 2h") without its number; only its review page names it ("Listing #787 · 16 ×
/// Iron Ingot"). Both become the classic "#id count title · price · seller · time left" text,
/// a browse lot with a made-up number tied to its slot and terms.
fn review_listing_text(b: &Button) -> Option<String> {
    let line = |prefix: &str| b.lore.iter().find_map(|l| l.strip_prefix(prefix));
    let price = line("Buy Now · ")?;
    let seller = line("Seller · ")?;
    let ends = line("Ends in ")?;
    let (id, count, title) = if let Some(rest) = b.name.strip_prefix("Listing #") {
        let (id, rest) = rest.split_once(" · ")?;
        let (count, title) = rest.split_once(" × ")?;
        (
            id.parse::<u64>().ok()?,
            count.parse::<u32>().ok()?,
            title.to_owned(),
        )
    } else {
        let title = if b.name.trim().is_empty() {
            item_title(&b.item)
        } else {
            b.name.clone()
        };
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for part in [
            &b.slot.to_string(),
            &b.item,
            &b.count.to_string(),
            price,
            seller,
        ] {
            for byte in part.bytes().chain([0]) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        (SYNTHETIC_LOT | (hash % SYNTHETIC_LOT), b.count, title)
    };
    let text = format!("#{id} {count} {title} · {price} · {seller} · {ends} left");
    (id > 0 && count > 0 && !title.contains('·') && text.len() <= 4096).then_some(text)
}
/// "minecraft:iron_ingot" → "Iron Ingot", for stacks without a display name.
fn item_title(item: &str) -> String {
    item.rsplit(':')
        .next()
        .unwrap_or(item)
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// What a server window's title says about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Title {
    pub family: Kind,
    pub position: Option<(u32, u32)>,
    pub review_id: Option<u64>,
    /// The balance the auction prints at the title's end ("… 1,250c"), without its unit.
    pub balance: Option<String>,
}
pub fn title(raw: &str) -> Option<Title> {
    let raw = raw.trim();
    let lower = raw.to_lowercase();
    let family = |family| {
        Some(Title {
            family,
            position: None,
            review_id: None,
            balance: None,
        })
    };
    match lower.as_str() {
        // /shop opens the same menu as /market.
        "market" | "shop" | "рынок" | "маркет" | "магазин" => {
            return family(Kind::Market);
        }
        "auction house" | "аукцион" | "аукционный дом" => {
            return family(Kind::Auction);
        }
        _ => {}
    }
    // The auction pads its title to put the balance at the right edge.
    let (head, balance) = match raw.rsplit_once("  ") {
        Some((head, tail)) => {
            let value = tail.trim().strip_suffix('c')?;
            super::claim_borders_economy::money(value)?;
            (head.trim_end(), Some(value.to_owned()))
        }
        None => (raw, None),
    };
    let mut review_id = None;
    let position = if let Some(rest) = head.strip_prefix("Auction House · ") {
        let (page, pages) = rest.split_once('/')?;
        let (page, pages) = (page.parse::<u32>().ok()?, pages.parse::<u32>().ok()?);
        if !(1..=pages).contains(&page) {
            return None;
        }
        Some((page, pages))
    } else if head == "Auction House" {
        None
    } else {
        review_id = Some(real_id(head.strip_prefix("Review Listing #")?)?);
        None
    };
    Some(Title {
        family: Kind::Auction,
        position,
        review_id,
        balance,
    })
}
fn real_id(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|&id| id > 0 && !synthetic_lot(id))
}
fn unique(buttons: &[Button], matches: impl Fn(&Button) -> bool) -> Option<&Button> {
    let mut found = buttons.iter().filter(|b| matches(b));
    let button = found.next()?;
    found.next().is_none().then_some(button)
}
fn one<'a>(lines: &'a [String], prefix: &str) -> Option<&'a str> {
    let mut found = lines
        .iter()
        .filter_map(|line| line.trim().strip_prefix(prefix));
    let value = found.next()?;
    (!value.is_empty() && found.next().is_none()).then_some(value)
}
fn offer_text(b: &Button, id: u64, count: u32, title: &str) -> Option<String> {
    let price = one(&b.lore, "Buy Now · ")?;
    let seller = one(&b.lore, "Seller · ")?;
    let ends = one(&b.lore, "Ends in ")?;
    super::claim_borders_economy::money(price.strip_suffix(" coins")?)?;
    let text = format!("#{id} {count} {title} · {price} · {seller} · {ends} left");
    if text.len() > 4096 || title.contains('·') {
        return None;
    }
    super::claim_borders_economy::listing(&text, &b.item, 0, 0).map(|_| text)
}
fn selected_filters(page: &Page) -> Option<[String; 3]> {
    let mut values = [String::new(), String::new(), String::new()];
    for (i, (slot, item, name)) in [
        (1, "minecraft:bell", "Type"),
        (2, "minecraft:hopper", "Category"),
        (6, "minecraft:comparator", "Sort"),
    ]
    .into_iter()
    .enumerate()
    {
        let button = unique(&page.buttons, |b| b.slot == slot)?;
        if button.item != item || button.name != name {
            return None;
        }
        let choice = one(&button.lore, "▶ ")?;
        if choice.len() > 128 {
            return None;
        }
        values[i] = choice.to_string();
    }
    Some(values)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LotLocation {
    page: u32,
    pages: u32,
    filters: [String; 3],
    offer: Button,
}
fn visible_offer(b: &Button) -> Option<Button> {
    if b.name.len() > 512
        || b.item.len() > 128
        || b.lore.len() > 24
        || b.lore.iter().map(String::len).sum::<usize>() > 4096
        || one(&b.lore, "Left-click: ") != Some("review listing")
        || one(&b.lore, "Ends in ").is_none()
    {
        return None;
    }
    let mut terms = b.clone();
    terms
        .lore
        .retain(|line| !line.trim().starts_with("Ends in "));
    Some(terms)
}
fn browse_context(page: &Page) -> Option<((u32, u32), [String; 3])> {
    if page.family != Kind::Auction
        || page.review_id.is_some()
        || !unique(&page.buttons, |b| b.slot == 53)
            .is_some_and(|button| role(page, button) == Role::Close)
        || !unique(&page.buttons, |b| b.slot == 4)
            .is_some_and(|button| role(page, button) == Role::Help)
    {
        return None;
    }
    Some((page.position?, selected_filters(page)?))
}
pub fn lot_location(page: &Page, b: &Button) -> Option<LotLocation> {
    if b.slot >= 45 || role(page, b) != Role::Listing {
        return None;
    }
    let ((current, pages), filters) = browse_context(page)?;
    Some(LotLocation {
        page: current,
        pages,
        filters,
        offer: visible_offer(b)?,
    })
}
impl LotLocation {
    fn id(&self) -> u64 {
        let hash = format!("{:?}", (&self.page, &self.filters, &self.offer))
            .bytes()
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        SYNTHETIC_LOT | (hash % SYNTHETIC_LOT)
    }
}
pub fn listing_text_at(page: &Page, b: &Button) -> Option<String> {
    if page.family != Kind::Auction {
        return None;
    }
    if page.position.is_some() {
        let loc = lot_location(page, b)?;
        let name = if b.name.trim().is_empty() || b.name.contains('·') {
            item_title(&b.item)
        } else {
            b.name.clone()
        };
        return offer_text(b, loc.id(), b.count, &name);
    }
    if let Some(id) = page.review_id {
        let (seen, count, name) = review_summary(b)?;
        return (seen == id)
            .then(|| offer_text(b, id, count, name))
            .flatten();
    }
    listing_text(b)
}
fn review_summary(b: &Button) -> Option<(u64, u32, &str)> {
    if (b.slot, b.item.as_str(), b.count) != (22, "minecraft:book", 1) {
        return None;
    }
    let (id, rest) = b.name.strip_prefix("Listing #")?.split_once(" · ")?;
    let (count, name) = rest.split_once(" × ")?;
    Some((real_id(id)?, count.parse().ok()?, name))
}
pub fn verified_review_id(page: &Page, buy: &Button) -> Option<u64> {
    if page.family != Kind::Auction
        || page.position.is_some()
        || (buy.slot, buy.item.as_str(), buy.count) != (40, "minecraft:lime_concrete", 1)
        || unique(&page.buttons, |b| b.slot == 40) != Some(buy)
        || one(&buy.lore, "Left-click: ") != Some("buy now")
        || !unique(&page.buttons, |b| b.slot == 45)
            .is_some_and(|button| role(page, button) == Role::Back)
        || !unique(&page.buttons, |b| b.slot == 53)
            .is_some_and(|button| role(page, button) == Role::Close)
    {
        return None;
    }
    let confirmed_id = page.review_id?;
    let summary = unique(&page.buttons, |b| b.slot == 22)?;
    let (seen, count, _) = review_summary(summary)?;
    let item = unique(&page.buttons, |b| b.slot == 4 && b.count == count)?;
    let text = listing_text_at(page, summary)?;
    let offer = super::claim_borders_economy::listing(&text, &item.item, 0, 0)?;
    let price = buy.name.strip_prefix("Buy for ")?.strip_suffix(" coins")?;
    (seen == confirmed_id && offer.cost == super::claim_borders_economy::money(price)?)
        .then_some(confirmed_id)
}
#[derive(Debug, PartialEq, Eq)]
pub enum ReviewStep {
    Wait,
    Navigate(Button, u32),
    Review(Button),
    Cancel,
}
pub struct ReviewSeek {
    target: LotLocation,
    token: String,
    from: Option<u32>,
    expected: Option<u32>,
    asked: u64,
}
impl ReviewSeek {
    pub fn new(target: LotLocation, token: String, asked: u64) -> Self {
        Self {
            target,
            token,
            from: None,
            expected: None,
            asked,
        }
    }
    pub fn advance(&mut self, token: String, from: u32, expected: u32) {
        self.token = token;
        self.from = Some(from);
        self.expected = Some(expected);
    }
    pub fn expired(&self, now: u64) -> bool {
        now.checked_sub(self.asked).is_none_or(|age| age > 20_000)
    }
    pub fn step(&self, page: &Page, token: &str, now: u64) -> ReviewStep {
        let Some(((current, pages), filters)) = browse_context(page) else {
            return ReviewStep::Cancel;
        };
        if self.expired(now) || pages != self.target.pages || filters != self.target.filters {
            return ReviewStep::Cancel;
        }
        if let Some(expected) = self.expected {
            if self.from == Some(current) && self.token == token {
                return ReviewStep::Wait;
            }
            if current != expected {
                return ReviewStep::Cancel;
            }
        } else if self.token != token {
            return ReviewStep::Cancel;
        }
        match self.target.page.cmp(&current) {
            std::cmp::Ordering::Equal => {
                let found = unique(&page.buttons, |b| {
                    b.slot < 45
                        && role(page, b) == Role::Listing
                        && visible_offer(b).is_some_and(|mut offer| {
                            offer.slot = self.target.offer.slot;
                            offer == self.target.offer
                        })
                });
                match found {
                    Some(b) if b.slot == self.target.offer.slot => ReviewStep::Review(b.clone()),
                    _ => ReviewStep::Cancel,
                }
            }
            direction => {
                let (towards, next, names) = if direction.is_gt() {
                    (Role::Next, current + 1, ["Next page", "Следующая страница"])
                } else {
                    (
                        Role::Previous,
                        current - 1,
                        ["Previous page", "Предыдущая страница"],
                    )
                };
                unique(&page.buttons, |b| {
                    role(page, b) == towards
                        && names.iter().any(|name| {
                            b.name
                                .strip_prefix(name)
                                .and_then(|tail| tail.strip_prefix(" · "))
                                .and_then(|ordinal| ordinal.parse::<u32>().ok())
                                == Some(next)
                        })
                })
                .map_or(ReviewStep::Cancel, |button| {
                    ReviewStep::Navigate(button.clone(), next)
                })
            }
        }
    }
}
/// The auction's filters show every lot: all listing types, all categories.
pub fn unfiltered(page: &Page) -> bool {
    let shows = |slot: usize, item: &str, choice: &str| {
        page.buttons
            .iter()
            .any(|b| b.slot == slot && b.item == item && b.lore.iter().any(|l| l.trim() == choice))
    };
    shows(1, "minecraft:bell", "▶ All Listings") && shows(2, "minecraft:hopper", "▶ All categories")
}
/// A page arrow of either layout: an arrow named "Next page", or a spectral arrow named
/// "Next page · 3" on the current auction.
fn page_arrow(b: &Button, slot: usize, names: [&str; 2]) -> bool {
    b.slot == slot
        && matches!(
            b.item.as_str(),
            "minecraft:arrow" | "minecraft:spectral_arrow"
        )
        && names.iter().any(|n| {
            b.name == *n
                || b.name
                    .strip_prefix(n)
                    .and_then(|rest| rest.strip_prefix(" · "))
                    .is_some_and(|page| page.parse::<u32>().is_ok())
        })
}
pub fn market_detail(page: &Page) -> bool {
    page.family == Kind::Market
        && page.buttons.iter().any(|b| {
            [39, 41].contains(&b.slot)
                && matches!(b.item.as_str(), "minecraft:map" | "minecraft:filled_map")
                && b.name.starts_with("Price chart")
        })
}
pub fn role(page: &Page, b: &Button) -> Role {
    use Role::*;
    let name = b.name.as_str();
    if b.slot == 53 && b.item == "minecraft:barrier" && matches!(name, "Close" | "Закрыть") {
        return Close;
    }
    if b.slot == 48
        && b.item == "minecraft:gold_ingot"
        && (name.starts_with("Balance:") || name.starts_with("Баланс:"))
    {
        return Balance;
    }
    if b.item == "minecraft:arrow" && b.slot == 45 && matches!(name, "Back" | "Назад") {
        return Back;
    }
    if page_arrow(b, 47, ["Previous page", "Предыдущая страница"]) {
        return Previous;
    }
    if page_arrow(b, 51, ["Next page", "Следующая страница"]) {
        return Next;
    }
    match page.family {
        Kind::Market => {
            if b.slot == 46
                && b.item == "minecraft:paper"
                && (name.contains("Movers over 24") || name.contains("Динамика"))
            {
                return News;
            }
            if market_detail(page) {
                if b.slot == 13 {
                    return Preview;
                }
                for (slot, n) in [(19, 1), (20, 16), (21, 64)] {
                    if b.slot == slot
                        && b.item == "minecraft:lime_concrete"
                        && name.starts_with(&format!("Buy {n} for "))
                    {
                        return Buy(n);
                    }
                }
                for (slot, n) in [(23, 1), (24, 16), (25, 64)] {
                    if b.slot == slot
                        && b.item == "minecraft:red_concrete"
                        && name.starts_with(&format!("Sell {n} for "))
                    {
                        return Sell(n);
                    }
                }
                if b.slot == 31 && b.item == "minecraft:hopper" && name.starts_with("Sell all ") {
                    return SellAll;
                }
                if [39, 41].contains(&b.slot)
                    && matches!(b.item.as_str(), "minecraft:map" | "minecraft:filled_map")
                    && name.starts_with("Price chart")
                {
                    return Chart(if b.slot == 39 { 1 } else { 7 });
                }
            }
            if b.slot < 45
                && b.lore.iter().any(|l| {
                    l.strip_suffix(" items")
                        .is_some_and(|n| n.parse::<u32>().is_ok())
                })
            {
                return Category;
            }
            if b.slot < 45
                && b.lore
                    .iter()
                    .any(|l| l.starts_with("Price: ") || l.starts_with("Цена: "))
            {
                return Goods;
            }
        }
        Kind::Auction => {
            if b.slot == 24 && b.item == "minecraft:red_stained_glass_pane" && name == "Back" {
                return Back;
            }
            // The current layout: filters on top, services along the bottom row.
            match (b.slot, b.item.as_str(), name) {
                (1, "minecraft:bell", "Type")
                | (2, "minecraft:hopper", "Category")
                | (6, "minecraft:comparator", "Sort") => return Category,
                (4, "minecraft:book", "Auction House") => return Help,
                (50, "minecraft:player_head", "My Trades") => return Mine,
                // Its left click claims the mailbox at once.
                (52, "minecraft:chest", "Claim Items") => return ClaimAll,
                (40, "minecraft:lime_concrete" | "minecraft:gray_concrete", _)
                    if name.starts_with("Buy for ") =>
                {
                    return Buy(0);
                }
                _ => {}
            }
            if b.slot == 46 && b.item == "minecraft:chest" && name.starts_with("Your listings") {
                return Mine;
            }
            if b.slot == 50 && b.item == "minecraft:barrel" && name.starts_with("Your mail") {
                return Mail;
            }
            if b.slot == 49 && b.item == "minecraft:book" {
                return Help;
            }
            if b.slot == 49 && b.item == "minecraft:hopper" && name == "Claim everything" {
                return ClaimAll;
            }
            if b.slot == 20 && b.item == "minecraft:lime_concrete" {
                if name.starts_with("Buy ") {
                    return Buy(0);
                }
                if name.starts_with("Bid ") {
                    return Bid;
                }
            }
            if listing_text(b).is_some() {
                return if b.slot == 22
                    && (b.name.starts_with("Listing #")
                        || page
                            .buttons
                            .iter()
                            .any(|b| b.slot == 20 && b.item == "minecraft:lime_concrete"))
                {
                    Preview
                } else {
                    Listing
                };
            }
            if b.slot < 45
                && (name.starts_with("Claim ") || b.lore.iter().any(|l| l.starts_with("Claim ")))
            {
                return Claim;
            }
            if b.slot < 45 && name.ends_with(" listings)") {
                return Category;
            }
        }
    }
    Inspect
}
// A confirmation expires, and cannot be replayed after a page, slot or price update.
pub fn confirmed_button(
    page: &Page,
    window: &str,
    expected_window: &str,
    button: &Button,
    prepared_at: u64,
    now: u64,
    (expected_review_id, expected_seek): (Option<u64>, Option<&ReviewSeek>),
) -> bool {
    now >= prepared_at
        && now - prepared_at <= 10_000
        && window == expected_window
        && unique(&page.buttons, |b| b.slot == button.slot) == Some(button)
        && if let Some(seek) = expected_seek {
            expected_review_id.is_none()
                && match seek.step(page, window, now) {
                    ReviewStep::Navigate(next, _) | ReviewStep::Review(next) => next == *button,
                    ReviewStep::Wait | ReviewStep::Cancel => false,
                }
        } else {
            match (page.family, role(page, button)) {
                (Kind::Auction, Role::Buy(_)) => {
                    expected_review_id.is_some()
                        && verified_review_id(page, button) == expected_review_id
                }
                (Kind::Auction, Role::Bid | Role::Listing) => false,
                _ => expected_review_id.is_none(),
            }
        }
}
#[derive(Clone, Debug)]
pub enum Step {
    Wait,
    Click(usize),
    Finished,
    Stopped(Stop),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    OtherMenu,
    TimeLimit,
    PageNotChanged,
    PageLimit,
    CategoriesChanged,
}
impl Stop {
    pub fn label_in(self, language: Language) -> &'static str {
        match self {
            Self::OtherMenu => language.text("Открыто другое меню", "Another menu opened"),
            Self::TimeLimit => language.text(
                "Сканирование ограничено 10 минутами",
                "Scan limited to 10 minutes",
            ),
            Self::PageNotChanged => language.text(
                "Сервер не переключил страницу",
                "Server did not change the page",
            ),
            Self::PageLimit => language.text("Достигнут предел страниц", "Page limit reached"),
            Self::CategoriesChanged => {
                language.text("Список категорий изменился", "Category list changed")
            }
        }
    }
}
/// How long the server's window may be missing before the catalogue session is over. The engine
/// leaves the container screen only on an explicit ContainerClose, and a server swapping one
/// window for the next sends the close and the open back to back; this only has to outlast the
/// gap between two network polls, and a longer absence is a real close. A wrong value costs
/// convenience, not data: ending the session never prunes the saved lots.
pub const WINDOW_GRACE_MS: u64 = 1500;
/// How long the server's window has been missing: the one owner of the grace rule, shared by
/// the catalogue walk and the catalogue session.
#[derive(Default)]
pub struct Absence(Option<u64>);
impl Absence {
    /// Called every frame with whether the window is missing. True once it has been missing
    /// for longer than the grace period.
    pub fn gone(&mut self, away: bool, now: u64) -> bool {
        if !away {
            self.0 = None;
            return false;
        }
        now.saturating_sub(*self.0.get_or_insert(now)) > WINDOW_GRACE_MS
    }
}
/// One opening of the auction catalogue. Every new opening walks the auction again, however
/// recently the last walk finished; frames of one opening, a walk already under way and a
/// window swapped for a moment never start a second walk.
#[derive(Default)]
pub struct Session {
    shown: bool,
    away: Absence,
}
impl Session {
    pub fn shown(&self) -> bool {
        self.shown
    }
    /// Called every frame with whether the server's window is open. True when the session ended.
    pub fn window(&mut self, open: bool, now: u64) -> bool {
        if self.away.gone(!open, now) && self.shown {
            self.shown = false;
            return true;
        }
        false
    }
    /// The auction's home page is on screen: whether a walk should start now.
    pub fn home(&mut self, walking: bool, refresh: bool) -> bool {
        let opening = !std::mem::replace(&mut self.shown, true);
        !walking && (opening || refresh)
    }
    /// The catalogue stepped aside for a server page (My listings, Mail).
    pub fn leave(&mut self) {
        self.shown = false;
    }
}
pub fn page_fingerprint(family: Kind, position: Option<(u32, u32)>, buttons: &[Button]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(&family).hash(&mut hash);
    position.hash(&mut hash);
    for b in buttons {
        (&b.slot, &b.item, &b.count, &b.name, &b.lore).hash(&mut hash);
    }
    hash.finish()
}
fn auction_control<'a>(page: &'a Page, slot: usize, item: &str, name: &str) -> Option<&'a Button> {
    let mut buttons = page.buttons.iter().filter(|b| b.slot == slot);
    let b = buttons.next()?;
    (buttons.next().is_none() && b.item == item && b.name == name).then_some(b)
}
fn auction_context(page: &Page) -> Option<String> {
    let [kind, category, sort] = selected_filters(page)?;
    let search = auction_control(page, 46, "minecraft:spyglass", "Search")?;
    let close = auction_control(page, 53, "minecraft:barrier", "Close")?;
    let help = auction_control(page, 4, "minecraft:book", "Auction House")?;
    (page.review_id.is_none()
        && kind == "All Listings"
        && category == "All categories"
        && search.lore == ["Left-click: search in chat"]
        && role(page, close) == Role::Close
        && role(page, help) == Role::Help)
        .then_some(sort)
}
fn numbered_arrow(
    page: &Page,
    slot: usize,
    english: &str,
    russian: &str,
    target: Option<u32>,
) -> bool {
    let mut buttons = page.buttons.iter().filter(|b| b.slot == slot);
    match (target, buttons.next()) {
        (None, None) => true,
        (Some(target), Some(b)) => {
            buttons.next().is_none()
                && page_arrow(b, slot, [english, russian])
                && b.name.rsplit_once(" · ").and_then(|(_, n)| n.parse().ok()) == Some(target)
        }
        _ => false,
    }
}
fn numbered_page(page: &Page, number: u32, total: u32) -> Option<String> {
    if !(1..=total).contains(&number)
        || !numbered_arrow(
            page,
            47,
            "Previous page",
            "Предыдущая страница",
            (number > 1).then(|| number - 1),
        )
        || !numbered_arrow(
            page,
            51,
            "Next page",
            "Следующая страница",
            (number < total).then(|| number + 1),
        )
    {
        return None;
    }
    let mut goods = page.buttons.iter().filter(|b| (9..45).contains(&b.slot));
    let listing = |b: &Button| {
        role(page, b) == Role::Listing
            && listing_text_at(page, b).is_some_and(|text| {
                super::claim_borders_economy::listing(&text, &b.item, 0, 0).is_some()
            })
    };
    (goods.next().is_some_and(listing) && goods.all(listing))
        .then(|| auction_context(page))
        .flatten()
}
struct PageSample {
    position: Option<(u32, u32)>,
    buttons: Vec<Button>,
}
#[derive(Default)]
pub struct Scanner {
    pub active: bool,
    pub kind: Option<Kind>,
    pub pages: u32,
    /// The walk reached the end of the whole auction; limits, timeouts and stops leave it false.
    pub complete: bool,
    /// Lots the server counted on the home page ("All listings (264 listings)").
    expected: Option<u32>,
    /// Lot numbers seen on the pages of this walk.
    lots: BTreeSet<u64>,
    listing_pages: u32,
    last_listing: Option<u64>,
    modern: Option<(u32, u32, String)>,
    saw_numbered: bool,
    invalid_numbered: bool,
    candidate: Option<PageSample>,
    blank_since: Option<u64>,
    categories: VecDeque<(usize, String)>,
    home_seen: bool,
    in_category: bool,
    waiting: Option<(Option<u32>, u64, u64)>,
    last: u64,
    started: u64,
}
impl Scanner {
    pub fn start(&mut self, kind: Kind, now: u64) {
        *self = Self {
            active: true,
            kind: Some(kind),
            started: now,
            ..Self::default()
        };
    }
    pub fn stop(&mut self) {
        self.active = false;
        self.waiting = None;
    }
    pub fn observed_auction_lots(&self) -> &BTreeSet<u64> {
        &self.lots
    }
    pub fn observed_auction_pages(&self) -> u32 {
        if self.saw_numbered {
            self.modern.as_ref().map_or(0, |(last, _, _)| *last)
        } else {
            self.listing_pages
        }
    }
    pub fn next(&mut self, page: &Page, now: u64, delay: u64, limit: u32) -> Step {
        if !self.active {
            return Step::Wait;
        }
        if self.kind != Some(page.family) {
            self.stop();
            return Step::Stopped(Stop::OtherMenu);
        }
        if now.saturating_sub(self.started) > 600000 {
            self.stop();
            return Step::Stopped(Stop::TimeLimit);
        }
        let number = page.position.map(|(number, _)| number);
        if let Some((old_number, old, at)) = self.waiting {
            let unchanged = match old_number {
                Some(old_number) => number == Some(old_number),
                None => old == page.fingerprint,
            };
            if unchanged {
                if now.saturating_sub(at) > 8000 {
                    self.stop();
                    return Step::Stopped(Stop::PageNotChanged);
                }
                return Step::Wait;
            }
            self.waiting = None;
        }
        if now.saturating_sub(self.last) < delay {
            return Step::Wait;
        }
        if self.pages >= limit {
            self.stop();
            return Step::Stopped(Stop::PageLimit);
        }
        if page.family == Kind::Auction {
            // OpenScreen installs an empty window and the slots follow in later packets, so a
            // blank page is a window not filled yet, never the end of the auction.
            if page.buttons.is_empty() {
                let since = *self.blank_since.get_or_insert(now);
                if now.saturating_sub(since) > 8000 {
                    self.stop();
                    return Step::Stopped(Stop::PageNotChanged);
                }
                return Step::Wait;
            }
            self.blank_since = None;
            if self.candidate.as_ref().is_none_or(|sample| {
                sample.position != page.position || sample.buttons != page.buttons
            }) {
                self.candidate = Some(PageSample {
                    position: page.position,
                    buttons: page.buttons.clone(),
                });
                return Step::Wait;
            }
            if let Some((number, total)) = page.position {
                self.saw_numbered = true;
                match (self.modern.as_mut(), numbered_page(page, number, total)) {
                    (None, Some(sort)) if number == 1 => {
                        self.modern = Some((number, total, sort));
                    }
                    (Some((last, expected, context)), Some(sort))
                        if last.checked_add(1) == Some(number)
                            && *expected == total
                            && *context == sort =>
                    {
                        *last = number;
                    }
                    _ => self.invalid_numbered = true,
                }
            } else if self.saw_numbered {
                self.invalid_numbered = true;
            }
            for b in page.buttons.iter().filter(|b| b.slot < 45) {
                if role(page, b) == Role::Listing
                    && let Some(id) = listing_number(page, b)
                    && self.lots.len() < 20_000
                {
                    self.lots.insert(id);
                }
            }
            if page.position.is_none()
                && page.buttons.iter().any(|b| role(page, b) == Role::Listing)
                && self.last_listing != Some(page.fingerprint)
            {
                self.last_listing = Some(page.fingerprint);
                self.listing_pages += 1;
            }
        }
        let arrow = |slot: usize, name: &str| {
            page.buttons.iter().any(|b| match name {
                "Back" => {
                    b.slot == slot && b.item == "minecraft:arrow" && role(page, b) == Role::Back
                }
                _ => page_arrow(b, slot, [name, "Следующая страница"]),
            })
        };
        let click = match page.family {
            Kind::Auction => {
                if let Some(b) = page.buttons.iter().find(|b| {
                    b.slot == 10
                        && b.item == "minecraft:nether_star"
                        && (b.name.starts_with("All listings (")
                            || b.name.starts_with("Все лоты ("))
                }) {
                    if self.expected.is_none() {
                        self.expected = Some(count_in(&b.name).unwrap_or(u32::MAX));
                    }
                    // The server's own count of zero is the evidence of an empty auction.
                    (self.expected != Some(0)).then_some(b.slot)
                } else if arrow(51, "Next page") {
                    Some(51)
                } else {
                    None
                }
            }
            Kind::Market => {
                let home = !arrow(45, "Back")
                    && page.buttons.iter().any(|b| {
                        b.slot < 45
                            && b.lore.iter().any(|s| {
                                s.strip_suffix(" items")
                                    .or_else(|| s.strip_suffix(" предметов"))
                                    .is_some_and(|n| n.parse::<u32>().is_ok())
                            })
                    });
                if home {
                    if !self.home_seen {
                        self.home_seen = true;
                        self.categories.extend(
                            page.buttons
                                .iter()
                                .filter(|b| {
                                    b.slot < 45
                                        && b.lore.iter().any(|s| {
                                            s.strip_suffix(" items")
                                                .is_some_and(|n| n.parse::<u32>().is_ok())
                                        })
                                })
                                .map(|b| (b.slot, b.name.clone())),
                        );
                    }
                    if self.in_category {
                        self.categories.pop_front();
                        self.in_category = false;
                    }
                    match self.categories.front() {
                        Some((slot, name))
                            if page
                                .buttons
                                .iter()
                                .any(|b| b.slot == *slot && b.name == *name) =>
                        {
                            self.in_category = true;
                            Some(*slot)
                        }
                        Some(_) => {
                            self.stop();
                            return Step::Stopped(Stop::CategoriesChanged);
                        }
                        None => None,
                    }
                } else if arrow(51, "Next page") {
                    Some(51)
                } else if self.home_seen && arrow(45, "Back") {
                    Some(45)
                } else {
                    None
                }
            }
        };
        if let Some(slot) = click {
            self.candidate = None;
            self.pages += 1;
            self.last = now;
            self.waiting = Some((number, page.fingerprint, now));
            Step::Click(slot)
        } else {
            self.pages += 1;
            self.complete = self.reached_the_end(page);
            self.stop();
            Step::Finished
        }
    }
    fn reached_the_end(&self, page: &Page) -> bool {
        if page.family != Kind::Auction {
            return false;
        }
        if self.saw_numbered {
            return !self.invalid_numbered
                && self.modern.as_ref().is_some_and(|(last, total, _)| {
                    last == total && page.position == Some((*last, *total))
                });
        }
        match self.expected {
            Some(0) => self.lots.is_empty(),
            Some(n) if n != u32::MAX => {
                self.pages >= 2
                    && self.lots.len() == n as usize
                    && page.buttons.iter().any(|b| role(page, b) == Role::Listing)
                    && (self.listing_pages < 2
                        || page.buttons.iter().any(|b| role(page, b) == Role::Previous))
            }
            _ => {
                self.lots.is_empty()
                    && auction_context(page).is_some()
                    && page.buttons.iter().any(|b| {
                        b.slot == 22
                            && b.item == "minecraft:paper"
                            && b.name == "No matching listings"
                    })
                    && !page
                        .buttons
                        .iter()
                        .any(|b| matches!(role(page, b), Role::Previous | Role::Next))
            }
        }
    }
}
/// The lot number of a listing button ("#1165 64 Netherrack · …").
fn listing_number(page: &Page, b: &Button) -> Option<u64> {
    listing_text_at(page, b)?
        .strip_prefix('#')?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}
/// The number inside the first parenthesis of "All listings (264 listings)".
fn count_in(name: &str) -> Option<u32> {
    let rest = name.split_once(" (")?.1;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let after = rest[digits.len()..].chars().next();
    (!digits.is_empty() && matches!(after, Some(' ' | ')')))
        .then(|| digits.parse().ok())
        .flatten()
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A button of the current auction, as captured from play.playhorizon.dev.
    fn live(slot: usize, item: &str, count: u32, name: &str, lore: &[&str]) -> Button {
        Button {
            slot,
            item: format!("minecraft:{item}"),
            count,
            name: name.into(),
            lore: lore.iter().map(|l| (*l).into()).collect(),
        }
    }
    fn live_page(page: u32, pages: u32, lots: &[(usize, &str, u32, &str, &str)]) -> Page {
        let mut buttons = vec![
            live(
                1,
                "bell",
                1,
                "Type",
                &["▶ All Listings", "  Buy Now", "  Auctions"],
            ),
            live(
                2,
                "hopper",
                1,
                "Category",
                &["▶ All categories", "  Copper"],
            ),
            live(
                4,
                "book",
                1,
                "Auction House",
                &["Sale fee · 3%", "/ah help · commands"],
            ),
            live(6, "comparator", 1, "Sort", &["▶ Cheapest", "  Newest"]),
            live(46, "spyglass", 1, "Search", &["Left-click: search in chat"]),
            live(
                49,
                "writable_book",
                1,
                "Create Listing",
                &["Left-click: choose an item"],
            ),
            live(
                50,
                "player_head",
                1,
                "My Trades",
                &["Left-click: My Listings (0)"],
            ),
            live(52, "chest", 1, "Claim Items", &["Left-click: claim now"]),
            live(53, "barrier", 1, "Close", &[]),
        ];
        if page > 1 {
            buttons.push(live(
                47,
                "spectral_arrow",
                1,
                &format!("Previous page · {}", page - 1),
                &[],
            ));
        }
        if page < pages {
            buttons.push(live(
                51,
                "spectral_arrow",
                1,
                &format!("Next page · {}", page + 1),
                &[],
            ));
        }
        for (slot, item, count, price, seller) in lots {
            buttons.push(live(
                *slot,
                item,
                *count,
                "",
                &[
                    &format!("Buy Now · {price}"),
                    &format!("Seller · {seller}"),
                    "Ends in 1d 19h",
                    "Left-click: review listing",
                ],
            ));
        }
        Page {
            family: Kind::Auction,
            fingerprint: 1000 + u64::from(page),
            buttons,
            position: Some((page, pages)),
            review_id: None,
            balance: Some("0".into()),
        }
    }
    #[test]
    fn current_auction_titles_carry_page_and_balance() {
        let t = title("Auction House · 1/5            0c").unwrap();
        assert_eq!(
            (t.family, t.position, t.balance.as_deref()),
            (Kind::Auction, Some((1, 5)), Some("0"))
        );
        let t = title("Auction House · 12/40   1,250.5c").unwrap();
        assert_eq!(
            (t.position, t.balance.as_deref()),
            (Some((12, 40)), Some("1,250.5"))
        );
        let t = title("Auction House                   0c").unwrap();
        assert_eq!((t.family, t.position), (Kind::Auction, None));
        assert_eq!(
            title("Review Listing #787             0c")
                .unwrap()
                .review_id,
            Some(787)
        );
        assert_eq!(title("Auction House").unwrap().family, Kind::Auction);
        assert_eq!(title("Shop").unwrap().family, Kind::Market);
        for other in [
            "My Auctions                      0c",
            "Auction House · 6/5   0c",
            "Auction House · 1/5   lots",
            "Review Listing #78x   0c",
            "Review Listing #0   0c",
            "Review Listing #18446744073709551616   0c",
            "Review Listing #4611686018427387904   0c",
            "Chest",
        ] {
            assert_eq!(title(other), None, "{other}");
        }
    }
    #[test]
    fn current_auction_lots_read_without_a_number_and_reviews_with_one() {
        let page = live_page(1, 5, &[(40, "iron_ingot", 16, "1,500 coins", "nal3xon")]);
        let lot = page.buttons.iter().find(|b| b.slot == 40).unwrap();
        let text = listing_text_at(&page, lot).unwrap();
        let id = listing_number(&page, lot).unwrap();
        assert!(synthetic_lot(id));
        assert_eq!(
            text,
            format!("#{id} 16 Iron Ingot · 1,500 coins · nal3xon · 1d 19h left")
        );
        assert_eq!(role(&page, lot), Role::Listing);
        let parsed = super::super::claim_borders_economy::listing(&text, &lot.item, 0, 0).unwrap();
        assert_eq!(
            (parsed.id, parsed.count, parsed.cost, parsed.seller.as_str()),
            (id, 16, 150_000, "nal3xon")
        );
        // The same lot keeps its number; another slot or price is another lot.
        assert_eq!(listing_number(&page, &lot.clone()), Some(id));
        let mut moved = lot.clone();
        moved.slot = 41;
        assert_ne!(listing_number(&page, &moved), Some(id));
        let review = Page {
            family: Kind::Auction,
            fingerprint: 9,
            buttons: vec![
                live(4, "iron_ingot", 16, "", &[]),
                live(
                    22,
                    "book",
                    1,
                    "Listing #787 · 16 × Iron Ingot",
                    &[
                        "Buy Now · 1,500 coins",
                        "Average · 93.75c each",
                        "Seller · nal3xon",
                        "Ends in 1d 18h",
                    ],
                ),
                live(
                    40,
                    "gray_concrete",
                    1,
                    "Buy for 1,500 coins",
                    &["You need more coins to buy this.", "Left-click: buy now"],
                ),
                live(45, "arrow", 1, "Back", &["Return to Auction House"]),
                live(53, "barrier", 1, "Close", &[]),
            ],
            position: None,
            review_id: Some(787),
            balance: Some("0".into()),
        };
        let roles: Vec<_> = review.buttons.iter().map(|b| role(&review, b)).collect();
        assert_eq!(
            roles,
            [
                Role::Inspect,
                Role::Preview,
                Role::Buy(0),
                Role::Back,
                Role::Close
            ]
        );
        assert_eq!(
            listing_text(&review.buttons[1]).unwrap(),
            "#787 16 Iron Ingot · 1,500 coins · nal3xon · 1d 18h left"
        );
        assert!(Role::Buy(0).transaction());
    }
    #[test]
    fn current_auction_controls_keep_services_and_claims_out_of_navigation() {
        let page = live_page(2, 5, &[]);
        let by_slot = |slot| role(&page, page.buttons.iter().find(|b| b.slot == slot).unwrap());
        assert_eq!(by_slot(47), Role::Previous);
        assert_eq!(by_slot(51), Role::Next);
        assert_eq!(by_slot(53), Role::Close);
        assert_eq!(by_slot(50), Role::Mine);
        assert_eq!(by_slot(4), Role::Help);
        for slot in [1, 2, 6] {
            assert_eq!(by_slot(slot), Role::Category);
        }
        // "Claim Items" claims the mailbox on a left click: never a page to walk into.
        assert_eq!(by_slot(52), Role::ClaimAll);
        assert!(!by_slot(52).navigation());
        assert!(!by_slot(46).navigation() && !by_slot(49).navigation());
        assert!(unfiltered(&page));
    }
    #[test]
    fn current_auction_walk_follows_next_page_and_proves_the_end_by_page_count() {
        let pages = [
            live_page(1, 3, &[(9, "dirt", 64, "5 coins", "Alex")]),
            live_page(2, 3, &[(9, "stone", 64, "6 coins", "Alex")]),
            live_page(3, 3, &[(9, "cake", 1, "30 coins", "Bob")]),
        ];
        let mut s = walk();
        assert!(matches!(run(&mut s, &pages[..1]), Step::Click(51)));
        assert!(matches!(run(&mut s, &pages[1..2]), Step::Click(51)));
        assert!(matches!(run(&mut s, &pages[2..]), Step::Finished));
        assert!(s.complete);
        assert_eq!(s.lots.len(), 3);
        // A filtered walk or one that skipped pages may not prune saved lots.
        let mut filtered = pages.clone();
        for p in &mut filtered {
            p.buttons[0].lore[0] = "  All Listings".into();
        }
        let mut s = walk();
        run(&mut s, &filtered);
        assert!(!s.complete);
        let mut s = walk();
        assert!(matches!(run(&mut s, &pages[2..]), Step::Finished));
        assert!(!s.complete);
        // An empty, unfiltered auction says so in place of lots.
        let mut empty = live_page(1, 1, &[]);
        empty.position = None;
        empty.buttons.push(live(
            22,
            "paper",
            1,
            "No matching listings",
            &["Left-click: reset filters"],
        ));
        let mut s = walk();
        assert!(matches!(run(&mut s, &[empty]), Step::Finished));
        assert!(s.complete);
    }
    #[test]
    fn numberless_lot_is_page_scoped_and_rechecked_in_its_original_slot() {
        let lots = [(9, "dirt", 64, "5 coins", "Alex")];
        let first = live_page(1, 5, &lots);
        let same = live_page(3, 5, &lots);
        let offer = |p: &Page| p.buttons.iter().position(|b| b.slot == 9).unwrap();
        let loc = lot_location(&same, &same.buttons[offer(&same)]).unwrap();
        assert_ne!(
            listing_number(&first, &first.buttons[offer(&first)]),
            Some(loc.id())
        );
        let mut seek = ReviewSeek::new(loc.clone(), "old".into(), 10);
        assert!(matches!(seek.step(&first, "old", 11), ReviewStep::Navigate(b, 2) if b.slot == 51));
        assert_eq!(seek.step(&first, "reopened", 11), ReviewStep::Cancel);
        seek.advance("old".into(), 1, 2);
        assert_eq!(seek.step(&first, "old", 12), ReviewStep::Wait);
        assert_eq!(seek.step(&same, "skipped", 12), ReviewStep::Cancel);
        let second = live_page(2, 5, &lots);
        assert!(
            matches!(seek.step(&second, "next", 13), ReviewStep::Navigate(b, 3) if b.slot == 51)
        );
        seek.advance("next".into(), 2, 3);
        assert!(matches!(seek.step(&same, "right", 14), ReviewStep::Review(b) if b.slot == 9));
        let button = &same.buttons[offer(&same)];
        assert!(confirmed_button(
            &same,
            "right",
            "right",
            button,
            13,
            14,
            (None, Some(&seek))
        ));
        assert!(!confirmed_button(
            &same,
            "right",
            "right",
            button,
            13,
            14,
            (None, None)
        ));
        assert!(!confirmed_button(
            &first,
            "right",
            "right",
            button,
            13,
            14,
            (None, Some(&seek))
        ));
        let mut changed = same.clone();
        let i = offer(&changed);
        changed.buttons[i]
            .lore
            .insert(0, "Different offer details".into());
        assert_eq!(seek.step(&changed, "right", 14), ReviewStep::Cancel);
        changed = same.clone();
        changed.buttons[i].lore[2] = "Ends in 1d 18h".into();
        assert!(matches!(
            seek.step(&changed, "right", 14),
            ReviewStep::Review(_)
        ));
        changed.buttons[offer(&same)].name = "Listing #123 · 64 × Dirt".into();
        let text = listing_text_at(&changed, &changed.buttons[i]).unwrap();
        assert!(text.starts_with(&format!(
            "#{} ",
            lot_location(&changed, &changed.buttons[i]).unwrap().id()
        )));
        assert_eq!(seek.step(&changed, "right", 14), ReviewStep::Cancel);
        let ambiguous = live_page(3, 5, &[lots[0], (11, "dirt", 64, "5 coins", "Alex")]);
        assert_eq!(seek.step(&ambiguous, "right", 14), ReviewStep::Cancel);
        let mut filtered = same.clone();
        filtered.buttons[0].lore[0] = "▶ Buy Now".into();
        assert_eq!(seek.step(&filtered, "right", 14), ReviewStep::Cancel);
        assert_eq!(seek.step(&same, "right", 20_011), ReviewStep::Cancel);
    }
    #[test]
    fn purchase_requires_exact_trusted_review_id_and_current_buy_terms() {
        let mut page = Page {
            family: Kind::Auction,
            fingerprint: 9,
            buttons: vec![
                live(4, "iron_ingot", 16, "", &[]),
                live(
                    22,
                    "book",
                    1,
                    "Listing #787 · 16 × Iron Ingot",
                    &["Buy Now · 1,500 coins", "Seller · Alex", "Ends in 1m"],
                ),
                live(
                    40,
                    "lime_concrete",
                    1,
                    "Buy for 1,500 coins",
                    &["Left-click: buy now"],
                ),
                live(45, "arrow", 1, "Back", &[]),
                live(53, "barrier", 1, "Close", &[]),
            ],
            position: None,
            review_id: Some(787),
            balance: None,
        };
        let buy = page.buttons[2].clone();
        let confirms = |p: &Page, id| confirmed_button(p, "win", "win", &buy, 10, 11, (id, None));
        assert!(confirms(&page, Some(787)));
        assert!(!confirms(&page, None));
        assert!(!confirms(&page, Some(788)));
        page.review_id = Some(788);
        assert!(!confirms(&page, Some(788)));
        page.buttons[1].name = "Listing #788 · 16 × Iron Ingot".into();
        assert!(!confirms(&page, Some(787)));
        assert!(confirms(&page, Some(788)));
        page.buttons[1].lore[0] = "Buy Now · 1,501 coins".into();
        assert!(!confirms(&page, Some(788)));
        page.review_id = None;
        page.position = Some((1, 3));
        assert!(!confirms(&page, Some(788)));
    }
    #[test]
    fn english_stop_reasons_have_no_russian_text() {
        for stop in [
            Stop::OtherMenu,
            Stop::TimeLimit,
            Stop::PageNotChanged,
            Stop::PageLimit,
            Stop::CategoriesChanged,
        ] {
            let text = stop.label_in(Language::English);
            assert!(!text.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c)));
        }
    }
    #[test]
    fn menu_roles_keep_services_out_of_goods_and_preserve_trade_quantities() {
        let mut p = Page {
            family: Kind::Market,
            fingerprint: 1,
            buttons: vec![Button {
                slot: 39,
                item: "minecraft:map".into(),
                count: 1,
                name: "Price chart, 24 hours".into(),
                lore: vec![],
            }],
            position: None,
            review_id: None,
            balance: None,
        };
        let b = |slot, item: &str, name: &str| Button {
            slot,
            item: item.into(),
            count: 1,
            name: name.into(),
            lore: vec![],
        };
        assert_eq!(
            role(&p, &b(48, "minecraft:gold_ingot", "Balance: 3,935 coins")),
            Role::Balance
        );
        assert_eq!(
            role(&p, &b(20, "minecraft:lime_concrete", "Buy 16 for 33 coins")),
            Role::Buy(16)
        );
        assert_eq!(
            role(&p, &b(24, "minecraft:red_concrete", "Sell 16 for 32 coins")),
            Role::Sell(16)
        );
        assert_eq!(
            role(&p, &b(31, "minecraft:hopper", "Sell all your Wheat")),
            Role::SellAll
        );
        assert_eq!(
            role(&p, &b(19, "minecraft:stone", "Buy 1 for 2")),
            Role::Inspect
        );
        p.family = Kind::Auction;
        assert_eq!(
            role(&p, &b(24, "minecraft:red_stained_glass_pane", "Back")),
            Role::Back
        );
        assert_eq!(
            role(&p, &b(49, "minecraft:hopper", "Claim everything")),
            Role::ClaimAll
        );
        assert!(!Role::ClaimAll.navigation());
        assert!(Role::ClaimAll.transaction());
        let custom = Button {
            slot: 0,
            item: "minecraft:netherrack".into(),
            count: 1,
            name: "Незерак".into(),
            lore: vec![
                "#1165 64 Netherrack".into(),
                "1 coins (0.02 each)".into(),
                "rdblclient".into(),
                "1d 22h left".into(),
            ],
        };
        assert_eq!(
            listing_text(&custom).unwrap(),
            "#1165 64 Netherrack · 1 coins (0.02 each) · rdblclient · 1d 22h left"
        );
        assert_eq!(role(&p, &custom), Role::Listing);
        let mut unnamed = custom.clone();
        unnamed.name.clear();
        assert_eq!(role(&p, &unnamed), Role::Listing);
        assert_eq!(listing_text(&unnamed), listing_text(&custom));
        let mut forged = custom.clone();
        forged.name = "#9 1 Dirt · 99 coins (99 each) · Wrong · 1d left".into();
        assert_eq!(listing_text(&forged), listing_text(&custom));
        let legacy = Button {
            name: listing_text(&custom).unwrap(),
            lore: Vec::new(),
            ..custom.clone()
        };
        assert_eq!(listing_text(&legacy), listing_text(&custom));
        assert_eq!(
            role(&p, &b(11, "minecraft:chest", "Other (91 listings)")),
            Role::Category
        );
    }
    #[test]
    fn confirmation_expires_and_rejects_changed_prices_and_windows() {
        let button = Button {
            slot: 20,
            item: "minecraft:lime_concrete".into(),
            count: 1,
            name: "Buy 16 for 50 coins".into(),
            lore: vec!["Exact server total".into()],
        };
        let mut page = Page {
            family: Kind::Market,
            fingerprint: 1,
            buttons: vec![button.clone()],
            position: None,
            review_id: None,
            balance: None,
        };
        assert!(confirmed_button(
            &page,
            "window-a",
            "window-a",
            &button,
            100,
            101,
            (None, None)
        ));
        assert!(!confirmed_button(
            &page,
            "window-b",
            "window-a",
            &button,
            100,
            101,
            (None, None)
        ));
        assert!(!confirmed_button(
            &page,
            "window-a",
            "window-a",
            &button,
            100,
            10101,
            (None, None)
        ));
        page.buttons[0].name = "Buy 16 for 60 coins".into();
        assert!(!confirmed_button(
            &page,
            "window-a",
            "window-a",
            &button,
            100,
            101,
            (None, None)
        ));
        page.buttons[0] = button.clone();
        page.buttons[0].lore.push("Limit changed".into());
        assert!(!confirmed_button(
            &page,
            "window-a",
            "window-a",
            &button,
            100,
            101,
            (None, None)
        ));
    }
    #[test]
    fn auction_scanner_never_clicks_buy_or_confirm_controls() {
        let mut s = Scanner::default();
        s.start(Kind::Auction, 0);
        let p = Page {
            family: Kind::Auction,
            fingerprint: 1,
            buttons: vec![Button {
                slot: 20,
                item: "minecraft:lime_concrete".into(),
                count: 1,
                name: "Buy 64 for 100 coins".into(),
                lore: vec![],
            }],
            position: None,
            review_id: None,
            balance: None,
        };
        // A page with nothing to click ends the walk only once seen unchanged again.
        assert!(matches!(s.next(&p, 1000, 500, 20), Step::Wait));
        assert!(matches!(s.next(&p, 1300, 500, 20), Step::Finished));
    }
    #[test]
    fn navigation_waits_for_a_different_page_and_times_out() {
        let mut s = Scanner::default();
        s.start(Kind::Auction, 0);
        let p = Page {
            family: Kind::Auction,
            fingerprint: 1,
            buttons: vec![Button {
                slot: 51,
                item: "minecraft:arrow".into(),
                count: 1,
                name: "Next page".into(),
                lore: vec![],
            }],
            position: None,
            review_id: None,
            balance: None,
        };
        assert!(matches!(s.next(&p, 1000, 500, 20), Step::Wait));
        assert!(matches!(s.next(&p, 1250, 500, 20), Step::Click(51)));
        assert!(matches!(s.next(&p, 2000, 500, 20), Step::Wait));
        assert!(matches!(s.next(&p, 10001, 500, 20), Step::Stopped(_)));
    }
    #[test]
    fn complete_scan_distinguishes_pages_with_the_same_visible_goods() {
        let lots = [(9, "stone", 1, "5 coins", "Alex")];
        let mut pages = [live_page(1, 2, &lots), live_page(2, 2, &lots)];
        pages[1].fingerprint = pages[0].fingerprint;
        let mut s = walk();
        assert!(matches!(run(&mut s, &pages), Step::Finished));
        assert!(s.complete);
        assert_eq!(s.observed_auction_pages(), 2);

        let one = &pages[0];
        let identity = |p: &Page| page_fingerprint(p.family, p.position, &p.buttons);
        let mut changed = one.clone();
        changed.position = Some((2, 2));
        assert_ne!(identity(one), identity(&changed));
        changed = one.clone();
        changed.buttons.last_mut().unwrap().count += 1;
        assert_ne!(identity(one), identity(&changed));
        changed = one.clone();
        changed.buttons.last_mut().unwrap().lore[1] = "Seller · Bob".into();
        assert_ne!(identity(one), identity(&changed));

        let mut s = walk();
        assert!(matches!(
            run(&mut s, std::slice::from_ref(one)),
            Step::Click(51)
        ));
        assert!(matches!(s.next(&changed, 5000, 0, 50), Step::Wait));
        assert_eq!(s.observed_auction_pages(), 1);
        assert!(!s.complete);
    }
    #[test]
    fn completeness_rejects_missing_pages_changing_filters_and_partial_ui() {
        let lots = [(9, "stone", 1, "5 coins", "Alex")];
        let p1 = live_page(1, 3, &lots);
        let p2 = live_page(2, 3, &lots);
        let p3 = live_page(3, 3, &lots);
        let attempts = [
            vec![p1.clone(), p3.clone()],
            vec![p1.clone(), live_page(2, 2, &lots)],
            vec![p1.clone(), live_page(2, 3, &[]), p3.clone()],
            {
                let mut filtered = p2.clone();
                filtered.buttons[0].lore[0] = "▶ Buy Now".into();
                vec![p1.clone(), filtered, p3.clone()]
            },
            {
                let mut sorted = p2.clone();
                sorted
                    .buttons
                    .iter_mut()
                    .find(|b| b.slot == 6)
                    .unwrap()
                    .lore = vec!["  Cheapest".into(), "▶ Newest".into()];
                vec![p1.clone(), sorted, p3.clone()]
            },
            {
                let mut searched = p2.clone();
                searched
                    .buttons
                    .iter_mut()
                    .find(|b| b.slot == 46)
                    .unwrap()
                    .lore
                    .push("Query: stone".into());
                vec![p1.clone(), searched, p3.clone()]
            },
            {
                let mut unparsed = p2.clone();
                let b = unparsed.buttons.iter_mut().find(|b| b.slot == 9).unwrap();
                b.lore.retain(|line| line != "Left-click: review listing");
                vec![p1.clone(), unparsed, p3.clone()]
            },
            {
                let mut broken = p2;
                broken
                    .buttons
                    .iter_mut()
                    .find(|b| b.slot == 51)
                    .unwrap()
                    .name = "Next page · 9".into();
                vec![p1, broken, p3]
            },
        ];
        for pages in attempts {
            let mut s = walk();
            run(&mut s, &pages);
            assert!(!s.complete);
        }
    }
    fn lot(slot: usize, id: u64) -> Button {
        Button {
            slot,
            item: "minecraft:diamond".into(),
            count: 1,
            name: String::new(),
            lore: vec![
                format!("#{id} 4 Diamond"),
                "40 coins (10.00 each)".into(),
                "Alex_1".into(),
                "1d 2h left".into(),
            ],
        }
    }
    fn arrow(slot: usize, name: &str) -> Button {
        Button {
            slot,
            item: "minecraft:arrow".into(),
            count: 1,
            name: name.into(),
            lore: vec![],
        }
    }
    fn home(count: &str) -> Page {
        Page {
            family: Kind::Auction,
            fingerprint: 1,
            buttons: vec![Button {
                slot: 10,
                item: "minecraft:nether_star".into(),
                count: 1,
                name: format!("All listings ({count})"),
                lore: vec![],
            }],
            position: None,
            review_id: None,
            balance: None,
        }
    }
    /// A listing page: lots from `first`, a previous arrow after page one, a next arrow unless last.
    fn listing_page(first: u64, lots: u64, previous: bool, next: bool) -> Page {
        let mut buttons: Vec<_> = (0..lots).map(|i| lot(i as usize, first + i)).collect();
        if previous {
            buttons.push(arrow(47, "Previous page"));
        }
        if next {
            buttons.push(arrow(51, "Next page"));
        }
        Page {
            family: Kind::Auction,
            fingerprint: 100 + first,
            buttons,
            position: None,
            review_id: None,
            balance: None,
        }
    }
    fn blank() -> Page {
        Page {
            family: Kind::Auction,
            fingerprint: 7,
            buttons: vec![],
            position: None,
            review_id: None,
            balance: None,
        }
    }
    /// Feeds pages the way the client does, a later frame each time; returns the last step.
    fn run(s: &mut Scanner, pages: &[Page]) -> Step {
        let mut now = 1000;
        let mut step = Step::Wait;
        for page in pages {
            for _ in 0..4 {
                now += 1000;
                step = s.next(page, now, 0, 50);
                if !matches!(step, Step::Wait) {
                    break;
                }
            }
        }
        step
    }
    fn walk() -> Scanner {
        let mut s = Scanner::default();
        s.start(Kind::Auction, 0);
        s
    }
    #[test]
    fn shared_absence_timer_handles_zero_boundaries_and_reopening() {
        let mut absence = Absence::default();
        assert!(!absence.gone(true, 0));
        assert!(!absence.gone(true, WINDOW_GRACE_MS));
        assert!(absence.gone(true, WINDOW_GRACE_MS + 1));
        assert!(!absence.gone(false, 2000));
        assert!(!absence.gone(true, 3000));
        assert!(!absence.gone(true, 3000 + WINDOW_GRACE_MS));
        assert!(absence.gone(true, 3001 + WINDOW_GRACE_MS));
    }
    #[test]
    fn legacy_completion_requires_the_exact_count_and_a_terminal_listing_page() {
        let mut s = walk();
        s.expected = Some(100);
        s.pages = 3;
        s.listing_pages = 2;
        s.lots.extend(1..=98);
        let last = listing_page(100, 1, true, false);
        assert!(!s.reached_the_end(&last));
        s.lots.extend(99..=100);
        assert!(s.reached_the_end(&last));
        assert!(!s.reached_the_end(&blank()));
        assert!(!s.reached_the_end(&listing_page(98, 1, false, false)));
        s.lots.remove(&98);
        assert!(!s.reached_the_end(&last));
        s.expected = Some(u32::MAX);
        assert!(!s.reached_the_end(&last));
    }
    #[test]
    fn a_walk_to_a_settled_last_page_with_every_counted_lot_is_complete() {
        let mut s = walk();
        let step = run(
            &mut s,
            &[
                home("5 listings"),
                listing_page(1, 3, false, true),
                listing_page(4, 2, true, false),
            ],
        );
        assert!(matches!(step, Step::Finished));
        assert!(s.complete);
    }
    #[test]
    fn one_page_auction_is_complete_by_count_alone() {
        let mut s = walk();
        let step = run(
            &mut s,
            &[home("2 listings"), listing_page(1, 2, false, false)],
        );
        assert!(matches!(step, Step::Finished));
        assert!(s.complete);
    }
    #[test]
    fn a_blank_page_is_never_the_end_of_the_auction() {
        // Right after the server opens the window its slots are still empty.
        let mut s = walk();
        let step = run(
            &mut s,
            &[home("5 listings"), listing_page(1, 3, false, true), blank()],
        );
        assert!(matches!(step, Step::Wait));
        assert!(!s.complete && s.active);
        // It never fills in: the walk stops, not complete.
        assert!(matches!(
            s.next(&blank(), 20_000, 0, 50),
            Step::Stopped(Stop::PageNotChanged)
        ));
        assert!(!s.complete);
    }
    #[test]
    fn a_page_that_fills_in_between_frames_is_walked_on() {
        let mut s = walk();
        let step = run(
            &mut s,
            &[home("5 listings"), listing_page(1, 3, false, true)],
        );
        assert!(matches!(step, Step::Click(51)));
        // Next page arrives without its arrow first (packets split across polls) ...
        let partial = listing_page(4, 2, false, false);
        assert!(matches!(s.next(&partial, 9000, 0, 50), Step::Wait));
        // ... and complete on the next frame: still a candidate, not the end.
        let whole = listing_page(4, 2, true, false);
        assert!(matches!(s.next(&whole, 10_000, 0, 50), Step::Wait));
        assert!(matches!(s.next(&whole, 11_000, 0, 50), Step::Finished));
        assert!(s.complete);
    }
    #[test]
    fn a_partial_tail_page_without_the_previous_button_is_not_complete() {
        // Stable for two frames, lacks the previous-page button and half its lots.
        let mut s = walk();
        let step = run(
            &mut s,
            &[
                home("5 listings"),
                listing_page(1, 3, false, true),
                listing_page(4, 1, false, false),
            ],
        );
        assert!(matches!(step, Step::Finished));
        assert!(!s.complete, "{:?}", s.lots);
    }
    #[test]
    fn a_walk_that_saw_fewer_lots_than_the_server_counted_is_not_complete() {
        let mut s = walk();
        let step = run(
            &mut s,
            &[
                home("9 listings"),
                listing_page(1, 3, false, true),
                listing_page(4, 2, true, false),
            ],
        );
        assert!(matches!(step, Step::Finished));
        assert!(!s.complete);
    }
    #[test]
    fn a_home_page_without_a_readable_count_proves_nothing() {
        let mut s = walk();
        let step = run(&mut s, &[home("many"), listing_page(1, 2, false, false)]);
        assert!(matches!(step, Step::Finished));
        assert!(!s.complete);
    }
    #[test]
    fn an_empty_auction_is_complete_only_on_the_servers_zero_count() {
        let mut s = walk();
        assert!(matches!(run(&mut s, &[home("0 listings")]), Step::Finished));
        assert!(s.complete);
        // A blank or half-loaded home page is not that evidence.
        let mut t = walk();
        let step = run(&mut t, &[blank()]);
        assert!(matches!(step, Step::Wait));
        assert!(!t.complete);
        // Zero counted but lots on the page: the count was stale, keep the data.
        let mut u = walk();
        run(&mut u, &[home("0 listings")]);
        let mut v = walk();
        v.expected = Some(0);
        v.lots.insert(5);
        assert!(!v.reached_the_end(&home("0 listings")));
    }
    #[test]
    fn limits_timeouts_and_stops_are_not_complete() {
        let mut limited = walk();
        assert!(matches!(
            limited.next(&home("5 listings"), 1000, 0, 1),
            Step::Wait
        ));
        assert!(matches!(
            limited.next(&home("5 listings"), 1250, 0, 1),
            Step::Click(10)
        ));
        assert!(matches!(
            limited.next(&listing_page(1, 3, false, true), 2000, 0, 1),
            Step::Stopped(Stop::PageLimit)
        ));
        assert!(!limited.complete);
        let mut slow = walk();
        assert!(matches!(
            slow.next(&listing_page(1, 3, false, true), 700_000, 0, 50),
            Step::Stopped(Stop::TimeLimit)
        ));
        assert!(!slow.complete);
        // Closing or disconnecting stops the scanner from outside.
        let mut interrupted = walk();
        run(
            &mut interrupted,
            &[home("5 listings"), listing_page(1, 3, false, true)],
        );
        interrupted.stop();
        assert!(!interrupted.complete);
        let mut restarted = Scanner {
            complete: true,
            ..Scanner::default()
        };
        restarted.start(Kind::Auction, 0);
        assert!(!restarted.complete);
    }
    #[test]
    fn count_is_read_from_the_server_label_only() {
        assert_eq!(count_in("All listings (264 listings)"), Some(264));
        assert_eq!(count_in("Все лоты (12 лотов)"), Some(12));
        assert_eq!(count_in("All listings (0 listings)"), Some(0));
        assert_eq!(count_in("All listings (many)"), None);
        assert_eq!(count_in("All listings"), None);
    }
    #[test]
    fn every_new_opening_walks_again_even_right_after_a_finished_walk() {
        let mut session = Session::default();
        // First opening: the home page starts one walk, further frames of it do not.
        assert!(session.home(false, false));
        assert!(!session.home(true, false));
        assert!(
            !session.home(false, false),
            "the same opening never starts twice"
        );
        // The window closes and stays closed: the session is over.
        assert!(!session.window(false, 10_000));
        assert!(session.window(false, 10_000 + WINDOW_GRACE_MS + 1));
        // Reopened three seconds after the walk finished: a fresh walk.
        assert!(!session.window(true, 13_000));
        assert!(session.home(false, false));
    }
    #[test]
    fn a_walk_in_progress_blocks_a_new_opening_from_starting_a_second_one() {
        let mut session = Session::default();
        assert!(session.home(false, false));
        session.window(false, 1);
        assert!(session.window(false, 5000));
        assert!(
            !session.home(true, false),
            "the first walk is still running"
        );
        assert!(
            !session.home(false, false),
            "and the opening is already taken"
        );
    }
    #[test]
    fn a_window_swapped_for_a_moment_keeps_the_session() {
        let mut session = Session::default();
        assert!(session.home(false, false));
        assert!(!session.window(false, 5000));
        assert!(!session.window(false, 5000 + WINDOW_GRACE_MS));
        assert!(!session.window(true, 5000 + WINDOW_GRACE_MS + 1));
        assert!(!session.home(false, false), "same session: no second walk");
    }
    #[test]
    fn refresh_walks_again_inside_a_session_and_leaving_ends_it() {
        let mut session = Session::default();
        assert!(session.home(false, false));
        assert!(session.home(false, true));
        assert!(!session.home(true, true), "never while one is running");
        session.leave();
        assert!(!session.shown());
        assert!(session.home(false, false));
    }
}
