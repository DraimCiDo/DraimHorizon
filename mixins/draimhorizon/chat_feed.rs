// Compact chat model, independent of game rendering and networking.
use super::claim_borders_chat_preferences::{Preferences, RepeatMode};
use serde_json::Value;
use std::collections::VecDeque;

pub const MAX_ENTRIES: usize = 500;

/// Whether the "global chat off" switch hides a line: a public message (not a whisper, a system
/// line or an event) from someone who is neither a friend nor an important player.
pub fn hidden_by_global_off(preferences: Preferences, kind: Kind, important: bool) -> bool {
    preferences.hide_global && kind == Kind::Message && !important
}

/// The same for a raw line of chat, whoever delivered it (a player's signed chat, or a server
/// plugin that sends `<name> message` as a plain line): the line is classified and, when it is a
/// public message, the sender asked about. Whispers come as components and are never text here.
pub fn line_hidden_by_global_off(
    preferences: Preferences,
    line: &str,
    important: impl Fn(&str) -> bool,
) -> bool {
    if !preferences.hide_global {
        return false;
    }
    let (kind, name, _, _) = classify(line);
    hidden_by_global_off(preferences, kind, important(&name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Message,
    TeamMessage,
    Whisper(Whisper),
    Presence,
    Death,
    System,
    Notice(Notice),
}
impl Kind {
    pub fn is_chat(self) -> bool {
        matches!(self, Self::Message | Self::TeamMessage | Self::Whisper(_))
    }
    pub fn is_system(self) -> bool {
        matches!(self, Self::System | Self::Notice(_))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    Advancement,
    Home,
    Teleport,
    Team,
    Claims,
}
impl Notice {
    pub fn label(self, language: Language) -> &'static str {
        match self {
            Self::Advancement => language.text("Достижение", "Advancement"),
            Self::Home => language.text("Дома", "Homes"),
            Self::Teleport => language.text("Телепорт", "Teleport"),
            Self::Team => language.text("Команда SMP", "SMP team"),
            Self::Claims => language.text("Приваты", "Claims"),
        }
    }

    fn from_server_line(line: &str) -> Option<Self> {
        let line = line.lines().next()?.trim();
        if line.starts_with("Team homes (")
            || line.starts_with("No team home \"")
            || (line.starts_with("Team ") && line.contains(" (PvP between members: "))
        {
            Some(Self::Team)
        } else if line.starts_with("Homes (")
            || line.starts_with("No home \"")
            || line.starts_with("Teleported to home \"")
        {
            Some(Self::Home)
        } else if (line.starts_with("Teleporting in ") && line.ends_with("s: don't move."))
            || line == "Teleport Requests"
            || (line.starts_with("Asked ")
                && line.contains(" to teleport to you (")
                && line.ends_with(" to answer)."))
            || ["/tpa ", "/tpahere ", "/tpaccept ", "/tpdeny "]
                .iter()
                .any(|command| line.starts_with(command) && line.contains(" — "))
        {
            Some(Self::Teleport)
        } else if line.starts_with("Chunk borders on: ") || line.starts_with("Chunk borders off") {
            Some(Self::Claims)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whisper {
    Incoming,
    Outgoing,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channel {
    #[default]
    All,
    Whisper,
    Party,
    Trade,
    Team,
}
impl Channel {
    pub const TABS: [Self; 5] = [
        Self::All,
        Self::Whisper,
        Self::Party,
        Self::Trade,
        Self::Team,
    ];
    pub fn tabs(smp: bool) -> &'static [Self] {
        &Self::TABS[..Self::TABS.len() - usize::from(!smp)]
    }
    pub fn label(self, language: Language) -> &'static str {
        match self {
            Self::All => language.text("Все", "All"),
            Self::Whisper => language.text("ЛС", "DM"),
            Self::Party => language.text("Пати", "Party"),
            Self::Trade => language.text("Торги", "Trade"),
            Self::Team => language.text("Команда", "Teams"),
        }
    }
    pub fn shows(self, entry: &Entry) -> bool {
        self == Self::All || entry.channel == self
    }
    /// Friends is a view of existing chat, not a replacement for DM/trade channels.
    pub fn shows_with_friends(self, entry: &Entry, important: bool) -> bool {
        self.shows(entry)
            || self == Self::Party
                && important
                && entry.kind.is_chat()
                && entry.channel != Self::Team
    }
}
#[derive(Default)]
pub struct Tabs {
    pub selected: Channel,
    unread: [u16; Channel::TABS.len()],
}
impl Tabs {
    pub fn record(&mut self, channel: Channel) {
        if channel != Channel::All {
            self.unread[channel as usize] = self.unread[channel as usize].saturating_add(1);
        }
    }
    pub fn read(&mut self) {
        if self.selected == Channel::All {
            self.unread.fill(0);
        } else {
            self.unread[self.selected as usize] = 0;
        }
    }
    pub fn unread(&self, channel: Channel) -> u16 {
        self.unread[channel as usize]
    }
}
impl Whisper {
    pub fn label(self) -> &'static str {
        self.label_in(Language::Russian)
    }
    pub fn label_in(self, language: Language) -> &'static str {
        match self {
            Self::Incoming => language.text("ЛС от", "DM from"),
            Self::Outgoing => language.text("ЛС для", "DM to"),
        }
    }
}
/// Only recognized server-origin auction receipts are promoted to the important tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuctionNotice {
    Listed,
    Sold,
}
impl AuctionNotice {
    pub fn label(self) -> &'static str {
        self.label_in(Language::Russian)
    }
    pub fn label_in(self, language: Language) -> &'static str {
        match self {
            Self::Listed => language.text("Аукцион · лот выставлен", "Auction · lot listed"),
            Self::Sold => language.text("Аукцион · ваш лот продан", "Auction · your lot sold"),
        }
    }
    pub fn color(self) -> u32 {
        match self {
            Self::Listed => 0xf1ca75,
            Self::Sold => 0x77e3ac,
        }
    }
}
pub(crate) fn auction_notice(line: &str) -> Option<AuctionNotice> {
    fn listing_id(s: &str) -> bool {
        !s.is_empty() && s.len() <= 20 && s.bytes().all(|c| c.is_ascii_digit())
    }
    fn goods(s: &str) -> bool {
        s.split_once(' ').is_some_and(|(n, item)| {
            n.parse::<u32>().is_ok_and(|n| n > 0) && !item.trim().is_empty()
        })
    }
    fn coin_value(s: &str) -> Option<i64> {
        s.strip_suffix(" coins")
            .and_then(super::claim_borders_economy::money)
    }
    fn coins(s: &str) -> bool {
        coin_value(s).is_some()
    }
    fn sale_price(s: &str) -> bool {
        let Some(s) = s.strip_suffix('.') else {
            return false;
        };
        let Some((gross, balance)) = s.split_once(" (") else {
            return coins(s);
        };
        let Some((fee, net)) = balance
            .strip_suffix(" net)")
            .and_then(|split| split.split_once(" fee, "))
        else {
            return false;
        };
        match (coin_value(gross), coin_value(fee), coin_value(net)) {
            (Some(gross), Some(fee), Some(net)) => fee.checked_add(net) == Some(gross),
            _ => false,
        }
    }
    if line.len() > 2048 {
        return None;
    }
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("Listed #") {
        let (id, rest) = rest.split_once(": ")?;
        let (item, rest) = rest.rsplit_once(" for ")?;
        let (price, rest) = rest.split_once(" (")?;
        let (each, hours) = rest.split_once(" each), ")?;
        return (listing_id(id)
            && goods(item)
            && coins(price)
            && super::claim_borders_economy::money(each).is_some()
            && hours.strip_suffix("h.").is_some_and(listing_id))
        .then_some(AuctionNotice::Listed);
    }
    if let Some(rest) = line.strip_prefix("Auction #") {
        if let Some((id, rest)) = rest.split_once(": ") {
            let (item, rest) = rest.rsplit_once(" from ")?;
            let (price, hours) = rest.split_once(", ends in ")?;
            return (listing_id(id)
                && goods(item)
                && coins(price)
                && hours.strip_suffix("h.").is_some_and(listing_id))
            .then_some(AuctionNotice::Listed);
        }
        let (id, rest) = rest.split_once(" (")?;
        let (item, rest) = rest.rsplit_once(") sold to ")?;
        let (buyer, price) = rest.split_once(" for ")?;
        return (listing_id(id) && goods(item) && player_name(buyer) && sale_price(price))
            .then_some(AuctionNotice::Sold);
    }
    let (buyer, rest) = line.split_once(" bought your ")?;
    let (item, price) = rest.rsplit_once(" for ")?;
    (player_name(buyer) && goods(item) && sale_price(price)).then_some(AuctionNotice::Sold)
}
/// Splits `Name »  body`, the chat decoration of play.playhorizon.dev; a staff tag may precede the name.
fn arrow_line(line: &str) -> Option<(Option<Staff>, &str, &str)> {
    let (field, body) = line.trim().split_once(" » ")?;
    let (staff, name) = match Staff::split(field) {
        Some((staff, name)) => (Some(staff), name),
        None => (None, field),
    };
    let body = body.trim_start();
    (player_name(name) && !body.is_empty()).then_some((staff, name, body))
}
/// A server join, leave or death decorated like chat (`dragao9 »  left the game`). Only server
/// lines get here, so a player typing "left the game" stays a message.
fn arrow_event(line: &str) -> Option<Event> {
    let (_, name, body) = arrow_line(line)?;
    let (kind, name, body, joined) = classify(&format!("{name} {body}"));
    matches!(kind, Kind::Presence | Kind::Death).then(|| (kind, name, undecorated(&body), joined))
}
/// A server line decorated like chat that holds text the client translates. Chat text is never
/// translated by the client, so this is an event in the reader's language, not a player message.
fn decorated_notice(line: &str, component: &Value) -> Option<Event> {
    let (_, name, body) = arrow_line(line)?;
    if !translated(component, 0) {
        return None;
    }
    arrow_event(line).or_else(|| {
        Some((
            Kind::System,
            String::new(),
            undecorated(&format!("{name} {body}")),
            None,
        ))
    })
}
/// Whether a server component holds text the client translates into its own language.
fn translated(value: &Value, depth: u8) -> bool {
    if depth > 8 {
        return false;
    }
    if let Some(parts) = value.as_array() {
        return parts.iter().take(32).any(|v| translated(v, depth + 1));
    }
    value["translate"]
        .as_str()
        .is_some_and(|key| !key.starts_with("chat.type."))
        || ["with", "extra"].iter().any(|key| {
            value[*key]
                .as_array()
                .is_some_and(|parts| parts.iter().take(32).any(|v| translated(v, depth + 1)))
        })
}
/// An event body without the chat decoration the server also puts after a killer's name.
fn undecorated(body: &str) -> String {
    body.replace(" »", "").trim_end().to_owned()
}
/// A sender field without its staff tag and chat decoration (`[Mod] MarlBerry »`).
fn bare_name(field: &str) -> &str {
    let field = field.trim_end().trim_end_matches('»').trim_end();
    Staff::split(field).map_or(field, |(_, name)| name)
}
fn party_channel(line: &str) -> Channel {
    if line.starts_with("[Party] ") || line.starts_with("[Пати] ") {
        Channel::Party
    } else {
        Channel::All
    }
}
fn trade_notice(line: &str) -> bool {
    line.starts_with("Trade request sent to ")
        || line.starts_with("Trade cancelled: ")
        || line.starts_with("Trade complete")
        || line.contains(" wants to trade with you: /trade accept ")
        || line.ends_with(" refused your trade.")
        || line == "Your trade request is withdrawn."
}
use claim_borders_relay_client::translation::{
    Language, TargetLanguage, detect_source_language, source_language,
};

/// A cosmetic label for an explicit staff prefix in an SMP sender field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Staff {
    Mod,
    Admin,
}
impl Staff {
    fn split(value: &str) -> Option<(Self, &str)> {
        [("[Mod] ", Self::Mod), ("[Admin] ", Self::Admin)]
            .into_iter()
            .find_map(|(tag, staff)| value.strip_prefix(tag).map(|name| (staff, name)))
    }

    fn label(self, language: Language) -> &'static str {
        match self {
            Self::Mod => language.text("[Мод]", "[Mod]"),
            Self::Admin => language.text("[Админ]", "[Admin]"),
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Mod => 0x6fb8ff,
            Self::Admin => 0xff7a6b,
        }
    }
}

type Event = (Kind, String, String, Option<bool>);

/// Constructed only from the public hook's server-originating decoration, never re-read from history.
pub struct StaffLine {
    staff: Staff,
    event: Event,
}
impl StaffLine {
    pub fn kind(&self) -> Kind {
        self.event.0
    }

    pub fn name(&self) -> &str {
        &self.event.1
    }
}

