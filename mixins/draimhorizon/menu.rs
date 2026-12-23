use super::claim_borders_chat_preferences::Preferences;
use super::claim_borders_chat_priority as priority;
pub use claim_borders_relay_client::translation::Language;
use claim_borders_relay_client::translation::{DEEPL_KEY_LIMIT, valid_deepl_key};

macro_rules! localized {
    ($language:expr, $russian:literal, $english:literal $(, $arg:expr)* $(,)?) => {
        match $language {
            Language::Russian => format!($russian $(, $arg)*),
            Language::English => format!($english $(, $arg)*),
        }
    };
}
use super::claim_borders_experimental as experimental;
use super::claim_borders_map as map;
// Pure management screen state. Only explicit local button presses produce actions.
#[derive(Clone, Debug)]
pub struct WaypointRow {
    pub id: u64,
    pub name: String,
    pub detail: String,
    pub color: u32,
}
#[derive(Clone, Debug, Default)]
pub struct PartyRow {
    pub uuid: u128,
    pub friend: bool,
    pub online: bool,
    pub server_online: bool,
    pub blocked: bool,
    pub local_only: bool,
    pub outgoing: bool,
    pub skin: String,
    pub code: String,
    pub name: String,
    pub detail: String,
    pub pending: bool,
}
/// The colour dialog for an Important player: an HSV square, a hue bar and the
/// 0xRRGGBB value that the page's colour field shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picker {
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
    /// The part the mouse is dragging, so a held button keeps colouring as the cursor moves.
    pub drag: Option<PickerDrag>,
    /// The colour to restore when the dialog is cancelled.
    pub original: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickerDrag {
    Square,
    Hue,
}
impl Picker {
    pub fn new(color: u32) -> Self {
        let (hue, sat, val) = priority::rgb_hsv(color);
        Self {
            hue,
            sat,
            val,
            drag: None,
            original: color & 0xffffff,
        }
    }
    pub fn color(&self) -> u32 {
        priority::hsv(self.hue, self.sat, self.val)
    }
    /// Saturation and value from a point in the square: left grey, right saturated,
    /// top bright, bottom black.
    pub fn square_at(&mut self, rect: [f32; 4], cursor: [f32; 2]) {
        if rect[2] <= 0.0 || rect[3] <= 0.0 {
            return;
        }
        self.sat = ((cursor[0] - rect[0]) / rect[2]).clamp(0.0, 1.0);
        self.val = 1.0 - ((cursor[1] - rect[1]) / rect[3]).clamp(0.0, 1.0);
    }
    /// The hue from a point on the bar, in degrees.
    pub fn hue_at(&mut self, rect: [f32; 4], cursor: [f32; 2]) {
        if rect[2] <= 0.0 {
            return;
        }
        self.hue = ((cursor[0] - rect[0]) / rect[2]).clamp(0.0, 1.0) * 360.0;
    }
    pub fn set(&mut self, color: u32) {
        let (hue, sat, val) = priority::rgb_hsv(color);
        self.hue = hue;
        self.sat = sat;
        self.val = val;
    }
}
/// Where the colour dialog puts its parts; the page's layout and its drawing share it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickerLayout {
    pub panel: [f32; 4],
    pub square: [f32; 4],
    pub hue: [f32; 4],
    pub preview: [f32; 4],
    pub readout: [f32; 4],
    /// The row the presets sit on, and the side of one preset.
    pub presets: [f32; 4],
    pub swatch: f32,
}
pub fn picker_layout(width: f32, height: f32) -> PickerLayout {
    let w = (width - 32.0).clamp(240.0, 420.0);
    let s = ((w - 36.0) * 0.55).min(140.0);
    let h = s + 116.0;
    let x = (width - w) * 0.5;
    let y = ((height - h) * 0.5).max(8.0);
    let swatch = ((w - 24.0 - 3.0 * 7.0) / 8.0).clamp(14.0, 22.0);
    PickerLayout {
        panel: [x, y, w, h],
        square: [x + 12.0, y + 26.0, s, s],
        hue: [x + 12.0, y + 26.0 + s + 8.0, s, 12.0],
        preview: [x + 20.0 + s, y + 44.0, 32.0, 32.0],
        readout: [x + 20.0 + s, y + 26.0, w - 32.0 - s, 14.0],
        presets: [x + 12.0, y + 26.0 + s + 28.0, w - 24.0, 22.0],
        swatch,
    }
}
/// Include manual chat priorities even when the player does not use the relay.
pub fn append_important_rows(
    rows: &mut Vec<PartyRow>,
    prefs: &priority::Preferences,
    online: &[(u128, String)],
    language: Language,
) {
    for name in prefs.rules.keys() {
        if rows.iter().any(|row| row.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        let live = online.iter().find(|(_, n)| n.eq_ignore_ascii_case(name));
        rows.push(PartyRow {
            uuid: live.map_or(0, |(id, _)| *id),
            name: live.map_or_else(|| name.clone(), |(_, n)| n.clone()),
            detail: if live.is_some() {
                language.text("Отметка чата · онлайн", "Chat priority · online")
            } else {
                language.text("Отметка чата · не в сети", "Chat priority · offline")
            }
            .into(),
            online: live.is_some(),
            server_online: live.is_some(),
            blocked: true,
            local_only: true,
            ..PartyRow::default()
        });
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct ClaimsSettings {
    pub enabled: bool,
    pub own_visible: bool,
    pub friends_visible: bool,
    pub through_walls: bool,
    pub height: f32,
    pub distance: f32,
    pub own_color: u32,
    pub friend_color: u32,
    pub opacity: f32,
    pub line_width: f32,
}
impl Default for ClaimsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            own_visible: true,
            friends_visible: true,
            through_walls: true,
            height: 32.0,
            distance: 160.0,
            own_color: 0x55ff88,
            friend_color: 0x55bbff,
            opacity: 0.45,
            line_width: 2.0,
        }
    }
}
#[derive(Clone, Debug)]
pub struct ClaimRow {
    pub dimension: String,
    pub x: i32,
    pub z: i32,
    pub label: String,
    pub owner: String,
    pub foreign: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ClaimsSection {
    /// The claims list opens first; the map preferences follow it.
    #[default]
    List,
    Map,
    Borders,
    Colours,
    Storage,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MapOption {
    Size,
    Zoom,
    Fill,
    Outline,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BorderOption {
    Distance,
    Height,
    Opacity,
    Width,
}
#[derive(Clone, Debug, Default)]
pub struct ViewModel {
    pub on_horizon_smp: bool,
    pub map_art: super::claim_borders_map_art::View,
    /// The contents of a shulker box in its tooltip (on by default).
    pub shulker_peek: bool,
    /// Hide the server's reply to a typed `/claim info` (off by default).
    pub hide_claim_info: bool,
    /// Eating on its own (on by default).
    pub auto_eat: bool,
    /// Auto Eat may overfill the bar while below maximum health (off by default).
    pub auto_eat_to_heal: bool,
    /// Auto Tools switches only while a pickaxe, axe or shovel is held (off by default).
    pub auto_tools_only_holding: bool,
    /// Auto Tools may also take a tool from the main inventory (off by default).
    pub auto_tools_from_inventory: bool,
    /// Every block of the game that can be mined, for the Mining section's picker.
    pub blocks: std::sync::Arc<Vec<String>>,
    /// Explicit item ids allowed for Auto Eat; empty means nothing may be eaten.
    pub auto_eat_foods: Vec<String>,
    /// Safe foods from the live item registry: id, display name, hunger restored.
    pub auto_eat_options: Vec<(String, String, u32)>,
    /// Who may pat this player, and whether a pat shows a notification.
    pub pat_policy: super::claim_borders_patting::Policy,
    pub pat_notify: bool,
    pub protect_glow_berries: bool,
    pub show_invisible_entities: bool,
    /// The helpers of the Helpers tab, by `Helper::index` (all off by default).
    pub helpers: [bool; 4],
    /// The auto-clicker presses the right button (the left one when false).
    pub click_right: bool,
    /// The auto-clicker's pace: an index into `autoclick::RATES`.
    pub click_rate: u8,
    /// The schematic previews placed in this world: (index, label, shown, selected).
    pub schematic_places: Vec<(usize, String, bool, bool)>,
    /// Friends' shared previews of this world: label (file, friend, place) and shown here.
    pub schematic_friend_places: Vec<(String, bool)>,
    /// This player's choice of preview layers to draw, and the chosen layer.
    pub schematic_layers: (super::claim_borders_schematic_places::LayerMode, i32),
    /// The verifier of the selected preview: `None` off; on, the name of the type it draws.
    pub schematic_verify: Option<String>,
    /// The area selection's size and regions, or what the save is doing.
    pub schematic_selection: String,
    pub schematic_files: Vec<String>,
    pub auto_reconnect: bool,
    pub experiments_accepted: bool,
    pub language: Language,
    pub waypoints: Vec<WaypointRow>,
    pub party: Vec<PartyRow>,
    pub relay: String,
    pub relay_connected: bool,
    pub relay_auto: bool,
    pub auto_trust: bool,
    pub claims: ClaimsSettings,
    pub status: String,
    pub chat_modern: bool,
    pub chat_translate: bool,
    pub chat_outgoing: bool,
    pub deepl_configured: bool,
    pub priority: priority::Preferences,
    pub experimental: experimental::Preferences,
    pub experimental_status: String,
    pub chat_preferences: Preferences,
    pub map_preferences: map::Preferences,
    pub claim_rows: Vec<ClaimRow>,
    pub economy_preferences: super::claim_borders_economy::Preferences,
}
/// Requests are plain server commands; neither action accepts a request or a trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerRequest {
    Teleport,
    Trade,
}
impl PlayerRequest {
    pub fn command(self, name: &str, language: Language) -> Result<String, String> {
        if name.is_empty()
            || name.len() > 16
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(language
                .text("Недопустимый ник игрока", "Invalid player name")
                .into());
        }
        match self {
            Self::Teleport => Ok(format!("/tpa {name}")),
            Self::Trade
                if ["accept", "deny", "cancel", "money"]
                    .iter()
                    .any(|verb| name.eq_ignore_ascii_case(verb)) =>
            {
                Err(language
                    .text(
                        "Ник совпадает с подкомандой /trade; быстрый запрос недоступен",
                        "The name matches a /trade subcommand; quick request is unavailable",
                    )
                    .into())
            }
            Self::Trade => Ok(format!("/trade {name}")),
        }
    }
    /// Resolve the same player again immediately before sending, using the current server roster.
    pub fn resolve(
        self,
        uuid: u128,
        name: &str,
        own: u128,
        online: &[(u128, String)],
        language: Language,
    ) -> Result<String, String> {
        if uuid == own {
            return Err(language
                .text(
                    "Нельзя отправить запрос самому себе",
                    "You cannot send a request to yourself",
                )
                .into());
        }
        let (_, current) = online
            .iter()
            .find(|(id, current)| *id == uuid && current.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                language
                    .text(
                        "Игрок уже вышел с сервера или сменил ник",
                        "The player left the server or changed their name",
                    )
                    .to_owned()
            })?;
        self.command(current, language)
    }
}
/// What a button of the area selection does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionEdit {
    /// The first corner of the current region: the block aimed at, or the one stood on.
    Corner1,
    Corner2,
    /// A region of its own beside the others.
    NewBox,
    /// Read the area and write it as a schematic file.
    Save,
    Clear,
}
/// What a schematic editor button does to the selected preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchematicEdit {
    /// Move it by blocks along the world axes.
    Move([i32; 3]),
    /// Turn it a quarter clockwise.
    Rotate,
    /// Mirror it: across Z, across X, as it was.
    Mirror,
    /// Bring its origin to where the player stands.
    Here,
    /// Show or hide it.
    Toggle,
    /// Forget it.
    Remove,
    /// Turn the camera to it.
    Look,
}
#[derive(Clone, PartialEq)]
pub enum Action {
    SetAutoEat(bool),
    SetAutoEatToHeal(bool),
    SetAutoToolsOnlyHolding(bool),
    SetAutoToolsFromInventory(bool),
    SetAutoEatFood(String, bool),
    SetPatPolicy(super::claim_borders_patting::Policy),
    SetPatNotify(bool),
    SetProtectGlowBerries(bool),
    SetShowInvisibleEntities(bool),
    SetHelper(Helper, bool),
    /// The auto-clicker's button: true for the right one.
    SetAutoClickButton(bool),
    /// The auto-clicker's pace, an index into `autoclick::RATES`.
    SetAutoClickRate(u8),
    SetShulkerPeek(bool),
    SetHideClaimInfo(bool),
    /// The block under the crosshair goes into the "own block" mining target, or out of it.
    /// The schematic editor acting on the selected preview.
    SchematicEdit(SchematicEdit),
    /// Places `file` as a preview at `origin` (where the player stands when none), turned.
    SchematicPreview {
        file: String,
        origin: Option<[i32; 3]>,
        rotation: u8,
    },
    /// Selects a placed schematic preview (the one Start builds and the keys move).
    SchematicPlace(usize),
    /// Shows or hides a placed schematic preview.
    SchematicPlaceShow(usize),
    /// Forgets a placed schematic preview.
    SchematicPlaceRemove(usize),
    /// Shows or hides a friend's shared preview on this screen.
    SchematicFriendShow(usize),
    MapArtGenerate(Box<super::claim_borders_map_art::Request>),
    MapArtPlace(Box<super::claim_borders_map_art::Request>),
    MapArtFolder,
    MapArtMaterials,
    RefreshSchematics,
    SchematicInfo(bool),
    /// The verifier: on or off, the next type to draw, the report to the clipboard.
    SchematicVerify,
    SchematicVerifyKind,
    SchematicVerifyReport,
    /// The area selection: corners, a region, save, clear.
    SchematicSelection(SelectionEdit),
    /// Keeps this player's choice of preview layers (mode and layer).
    SchematicLayers(super::claim_borders_schematic_places::LayerMode, i32),
    /// Create and open the schematic folder in the system file manager, then list it.
    OpenSchematicFolder,
    ToggleReconnect,
    AcceptExperiments,
    SetDeepLKey(Option<String>),
    SetLanguage(Language),
    AddWaypoint {
        name: String,
        color: u32,
    },
    RenameWaypoint {
        id: u64,
        name: String,
    },
    RecolorWaypoint {
        id: u64,
        color: u32,
    },
    DeleteWaypoint {
        id: u64,
    },
    Invite {
        code: String,
    },
    Decline {
        uuid: u128,
    },
    Accept {
        code: String,
    },
    RemoveFriend {
        name: String,
    },
    PlayerRequest {
        kind: PlayerRequest,
        uuid: u128,
        name: String,
    },
    RefreshClaims,
    OpenEconomy,
    EconomySetting(&'static str, i64),
    Appearance,
    ToggleAutoTrust,
    RelayOff,
    RelayConnect,
    ToggleAutoRelay,
    CopyText(String),
    OpenMap,
    TeamDraft(&'static str),
    FocusClaim {
        dimension: String,
        x: i32,
        z: i32,
    },
    SetMap(map::Preferences),
    ToggleChat,
    ToggleOutgoing,
    ClearClaimCache,
    ToggleTranslation,
    SetChat(Preferences),
    SetPriority(priority::Preferences),
    SetExperimental(experimental::Preferences),
    PasteFromClipboard,
    SetClaims(ClaimsSettings),
    Close,
}
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SchematicPlace(i) => f.debug_tuple("SchematicPlace").field(i).finish(),
            Self::SchematicEdit(e) => f.debug_tuple("SchematicEdit").field(e).finish(),
            Self::SchematicPreview { file, .. } => {
                f.debug_tuple("SchematicPreview").field(file).finish()
            }
            Self::SchematicPlaceShow(i) => f.debug_tuple("SchematicPlaceShow").field(i).finish(),
            Self::SchematicPlaceRemove(i) => {
                f.debug_tuple("SchematicPlaceRemove").field(i).finish()
            }
            Self::SchematicFriendShow(i) => f.debug_tuple("SchematicFriendShow").field(i).finish(),

            Self::SetAutoEat(on) => f.debug_tuple("SetAutoEat").field(on).finish(),
            Self::SetAutoToolsFromInventory(on) => f
                .debug_tuple("SetAutoToolsFromInventory")
                .field(on)
                .finish(),
            Self::SetAutoEatToHeal(on) => f.debug_tuple("SetAutoEatToHeal").field(on).finish(),
            Self::SetAutoToolsOnlyHolding(on) => {
                f.debug_tuple("SetAutoToolsOnlyHolding").field(on).finish()
            }

            Self::SetAutoEatFood(item, on) => f
                .debug_tuple("SetAutoEatFood")
                .field(item)
                .field(on)
                .finish(),
            Self::SetPatPolicy(p) => f.debug_tuple("SetPatPolicy").field(p).finish(),
            Self::SetPatNotify(on) => f.debug_tuple("SetPatNotify").field(on).finish(),
            Self::SetProtectGlowBerries(on) => {
                f.debug_tuple("SetProtectGlowBerries").field(on).finish()
            }
            Self::SetShowInvisibleEntities(on) => {
                f.debug_tuple("SetShowInvisibleEntities").field(on).finish()
            }
            Self::SetAutoClickButton(right) => {
                f.debug_tuple("SetAutoClickButton").field(right).finish()
            }
            Self::SetAutoClickRate(rate) => f.debug_tuple("SetAutoClickRate").field(rate).finish(),
            Self::SetHelper(helper, on) => {
                f.debug_tuple("SetHelper").field(helper).field(on).finish()
            }
            Self::SetShulkerPeek(on) => f.debug_tuple("SetShulkerPeek").field(on).finish(),
            Self::SetHideClaimInfo(on) => f.debug_tuple("SetHideClaimInfo").field(on).finish(),
            Self::OpenSchematicFolder => f.write_str("OpenSchematicFolder"),
            Self::MapArtGenerate(_) => f.write_str("MapArtGenerate"),
            Self::MapArtPlace(_) => f.write_str("MapArtPlace"),
            Self::MapArtFolder => f.write_str("MapArtFolder"),
            Self::MapArtMaterials => f.write_str("MapArtMaterials"),
            Self::RefreshSchematics => f.write_str("RefreshSchematics"),
            Self::SchematicInfo(folder) => f.debug_tuple("SchematicInfo").field(folder).finish(),
            Self::SchematicVerify => f.write_str("SchematicVerify"),
            Self::SchematicVerifyKind => f.write_str("SchematicVerifyKind"),
            Self::SchematicVerifyReport => f.write_str("SchematicVerifyReport"),
            Self::SchematicSelection(e) => f.debug_tuple("SchematicSelection").field(e).finish(),
            Self::SchematicLayers(mode, layer) => f
                .debug_tuple("SchematicLayers")
                .field(mode)
                .field(layer)
                .finish(),

            Self::SetDeepLKey(_) => f.write_str("SetDeepLKey([redacted])"),
            Self::SetLanguage(language) => f.debug_tuple("SetLanguage").field(language).finish(),
            Self::PlayerRequest { kind, uuid, name } => f
                .debug_struct("PlayerRequest")
                .field("kind", kind)
                .field("uuid", uuid)
                .field("name", name)
                .finish(),
            Self::Decline { uuid } => f.debug_tuple("Decline").field(uuid).finish(),
            Self::ToggleAutoRelay => f.write_str("ToggleAutoRelay"),
            Self::OpenMap => f.write_str("OpenMap"),
            Self::TeamDraft(_) => f.write_str("TeamDraft"),
            Self::FocusClaim { dimension, x, z } => f
                .debug_tuple("FocusClaim")
                .field(dimension)
                .field(x)
                .field(z)
                .finish(),
            Self::SetMap(p) => f.debug_tuple("SetMap").field(p).finish(),
            Self::ToggleReconnect => f.write_str("ToggleReconnect"),
            Self::AcceptExperiments => f.write_str("AcceptExperiments"),
            Self::SetExperimental(p) => f.debug_tuple("SetExperimental").field(p).finish(),
            Self::SetPriority(p) => f.debug_tuple("SetPriority").field(p).finish(),
            Self::SetChat(p) => f.debug_tuple("SetChat").field(p).finish(),
            Self::ClearClaimCache => f.write_str("ClearClaimCache"),
            Self::ToggleOutgoing => f.write_str("ToggleOutgoing"),
            Self::ToggleChat => f.write_str("ToggleChat"),
            Self::ToggleTranslation => f.write_str("ToggleTranslation"),
            Self::CopyText(_) => f.write_str("CopyText"),
            Self::AddWaypoint { name, color } => f
                .debug_struct("AddWaypoint")
                .field("name", name)
                .field("color", color)
                .finish(),
            Self::RenameWaypoint { id, name } => f
                .debug_struct("RenameWaypoint")
                .field("id", id)
                .field("name", name)
                .finish(),
            Self::RecolorWaypoint { id, color } => f
                .debug_struct("RecolorWaypoint")
                .field("id", id)
                .field("color", color)
                .finish(),
            Self::DeleteWaypoint { id } => {
                f.debug_struct("DeleteWaypoint").field("id", id).finish()
            }
            Self::Invite { code } => f.debug_struct("Invite").field("code", code).finish(),
            Self::Accept { code } => f.debug_struct("Accept").field("code", code).finish(),
            Self::RemoveFriend { name } => {
                f.debug_struct("RemoveFriend").field("name", name).finish()
            }
            Self::SetClaims(settings) => f.debug_tuple("SetClaims").field(settings).finish(),
            Self::EconomySetting(key, dir) => f
                .debug_tuple("EconomySetting")
                .field(key)
                .field(dir)
                .finish(),
            Self::Appearance => f.write_str("Appearance"),
            Self::OpenEconomy => f.write_str("OpenEconomy"),
            Self::ToggleAutoTrust => f.write_str("ToggleAutoTrust"),
            Self::RefreshClaims => f.write_str("RefreshClaims"),
            Self::RelayOff => f.write_str("RelayOff"),
            Self::RelayConnect => f.write_str("RelayConnect"),
            Self::PasteFromClipboard => f.write_str("PasteFromClipboard"),
            Self::Close => f.write_str("Close"),
        }
    }
}
/// One row of a Helpers category: a switch with its hint, or the auto-clicker's pair of choices.
#[derive(Clone, Debug)]
enum HelperRow {
    Toggle {
        label: String,
        control: Control,
        on: bool,
        hint: String,
        /// `Some(active)` for a choice that depends on the switch above it.
        parent: Option<bool>,
    },
    Click,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tab {
    Waypoints,
    Party,
    Teams,
    Claims,
    Chat,
    Helpers,
    Experimental,
    /// Manual schematic previews and their editing tools.
    Schematics,
    Trading,
    Settings,
}
impl Tab {
    pub fn label(self, language: Language) -> &'static str {
        match self {
            Self::Waypoints => language.text("Метки", "Waypoints"),
            Self::Party => language.text("Друзья", "Friends"),
            Self::Teams => language.text("Команды SMP", "SMP Teams"),
            Self::Claims => language.text("Карта и приваты", "Map and claims"),
            Self::Chat => language.text("Чат", "Chat"),
            Self::Helpers => language.text("Помощники", "QOL"),
            Self::Experimental => language.text("Эксперименты", "Experiments"),

            Self::Schematics => language.text("Схемы", "Schematics"),
            Self::Trading => language.text("Торговля", "Trading"),
            Self::Settings => language.text("Настройки", "Settings"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    MapArtImage,
    MapArtCustom,
    MapArtFloor,
    MapArtBackground,
    SchematicOrigin,
    Name,
    Color,
    PeerCode,
    DeepLKey,
    OwnClaimColor,
    FriendClaimColor,
    PriorityName,
    PriorityColor,
    ClaimOwner,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PartyFilter {
    Friends,
    #[default]
    Users,
    Invitations,
    Important,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ChatSection {
    #[default]
    Appearance,
    Notifications,
    Spam,
    DeepL,
    Priority,
}
/// Height reserved above the claims list for the Map and claims section selector.
const CLAIMS_SELECTOR: f32 = 24.0;
/// Key names as Horizon emits them to screens (`keybinds::key_name`): dotted, not underscored.
pub const PAGE_UP_KEY: &str = "key.keyboard.page.up";
pub const PAGE_DOWN_KEY: &str = "key.keyboard.page.down";
/// Width of the tab rail on the left of the J menu; the layout and the drawing share it.
pub const RAIL_WIDTH: f32 = 128.0;
/// A labelled rail must leave enough room for the editors, not just fit beside them.
pub const RAIL_BREAKPOINT: f32 = 520.0;
/// Eight destinations above Settings keep every rail target at least 18 high (the readable
/// minimum the other controls keep); shorter panels use the compact two-column menu instead.
pub const RAIL_MIN_HEIGHT: f32 = 302.0;
pub fn rail_width(panel_width: f32, panel_height: f32) -> f32 {
    if panel_width >= RAIL_BREAKPOINT && panel_height >= RAIL_MIN_HEIGHT {
        RAIL_WIDTH
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ExperimentalSection {
    #[default]
    Ores,
}
/// The task groups of the Helpers tab, in the order they are offered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HelperCategory {
    /// Staying alive: eating, the allowed foods, healing and the totem.
    #[default]
    Survival,
    /// Keeping the hands equipped: hotbar refill and tool choice.
    Gear,
    /// Repeated mouse clicks during manual play.
    AutoClick,
}
impl HelperCategory {
    pub const ALL: [HelperCategory; 3] = [Self::Survival, Self::Gear, Self::AutoClick];
    pub fn label(self, language: Language) -> &'static str {
        match self {
            Self::Survival => language.text("Выживание", "Survival"),
            Self::Gear => language.text("Снаряжение", "Gear"),
            Self::AutoClick => language.text("Авто-клик", "Auto Click"),
        }
    }
    pub fn next(self, forward: bool) -> Self {
        let at = Self::ALL.iter().position(|c| *c == self).unwrap_or(0);
        Self::ALL[(at + if forward { 1 } else { Self::ALL.len() - 1 }) % Self::ALL.len()]
    }
}
/// A helper that works while the player plays by hand (eating is separate: `Control::AutoEat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Helper {
    /// A totem from the inventory goes to the off hand when it is empty.
    Totem,
    /// A used-up stack in the hotbar is replaced from the inventory in the same slot.
    Fill,
    /// The right tool is taken for the block being broken.
    Tools,
    /// A mouse button is pressed again and again at a chosen pace.
    AutoClick,
}
impl Helper {
    pub const ALL: [Helper; 4] = [
        Helper::Totem,
        Helper::Fill,
        Helper::Tools,
        Helper::AutoClick,
    ];
    pub fn index(self) -> usize {
        match self {
            Self::Totem => 0,
            Self::Fill => 1,
            Self::Tools => 2,
            Self::AutoClick => 3,
        }
    }
    /// The settings key the choice is kept under.
    pub fn key(self) -> &'static str {
        match self {
            Self::Totem => "auto_totem",
            Self::Fill => "auto_fill",
            Self::Tools => "auto_tools",
            Self::AutoClick => "auto_click",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChatOption {
    Width,
    Height,
    Scale,
    OffsetX,
    OffsetY,
    Duration,
    Opacity,
    EventWidth,
    RepeatWindow,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    TeamDraft(&'static str),
    NavigationMenu,
    /// Absolute page for an editor that would otherwise shrink its controls to fit.
    SettingsContentPage(usize),
    /// Switches eating on its own.
    AutoEat,
    /// Switches eating to recover health even when the food overfills the bar.
    AutoEatToHeal,
    /// Switches the held-tool trigger of Auto Tools.
    AutoToolsOnlyHolding,
    /// Switches the inventory sourcing of Auto Tools.
    AutoToolsFromInventory,
    AutoEatFoods,
    AutoEatFood(usize),
    AutoEatFoodPage(usize),
    /// Switches one of the helpers of the Helpers tab.
    Helper(Helper),
    /// Cycles the auto-clicker's button: left or right.
    AutoClickButton,
    /// Cycles the auto-clicker's pace.
    AutoClickRate,
    /// Switches the contents preview in shulker box tooltips.
    ToggleShulkerPeek,
    /// Hides the reply to a typed `/claim info` (Map and claims → Storage).
    HideClaimInfo,
    /// Cycles who may pat this player.
    PatPolicy,
    /// Switches the notification of a received pat.
    PatNotify,
    ProtectGlowBerries,
    ShowInvisibleEntities,
    MapArtOpen,
    MapArtPage(u8),
    MapArtAdjust(u8),
    MapArtGenerate,
    MapArtPlace,
    MapArtFolder,
    MapArtMaterials,
    MapArtImage,
    SchematicRefresh,
    SchematicRotation,
    SchematicMaterials,
    SchematicVerify,
    SchematicVerifyKind,
    SchematicVerifyReport,
    SchematicSelect(SelectionEdit),
    SchematicFolder,
    /// The schematic editor's buttons (on the selected preview).
    SchematicEdit(SchematicEdit),
    /// Places the chosen file as a preview (at XYZ, or where the player stands).
    SchematicPreviewHere,
    /// Which layers of the previews are drawn (all, one, up to one), and the layer ±1.
    SchematicLayerMode,
    SchematicLayer(i8),
    /// Pages through the previews of this world (own and friends').
    SchematicPlacePage(i8),
    /// A placed schematic preview: select it, show or hide it, forget it.
    SchematicPlace(usize),
    SchematicPlaceShow(usize),
    SchematicPlaceRemove(usize),
    SchematicFriendShow(usize),
    SchematicChoice(usize),
    ExperimentalTab(ExperimentalSection),
    HelperCategory(HelperCategory),
    HelperPage(usize),
    ToggleReconnect,
    SettingsTab(u8),
    TradingGroup(u8),
    ConfirmExperiments,
    DeclineExperiments,
    SaveDeepLKey,
    RemoveDeepLKey,
    Language,
    SettingsSection(i8),
    SettingsPage(i8),
    EconomySetting(&'static str, i64),
    EconomyChoice(&'static str),
    Appearance,
    ClaimFilter,
    PartyAccept(usize),
    PartyDecline(usize),
    PlayerRequest(PlayerRequest),
    PriorityNext,
    PriorityRow(usize),
    /// One colour of the Important player picker; the value is the swatch's `0xRRGGBB`.
    PrioritySwatch(u32),
    /// Opens the colour dialog for the colour in the field.
    PriorityPicker,
    PriorityPickerSquare,
    PriorityPickerHue,
    PriorityPickerPreset(u32),
    PriorityPickerOk,
    PriorityPickerCancel,
    PrioritySave,
    PriorityRemove,
    PriorityPin,
    PriorityFriends,
    PriorityTray,
    PriorityTime(i8),
    PriorityRows(i8),
    Economy,
    ToggleAutoTrust,
    PartyFilter(PartyFilter),
    ToggleAutoRelay,
    ClaimsSection(ClaimsSection),
    OpenMap,
    ClaimRow(usize),
    ClaimsPrevious,
    ClaimsNext,
    MapToggle,
    MapCorner,
    MapLayer,
    MapMarks,
    MapRemember,
    MapShading,
    MapMobs,
    MapProfile,
    ClearClaimCache,
    MapGrid,
    MapCoordinates,
    MapOwn,
    MapFriends,
    MapLabels,
    MapSort,
    MapDimensions,
    MapReset,
    BorderGrid,
    MapAdjust(MapOption, i8),
    BorderAdjust(BorderOption, i8),
    ApplyClaimColours,
    BorderReset,
    ChatSection(ChatSection),
    ExperimentalAllowed,
    ExperimentalSource,
    ExperimentalRange(u8),
    ExperimentalOreToggle(u8),
    ChatAdjust(ChatOption, i8),
    ChatPlacement,
    ChatCompactMessages,
    ChatStyle,
    ChatPresence,
    ChatPresenceStyle,
    ChatDeaths,
    /// Global chat off: only friends and important players' public messages are shown.
    ChatGlobal,
    /// Opens the colour dialog for the team chat colour.
    ChatTeamColor,
    /// Original text first, translation while Alt is held.
    ChatOriginalFirst,
    ChatRepeats,
    ChatPrefix,
    ChatReset,
    ChatModern,
    ChatTranslate,
    ChatOutgoing,
    Tab(Tab),
    Close,
    Row(usize),
    Previous,
    Next,
    Field(Field),
    Add,
    Rename,
    Color,
    Delete,
    Invite,
    Decline,
    Accept,
    Remove,
    Refresh,
    RelayOff,
    RelaySetup,
    RelayConnect,
    RelayBack,
    BordersEnabled,
    OwnVisible,
    FriendsVisible,
    ThroughWalls,
}
#[derive(Clone, Debug)]
pub struct Widget {
    pub rect: [f32; 4],
    pub text: String,
    pub control: Option<Control>,
    pub selected: bool,
    pub muted: bool,
    /// A non-editable numeric readout, visually distinct from action buttons and text inputs.
    pub readout: bool,
    /// A labelled row background behind a stepper's readout and buttons.
    pub row: bool,
}
#[derive(Clone)]
pub struct Menu {
    pub schematic_file: Option<String>,
    pub schematic_origin: String,
    pub schematic_rotation: u8,
    pub map_art_open: bool,
    pub map_art_page: u8,
    pub map_art: super::claim_borders_map_art::Request,
    /// The schematic file list is open under the file button.
    /// The page of the schematics folder shown on the tab.
    pub schematic_catalog_page: usize,
    pub schematic_place_page: usize,
    pub experiments_prompt: bool,
    pub experimental_section: ExperimentalSection,
    pub helper_category: HelperCategory,
    pub helper_page: usize,
    /// The tab to show once the experiments warning is confirmed.
    pub experiments_return: Tab,
    pub auto_eat_food_picker: bool,
    pub auto_eat_food_page: usize,
    deepl_key: String,
    pub language: Language,
    pub tab: Tab,
    pub navigation_menu: bool,
    pub settings_section: u8,
    pub trading_group: u8,
    pub settings_page: usize,
    pub claim_owner: String,
    pub claim_filter: u8,
    pub party_filter: PartyFilter,
    pub chat_section: ChatSection,
    pub claims_section: ClaimsSection,
    pub claims_page: usize,
    pub own_claim_color: String,
    pub friend_claim_color: String,
    pub page: usize,
    pub selected: Option<usize>,
    pub focus: Option<Field>,
    pub name: String,
    pub color: String,
    pub priority_name: String,
    pub priority_color: String,
    pub priority_pinned: bool,
    /// The open colour dialog for the colour in `priority_color`; `None` shows the page.
    pub priority_picker: Option<Picker>,
    /// The open colour dialog edits the team chat colour instead of `priority_color`.
    pub team_picker: bool,
    pub peer_code: String,
    pub relay_setup: bool,
    pub notice: String,
    pub caret: usize,
    pub anchor: Option<usize>,
}
impl Default for Menu {
    fn default() -> Self {
        Self {
            schematic_file: None,
            schematic_origin: String::new(),
            schematic_rotation: 0,
            map_art_open: false,
            map_art_page: 0,
            map_art: Default::default(),
            experiments_prompt: false,
            schematic_catalog_page: 0,
            schematic_place_page: 0,
            experimental_section: ExperimentalSection::default(),
            helper_category: HelperCategory::default(),
            helper_page: 0,
            experiments_return: Tab::Experimental,
            auto_eat_food_picker: false,
            auto_eat_food_page: 0,
            deepl_key: String::new(),
            language: Language::default(),
            tab: Tab::Waypoints,
            navigation_menu: false,
            settings_section: 0,
            trading_group: 0,
            settings_page: 0,
            claim_owner: String::new(),
            claim_filter: 0,
            party_filter: PartyFilter::Users,
            chat_section: ChatSection::Appearance,
            claims_section: ClaimsSection::List,
            claims_page: 0,
            own_claim_color: "#55FF88".into(),
            friend_claim_color: "#55BBFF".into(),
            page: 0,
            selected: None,
            focus: None,
            name: String::new(),
            color: "#FFCC55".into(),
            priority_name: String::new(),
            priority_color: "#FFCC66".into(),
            priority_pinned: true,
            priority_picker: None,
            team_picker: false,
            peer_code: String::new(),
            relay_setup: false,
            notice: String::new(),
            caret: usize::MAX,
            anchor: None,
        }
    }
}
/// Where the Schematics tab's panel starts, and the room kept below it (status and key hint).
const SCHEMATIC_TOP: f32 = 60.0;
const SCHEMATIC_BOTTOM: f32 = 48.0;
/// The files the Schematics tab's list shows at once, below its header row.
fn schematic_list_rows(top: f32, limit: f32) -> usize {
    ((limit - (top + 18.0)) / 16.0).floor().max(0.0) as usize
}
/// A `#RRGGBB` (or `RRGGBB`) field value, as the colour settings store it.
pub fn parse_color(text: &str) -> Option<u32> {
    u32::from_str_radix(text.trim().trim_start_matches('#'), 16)
        .ok()
        .filter(|color| *color <= 0xffffff)
}
fn widget(
    rect: [f32; 4],
    text: impl Into<String>,
    control: Option<Control>,
    selected: bool,
) -> Widget {
    Widget {
        rect,
        text: text.into(),
        control,
        selected,
        muted: false,
        readout: false,
        row: false,
    }
}
/// Pairs of `Name − value` / `Name + value` buttons become one labelled stepper row:
/// the name, a readout of the value and compact − and + buttons that keep their controls.
fn merge_steppers(widgets: Vec<Widget>) -> Vec<Widget> {
    let mut out = Vec::with_capacity(widgets.len());
    let mut items = widgets.into_iter().peekable();
    while let Some(a) = items.next() {
        let pair = items.peek().and_then(|b| {
            let (name, value) = a.text.split_once(" − ")?;
            let (other, same) = b.text.split_once(" + ")?;
            (a.control.is_some()
                && b.control.is_some()
                && !name.is_empty()
                && name == other
                && value == same
                && a.rect[1] == b.rect[1]
                && a.rect[3] == b.rect[3])
                .then(|| (name.to_owned(), value.to_owned()))
        });
        let Some((name, value)) = pair else {
            out.push(a);
            continue;
        };
        let b = items.next().expect("peeked");
        let [x, y, _, h] = a.rect;
        let right = b.rect[0] + b.rect[2];
        let button = h.clamp(18.0, 22.0);
        let readout_w = 76.0_f32.min((right - x) * 0.35);
        let mut row = widget([x, y, right - x, h], name, None, false);
        row.row = true;
        out.push(row);
        let mut readout = widget(
            [
                right - 2.0 * button - 6.0 - readout_w,
                y + 2.0,
                readout_w,
                (h - 4.0).max(1.0),
            ],
            value,
            None,
            false,
        );
        readout.readout = true;
        out.push(readout);
        out.push(widget(
            [right - 2.0 * button - 3.0, y, button, h],
            "−",
            a.control,
            false,
        ));
        out.push(widget(
            [right - button, y, button, h],
            "+",
            b.control,
            false,
        ));
    }
    out
}
fn contains(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}
/// What the J menu shows, kept between openings and between sessions: the tab and the page of each
/// tab that has pages, as `tab=schematics;...`. Unknown or missing keys are ignored.
impl Menu {
    pub fn view_state(&self) -> String {
        let tab = match self.tab {
            Tab::Waypoints => "waypoints",
            Tab::Party => "party",
            Tab::Teams => "teams",
            Tab::Claims => "claims",
            Tab::Chat => "chat",
            Tab::Helpers => "helpers",
            Tab::Experimental => "experimental",
            Tab::Schematics => "schematics",
            Tab::Trading => "trading",
            Tab::Settings => "settings",
        };
        let hc = match self.helper_category {
            HelperCategory::Survival => "survival",
            HelperCategory::Gear => "gear",
            HelperCategory::AutoClick => "autoclick",
        };
        format!(
            "tab={tab};exp=ores;hc={hc};set={};chat={};claims={};party={};trade={}",
            self.settings_section,
            self.chat_section as u8,
            self.claims_section as u8,
            self.party_filter as u8,
            self.trading_group
        )
    }
    /// Puts back what `view_state` kept.
    pub fn restore_view(&mut self, text: &str) {
        for pair in text.split(';') {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            let number = || value.parse::<u8>().ok();
            match key {
                "tab" => {
                    self.tab = match value {
                        "waypoints" => Tab::Waypoints,
                        "party" => Tab::Party,
                        "teams" => Tab::Teams,
                        "claims" => Tab::Claims,
                        "chat" => Tab::Chat,
                        "helpers" => Tab::Helpers,
                        "experimental" => Tab::Experimental,
                        "baritone" => Tab::Party,
                        "schematics" => Tab::Schematics,
                        "trading" => Tab::Trading,
                        "settings" => Tab::Settings,
                        _ => self.tab,
                    };
                }
                "exp" => {
                    self.experimental_section = match value {
                        "ores" => ExperimentalSection::Ores,
                        "automation" => ExperimentalSection::Ores,
                        // Older saves kept the helpers as a section of Experiments: that
                        // view is now the QOL tab.
                        "helpers" => {
                            if self.tab == Tab::Experimental {
                                self.tab = Tab::Helpers;
                            }
                            self.experimental_section
                        }
                        _ => self.experimental_section,
                    }
                }
                "hc" => {
                    self.helper_category = match value {
                        "survival" => HelperCategory::Survival,
                        "gear" => HelperCategory::Gear,
                        "autoclick" | "controls" => HelperCategory::AutoClick,
                        _ => self.helper_category,
                    }
                }
                "set" => {
                    if let Some(n) = number().filter(|n| *n < 8) {
                        self.settings_section = n;
                    }
                }
                "chat" => {
                    self.chat_section = match number() {
                        Some(0) => ChatSection::Appearance,
                        Some(1) => ChatSection::Notifications,
                        Some(2) => ChatSection::Spam,
                        Some(3) => ChatSection::DeepL,
                        Some(4) => ChatSection::Priority,
                        _ => self.chat_section,
                    }
                }
                "claims" => {
                    self.claims_section = match number() {
                        Some(0) => ClaimsSection::List,
                        Some(1) => ClaimsSection::Map,
                        Some(2) => ClaimsSection::Borders,
                        Some(3) => ClaimsSection::Colours,
                        Some(4) => ClaimsSection::Storage,
                        _ => self.claims_section,
                    }
                }
                "party" => {
                    self.party_filter = match number() {
                        Some(0) => PartyFilter::Friends,
                        Some(1) => PartyFilter::Users,
                        Some(2) => PartyFilter::Invitations,
                        Some(3) => PartyFilter::Important,
                        _ => self.party_filter,
                    }
                }
                "trade" => {
                    if let Some(n) = number().filter(|n| *n < 16) {
                        self.trading_group = n;
                    }
                }
                _ => {}
            }
        }
    }
    /// Carries the tab and its pages over to a fresh menu, as `keep_schematics` does the preview settings.
    pub fn keep_view(&mut self, from: &Menu) {
        self.restore_view(&from.view_state());
    }
}
impl Menu {
    pub fn keep_schematics(&mut self, from: &Menu) {
        self.schematic_file = from.schematic_file.clone();
        self.schematic_origin = from.schematic_origin.clone();
        self.schematic_rotation = from.schematic_rotation;
        self.schematic_catalog_page = from.schematic_catalog_page;
        self.schematic_place_page = from.schematic_place_page;
        self.map_art_open = from.map_art_open;
        self.map_art_page = from.map_art_page;
        self.map_art = from.map_art.clone();
    }

    fn hotkey_hint(&self, _model: &ViewModel) -> String {
        self.language
            .text(
                "Предпросмотр: перемещение, поворот и слои",
                "Preview: movement, rotation and layers",
            )
            .into()
    }

    /// Keep a selection attached to its identity while snapshots reorder or remove rows.
    pub fn reconcile(&mut self, previous: &ViewModel, next: &ViewModel, height: f32) {
        self.language = next.language;
        // A restored tab that needs the experiments consent is not shown without it.
        if matches!(self.tab, Tab::Experimental | Tab::Schematics) && !next.experiments_accepted {
            self.tab = Tab::Waypoints;
        }

        self.selected = self.selected.and_then(|index| match self.tab {
            Tab::Waypoints => previous
                .waypoints
                .get(index)
                .and_then(|old| next.waypoints.iter().position(|row| row.id == old.id)),
            Tab::Party => previous.party.get(index).and_then(|old| {
                next.party.iter().position(|row| {
                    if old.local_only || row.local_only {
                        old.local_only == row.local_only && row.name.eq_ignore_ascii_case(&old.name)
                    } else {
                        row.code == old.code && row.pending == old.pending
                    }
                })
            }),
            Tab::Teams
            | Tab::Claims
            | Tab::Chat
            | Tab::Helpers
            | Tab::Experimental
            | Tab::Schematics
            | Tab::Trading
            | Tab::Settings => None,
        });
        if self.tab == Tab::Party
            && self
                .selected
                .is_some_and(|i| !self.party_indices(next).contains(&i))
        {
            self.selected = None;
        }
        self.clamp_page(next, height);
    }
    pub fn clamp_page(&mut self, model: &ViewModel, height: f32) {
        let pages = self.count(model).div_ceil(self.page_size(height)).max(1);
        self.page = self.page.min(pages - 1);
        if self.tab == Tab::Helpers {
            self.helper_page = self
                .helper_page
                .min(self.helper_page_count(model, height) - 1);
        }
    }
    /// Claims per page of the list, from the panel height: rendering and Next share it.
    pub fn claims_per_page(height: f32) -> usize {
        (((height - CLAIMS_SELECTOR - 150.0) / 20.0).floor() as usize).clamp(1, 12)
    }
    pub fn rows_per_page(height: f32) -> usize {
        (((height - 170.0) / 24.0).floor() as usize).clamp(2, 12)
    }
    fn page_size(&self, height: f32) -> usize {
        if self.tab == Tab::Party && self.party_filter == PartyFilter::Important {
            (((height - 176.0) / 24.0).floor() as usize).max(1)
        } else if self.tab == Tab::Party {
            (((height - 164.0) / 24.0).floor() as usize).clamp(1, 12)
        } else {
            Self::rows_per_page(height)
        }
    }
    fn count(&self, model: &ViewModel) -> usize {
        match self.tab {
            Tab::Waypoints => model.waypoints.len(),
            Tab::Party if self.party_filter == PartyFilter::Important => {
                self.important_names(model).len()
            }
            Tab::Party => self.party_indices(model).len(),
            Tab::Teams
            | Tab::Claims
            | Tab::Chat
            | Tab::Helpers
            | Tab::Experimental
            | Tab::Schematics
            | Tab::Trading
            | Tab::Settings => 0,
        }
    }
    /// The preferences page on screen: Settings shows its own category, while Map and claims,
    /// Chat and Trading show their preferences in their own tabs.
    pub fn section(&self) -> u8 {
        match self.tab {
            Tab::Claims => 2,
            Tab::Chat => 3,
            Tab::Trading => 4,
            _ => self.settings_section,
        }
    }
    pub fn layout(&self, model: &ViewModel, width: f32, height: f32) -> Vec<Widget> {
        merge_steppers(self.layout_widgets(model, width, height))
    }
    fn layout_widgets(&self, model: &ViewModel, width: f32, height: f32) -> Vec<Widget> {
        if self.experiments_prompt {
            return self.experiments_dialog(width, height);
        }
        if let Some(picker) = &self.priority_picker {
            return self.picker_dialog(width, height, picker);
        }
        let panel_w = (width - 16.0).clamp(220.0, 720.0);
        let panel_h = (height - 16.0).clamp(200.0, 400.0);
        let sidebar = rail_width(panel_w, panel_h);
        let nav_step = ((panel_h - 104.0) / 9.0).min(28.0);
        let x = (width - panel_w) * 0.5;
        let y = (height - panel_h) * 0.5;
        let mut widgets = self.legacy_layout(model, panel_w - sidebar, panel_h);
        for widget in &mut widgets {
            widget.rect[0] += x + sidebar;
            widget.rect[1] += y;

            if sidebar > 0.0 && widget.control == Some(Control::Language) {
                widget.rect = [x + 6.0, y + panel_h - 28.0, sidebar - 12.0, 22.0];
            }
            if sidebar > 0.0
                && let Some(Control::Tab(tab)) = widget.control
            {
                let i = match tab {
                    Tab::Waypoints => 0,
                    Tab::Claims => 1,
                    Tab::Party => 2,
                    Tab::Chat => 3,
                    Tab::Trading => 4,
                    Tab::Helpers => 5,
                    Tab::Experimental => 6,

                    Tab::Schematics => 7,
                    Tab::Teams => 8,
                    Tab::Settings => 9,
                };
                widget.rect = [
                    x + 6.0,
                    if tab == Tab::Settings {
                        y + panel_h - 54.0
                    } else {
                        y + 44.0 + i as f32 * nav_step
                    },
                    sidebar - 12.0,
                    if tab == Tab::Settings {
                        22.0
                    } else {
                        nav_step - 4.0
                    },
                ];
            }
        }
        if sidebar == 0.0 {
            let navigation = |control: Option<Control>| {
                matches!(control,
                Some(Control::Tab(tab)) if tab != Tab::Settings)
            };
            if self.navigation_menu {
                let mut index = 0;
                // Every destination in two columns: the rows shrink to fit the panel rather
                // than running past it when there are many destinations.
                let rows = widgets
                    .iter()
                    .filter(|w| navigation(w.control))
                    .count()
                    .div_ceil(2)
                    .max(1);
                let row_step = ((panel_h - 84.0) / rows as f32).floor().min(30.0);
                widgets.retain_mut(|widget| {
                    if navigation(widget.control) {
                        widget.rect = [
                            x + 8.0 + (index % 2) as f32 * (panel_w - 16.0) / 2.0,
                            y + 56.0 + (index / 2) as f32 * row_step,
                            (panel_w - 20.0) / 2.0,
                            row_step - 4.0,
                        ];
                        index += 1;
                        return true;
                    }
                    widget.text == "DraimHorizon"
                        || matches!(
                            widget.control,
                            Some(Control::Close | Control::Language | Control::Tab(Tab::Settings))
                        )
                });
            } else {
                widgets.retain(|widget| !navigation(widget.control));
            }
            widgets.push(widget(
                [x + 8.0, y + 30.0, panel_w - 16.0, 20.0],
                format!(
                    "{}: {}",
                    self.language.text("Раздел", "Section"),
                    self.tab.label(self.language)
                ),
                Some(Control::NavigationMenu),
                self.navigation_menu,
            ));
            if self.navigation_menu {
                return widgets;
            }
        }

        widgets
    }
    /// The Schematics tab: the panel below, the status line and the key hint.
    fn map_art_panel(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        top: f32,
        limit: f32,
        out: &mut Vec<Widget>,
    ) {
        let l = self.language;
        let row = 16.0;
        let page = self.map_art_page.min(4);
        let pages = [
            l.text("Картинка", "Image"),
            l.text("Палитра", "Palette"),
            l.text("Постройка", "Build"),
            l.text("Генерация", "Generate"),
            l.text("Карта", "Map"),
        ];
        if top + row <= limit {
            out.push(widget(
                [x, top, w * 0.3, row - 2.0],
                l.text("Назад к схемам", "Back to schematics"),
                Some(Control::MapArtOpen),
                false,
            ));
            out.push(widget(
                [x + w * 0.31, top, w * 0.12, row - 2.0],
                "<",
                Some(Control::MapArtPage(page.saturating_sub(1))),
                false,
            ));
            out.push(widget(
                [x + w * 0.44, top, w * 0.42, row - 2.0],
                format!("{} / 5 · {}", page + 1, pages[page as usize]),
                None,
                false,
            ));
            out.push(widget(
                [x + w * 0.88, top, w * 0.12, row - 2.0],
                ">",
                Some(Control::MapArtPage((page + 1).min(4))),
                false,
            ));
        }
        let r = &self.map_art;
        let mut rows: Vec<(String, Option<Control>)> = Vec::new();
        match page {
            0 => {
                rows.push((
                    format!("PNG/JPG: {}", r.image),
                    Some(Control::Field(Field::MapArtImage)),
                ));
                rows.push((
                    l.text(
                        "Открыть папку картинок (или вставьте полный путь)",
                        "Open images folder (or paste a full path)",
                    )
                    .into(),
                    Some(Control::MapArtFolder),
                ));
                let fits = [
                    l.text("Вписать", "Contain"),
                    l.text("Обрезать по центру", "Centre crop"),
                    l.text("Растянуть", "Stretch"),
                ];
                rows.push((
                    format!(
                        "{}: {}",
                        l.text("Масштаб", "Fit"),
                        fits[r.fit.min(2) as usize]
                    ),
                    Some(Control::MapArtAdjust(2)),
                ));
                rows.push((
                    format!("{}: #{}", l.text("Фон", "Background"), r.background),
                    Some(Control::Field(Field::MapArtBackground)),
                ));
            }
            1 => {
                rows.push((
                    format!(
                        "{}: {} ({} {})",
                        l.text("Ширина", "Width"),
                        r.tiles[0],
                        r.tiles[0] as u32 * 128,
                        l.text("блоков", "blocks")
                    ),
                    Some(Control::MapArtAdjust(0)),
                ));
                rows.push((
                    format!(
                        "{}: {} ({} {})",
                        l.text("Длина", "Depth"),
                        r.tiles[1],
                        r.tiles[1] as u32 * 128,
                        l.text("блоков", "blocks")
                    ),
                    Some(Control::MapArtAdjust(1)),
                ));
                let palettes = [
                    l.text("Ковры", "Carpets"),
                    l.text("Шерсть", "Wool"),
                    l.text("Бетон", "Concrete"),
                    l.text("Свой набор", "Custom"),
                ];
                rows.push((
                    format!(
                        "{}: {}",
                        l.text("Набор", "Set"),
                        palettes[r.palette.min(3) as usize]
                    ),
                    Some(Control::MapArtAdjust(3)),
                ));
                rows.push((
                    format!(
                        "{}: {}",
                        l.text(
                            "Свои блоки через пробел",
                            "Custom blocks, separated by spaces"
                        ),
                        r.custom
                    ),
                    Some(Control::Field(Field::MapArtCustom)),
                ));
            }
            2 => {
                rows.push((
                    format!(
                        "{}: {}",
                        l.text("Основание и опоры", "Floor and supports"),
                        r.floor
                    ),
                    Some(Control::Field(Field::MapArtFloor)),
                ));
                rows.push((
                    if r.stepped {
                        l.text("Режим: ступени", "Mode: staircase")
                    } else {
                        l.text("Режим: плоский", "Mode: flat")
                    }
                    .into(),
                    Some(Control::MapArtAdjust(4)),
                ));
                rows.push((
                    format!(
                        "{}: {}",
                        l.text("Предел ступеней", "Stair height limit"),
                        r.height
                    ),
                    Some(Control::MapArtAdjust(5)),
                ));
                rows.push((
                    format!(
                        "{}: {}",
                        l.text("Дизеринг", "Dithering"),
                        if r.dither {
                            l.text("вкл", "on")
                        } else {
                            l.text("выкл", "off")
                        }
                    ),
                    Some(Control::MapArtAdjust(6)),
                ));
            }
            3 => {
                rows.push((
                    if model.map_art.busy {
                        l.text("Обработка…", "Working…")
                    } else {
                        l.text("Сгенерировать предпросмотр", "Generate preview")
                    }
                    .into(),
                    (!model.map_art.busy).then_some(Control::MapArtGenerate),
                ));
                rows.push((model.map_art.status.clone(), None));
                let ready = model.map_art.plan.as_ref().is_some_and(|p| p.request == *r)
                    && !model.map_art.busy;
                rows.push((
                    l.text("Материалы: скопировать список", "Materials: copy list")
                        .into(),
                    ready.then_some(Control::MapArtMaterials),
                ));
                rows.push((
                    l.text(
                        "Сохранить и разместить по сетке карты",
                        "Save and place on the map grid",
                    )
                    .into(),
                    ready.then_some(Control::MapArtPlace),
                ));
            }
            _ => {}
        }
        for (i, (label, control)) in rows.into_iter().enumerate() {
            let y = top + row * (i as f32 + 1.0);
            if y + row <= limit {
                out.push(widget(
                    [x, y, w, row - 2.0],
                    label,
                    control,
                    matches!(control,Some(Control::Field(f)) if self.focus==Some(f)),
                ));
            }
        }
        if page == 4 && top + row + 8.0 < limit {
            out.push(widget(
                [x, top + row, w, limit - top - row],
                "",
                Some(Control::MapArtImage),
                false,
            ));
        }
    }
    fn schematics_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        self.schematic_panel(
            model,
            x,
            w,
            SCHEMATIC_TOP,
            height - SCHEMATIC_BOTTOM,
            &mut out,
        );
        let eat_w = 92.0_f32.min(w * 0.4);

        out.push(widget(
            [x + w - eat_w, height - 44.0, eat_w, 18.0],
            localized!(
                self.language,
                "Еда: {}",
                "Eat: {}",
                if model.auto_eat {
                    self.language.text("вкл", "on")
                } else {
                    self.language.text("выкл", "off")
                }
            ),
            Some(Control::AutoEat),
            model.auto_eat,
        ));
        let mut hint = widget(
            [x, height - 24.0, (w - 100.0).max(1.0), 18.0],
            self.hotkey_hint(model),
            None,
            false,
        );
        hint.muted = true;
        out.push(hint);
        out
    }
    /// The Schematics tab, in two columns. Left: the files of the schematics folder as a list
    /// (the mouse wheel scrolls it; a click chooses one), with Refresh and Open folder above it.
    /// Right: the preview — where the chosen file goes and its turn, place it, the
    /// editor that moves and turns the selected preview, show or hide, delete, copy its
    /// materials — and the previews placed in this world below.
    fn schematic_panel(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        top: f32,
        limit: f32,
        out: &mut Vec<Widget>,
    ) {
        if self.map_art_open {
            self.map_art_panel(model, x, w, top, limit, out);
            return;
        }
        if top + 16.0 <= limit {
            out.push(widget(
                [x, top, w, 14.0],
                self.language
                    .text("Мап-арты: из картинки", "Map arts: from image"),
                Some(Control::MapArtOpen),
                false,
            ));
        }
        let top = top + 18.0;
        let row = 16.0;
        let gap = 6.0;
        let left_w = ((w - gap) * 0.46).floor();
        let right = x + left_w + gap;
        let right_w = w - left_w - gap;
        let active = model.schematic_places.iter().find(|p| p.3);
        let l = self.language;
        // Left: header with the count and the two folder buttons, then the list.
        let button = ((left_w - 4.0) * 0.3).min(110.0);
        if top + row <= limit {
            let mut title = widget(
                [x, top, left_w - 2.0 * (button + 3.0), row - 2.0],
                localized!(l, "Файлы: {}", "Files: {}", model.schematic_files.len()),
                None,
                false,
            );
            title.muted = true;
            out.push(title);
            out.push(widget(
                [x + left_w - 2.0 * button - 3.0, top, button, row - 2.0],
                l.text("Обновить", "Refresh"),
                Some(Control::SchematicRefresh),
                false,
            ));
            out.push(widget(
                [x + left_w - button, top, button, row - 2.0],
                l.text("Открыть папку", "Open folder"),
                Some(Control::SchematicFolder),
                false,
            ));
        }
        let rows = schematic_list_rows(top, limit);
        let list_top = top + row + 2.0;
        if model.schematic_files.is_empty() {
            if rows > 0 {
                let mut empty = widget(
                    [x, list_top, left_w, row * 2.0],
                    l.text(
                        "Папка пуста: положите .litematic / .schem / .nbt и нажмите «Обновить»",
                        "The folder is empty: add .litematic / .schem / .nbt files and press Refresh",
                    ),
                    None,
                    false,
                );
                empty.muted = true;
                out.push(empty);
            }
        } else if rows > 0 {
            let start = self
                .schematic_catalog_page
                .min(model.schematic_files.len().saturating_sub(rows));
            for (i, (index, name)) in model
                .schematic_files
                .iter()
                .enumerate()
                .skip(start)
                .take(rows)
                .enumerate()
            {
                out.push(widget(
                    [x, list_top + i as f32 * row, left_w, row - 2.0],
                    name.clone(),
                    Some(Control::SchematicChoice(index)),
                    self.schematic_file.as_deref() == Some(name.as_str()),
                ));
            }
        }
        // Right: the preview.
        let mut y = top;
        let full = |y: f32| [right, y, right_w, row - 2.0];
        let cells = |n: usize, i: usize, y: f32| {
            let cell = (right_w - 3.0 * (n as f32 - 1.0)) / n as f32;
            [right + i as f32 * (cell + 3.0), y, cell, row - 2.0]
        };
        if y + row <= limit {
            let mut title = widget(
                full(y),
                match (&self.schematic_file, active) {
                    (_, Some(a)) => localized!(l, "Предпоказ: {}", "Preview: {}", a.1),
                    (Some(file), None) => localized!(l, "Файл: {}", "File: {}", file),
                    (None, None) => l
                        .text("Выберите схему слева", "Choose a schematic on the left")
                        .to_owned(),
                },
                None,
                false,
            );
            title.muted = true;
            out.push(title);
            y += row;
        }
        if y + row <= limit {
            out.push(widget(
                cells(2, 0, y),
                format!("XYZ: {}", self.schematic_origin),
                Some(Control::Field(Field::SchematicOrigin)),
                false,
            ));
            out.push(widget(
                cells(2, 1, y),
                localized!(l, "Поворот: {}°", "Turn: {}°", self.schematic_rotation * 90),
                Some(Control::SchematicRotation),
                false,
            ));
            y += row;
        }
        if y + row <= limit {
            out.push(widget(
                full(y),
                l.text("Поставить предпоказ", "Place preview"),
                Some(Control::SchematicPreviewHere),
                false,
            ));

            y += row + 3.0;
        }
        // The editor of the selected preview: a block along each axis, then turn, here, look.
        if y + 2.0 * row <= limit {
            let moves = [
                ("X −", [-1, 0, 0]),
                ("Y −", [0, -1, 0]),
                ("Z −", [0, 0, -1]),
                ("X +", [1, 0, 0]),
                ("Y +", [0, 1, 0]),
                ("Z +", [0, 0, 1]),
            ];
            for (i, (label, step)) in moves.into_iter().enumerate() {
                out.push(widget(
                    cells(3, i % 3, y + (i / 3) as f32 * row),
                    label,
                    Some(Control::SchematicEdit(SchematicEdit::Move(step))),
                    false,
                ));
            }
            y += 2.0 * row;
        }
        if y + row <= limit {
            let edits = [
                (l.text("Повернуть", "Turn"), SchematicEdit::Rotate),
                (l.text("Отразить", "Mirror"), SchematicEdit::Mirror),
                (l.text("Ко мне", "To me"), SchematicEdit::Here),
                (l.text("Вид", "View"), SchematicEdit::Look),
            ];
            for (i, (label, edit)) in edits.into_iter().enumerate() {
                out.push(widget(
                    cells(4, i, y),
                    label,
                    Some(Control::SchematicEdit(edit)),
                    false,
                ));
            }
            y += row;
        }
        if y + row <= limit {
            out.push(widget(
                cells(3, 0, y),
                if active.is_some_and(|a| a.2) {
                    l.text("Скрыть", "Hide")
                } else {
                    l.text("Показать", "Show")
                },
                Some(Control::SchematicEdit(SchematicEdit::Toggle)),
                active.is_some_and(|a| a.2),
            ));
            out.push(widget(
                cells(3, 1, y),
                l.text("Удалить", "Delete"),
                Some(Control::SchematicEdit(SchematicEdit::Remove)),
                false,
            ));
            out.push(widget(
                cells(3, 2, y),
                l.text("Материалы", "Materials"),
                Some(Control::SchematicMaterials),
                false,
            ));
            y += row;
        }
        // Layers: this player's own view of every preview (all, one layer, up to a layer).
        if y + row <= limit {
            use super::claim_borders_schematic_places::LayerMode;
            let (mode, layer) = model.schematic_layers;
            let half = (right_w - 3.0) / 2.0;
            out.push(widget(
                [right, y, half, row - 2.0],
                match mode {
                    LayerMode::All => l.text("Слои: все", "Layers: all").to_owned(),
                    LayerMode::Single => localized!(l, "Слой: {}", "Layer: {}", layer + 1),
                    LayerMode::Below => localized!(l, "Слои: 1–{}", "Layers: 1–{}", layer + 1),
                },
                Some(Control::SchematicLayerMode),
                mode != LayerMode::All,
            ));
            if mode != LayerMode::All {
                let step = (half - 3.0) / 2.0;
                out.push(widget(
                    [right + half + 3.0, y, step, row - 2.0],
                    l.text("Слой −", "Layer −"),
                    Some(Control::SchematicLayer(-1)),
                    false,
                ));
                out.push(widget(
                    [right + half + 6.0 + step, y, step, row - 2.0],
                    l.text("Слой +", "Layer +"),
                    Some(Control::SchematicLayer(1)),
                    false,
                ));
            }
            y += row + 3.0;
        }
        // Litematica's tools, on one row: the verifier of the preview against the world, the
        // corners of an area of the world, and saving it as a schematic. A second row has the
        // rest of them while they are in use.
        if y + row <= limit {
            out.push(widget(
                cells(4, 0, y),
                if model.schematic_verify.is_some() {
                    l.text("Проверка: вкл", "Verify: on")
                } else {
                    l.text("Проверка", "Verify")
                },
                Some(Control::SchematicVerify),
                model.schematic_verify.is_some(),
            ));
            for (i, (label, edit)) in [
                (l.text("Угол 1", "Corner 1"), SelectionEdit::Corner1),
                (l.text("Угол 2", "Corner 2"), SelectionEdit::Corner2),
                (l.text("Сохранить", "Save area"), SelectionEdit::Save),
            ]
            .into_iter()
            .enumerate()
            {
                out.push(widget(
                    cells(4, i + 1, y),
                    label,
                    Some(Control::SchematicSelect(edit)),
                    false,
                ));
            }
            y += row;
            let in_use = model.schematic_verify.is_some() || !model.schematic_selection.is_empty();
            if in_use && y + row <= limit {
                if let Some(kind) = &model.schematic_verify {
                    out.push(widget(
                        cells(4, 0, y),
                        localized!(l, "Тип: {}", "Type: {}", kind),
                        Some(Control::SchematicVerifyKind),
                        false,
                    ));
                    out.push(widget(
                        cells(4, 1, y),
                        l.text("Отчёт", "Report"),
                        Some(Control::SchematicVerifyReport),
                        false,
                    ));
                }
                if !model.schematic_selection.is_empty() {
                    out.push(widget(
                        cells(4, 2, y),
                        l.text("Регион +", "Region +"),
                        Some(Control::SchematicSelect(SelectionEdit::NewBox)),
                        false,
                    ));
                    out.push(widget(
                        cells(4, 3, y),
                        l.text("Сбросить", "Clear"),
                        Some(Control::SchematicSelect(SelectionEdit::Clear)),
                        false,
                    ));
                }
                y += row;
            }
        }
        // The previews of this world: the player's own, then friends' (show or hide only), a
        // page at a time with the pager on the last line when they do not fit.
        if y + 12.0 <= limit {
            let mut title = widget(
                [right, y, right_w, 11.0],
                if model.schematic_places.is_empty() && model.schematic_friend_places.is_empty() {
                    l.text("Предпоказов в этом мире нет", "No previews in this world")
                } else {
                    l.text("Предпоказы в этом мире:", "Previews in this world:")
                },
                None,
                false,
            );
            title.muted = true;
            out.push(title);
            y += 13.0;
        }
        let rows = ((limit - y) / row).floor().max(0.0) as usize;
        if rows == 0 {
            return;
        }
        let half = right_w;
        let button = 44.0_f32.min(half * 0.24);
        let own = model.schematic_places.len();
        let total = own + model.schematic_friend_places.len();
        let pager = total > rows && rows >= 2;
        let per_page = if pager { rows - 1 } else { rows };
        let pages = total.div_ceil(per_page.max(1)).max(1);
        let page = self.schematic_place_page.min(pages - 1);
        if pager {
            let py = y + per_page as f32 * row;
            out.push(widget(
                [right, py, half / 2.0 - 2.0, row - 2.0],
                format!("← {}/{}", page + 1, pages),
                Some(Control::SchematicPlacePage(-1)),
                false,
            ));
            out.push(widget(
                [right + half / 2.0 + 2.0, py, half / 2.0 - 2.0, row - 2.0],
                format!("{}/{} →", page + 1, pages),
                Some(Control::SchematicPlacePage(1)),
                false,
            ));
        }
        for (slot, entry) in (page * per_page..total).take(per_page).enumerate() {
            let py = y + slot as f32 * row;
            if let Some((index, label, shown, selected)) = model.schematic_places.get(entry) {
                out.push(widget(
                    [right, py, half - 2.0 * (button + 3.0), row - 2.0],
                    label.clone(),
                    Some(Control::SchematicPlace(*index)),
                    *selected,
                ));
                out.push(widget(
                    [right + half - 2.0 * button - 3.0, py, button, row - 2.0],
                    if *shown {
                        l.text("Скрыть", "Hide")
                    } else {
                        l.text("Показ.", "Show")
                    },
                    Some(Control::SchematicPlaceShow(*index)),
                    *shown,
                ));
                out.push(widget(
                    [right + half - button, py, button, row - 2.0],
                    l.text("Удал.", "Del."),
                    Some(Control::SchematicPlaceRemove(*index)),
                    false,
                ));
            } else if let Some((label, shown)) = model.schematic_friend_places.get(entry - own) {
                out.push(widget(
                    [right, py, half - button - 3.0, row - 2.0],
                    label.clone(),
                    None,
                    false,
                ));
                out.push(widget(
                    [right + half - button, py, button, row - 2.0],
                    if *shown {
                        l.text("Скрыть", "Hide")
                    } else {
                        l.text("Показ.", "Show")
                    },
                    Some(Control::SchematicFriendShow(entry - own)),
                    *shown,
                ));
            }
        }
    }

    /// The colour dialog: an HSV square, a hue bar, the value it would store, the presets
    /// and Done/Cancel. It replaces the page while open, so the page controls cannot take
    /// a click behind it.
    fn picker_dialog(&self, width: f32, height: f32, picker: &Picker) -> Vec<Widget> {
        let g = picker_layout(width, height);
        let color = picker.color();
        let [px, py, pw, ph] = g.panel;
        let mut out = vec![
            widget(
                [px + 12.0, py + 8.0, pw - 24.0, 14.0],
                if self.team_picker {
                    self.language
                        .text("Цвет командного чата", "Team chat colour")
                } else {
                    self.language.text("Цвет игрока", "Player colour")
                },
                None,
                false,
            ),
            widget(
                g.square,
                format!("#{color:06X}"),
                Some(Control::PriorityPickerSquare),
                false,
            ),
            widget(
                g.hue,
                self.language.text("Оттенок", "Hue"),
                Some(Control::PriorityPickerHue),
                false,
            ),
            widget(g.preview, "", None, false),
        ];
        let mut presets = Vec::with_capacity(priority::COLORS.len());
        for (i, preset) in priority::COLORS.into_iter().enumerate() {
            presets.push(widget(
                [
                    g.presets[0] + i as f32 * (g.swatch + 3.0),
                    g.presets[1],
                    g.swatch,
                    g.presets[3],
                ],
                format!("#{preset:06X}"),
                Some(Control::PriorityPickerPreset(preset)),
                color == preset,
            ));
        }
        out.extend(presets);
        let button = (pw - 36.0) * 0.5;
        out.push(widget(
            [px + 12.0, py + ph - 34.0, button, 24.0],
            self.language.text("Отмена [Esc]", "Cancel [Esc]"),
            Some(Control::PriorityPickerCancel),
            false,
        ));
        out.push(widget(
            [px + 24.0 + button, py + ph - 34.0, button, 24.0],
            self.language.text("Готово", "Done"),
            Some(Control::PriorityPickerOk),
            false,
        ));
        out
    }
    fn experiments_dialog(&self, width: f32, height: f32) -> Vec<Widget> {
        let w = (width - 32.0).clamp(200.0, 460.0);
        let x = (width - w) * 0.5;
        let y = (height - 184.0) * 0.5;
        let lines = match self.language {
            Language::Russian => [
                "Экспериментальные функции",
                "Автор мода не рекомендует",
                "использовать эти функции.",
                "Используйте их только",
                "на свой страх и риск.",
            ],
            Language::English => [
                "Experimental features",
                "The mod author does not",
                "recommend these features.",
                "Use them entirely",
                "at your own risk.",
            ],
        };
        let mut out: Vec<_> = lines
            .into_iter()
            .enumerate()
            .map(|(i, text)| {
                widget(
                    [x + 10.0, y + 44.0 + i as f32 * 16.0, w - 20.0, 18.0],
                    text,
                    None,
                    false,
                )
            })
            .collect();
        out.push(widget(
            [x + 10.0, y + 150.0, (w - 30.0) * 0.5, 24.0],
            self.language.text("Подтвердить", "Confirm"),
            Some(Control::ConfirmExperiments),
            false,
        ));
        out.push(widget(
            [
                x + 20.0 + (w - 30.0) * 0.5,
                y + 150.0,
                (w - 30.0) * 0.5,
                24.0,
            ],
            self.language.text("Отклонить", "Decline"),
            Some(Control::DeclineExperiments),
            false,
        ));
        out
    }
    fn legacy_layout(&self, model: &ViewModel, width: f32, height: f32) -> Vec<Widget> {
        let w = (width - 16.0).clamp(220.0, 590.0);
        let x = (width - w) * 0.5;
        let y = 8.0;
        let mut out = vec![
            widget([x, y, w - 30.0, 18.0], "DraimHorizon", None, false),
            widget(
                [x + w - 26.0, y, 26.0, 18.0],
                "X",
                Some(Control::Close),
                false,
            ),
        ];
        for (i, (control, label)) in [
            (
                Control::Tab(Tab::Waypoints),
                self.language.text("Метки", "Waypoints"),
            ),
            (
                Control::Tab(Tab::Party),
                self.language.text("Друзья", "Friends"),
            ),
            (Control::Tab(Tab::Claims), Tab::Claims.label(self.language)),
            (Control::Tab(Tab::Chat), self.language.text("Чат", "Chat")),
            (
                Control::Tab(Tab::Helpers),
                Tab::Helpers.label(self.language),
            ),
            (
                Control::Tab(Tab::Experimental),
                self.language.text("Эксперименты", "Experiments"),
            ),
            (
                Control::Tab(Tab::Schematics),
                self.language.text("Схемы", "Schematics"),
            ),
            (
                Control::Tab(Tab::Trading),
                self.language.text("Торговля", "Trading"),
            ),
            (Control::Tab(Tab::Teams), Tab::Teams.label(self.language)),
        ]
        .into_iter()
        .enumerate()
        {
            out.push(widget(
                [x + i as f32 * w / 9.0, y + 22.0, w / 9.0 - 3.0, 20.0],
                label,
                Some(control),
                matches!(control,Control::Tab(tab)if self.tab==tab),
            ));
        }
        out.push(widget(
            [x + w - 96.0, height - 24.0, 63.0, 20.0],
            self.language.text("Настройки", "Settings"),
            Some(Control::Tab(Tab::Settings)),
            self.tab == Tab::Settings,
        ));
        out.push(widget(
            [x + w - 30.0, height - 24.0, 30.0, 20.0],
            self.language.text("RU", "EN"),
            Some(Control::Language),
            false,
        ));
        if matches!(
            self.tab,
            Tab::Settings | Tab::Trading | Tab::Chat | Tab::Claims
        ) {
            return self.settings_layout(model, x, w, height, out);
        }
        if self.tab == Tab::Helpers {
            return self.helpers_layout(model, x, w, height, out);
        }
        if self.tab == Tab::Experimental {
            return self.experimental_layout(model, x, w, height, out);
        }

        if self.tab == Tab::Schematics {
            return self.schematics_layout(model, x, w, height, out);
        }
        if self.tab == Tab::Party {
            return self.party_layout(model, width, height, out);
        }
        if self.tab == Tab::Teams {
            let l = self.language;
            let status = if !model.on_horizon_smp {
                l.text("Доступно на Horizon SMP", "Available on Horizon SMP")
            } else if self.notice.is_empty() {
                l.text(
                    "Команда откроется в чате. Проверьте её перед отправкой.",
                    "Review the command in chat before sending.",
                )
            } else {
                &self.notice
            };
            out.push(widget([x, 56.0, w, 14.0], status, None, false));
            if model.on_horizon_smp {
                for (i, shortcut) in super::claim_borders::TEAM_SHORTCUTS.iter().enumerate() {
                    out.push(widget(
                        [
                            x + (i % 2) as f32 * w / 2.0,
                            74.0 + (i / 2) as f32 * 25.0,
                            w / 2.0 - 3.0,
                            22.0,
                        ],
                        l.text(shortcut.ru, shortcut.en),
                        Some(Control::TeamDraft(shortcut.draft)),
                        false,
                    ));
                }
            }
            return out;
        }
        {
            let per = Self::rows_per_page(height);
            let start = self.page * per;
            let end = (start + per).min(self.count(model));
            for (slot, index) in (start..end).enumerate() {
                let label = match self.tab {
                    Tab::Waypoints => {
                        let r = &model.waypoints[index];
                        format!("#{} {} · {}", r.id, r.name, r.detail)
                    }
                    _ => {
                        let r = &model.party[index];
                        format!(
                            "{}{} · {}",
                            if r.pending {
                                self.language.text("[Приглашение] ", "[Invitation] ")
                            } else {
                                ""
                            },
                            r.name,
                            r.detail
                        )
                    }
                };
                out.push(widget(
                    [x, y + 48.0 + slot as f32 * 24.0, w, 22.0],
                    label,
                    Some(Control::Row(index)),
                    self.selected == Some(index),
                ));
            }
            if self.count(model) == 0 {
                out.push(widget(
                    [x + 4.0, y + 52.0, w - 8.0, 16.0],
                    self.language.text(
                        "Нет меток. Введите имя и добавьте текущую позицию.",
                        "No waypoints. Enter a name and add your current position.",
                    ),
                    None,
                    false,
                ));
            }
            let b = y + 48.0 + per as f32 * 24.0;
            let pages = self.count(model).div_ceil(per).max(1);
            out.push(widget(
                [x, b, 28.0, 18.0],
                "<",
                Some(Control::Previous),
                false,
            ));
            out.push(widget(
                [x + 32.0, b, w - 64.0, 18.0],
                localized!(
                    self.language,
                    "Страница {} / {}",
                    "Page {} / {}",
                    self.page + 1,
                    pages
                ),
                None,
                false,
            ));
            out.push(widget(
                [x + w - 28.0, b, 28.0, 18.0],
                ">",
                Some(Control::Next),
                false,
            ));
            if self.tab == Tab::Waypoints {
                out.push(widget(
                    [x, b + 22.0, w * 0.65 - 3.0, 20.0],
                    localized!(self.language, "Имя: {}", "Name: {}", self.name),
                    Some(Control::Field(Field::Name)),
                    self.focus == Some(Field::Name),
                ));
                out.push(widget(
                    [x + w * 0.65, b + 22.0, w * 0.35, 20.0],
                    localized!(self.language, "Цвет: {}", "Color: {}", self.color),
                    Some(Control::Field(Field::Color)),
                    self.focus == Some(Field::Color),
                ));
                for (i, (c, t)) in [
                    (Control::Add, self.language.text("+ Здесь", "+ Here")),
                    (Control::Rename, self.language.text("Имя", "Name")),
                    (Control::Color, self.language.text("Цвет", "Color")),
                    (Control::Delete, self.language.text("Удалить", "Delete")),
                ]
                .into_iter()
                .enumerate()
                {
                    out.push(widget(
                        [x + i as f32 * w / 4.0, b + 46.0, w / 4.0 - 3.0, 20.0],
                        t,
                        Some(c),
                        false,
                    ));
                }
            }
        }
        let status = if !self.notice.is_empty() {
            self.notice.clone()
        } else if self.tab == Tab::Party {
            localized!(
                self.language,
                "Обмен: {} · {}",
                "Relay: {} · {}",
                model.relay,
                model.status
            )
        } else {
            model.status.clone()
        };
        out.push(widget([x, height - 19.0, w, 14.0], status, None, false));
        out
    }
    fn claim_indices(&self, model: &ViewModel) -> Vec<usize> {
        let query = self.claim_owner.to_lowercase();
        model
            .claim_rows
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.owner.to_lowercase().contains(&query)
                    && match self.claim_filter {
                        1 => !c.foreign,
                        2 => c.foreign,
                        _ => true,
                    }
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn claim_list_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        out.push(widget(
            [x, 56.0, w * 0.55 - 3.0, 20.0],
            localized!(self.language, "Игрок: {}", "Player: {}", self.claim_owner),
            Some(Control::Field(Field::ClaimOwner)),
            self.focus == Some(Field::ClaimOwner),
        ));
        out.push(widget(
            [x + w * 0.55, 56.0, w * 0.45, 20.0],
            [
                self.language.text("Все приваты", "All claims"),
                self.language.text("Свои / дружественные", "Own / friends"),
                self.language.text("Чужие", "Other players"),
            ][self.claim_filter as usize],
            Some(Control::ClaimFilter),
            false,
        ));
        out.push(widget(
            [x, 80.0, w * 0.4 - 3.0, 18.0],
            localized!(
                self.language,
                "Порядок: {}",
                "Order: {}",
                model.map_preferences.sort.label_in(self.language)
            ),
            Some(Control::MapSort),
            false,
        ));
        out.push(widget(
            [x + w * 0.4, 80.0, w * 0.25 - 3.0, 18.0],
            if model.map_preferences.all_dimensions {
                self.language.text("Все миры", "All worlds")
            } else {
                self.language.text("Этот мир", "This world")
            },
            Some(Control::MapDimensions),
            false,
        ));
        out.push(widget(
            [x + w * 0.65, 80.0, w * 0.35, 18.0],
            self.language.text("Обновить /claims", "Refresh /claims"),
            Some(Control::Refresh),
            false,
        ));
        let indices = self.claim_indices(model);
        if indices.is_empty() {
            let mut hint = widget(
                [x + 4.0, 108.0, w - 8.0, 14.0],
                if model.claim_rows.is_empty() {
                    self.language.text(
                        "Приватов пока нет. На сервере нажмите «Обновить /claims».",
                        "No claims yet. On a server, press Refresh /claims.",
                    )
                } else {
                    self.language.text(
                        "Нет приватов под этот фильтр.",
                        "No claims match this filter.",
                    )
                },
                None,
                false,
            );
            hint.muted = true;
            out.push(hint);
        }
        let per = Self::claims_per_page(height + CLAIMS_SELECTOR);
        let pages = indices.len().div_ceil(per).max(1);
        let page = self.claims_page.min(pages - 1);
        for (slot, index) in indices
            .iter()
            .copied()
            .skip(page * per)
            .take(per)
            .enumerate()
        {
            out.push(widget(
                [x, 104.0 + slot as f32 * 20.0, w, 18.0],
                &model.claim_rows[index].label,
                Some(Control::ClaimRow(index)),
                false,
            ));
        }
        out.push(widget(
            [x, height - 46.0, 24.0, 18.0],
            "←",
            Some(Control::ClaimsPrevious),
            false,
        ));
        out.push(widget(
            [x + 28.0, height - 46.0, w - 56.0, 18.0],
            localized!(
                self.language,
                "{} / {} · {} чанков",
                "{} / {} · {} chunks",
                page + 1,
                pages,
                indices.len()
            ),
            None,
            false,
        ));
        out.push(widget(
            [x + w - 24.0, height - 46.0, 24.0, 18.0],
            "→",
            Some(Control::ClaimsNext),
            false,
        ));
        out
    }
    fn settings_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        // Map and chat preferences live in their own tabs; Settings keeps what is mod-wide.
        let titles = match self.tab {
            Tab::Trading => vec![
                (0, self.language.text("Основное", "General")),
                (1, self.language.text("Панель", "Overlay")),
                (2, self.language.text("Обновления", "Updates")),
                (3, self.language.text("Прибыль", "Profit")),
                (4, self.language.text("Комиссии", "Fees")),
            ],
            Tab::Settings => vec![
                (0, self.language.text("Общее", "General")),
                (1, self.language.text("Связь", "Network")),
                (5, self.language.text("Список игроков", "Player list")),
                (6, self.language.text("Боковая панель", "Sidebar")),
            ],
            _ => Vec::new(),
        };
        // One row of categories when the labels fit, otherwise wrap into rows of three.
        let columns = if titles.len() as f32 * 104.0 <= w {
            titles.len().max(1)
        } else {
            3
        };
        let rows = titles.len().div_ceil(columns);
        let body_top = if rows == 0 {
            56.0
        } else {
            56.0 + rows as f32 * 22.0 + 4.0
        };
        for (i, (section, title)) in titles.into_iter().enumerate() {
            out.push(widget(
                [
                    x + (i % columns) as f32 * w / columns as f32,
                    56.0 + (i / columns) as f32 * 22.0,
                    w / columns as f32 - 3.0,
                    20.0,
                ],
                title,
                Some(if self.tab == Tab::Trading {
                    Control::TradingGroup(section)
                } else {
                    Control::SettingsTab(section)
                }),
                if self.tab == Tab::Trading {
                    self.trading_group == section
                } else {
                    self.settings_section == section
                },
            ));
        }
        let section = self.section();
        if self.tab == Tab::Claims && self.claims_section == ClaimsSection::List {
            // The claims list keeps its own filters and paging under the section selector.
            out.extend(
                self.claims_layout(model, x, w, 400.0, Vec::new())
                    .into_iter()
                    .filter(|w| matches!(w.control, Some(Control::ClaimsSection(_)))),
            );
            let list = self.claim_list_layout(model, x, w, height - CLAIMS_SELECTOR, Vec::new());
            out.extend(list.into_iter().map(|mut widget| {
                widget.rect[1] += CLAIMS_SELECTOR;
                widget
            }));
            return out;
        }
        let mut inner = match section {
            0 => {
                let rows = [
                    (
                        self.language
                            .text("Оформление интерфейса", "Interface appearance")
                            .to_owned(),
                        Control::Appearance,
                        false,
                        self.language.text(
                            "Цвет, прозрачность, эффекты и контраст",
                            "Accent, opacity, motion and contrast",
                        ),
                    ),
                    (
                        localized!(
                            self.language,
                            "Кто может гладить: {}",
                            "Who can pat you: {}",
                            model.pat_policy.label(self.language)
                        ),
                        Control::PatPolicy,
                        model.pat_policy != super::claim_borders_patting::Policy::Off,
                        self.language.text(
                            "Анимация у игроков с DraimHorizon через relay",
                            "Animation from DraimHorizon players over the relay",
                        ),
                    ),
                    (
                        localized!(
                            self.language,
                            "Уведомление о поглаживании: {}",
                            "Pat notification: {}",
                            self.on(model.pat_notify)
                        ),
                        Control::PatNotify,
                        model.pat_notify,
                        self.language.text(
                            "Строка над хотбаром, когда вас погладили",
                            "A line above the hotbar when someone pats you",
                        ),
                    ),
                ];
                // Hints show under the switches when every row and its hint fit.
                let detailed = height >= 54.0 + rows.len() as f32 * 52.0;
                let step = if detailed { 52.0 } else { 24.0 };
                let mut v = Vec::new();
                for (index, (label, control, selected, hint)) in rows.into_iter().enumerate() {
                    let y = 54.0 + index as f32 * step;
                    v.push(widget([x, y, w, 22.0], label, Some(control), selected));
                    if detailed {
                        let mut hint =
                            widget([x + 6.0, y + 26.0, w - 12.0, 14.0], hint, None, false);
                        hint.muted = true;
                        v.push(hint);
                    }
                }
                v
            }
            1 => {
                let mut copy = self.clone();
                copy.relay_setup = true;
                let mut v = copy.party_layout(model, w + 16.0, height - 30.0, Vec::new());
                for widget in &mut v {
                    widget.rect[0] += x - 8.0;
                }
                // Back returns from the Friends tab's relay page; Settings has its own tabs,
                // so the auto-connect switch takes the whole row.
                v.retain(|v| v.rect[1] < 212.0 && v.control != Some(Control::RelayBack));
                for widget in &mut v {
                    if widget.control == Some(Control::ToggleAutoRelay) {
                        widget.rect[0] = x;
                        widget.rect[2] = w;
                    }
                }
                v.push(widget(
                    [x, 212.0, w, 18.0],
                    localized!(
                        self.language,
                        "Автодоверие: {}",
                        "Auto trust: {}",
                        self.on(model.auto_trust)
                    ),
                    Some(Control::ToggleAutoTrust),
                    model.auto_trust,
                ));
                v
            }
            2 => self.claims_layout(model, x, w, 400.0, Vec::new()),
            3 => self.chat_layout(model, x, w, 400.0, Vec::new()),
            section => {
                let settings: Vec<_> = super::claim_borders_economy::SETTINGS
                    .iter()
                    .filter(|setting| match section {
                        4 if self.tab == Tab::Trading => setting.group == self.trading_group,
                        4 => setting.group <= 4,
                        5 => setting.group == 6,
                        _ => setting.group == 5,
                    })
                    .collect();
                let reserve = if self.tab == Tab::Trading { 82.0 } else { 56.0 };
                let per = (((height - body_top - reserve) / 22.0).floor() as usize).max(1);
                let pages = settings.len().div_ceil(per).max(1);
                let page = self.settings_page.min(pages - 1);
                for (i, setting) in settings.into_iter().skip(page * per).take(per).enumerate() {
                    let y = body_top + i as f32 * 22.0;
                    let label = self.language.text(setting.label, setting.label_en);
                    let value = model.economy_preferences.get(setting.key);
                    let shown = setting.value_label(value, self.language);
                    if setting.is_toggle() || setting.is_choice() {
                        out.push(widget(
                            [x, y, w, 20.0],
                            format!("{label}: {shown}"),
                            Some(if setting.is_toggle() {
                                Control::EconomySetting(setting.key, 1)
                            } else {
                                Control::EconomyChoice(setting.key)
                            }),
                            setting.is_toggle() && value != 0,
                        ));
                        continue;
                    }
                    let mut row = widget([x, y, w, 20.0], label, None, false);
                    row.row = true;
                    out.push(row);
                    let mut readout =
                        widget([x + w - 134.0, y + 2.0, 84.0, 16.0], shown, None, false);
                    readout.readout = true;
                    out.push(readout);
                    out.push(widget(
                        [x + w - 46.0, y, 22.0, 20.0],
                        "−",
                        Some(Control::EconomySetting(setting.key, -1)),
                        false,
                    ));
                    out.push(widget(
                        [x + w - 22.0, y, 22.0, 20.0],
                        "+",
                        Some(Control::EconomySetting(setting.key, 1)),
                        false,
                    ));
                }
                if self.tab == Tab::Trading {
                    out.push(widget(
                        [x, height - 74.0, w, 22.0],
                        self.language
                            .text("Открыть торговый кабинет", "Open trading workspace"),
                        Some(Control::Economy),
                        false,
                    ));
                }
                if pages > 1 {
                    out.push(widget(
                        [x, height - 48.0, w / 2.0 - 3.0, 18.0],
                        localized!(
                            self.language,
                            "Назад · {} / {}",
                            "Back · {} / {}",
                            page + 1,
                            pages
                        ),
                        Some(Control::SettingsPage(-1)),
                        false,
                    ));
                    out.push(widget(
                        [x + w / 2.0, height - 48.0, w / 2.0, 18.0],
                        self.language.text("Далее", "Next"),
                        Some(Control::SettingsPage(1)),
                        false,
                    ));
                }
                return out;
            }
        };
        // Keep nested section selectors visible, and paginate rows instead of making text and
        // hit targets microscopic on small GUI sizes. Fields and actions stay in their rows.
        let mut selectors = Vec::new();
        inner.retain(|widget| {
            if matches!(
                widget.control,
                Some(Control::ChatSection(_) | Control::ClaimsSection(_))
            ) {
                selectors.push(widget.clone());
                false
            } else {
                true
            }
        });
        let content_top = body_top + if selectors.is_empty() { 0.0 } else { 24.0 };
        for mut widget in selectors {
            widget.rect[1] = body_top;
            out.push(widget);
        }
        inner.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
        let available = (height - content_top - 52.0).max(22.0);
        let mut pages: Vec<Vec<Widget>> = vec![Vec::new()];
        let mut start = inner.first().map_or(0.0, |widget| widget.rect[1]);
        let mut row = 0;
        while row < inner.len() {
            let y = inner[row].rect[1];
            let end = (row + 1..inner.len())
                .find(|&i| inner[i].rect[1] != y)
                .unwrap_or(inner.len());
            let bottom = inner[row..end]
                .iter()
                .map(|widget| y + widget.rect[3])
                .fold(y, f32::max);
            if bottom - start > available && !pages.last().unwrap().is_empty() {
                pages.push(Vec::new());
                start = y;
            }
            for widget in &inner[row..end] {
                let mut widget = widget.clone();
                widget.rect[1] = content_top + y - start;
                pages.last_mut().unwrap().push(widget);
            }
            row = end;
        }
        let page = self
            .focus
            .and_then(|field| {
                pages.iter().position(|page| {
                    page.iter()
                        .any(|widget| widget.control == Some(Control::Field(field)))
                })
            })
            .unwrap_or_else(|| self.settings_page.min(pages.len() - 1));
        out.extend(pages[page].iter().cloned());
        if pages.len() > 1 {
            out.push(widget(
                [x, height - 48.0, w / 2.0 - 3.0, 20.0],
                localized!(
                    self.language,
                    "Назад · {} / {}",
                    "Back · {} / {}",
                    page + 1,
                    pages.len()
                ),
                Some(Control::SettingsContentPage(page.saturating_sub(1))),
                false,
            ));
            out.push(widget(
                [x + w / 2.0, height - 48.0, w / 2.0, 20.0],
                self.language.text("Далее", "Next"),
                Some(Control::SettingsContentPage(
                    (page + 1).min(pages.len() - 1),
                )),
                false,
            ));
        }
        out
    }
    fn claims_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        for (i, (section, label)) in [
            (ClaimsSection::List, self.language.text("Приваты", "Claims")),
            (ClaimsSection::Map, self.language.text("Карта", "Map")),
            (
                ClaimsSection::Borders,
                self.language.text("Границы", "Borders"),
            ),
            (
                ClaimsSection::Colours,
                self.language.text("Цвета", "Colors"),
            ),
            (
                ClaimsSection::Storage,
                self.language.text("Память", "Storage"),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            out.push(widget(
                [x + i as f32 * w / 5.0, 56.0, w / 5.0 - 3.0, 18.0],
                label,
                Some(Control::ClaimsSection(section)),
                self.claims_section == section,
            ));
        }
        let p = model.map_preferences;
        let v = &model.claims;
        let pair = |a: String, ca: Control, b: String, cb: Control| vec![(a, ca), (b, cb)];
        let adjust = |name: &str, value: String, a: Control, b: Control| {
            pair(
                format!("{name} − {value}"),
                a,
                format!("{name} + {value}"),
                b,
            )
        };
        let rows = match self.claims_section {
            ClaimsSection::Map => vec![
                pair(
                    self.language.text("Открыть карту", "Open map").into(),
                    Control::OpenMap,
                    self.language
                        .text("Обновить /claims", "Refresh /claims")
                        .into(),
                    Control::Refresh,
                ),
                pair(
                    localized!(
                        self.language,
                        "Миникарта: {}",
                        "Minimap: {}",
                        self.on(p.minimap)
                    ),
                    Control::MapToggle,
                    localized!(
                        self.language,
                        "Угол: {}",
                        "Corner: {}",
                        [
                            self.language.text("Слева ↑", "Top left"),
                            self.language.text("Справа ↑", "Top right"),
                            self.language.text("Слева ↓", "Bottom left"),
                            self.language.text("Справа ↓", "Bottom right")
                        ][p.corner as usize]
                    ),
                    Control::MapCorner,
                ),
                adjust(
                    self.language.text("Размер", "Size"),
                    p.size.to_string(),
                    Control::MapAdjust(MapOption::Size, -1),
                    Control::MapAdjust(MapOption::Size, 1),
                ),
                adjust(
                    self.language.text("Блоков/пикс.", "Blocks/pixel"),
                    format!("{:.1}", p.zoom),
                    Control::MapAdjust(MapOption::Zoom, -1),
                    Control::MapAdjust(MapOption::Zoom, 1),
                ),
                pair(
                    localized!(
                        self.language,
                        "Рельеф: {}",
                        "Terrain: {}",
                        p.layer.label_in(self.language)
                    ),
                    Control::MapLayer,
                    localized!(
                        self.language,
                        "Метки: {}",
                        "Waypoints: {}",
                        self.on(p.marks)
                    ),
                    Control::MapMarks,
                ),
                pair(
                    localized!(
                        self.language,
                        "Сетка чанков: {}",
                        "Chunk grid: {}",
                        self.on(p.grid)
                    ),
                    Control::MapGrid,
                    localized!(
                        self.language,
                        "Координаты: {}",
                        "Coordinates: {}",
                        self.on(p.coordinates)
                    ),
                    Control::MapCoordinates,
                ),
                pair(
                    localized!(self.language, "Тени: {}", "Shading: {}", self.on(p.shading)),
                    Control::MapShading,
                    localized!(
                        self.language,
                        "Мобы: {}",
                        "Mobs: {}",
                        [
                            self.language.text("выкл.", "off"),
                            self.language.text("все", "all"),
                            self.language.text("опасные", "hostile")
                        ][p.mobs as usize]
                    ),
                    Control::MapMobs,
                ),
                vec![(
                    self.language
                        .text("Сбросить настройки карты", "Reset map settings")
                        .into(),
                    Control::MapReset,
                )],
            ],
            ClaimsSection::Storage => vec![
                vec![(
                    self.language
                        .text("Сбросить кеш приватов игроков", "Clear player claims cache")
                        .into(),
                    Control::ClearClaimCache,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Запись карты: {}",
                        "Record map: {}",
                        self.on(p.remember)
                    ),
                    Control::MapRemember,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Атлас мира: {} / 8",
                        "World atlas: {} / 8",
                        p.profile + 1
                    ),
                    Control::MapProfile,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Скрывать ответ /claim info: {}",
                        "Hide /claim info replies: {}",
                        self.on(model.hide_claim_info)
                    ),
                    Control::HideClaimInfo,
                )],
            ],
            ClaimsSection::Borders => vec![
                pair(
                    localized!(
                        self.language,
                        "Границы 3D: {}",
                        "3D borders: {}",
                        self.on(v.enabled)
                    ),
                    Control::BordersEnabled,
                    localized!(
                        self.language,
                        "Сквозь блоки: {}",
                        "Through blocks: {}",
                        self.on(v.through_walls)
                    ),
                    Control::ThroughWalls,
                ),
                pair(
                    localized!(
                        self.language,
                        "Свои 3D: {}",
                        "Own 3D: {}",
                        self.on(v.own_visible)
                    ),
                    Control::OwnVisible,
                    localized!(
                        self.language,
                        "Чужие приваты 3D: {}",
                        "Other claims in 3D: {}",
                        self.on(v.friends_visible)
                    ),
                    Control::FriendsVisible,
                ),
                adjust(
                    self.language.text("Дальность", "Distance"),
                    format!("{:.0}", v.distance),
                    Control::BorderAdjust(BorderOption::Distance, -1),
                    Control::BorderAdjust(BorderOption::Distance, 1),
                ),
                adjust(
                    self.language.text("Высота", "Height"),
                    if v.height >= 384.0 {
                        self.language.text("весь мир", "whole world").into()
                    } else {
                        format!("±{:.0}", v.height / 2.0)
                    },
                    Control::BorderAdjust(BorderOption::Height, -1),
                    Control::BorderAdjust(BorderOption::Height, 1),
                ),
                adjust(
                    self.language.text("Толщина", "Thickness"),
                    format!("{:.0}", v.line_width),
                    Control::BorderAdjust(BorderOption::Width, -1),
                    Control::BorderAdjust(BorderOption::Width, 1),
                ),
                adjust(
                    self.language.text("Непрозрачность", "Opacity"),
                    format!("{}%", (v.opacity * 100.0).round() as u8),
                    Control::BorderAdjust(BorderOption::Opacity, -1),
                    Control::BorderAdjust(BorderOption::Opacity, 1),
                ),
                pair(
                    localized!(
                        self.language,
                        "Шаг сетки: {}",
                        "Grid spacing: {}",
                        if p.grid_step == 0 {
                            self.language.text("только контур", "outline only").into()
                        } else {
                            p.grid_step.to_string()
                        }
                    ),
                    Control::BorderGrid,
                    self.language.text("Сбросить 3D", "Reset 3D").into(),
                    Control::BorderReset,
                ),
            ],
            ClaimsSection::Colours => vec![
                pair(
                    localized!(
                        self.language,
                        "Свои на карте: {}",
                        "Own claims on map: {}",
                        self.on(p.own)
                    ),
                    Control::MapOwn,
                    localized!(
                        self.language,
                        "Игроки на карте: {}",
                        "Players on map: {}",
                        self.on(p.friends)
                    ),
                    Control::MapFriends,
                ),
                vec![(
                    localized!(self.language, "Свои: {}", "Own: {}", self.own_claim_color),
                    Control::Field(Field::OwnClaimColor),
                )],
                vec![(
                    localized!(
                        self.language,
                        "Друзья: {}",
                        "Friends: {}",
                        self.friend_claim_color
                    ),
                    Control::Field(Field::FriendClaimColor),
                )],
                vec![(
                    self.language
                        .text("Применить цвета #RRGGBB", "Apply colors #RRGGBB")
                        .into(),
                    Control::ApplyClaimColours,
                )],
                adjust(
                    self.language.text("Заливка карты", "Map fill"),
                    format!("{}%", (p.fill * 100.0).round() as u8),
                    Control::MapAdjust(MapOption::Fill, -1),
                    Control::MapAdjust(MapOption::Fill, 1),
                ),
                adjust(
                    self.language.text("Контур карты", "Map outline"),
                    p.outline.to_string(),
                    Control::MapAdjust(MapOption::Outline, -1),
                    Control::MapAdjust(MapOption::Outline, 1),
                ),
                vec![(
                    localized!(
                        self.language,
                        "Подписи владельцев: {}",
                        "Owner labels: {}",
                        self.on(p.labels)
                    ),
                    Control::MapLabels,
                )],
            ],
            // Drawn by `claim_list_layout` under the same selector.
            ClaimsSection::List => return out,
        };
        if self.claims_section == ClaimsSection::Storage {
            for (i, text) in [
                self.language.text(
                    "Сохраняется местность рядом с игроком.",
                    "Records terrain near the player.",
                ),
                self.language.text(
                    "Серверы, аккаунты и измерения разделены.",
                    "Servers, accounts and dimensions are stored separately.",
                ),
                self.language.text(
                    "Другой мир на том же сервере? Выбери атлас.",
                    "Different world on the same server? Choose an atlas.",
                ),
                self.language.text(
                    "Смена атласа сохраняет предыдущую карту.",
                    "Switching atlases keeps the previous map.",
                ),
                self.language.text(
                    "Выключение записи не удаляет файлы.",
                    "Turning off recording keeps existing files.",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                // The notes sit under the rows and are left out where they would run into the
                // footer buttons.
                let y = 172.0 + i as f32 * 12.0;
                if y + 10.0 > height - 26.0 {
                    break;
                }
                out.push(widget([x, y, w, 10.0], text, None, false));
            }
        }
        let step = ((height - 88.0) / rows.len() as f32).clamp(12.0, 20.0);
        for (i, row) in rows.into_iter().enumerate() {
            let n = row.len();
            for (j, (label, control)) in row.into_iter().enumerate() {
                out.push(widget(
                    [
                        x + j as f32 * w / n as f32,
                        80.0 + i as f32 * step,
                        w / n as f32 - 3.0,
                        step - 2.0,
                    ],
                    label,
                    Some(control),
                    self.focus.is_some()
                        && matches!(control,Control::Field(f) if self.focus==Some(f)),
                ));
            }
        }
        out
    }
    fn chat_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        for (i, (section, label)) in [
            (
                ChatSection::Appearance,
                self.language.text("Вид / позиция", "Style / position"),
            ),
            (
                ChatSection::Notifications,
                self.language.text("Уведомления", "Notifications"),
            ),
            (
                ChatSection::Spam,
                self.language.text("Антиспам", "Anti-spam"),
            ),
            (ChatSection::DeepL, "DeepL"),
        ]
        .into_iter()
        .enumerate()
        {
            out.push(widget(
                [x + i as f32 * w / 4.0, 56.0, w / 4.0 - 3.0, 18.0],
                label,
                Some(Control::ChatSection(section)),
                self.chat_section == section,
            ));
        }
        if self.chat_section == ChatSection::DeepL {
            let language = self.language;
            let masked = "*".repeat(self.deepl_key.len());
            let status = if !self.notice.is_empty() {
                &self.notice
            } else if model.deepl_configured {
                language.text("Ключ сохранён", "Key saved")
            } else {
                language.text("Ключ не настроен", "No key configured")
            };
            out.extend([
                widget(
                    [x, 80.0, w, 18.0],
                    language.text(
                        "DeepL используется при сбое Google",
                        "DeepL is used when Google fails",
                    ),
                    None,
                    false,
                ),
                widget(
                    [x, 102.0, w, 20.0],
                    if masked.is_empty() {
                        language
                            .text("Вставь ключ DeepL", "Paste your DeepL key")
                            .into()
                    } else {
                        masked
                    },
                    Some(Control::Field(Field::DeepLKey)),
                    self.focus == Some(Field::DeepLKey),
                ),
                widget(
                    [x, 126.0, w / 2.0 - 3.0, 20.0],
                    language.text("Сохранить", "Save"),
                    Some(Control::SaveDeepLKey),
                    false,
                ),
                widget(
                    [x + w / 2.0, 126.0, w / 2.0, 20.0],
                    language.text("Удалить ключ", "Remove key"),
                    Some(Control::RemoveDeepLKey),
                    false,
                ),
                widget([x, 151.0, w, 16.0], status, None, false),
                widget([x, 169.0, w, 16.0], &model.status, None, false),
            ]);
            return out;
        }
        let p = model.chat_preferences;
        let pair = |field: ChatOption, name: &str, value: String| {
            vec![
                (
                    format!("{name} − {value}"),
                    Control::ChatAdjust(field, -1),
                    false,
                ),
                (
                    format!("{name} + {value}"),
                    Control::ChatAdjust(field, 1),
                    false,
                ),
            ]
        };
        let rows = match self.chat_section {
            ChatSection::DeepL => unreachable!("DeepL has a separate editor"),
            ChatSection::Appearance => vec![
                vec![
                    (
                        localized!(
                            self.language,
                            "Чат: {}",
                            "Chat: {}",
                            self.on(model.chat_modern)
                        ),
                        Control::ChatModern,
                        model.chat_modern,
                    ),
                    (
                        localized!(
                            self.language,
                            "Перевод входящих: {}",
                            "Incoming translation: {}",
                            self.on(model.chat_translate)
                        ),
                        Control::ChatTranslate,
                        model.chat_translate,
                    ),
                ],
                vec![(
                    self.outgoing_label(model.chat_outgoing),
                    Control::ChatOutgoing,
                    model.chat_outgoing,
                )],
                vec![(
                    if p.original_first {
                        self.language.text(
                            "Чат: оригинал, с Alt: перевод",
                            "Chat: original, with Alt: translation",
                        )
                    } else {
                        self.language.text(
                            "Чат: перевод, с Alt: оригинал",
                            "Chat: translation, with Alt: original",
                        )
                    }
                    .into(),
                    Control::ChatOriginalFirst,
                    p.original_first,
                )],
                pair(
                    ChatOption::Width,
                    self.language.text("Ширина", "Width"),
                    p.width.to_string(),
                ),
                pair(
                    ChatOption::Height,
                    self.language.text("Высота", "Height"),
                    p.height.to_string(),
                ),
                pair(
                    ChatOption::Scale,
                    self.language.text("Масштаб", "Scale"),
                    format!("{}%", (p.scale * 100.0).round() as u16),
                ),
                vec![(
                    localized!(
                        self.language,
                        "Компактные сообщения: {}",
                        "Compact messages: {}",
                        self.on(p.compact_messages)
                    ),
                    Control::ChatCompactMessages,
                    p.compact_messages,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Положение: {}",
                        "Position: {}",
                        p.placement.label_in(self.language)
                    ),
                    Control::ChatPlacement,
                    false,
                )],
                pair(
                    ChatOption::OffsetX,
                    self.language.text("Сдвиг X", "X offset"),
                    p.offset_x.to_string(),
                ),
                pair(
                    ChatOption::OffsetY,
                    self.language.text("Сдвиг Y", "Y offset"),
                    p.offset_y.to_string(),
                ),
                vec![(
                    localized!(
                        self.language,
                        "Глобальный чат: {}",
                        "Global chat: {}",
                        if p.hide_global {
                            self.language
                                .text("выкл (только друзья)", "off (friends only)")
                        } else {
                            self.language.text("вкл", "on")
                        }
                    ),
                    Control::ChatGlobal,
                    p.hide_global,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Цвет командного чата: #{:06X}",
                        "Team chat colour: #{:06X}",
                        p.team_color
                    ),
                    Control::ChatTeamColor,
                    false,
                )],
            ],
            ChatSection::Notifications => vec![
                vec![(
                    localized!(
                        self.language,
                        "Вид: {}",
                        "Style: {}",
                        p.notifications.label_in(self.language)
                    ),
                    Control::ChatStyle,
                    false,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Входы / выходы: {}",
                        "Joins / leaves: {}",
                        self.on(p.presence)
                    ),
                    Control::ChatPresence,
                    p.presence,
                )],
                vec![(
                    localized!(
                        self.language,
                        "Формат входов: {}",
                        "Presence view: {}",
                        p.presence_style.label_in(self.language)
                    ),
                    Control::ChatPresenceStyle,
                    false,
                )],
                vec![(
                    localized!(self.language, "Смерти: {}", "Deaths: {}", self.on(p.deaths)),
                    Control::ChatDeaths,
                    p.deaths,
                )],
                pair(
                    ChatOption::Duration,
                    self.language.text("Время", "Duration"),
                    localized!(self.language, "{} с", "{} s", p.duration),
                ),
                pair(
                    ChatOption::Opacity,
                    self.language.text("Фон", "Background"),
                    format!("{}%", (p.opacity * 100.0).round() as u16),
                ),
                pair(
                    ChatOption::EventWidth,
                    self.language.text("Ширина событий", "Event width"),
                    p.event_width.to_string(),
                ),
            ],
            ChatSection::Priority => vec![
                vec![(
                    localized!(self.language, "Ник: {}", "Name: {}", self.priority_name),
                    Control::Field(Field::PriorityName),
                    self.focus == Some(Field::PriorityName),
                )],
                vec![(
                    localized!(self.language, "Цвет: {}", "Color: {}", self.priority_color),
                    Control::Field(Field::PriorityColor),
                    self.focus == Some(Field::PriorityColor),
                )],
                vec![(
                    localized!(
                        self.language,
                        "Закреплять сверху: {}",
                        "Pin to top: {}",
                        self.on(self.priority_pinned)
                    ),
                    Control::PriorityPin,
                    self.priority_pinned,
                )],
                vec![
                    (
                        self.language.text("Сохранить игрока", "Save player").into(),
                        Control::PrioritySave,
                        false,
                    ),
                    (
                        self.language.text("Удалить правило", "Remove rule").into(),
                        Control::PriorityRemove,
                        false,
                    ),
                    (
                        self.language.text("Следующий", "Next").into(),
                        Control::PriorityNext,
                        false,
                    ),
                ],
                vec![
                    (
                        self.language
                            .text("Друзья: всегда важные", "Friends: always important")
                            .into(),
                        Control::PriorityFriends,
                        model.priority.friends,
                    ),
                    (
                        localized!(
                            self.language,
                            "Верхняя лента: {}",
                            "Pinned feed: {}",
                            self.on(model.priority.tray)
                        ),
                        Control::PriorityTray,
                        model.priority.tray,
                    ),
                ],
                vec![
                    (
                        localized!(
                            self.language,
                            "Время − {}с",
                            "Duration − {}s",
                            model.priority.seconds
                        ),
                        Control::PriorityTime(-1),
                        false,
                    ),
                    (
                        self.language.text("Время +", "Duration +").into(),
                        Control::PriorityTime(1),
                        false,
                    ),
                ],
                vec![
                    (
                        localized!(
                            self.language,
                            "Строк − {}",
                            "Rows − {}",
                            model.priority.rows
                        ),
                        Control::PriorityRows(-1),
                        false,
                    ),
                    (
                        localized!(
                            self.language,
                            "Строк + · правил {}",
                            "Rows + · {} rules",
                            model.priority.rules.len()
                        ),
                        Control::PriorityRows(1),
                        false,
                    ),
                ],
            ],
            ChatSection::Spam => vec![
                vec![(
                    localized!(
                        self.language,
                        "Режим: {}",
                        "Mode: {}",
                        p.repeats.label_in(self.language)
                    ),
                    Control::ChatRepeats,
                    false,
                )],
                pair(
                    ChatOption::RepeatWindow,
                    self.language.text("Интервал", "Interval"),
                    localized!(self.language, "{} с", "{} s", p.repeat_window),
                ),
                vec![(
                    localized!(
                        self.language,
                        "Игнорировать префикс: {} симв.",
                        "Ignore prefix: {} chars",
                        p.ignore_prefix
                    ),
                    Control::ChatPrefix,
                    false,
                )],
            ],
        };
        let step = ((height - 88.0) / rows.len() as f32).clamp(12.0, 20.0);
        for (i, row) in rows.into_iter().enumerate() {
            let n = row.len();
            for (j, (label, control, selected)) in row.into_iter().enumerate() {
                out.push(widget(
                    [
                        x + j as f32 * w / n as f32,
                        80.0 + i as f32 * step,
                        w / n as f32 - 3.0,
                        step - 2.0,
                    ],
                    label,
                    Some(control),
                    selected,
                ));
            }
        }
        if self.chat_section == ChatSection::Spam {
            out.push(widget(
                [x, 206.0, w - 3.0, 18.0],
                self.language
                    .text("Сбросить настройки чата", "Reset chat settings"),
                Some(Control::ChatReset),
                false,
            ));
            for (i, label) in [
                self.language.text(
                    "Одинаковые сообщения одного автора → ×N",
                    "Repeated messages from one author → ×N",
                ),
                self.language.text(
                    "ЛКМ по сообщению: оригинал / перевод",
                    "Left-click a message to switch original / translation",
                ),
                self.language.text(
                    "Префикс 10 / 11 — для времени [12:34:56]",
                    "Use a 10/11 character prefix for timestamps like [12:34:56]",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                out.push(widget(
                    [x, 146.0 + i as f32 * 20.0, w, 18.0],
                    label,
                    None,
                    false,
                ));
            }
        }
        out
    }

    fn experimental_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        // Ore highlighting is the remaining experimental page.
        out.push(widget(
            [x, 56.0, w, 20.0],
            self.language.text("Руды", "Ores"),
            Some(Control::ExperimentalTab(ExperimentalSection::Ores)),
            true,
        ));

        let p = model.experimental;
        for (index, (label, control, on)) in [
            (
                localized!(
                    self.language,
                    "Разрешить подсветку: {}",
                    "Allow highlighting: {}",
                    if p.allowed {
                        self.language.text("вкл.", "on")
                    } else {
                        self.language.text("выкл.", "off")
                    }
                ),
                Control::ExperimentalAllowed,
                p.allowed,
            ),
            (
                localized!(
                    self.language,
                    "Источник: {}",
                    "Source: {}",
                    if p.prediction {
                        self.language
                            .text("ПРОГНОЗ сида SMP", "SMP seed prediction")
                    } else {
                        self.language.text("загруженные чанки", "loaded chunks")
                    }
                ),
                Control::ExperimentalSource,
                p.prediction,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let step = ((height - 132.0) / 5.0).clamp(16.0, 28.0);
            let y = 82.0 + index as f32 * step;
            out.push(widget(
                [x, y, w, (step - 2.0).min(22.0)],
                label,
                Some(control),
                on,
            ));
        }
        // One icon tile per ore, toggled like the seed map filters; the name is the tooltip.
        let step = ((height - 132.0) / 5.0).clamp(16.0, 28.0);
        let range_y = 82.0 + 2.0 * step;
        let range_w = (w - 8.0) / 3.0;
        for (radius, label) in [
            self.language.text("1 чанк", "1 chunk"),
            "3x3",
            self.language.text("5x5 (тяжело)", "5x5 (heavy)"),
        ]
        .into_iter()
        .enumerate()
        {
            out.push(widget(
                [
                    x + radius as f32 * (range_w + 4.0),
                    range_y,
                    range_w,
                    (step - 2.0).min(22.0),
                ],
                label,
                Some(Control::ExperimentalRange(radius as u8)),
                p.prediction_radius == radius as u8,
            ));
        }
        let top = 82.0 + 3.0 * step;
        let count = experimental::ORES.len();
        let tile = ((w + 2.0) / count as f32 - 2.0)
            .min(height - 52.0 - top)
            .clamp(16.0, 26.0);
        for (kind, ore) in experimental::ORES.iter().enumerate() {
            out.push(widget(
                [x + kind as f32 * (tile + 2.0), top, tile, tile],
                self.language.text(ore.label, ore.label_en),
                Some(Control::ExperimentalOreToggle(kind as u8)),
                p.includes(kind),
            ));
        }

        out.push(widget(
            [x, height - 48.0, w, 14.0],
            self.language.text(
                "O — включить/выключить · после входа всегда выключено",
                "O toggles highlighting · off after joining",
            ),
            None,
            false,
        ));
        out.push(widget(
            [x, height - 30.0, w, 14.0],
            &model.experimental_status,
            None,
            false,
        ));
        out
    }
    fn auto_eat_food_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        out.push(widget(
            [x, 84.0, w, 20.0],
            localized!(
                self.language,
                "Назад · Разрешённая еда: {}",
                "Back · Allowed foods: {}",
                model.auto_eat_foods.len()
            ),
            Some(Control::AutoEatFoods),
            false,
        ));
        out.push(widget(
            [x, 108.0, w, 14.0],
            self.language.text(
                "Выберите еду; пустой список запрещает всё",
                "Select foods; an empty list allows nothing",
            ),
            None,
            false,
        ));
        // Same square item tiles and spacing as the mining target filter.
        let tile = 22.0;
        let cols = (((w + 2.0) / (tile + 2.0)).floor() as usize).max(1);
        let rows = (((height - 66.0 - 128.0) / (tile + 2.0)).floor() as usize).max(1);
        let per = rows * cols;
        let pages = model.auto_eat_options.len().div_ceil(per).max(1);
        let page = self.auto_eat_food_page.min(pages - 1);
        let half = (w - 4.0) * 0.5;
        for (i, (item, name, nutrition)) in model
            .auto_eat_options
            .iter()
            .enumerate()
            .skip(page * per)
            .take(per)
        {
            let at = i - page * per;
            out.push(widget(
                [
                    x + (at % cols) as f32 * (tile + 2.0),
                    128.0 + (at / cols) as f32 * (tile + 2.0),
                    tile,
                    tile,
                ],
                format!("{name} (+{nutrition})"),
                Some(Control::AutoEatFood(i)),
                model.auto_eat_foods.contains(item),
            ));
        }
        for (column, target, label) in [
            (
                0,
                page.saturating_sub(1),
                localized!(
                    self.language,
                    "Назад · {} / {}",
                    "Previous · {} / {}",
                    page + 1,
                    pages
                ),
            ),
            (
                1,
                (page + 1).min(pages - 1),
                self.language.text("Далее", "Next").into(),
            ),
        ] {
            out.push(widget(
                [x + column as f32 * (half + 4.0), height - 48.0, half, 20.0],
                label,
                Some(Control::AutoEatFoodPage(target)),
                false,
            ));
        }
        out
    }
    /// The rows of one Helpers category, grouped so that a switch and the choices that depend
    /// on it stay together: each inner list is a parent followed by its children.
    fn helper_blocks(&self, model: &ViewModel) -> Vec<Vec<HelperRow>> {
        let language = self.language;
        let state = |on: bool| {
            if on {
                language.text("вкл", "on")
            } else {
                language.text("выкл", "off")
            }
        };
        let toggle = |label: String, control, on, hint: &str| HelperRow::Toggle {
            label,
            control,
            on,
            hint: hint.to_owned(),
            parent: None,
        };
        // A choice that depends on a switch above it. Its own on/off state is shown like any
        // switch; while that parent is off it is idle (still savable) and says what it needs.
        let child = |label: &str,
                     control,
                     on,
                     hint: &str,
                     parent: bool,
                     needs: &'static str,
                     needs_en: &'static str| HelperRow::Toggle {
            label: if parent {
                format!("{label}: {}", state(on))
            } else {
                format!(
                    "{label} · {}: {}",
                    language.text(needs, needs_en),
                    state(on)
                )
            },
            control,
            on,
            hint: hint.to_owned(),
            parent: Some(parent),
        };
        let helper = |helper: Helper| model.helpers[helper.index()];
        match self.helper_category {
            HelperCategory::Survival => vec![
                vec![
                    toggle(
                        localized!(language, "Авто-еда: {}", "Auto Eat: {}", state(model.auto_eat)),
                        Control::AutoEat,
                        model.auto_eat,
                        if model.auto_eat && !model.experiments_accepted {
                            // On by default, but it only acts once the warning is accepted.
                            language.text(
                                "Не ест без согласия на эксперименты; еду можно выбрать заранее",
                                "Won't eat until you accept the experimental warning; foods can be chosen now",
                            )
                        } else {
                            language.text(
                                "Только выбранная еда, без потери очков голода",
                                "Only selected foods, without wasting hunger points",
                            )
                        },
                    ),
                    HelperRow::Toggle {
                        label: localized!(
                            language,
                            "Разрешённая еда: {}",
                            "Allowed foods: {}",
                            model.auto_eat_foods.len()
                        ),
                        control: Control::AutoEatFoods,
                        on: !model.auto_eat_foods.is_empty(),
                        hint: language
                            .text(
                                "Выберите, что может есть авто-еда",
                                "Choose which foods Auto Eat may consume",
                            )
                            .to_owned(),
                        parent: Some(true),
                    },
                    child(
                        language.text("Есть для лечения", "Eat to heal"),
                        Control::AutoEatToHeal,
                        model.auto_eat_to_heal,
                        language.text(
                            "Если здоровье не полное, еда ест и с излишком голода; без мгновенного лечения",
                            "While injured, eats even if hunger overfills; no instant healing",
                        ),
                        model.auto_eat,
                        "нужна Авто-еда",
                        "needs Auto Eat",
                    ),
                ],
                vec![toggle(
                    localized!(
                        language,
                        "Авто-тотем: {}",
                        "Auto Totem: {}",
                        state(helper(Helper::Totem))
                    ),
                    Control::Helper(Helper::Totem),
                    helper(Helper::Totem),
                    language.text(
                        "Пустая вторая рука: тотем берётся из инвентаря",
                        "Empty off hand: a totem is taken from the inventory",
                    ),
                )],
                vec![toggle(
                    localized!(
                        language,
                        "Защита светящихся ягод: {}",
                        "Protect glow berry vines: {}",
                        state(model.protect_glow_berries)
                    ),
                    Control::ProtectGlowBerries,
                    model.protect_glow_berries,
                    language.text(
                        "Не ломать лианы и не собирать ягоды; приседайте для обхода",
                        "Prevent breaking vines and harvesting berries; sneak to bypass",
                    ),
                )],
                vec![toggle(
                    localized!(
                        language,
                        "Показывать невидимых (риск бана): {}",
                        "Show invisible entities (ban risk): {}",
                        state(model.show_invisible_entities)
                    ),
                    Control::ShowInvisibleEntities,
                    model.show_invisible_entities,
                    if model.show_invisible_entities && !model.experiments_accepted {
                        language.text(
                            "Не работает без согласия на эксперименты; на серверах возможен бан",
                            "Inactive without experimental consent; servers may ban this feature",
                        )
                    } else {
                        language.text(
                            "Требует согласия на эксперименты; на серверах возможен бан",
                            "Requires experimental consent; servers may ban this feature",
                        )
                    },
                )],
            ],
            HelperCategory::Gear => vec![
                vec![toggle(
                    localized!(
                        language,
                        "Авто-пополнение: {}",
                        "Auto Fill: {}",
                        state(helper(Helper::Fill))
                    ),
                    Control::Helper(Helper::Fill),
                    helper(Helper::Fill),
                    language.text(
                        "Стак закончился: тот же предмет встаёт в тот же слот",
                        "A stack ran out: the same item goes into the same slot",
                    ),
                )],
                vec![
                    toggle(
                        localized!(
                            language,
                            "Авто-инструменты: {}",
                            "Auto Tools: {}",
                            state(helper(Helper::Tools))
                        ),
                        Control::Helper(Helper::Tools),
                        helper(Helper::Tools),
                        language.text(
                            "Для ломаемого блока берётся нужный инструмент",
                            "The right tool is picked for the block being broken",
                        ),
                    ),
                    child(
                        language.text(
                            "Только с инструментом в руке",
                            "Trigger only when holding tool",
                        ),
                        Control::AutoToolsOnlyHolding,
                        model.auto_tools_only_holding,
                        language.text(
                            "Только кирка, топор или лопата в основной руке",
                            "Only a pickaxe, axe or shovel in the main hand qualifies",
                        ),
                        helper(Helper::Tools),
                        "нужны Авто-инстр.",
                        "needs Auto Tools",
                    ),
                    child(
                        language.text("Разрешить из инвентаря", "Allow from inventory"),
                        Control::AutoToolsFromInventory,
                        model.auto_tools_from_inventory,
                        language.text(
                            "Выкл: только хотбар. Вкл: инструмент из инвентаря меняется в хотбар",
                            "Off: hotbar only. On: an inventory tool is swapped into the hotbar",
                        ),
                        helper(Helper::Tools),
                        "нужны Авто-инстр.",
                        "needs Auto Tools",
                    ),
                ],
                vec![toggle(
                    localized!(
                        language,
                        "Содержимое шалкеров: {}",
                        "Shulker preview: {}",
                        state(model.shulker_peek)
                    ),
                    Control::ToggleShulkerPeek,
                    model.shulker_peek,
                    language.text(
                        "Показывать предметы шалкера в подсказке",
                        "Show the items inside a shulker in its tooltip",
                    ),
                )],
            ],
            HelperCategory::AutoClick => {
                let mut blocks = self.control_rows(model);
                blocks.push(vec![toggle(
                    localized!(
                        language,
                        "Авто-реконнект: {}",
                        "Auto reconnect: {}",
                        state(model.auto_reconnect)
                    ),
                    Control::ToggleReconnect,
                    model.auto_reconnect,
                    language.text(
                        "Вернуться на сервер после потери соединения",
                        "Rejoin the server after a lost connection",
                    ),
                )]);
                blocks
            }
        }
    }
    /// The Auto Click group of the QOL tab. The
    /// switch sits with the choices that depend on it, as in the other categories.
    fn control_rows(&self, model: &ViewModel) -> Vec<Vec<HelperRow>> {
        let language = self.language;
        let state = |on: bool| {
            if on {
                language.text("вкл", "on")
            } else {
                language.text("выкл", "off")
            }
        };
        let toggle = |label: String, control, on, hint: &str| HelperRow::Toggle {
            label,
            control,
            on,
            hint: hint.to_owned(),
            parent: None,
        };
        let helper = |helper: Helper| model.helpers[helper.index()];
        vec![vec![
            toggle(
                localized!(
                    language,
                    "Авто-клик: {}",
                    "Auto Click: {}",
                    state(helper(Helper::AutoClick))
                ),
                Control::Helper(Helper::AutoClick),
                helper(Helper::AutoClick),
                language.text(
                    "Кликает выбранной кнопкой в заданном темпе: бьёт мобов и ломает блоки",
                    "Clicks the chosen button at the chosen pace: hits mobs and breaks blocks",
                ),
            ),
            HelperRow::Click,
        ]]
    }
    /// How many helper rows fit above the page buttons, and whether each gets a hint line.
    fn helper_page_rows(height: f32) -> (usize, f32, bool) {
        let note = height >= 340.0;
        let step = if note { 34.0 } else { 24.0 };
        (
            (((height - 136.0) / step).floor() as usize).max(1),
            step,
            note,
        )
    }
    /// Pages of whole blocks: a block starts a fresh page when it does not fit, so a parent is
    /// never left at the foot of a page away from its choices; a block taller than a page
    /// continues over the next pages. Each page is a range of flattened row indices.
    pub fn helper_pages(blocks: &[usize], per: usize) -> Vec<std::ops::Range<usize>> {
        let per = per.max(1);
        let mut pages = Vec::new();
        let (mut start, mut end) = (0, 0);
        for &len in blocks {
            if end - start + len > per && end > start {
                pages.push(start..end);
                start = end;
            }
            let mut left = len;
            while left > 0 {
                if end - start == per {
                    pages.push(start..end);
                    start = end;
                }
                let take = left.min(per - (end - start));
                end += take;
                left -= take;
            }
        }
        if end > start || pages.is_empty() {
            pages.push(start..end);
        }
        pages
    }
    /// The number of pages the current Helpers category has at this height.
    pub fn helper_page_count(&self, model: &ViewModel, height: f32) -> usize {
        let blocks: Vec<usize> = self.helper_blocks(model).iter().map(Vec::len).collect();
        Self::helper_pages(&blocks, Self::helper_page_rows(height).0).len()
    }
    /// The Helpers tab: a category row, then a switch per helper with a line saying what it does.
    fn helpers_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        if self.auto_eat_food_picker {
            return self.auto_eat_food_layout(model, x, w, height, out);
        }
        let tab_width = (w - 8.0) / 3.0;
        for (index, category) in HelperCategory::ALL.into_iter().enumerate() {
            out.push(widget(
                [x + index as f32 * (tab_width + 4.0), 56.0, tab_width, 20.0],
                category.label(self.language),
                Some(Control::HelperCategory(category)),
                self.helper_category == category,
            ));
        }
        self.helper_rows_layout(model, x, w, height, out)
    }
    /// The paged helper rows under the selector row, shared by QOL and Experiments → Automation.
    fn helper_rows_layout(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        let blocks = self.helper_blocks(model);
        let rows: Vec<HelperRow> = blocks.iter().flatten().cloned().collect();
        let lengths: Vec<usize> = blocks.iter().map(Vec::len).collect();
        let (per, step, note) = Self::helper_page_rows(height);
        let ranges = Self::helper_pages(&lengths, per);
        let pages = ranges.len();
        let page = self.helper_page.min(pages - 1);
        for (slot, row) in rows[ranges[page].clone()].iter().enumerate() {
            let y = 84.0 + slot as f32 * step;
            match row {
                HelperRow::Toggle {
                    label,
                    control,
                    on,
                    hint,
                    parent,
                } => {
                    let indent = if parent.is_some() { 10.0 } else { 0.0 };
                    let idle = *parent == Some(false);
                    let mut item = widget(
                        [x + indent, y, w - indent, 20.0],
                        label.as_str(),
                        Some(*control),
                        *on,
                    );
                    item.muted = idle;
                    out.push(item);
                    if note {
                        let mut hint = widget(
                            [x + indent + 4.0, y + 21.0, w - indent - 8.0, 11.0],
                            hint.as_str(),
                            None,
                            false,
                        );
                        hint.muted = true;
                        out.push(hint);
                    }
                }
                HelperRow::Click => {
                    let indent = 10.0;
                    let half = (w - indent - 4.0) * 0.5;
                    let russian = self.language == Language::Russian;
                    let idle = !model.helpers[Helper::AutoClick.index()];
                    let mut button = widget(
                        [x + indent, y, half, 20.0],
                        localized!(
                            self.language,
                            "Кнопка: {}",
                            "Button: {}",
                            if model.click_right {
                                self.language.text("ПКМ", "right")
                            } else {
                                self.language.text("ЛКМ", "left")
                            }
                        ),
                        Some(Control::AutoClickButton),
                        false,
                    );
                    button.muted = idle;
                    out.push(button);
                    let mut rate = widget(
                        [x + indent + half + 4.0, y, half, 20.0],
                        localized!(
                            self.language,
                            "Частота: {}",
                            "Rate: {}",
                            super::claim_borders_autoclick::label(model.click_rate, russian)
                        ),
                        Some(Control::AutoClickRate),
                        false,
                    );
                    rate.muted = idle;
                    out.push(rate);
                }
            }
        }
        if pages > 1 {
            for (column, target, text) in [
                (
                    0,
                    page.saturating_sub(1),
                    localized!(
                        self.language,
                        "Назад · {} / {}",
                        "Back · {} / {}",
                        page + 1,
                        pages
                    ),
                ),
                (
                    1,
                    (page + 1).min(pages - 1),
                    self.language.text("Далее", "Next").into(),
                ),
            ] {
                out.push(widget(
                    [
                        x + column as f32 * (w + 4.0) * 0.5,
                        height - 48.0,
                        (w - 4.0) * 0.5,
                        20.0,
                    ],
                    text,
                    Some(Control::HelperPage(target)),
                    false,
                ));
            }
        }
        out
    }
    fn important_names(&self, model: &ViewModel) -> Vec<String> {
        let mut names: std::collections::BTreeMap<String, String> = model
            .priority
            .rules
            .keys()
            .map(|n| (n.clone(), n.clone()))
            .collect();
        for p in model.party.iter().filter(|p| p.friend) {
            names.insert(p.name.to_ascii_lowercase(), p.name.clone());
        }
        names.into_values().collect()
    }
    fn party_indices(&self, model: &ViewModel) -> Vec<usize> {
        model
            .party
            .iter()
            .enumerate()
            .filter(|(_, p)| match self.party_filter {
                PartyFilter::Friends => {
                    p.friend
                        || model
                            .priority
                            .rules
                            .contains_key(&p.name.to_ascii_lowercase())
                }
                PartyFilter::Users => (p.online || p.pending) && !p.local_only,
                PartyFilter::Invitations => p.pending,
                PartyFilter::Important => false,
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn party_layout(
        &self,
        model: &ViewModel,
        width: f32,
        height: f32,
        mut out: Vec<Widget>,
    ) -> Vec<Widget> {
        let w = (width - 16.0).clamp(220.0, 590.0);
        let x = (width - w) * 0.5;
        if !self.relay_setup {
            out.push(widget(
                [x, height - 32.0, (w - 100.0).max(100.0), 12.0],
                if self.notice.is_empty() {
                    &model.status
                } else {
                    &self.notice
                },
                None,
                false,
            ));
        }
        if self.relay_setup {
            out.push(widget(
                [x, 54.0, w, 12.0],
                self.language.text(
                    "Управляемый relay DraimHorizon",
                    "DraimHorizon managed relay",
                ),
                None,
                false,
            ));
            out.push(widget([x, 72.0, w, 12.0], &model.relay, None, false));
            out.push(widget(
                [x, 94.0, w, 12.0],
                self.language.text(
                    "Адрес и токен вводить не нужно.",
                    "No address or token is needed.",
                ),
                None,
                false,
            ));
            for (i, (control, label)) in [
                (
                    Control::RelayConnect,
                    self.language
                        .text("Повторить подключение", "Retry connection"),
                ),
                (
                    Control::RelayOff,
                    self.language.text("Отключить", "Disconnect"),
                ),
                (Control::RelayBack, self.language.text("Назад", "Back")),
            ]
            .into_iter()
            .enumerate()
            {
                let row = i / 2;
                let col = i % 2;
                out.push(widget(
                    [
                        x + col as f32 * w / 2.0,
                        134.0 + row as f32 * 26.0,
                        w / 2.0 - 3.0,
                        22.0,
                    ],
                    label,
                    Some(control),
                    false,
                ));
            }
            out.push(widget(
                [x + w / 2.0, 186.0, w / 2.0 - 3.0, 22.0],
                localized!(
                    self.language,
                    "Автоподключение: {}",
                    "Auto-connect: {}",
                    self.on(model.relay_auto)
                ),
                Some(Control::ToggleAutoRelay),
                model.relay_auto,
            ));
            out.push(widget(
                [x, 212.0, w, 10.0],
                self.language.text(
                    "Автоподключение при входе на сервер.",
                    "Connect automatically after joining a server.",
                ),
                None,
                false,
            ));
        } else {
            for (i, (filter, title)) in [
                (
                    PartyFilter::Friends,
                    self.language.text("Друзья", "Friends"),
                ),
                (
                    PartyFilter::Users,
                    self.language.text("С модом", "Mod users"),
                ),
                (
                    PartyFilter::Important,
                    self.language.text("Важные", "Important"),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                out.push(widget(
                    [x + i as f32 * w / 3.0, 56.0, w / 3.0 - 3.0, 20.0],
                    title,
                    Some(Control::PartyFilter(filter)),
                    self.party_filter == filter,
                ));
            }
            if self.party_filter == PartyFilter::Important {
                self.layout_priorities(model, x, w, height, &mut out);
                return out;
            }
            let indices = self.party_indices(model);
            let per = self.page_size(height);
            let pages = indices.len().div_ceil(per).max(1);
            let page = self.page.min(pages - 1);
            for (slot, index) in indices
                .iter()
                .copied()
                .skip(page * per)
                .take(per)
                .enumerate()
            {
                let row = &model.party[index];
                let y = 82.0 + slot as f32 * 24.0;
                out.push(widget(
                    [x, y, w - 48.0, 22.0],
                    format!(
                        "{}{} · {}",
                        row.name,
                        if model.priority.rule(&row.name, row.friend).is_some() {
                            self.language.text(" · Важный", " · Important")
                        } else {
                            ""
                        },
                        row.detail
                    ),
                    Some(Control::Row(index)),
                    self.selected == Some(index),
                ));
                if row.pending || (!row.friend && !row.outgoing && !row.blocked && !row.local_only)
                {
                    out.push(widget(
                        [x + w - 46.0, y, 22.0, 22.0],
                        if row.pending {
                            self.language.text("Принять", "Accept")
                        } else {
                            self.language.text("Добавить друга", "Add friend")
                        },
                        Some(Control::PartyAccept(index)),
                        false,
                    ));
                }
                if row.pending || row.friend {
                    out.push(widget(
                        [x + w - 22.0, y, 22.0, 22.0],
                        if row.pending {
                            self.language.text("Отклонить", "Decline")
                        } else {
                            self.language.text("Удалить друга", "Remove friend")
                        },
                        Some(Control::PartyDecline(index)),
                        false,
                    ));
                }
            }
            if indices.is_empty() {
                out.push(widget(
                    [x, 86.0, w, 18.0],
                    self.language.text(
                        "Пока нет игроков в этой группе",
                        "No players in this group yet",
                    ),
                    None,
                    false,
                ));
            }
            let b = 82.0 + per as f32 * 24.0;
            out.push(widget(
                [x, b, 24.0, 18.0],
                "←",
                Some(Control::Previous),
                false,
            ));
            out.push(widget(
                [x + 28.0, b, w - 56.0, 18.0],
                format!("{} / {}", page + 1, pages),
                None,
                false,
            ));
            out.push(widget(
                [x + w - 24.0, b, 24.0, 18.0],
                "→",
                Some(Control::Next),
                false,
            ));
            for (i, (kind, label)) in [
                (
                    PlayerRequest::Teleport,
                    self.language.text("Запрос ТП", "Teleport request"),
                ),
                (PlayerRequest::Trade, self.language.text("Обмен", "Trade")),
            ]
            .into_iter()
            .enumerate()
            {
                out.push(widget(
                    [x + i as f32 * w / 2.0, height - 56.0, w / 2.0 - 3.0, 20.0],
                    label,
                    Some(Control::PlayerRequest(kind)),
                    false,
                ));
            }
        }
        out
    }
    fn layout_priorities(
        &self,
        model: &ViewModel,
        x: f32,
        w: f32,
        height: f32,
        out: &mut Vec<Widget>,
    ) {
        let names = self.important_names(model);
        let per = self.page_size(height);
        let pages = names.len().div_ceil(per).max(1);
        let page = self.page.min(pages - 1);
        for (i, name) in names.iter().enumerate().skip(page * per).take(per) {
            let automatic = !model
                .priority
                .rules
                .contains_key(&name.to_ascii_lowercase());
            out.push(widget(
                [x, 82.0 + (i - page * per) as f32 * 24.0, w, 22.0],
                if automatic {
                    localized!(self.language, "{name} · друг", "{name} · friend")
                } else {
                    name.clone()
                },
                Some(Control::PriorityRow(i)),
                self.priority_name.eq_ignore_ascii_case(name),
            ));
        }
        if names.is_empty() {
            out.push(widget(
                [x, 82.0, w, 22.0],
                self.language
                    .text("Введите ник игрока ниже", "Enter a player name below"),
                None,
                false,
            ));
        }
        let y = height - 94.0;
        out.extend([
            widget(
                [x, y, w * 0.6 - 3.0, 20.0],
                localized!(self.language, "Ник: {}", "Name: {}", self.priority_name),
                Some(Control::Field(Field::PriorityName)),
                self.focus == Some(Field::PriorityName),
            ),
            widget(
                [x + w * 0.6, y, w * 0.4, 20.0],
                self.language.text("Сохранить", "Save"),
                Some(Control::PrioritySave),
                false,
            ),
            widget(
                [x, y + 22.0, w * 0.6 - 28.0, 20.0],
                localized!(self.language, "Цвет: {}", "Color: {}", self.priority_color),
                Some(Control::Field(Field::PriorityColor)),
                self.focus == Some(Field::PriorityColor),
            ),
            widget(
                [x + w * 0.6 - 25.0, y + 22.0, 22.0, 20.0],
                self.language.text("Подобрать цвет…", "Pick a colour…"),
                Some(Control::PriorityPicker),
                false,
            ),
            widget(
                [x + w * 0.6, y + 22.0, w * 0.4, 20.0],
                self.language.text("Убрать правило", "Remove rule"),
                Some(Control::PriorityRemove),
                false,
            ),
            widget(
                [x + w - 78.0, y + 44.0, 22.0, 18.0],
                "←",
                Some(Control::Previous),
                false,
            ),
            widget(
                [x + w - 52.0, y + 44.0, 26.0, 18.0],
                format!("{}/{}", page + 1, pages),
                None,
                false,
            ),
            widget(
                [x + w - 22.0, y + 44.0, 22.0, 18.0],
                "→",
                Some(Control::Next),
                false,
            ),
        ]);
        // The picker shares the last row with the paging arrows: one square per colour,
        // the current one ringed. Picking fills the hex field and applies at once to a rule
        // that is already saved under the typed name.
        let gap = 3.0;
        let swatch = ((w - 84.0 - gap * 7.0) / 8.0).clamp(12.0, 26.0);
        for (i, color) in priority::COLORS.into_iter().enumerate() {
            out.push(widget(
                [x + i as f32 * (swatch + gap), y + 44.0, swatch, 18.0],
                format!("#{color:06X}"),
                Some(Control::PrioritySwatch(color)),
                self.priority_color
                    .trim()
                    .trim_start_matches('#')
                    .eq_ignore_ascii_case(&format!("{color:06X}")),
            ));
        }
    }
    /// Opens the colour dialog seeded from the colour in the field.
    pub fn open_picker(&mut self) {
        let color = parse_color(&self.priority_color).unwrap_or(0xffcc66);
        self.priority_picker = Some(Picker::new(color));
        self.team_picker = false;
        self.focus = None;
    }
    /// Opens the colour dialog for the team chat colour.
    fn open_team_picker(&mut self, color: u32) {
        self.priority_picker = Some(Picker::new(color));
        self.team_picker = true;
        self.focus = None;
    }
    /// The team chat colour the dialog is showing, stored only on Done.
    fn store_team_color(&mut self, model: &ViewModel, color: u32) -> Option<Action> {
        self.team_picker = false;
        let mut p = model.chat_preferences;
        p.team_color = color & 0xffffff;
        Some(Action::SetChat(p))
    }
    /// The colour the dialog is showing, or the field's colour when it is closed.
    pub fn picked_color(&self) -> u32 {
        self.priority_picker
            .map(|p| p.color())
            .or_else(|| parse_color(&self.priority_color))
            .unwrap_or(0xffcc66)
    }
    /// While a part of the dialog is held, follow the cursor: the square takes saturation
    /// and value, the bar takes hue.
    pub fn picker_drag(&mut self, square: [f32; 4], hue: [f32; 4], cursor: [f32; 2]) {
        let Some(picker) = self.priority_picker.as_mut() else {
            return;
        };
        match picker.drag {
            Some(PickerDrag::Square) => picker.square_at(square, cursor),
            Some(PickerDrag::Hue) => picker.hue_at(hue, cursor),
            None => return,
        }
        if !self.team_picker {
            self.priority_color = format!("#{:06X}", picker.color());
        }
    }
    /// Ends a drag. Nothing is stored yet: the dialog commits on Done, so Cancel and Esc
    /// really undo the preview.
    pub fn picker_release(&mut self) {
        if let Some(picker) = self.priority_picker.as_mut() {
            picker.drag = None;
        }
    }
    /// Keeps the colour in the field and, for a player who already has a rule, stores it now.
    fn store_color(&mut self, model: &ViewModel, color: u32) -> Option<Action> {
        self.priority_color = format!("#{color:06X}");
        self.notice.clear();
        let name = self.priority_name.trim().to_owned();
        if name.is_empty()
            || !model
                .priority
                .rules
                .contains_key(&name.to_ascii_lowercase())
        {
            return None;
        }
        let mut p = model.priority.clone();
        match p.set_in(&name, color, self.priority_pinned, self.language) {
            Ok(()) => Some(Action::SetPriority(p)),
            Err(e) => {
                self.notice = e;
                None
            }
        }
    }
    /// Closes the dialog without keeping the picked colour.
    pub fn close_picker(&mut self) {
        if let Some(picker) = self.priority_picker.take()
            && !std::mem::take(&mut self.team_picker)
        {
            self.priority_color = format!("#{:06X}", picker.original);
        }
    }
    pub fn click(&mut self, model: &ViewModel, size: [f32; 2], mouse: [f32; 2]) -> Option<Action> {
        let hit = self
            .layout(model, size[0], size[1])
            .into_iter()
            .rev()
            .find(|w| w.control.is_some() && contains(w.rect, mouse));
        // The colour dialog's square and hue bar take the cursor position, not just the click,
        // so the drag can continue while the button stays down.
        if let Some(rect) = hit.as_ref().map(|w| w.rect)
            && let Some(control) = hit.as_ref().and_then(|w| w.control)
            && matches!(
                control,
                Control::PriorityPickerSquare | Control::PriorityPickerHue
            )
        {
            if let Some(picker) = self.priority_picker.as_mut() {
                if control == Control::PriorityPickerSquare {
                    picker.drag = Some(PickerDrag::Square);
                    picker.square_at(rect, mouse);
                } else {
                    picker.drag = Some(PickerDrag::Hue);
                    picker.hue_at(rect, mouse);
                }
                if !self.team_picker {
                    self.priority_color = format!("#{:06X}", picker.color());
                }
            }
            return None;
        }
        let Some(control) = hit.and_then(|w| w.control) else {
            self.focus = None;

            return None;
        };

        self.activate(model, (size[1] - 16.0).clamp(200.0, 400.0), control)
    }
    /// Whether a Helpers switch would go from off to on.
    fn helper_turns_on(model: &ViewModel, control: Control) -> bool {
        !match control {
            Control::AutoEat => model.auto_eat,
            Control::AutoEatToHeal => model.auto_eat_to_heal,
            Control::AutoToolsOnlyHolding => model.auto_tools_only_holding,
            Control::AutoToolsFromInventory => model.auto_tools_from_inventory,
            Control::Helper(helper) => model.helpers[helper.index()],
            _ => true,
        }
    }
    fn activate(&mut self, model: &ViewModel, height: f32, control: Control) -> Option<Action> {
        if self.experiments_prompt {
            match control {
                Control::ConfirmExperiments => {
                    self.experiments_prompt = false;
                    self.tab = std::mem::replace(&mut self.experiments_return, Tab::Experimental);
                    return Some(Action::AcceptExperiments);
                }
                Control::DeclineExperiments | Control::Close => self.experiments_prompt = false,
                _ => {}
            }
            return None;
        }
        self.notice.clear();
        let id = self
            .selected
            .and_then(|i| model.waypoints.get(i))
            .map(|r| r.id);
        let name = self.name.trim().to_owned();
        let color = u32::from_str_radix(self.color.trim().trim_start_matches('#'), 16)
            .ok()
            .filter(|_| self.color.trim().trim_start_matches('#').len() == 6);
        match control {
            Control::AutoEat
            | Control::AutoEatToHeal
            | Control::AutoToolsOnlyHolding
            | Control::AutoToolsFromInventory
            | Control::Helper(_)
                if !model.experiments_accepted && Self::helper_turns_on(model, control) =>
            {
                // Helpers used to sit behind the Experiments warning: switching one on
                // still asks for it, switching off and configuring never does.
                self.experiments_return = Tab::Helpers;
                self.experiments_prompt = true;
                self.focus = None;
                None
            }
            Control::AutoEat => Some(Action::SetAutoEat(!model.auto_eat)),
            Control::AutoEatToHeal => Some(Action::SetAutoEatToHeal(!model.auto_eat_to_heal)),
            Control::AutoToolsFromInventory => Some(Action::SetAutoToolsFromInventory(
                !model.auto_tools_from_inventory,
            )),
            Control::AutoToolsOnlyHolding => Some(Action::SetAutoToolsOnlyHolding(
                !model.auto_tools_only_holding,
            )),

            Control::AutoEatFoods => {
                self.auto_eat_food_picker = !self.auto_eat_food_picker;
                self.auto_eat_food_page = 0;
                None
            }
            Control::AutoEatFoodPage(page) => {
                self.auto_eat_food_page = page;
                None
            }
            Control::AutoEatFood(index) => model.auto_eat_options.get(index).map(|(item, _, _)| {
                Action::SetAutoEatFood(item.clone(), !model.auto_eat_foods.contains(item))
            }),
            Control::Helper(helper) => {
                Some(Action::SetHelper(helper, !model.helpers[helper.index()]))
            }
            Control::AutoClickButton => Some(Action::SetAutoClickButton(!model.click_right)),
            Control::AutoClickRate => Some(Action::SetAutoClickRate(
                super::claim_borders_autoclick::next_rate(model.click_rate),
            )),
            Control::ToggleShulkerPeek => Some(Action::SetShulkerPeek(!model.shulker_peek)),
            Control::HideClaimInfo => Some(Action::SetHideClaimInfo(!model.hide_claim_info)),
            Control::PatPolicy => Some(Action::SetPatPolicy(model.pat_policy.next())),
            Control::PatNotify => Some(Action::SetPatNotify(!model.pat_notify)),
            Control::ProtectGlowBerries => {
                Some(Action::SetProtectGlowBerries(!model.protect_glow_berries))
            }
            Control::ShowInvisibleEntities
                if !model.show_invisible_entities && !model.experiments_accepted =>
            {
                self.experiments_return = Tab::Helpers;
                self.experiments_prompt = true;
                self.focus = None;
                None
            }
            Control::ShowInvisibleEntities => Some(Action::SetShowInvisibleEntities(
                !model.show_invisible_entities,
            )),
            Control::SchematicChoice(index) => {
                if let Some(name) = model.schematic_files.get(index) {
                    self.schematic_file = Some(name.clone());
                }
                None
            }
            Control::MapArtOpen => {
                self.map_art_open = !self.map_art_open;
                self.focus = None;
                None
            }
            Control::MapArtPage(page) => {
                self.map_art_page = page.min(4);
                self.focus = None;
                None
            }
            Control::MapArtAdjust(option) => {
                match option {
                    0 => self.map_art.tiles[0] = self.map_art.tiles[0] % 2 + 1,
                    1 => self.map_art.tiles[1] = self.map_art.tiles[1] % 2 + 1,
                    2 => self.map_art.fit = (self.map_art.fit + 1) % 3,
                    3 => self.map_art.palette = (self.map_art.palette + 1) % 4,
                    4 => self.map_art.stepped = !self.map_art.stepped,
                    5 => {
                        self.map_art.height = match self.map_art.height {
                            2 => 4,
                            4 => 8,
                            8 => 16,
                            16 => 32,
                            _ => 2,
                        }
                    }
                    6 => self.map_art.dither = !self.map_art.dither,
                    _ => {}
                }
                None
            }
            Control::MapArtGenerate => Some(Action::MapArtGenerate(Box::new(self.map_art.clone()))),
            Control::MapArtPlace => Some(Action::MapArtPlace(Box::new(self.map_art.clone()))),
            Control::MapArtFolder => Some(Action::MapArtFolder),
            Control::MapArtMaterials => Some(Action::MapArtMaterials),
            Control::MapArtImage => None,
            Control::SchematicRefresh => Some(Action::RefreshSchematics),
            Control::SchematicRotation => {
                self.schematic_rotation = (self.schematic_rotation + 1) % 4;
                None
            }
            Control::SchematicMaterials => Some(Action::SchematicInfo(false)),
            Control::SchematicVerify => Some(Action::SchematicVerify),
            Control::SchematicVerifyKind => Some(Action::SchematicVerifyKind),
            Control::SchematicVerifyReport => Some(Action::SchematicVerifyReport),
            Control::SchematicSelect(e) => Some(Action::SchematicSelection(e)),
            Control::SchematicFolder => Some(Action::OpenSchematicFolder),
            Control::SchematicEdit(edit) => Some(Action::SchematicEdit(edit)),
            Control::SchematicPreviewHere => {
                let file = self.schematic_file.clone()?;
                let values = self.schematic_origin.split_whitespace().collect::<Vec<_>>();
                let origin = <[&str; 3]>::try_from(values.as_slice())
                    .ok()
                    .and_then(|v| super::claim_borders_waypoints::parse_coordinates(v).ok())
                    .map(|p| p.map(|v| v.floor() as i32));
                Some(Action::SchematicPreview {
                    file,
                    origin,
                    rotation: self.schematic_rotation,
                })
            }
            Control::SchematicPlacePage(direction) => {
                self.schematic_place_page =
                    (self.schematic_place_page as isize + direction as isize).max(0) as usize;
                None
            }
            Control::SchematicLayerMode => {
                let (mode, layer) = model.schematic_layers;
                Some(Action::SchematicLayers(mode.next(), layer))
            }
            Control::SchematicLayer(direction) => {
                let (mode, layer) = model.schematic_layers;
                let layer = (layer + i32::from(direction))
                    .clamp(0, super::claim_borders_schematic_places::MAX_LAYER);
                Some(Action::SchematicLayers(mode, layer))
            }
            Control::SchematicPlace(i) => Some(Action::SchematicPlace(i)),
            Control::SchematicPlaceShow(i) => Some(Action::SchematicPlaceShow(i)),
            Control::SchematicPlaceRemove(i) => Some(Action::SchematicPlaceRemove(i)),
            Control::SchematicFriendShow(i) => Some(Action::SchematicFriendShow(i)),

            Control::ExperimentalTab(section) => {
                self.experimental_section = section;
                self.helper_page = 0;
                self.focus = None;
                None
            }
            Control::HelperCategory(category) => {
                self.helper_category = category;
                self.helper_page = 0;
                self.auto_eat_food_picker = false;
                self.focus = None;
                None
            }
            Control::HelperPage(page) => {
                self.helper_page = page;
                self.focus = None;
                None
            }
            Control::Language => Some(Action::SetLanguage(self.language.other())),
            Control::NavigationMenu => {
                self.navigation_menu = !self.navigation_menu;
                self.focus = None;
                None
            }
            Control::Appearance => Some(Action::Appearance),
            Control::EconomySetting(key, dir) => Some(Action::EconomySetting(key, dir)),
            Control::EconomyChoice(key) => {
                let setting = super::claim_borders_economy::SETTINGS
                    .iter()
                    .find(|setting| setting.key == key && setting.is_choice())?;
                let current = model.economy_preferences.get(key);
                let direction = if current >= setting.max {
                    (setting.min - current) / setting.step
                } else {
                    1
                };
                Some(Action::EconomySetting(key, direction))
            }
            Control::ToggleReconnect => Some(Action::ToggleReconnect),
            Control::TradingGroup(group) => {
                self.trading_group = group.min(4);
                self.settings_page = 0;
                self.focus = None;
                None
            }
            Control::SettingsTab(4) => {
                self.tab = Tab::Trading;
                self.settings_page = 0;
                self.focus = None;
                None
            }
            Control::SettingsTab(2) => {
                self.tab = Tab::Claims;
                self.claims_section = ClaimsSection::Map;
                self.settings_page = 0;
                self.focus = None;
                None
            }
            Control::SettingsTab(3) => {
                self.tab = Tab::Chat;
                self.settings_page = 0;
                self.focus = None;
                None
            }
            Control::SettingsTab(section) => {
                self.settings_section = section.min(6);
                self.settings_page = 0;
                self.focus = None;
                self.deepl_key.clear();
                None
            }
            Control::SettingsSection(dir) => {
                self.deepl_key.clear();
                let sections = [0, 1, 5, 6];
                let index = sections
                    .iter()
                    .position(|s| *s == self.settings_section)
                    .unwrap_or(0);
                self.settings_section =
                    sections[(index as i8 + dir).rem_euclid(sections.len() as i8) as usize];
                self.settings_page = 0;
                self.focus = None;
                None
            }
            Control::SettingsContentPage(page) => {
                self.settings_page = page;
                self.focus = None;
                None
            }
            Control::SettingsPage(dir) => {
                let reserve = if self.tab == Tab::Trading {
                    186.0
                } else {
                    160.0
                };
                let per = (((height - reserve) / 22.0).floor() as usize).max(1);
                let count = super::claim_borders_economy::SETTINGS
                    .iter()
                    .filter(|s| match self.settings_section {
                        _ if self.tab == Tab::Trading => s.group == self.trading_group,
                        4 => s.group <= 4,
                        5 => s.group == 6,
                        _ => s.group == 5,
                    })
                    .count();
                self.settings_page = self
                    .settings_page
                    .saturating_add_signed(dir as isize)
                    .min(count.div_ceil(per).max(1) - 1);
                None
            }
            Control::ClaimFilter => {
                self.claim_filter = (self.claim_filter + 1) % 3;
                self.claims_page = 0;
                None
            }
            Control::PartyAccept(index) => {
                self.selected = Some(index);
                self.activate(
                    model,
                    height,
                    if model.party.get(index).is_some_and(|p| p.pending) {
                        Control::Accept
                    } else {
                        Control::Invite
                    },
                )
            }
            Control::PartyDecline(index) => {
                self.selected = Some(index);
                self.activate(
                    model,
                    height,
                    if model.party.get(index).is_some_and(|p| p.pending) {
                        Control::Decline
                    } else {
                        Control::Remove
                    },
                )
            }
            Control::Economy => Some(Action::OpenEconomy),
            Control::ToggleAutoTrust => Some(Action::ToggleAutoTrust),
            Control::Decline => self
                .selected
                .and_then(|i| model.party.get(i))
                .filter(|p| p.pending)
                .map(|p| Action::Decline { uuid: p.uuid }),
            Control::PartyFilter(filter) => {
                self.party_filter = filter;
                self.selected = None;
                self.page = 0;
                self.focus = None;
                None
            }
            Control::ToggleAutoRelay => Some(Action::ToggleAutoRelay),
            Control::ClaimsSection(section) => {
                self.claims_section = section;
                self.focus = None;
                self.settings_page = 0;
                self.claims_page = 0;
                if section == ClaimsSection::Colours {
                    self.own_claim_color = format!("#{:06X}", model.claims.own_color);
                    self.friend_claim_color = format!("#{:06X}", model.claims.friend_color);
                }
                None
            }
            Control::OpenMap => Some(Action::OpenMap),
            Control::TeamDraft(draft) => model.on_horizon_smp.then_some(Action::TeamDraft(draft)),
            Control::ClaimRow(index) => model.claim_rows.get(index).map(|c| Action::FocusClaim {
                dimension: c.dimension.clone(),
                x: c.x,
                z: c.z,
            }),
            Control::ClaimsPrevious => {
                self.claims_page = self.claims_page.saturating_sub(1);
                None
            }
            Control::ClaimsNext => {
                let per = Self::claims_per_page(height);
                self.claims_page = (self.claims_page + 1)
                    .min(self.claim_indices(model).len().div_ceil(per).max(1) - 1);
                None
            }
            Control::ClearClaimCache => Some(Action::ClearClaimCache),
            Control::MapReset => Some(Action::SetMap(map::Preferences::default())),
            Control::BorderReset => Some(Action::SetClaims(ClaimsSettings::default())),
            Control::ApplyClaimColours => {
                let parse = |s: &str| {
                    s.trim()
                        .strip_prefix('#')
                        .unwrap_or(s.trim())
                        .len()
                        .eq(&6)
                        .then(|| u32::from_str_radix(s.trim().trim_start_matches('#'), 16).ok())
                        .flatten()
                };
                if let (Some(own), Some(friend)) = (
                    parse(&self.own_claim_color),
                    parse(&self.friend_claim_color),
                ) {
                    let mut v = model.claims.clone();
                    v.own_color = own;
                    v.friend_color = friend;
                    Some(Action::SetClaims(v))
                } else {
                    self.notice = self
                        .language
                        .text("Цвет должен быть #RRGGBB", "Use the #RRGGBB color format")
                        .into();
                    None
                }
            }
            Control::MapToggle
            | Control::MapCorner
            | Control::MapLayer
            | Control::MapRemember
            | Control::MapProfile
            | Control::MapMobs
            | Control::MapShading
            | Control::MapMarks
            | Control::MapGrid
            | Control::MapCoordinates
            | Control::MapOwn
            | Control::MapFriends
            | Control::MapLabels
            | Control::MapSort
            | Control::MapDimensions
            | Control::BorderGrid => {
                let mut p = model.map_preferences;
                match control {
                    Control::MapToggle => p.minimap = !p.minimap,
                    Control::MapCorner => p.corner = (p.corner + 1) % 4,
                    Control::MapLayer => p.layer = p.layer.next(),
                    Control::MapRemember => p.remember = !p.remember,
                    Control::MapProfile => p.profile = (p.profile + 1) % 8,
                    Control::MapMobs => p.mobs = (p.mobs + 1) % 3,
                    Control::MapShading => p.shading = !p.shading,
                    Control::MapMarks => p.marks = !p.marks,
                    Control::MapGrid => p.grid = !p.grid,
                    Control::MapCoordinates => p.coordinates = !p.coordinates,
                    Control::MapOwn => p.own = !p.own,
                    Control::MapFriends => p.friends = !p.friends,
                    Control::MapLabels => p.labels = !p.labels,
                    Control::MapSort => p.sort = p.sort.next(),
                    Control::MapDimensions => p.all_dimensions = !p.all_dimensions,
                    Control::BorderGrid => {
                        p.grid_step = match p.grid_step {
                            8 => 16,
                            16 => 32,
                            32 => 0,
                            _ => 8,
                        }
                    }
                    _ => {}
                }
                Some(Action::SetMap(p))
            }
            Control::MapAdjust(field, d) => {
                let mut p = model.map_preferences;
                match field {
                    MapOption::Size => {
                        p.size = (i32::from(p.size) + i32::from(d) * 16).max(0) as u16
                    }
                    MapOption::Zoom => p.zoom *= if d > 0 { 2.0 } else { 0.5 },
                    MapOption::Fill => p.fill += f32::from(d) * 0.05,
                    MapOption::Outline => {
                        p.outline = (i16::from(p.outline) + i16::from(d)).clamp(1, 3) as u8
                    }
                }
                Some(Action::SetMap(p.normalized()))
            }
            Control::BorderAdjust(field, d) => {
                let mut v = model.claims.clone();
                let choose = |old: f32, values: &[f32]| {
                    let index = values.iter().position(|v| *v == old).unwrap_or(0);
                    values[(index as i32 + i32::from(d)).clamp(0, values.len() as i32 - 1) as usize]
                };
                match field {
                    BorderOption::Distance => {
                        v.distance = choose(v.distance, &[64.0, 160.0, 256.0, 512.0])
                    }
                    BorderOption::Height => v.height = choose(v.height, &[16.0, 32.0, 64.0, 384.0]),
                    BorderOption::Opacity => {
                        v.opacity = (v.opacity + f32::from(d) * 0.05).clamp(0.05, 1.0)
                    }
                    BorderOption::Width => {
                        v.line_width = (v.line_width + f32::from(d)).clamp(1.0, 6.0)
                    }
                }
                Some(Action::SetClaims(v))
            }

            Control::ChatSection(section) => {
                self.deepl_key.clear();
                self.focus = None;
                self.settings_page = 0;
                self.chat_section = section;
                None
            }
            Control::SaveDeepLKey => {
                if !valid_deepl_key(&self.deepl_key) {
                    self.notice = self
                        .language
                        .text("Введите ключ DeepL", "Enter a DeepL key")
                        .into();
                    return None;
                }
                self.focus = None;
                Some(Action::SetDeepLKey(Some(std::mem::take(
                    &mut self.deepl_key,
                ))))
            }
            Control::RemoveDeepLKey => {
                self.deepl_key.clear();
                self.focus = None;
                Some(Action::SetDeepLKey(None))
            }
            Control::ChatReset => Some(Action::SetChat(Preferences::default())),
            Control::ChatCompactMessages => {
                let mut p = model.chat_preferences;
                p.compact_messages = !p.compact_messages;
                Some(Action::SetChat(p))
            }
            Control::ChatPlacement => {
                let mut p = model.chat_preferences;
                p.placement = p.placement.next();
                Some(Action::SetChat(p))
            }
            Control::ChatStyle => {
                let mut p = model.chat_preferences;
                p.notifications = p.notifications.next();
                Some(Action::SetChat(p))
            }
            Control::ChatPresenceStyle => {
                let mut p = model.chat_preferences;
                p.presence_style = p.presence_style.next();
                Some(Action::SetChat(p))
            }
            Control::ChatPresence => {
                let mut p = model.chat_preferences;
                p.presence = !p.presence;
                Some(Action::SetChat(p))
            }
            Control::ChatDeaths => {
                let mut p = model.chat_preferences;
                p.deaths = !p.deaths;
                Some(Action::SetChat(p))
            }
            Control::ChatGlobal => {
                let mut p = model.chat_preferences;
                p.hide_global = !p.hide_global;
                Some(Action::SetChat(p))
            }
            Control::ChatOriginalFirst => {
                let mut p = model.chat_preferences;
                p.original_first = !p.original_first;
                Some(Action::SetChat(p))
            }
            Control::ChatTeamColor => {
                self.open_team_picker(model.chat_preferences.team_color);
                None
            }
            Control::ChatRepeats => {
                let mut p = model.chat_preferences;
                p.repeats = p.repeats.next();
                Some(Action::SetChat(p))
            }
            Control::ChatPrefix => {
                let mut p = model.chat_preferences;
                p.ignore_prefix = match p.ignore_prefix {
                    0 => 10,
                    10 => 11,
                    _ => 0,
                };
                Some(Action::SetChat(p))
            }
            Control::ChatAdjust(field, delta) => {
                let mut p = model.chat_preferences;
                let d = i32::from(delta);
                let adjust =
                    |v: u16, step: i32| (i32::from(v) + d * step).clamp(0, u16::MAX as i32) as u16;
                match field {
                    ChatOption::Width => p.width = adjust(p.width, 20),
                    ChatOption::Height => p.height = adjust(p.height, 20),
                    ChatOption::Scale => {
                        p.scale = ((p.scale * 100.0 + delta as f32 * 5.0).round()) / 100.0
                    }
                    ChatOption::Opacity => p.opacity += delta as f32 * 0.05,
                    ChatOption::OffsetX => {
                        p.offset_x = p.offset_x.saturating_add(i16::from(delta) * 8)
                    }
                    ChatOption::OffsetY => {
                        p.offset_y = p.offset_y.saturating_add(i16::from(delta) * 8)
                    }
                    ChatOption::Duration => p.duration = adjust(p.duration, 1),
                    ChatOption::EventWidth => p.event_width = adjust(p.event_width, 10),
                    ChatOption::RepeatWindow => p.repeat_window = adjust(p.repeat_window, 2),
                }
                Some(Action::SetChat(p.normalized()))
            }

            Control::ExperimentalAllowed
            | Control::ExperimentalSource
            | Control::ExperimentalRange(_)
            | Control::ExperimentalOreToggle(_) => {
                let mut p = model.experimental;
                match control {
                    Control::ExperimentalAllowed => p.allowed = !p.allowed,
                    Control::ExperimentalSource => p.prediction = !p.prediction,
                    Control::ExperimentalRange(radius) => p.prediction_radius = radius.min(2),
                    Control::ExperimentalOreToggle(kind)
                        if usize::from(kind) < experimental::ORES.len() =>
                    {
                        p.ores ^= 1 << kind;
                    }
                    _ => {}
                }
                Some(Action::SetExperimental(p.normalized()))
            }
            Control::PrioritySwatch(color) => {
                // A swatch on the page already picked a colour: keep it, and apply at once
                // when the name has a rule. For a new name it only fills the field Save reads.
                self.store_color(model, color)
            }
            Control::PriorityPicker => {
                self.open_picker();
                None
            }
            Control::PriorityPickerPreset(color) => {
                if let Some(picker) = self.priority_picker.as_mut() {
                    picker.set(color);
                }
                if self.team_picker {
                    return None;
                }
                self.store_color(model, color)
            }
            Control::PriorityPickerOk => {
                let color = self.picked_color();
                self.priority_picker = None;
                if self.team_picker {
                    return self.store_team_color(model, color);
                }
                self.store_color(model, color)
            }
            Control::PriorityPickerCancel => {
                self.close_picker();
                None
            }
            Control::PriorityRow(i) => {
                if let Some(name) = self.important_names(model).get(i) {
                    self.priority_name = name.clone();
                    self.focus = None;
                    if let Some(r) = model.priority.rule(
                        name,
                        model
                            .party
                            .iter()
                            .any(|p| p.friend && p.name.eq_ignore_ascii_case(name)),
                    ) {
                        self.priority_color = format!("#{:06X}", r.color);
                        self.priority_pinned = r.pinned;
                    }
                }
                None
            }
            Control::PriorityNext => {
                let rules = &model.priority.rules;
                let next = rules
                    .range((
                        std::ops::Bound::Excluded(self.priority_name.to_ascii_lowercase()),
                        std::ops::Bound::Unbounded,
                    ))
                    .next()
                    .or_else(|| rules.iter().next());
                if let Some((name, r)) = next {
                    self.priority_name = name.clone();
                    self.priority_color = format!("#{:06X}", r.color);
                    self.priority_pinned = r.pinned;
                }
                None
            }
            Control::PriorityPin => {
                self.priority_pinned = !self.priority_pinned;
                None
            }
            Control::PrioritySave
            | Control::PriorityRemove
            | Control::PriorityFriends
            | Control::PriorityTray
            | Control::PriorityTime(_)
            | Control::PriorityRows(_) => {
                let mut p = model.priority.clone();
                match control {
                    Control::PrioritySave => {
                        let color = parse_color(&self.priority_color);
                        let Some(color) = color else {
                            self.notice = self
                                .language
                                .text(
                                    "Цвет нужен в формате #RRGGBB",
                                    "Use the #RRGGBB color format",
                                )
                                .into();
                            return None;
                        };
                        if let Err(e) = p.set_in(
                            self.priority_name.trim(),
                            color,
                            self.priority_pinned,
                            self.language,
                        ) {
                            self.notice = e;
                            return None;
                        }
                    }
                    Control::PriorityRemove => {
                        p.rules
                            .remove(&self.priority_name.trim().to_ascii_lowercase());
                    }
                    Control::PriorityFriends => p.friends = true,
                    Control::PriorityTray => p.tray = !p.tray,
                    Control::PriorityTime(dir) => {
                        p.seconds = (p.seconds as i32 + dir as i32 * 10).clamp(10, 180) as u16
                    }
                    Control::PriorityRows(dir) => {
                        p.rows = (p.rows as i32 + dir as i32).clamp(1, 6) as u8
                    }
                    _ => {}
                }
                Some(Action::SetPriority(p))
            }
            Control::ChatOutgoing => Some(Action::ToggleOutgoing),
            Control::ChatModern => Some(Action::ToggleChat),
            Control::ChatTranslate => Some(Action::ToggleTranslation),
            Control::Close => Some(Action::Close),
            Control::ConfirmExperiments | Control::DeclineExperiments => None,
            Control::Tab(t @ (Tab::Experimental | Tab::Schematics))
                if !model.experiments_accepted =>
            {
                self.experiments_return = t;
                self.navigation_menu = false;
                self.experiments_prompt = true;
                self.focus = None;
                None
            }
            Control::Tab(t) => {
                self.navigation_menu = false;
                self.deepl_key.clear();
                self.tab = t;
                self.auto_eat_food_picker = false;

                if t == Tab::Settings && matches!(self.settings_section, 2..=4) {
                    self.settings_section = 0;
                }
                self.page = 0;
                self.selected = None;
                self.focus = None;
                self.relay_setup = false;
                // The schematics folder is read again whenever its tab is opened.
                (t == Tab::Schematics).then_some(Action::RefreshSchematics)
            }
            Control::Field(f) => {
                self.focus = Some(f);
                self.caret = usize::MAX;
                self.anchor = None;
                None
            }
            Control::Row(i) => {
                self.selected = Some(i);
                self.focus = None;
                match self.tab {
                    Tab::Waypoints => {
                        if let Some(r) = model.waypoints.get(i) {
                            self.name = r.name.clone();
                            self.color = format!("#{:06X}", r.color);
                        }
                    }
                    // The displayed incoming code is untrusted; verification requires manual entry.
                    Tab::Party => {}
                    _ => {}
                };
                None
            }
            Control::Previous => {
                self.page = self.page.saturating_sub(1);
                None
            }
            Control::Next => {
                let pages = self.count(model).div_ceil(self.page_size(height)).max(1);
                self.page = (self.page + 1).min(pages - 1);
                None
            }
            Control::Add | Control::Rename | Control::Color | Control::Delete => {
                if matches!(control, Control::Add | Control::Rename) && name.is_empty() {
                    self.notice = self
                        .language
                        .text("Введите имя метки.", "Enter a waypoint name.")
                        .into();
                    return None;
                }
                if matches!(control, Control::Add | Control::Color) && color.is_none() {
                    self.notice = self
                        .language
                        .text(
                            "Цвет: #RRGGBB, шесть цифр.",
                            "Color: #RRGGBB, six hex digits.",
                        )
                        .into();
                    return None;
                }
                if control != Control::Add && id.is_none() {
                    self.notice = self
                        .language
                        .text("Сначала выберите метку.", "Select a waypoint first.")
                        .into();
                    return None;
                }
                Some(match control {
                    Control::Add => Action::AddWaypoint {
                        name,
                        color: color?,
                    },
                    Control::Rename => Action::RenameWaypoint { id: id?, name },
                    Control::Color => Action::RecolorWaypoint {
                        id: id?,
                        color: color?,
                    },
                    _ => {
                        self.selected = None;
                        Action::DeleteWaypoint { id: id? }
                    }
                })
            }
            Control::PlayerRequest(kind) => {
                let Some(row) = self.selected.and_then(|i| model.party.get(i)) else {
                    self.notice = self
                        .language
                        .text("Сначала выберите игрока", "Select a player first")
                        .into();
                    return None;
                };
                if !row.server_online {
                    self.notice = self
                        .language
                        .text(
                            "Игрок не в сети на этом сервере",
                            "Player is offline on this server",
                        )
                        .into();
                    return None;
                }
                if let Err(error) = kind.command(&row.name, self.language) {
                    self.notice = error;
                    return None;
                }
                Some(Action::PlayerRequest {
                    kind,
                    uuid: row.uuid,
                    name: row.name.clone(),
                })
            }
            Control::Invite | Control::Accept => {
                let Some(row) = self.selected.and_then(|i| model.party.get(i)) else {
                    self.notice = self
                        .language
                        .text("Выбери игрока из списка", "Select a player from the list")
                        .into();
                    return None;
                };
                if row.blocked || row.code.is_empty() || !row.online {
                    self.notice = self
                        .language
                        .text("Игрок сейчас недоступен", "Player is currently unavailable")
                        .into();
                    return None;
                }
                if control == Control::Accept {
                    if !row.pending {
                        return None;
                    }
                    Some(Action::Accept {
                        code: row.code.clone(),
                    })
                } else {
                    if row.friend || row.pending || row.outgoing {
                        return None;
                    }
                    Some(Action::Invite {
                        code: row.code.clone(),
                    })
                }
            }
            Control::Remove => {
                let Some(row) = self
                    .selected
                    .and_then(|i| model.party.get(i))
                    .filter(|row| row.friend)
                else {
                    self.notice = self
                        .language
                        .text("Выберите друга в списке.", "Select a friend from the list.")
                        .into();
                    return None;
                };
                Some(Action::RemoveFriend {
                    name: row.name.clone(),
                })
            }
            Control::Refresh => Some(Action::RefreshClaims),
            Control::RelayOff => Some(Action::RelayOff),
            Control::RelayConnect => Some(Action::RelayConnect),
            Control::RelaySetup => {
                self.relay_setup = true;
                self.focus = None;
                None
            }
            Control::RelayBack => {
                self.settings_section = 0;
                self.relay_setup = false;
                self.focus = None;
                None
            }
            _ => {
                let mut s = model.claims.clone();
                match control {
                    Control::BordersEnabled => s.enabled = !s.enabled,
                    Control::OwnVisible => s.own_visible = !s.own_visible,
                    Control::FriendsVisible => s.friends_visible = !s.friends_visible,
                    Control::ThroughWalls => s.through_walls = !s.through_walls,
                    _ => return None,
                };
                Some(Action::SetClaims(s))
            }
        }
    }
    /// A physical key press as the production screen adapter hands it over: Page Up / Down page
    /// the QOL rows or food tiles, everything else goes to [`Menu::key`]. True when consumed.
    pub fn dispatch_key(
        &mut self,
        model: &ViewModel,
        size: [f32; 2],
        key: &str,
        modifiers: u32,
    ) -> bool {
        if modifiers == 0
            && matches!(key, PAGE_UP_KEY | PAGE_DOWN_KEY)
            && self.helper_page_key(model, size, key == PAGE_DOWN_KEY)
        {
            return true;
        }
        self.key(key, modifiers)
    }
    /// Page Up / Page Down on the Helpers tab: the same step as the Back and Next buttons,
    /// for the category rows or for the food picker, whichever is on screen.
    pub fn helper_page_key(&mut self, model: &ViewModel, size: [f32; 2], forward: bool) -> bool {
        if self.tab != Tab::Helpers || self.experiments_prompt {
            return false;
        }
        let current = if self.auto_eat_food_picker {
            self.auto_eat_food_page
        } else {
            self.helper_page
        };
        let target = self
            .layout(model, size[0], size[1])
            .iter()
            .filter_map(|w| match w.control {
                Some(Control::HelperPage(page)) | Some(Control::AutoEatFoodPage(page)) => {
                    Some(page)
                }
                _ => None,
            })
            .find(|page| {
                if forward {
                    *page > current
                } else {
                    *page < current
                }
            });
        let Some(target) = target else { return true };
        if self.auto_eat_food_picker {
            self.auto_eat_food_page = target;
        } else {
            self.helper_page = target;
        }
        self.focus = None;
        true
    }
    pub fn scroll(&mut self, model: &ViewModel, height: f32, delta: f64) {
        if !delta.is_finite() || delta == 0.0 {
            return;
        }
        if (self.tab == Tab::Helpers) && !self.auto_eat_food_picker {
            let last = self.helper_page_count(model, height) - 1;
            self.helper_page = if delta > 0.0 {
                self.helper_page.min(last).saturating_sub(1)
            } else {
                (self.helper_page + 1).min(last)
            };
            return;
        }

        if self.tab == Tab::Schematics && self.map_art_open {
            self.map_art_page = if delta > 0.0 {
                self.map_art_page.saturating_sub(1)
            } else {
                (self.map_art_page + 1).min(4)
            };
            self.focus = None;
            return;
        }
        // The Schematics tab: the wheel scrolls the file list a row at a time.
        if self.tab == Tab::Schematics {
            let rows = schematic_list_rows(SCHEMATIC_TOP + 18.0, height - SCHEMATIC_BOTTOM);
            let last = model.schematic_files.len().saturating_sub(rows.max(1));
            self.schematic_catalog_page = if delta > 0.0 {
                self.schematic_catalog_page.min(last).saturating_sub(1)
            } else {
                (self.schematic_catalog_page + 1).min(last)
            };
            return;
        }
        if !self.relay_setup {
            self.activate(
                model,
                height,
                if delta > 0.0 {
                    Control::Previous
                } else {
                    Control::Next
                },
            );
        }
    }
    fn focused_text(&mut self) -> Option<&mut String> {
        Some(match self.focus? {
            Field::MapArtImage => &mut self.map_art.image,
            Field::MapArtCustom => &mut self.map_art.custom,
            Field::MapArtFloor => &mut self.map_art.floor,
            Field::MapArtBackground => &mut self.map_art.background,
            Field::SchematicOrigin => &mut self.schematic_origin,

            Field::ClaimOwner => &mut self.claim_owner,
            Field::PriorityName => &mut self.priority_name,
            Field::PriorityColor => &mut self.priority_color,
            Field::Name => &mut self.name,
            Field::Color => &mut self.color,
            Field::PeerCode => &mut self.peer_code,
            Field::DeepLKey => &mut self.deepl_key,
            Field::OwnClaimColor => &mut self.own_claim_color,
            Field::FriendClaimColor => &mut self.friend_claim_color,
        })
    }
    pub fn text(&self) -> &str {
        match self.focus {
            Some(Field::MapArtImage) => &self.map_art.image,
            Some(Field::MapArtCustom) => &self.map_art.custom,
            Some(Field::MapArtFloor) => &self.map_art.floor,
            Some(Field::MapArtBackground) => &self.map_art.background,
            Some(Field::SchematicOrigin) => &self.schematic_origin,

            Some(Field::ClaimOwner) => &self.claim_owner,
            Some(Field::PriorityName) => &self.priority_name,
            Some(Field::PriorityColor) => &self.priority_color,
            Some(Field::Name) => &self.name,
            Some(Field::Color) => &self.color,
            Some(Field::PeerCode) => &self.peer_code,
            Some(Field::DeepLKey) => &self.deepl_key,
            Some(Field::OwnClaimColor) => &self.own_claim_color,
            Some(Field::FriendClaimColor) => &self.friend_claim_color,
            None => "",
        }
    }
    pub fn cursor(&self) -> usize {
        self.caret.min(self.text().len())
    }
    pub fn selection(&self) -> std::ops::Range<usize> {
        let cursor = self.cursor();
        let anchor = self.anchor.unwrap_or(cursor).min(self.text().len());
        cursor.min(anchor)..cursor.max(anchor)
    }
    pub fn selected_text(&self) -> String {
        if self.focus == Some(Field::DeepLKey) {
            return String::new();
        }
        self.text()[self.selection()].to_owned()
    }
    pub fn delete_selection(&mut self) {
        let range = self.selection();
        self.caret = range.start;
        self.anchor = None;
        if let Some(text) = self.focused_text() {
            text.replace_range(range, "");
        }
    }
    pub fn paste(&mut self, text: &str) {
        for c in text.chars() {
            self.character(c);
        }
    }
    pub fn character(&mut self, c: char) {
        if c.is_control() || c == '\u{00a7}' {
            return;
        }
        let Some(field) = self.focus else {
            return;
        };
        let limit = match field {
            Field::MapArtImage => 2048,
            Field::MapArtCustom => 2048,
            Field::MapArtFloor => 128,
            Field::MapArtBackground => 7,
            Field::SchematicOrigin => 80,

            Field::Name => 48,
            Field::Color | Field::OwnClaimColor | Field::FriendClaimColor => 7,
            Field::PriorityName | Field::ClaimOwner => 16,
            Field::PriorityColor => 7,
            Field::PeerCode => 24,
            Field::DeepLKey => DEEPL_KEY_LIMIT,
        };

        let range = self.selection();
        let count = self.text().chars().count() - self.text()[range.clone()].chars().count();
        if count >= limit {
            return;
        }
        self.caret = range.start + c.len_utf8();
        self.anchor = None;
        if let Some(text) = self.focused_text() {
            text.replace_range(range, &c.to_string());
        }
    }
    /// False only for Escape when the native screen should close itself.
    pub fn key(&mut self, key: &str, modifiers: u32) -> bool {
        if self.priority_picker.is_some() {
            if key == "key.keyboard.escape" {
                self.close_picker();
            }
            // The colour dialog owns the keyboard while it is open.
            return true;
        }
        if self.experiments_prompt {
            if key == "key.keyboard.escape" {
                self.experiments_prompt = false;
            }
            return true;
        }
        if key == "key.keyboard.escape" {
            if self.tab == Tab::Helpers && std::mem::take(&mut self.auto_eat_food_picker) {
                return true;
            }

            if self.navigation_menu {
                self.navigation_menu = false;
                return true;
            }
            self.deepl_key.clear();
            if self.relay_setup {
                self.relay_setup = false;
                self.focus = None;
                return true;
            }
            return false;
        }
        if key == "key.keyboard.tab" {
            if self.tab == Tab::Helpers {
                // No text fields here: Tab walks the categories, Shift+Tab walks back.
                if !self.auto_eat_food_picker {
                    self.helper_category = self.helper_category.next(modifiers & 1 == 0);
                    self.helper_page = 0;
                }
                self.focus = None;
                return true;
            }

            if self.section() == 3 && self.chat_section == ChatSection::DeepL {
                self.focus = Some(Field::DeepLKey);
                self.caret = usize::MAX;
                self.anchor = None;
                return true;
            }
            if self.relay_setup || (self.tab == Tab::Settings && self.section() == 1) {
                self.focus = None;
                return true;
            }
            self.focus = Some(if self.tab == Tab::Schematics {
                Field::SchematicOrigin
            } else if self.section() == 2 && self.claims_section == ClaimsSection::Colours {
                if self.focus == Some(Field::OwnClaimColor) {
                    Field::FriendClaimColor
                } else {
                    Field::OwnClaimColor
                }
            } else if self.tab == Tab::Party {
                self.focus = None;
                return true;
            } else if self.focus == Some(Field::Name) {
                Field::Color
            } else {
                Field::Name
            });
            self.caret = usize::MAX;
            self.anchor = None;
            return true;
        }
        if self.focus.is_none() {
            return true;
        }
        let cursor = self.cursor();
        let range = self.selection();
        let shift = modifiers & 1 != 0;
        let control = modifiers & (2 | 8) != 0;
        if key == "key.keyboard.a" && control {
            self.anchor = Some(0);
            self.caret = self.text().len();
            return true;
        }
        let previous = self.text()[..cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.text()[cursor..]
            .chars()
            .next()
            .map_or(cursor, |c| cursor + c.len_utf8());
        let target = match key {
            "key.keyboard.left" => Some(if !shift && !range.is_empty() {
                range.start
            } else if control {
                0
            } else {
                previous
            }),
            "key.keyboard.right" => Some(if !shift && !range.is_empty() {
                range.end
            } else if control {
                self.text().len()
            } else {
                next
            }),
            "key.keyboard.home" => Some(0),
            "key.keyboard.end" => Some(self.text().len()),
            _ => None,
        };
        if let Some(target) = target {
            self.anchor = if shift {
                Some(self.anchor.unwrap_or(cursor))
            } else {
                None
            };
            self.caret = target;
            return true;
        }
        if matches!(key, "key.keyboard.backspace" | "key.keyboard.delete") {
            if !range.is_empty() {
                self.delete_selection();
            } else {
                let deletion = if key.ends_with("backspace") {
                    previous..cursor
                } else {
                    cursor..next
                };
                self.caret = deletion.start;
                self.anchor = None;
                if let Some(text) = self.focused_text() {
                    text.replace_range(deletion, "");
                }
            }
        }
        true
    }
    fn outgoing_label(&self, enabled: bool) -> String {
        localized!(
            self.language,
            "Перевод исходящих: {}",
            "Outgoing translation: {}",
            self.on(enabled)
        )
    }
    fn on(&self, enabled: bool) -> &'static str {
        match enabled {
            true => self.language.text("вкл.", "on"),
            false => self.language.text("выкл.", "off"),
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn economy_switches_toggle_once_in_both_directions_and_keep_saved_preferences() {
        for language in [Language::Russian, Language::English] {
            for enabled in [false, true] {
                let values: serde_json::Map<String, serde_json::Value> =
                    super::super::claim_borders_economy::SETTINGS
                        .iter()
                        .filter(|setting| setting.is_toggle())
                        .map(|setting| (setting.key.into(), serde_json::json!(i64::from(enabled))))
                        .collect();
                let mut model = ViewModel {
                    language,
                    economy_preferences: super::super::claim_borders_economy::Preferences::decode(
                        &serde_json::json!({"schema":1,"values":values}).to_string(),
                    )
                    .unwrap(),
                    ..ViewModel::default()
                };
                for section in 4..7 {
                    for page in 0..32 {
                        let mut menu = Menu {
                            language,
                            tab: Tab::Settings,
                            settings_section: section,
                            settings_page: page,
                            ..Menu::default()
                        };
                        let widgets = menu.layout(&model, 800.0, 500.0);
                        for setting in super::super::claim_borders_economy::SETTINGS
                            .iter()
                            .filter(|s| s.is_toggle())
                        {
                            let Some(button) = widgets.iter().find(|w| {
                                w.control == Some(Control::EconomySetting(setting.key, 1))
                            }) else {
                                continue;
                            };
                            assert_eq!(
                                super::super::claim_borders_ui_style::switch_label(&button.text)
                                    .unwrap()
                                    .1,
                                enabled
                            );
                            assert_eq!(button.selected, enabled);
                            assert!(!widgets.iter().any(
                                |w| w.control == Some(Control::EconomySetting(setting.key, -1))
                            ));
                            let r = button.rect;
                            let Some(Action::EconomySetting(key, dir)) = menu.click(
                                &model,
                                [800.0, 500.0],
                                [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5],
                            ) else {
                                panic!("switch must produce one configuration action")
                            };
                            let previous = model.economy_preferences.clone();
                            model.economy_preferences.adjust(key, dir);
                            assert_eq!(model.economy_preferences.flag(key), !enabled);
                            let saved = model.economy_preferences.encode();
                            assert_eq!(
                                super::super::claim_borders_economy::Preferences::decode(&saved)
                                    .unwrap(),
                                model.economy_preferences
                            );
                            model.economy_preferences = previous;
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn corner_choices_use_names_and_wrap_without_affecting_numeric_settings() {
        for key in ["corner", "sidebar_corner"] {
            let mut model = ViewModel::default();
            let original = model.economy_preferences.get(key);
            let width = model.economy_preferences.get("width");
            let mut menu = Menu::default();
            for _ in 0..4 {
                let current = model.economy_preferences.get(key);
                let Some(Action::EconomySetting(changed, direction)) =
                    menu.activate(&model, 400.0, Control::EconomyChoice(key))
                else {
                    panic!("corner choice must configure its existing key")
                };
                assert_eq!(changed, key);
                model.economy_preferences.adjust(changed, direction);
                assert_eq!(model.economy_preferences.get(key), (current + 1) % 4);
                assert_eq!(model.economy_preferences.get("width"), width);
            }
            assert_eq!(model.economy_preferences.get(key), original);
        }
        assert!(
            Menu::default()
                .activate(
                    &ViewModel::default(),
                    400.0,
                    Control::EconomyChoice("width")
                )
                .is_none()
        );
    }
    #[test]
    fn numeric_readouts_are_separate_from_labels_and_do_not_act_like_inputs() {
        let model = ViewModel::default();
        for language in [Language::Russian, Language::English] {
            for size in [[240.0, 216.0], [800.0, 500.0]] {
                for section in 4..7 {
                    for page in 0..32 {
                        let menu = Menu {
                            language,
                            tab: Tab::Settings,
                            settings_section: section,
                            settings_page: page,
                            ..Menu::default()
                        };
                        let widgets = menu.layout(&model, size[0], size[1]);
                        for readout in widgets.iter().filter(|widget| widget.readout) {
                            assert!(readout.control.is_none());
                            assert!(readout.rect[0] + readout.rect[2] <= size[0]);
                            assert!(readout.rect[1] + readout.rect[3] <= size[1]);
                            let stepper = widgets
                                .iter()
                                .find(|widget| {
                                    // The readout is inset within its row.
                                    widget.rect[1] <= readout.rect[1]
                                        && readout.rect[1] < widget.rect[1] + widget.rect[3]
                                        && matches!(
                                            widget.control,
                                            Some(Control::EconomySetting(_, -1))
                                        )
                                })
                                .unwrap();
                            let Some(Control::EconomySetting(key, _)) = stepper.control else {
                                unreachable!()
                            };
                            let setting = super::super::claim_borders_economy::SETTINGS
                                .iter()
                                .find(|s| s.key == key)
                                .unwrap();
                            assert!(!setting.is_toggle() && !setting.is_choice());
                            assert_eq!(
                                readout.text,
                                setting.value_label(model.economy_preferences.get(key), language)
                            );
                            assert!(readout.rect[0] + readout.rect[2] <= stepper.rect[0]);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn every_trading_player_and_hud_setting_can_be_adjusted_after_paging() {
        let model = ViewModel::default();
        for size in [[240.0, 216.0], [640.0, 360.0], [800.0, 500.0]] {
            for section in 4..7 {
                let mut menu = Menu {
                    tab: Tab::Settings,
                    settings_section: section,
                    ..Menu::default()
                };
                let mut found = std::collections::BTreeSet::new();
                loop {
                    let widgets = menu.layout(&model, size[0], size[1]);
                    for widget in &widgets {
                        if let Some(Control::EconomySetting(key, direction)) = widget.control {
                            found.insert((key, direction));
                            assert_eq!(widget.rect[3], 20.0);
                        }
                        if let Some(Control::EconomyChoice(key)) = widget.control {
                            found.insert((key, 0));
                        }
                    }
                    // A single page has no paging controls.
                    let Some(next) = widgets
                        .iter()
                        .find(|widget| widget.control == Some(Control::SettingsPage(1)))
                        .map(|widget| widget.rect)
                    else {
                        break;
                    };
                    let previous = menu.settings_page;
                    menu.click(
                        &model,
                        size,
                        [next[0] + next[2] / 2.0, next[1] + next[3] / 2.0],
                    );
                    if menu.settings_page == previous {
                        break;
                    }
                    assert!(menu.settings_page < 64);
                }
                for setting in super::super::claim_borders_economy::SETTINGS
                    .iter()
                    .filter(|s| match section {
                        4 => s.group <= 4,
                        5 => s.group == 6,
                        _ => s.group == 5,
                    })
                {
                    if setting.is_choice() {
                        assert!(
                            found.contains(&(setting.key, 0)),
                            "missing choice for {}",
                            setting.key
                        );
                        continue;
                    }
                    assert!(
                        found.contains(&(setting.key, -1)) != setting.is_toggle(),
                        "missing decrease for {}",
                        setting.key
                    );
                    assert!(
                        found.contains(&(setting.key, 1)),
                        "missing increase for {}",
                        setting.key
                    );
                }
            }
        }
    }
    #[test]
    fn nested_settings_toggles_are_localized_in_both_languages() {
        for chat_section in [
            ChatSection::Appearance,
            ChatSection::Notifications,
            ChatSection::Spam,
            ChatSection::Priority,
        ] {
            for claims_section in [
                ClaimsSection::Map,
                ClaimsSection::Borders,
                ClaimsSection::Colours,
                ClaimsSection::Storage,
            ] {
                for section in [2, 3] {
                    for page in 0..32 {
                        let ru = Menu {
                            tab: Tab::Settings,
                            settings_section: section,
                            settings_page: page,
                            chat_section,
                            claims_section,
                            ..Menu::default()
                        };
                        let en = Menu {
                            language: Language::English,
                            ..ru.clone()
                        };
                        let english = en.layout(&ViewModel::default(), 800.0, 500.0);
                        for widget in ru.layout(&ViewModel::default(), 800.0, 500.0) {
                            if let Some((name, on)) =
                                super::super::claim_borders_ui_style::switch_label(&widget.text)
                            {
                                assert!(
                                    name.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c)),
                                    "{name}"
                                );
                                let counterpart = english
                                    .iter()
                                    .find(|w| w.control == widget.control)
                                    .unwrap();
                                let (name, state) =
                                    super::super::claim_borders_ui_style::switch_label(
                                        &counterpart.text,
                                    )
                                    .unwrap();
                                assert!(name.is_ascii(), "{name}");
                                assert_eq!(on, state);
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn keyboard_focus_reveals_a_field_on_a_different_settings_page() {
        let model = ViewModel::default();
        for (section, chat_section, fields) in [
            (3, ChatSection::DeepL, vec![Field::DeepLKey]),
            (
                2,
                ChatSection::Appearance,
                vec![Field::OwnClaimColor, Field::FriendClaimColor],
            ),
        ] {
            let mut menu = Menu {
                tab: Tab::Settings,
                settings_section: section,
                chat_section,
                claims_section: ClaimsSection::Colours,
                settings_page: 30,
                ..Menu::default()
            };
            for field in fields {
                menu.key("key.keyboard.tab", 0);
                assert_eq!(menu.focus, Some(field));
                assert!(
                    menu.layout(&model, 240.0, 216.0)
                        .iter()
                        .any(|w| w.control == Some(Control::Field(field)) && w.selected)
                );
            }
        }
    }
    #[test]
    fn redesigned_settings_keep_every_editor_control_readable_and_reachable() {
        let model = ViewModel::default();
        for language in [Language::Russian, Language::English] {
            for size in [
                [240.0, 216.0],
                [320.0, 240.0],
                [536.0, 216.0],
                [800.0, 500.0],
            ] {
                for section in 0..4 {
                    for chat_section in [
                        ChatSection::Appearance,
                        ChatSection::Notifications,
                        ChatSection::Spam,
                        ChatSection::DeepL,
                        ChatSection::Priority,
                    ] {
                        for claims_section in [
                            ClaimsSection::Map,
                            ClaimsSection::Borders,
                            ClaimsSection::Colours,
                            ClaimsSection::Storage,
                        ] {
                            // Map and chat preferences are reached from their own tabs.
                            let mut menu = Menu {
                                language,
                                tab: match section {
                                    2 => Tab::Claims,
                                    3 => Tab::Chat,
                                    _ => Tab::Settings,
                                },
                                settings_section: section,
                                chat_section,
                                claims_section,
                                ..Menu::default()
                            };
                            let mut found = Vec::new();
                            loop {
                                let widgets = menu.layout(&model, size[0], size[1]);
                                let controls: Vec<_> =
                                    widgets.iter().filter(|w| w.control.is_some()).collect();
                                for (i, a) in controls.iter().enumerate() {
                                    assert!(
                                        a.rect[3] >= 18.0,
                                        "unreadable control: {:?}",
                                        a.control
                                    );
                                    assert!(
                                        a.rect[0] >= 0.0
                                            && a.rect[1] >= 0.0
                                            && a.rect[0] + a.rect[2] <= size[0]
                                            && a.rect[1] + a.rect[3] <= size[1]
                                    );
                                    for b in &controls[i + 1..] {
                                        assert!(
                                            a.rect[0] + a.rect[2] <= b.rect[0]
                                                || b.rect[0] + b.rect[2] <= a.rect[0]
                                                || a.rect[1] + a.rect[3] <= b.rect[1]
                                                || b.rect[1] + b.rect[3] <= a.rect[1],
                                            "overlap at {size:?}, {section}, {chat_section:?}, {claims_section:?}: {:?} and {:?}",
                                            a.control,
                                            b.control
                                        );
                                    }
                                    found.push(a.control.unwrap());
                                }
                                let next = widgets
                                    .iter()
                                    .filter_map(|w| match w.control {
                                        Some(Control::SettingsContentPage(page))
                                            if page > menu.settings_page =>
                                        {
                                            Some(page)
                                        }
                                        _ => None,
                                    })
                                    .max();
                                let Some(next) = next else { break };
                                assert!(next < 64);
                                menu.activate(
                                    &model,
                                    size[1] - 16.0,
                                    Control::SettingsContentPage(next),
                                );
                            }
                            let raw = match section {
                                0 => vec![
                                    Control::Appearance,
                                    Control::PatPolicy,
                                    Control::PatNotify,
                                ],
                                1 => {
                                    menu.relay_setup = true;
                                    let mut controls: Vec<_> = menu
                                        .party_layout(&model, 480.0, 400.0, Vec::new())
                                        .into_iter()
                                        .filter(|w| w.rect[1] < 212.0)
                                        .filter_map(|w| w.control)
                                        .filter(|c| *c != Control::RelayBack)
                                        .collect();
                                    controls.push(Control::ToggleAutoTrust);
                                    controls
                                }
                                2 => menu
                                    .claims_layout(&model, 0.0, 480.0, 400.0, Vec::new())
                                    .into_iter()
                                    .filter_map(|w| w.control)
                                    .collect(),
                                _ => menu
                                    .chat_layout(&model, 0.0, 480.0, 400.0, Vec::new())
                                    .into_iter()
                                    .filter_map(|w| w.control)
                                    .collect(),
                            };
                            for control in raw {
                                assert!(found.contains(&control), "lost control: {control:?}");
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn glow_berry_protection_switches_both_ways_and_defaults_off() {
        let mut menu = Menu::default();
        let mut model = ViewModel::default();
        assert!(!model.protect_glow_berries);
        assert!(matches!(
            menu.activate(&model, 400.0, Control::ProtectGlowBerries),
            Some(Action::SetProtectGlowBerries(true))
        ));
        model.protect_glow_berries = true;
        assert!(matches!(
            menu.activate(&model, 400.0, Control::ProtectGlowBerries),
            Some(Action::SetProtectGlowBerries(false))
        ));
    }
    #[test]
    fn invisible_entities_switches_both_ways_and_defaults_off() {
        for language in [Language::English, Language::Russian] {
            let mut menu = Menu {
                language,
                ..Menu::default()
            };
            let mut model = ViewModel::default();
            assert!(!model.show_invisible_entities);
            assert_eq!(
                menu.activate(&model, 400.0, Control::ShowInvisibleEntities),
                None
            );
            assert!(menu.experiments_prompt);
            menu.experiments_prompt = false;
            model.experiments_accepted = true;
            assert_eq!(
                menu.activate(&model, 400.0, Control::ShowInvisibleEntities),
                Some(Action::SetShowInvisibleEntities(true))
            );
            model.show_invisible_entities = true;
            assert_eq!(
                menu.activate(&model, 400.0, Control::ShowInvisibleEntities),
                Some(Action::SetShowInvisibleEntities(false))
            );
        }
    }

    fn reveal_control(
        menu: &mut Menu,
        model: &ViewModel,
        size: [f32; 2],
        control: Control,
    ) -> Widget {
        menu.settings_page = 0;
        for _ in 0..64 {
            let widgets = menu.layout(model, size[0], size[1]);
            if let Some(widget) = widgets
                .iter()
                .find(|widget| widget.control == Some(control))
            {
                return widget.clone();
            }
            let next = widgets
                .iter()
                .filter_map(|widget| match widget.control {
                    Some(Control::SettingsContentPage(page)) if page > menu.settings_page => {
                        Some(page)
                    }
                    _ => None,
                })
                .max()
                .expect("requested control must remain reachable through the editor pages");
            menu.activate(model, size[1] - 16.0, Control::SettingsContentPage(next));
        }
        panic!("settings pagination must be bounded");
    }
    #[test]
    fn deepl_settings_mask_the_key_and_offer_save_and_remove() {
        let mut menu = Menu {
            tab: Tab::Settings,
            settings_section: 3,
            ..Menu::default()
        };
        let model = ViewModel::default();
        let size = [240.0, 216.0];
        let click = |menu: &mut Menu, control| {
            let [x, y, w, h] = reveal_control(menu, &model, size, control).rect;
            menu.click(&model, size, [x + w / 2.0, y + h / 2.0])
        };
        let key = "test-key:fx";
        click(&mut menu, Control::ChatSection(ChatSection::DeepL));
        click(&mut menu, Control::Field(Field::DeepLKey));
        menu.paste(key);
        menu.key("key.keyboard.a", 2);
        assert!(menu.selected_text().is_empty());
        assert!(
            menu.layout(&model, size[0], size[1])
                .iter()
                .all(|widget| !widget.text.contains(key))
        );
        let action = click(&mut menu, Control::SaveDeepLKey).unwrap();
        assert!(!format!("{action:?}").contains(key));
        assert!(matches!(action, Action::SetDeepLKey(Some(saved)) if saved == key));
        assert!(menu.deepl_key.is_empty());
        assert!(matches!(
            click(&mut menu, Control::RemoveDeepLKey),
            Some(Action::SetDeepLKey(None))
        ));
    }
    #[test]
    fn language_button_sits_next_to_settings_and_reverses_translation() {
        let mut model = ViewModel {
            chat_translate: true,
            chat_outgoing: true,
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Chat,
            ..Menu::default()
        };
        for size in [[240.0, 216.0], [800.0, 500.0]] {
            let widgets = menu.layout(&model, size[0], size[1]);
            let [x, y, w, h] = widgets
                .iter()
                .find(|w| w.control == Some(Control::Language))
                .unwrap()
                .rect;
            let settings = widgets
                .iter()
                .find(|w| w.control == Some(Control::Tab(Tab::Settings)))
                .unwrap();
            if (size[0] - 16.0).min(720.0) >= RAIL_BREAKPOINT {
                assert_eq!(settings.rect[0], x);
                assert!(settings.rect[1] + settings.rect[3] <= y);
                assert!(
                    settings.rect[2] >= 100.0,
                    "settings must have a visible label"
                );
            } else {
                assert_eq!(settings.rect[1], y);
                assert!(settings.rect[0] + settings.rect[2] <= x);
            }
            assert!(matches!(
                menu.click(&model, size, [x + w / 2.0, y + h / 2.0]),
                Some(Action::SetLanguage(Language::English))
            ));
        }
        let previous = model.clone();
        model.language = Language::English;
        menu.reconcile(&previous, &model, 400.0);
        let widgets = menu.layout(&model, 800.0, 500.0);
        assert!(widgets.iter().any(|w| w.text == "Incoming translation: on"));
        assert!(widgets.iter().any(|w| w.text == "Outgoing translation: on"));
        assert!(widgets.iter().any(|w| w.text == "Settings"));
    }
    #[test]
    fn unified_settings_keep_work_tabs_clean_and_separate_tab_from_trades() {
        let model = ViewModel::default();
        for tab in [Tab::Party, Tab::Chat, Tab::Claims] {
            let menu = Menu {
                tab,
                ..Menu::default()
            };
            let widgets = menu.layout(&model, 800.0, 500.0);
            assert!(!widgets.iter().any(|w| matches!(
                w.control,
                Some(Control::RelaySetup | Control::ToggleAutoTrust | Control::RelayOff)
            )));
            assert!(!widgets.iter().any(|w| w.text == "Приглашения"));
        }
        for section in 0..7 {
            let menu = Menu {
                tab: Tab::Settings,
                settings_section: section,
                ..Menu::default()
            };
            for width in [240.0, 800.0] {
                let widgets = menu.layout(&model, width, 216.0);
                let controls: Vec<_> = widgets.iter().filter(|w| w.control.is_some()).collect();
                for (index, a) in controls.iter().enumerate() {
                    for b in &controls[index + 1..] {
                        let overlap = a.rect[0] < b.rect[0] + b.rect[2]
                            && b.rect[0] < a.rect[0] + a.rect[2]
                            && a.rect[1] < b.rect[1] + b.rect[3]
                            && b.rect[1] < a.rect[1] + a.rect[3];
                        assert!(
                            !overlap,
                            "section {section}: {:?} overlaps {:?}",
                            a.control, b.control
                        );
                    }
                }
                for widget in widgets {
                    if let Some(Control::EconomySetting(key, _)) = widget.control {
                        let group = super::super::claim_borders_economy::SETTINGS
                            .iter()
                            .find(|s| s.key == key)
                            .unwrap()
                            .group;
                        assert!(match section {
                            4 => group <= 4,
                            5 => group == 6,
                            6 => group == 5,
                            _ => false,
                        });
                    }
                }
            }
        }
    }
    #[test]
    fn invitations_are_actionable_in_mod_users_and_claim_filters_combine() {
        let mut model = ViewModel {
            party: vec![PartyRow {
                uuid: 42,
                name: "Alex".into(),
                code: "abcdef".into(),
                online: true,
                pending: true,
                ..PartyRow::default()
            }],
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Party,
            ..Menu::default()
        };
        assert_eq!(menu.party_indices(&model), vec![0]);
        assert_eq!(
            menu.activate(&model, 240.0, Control::PartyAccept(0)),
            Some(Action::Accept {
                code: "abcdef".into()
            })
        );
        assert_eq!(
            menu.activate(&model, 240.0, Control::PartyDecline(0)),
            Some(Action::Decline { uuid: 42 })
        );
        model.claim_rows = vec![
            ClaimRow {
                owner: "Alex".into(),
                foreign: false,
                dimension: "minecraft:overworld".into(),
                x: 0,
                z: 0,
                label: "Alex".into(),
            },
            ClaimRow {
                owner: "Other".into(),
                foreign: true,
                dimension: "minecraft:overworld".into(),
                x: 16,
                z: 0,
                label: "Other".into(),
            },
        ];
        menu.claim_owner = "alex".into();
        menu.claim_filter = 1;
        assert_eq!(menu.claim_indices(&model), vec![0]);
        menu.claim_filter = 2;
        assert!(menu.claim_indices(&model).is_empty());
    }
    #[test]
    fn quick_requests_use_server_presence_and_require_an_explicit_button() {
        let mut model = ViewModel {
            party: vec![PartyRow {
                uuid: 42,
                name: "Alex".into(),
                friend: true,
                server_online: true,
                online: false,
                ..PartyRow::default()
            }],
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Friends,
            ..Menu::default()
        };
        let tp = Control::PlayerRequest(PlayerRequest::Teleport);
        let trade = Control::PlayerRequest(PlayerRequest::Trade);
        assert_eq!(menu.activate(&model, 400.0, tp), None);
        assert_eq!(menu.activate(&model, 400.0, Control::Row(0)), None);
        assert_eq!(
            menu.activate(&model, 400.0, tp),
            Some(Action::PlayerRequest {
                kind: PlayerRequest::Teleport,
                uuid: 42,
                name: "Alex".into()
            })
        );
        // A local chat priority can use server commands without relay trust.
        model.party[0].friend = false;
        model.party[0].local_only = true;
        model.party[0].blocked = true;
        assert!(matches!(
            menu.activate(&model, 400.0, trade),
            Some(Action::PlayerRequest {
                kind: PlayerRequest::Trade,
                ..
            })
        ));
        model.party[0].server_online = false;
        assert_eq!(menu.activate(&model, 400.0, tp), None);
        assert_eq!(menu.activate(&model, 400.0, trade), None);
    }
    #[test]
    fn quick_requests_validate_current_identity_and_never_run_trade_subcommands() {
        let online = vec![(42, "Alex".into())];
        assert_eq!(
            PlayerRequest::Teleport
                .resolve(42, "alex", 1, &online, Language::Russian)
                .unwrap(),
            "/tpa Alex"
        );
        assert_eq!(
            PlayerRequest::Trade
                .resolve(42, "Alex", 1, &online, Language::Russian)
                .unwrap(),
            "/trade Alex"
        );
        assert!(
            PlayerRequest::Trade
                .resolve(99, "Alex", 1, &online, Language::Russian)
                .is_err()
        );
        assert!(
            PlayerRequest::Trade
                .resolve(42, "OldName", 1, &online, Language::Russian)
                .is_err()
        );
        assert!(
            PlayerRequest::Teleport
                .resolve(42, "Alex", 42, &online, Language::Russian)
                .is_err()
        );
        assert!(
            PlayerRequest::Teleport
                .resolve(42, "Alex", 1, &[], Language::Russian)
                .is_err()
        );
        for name in [
            "",
            "Alex Other",
            "@a",
            "Alex\n/op",
            "Привет",
            "12345678901234567",
        ] {
            assert!(
                PlayerRequest::Teleport
                    .command(name, Language::Russian)
                    .is_err()
            );
            assert!(
                PlayerRequest::Trade
                    .command(name, Language::Russian)
                    .is_err()
            );
        }
        for name in ["accept", "deny", "cancel", "money"] {
            assert!(
                PlayerRequest::Trade
                    .command(name, Language::Russian)
                    .is_err()
            );
        }
    }
    #[test]
    fn quick_request_buttons_fit_with_existing_party_controls() {
        let model = ViewModel::default();
        let menu = Menu {
            tab: Tab::Party,
            ..Menu::default()
        };
        for width in [240.0, 400.0, 800.0] {
            for height in [216.0, 300.0, 500.0] {
                let rows = menu.layout(&model, width, height);
                let mut footer: Vec<_> = rows
                    .iter()
                    .filter(|w| {
                        matches!(
                            w.control,
                            Some(
                                Control::PlayerRequest(_)
                                    | Control::Invite
                                    | Control::ToggleAutoTrust
                            )
                        )
                    })
                    .collect();
                assert_eq!(footer.len(), 2);
                footer.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
                for pair in footer.windows(2) {
                    assert!(pair[0].rect[0] + pair[0].rect[2] <= pair[1].rect[0]);
                }
            }
        }
    }
    #[test]
    fn important_people_are_visible_in_friends_without_granting_friend_rights() {
        let mut model = ViewModel {
            party: vec![
                PartyRow {
                    name: "Buddy".into(),
                    friend: true,
                    ..PartyRow::default()
                },
                PartyRow {
                    name: "Alex".into(),
                    online: true,
                    ..PartyRow::default()
                },
                PartyRow {
                    name: "Other".into(),
                    online: true,
                    ..PartyRow::default()
                },
            ],
            ..ViewModel::default()
        };
        model.priority.set("ALEX", 0xffaa00, true).unwrap();
        model.priority.set("Offline", 0xffaa00, true).unwrap();
        let menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Friends,
            ..Menu::default()
        };
        assert_eq!(menu.party_indices(&model), vec![0, 1]);
        assert!(!model.party[1].friend);
        let rows = menu.layout(&model, 800.0, 500.0);
        assert!(
            rows.iter()
                .any(|r| r.text.contains("Alex") && r.text.contains("Важный"))
        );
        assert!(menu.important_names(&model).iter().any(|n| n == "offline"));
        assert!(!model.experimental.allowed);
    }
    #[test]
    fn friends_tab_can_add_and_remove_an_offline_priority_by_nickname() {
        let mut model = ViewModel::default();
        let mut menu = Menu {
            tab: Tab::Party,
            ..Menu::default()
        };
        let size = [240.0, 216.0];
        let click = |menu: &mut Menu, model: &ViewModel, control| {
            let [x, y, w, h] = menu
                .layout(model, size[0], size[1])
                .into_iter()
                .find(|widget| widget.control == Some(control))
                .unwrap()
                .rect;
            menu.click(model, size, [x + w / 2.0, y + h / 2.0])
        };
        click(
            &mut menu,
            &model,
            Control::PartyFilter(PartyFilter::Important),
        );
        click(&mut menu, &model, Control::Field(Field::PriorityName));
        menu.paste("Offline_Player");
        let Some(Action::SetPriority(prefs)) = click(&mut menu, &model, Control::PrioritySave)
        else {
            panic!("saving an offline priority should update settings");
        };
        assert!(prefs.rules.contains_key("offline_player"));
        model.priority = prefs;
        menu.priority_name.clear();
        click(&mut menu, &model, Control::PriorityRow(0));
        assert_eq!(menu.priority_name, "offline_player");
        let Some(Action::SetPriority(prefs)) = click(&mut menu, &model, Control::PriorityRemove)
        else {
            panic!("removing an offline priority should update settings");
        };
        assert!(prefs.rules.is_empty());
    }
    fn click_control(
        menu: &mut Menu,
        model: &ViewModel,
        control: Control,
        size: [f32; 2],
    ) -> Option<Action> {
        let [x, y, w, h] = menu
            .layout(model, size[0], size[1])
            .into_iter()
            .find(|widget| widget.control == Some(control))
            .unwrap_or_else(|| panic!("no widget for {control:?}"))
            .rect;
        menu.click(model, size, [x + w / 2.0, y + h / 2.0])
    }
    #[test]
    fn important_colour_picker_recolours_a_saved_rule_at_once() {
        let mut model = ViewModel::default();
        model.priority.set("Alex", 0xffcc66, true).unwrap();
        model.priority.set("Berta", 0xffffff, false).unwrap();
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Important,
            priority_name: "Alex".into(),
            ..Menu::default()
        };
        let swatch = priority::COLORS[4];
        let Some(Action::SetPriority(prefs)) = click_control(
            &mut menu,
            &model,
            Control::PrioritySwatch(swatch),
            [400.0, 300.0],
        ) else {
            panic!("picking a colour for a saved rule should update settings");
        };
        assert_eq!(prefs.rules["alex"].color, swatch);
        assert!(prefs.rules["alex"].pinned);
        assert_eq!(prefs.rules["berta"], model.priority.rules["berta"]);
        assert_eq!(menu.priority_color, format!("#{swatch:06X}"));
        // The picker rings the colour the field now holds.
        let widgets = menu.layout(&model, 400.0, 300.0);
        for widget in &widgets {
            if let Some(Control::PrioritySwatch(color)) = widget.control {
                assert_eq!(widget.selected, color == swatch, "{color:06X}");
            }
        }
    }
    #[test]
    fn important_colour_picker_prefills_the_colour_of_a_new_player() {
        let model = ViewModel::default();
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Important,
            priority_name: "Newbie".into(),
            ..Menu::default()
        };
        let size = [400.0, 300.0];
        let swatch = priority::COLORS[1];
        assert!(
            click_control(&mut menu, &model, Control::PrioritySwatch(swatch), size).is_none(),
            "a name without a rule only takes the colour into the field"
        );
        assert_eq!(menu.priority_color, format!("#{swatch:06X}"));
        assert!(model.priority.rules.is_empty());
        let Some(Action::SetPriority(prefs)) =
            click_control(&mut menu, &model, Control::PrioritySave, size)
        else {
            panic!("saving should keep the picked colour");
        };
        assert_eq!(prefs.rules["newbie"].color, swatch);
    }
    #[test]
    fn important_colour_dialog_maps_the_square_and_the_hue_bar() {
        let mut picker = Picker::new(0xff2e8c);
        let (hue, sat, val) = (picker.hue, picker.sat, picker.val);
        assert!(hue > 320.0 && hue < 345.0, "{hue}");
        assert!(sat > 0.8 && val > 0.9);
        let square = [100.0, 50.0, 120.0, 80.0];
        picker.square_at(square, [100.0, 50.0]);
        assert_eq!((picker.sat, picker.val), (0.0, 1.0));
        picker.square_at(square, [220.0, 130.0]);
        assert_eq!((picker.sat, picker.val), (1.0, 0.0));
        // A cursor outside the square is clamped, not wrapped.
        picker.square_at(square, [-40.0, 400.0]);
        assert_eq!((picker.sat, picker.val), (0.0, 0.0));
        assert_eq!(picker.color(), 0x000000);
        picker.hue_at([100.0, 200.0, 120.0, 12.0], [160.0, 206.0]);
        assert!((picker.hue - 180.0).abs() < 0.001);
        picker.hue_at([100.0, 200.0, 120.0, 12.0], [999.0, 206.0]);
        assert_eq!(picker.hue, 360.0);
        // An unseeded dialog keeps the colour it was opened with.
        assert_eq!(Picker::new(0x336699).color(), 0x336699);
    }
    #[test]
    fn important_colour_dialog_opens_from_the_page_and_fits_the_screen() {
        let mut model = ViewModel::default();
        model.priority.set("Alex", 0xffcc66, true).unwrap();
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Important,
            priority_name: "Alex".into(),
            ..Menu::default()
        };
        let size = [400.0, 300.0];
        assert!(click_control(&mut menu, &model, Control::PriorityPicker, size).is_none());
        let picker = menu.priority_picker.expect("the chip opens the dialog");
        assert_eq!(picker.color(), 0xffcc66);
        let widgets = menu.layout(&model, size[0], size[1]);
        // The page is replaced: no list rows, no Save button behind the dialog.
        assert!(!widgets.iter().any(|w| matches!(
            w.control,
            Some(Control::PriorityRow(_) | Control::PrioritySave)
        )));
        for control in [
            Control::PriorityPickerSquare,
            Control::PriorityPickerHue,
            Control::PriorityPickerOk,
            Control::PriorityPickerCancel,
        ] {
            let widget = widgets
                .iter()
                .find(|w| w.control == Some(control))
                .unwrap_or_else(|| panic!("no {control:?}"));
            assert!(widget.rect[0] >= 0.0 && widget.rect[1] >= 0.0);
            assert!(widget.rect[0] + widget.rect[2] <= size[0]);
            assert!(widget.rect[1] + widget.rect[3] <= size[1]);
        }
        // Escape closes without keeping the picked colour.
        menu.priority_color = "#123456".into();
        menu.open_picker();
        assert!(menu.key("key.keyboard.escape", 0));
        assert!(menu.priority_picker.is_none());
        assert_eq!(menu.priority_color, "#123456");
    }
    #[test]
    fn important_colour_dialog_previews_until_done() {
        let mut model = ViewModel::default();
        model.priority.set("Alex", 0xffcc66, true).unwrap();
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Important,
            priority_name: "Alex".into(),
            ..Menu::default()
        };
        let size = [400.0, 300.0];
        menu.open_picker();
        // Red hue, so the square's corner is a predictable colour.
        menu.priority_picker.as_mut().unwrap().hue = 0.0;
        let square = menu
            .layout(&model, size[0], size[1])
            .into_iter()
            .find(|w| w.control == Some(Control::PriorityPickerSquare))
            .unwrap()
            .rect;
        // Pressing the top-right corner previews a red at nearly full saturation and value.
        let action = menu.click(&model, size, [square[0] + square[2] - 1.0, square[1] + 1.0]);
        assert!(action.is_none(), "a press only previews");
        let picked = menu.picked_color();
        let (r, g, b) = ((picked >> 16) & 0xff, (picked >> 8) & 0xff, picked & 0xff);
        assert!(r > 240 && g < 16 && b < 16, "{picked:06X}");
        assert_eq!(menu.priority_color, format!("#{picked:06X}"));
        menu.picker_release();
        // Nothing was saved while only previewing: the rule still holds its old colour.
        assert_eq!(model.priority.rules["alex"].color, 0xffcc66);
        // Done stores the previewed colour and closes the dialog.
        let prefs = match menu.activate(&model, 300.0, Control::PriorityPickerOk) {
            Some(Action::SetPriority(prefs)) => prefs,
            _ => panic!("Done stores the colour"),
        };
        assert_eq!(prefs.rules["alex"].color, picked);
        assert!(menu.priority_picker.is_none());
        assert_eq!(menu.priority_color, format!("#{picked:06X}"));
        // Cancel after a preview restores the field and stores nothing.
        menu.open_picker();
        menu.priority_picker.as_mut().unwrap().set(0x0000ff);
        menu.priority_color = "#0000FF".into();
        assert!(
            menu.activate(&model, 300.0, Control::PriorityPickerCancel)
                .is_none()
        );
        assert_eq!(menu.priority_color, format!("#{picked:06X}"));
        assert_eq!(model.priority.rules["alex"].color, 0xffcc66);
    }
    #[test]
    fn important_colour_picker_fits_the_panel_at_every_size() {
        let mut model = ViewModel::default();
        model.priority.set("Offline", 0xffcc66, true).unwrap();
        let menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Important,
            ..Menu::default()
        };
        for (w, h) in [
            (240.0, 216.0),
            (320.0, 240.0),
            (800.0, 500.0),
            (1280.0, 720.0),
        ] {
            let widgets = menu.layout(&model, w, h);
            let swatches: Vec<&Widget> = widgets
                .iter()
                .filter(|x| matches!(x.control, Some(Control::PrioritySwatch(_))))
                .collect();
            assert_eq!(swatches.len(), priority::COLORS.len(), "{w}x{h}");
            let previous = widgets
                .iter()
                .find(|x| x.control == Some(Control::Previous))
                .unwrap();
            let next = widgets
                .iter()
                .find(|x| x.control == Some(Control::Next))
                .unwrap();
            let row = swatches[0].rect[1];
            for swatch in &swatches {
                assert_eq!(swatch.rect[1], row, "{w}x{h} swatches share one row");
                assert!(
                    (12.0..=26.0).contains(&swatch.rect[2]),
                    "{w}x{h} swatch width {}",
                    swatch.rect[2]
                );
                assert!(
                    swatch.rect[0] + swatch.rect[2] <= previous.rect[0],
                    "{w}x{h} picker runs into the paging arrows"
                );
            }
            for pair in swatches.windows(2) {
                assert!(pair[0].rect[0] + pair[0].rect[2] <= pair[1].rect[0]);
            }
            for other in widgets.iter().filter(|x| {
                matches!(
                    x.control,
                    Some(
                        Control::PriorityRow(_)
                            | Control::Field(Field::PriorityName)
                            | Control::Field(Field::PriorityColor)
                            | Control::PrioritySave
                            | Control::PriorityRemove
                    )
                )
            }) {
                assert!(
                    other.rect[1] + other.rect[3] <= row,
                    "{w}x{h} picker covers {:?}",
                    other.control
                );
            }
            assert!(next.rect[0] + next.rect[2] <= w, "{w}x{h} paging runs off");
        }
    }
    #[test]
    fn manual_priorities_show_without_relay_and_never_offer_friendship_actions() {
        let mut model = ViewModel::default();
        model.priority.set("Offline", 0xabcdef, true).unwrap();
        model.priority.set("Alex", 0xabcdef, true).unwrap();
        append_important_rows(
            &mut model.party,
            &model.priority,
            &[(42, "Alex".into())],
            Language::Russian,
        );
        assert_eq!(model.party.len(), 2);
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Friends,
            selected: Some(0),
            ..Menu::default()
        };
        assert_eq!(menu.party_indices(&model).len(), 2);
        assert!(model.party.iter().all(|row| row.local_only && !row.friend));
        assert_eq!(menu.activate(&model, 400.0, Control::Invite), None);
        menu.party_filter = PartyFilter::Users;
        assert!(menu.party_indices(&model).is_empty());
        menu.party_filter = PartyFilter::Friends;
        let mut next = model.clone();
        next.party.reverse();
        menu.reconcile(&model, &next, 400.0);
        assert_eq!(menu.selected, Some(1));
    }

    #[test]
    fn experimental_permission_does_not_activate_from_opening_menu() {
        let model = ViewModel::default();
        let menu = Menu {
            tab: Tab::Experimental,
            ..Menu::default()
        };
        let rows = menu.layout(&model, 800.0, 500.0);
        assert!(
            rows.iter()
                .any(|r| r.text.contains("Разрешить подсветку: выкл."))
        );
        assert!(!model.experimental.allowed && !model.experimental.prediction);
    }

    #[test]
    fn experimental_controls_fit_compact_panels() {
        let model = ViewModel::default();
        let menu = Menu {
            tab: Tab::Experimental,
            ..Menu::default()
        };
        for height in [200.0, 216.0, 240.0, 256.0, 280.0, 300.0, 500.0] {
            let rows = menu.layout(&model, 360.0, height);
            let controls: Vec<_> = rows
                .iter()
                .filter(|r| {
                    matches!(
                        r.control,
                        Some(
                            Control::ExperimentalAllowed
                                | Control::ExperimentalSource
                                | Control::ExperimentalRange(_)
                                | Control::ExperimentalOreToggle(_)
                        )
                    )
                })
                .collect();
            assert_eq!(controls.len(), 5 + experimental::ORES.len());
            for (i, a) in controls.iter().enumerate() {
                for b in &controls[i + 1..] {
                    assert!(
                        a.rect[1] + a.rect[3] <= b.rect[1] || a.rect[0] + a.rect[2] <= b.rect[0],
                        "{:?} overlaps {:?}",
                        a.rect,
                        b.rect
                    );
                }
            }
            let hint = rows.iter().find(|r| r.text.starts_with("O —")).unwrap();
            for tile in controls.iter().skip(2) {
                assert!(tile.rect[2] >= 16.0 && tile.rect[0] + tile.rect[2] <= 360.0);
                assert!(tile.rect[1] + tile.rect[3] <= hint.rect[1]);
            }
        }
    }

    #[test]
    fn ore_tiles_toggle_their_own_bit_and_ignore_unknown_ores() {
        let mut menu = Menu {
            tab: Tab::Experimental,
            ..Menu::default()
        };
        let model = ViewModel::default();
        let before = model.experimental.ores;
        for kind in 0..experimental::ORES.len() as u8 {
            let Some(Action::SetExperimental(p)) =
                menu.activate(&model, 360.0, Control::ExperimentalOreToggle(kind))
            else {
                panic!("tile {kind} produced no preference change");
            };
            assert_eq!(p.ores, before ^ (1 << kind));
        }
        let Some(Action::SetExperimental(p)) =
            menu.activate(&model, 360.0, Control::ExperimentalOreToggle(200))
        else {
            panic!("unknown tile should leave preferences as they are");
        };
        assert_eq!(p.ores, before);
    }

    #[test]
    fn seed_prediction_range_buttons_save_each_choice_in_both_languages() {
        for language in [Language::Russian, Language::English] {
            let mut menu = Menu {
                tab: Tab::Experimental,
                language,
                ..Menu::default()
            };
            let mut model = ViewModel::default();
            model.experimental.prediction = true;
            for radius in [1, 2, 0] {
                let rows = menu.layout(&model, 360.0, 200.0);
                let row = rows
                    .iter()
                    .find(|row| row.control == Some(Control::ExperimentalRange(radius)))
                    .unwrap();
                let mouse = [
                    row.rect[0] + row.rect[2] * 0.5,
                    row.rect[1] + row.rect[3] * 0.5,
                ];
                let Some(Action::SetExperimental(p)) = menu.click(&model, [360.0, 200.0], mouse)
                else {
                    panic!("range click did not save preferences")
                };
                assert_eq!(p.prediction_radius, radius);
                assert_eq!(p.ores, model.experimental.ores);
                assert_eq!(p.allowed, model.experimental.allowed);
                assert!(p.prediction);
                model.experimental = p;
                let rows = menu.layout(&model, 360.0, 200.0);
                assert!(rows.iter().any(|row| row.control
                    == Some(Control::ExperimentalRange(radius))
                    && row.selected));
            }
        }
    }

    #[test]
    fn original_first_switch_names_both_states_and_toggles_back() {
        for (language, normal, inverted) in [
            (
                Language::Russian,
                "Чат: перевод, с Alt: оригинал",
                "Чат: оригинал, с Alt: перевод",
            ),
            (
                Language::English,
                "Chat: translation, with Alt: original",
                "Chat: original, with Alt: translation",
            ),
        ] {
            let mut menu = Menu {
                tab: Tab::Settings,
                settings_section: 3,
                chat_section: ChatSection::Appearance,
                language,
                ..Menu::default()
            };
            let mut model = ViewModel {
                language,
                ..ViewModel::default()
            };
            for (text, next) in [(normal, true), (inverted, false)] {
                let size = [320.0, 224.0];
                let row = reveal_control(&mut menu, &model, size, Control::ChatOriginalFirst);
                assert_eq!(row.text, text);
                let Some(Action::SetChat(p)) =
                    menu.activate(&model, 224.0, Control::ChatOriginalFirst)
                else {
                    panic!("the switch changes chat preferences");
                };
                assert_eq!(p.original_first, next);
                model.chat_preferences = p;
            }
        }
    }
    #[test]
    fn team_chat_colour_opens_the_colour_wheel_and_saves_only_on_done() {
        for language in [Language::Russian, Language::English] {
            let mut menu = Menu {
                tab: Tab::Settings,
                settings_section: 3,
                chat_section: ChatSection::Appearance,
                language,
                ..Menu::default()
            };
            let model = ViewModel {
                language,
                ..ViewModel::default()
            };
            let size = [400.0, 300.0];
            let button = reveal_control(&mut menu, &model, [320.0, 224.0], Control::ChatTeamColor);
            assert!(button.text.contains("#77D9B0"), "{}", button.text);
            menu.priority_color = "#123456".into();
            assert!(
                menu.activate(&model, 224.0, Control::ChatTeamColor)
                    .is_none()
            );
            let dialog = menu.layout(&model, size[0], size[1]);
            assert!(
                dialog.iter().any(|w| w.text.contains("Team chat colour")
                    || w.text.contains("Цвет командного чата"))
            );
            assert_eq!(menu.picked_color(), 0x77d9b0);
            // Dragging the wheel previews without touching the Important player field.
            menu.priority_picker.as_mut().unwrap().hue = 0.0;
            let square = dialog
                .iter()
                .find(|w| w.control == Some(Control::PriorityPickerSquare))
                .unwrap()
                .rect;
            assert!(
                menu.click(&model, size, [square[0] + square[2] - 1.0, square[1] + 1.0])
                    .is_none()
            );
            menu.picker_release();
            let picked = menu.picked_color();
            assert_eq!(menu.priority_color, "#123456");
            let Some(Action::SetChat(p)) = menu.activate(&model, 300.0, Control::PriorityPickerOk)
            else {
                panic!("Done stores the team chat colour");
            };
            assert_eq!(p.team_color, picked);
            assert_eq!(p.width, model.chat_preferences.width);
            assert!(menu.priority_picker.is_none() && !menu.team_picker);
            // Cancel and Escape keep the stored colour and the Important player field.
            assert!(
                menu.activate(&model, 224.0, Control::ChatTeamColor)
                    .is_none()
            );
            menu.priority_picker.as_mut().unwrap().set(0x0000ff);
            assert!(
                menu.activate(&model, 300.0, Control::PriorityPickerCancel)
                    .is_none()
            );
            assert!(
                menu.activate(&model, 224.0, Control::ChatTeamColor)
                    .is_none()
            );
            assert!(menu.key("key.keyboard.escape", 0));
            assert!(menu.priority_picker.is_none() && !menu.team_picker);
            assert_eq!(menu.priority_color, "#123456");
        }
    }
    #[test]
    fn global_chat_switch_sits_in_the_appearance_section_and_toggles_both_ways() {
        for language in [Language::Russian, Language::English] {
            let mut menu = Menu {
                tab: Tab::Settings,
                settings_section: 3,
                chat_section: ChatSection::Appearance,
                language,
                ..Menu::default()
            };
            let mut model = ViewModel {
                language,
                ..ViewModel::default()
            };
            // The settings pages scroll: the switch is on one of them, in view and inside the panel.
            for size in [[320.0, 224.0], [800.0, 480.0]] {
                let switch = reveal_control(&mut menu, &model, size, Control::ChatGlobal);
                assert!(switch.rect[2] > 20.0 && switch.rect[0] + switch.rect[2] <= size[0]);
                assert!(!switch.selected);
            }
            let Some(Action::SetChat(p)) = menu.activate(&model, 224.0, Control::ChatGlobal) else {
                panic!("the switch must update the chat preferences");
            };
            assert!(p.hide_global);
            assert_eq!(p.width, model.chat_preferences.width);
            model.chat_preferences = p;
            let switch = reveal_control(&mut menu, &model, [320.0, 224.0], Control::ChatGlobal);
            assert!(switch.selected);
            assert!(switch.text.contains("friends only") || switch.text.contains("только друзья"));
            let Some(Action::SetChat(p)) = menu.activate(&model, 224.0, Control::ChatGlobal) else {
                panic!();
            };
            assert!(!p.hide_global);
            // It is no longer in the Spam section, so that section is as it was.
            menu.chat_section = ChatSection::Spam;
            assert!(
                !menu
                    .layout(&model, 320.0, 224.0)
                    .iter()
                    .any(|r| r.control == Some(Control::ChatGlobal))
            );
        }
    }

    #[test]
    fn the_schematic_tools_send_their_actions_and_show_the_second_row_only_in_use() {
        let mut model = ViewModel::default();
        let mut menu = Menu {
            tab: Tab::Schematics,
            ..Menu::default()
        };
        assert!(matches!(
            menu.activate(&model, 400.0, Control::SchematicVerify),
            Some(Action::SchematicVerify)
        ));
        assert!(matches!(
            menu.activate(&model, 400.0, Control::SchematicVerifyKind),
            Some(Action::SchematicVerifyKind)
        ));
        assert!(matches!(
            menu.activate(&model, 400.0, Control::SchematicVerifyReport),
            Some(Action::SchematicVerifyReport)
        ));
        for edit in [
            SelectionEdit::Corner1,
            SelectionEdit::Corner2,
            SelectionEdit::NewBox,
            SelectionEdit::Save,
            SelectionEdit::Clear,
        ] {
            assert!(matches!(
                menu.activate(&model, 400.0, Control::SchematicSelect(edit)),
                Some(Action::SchematicSelection(e)) if e == edit
            ));
        }
        let has = |model: &ViewModel, control: Control| {
            menu.layout(model, 800.0, 500.0)
                .iter()
                .any(|w| w.control == Some(control))
        };
        assert!(has(&model, Control::SchematicVerify));
        assert!(has(&model, Control::SchematicSelect(SelectionEdit::Save)));
        assert!(!has(&model, Control::SchematicVerifyKind));
        assert!(!has(&model, Control::SchematicSelect(SelectionEdit::Clear)));
        model.schematic_verify = Some("All".into());
        model.schematic_selection = "3x3x3 · 1 reg.".into();
        assert!(has(&model, Control::SchematicVerifyKind));
        assert!(has(&model, Control::SchematicVerifyReport));
        assert!(has(&model, Control::SchematicSelect(SelectionEdit::NewBox)));
        assert!(has(&model, Control::SchematicSelect(SelectionEdit::Clear)));
    }

    use super::*;
    #[test]
    fn snapshots_keep_waypoint_identity_and_preserve_edits() {
        let row = |id| WaypointRow {
            id,
            name: format!("Point {id}"),
            detail: String::new(),
            color: 0,
        };
        let old = ViewModel {
            waypoints: vec![row(1), row(2)],
            ..ViewModel::default()
        };
        let mut menu = Menu {
            selected: Some(1),
            name: "Edited name".into(),
            page: 9,
            ..Menu::default()
        };
        let next = ViewModel {
            waypoints: vec![row(2)],
            ..ViewModel::default()
        };
        menu.reconcile(&old, &next, 240.0);
        assert_eq!(menu.selected, Some(0));
        assert_eq!(menu.page, 0);
        assert_eq!(menu.name, "Edited name");
        menu.reconcile(&next, &ViewModel::default(), 240.0);
        assert_eq!(menu.selected, None);
    }
    #[test]
    fn disabled_master_preserves_independent_visibility_when_adjusting_opacity() {
        let mut model = ViewModel::default();
        model.claims.enabled = false;
        let mut menu = Menu {
            tab: Tab::Claims,
            ..Menu::default()
        };
        let Some(Action::SetClaims(updated)) = menu.activate(
            &model,
            240.0,
            Control::BorderAdjust(BorderOption::Opacity, 1),
        ) else {
            panic!("opacity must produce a settings action");
        };
        assert!(!updated.enabled);
        assert!(updated.own_visible);
        assert!(updated.friends_visible);
        assert_ne!(updated.opacity, model.claims.opacity);
        let Some(Action::SetClaims(enabled)) =
            menu.activate(&model, 240.0, Control::BordersEnabled)
        else {
            panic!("master must produce a settings action");
        };
        assert!(enabled.enabled);
        assert_eq!(enabled.own_visible, model.claims.own_visible);
        assert_eq!(enabled.friends_visible, model.claims.friends_visible);
    }
    #[test]
    fn controls_fit_minimum_gui() {
        for tab in [
            Tab::Waypoints,
            Tab::Party,
            Tab::Claims,
            Tab::Chat,
            Tab::Experimental,
        ] {
            let menu = Menu {
                tab,
                ..Menu::default()
            };
            for widget in menu.layout(&ViewModel::default(), 320.0, 240.0) {
                assert!(widget.rect[0] >= 0.0 && widget.rect[1] >= 0.0);
                assert!(widget.rect[0] + widget.rect[2] <= 320.0);
                assert!(widget.rect[1] + widget.rect[3] <= 240.0);
            }
        }
    }
    #[test]
    fn managed_relay_status_fits_minimum_gui_without_text_inputs() {
        let model = ViewModel {
            relay: "Connecting to WebSocket relay…".into(),
            ..ViewModel::default()
        };
        let menu = Menu {
            tab: Tab::Party,
            relay_setup: true,
            ..Menu::default()
        };
        let widgets = menu.layout(&model, 320.0, 240.0);
        for w in &widgets {
            assert!(
                w.rect[0] >= 0.0
                    && w.rect[1] >= 0.0
                    && w.rect[0] + w.rect[2] <= 320.0
                    && w.rect[1] + w.rect[3] <= 240.0
            );
            assert!(!matches!(w.control, Some(Control::Field(_))));
        }
        assert!(widgets.iter().any(|w| w.text == model.relay));
        assert!(
            widgets
                .iter()
                .any(|w| w.control == Some(Control::RelayConnect))
        );
        assert!(
            widgets
                .iter()
                .any(|w| w.control == Some(Control::ToggleAutoRelay))
        );
    }
    #[test]
    fn selecting_an_invitation_does_not_accept_until_explicit_click() {
        let model = ViewModel {
            party: vec![PartyRow {
                uuid: 42,
                name: "Friend".into(),
                code: "abcdef0123456789abcdef01".into(),
                pending: true,
                online: true,
                ..PartyRow::default()
            }],
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Party,
            party_filter: PartyFilter::Invitations,
            ..Menu::default()
        };
        assert_eq!(menu.activate(&model, 240.0, Control::Row(0)), None);
        assert!(menu.peer_code.is_empty());
        assert_eq!(
            menu.activate(&model, 240.0, Control::Accept),
            Some(Action::Accept {
                code: model.party[0].code.clone()
            })
        );
        assert_eq!(menu.activate(&model, 240.0, Control::Invite), None);
    }
    #[test]
    fn remove_uses_selected_friend_and_never_peer_code_input() {
        let model = ViewModel {
            party: vec![PartyRow {
                name: "SavedFriend".into(),
                code: "a".repeat(24),
                detail: String::new(),
                pending: false,
                friend: true,
                ..PartyRow::default()
            }],
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Party,
            peer_code: "b".repeat(24),
            selected: Some(0),
            ..Menu::default()
        };
        assert_eq!(
            menu.activate(&model, 240.0, Control::Remove),
            Some(Action::RemoveFriend {
                name: "SavedFriend".into()
            })
        );
    }
    #[test]
    fn relay_navigation_does_not_retry_until_explicit_click() {
        let old = ViewModel {
            relay: "Disconnected".into(),
            ..ViewModel::default()
        };
        let next = ViewModel {
            relay: "Connecting".into(),
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Party,
            ..Menu::default()
        };
        assert_eq!(menu.activate(&old, 240.0, Control::RelaySetup), None);
        menu.reconcile(&old, &next, 240.0);
        assert!(menu.key("key.keyboard.tab", 0));
        assert!(menu.focus.is_none());
        assert_eq!(
            menu.activate(&next, 240.0, Control::Tab(Tab::Waypoints)),
            None
        );
        assert_eq!(
            menu.activate(&next, 240.0, Control::RelayConnect),
            Some(Action::RelayConnect)
        );
    }

    #[test]
    fn network_status_has_no_text_focus_and_does_not_block_schematic_fields() {
        let model = ViewModel {
            experiments_accepted: true,
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Settings,
            settings_section: 1,
            ..Menu::default()
        };
        assert!(menu.key("key.keyboard.tab", 0));
        assert!(menu.focus.is_none());
        let _ = menu.activate(&model, 240.0, Control::Tab(Tab::Schematics));
        assert!(menu.key("key.keyboard.tab", 0));
        assert_eq!(menu.focus, Some(Field::SchematicOrigin));
    }
    #[test]
    fn users_are_invited_by_selection_without_exposing_codes() {
        let mut model = ViewModel {
            party: vec![PartyRow {
                uuid: 42,
                name: "Friend".into(),
                code: "abcdef0123456789abcdef01".into(),
                online: true,
                ..PartyRow::default()
            }],
            ..ViewModel::default()
        };
        let mut menu = Menu {
            tab: Tab::Party,
            ..Menu::default()
        };
        assert_eq!(menu.activate(&model, 240.0, Control::Invite), None);
        menu.activate(&model, 240.0, Control::Row(0));
        assert_eq!(
            menu.activate(&model, 240.0, Control::Invite),
            Some(Action::Invite {
                code: model.party[0].code.clone()
            })
        );
        for w in menu.layout(&model, 320.0, 240.0) {
            assert!(!w.text.contains(&model.party[0].code));
            assert_ne!(w.control, Some(Control::Field(Field::PeerCode)));
        }
        model.party[0].blocked = true;
        assert_eq!(menu.activate(&model, 240.0, Control::Invite), None);
    }
    #[test]
    fn pasted_code_is_bounded() {
        let mut menu = Menu {
            focus: Some(Field::PeerCode),
            ..Menu::default()
        };
        menu.paste("ABCDEF0123456789abcdef01NOT_HEX_extra");
        assert_eq!(menu.peer_code, "ABCDEF0123456789abcdef01");
    }
    #[test]
    fn unicode_backspace_is_safe_and_bounded() {
        let mut m = Menu {
            focus: Some(Field::Name),
            ..Menu::default()
        };
        for _ in 0..100 {
            m.character('я');
        }
        assert_eq!(m.name.chars().count(), 48);
        m.key("key.keyboard.backspace", 0);
        assert_eq!(m.name.chars().count(), 47);
        m.key("key.keyboard.a", 2);
        assert_eq!(m.selection(), 0..m.name.len());
        m.character('й');
        assert_eq!(m.name, "й");
    }
    #[test]
    fn empty_selection_and_invalid_color_cannot_mutate() {
        let mut m = Menu {
            name: "Дом".into(),
            color: "#xyz".into(),
            ..Menu::default()
        };
        let v = ViewModel::default();
        assert_eq!(m.activate(&v, 300.0, Control::Add), None);
        assert_eq!(m.activate(&v, 300.0, Control::Delete), None);
    }
    #[test]
    fn screen_geometry_is_clickable_in_gui_pixels() {
        let mut m = Menu::default();
        let v = ViewModel::default();
        let selector = m
            .layout(&v, 400.0, 280.0)
            .into_iter()
            .find(|w| w.control == Some(Control::NavigationMenu))
            .unwrap()
            .rect;
        m.click(&v, [400.0, 280.0], [selector[0] + 1.0, selector[1] + 1.0]);
        let rect = m
            .layout(&v, 400.0, 280.0)
            .iter()
            .find(|w| w.control == Some(Control::Tab(Tab::Party)))
            .unwrap()
            .rect;
        m.click(&v, [400.0, 280.0], [rect[0] + 1.0, rect[1] + 1.0]);
        assert_eq!(m.tab, Tab::Party);
    }
    #[test]
    fn edits_in_middle_and_unicode_selection_work() {
        let mut m = Menu {
            name: "ksadk1a2s".into(),
            focus: Some(Field::Name),
            ..Menu::default()
        };
        m.key("key.keyboard.home", 0);
        m.key("key.keyboard.delete", 0);
        m.character('K');
        assert_eq!(m.name, "Ksadk1a2s");
        m.key("key.keyboard.right", 1);
        m.key("key.keyboard.right", 1);
        assert_eq!(m.selected_text(), "sa");
        m.paste("я");
        assert_eq!(m.name, "Kяdk1a2s");
        m.key("key.keyboard.left", 0);
        m.key("key.keyboard.delete", 0);
        assert_eq!(m.name, "Kdk1a2s");
    }
    #[test]
    fn all_chat_settings_pages_fit_small_gui_and_keep_controls_separate() {
        for section in [
            ChatSection::Appearance,
            ChatSection::Notifications,
            ChatSection::Spam,
        ] {
            let menu = Menu {
                tab: Tab::Settings,
                settings_section: 3,
                chat_section: section,
                ..Menu::default()
            };
            let widgets = menu.layout(&ViewModel::default(), 320.0, 240.0);
            for widget in &widgets {
                let [x, y, w, h] = widget.rect;
                assert!(x >= 0.0 && y >= 0.0 && x + w <= 320.0 && y + h <= 240.0);
            }
            let controls: Vec<_> = widgets.iter().filter(|w| w.control.is_some()).collect();
            for (i, a) in controls.iter().enumerate() {
                for b in controls.iter().skip(i + 1) {
                    assert!(
                        a.rect[0] + a.rect[2] <= b.rect[0]
                            || b.rect[0] + b.rect[2] <= a.rect[0]
                            || a.rect[1] + a.rect[3] <= b.rect[1]
                            || b.rect[1] + b.rect[3] <= a.rect[1],
                        "overlapping controls"
                    );
                }
            }
        }
    }
    #[test]
    fn chat_spacing_control_toggles_and_resets_in_both_languages() {
        for (language, caption) in [
            (Language::English, "Compact messages"),
            (Language::Russian, "Компактные сообщения"),
        ] {
            let mut menu = Menu {
                language,
                tab: Tab::Settings,
                settings_section: 3,
                chat_section: ChatSection::Appearance,
                ..Menu::default()
            };
            let mut model = ViewModel {
                language,
                ..ViewModel::default()
            };
            let button = reveal_control(
                &mut menu,
                &model,
                [320.0, 240.0],
                Control::ChatCompactMessages,
            );
            assert!(button.text.starts_with(caption));
            let Some(Action::SetChat(p)) = menu.activate(&model, 224.0, button.control.unwrap())
            else {
                panic!("spacing must update chat preferences");
            };
            assert!(p.compact_messages);
            assert_eq!(p.scale, model.chat_preferences.scale);
            model.chat_preferences = p;
            let Some(Action::SetChat(p)) = menu.activate(&model, 224.0, button.control.unwrap())
            else {
                panic!();
            };
            assert!(!p.compact_messages);
            let Some(Action::SetChat(p)) = menu.activate(&model, 224.0, Control::ChatReset) else {
                panic!();
            };
            assert!(!p.compact_messages);
        }
    }
    #[test]
    fn claims_sections_are_grouped_fit_small_gui_and_custom_colours_apply() {
        let model = ViewModel {
            claim_rows: (0..20)
                .map(|i| ClaimRow {
                    owner: "Alex".into(),
                    foreign: false,
                    dimension: "minecraft:overworld".into(),
                    x: i * 16,
                    z: 0,
                    label: format!("Чанк {i}"),
                })
                .collect(),
            ..ViewModel::default()
        };
        for section in [
            ClaimsSection::Map,
            ClaimsSection::Borders,
            ClaimsSection::Colours,
            ClaimsSection::Storage,
            ClaimsSection::List,
        ] {
            let menu = Menu {
                tab: Tab::Claims,
                claims_section: section,
                ..Menu::default()
            };
            let widgets = menu.layout(&model, 320.0, 240.0);
            for w in &widgets {
                assert!(
                    w.rect[0] >= 0.0
                        && w.rect[1] >= 0.0
                        && w.rect[0] + w.rect[2] <= 320.0
                        && w.rect[1] + w.rect[3] <= 240.0
                );
            }
            let controls: Vec<_> = widgets.iter().filter(|w| w.control.is_some()).collect();
            for (i, a) in controls.iter().enumerate() {
                for b in controls.iter().skip(i + 1) {
                    assert!(
                        a.rect[0] + a.rect[2] <= b.rect[0]
                            || b.rect[0] + b.rect[2] <= a.rect[0]
                            || a.rect[1] + a.rect[3] <= b.rect[1]
                            || b.rect[1] + b.rect[3] <= a.rect[1]
                    );
                }
            }
        }
        let mut menu = Menu {
            tab: Tab::Claims,
            claims_section: ClaimsSection::Colours,
            focus: Some(Field::OwnClaimColor),
            own_claim_color: "#123ABC".into(),
            friend_claim_color: "#FEDCBA".into(),
            ..Menu::default()
        };
        let Some(Action::SetClaims(p)) = menu.activate(&model, 224.0, Control::ApplyClaimColours)
        else {
            panic!()
        };
        assert_eq!(p.own_color, 0x123abc);
        assert_eq!(p.friend_color, 0xfedcba);
        menu.key("key.keyboard.home", 0);
        menu.key("key.keyboard.delete", 0);
        menu.character('#');
        assert_eq!(menu.own_claim_color, "#123ABC");
    }
    #[test]
    fn english_layout_has_no_russian_text_on_any_screen() {
        let has_cyrillic = |t: &str| t.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c));
        let party = |i: u128, friend, pending, blocked| PartyRow {
            uuid: i,
            friend,
            online: true,
            server_online: true,
            blocked,
            pending,
            name: format!("Player{i}"),
            code: format!("CODE{i}"),
            ..PartyRow::default()
        };
        let model = ViewModel {
            language: Language::English,
            waypoints: vec![WaypointRow {
                id: 1,
                name: "Home".into(),
                detail: "x 1 y 2 z 3".into(),
                color: 0xffcc55,
            }],
            party: vec![
                party(1, true, false, false),
                party(2, false, false, false),
                party(3, false, true, false),
                party(4, false, false, true),
            ],
            claim_rows: vec![ClaimRow {
                dimension: "overworld".into(),
                x: 0,
                z: 0,
                label: "Base".into(),
                owner: "Alex".into(),
                foreign: false,
            }],
            ..ViewModel::default()
        };
        let mut bad = std::collections::BTreeSet::new();
        let mut check = |menu: &Menu, what: String| {
            for size in [[800.0, 500.0], [240.0, 216.0]] {
                for w in menu.layout(&model, size[0], size[1]) {
                    if has_cyrillic(&w.text) {
                        bad.insert(format!("{what}: {:?}", w.text));
                    }
                }
            }
        };
        let tabs = [
            Tab::Waypoints,
            Tab::Party,
            Tab::Claims,
            Tab::Chat,
            Tab::Experimental,
            Tab::Settings,
        ];
        for tab in tabs {
            for relay_setup in [false, true] {
                let base = Menu {
                    language: Language::English,
                    tab,
                    relay_setup,
                    ..Menu::default()
                };
                check(&base, format!("{tab:?} relay_setup={relay_setup}"));
                for selected in [Some(0), Some(1)] {
                    let menu = Menu {
                        selected,
                        ..base.clone()
                    };
                    check(&menu, format!("{tab:?} selected={selected:?}"));
                }
            }
        }
        for filter in [
            PartyFilter::Friends,
            PartyFilter::Users,
            PartyFilter::Invitations,
            PartyFilter::Important,
        ] {
            let menu = Menu {
                language: Language::English,
                tab: Tab::Party,
                party_filter: filter,
                ..Menu::default()
            };
            check(&menu, format!("party {filter:?}"));
        }
        for claim_filter in 0..3 {
            for section in [
                ClaimsSection::Map,
                ClaimsSection::Borders,
                ClaimsSection::Colours,
                ClaimsSection::Storage,
                ClaimsSection::List,
            ] {
                let menu = Menu {
                    language: Language::English,
                    tab: Tab::Claims,
                    claims_section: section,
                    claim_filter,
                    ..Menu::default()
                };
                check(&menu, format!("claims {section:?} filter {claim_filter}"));
            }
        }
        for section in [
            ChatSection::Appearance,
            ChatSection::Notifications,
            ChatSection::Spam,
            ChatSection::Priority,
        ] {
            let menu = Menu {
                language: Language::English,
                tab: Tab::Settings,
                settings_section: 3,
                chat_section: section,
                ..Menu::default()
            };
            check(&menu, format!("chat {section:?}"));
        }
        for section in 0..7u8 {
            for page in 0..6 {
                let menu = Menu {
                    language: Language::English,
                    tab: Tab::Settings,
                    settings_section: section,
                    settings_page: page,
                    ..Menu::default()
                };
                check(&menu, format!("settings {section}/{page}"));
            }
        }
        for field in [
            Field::Name,
            Field::Color,
            Field::PeerCode,
            Field::OwnClaimColor,
            Field::FriendClaimColor,
            Field::PriorityName,
            Field::PriorityColor,
            Field::ClaimOwner,
        ] {
            let menu = Menu {
                language: Language::English,
                focus: Some(field),
                ..Menu::default()
            };
            check(&menu, format!("focus {field:?}"));
        }
        assert!(
            bad.is_empty(),
            "Russian text in English layout:\n{}",
            bad.into_iter().collect::<Vec<_>>().join("\n")
        );
    }
    #[test]
    fn experiments_require_explicit_consent_and_escape_declines() {
        let model = ViewModel::default();
        let mut menu = Menu::default();
        assert_eq!(
            menu.activate(&model, 400.0, Control::Tab(Tab::Experimental)),
            None
        );
        assert!(menu.experiments_prompt);
        assert_eq!(menu.tab, Tab::Waypoints);
        assert_eq!(menu.activate(&model, 400.0, Control::ChatTranslate), None);
        assert!(menu.key("key.keyboard.escape", 0));
        assert!(!menu.experiments_prompt);
        menu.activate(&model, 400.0, Control::Tab(Tab::Experimental));
        assert_eq!(
            menu.activate(&model, 400.0, Control::ConfirmExperiments),
            Some(Action::AcceptExperiments)
        );
        assert_eq!(menu.tab, Tab::Experimental);
        let accepted = ViewModel {
            experiments_accepted: true,
            ..ViewModel::default()
        };
        let mut reopened = Menu::default();
        reopened.activate(&accepted, 400.0, Control::Tab(Tab::Experimental));
        assert!(!reopened.experiments_prompt);
        assert_eq!(reopened.tab, Tab::Experimental);
    }
    #[test]
    fn settings_tabs_jump_to_sections_and_reset_editor_focus() {
        let model = ViewModel::default();
        let mut menu = Menu {
            tab: Tab::Settings,
            ..Menu::default()
        };
        for section in [0, 1, 5, 6] {
            menu.tab = Tab::Settings;
            menu.settings_page = 10;
            let rect = menu
                .layout(&model, 320.0, 240.0)
                .into_iter()
                .find(|w| w.control == Some(Control::SettingsTab(section)))
                .unwrap()
                .rect;
            menu.click(
                &model,
                [320.0, 240.0],
                [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0],
            );
            assert_eq!(menu.settings_section, section);
            assert_eq!(menu.settings_page, 0);
            assert!(
                menu.layout(&model, 320.0, 240.0)
                    .iter()
                    .any(|w| w.control == Some(Control::SettingsTab(section)) && w.selected)
            );
        }
    }
    #[test]
    fn presence_format_control_changes_only_the_presence_view() {
        use super::super::claim_borders_chat_preferences::PresenceStyle;
        let mut model = ViewModel::default();
        let mut menu = Menu {
            tab: Tab::Settings,
            settings_section: 3,
            chat_section: ChatSection::Notifications,
            ..Menu::default()
        };
        for expected in [PresenceStyle::Text, PresenceStyle::Icons] {
            let rect = menu
                .layout(&model, 640.0, 400.0)
                .into_iter()
                .find(|w| w.control == Some(Control::ChatPresenceStyle))
                .unwrap()
                .rect;
            let action = menu.click(
                &model,
                [640.0, 400.0],
                [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0],
            );
            let Some(Action::SetChat(next)) = action else {
                panic!("presence view did not produce a preference update");
            };
            let mut expected_preferences = model.chat_preferences;
            expected_preferences.presence_style = expected;
            assert_eq!(next, expected_preferences);
            model.chat_preferences = next;
        }
    }
    #[test]
    fn auto_eat_filter_uses_mining_sized_tiles_and_all_foods_are_reachable() {
        let mut model = ViewModel {
            auto_eat_options: (0..45)
                .map(|i| (format!("minecraft:food_{i}"), format!("Food {i}"), 4))
                .collect(),
            ..Default::default()
        };
        for language in [Language::English, Language::Russian] {
            for (width, height) in [(360.0, 200.0), (640.0, 400.0), (720.0, 300.0)] {
                let mut menu = Menu {
                    tab: Tab::Helpers,
                    language,
                    ..Default::default()
                };
                assert!(
                    (0..3).any(|page| {
                        menu.helper_page = page;
                        menu.helpers_layout(&model, 100.0, width - 110.0, height, Vec::new())
                            .iter()
                            .any(|w| w.control == Some(Control::AutoEatFoods))
                    }),
                    "the filter row is reachable within the first pages"
                );
                menu.helper_page = 0;
                menu.activate(&model, height, Control::AutoEatFoods);
                let mut seen = std::collections::BTreeSet::new();
                for page in 0..45 {
                    menu.activate(&model, height, Control::AutoEatFoodPage(page));
                    let widgets =
                        menu.helpers_layout(&model, 100.0, width - 110.0, height, Vec::new());
                    for w in widgets
                        .iter()
                        .filter(|w| matches!(w.control, Some(Control::AutoEatFood(_))))
                    {
                        let Some(Control::AutoEatFood(index)) = w.control else {
                            unreachable!()
                        };
                        seen.insert(index);
                        assert_eq!([w.rect[2], w.rect[3]], [22.0, 22.0]);
                        assert!(w.rect[0] >= 100.0 && w.rect[0] + w.rect[2] <= width);
                        assert!(w.rect[1] >= 128.0 && w.rect[1] + w.rect[3] <= height - 48.0);
                        assert_eq!(
                            w.selected,
                            model
                                .auto_eat_foods
                                .contains(&model.auto_eat_options[index].0)
                        );
                    }
                }
                assert_eq!(seen.len(), model.auto_eat_options.len());
                assert_eq!(
                    menu.activate(&model, height, Control::AutoEatFood(0)),
                    Some(Action::SetAutoEatFood("minecraft:food_0".into(), true))
                );
                model.auto_eat_foods = vec!["minecraft:food_0".into()];
                assert_eq!(
                    menu.activate(&model, height, Control::AutoEatFood(0)),
                    Some(Action::SetAutoEatFood("minecraft:food_0".into(), false))
                );
                model.auto_eat_foods.clear();
                assert_eq!(
                    menu.activate(&model, height, Control::AutoEatFood(999)),
                    None
                );
                menu.activate(&model, height, Control::AutoEatFoods);
                assert!(!menu.auto_eat_food_picker);
            }
        }
    }
    #[test]
    fn auto_tools_held_tool_toggle_sits_under_auto_tools_and_flips_the_setting() {
        for language in [Language::English, Language::Russian] {
            for (width, height) in [(360.0, 200.0), (640.0, 400.0), (720.0, 300.0)] {
                for on in [false, true] {
                    let mut model = ViewModel {
                        auto_tools_only_holding: on,
                        experiments_accepted: true,
                        ..Default::default()
                    };
                    // The choice reads plainly while the switch it depends on is on.
                    model.helpers[Helper::Tools.index()] = true;
                    let mut menu = Menu {
                        tab: Tab::Helpers,
                        helper_category: HelperCategory::Gear,
                        language,
                        ..Default::default()
                    };
                    let mut found = None;
                    for page in 0..40 {
                        menu.helper_page = page;
                        let widgets =
                            menu.helpers_layout(&model, 100.0, width - 110.0, height, Vec::new());
                        let tools = widgets
                            .iter()
                            .position(|w| w.control == Some(Control::Helper(Helper::Tools)));
                        let held = widgets
                            .iter()
                            .position(|w| w.control == Some(Control::AutoToolsOnlyHolding));
                        if let Some(held) = held {
                            let w = &widgets[held];
                            assert!(w.rect[0] >= 100.0 && w.rect[0] + w.rect[2] <= width);
                            assert!(w.rect[1] >= 0.0 && w.rect[1] + w.rect[3] <= height);
                            assert_eq!(w.selected, on);
                            if let Some(tools) = tools {
                                assert!(widgets[tools].rect[1] < w.rect[1], "row order");
                            }
                            found = Some(w.text.clone());
                            break;
                        }
                    }
                    let label = found.expect("held-tool row is reachable on some page");
                    assert_eq!(
                        switch_name(&label, on),
                        match language {
                            Language::English => "Trigger only when holding tool",
                            Language::Russian => "Только с инструментом в руке",
                        }
                    );
                    assert_eq!(
                        menu.activate(&model, height, Control::AutoToolsOnlyHolding),
                        Some(Action::SetAutoToolsOnlyHolding(!on))
                    );
                }
            }
        }
        assert!(!ViewModel::default().auto_tools_only_holding);
    }
    #[test]
    fn eat_to_heal_toggle_sits_under_auto_eat_and_flips_the_setting() {
        for language in [Language::English, Language::Russian] {
            for (width, height) in [(360.0, 200.0), (640.0, 400.0), (720.0, 300.0)] {
                for on in [false, true] {
                    let model = ViewModel {
                        auto_eat: true,
                        auto_eat_to_heal: on,
                        experiments_accepted: true,
                        ..Default::default()
                    };
                    let mut menu = Menu {
                        tab: Tab::Helpers,
                        language,
                        ..Default::default()
                    };
                    let mut found = None;
                    for page in 0..40 {
                        menu.helper_page = page;
                        let widgets =
                            menu.helpers_layout(&model, 100.0, width - 110.0, height, Vec::new());
                        let eat = widgets
                            .iter()
                            .position(|w| w.control == Some(Control::AutoEat));
                        if let Some(at) = widgets
                            .iter()
                            .position(|w| w.control == Some(Control::AutoEatToHeal))
                        {
                            let w = &widgets[at];
                            assert!(w.rect[0] >= 100.0 && w.rect[0] + w.rect[2] <= width);
                            assert!(w.rect[1] >= 0.0 && w.rect[1] + w.rect[3] <= height);
                            assert_eq!(w.selected, on);
                            if let Some(eat) = eat {
                                assert!(widgets[eat].rect[1] < w.rect[1], "row order");
                            }
                            found = Some(w.text.clone());
                            break;
                        }
                    }
                    assert_eq!(
                        switch_name(&found.expect("row reachable"), on),
                        match language {
                            Language::English => "Eat to heal",
                            Language::Russian => "Есть для лечения",
                        }
                    );
                    assert_eq!(
                        menu.activate(&model, height, Control::AutoEatToHeal),
                        Some(Action::SetAutoEatToHeal(!on))
                    );
                }
            }
        }
        assert!(!ViewModel::default().auto_eat_to_heal);
    }
    #[test]
    fn allow_from_inventory_toggle_is_independent_and_adjacent_to_the_held_tool_toggle() {
        for language in [Language::English, Language::Russian] {
            for (width, height) in [(360.0, 200.0), (640.0, 400.0), (720.0, 300.0)] {
                for (holding, inventory) in
                    [(false, false), (false, true), (true, false), (true, true)]
                {
                    let mut model = ViewModel {
                        auto_tools_only_holding: holding,
                        auto_tools_from_inventory: inventory,
                        experiments_accepted: true,
                        ..Default::default()
                    };
                    model.helpers[Helper::Tools.index()] = true;
                    let mut menu = Menu {
                        tab: Tab::Helpers,
                        helper_category: HelperCategory::Gear,
                        language,
                        ..Default::default()
                    };
                    let mut rows = Vec::new();
                    for page in 0..40 {
                        menu.helper_page = page;
                        for w in
                            menu.helpers_layout(&model, 100.0, width - 110.0, height, Vec::new())
                        {
                            assert!(w.rect[0] >= 100.0 && w.rect[0] + w.rect[2] <= width);
                            assert!(w.rect[1] + w.rect[3] <= height);
                            if matches!(
                                w.control,
                                Some(
                                    Control::AutoToolsOnlyHolding | Control::AutoToolsFromInventory
                                )
                            ) {
                                // Pages past the last one clamp, so a row may repeat.
                                if !rows.iter().any(|(c, _, _)| *c == w.control) {
                                    rows.push((w.control, w.text.clone(), w.selected));
                                }
                            }
                        }
                    }
                    let label = match language {
                        Language::English => "Allow from inventory",
                        Language::Russian => "Разрешить из инвентаря",
                    };
                    assert_eq!(rows.len(), 2, "both rows reachable exactly once");
                    assert_eq!(rows[0].0, Some(Control::AutoToolsOnlyHolding));
                    assert_eq!(rows[1].0, Some(Control::AutoToolsFromInventory));
                    assert_eq!((rows[0].2, rows[1].2), (holding, inventory));
                    assert_eq!(switch_name(&rows[1].1, inventory), label);
                    assert_eq!(
                        menu.activate(&model, height, Control::AutoToolsFromInventory),
                        Some(Action::SetAutoToolsFromInventory(!inventory))
                    );
                    assert_eq!(
                        menu.activate(&model, height, Control::AutoToolsOnlyHolding),
                        Some(Action::SetAutoToolsOnlyHolding(!holding))
                    );
                }
            }
        }
        assert!(!ViewModel::default().auto_tools_from_inventory);
    }
    /// The name of a switch caption such as "Eat to heal: on", checking the state it shows.
    fn switch_name(text: &str, on: bool) -> String {
        let (name, shown) = super::super::claim_borders_ui_style::switch_label(text)
            .unwrap_or_else(|| panic!("not a switch caption: {text}"));
        assert_eq!(shown, on, "{text}");
        name.to_owned()
    }
    #[test]
    fn helper_screens_match_by_control_in_both_languages_on_every_page() {
        for (width, height) in [
            (240.0, 216.0),
            (360.0, 280.0),
            (640.0, 400.0),
            (800.0, 500.0),
        ] {
            for helpers_on in [false, true] {
                let model = ViewModel {
                    helpers: [helpers_on; 4],
                    auto_eat: helpers_on,
                    ..Default::default()
                };
                for category in HelperCategory::ALL {
                    for page in 0..6 {
                        let ru = Menu {
                            tab: Tab::Helpers,
                            helper_category: category,
                            helper_page: page,
                            language: Language::Russian,
                            ..Menu::default()
                        };
                        let en = Menu {
                            language: Language::English,
                            ..ru.clone()
                        };
                        let (ru, en) = (
                            ru.layout(&model, width, height),
                            en.layout(&model, width, height),
                        );
                        assert_eq!(ru.len(), en.len());
                        for (ru, en) in ru.iter().zip(&en) {
                            assert_eq!(ru.control, en.control);
                            assert_eq!(ru.rect, en.rect, "{:?}", ru.control);
                            assert_eq!(ru.selected, en.selected);
                            assert_eq!(ru.muted, en.muted);
                            let cyrillic =
                                |t: &str| t.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c));
                            assert!(!cyrillic(&en.text), "untranslated: {}", en.text);
                            if en.text.chars().any(|c| c.is_ascii_alphabetic())
                                && !matches!(
                                    en.control,
                                    Some(Control::Tab(_) | Control::Close | Control::Language)
                                )
                                && en.text != "DraimHorizon"
                                && !en.text.contains("Back")
                                && !en.text.contains("Next")
                            {
                                assert!(cyrillic(&ru.text), "untranslated: {}", ru.text);
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn rail_keeps_nine_destinations_and_settings_apart_at_its_smallest_height() {
        let model = ViewModel::default();
        // The rail is only used where every destination keeps a readable target height.
        for height in [RAIL_MIN_HEIGHT + 16.0, 400.0 + 16.0] {
            let rows = Menu::default().layout(&model, 640.0, height);
            let tabs: Vec<_> = rows
                .iter()
                .filter(|w| matches!(w.control, Some(Control::Tab(_))))
                .collect();
            assert_eq!(tabs.len(), 10);
            for (i, a) in tabs.iter().enumerate() {
                assert!(a.rect[3] >= 18.0, "{:?}", a.rect);
                for b in &tabs[i + 1..] {
                    let apart =
                        a.rect[1] + a.rect[3] <= b.rect[1] || b.rect[1] + b.rect[3] <= a.rect[1];
                    assert!(apart, "{:?} {:?}", a.control, b.control);
                }
            }
        }
        assert_eq!(rail_width(640.0, RAIL_MIN_HEIGHT - 1.0), 0.0);
        assert_eq!(rail_width(640.0, RAIL_MIN_HEIGHT), RAIL_WIDTH);
    }

    #[test]
    fn retired_view_preferences_fall_back_without_resetting_surviving_pages() {
        let mut menu = Menu::default();
        menu.restore_view("tab=baritone;bs=mining;exp=automation;hc=controls;chat=3;set=2");
        assert_eq!(menu.tab, Tab::Party);
        assert_eq!(menu.experimental_section, ExperimentalSection::Ores);
        assert_eq!(menu.helper_category, HelperCategory::AutoClick);
        assert_eq!(menu.chat_section, ChatSection::DeepL);
        assert_eq!(menu.settings_section, 2);
        let mut restored = Menu::default();
        restored.restore_view(&menu.view_state());
        assert_eq!(restored.view_state(), menu.view_state());
    }

    #[test]
    fn auto_click_is_the_only_control_helper_and_keeps_its_choices() {
        for language in [Language::Russian, Language::English] {
            // Switching a helper on asks for the experiments consent first; accepted here.
            let model = ViewModel {
                experiments_accepted: true,
                ..ViewModel::default()
            };
            let mut menu = Menu {
                tab: Tab::Helpers,
                helper_category: HelperCategory::AutoClick,
                language,
                ..Menu::default()
            };
            assert!(matches!(
                menu.activate(&model, 400.0, Control::Helper(Helper::AutoClick)),
                Some(Action::SetHelper(Helper::AutoClick, true))
            ));
            for control in [
                Control::Helper(Helper::AutoClick),
                Control::AutoClickButton,
                Control::AutoClickRate,
            ] {
                let rows = menu.layout(&model, 640.0, 416.0);
                assert!(
                    rows.iter().any(|w| w.control == Some(control)),
                    "{control:?}"
                );
            }
        }
    }
}