#[derive(Default)]
struct Decorations {
    auction: Option<AuctionNotice>,
    staff: Option<Staff>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: u64,
    /// Restored entries are visible only while reading history.
    pub archived: bool,
    pub auction: Option<AuctionNotice>,
    pub staff: Option<Staff>,
    pub kind: Kind,
    pub channel: Channel,
    pub name: String,
    pub original: String,
    pub source_language: Option<String>,
    pub translated: Option<String>,
    pub translation_language: TargetLanguage,
    pub at: u64,
    pub created_at: u64,
    pub joined: Option<bool>,
    pub repetitions: u32,
    pub show_original: bool,
    comparison: (Kind, String, String),
    raw: String,
}
impl Entry {
    pub fn sender_label(&self, language: Language) -> std::borrow::Cow<'_, str> {
        match self.staff {
            Some(staff) => format!("{} {}", staff.label(language), self.name).into(),
            None => self.name.as_str().into(),
        }
    }

    pub fn split_badge<'a>(&self, value: &'a str) -> Option<(&'a str, &'static str, &'a str)> {
        let staff = self.staff?;
        [Language::English, Language::Russian]
            .into_iter()
            .find_map(|language| {
                let badge = staff.label(language);
                let at = value.find(&format!("{badge} {}", self.name))?;
                Some((&value[..at], badge, &value[at + badge.len()..]))
            })
    }

    /// Layout and painting must use the same localized prefix, including the original badge.
    pub fn chat_prefix(&self, label: &str, language: Language) -> String {
        let badge = if self.show_original {
            language.text(" [ориг.]", " [orig.]")
        } else {
            ""
        };
        format!("{label}{badge}: ")
    }
    pub fn display_body(&self, translated: bool, _language: Language) -> &str {
        if self.kind == Kind::Presence {
            match self.joined {
                Some(false) => "−",
                Some(true) => "+",
                None => &self.original,
            }
        } else {
            self.body(translated)
        }
    }
    pub fn has_translation(&self, language: impl Into<TargetLanguage>) -> bool {
        self.translated.is_some() && self.translation_language == language.into()
    }
    pub fn body(&self, translated: bool) -> &str {
        if translated && !self.show_original {
            self.translated.as_deref().unwrap_or(&self.original)
        } else {
            &self.original
        }
    }
}
/// Keep presence labels independent of translation results and preserve the original for hover/history.
pub fn presence_summary(
    entry: &Entry,
    style: super::claim_borders_chat_preferences::PresenceStyle,
    language: Language,
) -> String {
    use super::claim_borders_chat_preferences::PresenceStyle;
    if style == PresenceStyle::Icons && entry.joined.is_some() {
        return entry.sender_label(language).into_owned();
    }
    let body = match entry.joined {
        Some(false) => language.text("Отключился", "Left the server"),
        Some(true) if entry.original == "Впервые на сервере" => {
            language.text("Впервые на сервере", "First time on the server")
        }
        Some(true) => language.text("Подключился", "Joined the server"),
        None => &entry.original,
    };
    format!("{} · {body}", entry.sender_label(language))
}
/// A compact event keeps its full original in Entry for the hover card.
pub fn event_summary(entry: &Entry, translated: bool, language: Language) -> String {
    let body = entry.display_body(translated, language);
    if let Some(notice) = entry.auction {
        return format!("{} · {body}", notice.label_in(language));
    }
    if entry.kind != Kind::Death {
        return format!("{} · {}", entry.sender_label(language), body);
    }
    let lower = body.to_lowercase();
    for prefix in [
        "was slain by ",
        "was killed by ",
        "was shot by ",
        "был убит ",
        "была убита ",
        "был застрелен ",
        "была застрелена ",
    ] {
        if lower.starts_with(prefix) {
            let who = body
                .get(prefix.len()..)
                .unwrap_or("")
                .split_whitespace()
                .next()
                .unwrap_or("");
            if !who.is_empty() {
                return format!("{} ← {}", entry.sender_label(language), who);
            }
        }
    }
    let reason = if lower.contains("drown") || lower.contains("утону") {
        language.text("Утонул", "Drowned")
    } else if lower.contains("lava") || lower.contains("лав") {
        language.text("Лава", "Lava")
    } else if lower.contains("fell")
        || lower.contains("ground")
        || lower.contains("упал")
        || lower.contains("разбил")
    {
        language.text("Падение", "Fall")
    } else if lower.contains("burn")
        || lower.contains("flame")
        || lower.contains("fire")
        || lower.contains("сгор")
    {
        language.text("Огонь", "Fire")
    } else if lower.contains("explod")
        || lower.contains("blown")
        || lower.contains("blew up")
        || lower.contains("взорва")
    {
        language.text("Взрыв", "Explosion")
    } else {
        language.text("Погиб", "Died")
    };
    format!("{} · {reason}", entry.sender_label(language))
}
pub fn single_line(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> String {
    let plain = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if measure(&plain) <= width {
        return plain;
    }
    let mut shown = String::new();
    for c in plain.chars() {
        let next = format!("{shown}{c}…");
        if measure(&next) > width {
            break;
        }
        shown.push(c);
    }
    if measure("…") <= width {
        shown.push('…');
    }
    shown
}
#[derive(Default)]
pub struct Feed {
    pub entries: VecDeque<Entry>,
    pub last_whisper_sender: Option<String>,
    next: u64,
    pub scroll: usize,
    /// Bumped by every change to `entries`; lets the painter share one snapshot until it moves.
    pub revision: u64,
}
fn player_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 16
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn whisper_name(value: &str) -> bool {
    player_name(value.strip_prefix('~').unwrap_or(value))
}
pub fn nickname_suggestions(input: &str, names: &[String]) -> Option<(usize, Vec<String>)> {
    let (command, partial) = input.strip_prefix('/')?.split_once(' ')?;
    let verb = command.strip_prefix("minecraft:").unwrap_or(command);
    if !matches!(
        verb,
        "tp" | "teleport" | "msg" | "tell" | "w" | "trade" | "tpa" | "pay"
    ) {
        return None;
    }
    let fragment = partial.trim_start_matches(' ');
    if !fragment.is_empty() && !player_name(fragment) {
        return None;
    }
    let needle = fragment.to_ascii_lowercase();
    let mut matches: Vec<_> = names
        .iter()
        .filter(|name| player_name(name) && name.to_ascii_lowercase().starts_with(&needle))
        .cloned()
        .collect();
    matches.sort_unstable_by_key(|name| name.to_ascii_lowercase());
    matches.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    Some((input.len() - fragment.len(), matches))
}
fn whisper_event(
    line: &str,
    component: &Value,
    server: bool,
) -> Option<(Kind, String, String, Option<bool>)> {
    let (direction, name, body) = match component["translate"].as_str() {
        Some("commands.message.display.incoming") => (
            Whisper::Incoming,
            component_plain(&component["with"][0]),
            component_plain(&component["with"][1]),
        ),
        Some("commands.message.display.outgoing") => (
            Whisper::Outgoing,
            component_plain(&component["with"][0]),
            component_plain(&component["with"][1]),
        ),
        None if server => {
            if let Some(rest) = line.strip_prefix("You whisper to ") {
                let (name, body) = rest.split_once(": ")?;
                (Whisper::Outgoing, name.into(), body.into())
            } else {
                // Either decoration: `Name » whispers to you: hi` or `Name whispers to you »: hi`.
                let (name, rest) = line.split_once(" whispers to you")?;
                let body = rest.trim_start_matches([' ', '»']).strip_prefix(": ")?;
                (Whisper::Incoming, name.into(), body.into())
            }
        }
        _ => return None,
    };
    let name = if name.contains('»') {
        bare_name(&name).to_owned()
    } else {
        name
    };
    (whisper_name(&name) && !body.trim().is_empty()).then(|| {
        (
            Kind::Whisper(direction),
            name,
            body.chars().take(2048).collect(),
            None,
        )
    })
}
pub fn classify(line: &str) -> (Kind, String, String, Option<bool>) {
    let line = line.trim();
    if let Some((name, tail)) = line.split_once(' ')
        && player_name(name)
    {
        if [
            "joined the game",
            "присоединился к игре",
            "присоединилась к игре",
            "вошёл в игру",
            "вошел в игру",
            "зашёл на сервер",
            "зашел на сервер",
            "подключился к серверу",
        ]
        .contains(&tail)
            || tail.starts_with("joined for the first time")
        {
            return (
                Kind::Presence,
                name.into(),
                if tail.starts_with("joined for") {
                    "Впервые на сервере"
                } else {
                    "Подключился"
                }
                .into(),
                Some(true),
            );
        }
        if [
            "left the game",
            "покинул игру",
            "покинула игру",
            "вышел из игры",
            "вышла из игры",
            "отключился",
            "отключилась",
        ]
        .contains(&tail)
        {
            return (
                Kind::Presence,
                name.into(),
                "Отключился".into(),
                Some(false),
            );
        }
        if [
            "was burned",
            "was roasted",
            "was obliterated",
            "was stung",
            "was struck",
            "was squished",
            "was doomed",
            "blew up",
            "fell ",
            "walked into",
            "discovered the floor",
            "left the confines",
            "был убит",
            "была убита",
            "был взорван",
            "была взорвана",
            "был обречён",
            "была обречена",
            "был застрелен",
            "была застрелена",
            "преобразовал",
            "преобразовала",
            "утонул",
            "утонула",
            "разбился",
            "разбилась",
            "сгорел",
            "сгорела",
            "погиб",
            "погибла",
            "умер",
            "умерла",
            "упал",
            "упала",
            "was slain by ",
            "fell from ",
            "drowned",
            "died",
            "burned to death",
            "was blown up by ",
            "hit the ground too hard",
            "suffocated in a wall",
            "went up in flames",
            "starved to death",
            "was shot by ",
            "tried to swim in lava",
            "experienced kinetic energy",
            "was killed by ",
            "froze to death",
            "fell out of the world",
            "was impaled",
            "withered away",
            "was squashed by ",
            "was pricked to death",
            "walked into danger zone",
            "was pummeled by ",
        ]
        .iter()
        .any(|s| tail.starts_with(s))
        {
            return (Kind::Death, name.into(), tail.into(), None);
        }
    }
    for (open, close) in [('<', '>'), ('(', ')')] {
        if let Some(tail) = line.strip_prefix(open)
            && let Some((name, body)) = tail.split_once(close)
            && player_name(name)
        {
            return (
                Kind::Message,
                name.into(),
                // Only an adjacent ": " belongs to the name separator.
                // Colons after the separator's whitespace are message content.
                body.strip_prefix(": ").unwrap_or(body).trim_start().into(),
                None,
            );
        }
    }
    if let Some((_, name, body)) = arrow_line(line) {
        // Only advancements are decorated like chat; a typed "was slain by" stays a message.
        if [
            "has made the advancement ",
            "has completed the challenge ",
            "has reached the goal ",
            "получил достижение ",
            "получила достижение ",
            "завершил испытание ",
            "завершила испытание ",
            "достиг цели ",
            "достигла цели ",
        ]
        .iter()
        .any(|s| body.starts_with(s))
        {
            return (Kind::System, String::new(), format!("{name} {body}"), None);
        }
        return (Kind::Message, name.into(), body.into(), None);
    }
    if let Some(tail) = line.strip_prefix("* ")
        && let Some((name, body)) = tail.split_once(' ')
        && player_name(name)
    {
        return (Kind::Message, name.into(), format!("* {body}"), None);
    }
    (Kind::System, String::new(), line.into(), None)
}
fn component_plain(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.into();
    }
    if let Some(parts) = value.as_array() {
        return parts.iter().map(component_plain).collect();
    }
    let mut text = value["text"].as_str().unwrap_or("").to_owned();
    if let Some(extra) = value["extra"].as_array() {
        for part in extra {
            text.push_str(&component_plain(part));
        }
    }
    text
}
fn semantic_event(value: &Value, line: &str) -> Option<(Kind, String, String, Option<bool>)> {
    if let Some(parts) = value.as_array() {
        return parts.iter().take(32).find_map(|v| semantic_event(v, line));
    }
    if let Some(key) = value["translate"].as_str() {
        if matches!(
            key,
            "chat.type.advancement.task"
                | "chat.type.advancement.goal"
                | "chat.type.advancement.challenge"
        ) {
            return Some((
                Kind::Notice(Notice::Advancement),
                String::new(),
                arrow_line(line).map_or_else(
                    || line.to_owned(),
                    |(_, name, body)| undecorated(&format!("{name} {body}")),
                ),
                None,
            ));
        }
        // Player chat bodies cannot impersonate a system event via nested components.
        if key.starts_with("chat.type.") {
            return None;
        }
        let raw = component_plain(&value["with"][0]);
        let name = if raw.contains('»') {
            bare_name(&raw).to_owned()
        } else {
            raw.clone()
        };
        if player_name(&name) {
            if key == "multiplayer.player.joined" || key == "multiplayer.player.joined.renamed" {
                return Some((Kind::Presence, name, "Подключился".into(), Some(true)));
            }
            if key == "multiplayer.player.left" {
                return Some((Kind::Presence, name, "Отключился".into(), Some(false)));
            }
            if key.starts_with("death.") {
                let body = line.strip_prefix(&raw).unwrap_or(line).trim();
                let body = undecorated(body.trim_start_matches('»').trim_start());
                return Some((Kind::Death, name, body, None));
            }
        }
    }
    if let Some(extra) = value["extra"].as_array() {
        return extra.iter().find_map(|v| semantic_event(v, line));
    }
    None
}
/// Origin proof supplied by the Full Sunrise ingress, not by text or restored history.
#[derive(Clone, Copy)]
pub enum StaffOrigin<'a> {
    ServerSystem,
    Player {
        chat_type: &'a str,
        roster_name: &'a str,
        typed_body: &'a str,
        unsigned_body: Option<&'a str>,
    },
}

/// The exact sender-first registry routes understood by this adapter. In particular,
/// an outgoing private chat's first field is its target, not this event's sender UUID.
fn staff_player_route(key: &str, chat_type: &str) -> bool {
    matches!(
        (key, chat_type),
        ("chat.type.text", "minecraft:chat")
            | ("chat.type.emote", "minecraft:emote_command")
            | (
                "commands.message.display.incoming",
                "minecraft:msg_command_incoming"
            )
    )
}

pub fn smp_staff_player_candidate(component: &Value, chat_type: &str) -> bool {
    component["translate"]
        .as_str()
        .is_some_and(|key| staff_player_route(key, chat_type))
        && Staff::split(&component_plain(&component["with"][0])).is_some()
}

/// Parse only the sender/recipient of supported SMP formats. The caller must already
/// have matched Sunrise Full on the current Horizon SMP connection (excluding local chat).
pub fn smp_staff_line(line: &str, component: &Value, origin: StaffOrigin) -> Option<StaffLine> {
    let line = line.trim();
    let system = matches!(origin, StaffOrigin::ServerSystem);
    if let Some(key) = component["translate"].as_str() {
        let field = component_plain(&component["with"][0]);
        let (staff, name) = Staff::split(&field)?;
        if let StaffOrigin::Player {
            chat_type,
            roster_name,
            typed_body,
            unsigned_body,
        } = origin
            && (!staff_player_route(key, chat_type)
                || name != roster_name
                // The server can redefine registry argument order. Do not treat either
                // available player body as the outer sender, even for a known registry ID.
                || field.trim() == typed_body.trim()
                || unsigned_body.is_some_and(|body| field.trim() == body.trim()))
        {
            return None;
        }
        let name = name.to_owned();
        let body = || {
            let args = component["with"]
                .as_array()
                .filter(|args| args.len() == 2)?;
            let visible = component_plain(&args[1]);
            (!visible.trim().is_empty()).then(|| visible.chars().take(2048).collect::<String>())
        };
        let event = match key {
            "chat.type.text" | "chat.type.emote" if player_name(&name) => {
                let body = body()?;
                let body = if key == "chat.type.emote" {
                    format!("* {body}")
                } else {
                    body
                };
                (Kind::Message, name, body, None)
            }
            "commands.message.display.incoming" | "commands.message.display.outgoing"
                if whisper_name(&name) =>
            {
                let body = body()?;
                let direction = if key == "commands.message.display.incoming" {
                    Whisper::Incoming
                } else {
                    Whisper::Outgoing
                };
                (Kind::Whisper(direction), name, body, None)
            }
            "multiplayer.player.joined" | "multiplayer.player.joined.renamed"
                if system && player_name(&name) =>
            {
                (Kind::Presence, name, "Подключился".into(), Some(true))
            }
            "multiplayer.player.left" if system && player_name(&name) => {
                (Kind::Presence, name, "Отключился".into(), Some(false))
            }
            key if system && key.starts_with("death.") && player_name(&name) => {
                let body = line.strip_prefix(&field)?.strip_prefix(' ')?;
                (Kind::Death, name, body.trim().into(), None)
            }
            _ => return None,
        };
        return Some(StaffLine { staff, event });
    }

    // Vanilla exposes the decorated outer sender for a player chat translation, but a
    // literal player body cannot attest any sender/tag. Only the server-system form may
    // use the legacy literal envelope, and never an arbitrary substring in its body.
    if !system || component_plain(component).trim() != line {
        return None;
    }
    let line = &line[..line.char_indices().nth(2048).map_or(line.len(), |(i, _)| i)];
    for prefix in ["<", "(", "* ", "You whisper to ", ""] {
        let Some((staff, tail)) = line.strip_prefix(prefix).and_then(Staff::split) else {
            continue;
        };
        let normalized = format!("{prefix}{tail}");
        let event = if matches!(prefix, "" | "You whisper to ") {
            whisper_event(&normalized, &Value::Null, true).unwrap_or_else(|| classify(&normalized))
        } else {
            classify(&normalized)
        };
        let accepted = match (prefix, event.0) {
            ("", Kind::Presence | Kind::Death | Kind::Whisper(Whisper::Incoming)) => true,
            ("You whisper to ", Kind::Whisper(Whisper::Outgoing)) => true,
            ("<" | "(" | "* ", Kind::Message) => !event.2.trim().is_empty() && event.2 != "* ",
            _ => false,
        };
        if accepted {
            return Some(StaffLine { staff, event });
        }
    }
    None
}

fn comparison_key(raw: &str, ignore: u8) -> (Kind, String, String) {
    let key: String = raw.chars().skip(ignore as usize).collect();
    let (kind, name, body, _) = classify(&key);
    (kind, name, body)
}
impl Feed {
    #[cfg(test)]
    pub fn push(&mut self, line: &str, now: u64) -> Option<u64> {
        self.push_with(
            line,
            now,
            Preferences {
                repeats: RepeatMode::Off,
                ..Preferences::default()
            },
        )
    }
    pub fn push_with(&mut self, line: &str, now: u64, preferences: Preferences) -> Option<u64> {
        self.push_decoded(
            line,
            now,
            preferences,
            None,
            Decorations::default(),
            Channel::All,
        )
    }
    pub fn push_local(&mut self, line: &str, now: u64, preferences: Preferences) -> Option<u64> {
        self.push_decoded(
            line,
            now,
            preferences,
            None,
            Decorations::default(),
            party_channel(line),
        )
    }
    pub fn push_component(
        &mut self,
        line: &str,
        component: &Value,
        now: u64,
        preferences: Preferences,
    ) -> Option<u64> {
        let line = &line[..line
            .char_indices()
            .nth(2048)
            .map_or(line.len(), |(index, _)| index)];
        for (prefix, kind, channel) in [
            ("[Team] ", Kind::TeamMessage, Channel::Team),
            ("[Nearby] ", Kind::Message, Channel::All),
        ] {
            if let Some((staff, name, body)) = line
                .trim()
                .strip_prefix(prefix)
                .and_then(|line| line.split_once(": "))
                .map(|(field, body)| match Staff::split(field) {
                    Some((staff, name)) => (Some(staff), name, body),
                    None => (None, field, body),
                })
                .filter(|(_, name, body)| player_name(name) && !body.trim().is_empty())
            {
                return self.push_decoded(
                    line,
                    now,
                    preferences,
                    Some((kind, name.to_owned(), body.to_owned(), None)),
                    Decorations {
                        auction: None,
                        staff,
                    },
                    channel,
                );
            }
        }
        let auction = auction_notice(line);
        let channel = if auction.is_some() || trade_notice(line) {
            Channel::Trade
        } else {
            party_channel(line)
        };
        self.push_decoded(
            line,
            now,
            preferences,
            whisper_event(line, component, true)
                .or_else(|| semantic_event(component, line))
                .or_else(|| decorated_notice(line, component))
                .or_else(|| arrow_event(line))
                .or_else(|| {
                    Notice::from_server_line(line)
                        .map(|notice| (Kind::Notice(notice), String::new(), line.to_owned(), None))
                }),
            Decorations {
                auction,
                staff: arrow_line(line)
                    .filter(|_| auction.is_none())
                    .and_then(|(staff, ..)| staff),
            },
            channel,
        )
    }
    pub fn push_player_component(
        &mut self,
        line: &str,
        component: &Value,
        now: u64,
        preferences: Preferences,
    ) -> Option<u64> {
        self.push_decoded(
            line,
            now,
            preferences,
            whisper_event(line, component, false),
            Decorations::default(),
            Channel::All,
        )
    }
    pub fn push_smp_staff(
        &mut self,
        line: &str,
        marked: StaffLine,
        now: u64,
        preferences: Preferences,
    ) -> Option<u64> {
        self.push_decoded(
            line,
            now,
            preferences,
            Some(marked.event),
            Decorations {
                auction: None,
                staff: Some(marked.staff),
            },
            Channel::All,
        )
    }

    fn push_decoded(
        &mut self,
        line: &str,
        now: u64,
        preferences: Preferences,
        event: Option<Event>,
        Decorations { auction, staff }: Decorations,
        channel: Channel,
    ) -> Option<u64> {
        if line.trim().is_empty() {
            return None;
        }
        self.touch();
        let bounded: String = line.chars().take(2048).collect();
        let (kind, name, mut body, joined) = event.unwrap_or_else(|| classify(&bounded));
        if staff.is_some()
            && let Some((i, _)) = body.char_indices().nth(2048)
        {
            body.truncate(i);
        }
        let channel = if matches!(kind, Kind::Whisper(_)) {
            Channel::Whisper
        } else {
            channel
        };
        if kind == Kind::Whisper(Whisper::Incoming) {
            self.last_whisper_sender = Some(name.clone());
        }
        if kind == Kind::Presence
            && let Some(old) = self
                .entries
                .iter_mut()
                .rev()
                .find(|e| !e.archived && e.kind == kind && e.name == name && e.staff == staff)
            && old.joined == joined
            && now.saturating_sub(old.at) < 5000
        {
            if body == "Впервые на сервере" {
                old.original = body;
            }
            return None;
        }
        let comparison = comparison_key(&bounded, preferences.ignore_prefix);
        if (matches!(kind, Kind::Message | Kind::TeamMessage) || kind.is_system())
            && preferences.repeats != RepeatMode::Off
        {
            let candidate = self
                .entries
                .iter()
                .enumerate()
                .rev()
                .take(if preferences.repeats == RepeatMode::Consecutive {
                    1
                } else {
                    50
                })
                .find(|(_, e)| {
                    !e.archived
                        && e.kind == kind
                        && e.auction == auction
                        && e.staff == staff
                        && e.channel == channel
                        && e.name == name
                        && e.comparison == comparison
                        && now >= e.at
                        && now - e.at <= u64::from(preferences.repeat_window) * 1000
                })
                .map(|(i, _)| i);
            if let Some(index) = candidate {
                let mut previous = self.entries.remove(index)?;
                previous.repetitions = previous.repetitions.saturating_add(1);
                previous.at = now;
                // Keep the cached translation and the per-message original toggle.
                self.entries.push_back(previous);
                return self.entries.back().map(|e| e.id);
            }
        }
        self.next = self.next.saturating_add(1);
        self.entries.push_back(Entry {
            id: self.next,
            archived: false,
            auction,
            staff,
            kind,
            channel,
            name,
            source_language: kind
                .is_chat()
                .then(|| detect_source_language(&body))
                .flatten(),
            original: body,
            translated: None,
            translation_language: TargetLanguage::default(),
            at: now,
            created_at: now,
            joined,
            repetitions: 1,
            show_original: false,
            comparison,
            raw: bounded,
        });
        if self.entries.len() > MAX_ENTRIES {
            // Keep recent auction receipts while ordinary chat scrolls past them.
            let index = self
                .entries
                .iter()
                .position(|e| {
                    e.archived || e.auction.is_none() || now.saturating_sub(e.at) >= 180_000
                })
                .unwrap_or(0);
            self.entries.remove(index);
        }
        Some(self.next)
    }
    /// The archive contains display data only; runtime IDs and reply targets are session-local.
    pub fn archive(&self) -> Value {
        Value::Array(self.entries.iter().map(|e| serde_json::json!({
            "kind": match e.kind { Kind::Message | Kind::TeamMessage => "message", Kind::Whisper(Whisper::Incoming) => "incoming", Kind::Whisper(Whisper::Outgoing) => "outgoing", Kind::Presence => "presence", Kind::Death => "death", Kind::System | Kind::Notice(_) => "system" },
            "notice": match e.kind {
                Kind::Notice(Notice::Advancement) => Some("advancement"),
                Kind::Notice(Notice::Home) => Some("home"),
                Kind::Notice(Notice::Teleport) => Some("teleport"),
                Kind::Notice(Notice::Team) => Some("team"),
                Kind::Notice(Notice::Claims) => Some("claims"),
                _ => None,
            },
            "channel": e.channel as u8,
            "auction": e.auction.map(|a| match a { AuctionNotice::Listed => "listed", AuctionNotice::Sold => "sold" }),
            "name": e.name, "original": e.original, "translated": e.translated,
            "source_language": e.source_language,
            "translation_language": e.translation_language.code(),
            "joined": e.joined, "repetitions": e.repetitions,
            "show_original": e.show_original, "raw": e.raw,
        })).collect())
    }
    /// Merge late disk reads before live messages, without recording unread/reply state.
    pub fn restore(&mut self, value: &Value, preferences: Preferences) -> Result<(), String> {
        let rows = value.as_array().ok_or("Invalid chat entries")?;
        if rows.len() > MAX_ENTRIES {
            return Err("Too many archived chat entries".into());
        }
        let mut restored = VecDeque::new();
        let mut next = self.next;
        for row in rows {
            let string = |key: &str, max: usize| -> Result<String, String> {
                let s = row[key]
                    .as_str()
                    .ok_or_else(|| format!("Invalid chat {key}"))?;
                if s.chars().count() > max {
                    return Err(format!("Oversized chat {key}"));
                }
                Ok(s.to_owned())
            };
            let kind = match row["kind"].as_str() {
                Some("message") => Kind::Message,
                Some("incoming") => Kind::Whisper(Whisper::Incoming),
                Some("outgoing") => Kind::Whisper(Whisper::Outgoing),
                Some("presence") => Kind::Presence,
                Some("death") => Kind::Death,
                Some("system") => match row["notice"].as_str() {
                    Some("advancement") => Kind::Notice(Notice::Advancement),
                    Some("home") => Kind::Notice(Notice::Home),
                    Some("teleport") => Kind::Notice(Notice::Teleport),
                    Some("team") => Kind::Notice(Notice::Team),
                    Some("claims") => Kind::Notice(Notice::Claims),
                    _ => Kind::System,
                },
                _ => return Err("Invalid archived chat kind".into()),
            };
            let channel = match row["channel"].as_u64() {
                Some(0) => Channel::All,
                Some(1) => Channel::Whisper,
                Some(2) => Channel::Party,
                Some(3) => Channel::Trade,
                Some(4) => Channel::Team,
                _ => return Err("Invalid chat channel".into()),
            };
            let kind = if channel == Channel::Team && kind == Kind::Message {
                Kind::TeamMessage
            } else {
                kind
            };
            let auction = match row["auction"].as_str() {
                Some("listed") => Some(AuctionNotice::Listed),
                Some("sold") => Some(AuctionNotice::Sold),
                None if row["auction"].is_null() => None,
                _ => return Err("Invalid auction notice".into()),
            };
            let translated = if row["translated"].is_null() {
                None
            } else {
                Some(string("translated", 2048)?)
            };
            let joined = if row["joined"].is_null() {
                None
            } else {
                Some(row["joined"].as_bool().ok_or("Invalid presence")?)
            };
            let raw = string("raw", 2048)?;
            next = next.checked_add(1).ok_or("Chat ID overflow")?;
            restored.push_back(Entry {
                id: next,
                archived: true,
                auction,
                staff: None,
                kind,
                channel,
                name: string("name", 256)?,
                source_language: if kind.is_chat() {
                    row["source_language"]
                        .as_str()
                        .and_then(source_language)
                        .or_else(|| row["original"].as_str().and_then(detect_source_language))
                } else {
                    None
                },
                original: string("original", 2048)?,
                translated,
                translation_language: TargetLanguage::from_code(
                    row["translation_language"].as_str().unwrap_or_default(),
                )
                .unwrap_or_default(),
                at: 0,
                created_at: 0,
                joined,
                repetitions: row["repetitions"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or("Invalid repetitions")?,
                show_original: row["show_original"]
                    .as_bool()
                    .ok_or("Invalid original toggle")?,
                comparison: comparison_key(&raw, preferences.ignore_prefix),
                raw,
            });
        }
        self.next = next;
        restored.append(&mut self.entries);
        while restored.len() > MAX_ENTRIES {
            restored.pop_front();
        }
        self.touch();
        self.entries = restored;
        Ok(())
    }
    /// The entries as drawn for `target`: a translation made for another language is not shown.
    pub fn snapshot(&self, target: impl Into<TargetLanguage>) -> Vec<Entry> {
        let target = target.into();
        self.entries
            .iter()
            .cloned()
            .map(|mut entry| {
                if !entry.has_translation(target) {
                    entry.translated = None;
                }
                entry
            })
            .collect()
    }
    /// Mark `entries` changed. Callers that edit entries in place must call this.
    pub fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn reconfigure(&mut self, preferences: Preferences) {
        self.touch();
        for entry in &mut self.entries {
            entry.comparison = comparison_key(&entry.raw, preferences.ignore_prefix);
        }
    }
    pub fn toggle_original(&mut self, id: u64) -> bool {
        self.touch();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.show_original = !entry.show_original;
            return true;
        }
        false
    }
    pub fn clear(&mut self) {
        self.touch();
        self.entries.clear();
        self.last_whisper_sender = None;
        self.scroll = 0;
    }
    pub fn translate(&mut self, id: u64, text: String, language: impl Into<TargetLanguage>) {
        self.touch();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.translated = Some(text.chars().take(2048).collect());
            entry.translation_language = language.into();
        }
    }
}
/// Remember the current roster's heads (name -> uuid and skin); a map past 256 names restarts.
pub fn refresh_heads(
    heads: &mut std::collections::HashMap<String, (u128, String)>,
    players: impl IntoIterator<Item = (String, (u128, String))>,
) {
    if heads.len() > 256 {
        heads.clear();
    }
    for (name, head) in players {
        heads.insert(name, head);
    }
}
/// Opacity of a card by age; restored (archived) cards show only while reading history.
pub fn fade(entry: &Entry, now: u64, focused: bool, duration: u16) -> f32 {
    if focused {
        return 1.0;
    }
    if entry.archived {
        return 0.0;
    }
    let age = now.saturating_sub(entry.at) as f32;
    let life = f32::from(duration) * 1000.0;
    ((life - age) / 1500.0).clamp(0.0, 1.0)
}
pub fn wrap(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    // Preserve prefix overflow checks: resource packs can give any glyph a negative advance, so
    // the width of the whole string does not establish that every prefix fits. The card cache
    // avoids repeating this work for unchanged text without making assumptions about font metrics.
    let mut rows = Vec::new();
    let mut line = String::new();
    for c in text.chars().take(2048) {
        if c == '\n' {
            rows.push(std::mem::take(&mut line));
            continue;
        }
        line.push(c);
        if measure(&line) > width.max(12.0) && line.chars().count() > 1 {
            if let Some(boundary) = line.rfind(char::is_whitespace) {
                let head = line[..boundary].trim_end();
                if !head.is_empty() {
                    let remainder = line[boundary..].trim_start().to_owned();
                    rows.push(head.to_owned());
                    line = remainder;
                    continue;
                }
            }
            // A word wider than an empty line has no usable space boundary.
            // Retain the UTF-8-safe fallback instead of clipping or dropping it.
            line.pop();
            rows.push(std::mem::take(&mut line));
            line.push(c);
        }
    }
    if !line.is_empty() || rows.is_empty() {
        rows.push(line);
    }
    rows
}
#[cfg(test)]
mod tests {

    fn player<'a>(
        chat_type: &'a str,
        roster_name: &'a str,
        typed_body: &'a str,
        unsigned_body: Option<&'a str>,
    ) -> StaffOrigin<'a> {
        StaffOrigin::Player {
            chat_type,
            roster_name,
            typed_body,
            unsigned_body,
        }
    }

    #[test]
    fn horizon_smp_staff_is_read_only_from_exact_server_sender_positions() {
        let cases = [
            ("<[Admin] Alex> hello", Kind::Message, "Alex", Staff::Admin),
            ("([Mod] Alex): hello", Kind::Message, "Alex", Staff::Mod),
            ("* [Mod] Alex waves", Kind::Message, "Alex", Staff::Mod),
            (
                "[Mod] Alex joined the game",
                Kind::Presence,
                "Alex",
                Staff::Mod,
            ),
            (
                "[Mod] Alex was slain by Steve",
                Kind::Death,
                "Alex",
                Staff::Mod,
            ),
            (
                "[Admin] Alex whispers to you: hi",
                Kind::Whisper(Whisper::Incoming),
                "Alex",
                Staff::Admin,
            ),
            (
                "You whisper to [Mod] ~Alex: hi",
                Kind::Whisper(Whisper::Outgoing),
                "~Alex",
                Staff::Mod,
            ),
        ];
        for (line, kind, name, staff) in cases {
            let component = serde_json::json!({"text": "", "extra": [{"text": line}]});
            let marked = smp_staff_line(line, &component, StaffOrigin::ServerSystem).unwrap();
            assert_eq!(
                (marked.kind(), marked.name(), marked.staff),
                (kind, name, staff)
            );
            // No literal signed player or disguised text can acquire a badge.
            assert!(
                smp_staff_line(
                    line,
                    &component,
                    player("minecraft:chat", "Alex", "ordinary message", None)
                )
                .is_none()
            );
            assert!(smp_staff_line(line, &Value::Null, StaffOrigin::ServerSystem).is_none());
        }
        for line in [
            "<Alex> [Admin] Steve joined the game",
            "<Alex> <[Mod] Steve> hello",
            "<[Admin] [Mod] Alex> hi",
            "<[Mod] alex!> hi",
            "<[Moderator] Alex> hi",
            "<[mod] Alex> hi",
            "<[Admin] Alex>",
            "Server: [Mod] Alex joined the game",
        ] {
            let component = serde_json::json!({"text": line});
            assert!(
                smp_staff_line(line, &component, StaffOrigin::ServerSystem).is_none(),
                "{line}"
            );
        }
    }

    #[test]
    fn decorated_player_chat_never_parses_a_badge_in_its_body() {
        let line = "<[Admin] Alex> [Mod] Steve joined the game";
        let component = serde_json::json!({
            "translate": "chat.type.text",
            "with": [{"text": "[Admin] ", "extra": [{"text": "Alex"}]},
                {"text": "[Mod] Steve joined the game"}],
        });
        let marked = smp_staff_line(
            line,
            &component,
            player("minecraft:chat", "Alex", "ordinary message", None),
        )
        .unwrap();
        assert_eq!(
            marked.event,
            (
                Kind::Message,
                "Alex".into(),
                "[Mod] Steve joined the game".into(),
                None
            ),
        );
        assert!(smp_staff_player_candidate(&component, "minecraft:chat"));
        assert!(!smp_staff_player_candidate(&component, "example:reordered"));
        for origin in [
            player("example:reordered", "Alex", "ordinary", None),
            player("minecraft:chat", "OtherPlayer", "ordinary", None),
            player("minecraft:chat", "Alex", "[Admin] Alex", None),
            player("minecraft:chat", "Alex", "ordinary", Some("[Admin] Alex")),
        ] {
            assert!(smp_staff_line(line, &component, origin).is_none());
        }
        let ordinary = serde_json::json!({
            "translate": "chat.type.text",
            "with": ["Alex", {"text": "<[Admin] Steve> hi"}],
        });
        assert!(smp_staff_line("literal", &ordinary, StaffOrigin::ServerSystem).is_none());
        let nested = serde_json::json!({"translate": "unknown", "with": [component]});
        assert!(smp_staff_line(line, &nested, StaffOrigin::ServerSystem).is_none());
        let event =
            serde_json::json!({"translate": "multiplayer.player.left", "with": ["[Mod] Alex"]});
        assert!(
            smp_staff_line(
                "[Mod] Alex left the game",
                &event,
                player("minecraft:chat", "Alex", "ordinary message", None)
            )
            .is_none()
        );
        assert_eq!(
            smp_staff_line(
                "[Mod] Alex left the game",
                &event,
                StaffOrigin::ServerSystem
            )
            .unwrap()
            .event,
            (
                Kind::Presence,
                "Alex".into(),
                "Отключился".into(),
                Some(false)
            ),
        );
        let death = serde_json::json!({"translate": "death.attack.player", "with": ["[Mod] Alex", "[Admin] Steve"]});
        let marked = smp_staff_line(
            "[Mod] Alex was slain by [Admin] Steve",
            &death,
            StaffOrigin::ServerSystem,
        )
        .unwrap();
        assert_eq!((marked.kind(), marked.name()), (Kind::Death, "Alex"));
    }

    #[test]
    fn staff_does_not_change_permissions_replies_or_archive_identity() {
        let prefs = Preferences {
            repeats: RepeatMode::Consecutive,
            ..Preferences::default()
        };
        let mut feed = Feed::default();
        for (at, line) in [
            (1, "<Alex> hi"),
            (2, "<[Mod] Alex> hi"),
            (3, "<[Mod] Alex> hi"),
            (4, "<[Admin] Alex> hi"),
        ] {
            let component = serde_json::json!({"text": line});
            if let Some(marked) = smp_staff_line(line, &component, StaffOrigin::ServerSystem) {
                feed.push_smp_staff(line, marked, at, prefs);
            } else {
                feed.push_component(line, &component, at, prefs);
            }
        }
        assert_eq!(feed.entries.len(), 3);
        assert!(
            feed.entries
                .iter()
                .all(|entry| entry.name == "Alex" && entry.original == "hi")
        );
        assert_eq!(
            (feed.entries[1].staff, feed.entries[1].repetitions),
            (Some(Staff::Mod), 2)
        );
        let line = "[Admin] Alex whispers to you: test";
        let dm = serde_json::json!({"translate": "commands.message.display.incoming", "with": ["[Admin] Alex", "test"]});
        feed.push_smp_staff(
            line,
            smp_staff_line(
                line,
                &dm,
                player("minecraft:msg_command_incoming", "Alex", "test", None),
            )
            .unwrap(),
            5,
            prefs,
        );
        assert_eq!(feed.last_whisper_sender.as_deref(), Some("Alex"));
        assert_eq!(feed.entries.back().unwrap().channel, Channel::Whisper);
        let mut restored = Feed::default();
        restored.restore(&feed.archive(), prefs).unwrap();
        assert!(
            restored
                .entries
                .iter()
                .all(|entry| entry.staff.is_none() && entry.name == "Alex")
        );
        assert_eq!(restored.last_whisper_sender, None);
        let presence = "[Mod] Alex joined the game";
        feed.push_with("Alex joined the game", 6, prefs);
        feed.push_smp_staff(
            presence,
            smp_staff_line(
                presence,
                &serde_json::json!({"text": presence}),
                StaffOrigin::ServerSystem,
            )
            .unwrap(),
            7,
            prefs,
        );
        assert_eq!(
            feed.entries
                .iter()
                .filter(|entry| entry.kind == Kind::Presence)
                .count(),
            2
        );
    }

    #[test]
    fn arrow_separated_chat_is_a_player_message() {
        let p = Preferences {
            repeats: RepeatMode::Off,
            hide_global: true,
            ..Preferences::default()
        };
        let mut f = Feed::default();
        for (line, name, body) in [
            (
                "Kairo0_ »  yo some1 come spawn",
                "Kairo0_",
                "yo some1 come spawn",
            ),
            ("Azael_Nyaa »  :CCCCCC", "Azael_Nyaa", ":CCCCCC"),
            (
                "Eve »  Bob » was slain by me",
                "Eve",
                "Bob » was slain by me",
            ),
            ("[Mod] antiware »  hi", "antiware", "hi"),
        ] {
            f.push_with(line, 0, p);
            let e = f.entries.back().unwrap();
            assert_eq!(
                (e.kind, e.name.as_str(), e.original.as_str()),
                (Kind::Message, name, body),
                "{line}"
            );
        }
        // A typed line carries no proof of the tag: the name is bare and there is no badge.
        assert_eq!(f.entries.back().unwrap().staff, None);
        assert!(line_hidden_by_global_off(p, "Kairo0_ »  hello", |_| false));
        assert!(!line_hidden_by_global_off(p, "Kairo0_ »  hello", |_| true));
        // Advancements carry the same decoration but stay system lines; a typed death stays chat.
        let advancement = classify("Blitztrre_ »  has made the advancement [Getting an Upgrade]");
        assert_eq!(advancement.0, Kind::System);
        assert_eq!(
            advancement.2,
            "Blitztrre_ has made the advancement [Getting an Upgrade]"
        );
        assert_eq!(classify("Eve »  was slain by Zombie").0, Kind::Message);
        // From the server, decorated joins, leaves and deaths are events again.
        for (line, kind, name) in [
            ("dragao9 »  left the game", Kind::Presence, "dragao9"),
            ("Yunbla »  drowned", Kind::Death, "Yunbla"),
            (
                "[Mod] antiware »  joined the game",
                Kind::Presence,
                "antiware",
            ),
        ] {
            f.push_component(line, &serde_json::json!({"text": line}), 0, p);
            let e = f.entries.back().unwrap();
            assert_eq!((e.kind, e.name.as_str()), (kind, name), "{line}");
        }
        assert_eq!(f.entries.back().unwrap().staff, Some(Staff::Mod));
        let left = serde_json::json!({"translate": "multiplayer.player.left", "with": [{"text": "Kairo0_ » "}]});
        f.push_component("Kairo0_ »  left the game", &left, 9000, p);
        assert_eq!(
            (
                f.entries.back().unwrap().kind,
                f.entries.back().unwrap().name.as_str()
            ),
            (Kind::Presence, "Kairo0_")
        );
        // The current single-space form, with the killer's name decorated too.
        for (line, kind, name, body) in [
            (
                "nevesotario » desliga o som",
                Kind::Message,
                "nevesotario",
                "desliga o som",
            ),
            (
                "[Admin] rdbt » ill fix chat in a min",
                Kind::Message,
                "rdbt",
                "ill fix chat in a min",
            ),
        ] {
            f.push_with(line, 0, p);
            let e = f.entries.back().unwrap();
            assert_eq!(
                (e.kind, e.name.as_str(), e.original.as_str()),
                (kind, name, body),
                "{line}"
            );
        }
        for (line, kind, name, body) in [
            (
                "ssugar_crashh » left the game",
                Kind::Presence,
                "ssugar_crashh",
                "Отключился",
            ),
            (
                "Glosarik » was blown up by Enfluence »",
                Kind::Death,
                "Glosarik",
                "was blown up by Enfluence",
            ),
            (
                "BeReZaaz » was slain by Enderman",
                Kind::Death,
                "BeReZaaz",
                "was slain by Enderman",
            ),
        ] {
            f.push_component(line, &serde_json::json!({"text": line}), 20_000, p);
            let e = f.entries.back().unwrap();
            assert_eq!(
                (e.kind, e.name.as_str(), e.original.as_str()),
                (kind, name, body),
                "{line}"
            );
        }
        let death = serde_json::json!({"translate": "death.attack.explosion.player", "with": [{"text": "Glosarik"}, {"text": "Enfluence »"}]});
        f.push_component("Glosarik » was blown up by Enfluence »", &death, 30_000, p);
        assert_eq!(
            f.entries.back().unwrap().original,
            "was blown up by Enfluence"
        );
        assert_eq!(
            classify("KimGwangBae » has made the advancement [Take Aim]").0,
            Kind::System
        );
        for (line, kind, name, body) in [
            (
                "You whisper to MarlBerry »: test cat meow",
                Kind::Whisper(Whisper::Outgoing),
                "MarlBerry",
                "test cat meow",
            ),
            (
                "MarlBerry » whispers to you: and u",
                Kind::Whisper(Whisper::Incoming),
                "MarlBerry",
                "and u",
            ),
            (
                "MarlBerry whispers to you »: and u",
                Kind::Whisper(Whisper::Incoming),
                "MarlBerry",
                "and u",
            ),
            (
                "[Admin] rdbt » whispers to you: ok",
                Kind::Whisper(Whisper::Incoming),
                "rdbt",
                "ok",
            ),
        ] {
            f.push_component(line, &serde_json::json!({"text": line}), 40_000, p);
            let e = f.entries.back().unwrap();
            assert_eq!(
                (e.kind, e.name.as_str(), e.original.as_str()),
                (kind, name, body),
                "{line}"
            );
        }
        assert_eq!(f.entries.back().unwrap().staff, Some(Staff::Admin));
        assert_eq!(f.last_whisper_sender.as_deref(), Some("rdbt"));
        let incoming = serde_json::json!({"translate": "commands.message.display.incoming", "with": [{"text": "MarlBerry »"}, {"text": "hi"}]});
        f.push_player_component("MarlBerry » whispers to you: hi", &incoming, 50_000, p);
        assert_eq!(f.entries.back().unwrap().name, "MarlBerry");
        // A Russian client: the server's translatable events read in Russian, decorated like chat.
        for (line, key, kind) in [
            (
                "GamerOoFZZ » получил достижение «[Каменный век]»",
                "chat.type.advancement.task",
                Kind::Notice(Notice::Advancement),
            ),
            (
                "PoloLacoste » завершил испытание «[Вернуть отправителю]»",
                "chat.type.advancement.challenge",
                Kind::Notice(Notice::Advancement),
            ),
            (
                "Uzab » покинул игру",
                "multiplayer.player.left",
                Kind::Presence,
            ),
            (
                "RedressTheSunder » был обречён на падение благодаря z_tq »",
                "death.fell.assist",
                Kind::Death,
            ),
            (
                "Deadxfaced » преобразовал кинетическую энергию во внутреннюю",
                "death.attack.flyIntoWall",
                Kind::Death,
            ),
            (
                "benkail » разбился насмерть",
                "death.fell.accident.generic",
                Kind::Death,
            ),
        ] {
            let name = line.split_once(" » ").unwrap().0;
            let component = serde_json::json!({"translate": key, "with": [{"text": format!("{name} »")}, {"text": "z_tq »"}]});
            f.push_component(line, &component, 60_000, p);
            let e = f.entries.back().unwrap();
            assert_eq!(e.kind, kind, "{line}");
            assert!(!e.original.contains(" »"), "{line}: {}", e.original);
            if !kind.is_system() {
                assert_eq!(e.name, name, "{line}");
            }
        }
        // Without a translation the same words are a player's message, also in Russian.
        f.push_component(
            "Kredezy » а че так",
            &serde_json::json!({"text": "Kredezy » а че так"}),
            70_000,
            p,
        );
        assert_eq!(f.entries.back().unwrap().kind, Kind::Message);
        let typed = "Kredezy » получил достижение «[Каменный век]»";
        assert_eq!(classify(typed).0, Kind::System);
        f.push_with("Eve »  left the game", 0, p);
        assert_eq!(f.entries.back().unwrap().kind, Kind::Message);
        assert_eq!(classify("Two Words »  hi").0, Kind::System);
        assert_eq!(classify("Eve »  ").0, Kind::System);
    }
    #[test]
    fn a_staff_tag_in_server_team_chat_becomes_a_badge() {
        let p = Preferences::default();
        let mut f = Feed::default();
        let line = "[Team] [Mod] antiware: hi: there";
        f.push_component(line, &serde_json::json!({"text": line}), 0, p);
        let e = f.entries.back().unwrap();
        assert_eq!(
            (e.kind, e.name.as_str(), e.staff, e.original.as_str()),
            (Kind::TeamMessage, "antiware", Some(Staff::Mod), "hi: there")
        );
        f.push_with("<Eve> [Team] [Mod] Bob: hi", 0, p);
        let e = f.entries.back().unwrap();
        assert_eq!(
            (e.kind, e.name.as_str(), e.staff),
            (Kind::Message, "Eve", None)
        );
    }
    #[test]
    fn team_lines_translate_as_player_text_and_keep_their_own_archive_channel() {
        let preferences = Preferences {
            hide_global: true,
            ..Preferences::default()
        };
        let mut feed = Feed::default();
        let line = "[Team] LatvianGooSe: Вы чего строите?";
        let component = serde_json::json!({"text": line});
        feed.push_player_component(line, &component, 1, preferences);
        let id = feed
            .push_component(line, &component, 2, preferences)
            .unwrap();
        assert_ne!(feed.entries[0].channel, Channel::Team);
        let entry = &feed.entries[1];
        assert_eq!(entry.kind, Kind::TeamMessage);
        assert_eq!(entry.name, "LatvianGooSe");
        assert_eq!(entry.original, "Вы чего строите?");
        assert!(Channel::Team.shows(entry));
        assert!(!Channel::Party.shows_with_friends(entry, true));
        assert!(!hidden_by_global_off(preferences, entry.kind, false));
        feed.translate(id, "What are you building?".into(), Language::English);
        let mut restored = Feed::default();
        restored.restore(&feed.archive(), preferences).unwrap();
        let entry = &restored.entries[1];
        assert_eq!(entry.kind, Kind::TeamMessage);
        assert_eq!(entry.body(true), "What are you building?");
        assert_eq!(entry.body(false), "Вы чего строите?");
    }

    #[test]
    fn nearby_lines_are_player_messages_in_the_main_channel() {
        let preferences = Preferences::default();
        let mut feed = Feed::default();
        let line = "[Nearby] LatvianGooSe: test";
        let component = serde_json::json!({"text": line});
        feed.push_player_component(line, &component, 1, preferences);
        feed.push_component(line, &component, 2, preferences);
        assert_ne!(feed.entries[0].name, "LatvianGooSe");
        let entry = &feed.entries[1];
        assert_eq!(entry.kind, Kind::Message);
        assert_eq!(entry.name, "LatvianGooSe");
        assert_eq!(entry.original, "test");
        assert_eq!(entry.channel, Channel::All);
        for line in ["Usage: /pc <message>", "[Nearby] Not a name!: hi"] {
            feed.push_component(line, &serde_json::json!({"text": line}), 3, preferences);
            assert_eq!(feed.entries.back().unwrap().kind, Kind::System);
        }
    }

    #[test]
    fn server_notices_preserve_the_complete_multiline_reply_and_ignore_player_lookalikes() {
        let preferences = Preferences::default();
        let mut feed = Feed::default();
        let line = "Alex получил достижение «Алмазы!»";
        let component = serde_json::json!({"translate": "chat.type.advancement.task", "with": ["Alex", "Алмазы!"]});
        feed.push_player_component(line, &component, 1, preferences);
        feed.push_component(line, &component, 2, preferences);
        assert_ne!(feed.entries[0].kind, Kind::Notice(Notice::Advancement));
        assert_eq!(feed.entries[1].kind, Kind::Notice(Notice::Advancement));
        for (line, notice) in [
            ("Homes (2):\nbase\nhome", Notice::Home),
            ("No home \"base\"; /homes lists yours.", Notice::Home),
            ("Teleporting in 2 s: don't move.", Notice::Teleport),
            ("Teleported to home \"home\".", Notice::Home),
            (
                "Team homes (0 of 22): none yet. /team sethome <name>",
                Notice::Team,
            ),
            ("Team Team (PvP between members: off)", Notice::Team),
            ("Teleport Requests", Notice::Teleport),
            (
                "Asked Azael_Nyaa to teleport to you (60 s to answer).",
                Notice::Teleport,
            ),
            (
                "/tpahere <player> — Ask a player to teleport to you.",
                Notice::Teleport,
            ),
            (
                "/tpdeny [player] — Decline an incoming request.",
                Notice::Teleport,
            ),
            (
                "Chunk borders on: green banners are yours, red someone else's, white free. /claim show turns them off.",
                Notice::Claims,
            ),
        ] {
            feed.push_component(line, &serde_json::json!({"text": line}), 3, preferences);
            let entry = feed.entries.back().unwrap();
            assert_eq!(entry.kind, Kind::Notice(notice));
            assert_eq!(entry.original, line);
        }
    }

    #[test]
    fn original_badge_follows_ui_language_without_changing_message_or_translation() {
        let mut feed = Feed::default();
        let id = feed
            .push_with("<Alex> hello", 1, Preferences::default())
            .unwrap();
        feed.translate(id, "привет".into(), Language::Russian);
        for (language, expected) in [
            (Language::English, "Alex [orig.]: "),
            (Language::Russian, "Alex [ориг.]: "),
        ] {
            let entry = &feed.entries[0];
            assert_eq!(entry.chat_prefix(&entry.name, language), "Alex: ");
            assert_eq!(entry.body(true), "привет");
            assert!(feed.toggle_original(id));
            let entry = &feed.entries[0];
            assert_eq!(entry.chat_prefix(&entry.name, language), expected);
            assert_eq!(entry.body(true), "hello");
            assert_eq!(entry.original, "hello");
            assert_eq!(entry.translated.as_deref(), Some("привет"));
            assert_eq!(
                entry.translation_language,
                TargetLanguage::from(Language::Russian)
            );
            let other = language.other();
            assert_eq!(
                entry.chat_prefix("Alex", other),
                if other == Language::English {
                    "Alex [orig.]: "
                } else {
                    "Alex [ориг.]: "
                }
            );
            assert!(feed.toggle_original(id));
            assert_eq!(feed.entries[0].chat_prefix("Alex", language), "Alex: ");
        }
    }
    use super::*;
    #[test]
    fn chat_wrap_moves_a_whole_word_to_the_next_line() {
        let measure = |s: &str| s.chars().count() as f32;
        assert_eq!(
            wrap("hello wonderful world", 16.0, measure),
            ["hello wonderful", "world"]
        );
        assert_eq!(
            wrap("Steve: hello beautiful world", 18.0, measure),
            ["Steve: hello", "beautiful world"]
        );
        assert_eq!(
            wrap("Привет красивый мир", 12.0, measure),
            ["Привет", "красивый мир"]
        );
        assert_eq!(
            wrap("hello\u{2003}wonderful", 12.0, measure),
            ["hello", "wonderful"]
        );
        assert_eq!(wrap("one  two three", 12.0, measure), ["one  two", "three"]);
    }
    #[test]
    fn chat_wrap_preserves_newlines_and_bounds_oversized_words() {
        let measure = |s: &str| s.chars().count() as f32;
        assert_eq!(
            wrap("hello\n\nworld", 12.0, measure),
            ["hello", "", "world"]
        );
        assert_eq!(wrap("", 12.0, measure), [""]);
        let word = "длинноесловобезпробелов";
        let rows = wrap(word, 12.0, measure);
        assert!(rows.iter().all(|r| measure(r) <= 12.0));
        assert_eq!(rows.concat(), word);
    }
    #[test]
    fn chat_wrap_uses_measured_width_instead_of_character_count() {
        let measure = |s: &str| s.chars().map(|c| if c == 'W' { 4.0 } else { 1.0 }).sum();
        assert_eq!(wrap("iii WWW iii", 12.0, measure), ["iii", "WWW", "iii"]);
        assert_eq!(wrap("hello world!", 12.0, measure), ["hello world!"]);
        let text = "word ".repeat(500);
        let rows = wrap(&text, 12.0, measure);
        assert!(rows.iter().all(|row| measure(row) <= 12.0));
        assert!(rows.concat().chars().count() <= 2048);
    }
    #[test]
    fn archived_auction_receipts_cannot_evict_new_live_chat() {
        let p = Preferences::default();
        let mut source = Feed::default();
        source.push_with("<Alex> old", 1, p);
        let mut row = source.archive()[0].clone();
        row["auction"] = serde_json::json!("sold");
        let mut restored = Feed::default();
        restored
            .restore(&Value::Array(vec![row; MAX_ENTRIES]), p)
            .unwrap();
        let live_id = restored.push_with("<Bob> fresh", 10, p).unwrap();
        assert_eq!(restored.entries.len(), MAX_ENTRIES);
        assert_eq!(restored.entries.back().unwrap().id, live_id);
        assert!(!restored.entries.back().unwrap().archived);
    }
    #[test]
    fn archive_distinguishes_english_translations_from_legacy_russian_ones() {
        let preferences = Preferences::default();
        let mut feed = Feed::default();
        let id = feed.push_with("<Alex> hello", 1, preferences).unwrap();
        feed.translate(id, "привет".into(), Language::Russian);
        let id = feed.push_with("<Alex> привет", 2, preferences).unwrap();
        feed.translate(id, "hello".into(), Language::English);
        let mut archive = feed.archive();
        archive[0]
            .as_object_mut()
            .unwrap()
            .remove("translation_language");
        let mut restored = Feed::default();
        restored.restore(&archive, preferences).unwrap();
        assert!(restored.entries[0].has_translation(Language::Russian));
        assert!(!restored.entries[0].has_translation(Language::English));
        assert!(restored.entries[1].has_translation(Language::English));
        assert!(!restored.entries[1].has_translation(Language::Russian));
    }
    #[test]
    fn archive_merge_keeps_live_ids_and_reply_target_without_repeat_coalescing() {
        let p = Preferences::default();
        let mut old = Feed::default();
        let id = old.push_with("<Alex> hello", 1, p).unwrap();
        old.translate(id, "привет".into(), Language::Russian);
        old.toggle_original(id);
        old.push_component("", &serde_json::json!({}), 2, p);
        let incoming = serde_json::json!({"translate": "commands.message.display.incoming", "with": ["OldSender", "secret"]});
        old.push_player_component("old whisper", &incoming, 3, p);
        let mut live = Feed::default();
        let live_id = live.push_with("<Bob> live", 2, p).unwrap();
        live.restore(&old.archive(), p).unwrap();
        assert_eq!(live.entries.len(), 3);
        assert!(live.last_whisper_sender.is_none());
        assert_eq!(live.entries.back().unwrap().id, live_id);
        assert!(!live.entries.back().unwrap().archived);
        assert!(live.entries[0].archived && live.entries[0].show_original);
        assert_eq!(live.entries[0].translated.as_deref(), Some("привет"));
        assert_eq!(live.entries[0].source_language.as_deref(), Some("EN"));
        let fresh = live.push_with("<Alex> hello", 4, p).unwrap();
        assert_ne!(fresh, live.entries[0].id);
        assert_eq!(live.entries.len(), 4);
        assert_eq!(live.entries.back().unwrap().repetitions, 1);
        assert!(!live.entries.back().unwrap().archived);
        let incoming = serde_json::json!({"translate": "commands.message.display.incoming", "with": ["NewSender", "live secret"]});
        live.push_player_component("new whisper", &incoming, 5, p);
        assert_eq!(live.last_whisper_sender.as_deref(), Some("NewSender"));
    }
    #[test]
    fn invalid_archive_does_not_partially_replace_live_feed() {
        let mut feed = Feed::default();
        let p = Preferences::default();
        feed.push_with("<Alex> live", 1, p);
        let mut bad = feed.archive();
        bad.as_array_mut()
            .unwrap()
            .push(serde_json::json!({"kind": "invalid"}));
        assert!(feed.restore(&bad, p).is_err());
        assert_eq!(feed.entries.len(), 1);
        assert!(!feed.entries[0].archived);
        let mut oversized = feed.archive();
        oversized[0]["original"] = serde_json::json!("x".repeat(2049));
        assert!(feed.restore(&oversized, p).is_err());
        assert_eq!(feed.entries[0].original, "live");
        let row = feed.archive()[0].clone();
        assert!(
            feed.restore(&Value::Array(vec![row; MAX_ENTRIES + 1]), p)
                .is_err()
        );
    }
    #[test]
    fn chat_tabs_keep_trusted_sources_and_independent_unread_counts() {
        let mut feed = Feed::default();
        let p = Preferences::default();
        let notice = "Trade request sent to Alex.";
        feed.push_with(notice, 0, p);
        feed.push_component(notice, &serde_json::json!({"text": notice}), 1, p);
        feed.push_local("[Party] Alex joined.", 2, p);
        assert_eq!(feed.entries.len(), 3);
        assert_eq!(feed.entries[0].channel, Channel::All);
        assert!(Channel::Trade.shows(&feed.entries[1]));
        assert!(Channel::Party.shows(&feed.entries[2]));
        let mut tabs = Tabs::default();
        tabs.record(Channel::Trade);
        tabs.record(Channel::Party);
        tabs.record(Channel::Party);
        tabs.selected = Channel::Trade;
        tabs.read();
        assert_eq!(tabs.unread(Channel::Trade), 0);
        assert_eq!(tabs.unread(Channel::Party), 2);
        tabs.selected = Channel::All;
        tabs.read();
        assert_eq!(tabs.unread(Channel::Party), 0);
    }
    #[test]
    fn whispers_keep_the_body_and_only_incoming_updates_reply_target() {
        let mut feed = Feed::default();
        let p = Preferences::default();
        let incoming = serde_json::json!({
            "translate": "commands.message.display.incoming",
            "with": [{"text": "Alex_42", "color": "gray"}, {"text": "hello", "extra": [" there"]}]
        });
        let id = feed
            .push_player_component("локализованное ЛС", &incoming, 1, p)
            .unwrap();
        let entry = &feed.entries[0];
        assert_eq!(entry.kind, Kind::Whisper(Whisper::Incoming));
        assert!(entry.kind.is_chat());
        assert_eq!(entry.original, "hello there");
        feed.translate(id, "привет".into(), Language::Russian);
        assert_eq!(feed.entries[0].body(true), "привет");
        let outgoing = "You whisper to Bob: Steve whispers to you: hi";
        feed.push_component(outgoing, &serde_json::json!({"text": outgoing}), 2, p);
        let entry = &feed.entries[1];
        assert_eq!(entry.kind, Kind::Whisper(Whisper::Outgoing));
        assert_eq!(entry.name, "Bob");
        assert_eq!(feed.last_whisper_sender.as_deref(), Some("Alex_42"));
        let fake = "Eve whispers to you: forged";
        feed.push_with(fake, 3, p);
        feed.push_player_component(fake, &serde_json::json!({"text": fake}), 4, p);
        assert_eq!(feed.last_whisper_sender.as_deref(), Some("Alex_42"));
        let literal = "~Rocky whispers to you: psst";
        feed.push_component(literal, &serde_json::json!({"text": literal}), 5, p);
        assert_eq!(feed.last_whisper_sender.as_deref(), Some("~Rocky"));
        feed.clear();
        assert_eq!(feed.last_whisper_sender, None);
    }

    #[test]
    fn nickname_list_includes_pay_and_preserves_the_amount_argument() {
        let names = ["Bob", "albert", "Alex_42", "not a name", "albert"].map(str::to_owned);
        for command in ["pay", "msg", "tpa", "trade", "minecraft:pay"] {
            let input = format!("/{command} AL");
            let (start, matches) = nickname_suggestions(&input, &names).unwrap();
            assert_eq!(&input[start..], "AL");
            assert_eq!(matches, ["albert", "Alex_42"]);
        }
        assert_eq!(
            nickname_suggestions("/pay ", &names).unwrap().1,
            ["albert", "Alex_42", "Bob"]
        );
        assert_eq!(
            nickname_suggestions("/pay  Bo", &names).unwrap(),
            (6, vec!["Bob".into()])
        );
        for input in [
            "/pay Bob 100",
            "/pay Bob ",
            "/pay @a",
            "/pay",
            "/reply Bo",
            "/msg Bob hi",
        ] {
            assert_eq!(nickname_suggestions(input, &names), None, "{input}");
        }
        assert!(
            nickname_suggestions("/pay no_match", &names)
                .unwrap()
                .1
                .is_empty()
        );
    }
    #[test]
    fn auction_receipts_require_server_origin_and_exact_grammar() {
        let p = Preferences::default();
        let samples = [
            (
                "Listed #12: 64 diamond for 1,000 coins (15.62 each), 48h.",
                AuctionNotice::Listed,
            ),
            (
                "Auction #3: 1 diamond_sword from 100 coins, ends in 2h.",
                AuctionNotice::Listed,
            ),
            (
                "Steve bought your 10 diamond for 1,000 coins.",
                AuctionNotice::Sold,
            ),
            (
                "Auction #1 (3 emerald) sold to Steve for 400 coins.",
                AuctionNotice::Sold,
            ),
        ];
        let mut f = Feed::default();
        for (line, kind) in samples {
            f.push_with(line, 0, p); // local/player text cannot promote a receipt
            assert_eq!(f.entries.back().unwrap().auction, None);
            f.push_component(line, &serde_json::json!({"text":line}), 1, p);
            let entry = f.entries.back().unwrap();
            assert_eq!(entry.auction, Some(kind));
            assert_eq!(entry.original, line);
            assert_eq!(entry.repetitions, 1); // never merge an untrusted copy
        }
        for line in [
            "<Steve> Alex bought your 10 diamond for 1,000 coins.",
            "Steve: Listed #12: 64 diamond for 1,000 coins (15.62 each), 48h.",
            "Steve bought your diamonds for hello coins.",
            "Auction #x (3 emerald) sold to Steve for 400 coins.",
            "Bought 3 emerald from Steve for 400 coins.",
            "Auction #1 (3 emerald) sold to Steve for 400 coins. extra",
        ] {
            assert_eq!(auction_notice(line), None, "{line}");
        }
    }
    #[test]
    fn chat_flood_preserves_recent_auction_receipts_with_bounded_history() {
        let mut f = Feed::default();
        let p = Preferences {
            repeats: RepeatMode::Off,
            ..Preferences::default()
        };
        let line = "Steve bought your 10 diamond for 1,000 coins.";
        f.push_component(line, &serde_json::json!({"text":line}), 0, p);
        for i in 1..1000 {
            f.push_with(&format!("<Alex> message {i}"), i, p);
        }
        assert_eq!(f.entries.len(), MAX_ENTRIES);
        assert!(
            f.entries
                .iter()
                .any(|e| e.auction == Some(AuctionNotice::Sold))
        );
        f.push_with("<Alex> later", 180_001, p);
        assert!(!f.entries.iter().any(|e| e.auction.is_some()));
    }

    #[test]
    fn english_event_labels_are_not_cyrillic() {
        let cyrillic = |s: &str| s.chars().any(|c| matches!(c, 'А'..='я' | 'Ё' | 'ё'));
        let mut feed = Feed::default();
        feed.push("Steve joined for the first time: welcome!", 1);
        feed.push("Steve left the game", 20_000);
        feed.push("Steve joined the game", 40_000);
        for e in &feed.entries {
            assert!(!cyrillic(&event_summary(e, false, Language::English)));
            assert_eq!(
                e.display_body(false, Language::Russian),
                if e.joined == Some(false) { "−" } else { "+" }
            );
        }
        for line in [
            "Alex drowned",
            "Alex tried to swim in lava",
            "Alex fell from a high place",
            "Alex burned to death",
            "Alex blew up",
            "Alex died",
        ] {
            let mut f = Feed::default();
            f.push(line, 0);
            assert!(!cyrillic(&event_summary(
                &f.entries[0],
                false,
                Language::English
            )));
        }
    }
    #[test]
    fn compact_events_remain_one_line_and_preserve_the_original() {
        let mut feed = Feed::default();
        feed.push("Alex was slain by Steve using a sword", 0);
        let e = &feed.entries[0];
        let summary = event_summary(e, false, Language::Russian);
        assert_eq!(summary, "Alex ← Steve");
        let shown = single_line(&summary, 8.0, |s| s.chars().count() as f32);
        assert!(!shown.contains('\n'));
        assert!(shown.chars().count() <= 8);
        assert!(shown.ends_with('…'));
        assert_eq!(e.original, "was slain by Steve using a sword");
    }
    #[test]
    fn joins_are_deduplicated_but_leaves_and_rejoins_remain() {
        let mut feed = Feed::default();
        feed.push("Steve joined the game", 1);
        feed.push("Steve joined for the first time: welcome!", 2);
        assert_eq!(feed.entries.len(), 1);
        assert_eq!(feed.entries[0].original, "Впервые на сервере");
        assert_eq!(feed.entries[0].display_body(false, Language::English), "+");
        feed.push("Steve left the game", 3);
        feed.push("Steve joined the game", 4);
        assert_eq!(feed.entries.len(), 3);
    }
    #[test]
    fn death_and_chat_are_separate_and_chat_cannot_trigger_join_dedup() {
        assert_eq!(classify("Steve fell from a high place").0, Kind::Death);
        assert_eq!(classify("<Steve> Alex joined the game").0, Kind::Message);
        assert_eq!(classify("(Steve) hello").2, "hello");
    }
    #[test]
    fn chat_bodies_preserve_leading_colons() {
        for header in ["<Steve> ", "(Steve) ", "<Steve>: ", "(Steve): "] {
            for body in [":3", ":", "::", ": hello", ":: привет", "hello"] {
                let line = format!("{header}{body}");
                let mut feed = Feed::default();
                feed.push_player_component(
                    &line,
                    &serde_json::json!({"text": line}),
                    0,
                    Preferences::default(),
                )
                .unwrap();
                let entry = &feed.entries[0];
                assert_eq!(entry.kind, Kind::Message);
                assert_eq!(entry.name, "Steve");
                assert_eq!(entry.original, body, "line={line:?}");
                for language in [Language::English, Language::Russian] {
                    assert_eq!(entry.display_body(false, language), body);
                }
            }
        }
    }
    #[test]
    fn colon_emotes_do_not_merge_with_different_message_bodies() {
        let mut feed = Feed::default();
        let p = Preferences::default();
        let emote = feed.push_with("<Steve> :3", 0, p).unwrap();
        let digit = feed.push_with("<Steve> 3", 1, p).unwrap();
        assert_ne!(emote, digit);
        assert_eq!(feed.entries.len(), 2);
        assert_eq!(feed.push_with("<Steve> :3", 2, p), Some(emote));
    }
    #[test]
    fn unicode_wrap_and_delayed_translation_after_reset() {
        assert_eq!(
            wrap("Привет", 3.0, |s| s.chars().count() as f32).concat(),
            "Привет"
        );
        let mut feed = Feed::default();
        let old = feed.push("<Steve> hello", 0).unwrap();
        feed.clear();
        let new = feed.push("<Steve> new", 1).unwrap();
        feed.translate(old, "старое".into(), Language::Russian);
        assert!(feed.entries[0].translated.is_none());
        feed.translate(new, "новое".into(), Language::Russian);
        assert_eq!(feed.entries[0].body(true), "новое");
    }
    #[test]
    fn recent_spam_compacts_without_merging_authors_or_distinct_messages() {
        let mut f = Feed::default();
        let p = Preferences::default();
        let id = f.push_with("<Alice> привет", 0, p).unwrap();
        f.translate(id, "hello".into(), Language::Russian);
        f.toggle_original(id);
        f.push_with("<Bob> привет", 10, p);
        f.push_with("<Alice> другое", 20, p);
        assert_eq!(f.push_with("<Alice> привет", 30, p), Some(id));
        assert_eq!(f.entries.len(), 3);
        let entry = f.entries.back().unwrap();
        assert_eq!(entry.repetitions, 2);
        assert_eq!(entry.created_at, 0);
        assert!(entry.show_original);
        assert_eq!(entry.body(true), "привет");
        f.toggle_original(id);
        assert_eq!(f.entries.back().unwrap().body(true), "hello");
        f.push_with("<Alice> привет", 20000, p);
        assert_eq!(f.entries.len(), 4);
    }
    #[test]
    fn consecutive_off_and_ignored_timestamp_prefix() {
        let mut f = Feed::default();
        let p = Preferences {
            repeats: RepeatMode::Consecutive,
            ..Preferences::default()
        };
        f.push_with("<Alice> one", 0, p);
        f.push_with("<Bob> two", 1, p);
        f.push_with("<Alice> one", 2, p);
        assert_eq!(f.entries.len(), 3);
        f.push_with("<Alice> one", 3, p);
        assert_eq!(f.entries.len(), 3);
        f.push_with(
            "<Alice> one",
            4,
            Preferences {
                repeats: RepeatMode::Off,
                ..p
            },
        );
        assert_eq!(f.entries.len(), 4);
        f.clear();
        let p = Preferences {
            ignore_prefix: 11,
            ..Preferences::default()
        };
        f.push_with("[12:00:00] <Alice> one", 0, p);
        f.push_with("[12:00:01] <Alice> one", 1, p);
        assert_eq!(f.entries.len(), 1);
        assert_eq!(f.entries[0].repetitions, 2);
        f.push_with("[12:00:02] <Bob> one", 2, p);
        assert_eq!(f.entries.len(), 2);
    }
    #[test]
    fn changing_prefix_setting_reindexes_existing_history() {
        let mut f = Feed::default();
        f.push_with("[12:00:00] <Alice> hello", 0, Preferences::default());
        let p = Preferences {
            ignore_prefix: 11,
            ..Preferences::default()
        };
        f.reconfigure(p);
        f.push_with("[12:00:01] <Alice> hello", 1, p);
        assert_eq!(f.entries.len(), 1);
        assert_eq!(f.entries[0].repetitions, 2);
    }
    #[test]
    fn system_components_are_classified_independent_of_client_language() {
        let p = Preferences::default();
        let mut f = Feed::default();
        f.push_component(
            "Steve присоединился к игре",
            &serde_json::json!({"translate":"multiplayer.player.joined","with":[{"text":"Steve"}]}),
            0,
            p,
        );
        assert_eq!(f.entries[0].kind, Kind::Presence);
        assert_eq!(f.entries[0].display_body(false, Language::English), "+");
        f.push_with("Steve joined for the first time: welcome!", 1, p);
        assert_eq!(f.entries.len(), 1);
        f.push_component(
            "Steve покинул игру",
            &serde_json::json!({"translate":"multiplayer.player.left","with":["Steve"]}),
            2,
            p,
        );
        f.push_component("Steve was burned to a crisp whilst fighting Zombie",&serde_json::json!({"translate":"death.attack.onFire.player","with":["Steve","Zombie"]}),3,p);
        assert_eq!(f.entries[1].kind, Kind::Presence);
        assert_eq!(f.entries[1].display_body(false, Language::English), "−");
        assert_eq!(f.entries[2].kind, Kind::Death);
        assert_eq!(classify("Steve покинул игру").0, Kind::Presence);
        assert_eq!(classify("Steve был убит зомби").0, Kind::Death);
    }
    #[test]
    fn sale_receipts_with_fees_require_consistent_balances_and_system_origin() {
        let mut f = Feed::default();
        let line =
            "Azael_Nya bought your 1 enchanted book for 800 coins (24 coins fee, 776 coins net).";
        let component = serde_json::json!({"text": line});
        f.push_component(line, &component, 1, Preferences::default());
        assert_eq!(f.entries[0].auction, Some(AuctionNotice::Sold));
        assert_eq!(f.entries[0].channel, Channel::Trade);
        assert_eq!(
            auction_notice(
                "Auction #1 (3 emerald) sold to Steve for 400 coins (12 coins fee, 388 coins net)."
            ),
            Some(AuctionNotice::Sold)
        );
        let mut player = Feed::default();
        player.push_player_component(line, &component, 1, Preferences::default());
        assert_eq!(player.entries[0].auction, None);
        for fake in [
            "Alex bought your 1 book for 800 coins (24 coins fee, 775 coins net).",
            "Alex bought your 1 book for 800 coins (24 coins fee).",
            "Alex bought your 1 book for 800 coins (24 coins fee, 776 coins net). extra",
        ] {
            assert_eq!(auction_notice(fake), None);
        }
    }
    #[test]
    fn friends_view_includes_existing_important_chat_without_changing_other_tabs() {
        let mut feed = Feed::default();
        feed.push("<Alex> hello", 1);
        let entry = &feed.entries[0];
        let mut priority = super::super::claim_borders_chat_priority::Preferences::default();
        assert!(
            !Channel::Party.shows_with_friends(entry, priority.rule(&entry.name, false).is_some())
        );
        priority.set("aLeX", 0x77d9b0, false).unwrap();
        assert!(
            Channel::Party.shows_with_friends(entry, priority.rule(&entry.name, false).is_some())
        );
        assert!(Channel::All.shows(entry));
        assert_eq!(entry.channel, Channel::All);
        assert!(
            Channel::Party.shows_with_friends(entry, priority.rule(&entry.name, true).is_some())
        );
        feed.push("Steve joined the game", 2);
        assert!(!Channel::Party.shows_with_friends(&feed.entries[1], true));
    }
    #[test]
    fn presence_modes_keep_name_and_original_without_a_stray_symbol_line() {
        use super::super::claim_borders_chat_preferences::PresenceStyle;
        let mut f = Feed::default();
        f.push("Steve joined the game", 1);
        f.push("Steve left the game", 20000);
        assert_eq!(
            presence_summary(&f.entries[0], PresenceStyle::Icons, Language::Russian),
            "Steve"
        );
        assert_eq!(
            presence_summary(&f.entries[0], PresenceStyle::Text, Language::Russian),
            "Steve · Подключился"
        );
        assert_eq!(
            presence_summary(&f.entries[1], PresenceStyle::Text, Language::English),
            "Steve · Left the server"
        );
        assert_eq!(f.entries[0].original, "Подключился");
        assert_eq!(f.entries[1].original, "Отключился");
    }
    #[test]
    fn every_entry_mutation_moves_the_revision() {
        let p = Preferences::default();
        let mut feed = Feed::default();
        let mut seen = feed.revision;
        let mut moved = |feed: &Feed| {
            let changed = feed.revision != seen;
            seen = feed.revision;
            changed
        };
        let id = feed.push_with("<Alex> hello", 1, p).unwrap();
        assert!(moved(&feed));
        feed.translate(id, "привет".into(), Language::Russian);
        assert!(moved(&feed));
        assert!(feed.toggle_original(id));
        assert!(moved(&feed));
        feed.reconfigure(p);
        assert!(moved(&feed));
        // A joined line that only updates the previous presence entry in place.
        feed.push_with("Steve joined the game", 2, p);
        assert!(moved(&feed));
        feed.push_with("Steve joined for the first time: welcome!", 3, p);
        assert!(moved(&feed));
        // A repeat moves the old entry to the back.
        feed.push_with("<Alex> hello", 4, p);
        assert!(moved(&feed));
        let archive = feed.archive();
        let mut restored = Feed::default();
        restored.restore(&archive, p).unwrap();
        assert!(restored.revision != 0);
        feed.clear();
        assert!(moved(&feed));
        feed.touch();
        assert!(moved(&feed));
    }
    #[test]
    fn stopping_at_the_first_faded_card_finds_every_visible_card() {
        let p = Preferences::default();
        let mut feed = Feed::default();
        for (i, line) in ["<A> one", "<B> two", "<C> three"].into_iter().enumerate() {
            feed.push_with(line, i as u64, p);
        }
        let archive = feed.archive();
        let mut feed = Feed::default();
        feed.restore(&archive, p).unwrap();
        for (at, line) in [
            (1_000, "<D> four"),
            (4_000, "<E> five"),
            (9_000, "<D> four"),
            (12_000, "Steve joined the game"),
            (15_000, "<F> six"),
        ] {
            feed.push_with(line, at, p);
        }
        let entries: Vec<Entry> = feed.entries.iter().cloned().collect();
        assert!(entries.iter().any(|e| e.archived));
        for duration in [0, 1, 5, 10, 30] {
            for now in (0..=60_000).step_by(500) {
                let full: Vec<u64> = entries
                    .iter()
                    .rev()
                    .filter(|e| fade(e, now, false, duration) > 0.0)
                    .map(|e| e.id)
                    .collect();
                // The rule `paint_region` applies: newest first, stop at the first faded card.
                let cut: Vec<u64> = entries
                    .iter()
                    .rev()
                    .take_while(|e| fade(e, now, false, duration) > 0.0)
                    .map(|e| e.id)
                    .collect();
                assert_eq!(full, cut, "now {now}, duration {duration}");
            }
        }
        // Reading history shows everything, archived cards included.
        assert!(entries.iter().all(|e| fade(e, 99_999, true, 5) == 1.0));
    }
    /// The loop `wrap` used before its single-row shortcut, for comparison.
    fn wrap_reference(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
        let mut rows = Vec::new();
        let mut line = String::new();
        for c in text.chars().take(2048) {
            if c == '\n' {
                rows.push(std::mem::take(&mut line));
                continue;
            }
            line.push(c);
            if measure(&line) > width.max(12.0) && line.chars().count() > 1 {
                if let Some(boundary) = line.rfind(char::is_whitespace) {
                    let head = line[..boundary].trim_end();
                    if !head.is_empty() {
                        let remainder = line[boundary..].trim_start().to_owned();
                        rows.push(head.to_owned());
                        line = remainder;
                        continue;
                    }
                }
                line.pop();
                rows.push(std::mem::take(&mut line));
                line.push(c);
            }
        }
        if !line.is_empty() || rows.is_empty() {
            rows.push(line);
        }
        rows
    }
    #[test]
    fn wrapping_is_unchanged_for_every_script_width_and_measure() {
        // Glyph widths like the client's: per-script advances summed and rounded up; the last
        // measure is deliberately not monotone for reordered text.
        let ceil_sum = |s: &str| {
            s.chars()
                .map(|c| match c {
                    ' ' => 3.0,
                    c if c.is_ascii() => 5.5,
                    '\u{0400}'..='\u{04ff}' => 6.25,
                    _ => 9.0,
                })
                .sum::<f32>()
                .ceil()
        };
        let reversed_run = |s: &str| {
            if s.chars().any(|c| ('\u{0590}'..='\u{05ff}').contains(&c)) {
                (s.chars().count() as f32 * 4.0) % 37.0
            } else {
                s.chars().count() as f32 * 4.0
            }
        };
        let alphabet: Vec<char> = "ab cde  fgh Привет мир שלום ععع 日本語 \n\u{a0}—_"
            .chars()
            .collect();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for case in 0..600 {
            let len = (next() % 90) as usize + usize::from(case % 7 == 0) * 2500;
            let text: String = (0..len)
                .map(|_| alphabet[(next() % alphabet.len() as u64) as usize])
                .collect();
            for width in [0.0, 11.0, 30.0, 120.0, 300.0, 2_000.0] {
                assert_eq!(
                    wrap(&text, width, ceil_sum),
                    wrap_reference(&text, width, ceil_sum),
                    "{text:?} at {width}"
                );
                assert_eq!(
                    wrap(&text, width, reversed_run),
                    wrap_reference(&text, width, reversed_run),
                    "{text:?} at {width}"
                );
                assert_eq!(
                    wrap(&text, width, |s| s.chars().count() as f32),
                    wrap_reference(&text, width, |s| s.chars().count() as f32)
                );
            }
        }
    }
    #[test]
    fn negative_font_advances_do_not_hide_an_overflowing_prefix() {
        for spacing in ['\u{e000}', 'b'] {
            // A resource pack may override private-use OR ordinary ASCII glyph advances.
            let text = format!("xxx{spacing}");
            let measure = |s: &str| {
                s.chars()
                    .map(|c| if c == spacing { -20.0 } else { 10.0 })
                    .sum::<f32>()
            };
            assert_eq!(measure(&text), 10.0);
            assert_eq!(wrap(&text, 20.0, measure), ["xx", &format!("x{spacing}")]);
            for width in [0.0, 12.0, 20.0, 30.0, 40.0] {
                assert_eq!(
                    wrap(&text, width, measure),
                    wrap_reference(&text, width, measure)
                );
            }
        }
    }
    #[test]
    fn fitting_text_preserves_content_and_the_minimum_line_width() {
        let measure = |s: &str| s.chars().count() as f32;
        assert_eq!(
            wrap("Steve: hello world", 40.0, measure),
            ["Steve: hello world"]
        );
        assert_eq!(wrap("", 40.0, measure), [""]);
        // The 12 px minimum line width still applies.
        assert_eq!(wrap("a b", 0.0, |s| s.chars().count() as f32), ["a b"]);
    }
    #[test]
    fn snapshots_keep_every_entry_and_only_the_translation_for_the_target() {
        let p = Preferences::default();
        let mut feed = Feed::default();
        let first = feed.push_with("<Alex> hello", 1, p).unwrap();
        let second = feed.push_with("<Alex> привет", 2, p).unwrap();
        feed.push_with("Steve joined the game", 3, p);
        feed.translate(first, "привет".into(), Language::Russian);
        feed.translate(second, "hello".into(), Language::English);
        assert!(feed.toggle_original(second));
        let revision = feed.revision;
        let ru = feed.snapshot(Language::Russian);
        let en = feed.snapshot(Language::English);
        assert_eq!(feed.revision, revision, "reading never invalidates");
        assert_eq!(ru.len(), 3);
        assert_eq!(en.len(), 3);
        assert_eq!(ru[0].translated.as_deref(), Some("привет"));
        assert_eq!(
            ru[1].translated, None,
            "an English result is hidden under a Russian target"
        );
        assert_eq!(
            en[0].translated, None,
            "a Russian result is hidden under an English target"
        );
        assert_eq!(en[1].translated.as_deref(), Some("hello"));
        // The feed itself keeps both results, original text and toggles untouched.
        assert_eq!(feed.entries[0].translated.as_deref(), Some("привет"));
        assert!(feed.entries[1].show_original);
        assert_eq!(ru[1].original, "привет");
        let ids: Vec<_> = en.iter().map(|e| e.id).collect();
        assert_eq!(ids, feed.entries.iter().map(|e| e.id).collect::<Vec<_>>());
    }
    #[test]
    fn heads_of_authors_who_joined_or_left_while_cards_were_faded_are_kept() {
        let roster = |players: &[(&str, u128, &str)]| -> Vec<(String, (u128, String))> {
            players
                .iter()
                .map(|(n, u, s)| ((*n).to_owned(), (*u, (*s).to_owned())))
                .collect()
        };
        let mut feed = Feed::default();
        feed.push_with("<Alex> hi", 0, Preferences::default());
        let mut heads = std::collections::HashMap::new();
        // Every frame with history refreshes the roster, whether or not a card is painted.
        let frame = |heads: &mut _, now: u64, players: Vec<(String, (u128, String))>| {
            let painted = feed.entries.iter().any(|e| fade(e, now, false, 5) > 0.0);
            if !feed.entries.is_empty() {
                refresh_heads(heads, players);
            }
            painted
        };
        assert!(frame(&mut heads, 1_000, roster(&[("Alex", 1, "skin/a0")])));
        // Cards fade; Alex gets a new skin and Kim joins, then Alex leaves: nothing is painted.
        assert!(!frame(
            &mut heads,
            60_000,
            roster(&[("Alex", 1, "skins/a1"), ("Kim", 2, "skins/k")])
        ));
        assert!(!frame(&mut heads, 61_000, roster(&[("Kim", 2, "skins/k")])));
        // Opening history later: the heads are the latest ones seen, as before.
        assert_eq!(heads["Alex"], (1, "skins/a1".to_owned()));
        assert_eq!(heads["Kim"], (2, "skins/k".to_owned()));
        // Past 256 names the map restarts from the current roster.
        for i in 0..300u128 {
            heads.insert(format!("n{i}"), (i, String::new()));
        }
        refresh_heads(&mut heads, roster(&[("Kim", 2, "skins/k")]));
        assert_eq!(heads.len(), 1);
    }

    #[test]
    fn global_chat_off_hides_only_public_messages_of_strangers() {
        let off = Preferences {
            hide_global: true,
            ..Preferences::default()
        };
        let on = Preferences::default();
        for kind in [
            Kind::Message,
            Kind::Whisper(Whisper::Incoming),
            Kind::Whisper(Whisper::Outgoing),
            Kind::Presence,
            Kind::Death,
            Kind::System,
        ] {
            // With global chat on nothing is hidden.
            assert!(!hidden_by_global_off(on, kind, false), "{kind:?}");
            // A friend or an important player is always shown.
            assert!(!hidden_by_global_off(off, kind, true), "{kind:?}");
            // Off: only a stranger's public message goes.
            assert_eq!(
                hidden_by_global_off(off, kind, false),
                kind == Kind::Message,
                "{kind:?}"
            );
        }
        // A public line classifies as a message and a join as presence; whispers are classified
        // from their components, not from text.
        assert_eq!(classify("<Steve> hello").0, Kind::Message);
        assert_eq!(classify("Steve joined the game").0, Kind::Presence);
    }

    #[test]
    fn global_chat_off_acts_on_a_raw_line_whoever_delivered_it() {
        let off = Preferences {
            hide_global: true,
            ..Preferences::default()
        };
        let friends = |name: &str| name.eq_ignore_ascii_case("Alex");
        // A stranger's public line is hidden, a friend's is not, and the switch must be on.
        assert!(line_hidden_by_global_off(off, "<Steve> hello", friends));
        assert!(!line_hidden_by_global_off(off, "<Alex> hello", friends));
        assert!(!line_hidden_by_global_off(
            Preferences::default(),
            "<Steve> hello",
            friends
        ));
        // Joins and plain server lines are not public chat.
        assert!(!line_hidden_by_global_off(
            off,
            "Steve joined the game",
            friends
        ));
        assert!(!line_hidden_by_global_off(
            off,
            "Server restarts in 5 minutes",
            friends
        ));
    }
}
