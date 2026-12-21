use crate::{
    inventory_preferences::{self as prefs, Policy, Preferences},
    inventory_sort as model,
    language::Language,
    ui_style as style,
};
use mod_api::{
    ClientHost, CrosshairTarget, DrawContext, InteractionKey, ItemStack, MenuClick, MenuRef,
    MenuSlotKind, MouseButton, ScreenView,
};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};

const ID: &str = "draimhorizon";
const PROVENANCE: Duration = Duration::from_secs(2);
const STEP: Duration = Duration::from_millis(150);

fn language() -> Language {
    crate::public_chat::state(|s| s.settings.language)
}
fn t(russian: &'static str, english: &'static str) -> &'static str {
    language().text(russian, english)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Owner { account: u128, epoch: u64, menu: MenuRef }

#[derive(Clone, Debug, PartialEq, Eq)]
struct Area { key: String, label: &'static str, slots: Vec<usize>, columns: usize }

#[derive(Clone)]
struct Layout { owner: Owner, virtual_key: String, storage: Option<Area>, player: Area, trusted: bool }

#[derive(Clone, Copy)]
enum Button {
    Frames, Signs,
    Run(bool, model::Operation),
    Edit,
    Area,
    Visibility,
    Enabled,
    Mode,
    Columns,
    Offset(i16, i16),
    Clear,
    Default,
    SaveDefault,
    Undo,
    Cancel,
    Done,
    Virtual,
    Collapse,
    Page(usize),
    Group(u8),
}

struct Hit { rect: [f32; 4], button: Button, tip: String }

struct Run {
    owner: Owner,
    area: Area,
    other: Option<Area>,
    operation: model::Operation,
    policy: Policy,
    other_policy: Policy,
    expected: Option<Vec<Option<model::Stack>>>,
    types: Option<BTreeSet<String>>,
    last: Instant,
    started: Instant,
    steps: usize,
}

struct Editor { before: Preferences, storage: bool, collapsed: bool, page: usize, group: u8, rect: [f32; 4] }

enum SettingsError { Decode(String), Read(std::io::Error), Save(std::io::Error), NotWritable }

impl SettingsError {
    fn text(&self, language: Language) -> String {
        match self {
            Self::Decode(e) => format!("{}: {e}", language.text("Настройки повреждены", "Settings are corrupted")),
            Self::Read(e) => format!("{}: {e}", language.text("Не удалось прочитать настройки", "Could not read settings")),
            Self::Save(e) => format!("{}: {e}", language.text("Не удалось сохранить", "Could not save")),
            Self::NotWritable => language.text(
                "Настройки не сохранены: проверь файл inventory_tools",
                "Settings not saved: check the inventory_tools file",
            ).into(),
        }
    }
}

#[derive(Default)]
struct State {
    loaded: bool,
    writable: bool,
    preferences: Preferences,
    error: Option<SettingsError>,
    loader: Option<mpsc::Receiver<std::io::Result<Option<String>>>>,
    saver: Option<mpsc::Receiver<std::io::Result<()>>>,
    run: Option<Run>,
    request: Option<(Layout, bool, model::Operation, Option<Policy>)>,
    editor: Option<Editor>,
    hits: Vec<Hit>,
    layout: Option<Layout>,
    pressed: BTreeSet<i32>,
    trusted: Option<MenuRef>,
    block_use: Option<(String, Instant)>,
    entity_use: Option<(&'static str, Instant)>,
    status: Option<(String, Instant)>,
}

impl State {
    fn stop(&mut self) {
        self.run = None;
        self.request = None;
    }
    fn discard_editor(&mut self) {
        if let Some(e) = self.editor.take() { self.preferences = e.before; }
    }
    fn observe(&mut self, owner: Option<Owner>) {
        if self.layout.as_ref().map(|l| l.owner) != owner {
            self.stop();
            self.discard_editor();
            self.hits.clear();
            self.layout = None;
        }
    }
    fn finish(&mut self, message: &str) {
        self.stop();
        self.status = Some((message.into(), Instant::now()));
    }
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    f(&mut STATE.get_or_init(|| Mutex::new(State::default())).lock().unwrap_or_else(|e| e.into_inner()))
}

fn settings_dir(host: &dyn ClientHost) -> PathBuf {
    crate::data_storage::settings_data_dir(|| host.instance_dir().join("sunrise-mods/.sunrise-mod-data").join(ID))
}

fn live_owner(host: &dyn ClientHost) -> Option<Owner> {
    let player = host.local_player()?;
    Some(Owner { account: player.uuid(), epoch: player.entity().epoch().get(), menu: player.container_menu(host)? })
}

pub(crate) fn interactions() -> [bool; 2] {
    state(|s| if s.loaded && s.writable { [s.preferences.frames, s.preferences.signs] } else { [false; 2] })
}

fn entity_menu(kind: &str) -> Option<&'static str> {
    match kind {
        "minecraft:chest_minecart" => Some("minecraft:generic_9x3"),
        "minecraft:hopper_minecart" => Some("minecraft:hopper"),
        _ if kind.ends_with("_chest_boat") || kind.ends_with("_chest_raft") => Some("minecraft:generic_9x3"),
        _ => None,
    }
}

fn plain(kind: &str) -> bool {
    kind.starts_with("minecraft:generic_9x")
        || matches!(kind, "minecraft:shulker_box" | "minecraft:generic_3x3" | "minecraft:hopper")
        || kind.starts_with("sunrise:mount")
}

fn columns(kind: &str, slots: usize) -> usize {
    match kind {
        "minecraft:hopper" => 5,
        "minecraft:generic_3x3" => 3,
        _ if kind.starts_with("sunrise:mount") => (slots / 3).max(1),
        _ => 9,
    }
}

fn provenance(menu: &str, block: Option<&(String, Instant)>, entity: Option<&(&'static str, Instant)>, now: Instant) -> bool {
    block.is_some_and(|(name, at)| now.saturating_duration_since(*at) < PROVENANCE && prefs::storage_menu(name, menu))
        || entity.is_some_and(|(expected, at)| now.saturating_duration_since(*at) < PROVENANCE && *expected == menu)
}

pub fn interaction(host: &dyn ClientHost, key: InteractionKey, cancelled: bool) {
    if cancelled || !matches!(key, InteractionKey::Use) || !host.on(ID) { return; }
    match host.crosshair_target() {
        Some(CrosshairTarget::Block { pos, .. }) => {
            let Some(player) = host.local_player() else { return; };
            let name = player.level(host).and_then(|level| level.block_state(host, [pos.x, pos.y, pos.z]))
                .and_then(|state| host.block_state_string(state))
                .map(|name| name.split('[').next().unwrap_or_default().to_owned());
            if let Some(name) = name { state(|s| s.block_use = Some((name, Instant::now()))); }
        }
        Some(CrosshairTarget::Entity { entity, .. }) => {
            let kind = entity.kind(host).and_then(|kind| kind.id(host)).and_then(|id| entity_menu(&id));
            if let Some(kind) = kind { state(|s| s.entity_use = Some((kind, Instant::now()))); }
        }
        _ => {}
    }
}

pub fn shown(host: &dyn ClientHost, screen: &ScreenView<'_>) {
    if screen.id != "inventory" { return; }
    let owner = live_owner(host);
    state(|s| {
        let now = Instant::now();
        if let (Some(owner), Some(menu)) = (owner, screen.menu)
            && s.trusted != Some(owner.menu)
        {
            let block = s.block_use.take();
            let entity = s.entity_use.take();
            s.trusted = provenance(menu, block.as_ref(), entity.as_ref(), now).then_some(owner.menu);
        }
        s.observe(owner);
    });
}

pub fn closing(screen: &ScreenView<'_>) {
    if screen.id == "inventory" { state(|s| { s.observe(None); s.pressed.clear(); }); }
}

pub fn reset() {
    state(|s| {
        s.observe(None);
        s.pressed.clear();
        s.trusted = None;
        s.block_use = None;
        s.entity_use = None;
    });
}

fn layout(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Option<Layout> {
    if !host.on(ID) || screen.id != "inventory" || screen.mod_screen.is_some() || !state(|s| s.loaded) { return None; }
    let title = screen.title.map(|title| host.text_string(title)).unwrap_or_default();
    if prefs::economic_title(&title) { return None; }
    let owner = live_owner(host)?;
    let kinds = owner.menu.slot_kinds(host)?;
    let mut main: Vec<(u32, usize)> = kinds.iter().enumerate()
        .filter_map(|(i, kind)| match kind { MenuSlotKind::Player(p) if (9..36).contains(p) => Some((*p, i)), _ => None })
        .collect();
    main.sort_unstable();
    if main.len() != 27 { return None; }
    let storage_slots: Vec<usize> = kinds.iter().enumerate().filter(|(_, kind)| **kind == MenuSlotKind::Storage).map(|(i, _)| i).collect();
    let server = host.client_session().client_server();
    let local = server.as_ref().is_some_and(|server| server.integrated_local);
    let address = server.and_then(|server| server.address).map(str::to_ascii_lowercase).unwrap_or_default();
    let kind = screen.menu.unwrap_or("local");
    let virtual_key = format!("{address}|{}|{title}", screen.menu.unwrap_or_default());
    if virtual_key.len() > 480 { return None; }
    let (trusted, opted) = state(|s| (s.trusted == Some(owner.menu), s.preferences.virtual_menus.contains(&virtual_key)));
    let trusted = local || trusted || kind.starts_with("sunrise:mount");
    let storage = (screen.menu.is_some_and(plain) && !storage_slots.is_empty() && storage_slots.len() <= 54).then(|| Area {
        key: format!("storage/{}:{}", if trusted { kind } else { &virtual_key }, storage_slots.len()),
        label: if trusted || opted { t("Хранилище", "Storage") } else { t("Меню сервера", "Server menu") },
        columns: columns(kind, storage_slots.len()),
        slots: storage_slots,
    });
    Some(Layout {
        owner,
        virtual_key,
        storage,
        player: Area { key: "player".into(), label: t("Инвентарь", "Inventory"), slots: main.into_iter().map(|(_, i)| i).collect(), columns: 9 },
        trusted: trusted || opted,
    })
}

fn selected(l: &Layout, storage: bool) -> &Area {
    if storage { l.storage.as_ref().unwrap_or(&l.player) } else { &l.player }
}

fn order(area: &Area, p: &Policy) -> Vec<usize> {
    let indices: Vec<_> = (0..area.slots.len()).filter(|i| !p.ignored.contains(i)).collect();
    model::traversal(&indices, area.columns, p.columns).iter().map(|i| area.slots[*i]).collect()
}

fn slot_rect(boxes: &[Option<[f32; 4]>], slot: usize) -> Option<[f32; 4]> {
    boxes.get(slot).copied().flatten().filter(|r| r.iter().all(|v| v.is_finite()))
}

fn edit(s: &mut State) {
    s.stop();
    s.editor = Some(Editor {
        before: s.preferences.clone(),
        storage: s.layout.as_ref().is_some_and(|l| l.storage.is_some()),
        collapsed: false,
        page: 0,
        group: 0,
        rect: [0.0; 4],
    });
}

fn save(host: &dyn ClientHost, s: &mut State) {
    if !s.writable {
        s.error = Some(SettingsError::NotWritable);
        return;
    }
    if s.saver.is_some() { return; }
    let dir = settings_dir(host);
    let encoded = s.preferences.encode();
    let (sender, receiver) = mpsc::sync_channel(1);
    if std::thread::Builder::new().name("draimhorizon-inventory-tools".into()).spawn(move || {
        let saved = std::fs::create_dir_all(&dir).and_then(|()| {
            let temp = dir.join("inventory_tools.tmp");
            std::fs::write(&temp, encoded)?;
            std::fs::rename(temp, dir.join("inventory_tools"))
        });
        let _ = sender.send(saved);
    }).is_ok() {
        s.saver = Some(receiver);
    }
}

fn operate(host: &dyn ClientHost, s: &mut State, l: &Layout, action: Button, right: bool) {
    if let Button::Run(storage, op) = action {
        if s.run.is_some() || s.request.is_some() { s.stop(); } else { s.request = Some((l.clone(), storage, op, None)); }
        return;
    }
    if matches!(action, Button::Edit) {
        edit(s);
        return;
    }
    let Some(editor) = s.editor.as_ref() else { return; };
    let (editor_storage, collapsed, before) = (editor.storage, editor.collapsed, editor.before.clone());
    let area = selected(l, editor_storage);
    let mut p = s.preferences.policy(&area.key);
    let mut policy = false;
    match action {
        Button::Group(group) => {
            if let Some(editor) = s.editor.as_mut() { editor.group = group.min(2); editor.page = 0; }
        }
        Button::Page(page) => { if let Some(editor) = s.editor.as_mut() { editor.page = page; } }
        Button::Area => {
            if l.storage.is_some() && let Some(editor) = s.editor.as_mut() { editor.storage = !editor_storage; }
        }
        Button::Visibility => { p.visible = !p.visible; policy = true; }
        Button::Enabled => { p.enabled = !p.enabled; policy = true; }
        Button::Mode => { p.mode = p.mode.next(); policy = true; }
        Button::Columns => { p.columns = !p.columns; policy = true; }
        Button::Offset(x, y) => {
            let sign = if right { -1 } else { 1 };
            p.offset = [(p.offset[0] + x * sign).clamp(-200, 200), (p.offset[1] + y * sign).clamp(-200, 200)];
            policy = true;
        }
        Button::Clear => { p.ignored.clear(); policy = true; }
        Button::Default => { p = Policy::default(); policy = true; }
        Button::SaveDefault => {
            s.preferences.defaults = p.clone();
            s.preferences.defaults.ignored.clear();
        }
        Button::Frames => s.preferences.frames = !s.preferences.frames,
        Button::Signs => s.preferences.signs = !s.preferences.signs,
        Button::Virtual => {
            if !l.trusted { s.preferences.virtual_menus.insert(l.virtual_key.clone()); }
            else { s.preferences.virtual_menus.remove(&l.virtual_key); }
        }
        Button::Undo => s.preferences = before,
        Button::Cancel => { s.preferences = before; s.editor = None; }
        Button::Done => save(host, s),
        Button::Collapse => { if let Some(editor) = s.editor.as_mut() { editor.collapsed = !collapsed; } }
        _ => {}
    }
    if policy && (s.preferences.policies.len() < 256 || s.preferences.policies.contains_key(&area.key)) {
        s.preferences.policies.insert(area.key.clone(), p);
    }
}

pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) {
    let Some(l) = layout(host, screen) else {
        state(|s| { s.hits.clear(); s.layout = None; });
        return;
    };
    let boxes = l.owner.menu.slot_boxes(host).unwrap_or_default();
    state(|s| {
        s.observe(Some(l.owner));
        s.layout = Some(l.clone());
        s.hits.clear();
    });
    let language = language();
    crate::public_chat_view::draw_on_screen(host, draw, |host, ui| {
        if live_owner(host) != Some(l.owner) { return; }
        let [width, height] = ui.canvas.size();
        let mouse = screen.mouse;
        state(|s| {
            let mut hits = Vec::new();
            let mut button = |ui: &mut crate::ui_canvas::Ui<'_>, rect: [f32; 4], text: &str, action: Button, tip: String, active: bool| {
                ui.button(rect, text, active, mouse);
                hits.push(Hit { rect, button: action, tip });
            };
            let editing = s.editor.is_some();
            for storage in [true, false] {
                if storage && l.storage.is_none() { continue; }
                let area = selected(&l, storage);
                let p = s.preferences.policy(&area.key);
                let Some(first) = slot_rect(&boxes, area.slots[0]) else { continue; };
                if p.visible || editing {
                    let x = (screen.rect[0] + screen.rect[2] + 3.0 + p.offset[0] as f32).clamp(0.0, (width - 16.0).max(0.0));
                    let base_y = (first[1] + p.offset[1] as f32).clamp(0.0, (height - 64.0).max(0.0));
                    for (i, op) in [model::Operation::Sort, model::Operation::Fill, model::Operation::Restock, model::Operation::Transfer].into_iter().enumerate() {
                        let rect = [x, base_y + i as f32 * 16.0, 15.0, 15.0];
                        if editing {
                            button(ui, rect, op.symbol(), Button::Area,
                                t("Предпросмотр кнопок. Tab скрывает панель редактора.", "Button preview. Tab hides the editor panel.").into(), false);
                        } else if p.enabled && (l.storage.is_none() || l.trusted) && (op == model::Operation::Sort || l.storage.is_some() && l.trusted) {
                            let tip = if op == model::Operation::Sort {
                                format!("{}: {} ({})", area.label, op.label_in(language), p.mode.label_in(language))
                            } else if language == Language::Russian {
                                format!("В {}: {}. Хотбар исключён.", area.label, op.label_in(language))
                            } else {
                                format!("In {}: {}. Hotbar excluded.", area.label, op.label_in(language))
                            };
                            let active = s.run.as_ref().is_some_and(|r| r.area.key == area.key && r.operation == op);
                            button(ui, rect, op.symbol(), Button::Run(storage, op), tip, active);
                        }
                    }
                }
                if editing {
                    for (i, slot) in area.slots.iter().enumerate() {
                        if p.ignored.contains(&i) && let Some(r) = slot_rect(&boxes, *slot) {
                            ui.fill(r, 0x88551a25);
                            ui.icon(style::Icon::Close, [r[0] + 4.0, r[1] + 4.0, 10.0, 10.0], 0xff7979);
                        }
                    }
                }
            }
            if !editing {
                button(ui, [screen.rect[0] + screen.rect[2] - 15.0, (screen.rect[1] - 13.0).max(2.0), 15.0, 12.0], "E", Button::Edit,
                    t("Редактор сортировки [Ctrl+O]: слоты, кнопки, порядок.", "Sort editor [Ctrl+O]: slots, buttons, order.").into(), false);
                if let Some((text, at)) = &s.status && at.elapsed() < Duration::from_secs(5) {
                    let text = ui.clip(text, width - 12.0);
                    ui.text(&text, [6.0, (screen.rect[1] + screen.rect[3] + 4.0).min(height - 10.0)], 0xc6e5d4, 1.0);
                }
            } else if let Some(editor) = s.editor.as_ref() {
                let (collapsed, group, storage, page) = (editor.collapsed, editor.group, editor.storage, editor.page);
                let mut panel = style::PagedPanel::new([width, height]).with_tabs();
                let pw = panel.rect[2];
                let px = if screen.rect[0] >= pw + 8.0 { screen.rect[0] - pw - 6.0 } else { 4.0 };
                let py = 4.0;
                panel.rect[0] = px;
                let rect = if collapsed { [px, py, pw, 18.0] } else { panel.rect };
                ui.rounded(rect, 6.0, 0xf8000000 | style::BACKGROUND);
                button(ui, [px, py, pw, 18.0],
                    if collapsed { t("Показать настройки [Tab]", "Show settings [Tab]") } else { t("Инвентарь · свернуть [Tab]", "Inventory tools · collapse [Tab]") },
                    Button::Collapse,
                    t("Tab: свернуть панель, чтобы выбрать любой слот. ЛКМ по слоту: исключить / вернуть.", "Tab: collapse the panel to pick any slot. LMB on a slot: exclude / restore.").into(), false);
                let mut shown_page = page;
                if !collapsed {
                    let tab_width = (pw - 12.0) / 3.0;
                    for (index, label) in [t("Сортировка", "Sorting"), t("Кнопки", "Buttons"), t("Защита", "Safety")].into_iter().enumerate() {
                        button(ui, [px + 6.0 + index as f32 * tab_width, py + 24.0, tab_width - 3.0, 20.0], label, Button::Group(index as u8), label.into(), group == index as u8);
                    }
                    let area = selected(&l, storage);
                    let p = s.preferences.policy(&area.key);
                    let on = |v| if v { t("вкл", "on") } else { t("выкл", "off") };
                    let ru = language == Language::Russian;
                    let shift = t("Сдвиг на 2 пикселя. ПКМ: обратное направление.", "Move by 2 pixels. RMB reverses direction.");
                    let rows: Vec<(String, Button, String)> = vec![
                        (if ru { format!("Область: {}", area.label) } else { format!("Area: {}", area.label) }, Button::Area, t("Выбрать хранилище или инвентарь.", "Choose storage or inventory.").into()),
                        (if ru { format!("Кнопки: {}", on(p.visible)) } else { format!("Buttons: {}", on(p.visible)) }, Button::Visibility, t("Видимость S/F/R/T. Средняя кнопка работает и без них.", "Visibility of S/F/R/T. The middle button works without them.").into()),
                        (if ru { format!("Сортировка: {}", on(p.enabled)) } else { format!("Sorting: {}", on(p.enabled)) }, Button::Enabled, t("Разрешить операции для этой области.", "Allow operations for this area.").into()),
                        (p.mode.label_in(language).into(), Button::Mode, t("ID → имя в языке игры → количество по убыванию.", "ID → name in the game language → quantity descending.").into()),
                        (if ru { format!("Порядок: {}", if p.columns { "столбцы" } else { "строки" }) } else { format!("Order: {}", if p.columns { "columns" } else { "rows" }) }, Button::Columns, t("Направление заполнения свободных слотов.", "Fill direction for free slots.").into()),
                        (t("Сдвинуть кнопки влево", "Move buttons left").into(), Button::Offset(-2, 0), shift.into()),
                        (t("Сдвинуть кнопки вправо", "Move buttons right").into(), Button::Offset(2, 0), shift.into()),
                        (t("Сдвинуть кнопки вверх", "Move buttons up").into(), Button::Offset(0, -2), shift.into()),
                        (t("Сдвинуть кнопки вниз", "Move buttons down").into(), Button::Offset(0, 2), shift.into()),
                        (if ru { format!("Снять исключения ({})", p.ignored.len()) } else { format!("Clear exclusions ({})", p.ignored.len()) }, Button::Clear, t("Вернуть все слоты выбранной области. Хотбар всегда защищён.", "Restore all slots of the selected area. The hotbar is always protected.").into()),
                        (t("Сбросить область", "Reset area").into(), Button::Default, t("Вернуть стандартную раскладку выбранной области.", "Restore the default layout of the selected area.").into()),
                        (t("Сохранить как шаблон", "Save as template").into(), Button::SaveDefault, t("Настройки кнопок и порядка для новых контейнеров. Исключения не копируются.", "Button and order settings for new containers. Exclusions are not copied.").into()),
                        (if ru { format!("Это меню: {}", if l.trusted { "разрешено" } else { "защищено" }) } else { format!("This menu: {}", if l.trusted { "allowed" } else { "protected" }) }, Button::Virtual, t("Для виртуального меню сервера разрешай клики только если это хранилище. Магазины и обмены защищены.", "For a virtual server menu, allow clicks only if it is storage. Shops and trades are protected.").into()),
                        (format!("{}: {}", t("Сквозь рамки", "Through frames"), on(s.preferences.frames)), Button::Frames, t("Shift для обычного действия.", "Hold Shift for ordinary use.").into()),
                        (format!("{}: {}", t("Сквозь таблички", "Through signs"), on(s.preferences.signs)), Button::Signs, t("Shift для редактирования.", "Hold Shift to edit.").into()),
                        (t("Отменить изменения", "Undo changes").into(), Button::Undo, t("Вернуть все настройки на момент открытия редактора.", "Restore all settings to when the editor was opened.").into()),
                    ];
                    let rows: Vec<_> = rows.into_iter().filter(|(_, action, _)| match group {
                        0 => matches!(action, Button::Area | Button::Enabled | Button::Mode | Button::Columns | Button::Clear),
                        1 => matches!(action, Button::Area | Button::Visibility | Button::Offset(_, _) | Button::Default | Button::SaveDefault),
                        _ => matches!(action, Button::Virtual | Button::Undo | Button::Frames | Button::Signs),
                    }).collect();
                    let pages = rows.len().div_ceil(panel.capacity).max(1);
                    shown_page = page.min(pages - 1);
                    for (i, (label, action, tip)) in rows.into_iter().skip(shown_page * panel.capacity).take(panel.capacity).enumerate() {
                        button(ui, panel.row(i), &label, action, tip, false);
                    }
                    for (column, target, label) in [
                        (0, shown_page.saturating_sub(1), format!("{} {}/{}", t("Назад", "Back"), shown_page + 1, pages)),
                        (1, (shown_page + 1).min(pages - 1), t("Далее", "Next").to_owned()),
                    ] {
                        button(ui, panel.footer(column, true), &label, Button::Page(target), t("Страница настроек", "Settings page").into(), false);
                    }
                    for (column, action, label) in [(0, Button::Cancel, t("Отмена [Esc]", "Cancel [Esc]")), (1, Button::Done, t("Сохранить", "Save"))] {
                        button(ui, panel.footer(column, false), label, action, label.into(), false);
                    }
                    let error = s.error.as_ref().map(|error| error.text(language));
                    let hint = error.as_deref().unwrap_or(t("ЛКМ по слоту: исключить. Хотбар защищён.", "LMB on a slot: exclude. The hotbar is protected."));
                    let hint = ui.clip(hint, width - 8.0);
                    ui.text(&hint, [4.0, height - 9.0], 0xffcc91, 1.0);
                }
                if let Some(editor) = s.editor.as_mut() {
                    editor.rect = rect;
                    editor.page = shown_page;
                }
            }
            if let Some(hit) = hits.iter().rev().find(|h| style::contains(h.rect, mouse)) { ui.tooltip(&hit.tip, mouse); }
            s.hits = hits;
        });
    });
}

fn active(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Option<Layout> {
    let l = layout(host, screen)?;
    state(|s| s.layout.as_ref().is_some_and(|old| old.owner == l.owner)).then_some(l)
}

pub fn pressed(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32, modifiers: u32) -> bool {
    let Some(l) = active(host, screen) else { return false; };
    let boxes = l.owner.menu.slot_boxes(host).unwrap_or_default();
    let mouse = screen.mouse;
    let over = |area: &Area| area.slots.iter().position(|slot| slot_rect(&boxes, *slot).is_some_and(|r| style::contains(r, mouse)));
    state(|s| {
        if let Some(action) = s.hits.iter().rev().find(|h| style::contains(h.rect, mouse)).map(|h| h.button) {
            if button == 0 || button == 1 {
                operate(host, s, &l, action, button == 1);
                s.pressed.insert(button);
                return true;
            }
            return false;
        }
        if s.editor.is_some() {
            s.pressed.insert(button);
            if s.editor.as_ref().is_some_and(|editor| style::contains(editor.rect, mouse)) || button != 0 { return true; }
            for storage in [true, false] {
                if storage && l.storage.is_none() { continue; }
                let area = selected(&l, storage);
                if let Some(index) = over(area) {
                    let mut p = s.preferences.policy(&area.key);
                    if !p.ignored.remove(&index) { p.ignored.insert(index); }
                    s.preferences.policies.insert(area.key.clone(), p);
                    if let Some(editor) = s.editor.as_mut() { editor.storage = storage; }
                    break;
                }
            }
            return true;
        }
        if button == 2 {
            for storage in [true, false] {
                if storage && l.storage.is_none() || l.storage.is_some() && !l.trusted { continue; }
                let area = selected(&l, storage);
                let mut p = s.preferences.policy(&area.key);
                if p.enabled && over(area).is_some() {
                    if modifiers & 1 != 0 { p.mode = model::Mode::Quantity; }
                    else if modifiers & 2 != 0 { p.mode = model::Mode::Name; }
                    else if modifiers & 4 != 0 { p.mode = model::Mode::Id; }
                    s.stop();
                    s.request = Some((l.clone(), storage, model::Operation::Sort, Some(p)));
                    s.pressed.insert(button);
                    return true;
                }
            }
        }
        s.stop();
        false
    })
}

pub fn released(button: i32) -> bool {
    state(|s| s.pressed.remove(&button))
}

pub fn editing() -> bool {
    state(|s| s.editor.is_some())
}

pub fn key(host: &dyn ClientHost, screen: &ScreenView<'_>, key: &str, modifiers: u32) -> bool {
    let Some(l) = active(host, screen) else { return false; };
    state(|s| {
        if s.editor.is_some() {
            match key {
                "key.keyboard.escape" => s.discard_editor(),
                "key.keyboard.tab" => { if let Some(e) = s.editor.as_mut() { e.collapsed = !e.collapsed; } }
                "key.keyboard.enter" | "key.keyboard.o" => operate(host, s, &l, Button::Done, false),
                _ => {}
            }
            return true;
        }
        if key == "key.keyboard.escape" { s.stop(); }
        if key == "key.keyboard.o" && modifiers & 2 != 0 {
            edit(s);
            return true;
        }
        false
    })
}

fn describe(host: &dyn ClientHost, menu: MenuRef, slot: usize, stack: &ItemStack, exact: bool) -> Option<model::Stack> {
    let id = stack.item().id(host)?.to_owned();
    let max = if exact { menu.slot_holds(host, slot, stack)? } else { host.max_stack_size(stack.item()).unwrap_or(64).max(stack.count()) };
    let name = host.hover_name(stack).ok().map(|name| host.text_string(&name)).unwrap_or_else(|| id.clone());
    Some(model::Stack {
        key: format!("{id}|{:?}|{:?}", stack.damage(), stack.components()),
        id,
        name,
        count: stack.count(),
        max: max.max(1),
    })
}

enum Step { Next, Pending, Done, Stop(&'static str, &'static str) }

const CHANGED: (&str, &str) = (
    "Операция остановлена: содержимое изменилось или меню ограничивает клики.",
    "Operation stopped: contents changed or the menu restricts clicks.",
);

fn step(host: &mut dyn ClientHost, r: &mut Run) -> Step {
    let menu = r.owner.menu;
    if live_owner(&*host) != Some(r.owner) || r.started.elapsed() > Duration::from_secs(90) || r.steps >= 512 {
        return Step::Stop("Сортировка остановлена: окно изменилось или истекло время.", "Sorting stopped: the window changed or timed out.");
    }
    if !r.policy.enabled || r.operation != model::Operation::Sort && !r.other_policy.enabled {
        return Step::Stop("Операции для этой области выключены.", "Operations for this area are disabled.");
    }
    match menu.carried(&*host) {
        Some(None) => {}
        Some(Some(_)) => return Step::Pending,
        None => return Step::Stop("Операция остановлена: окно недоступно.", "Operation stopped: window unavailable."),
    }
    let Some(count) = menu.slot_count(&*host).filter(|count| *count <= 256) else { return Step::Stop(CHANGED.0, CHANGED.1); };
    let Some(stacks) = (0..count).map(|i| menu.slot(&*host, i)).collect::<Option<Vec<_>>>() else { return Step::Stop(CHANGED.0, CHANGED.1); };
    let areas: BTreeSet<usize> = r.area.slots.iter().chain(r.other.iter().flat_map(|a| a.slots.iter())).copied().collect();
    let Some(before) = stacks.iter().enumerate()
        .map(|(i, stack)| match stack { Some(stack) => describe(&*host, menu, i, stack, areas.contains(&i)).map(Some), None => Some(None) })
        .collect::<Option<Vec<_>>>() else { return Step::Stop(CHANGED.0, CHANGED.1); };
    if r.expected.as_ref().is_some_and(|expected| *expected != before) { return Step::Stop(CHANGED.0, CHANGED.1); }
    let dest = order(&r.area, &r.policy);
    let mut permitted: BTreeSet<usize> = dest.iter().copied().collect();
    let plan = if r.operation == model::Operation::Sort {
        model::next_sort(&before, &dest, r.policy.mode)
    } else {
        let Some(other) = &r.other else { return Step::Stop(CHANGED.0, CHANGED.1); };
        let src = order(other, &r.other_policy);
        permitted.extend(src.iter().copied());
        let types = r.types.get_or_insert_with(|| dest.iter().filter_map(|i| before[*i].as_ref().map(|s| s.key.clone())).collect());
        let host = &*host;
        model::next_transfer(&before, &src, &dest, r.operation, types, |from, to| {
            stacks[from].as_ref().is_some_and(|stack| menu.slot_holds(host, to, stack).unwrap_or(0) > 0)
        })
    };
    let plan = match plan {
        Ok(Some(plan)) => plan,
        Ok(None) => return Step::Done,
        Err(_) => return Step::Stop(CHANGED.0, CHANGED.1),
    };
    if plan.clicks.iter().any(|slot| !permitted.contains(slot) || before[*slot].is_some() && menu.slot_gives(&*host, *slot) != Some(true)) {
        return Step::Stop(CHANGED.0, CHANGED.1);
    }
    for (slot, after) in plan.after.iter().enumerate() {
        if *after == before[slot] { continue; }
        if !permitted.contains(&slot) { return Step::Stop(CHANGED.0, CHANGED.1); }
        if let Some(after) = after {
            let source = stacks.iter().zip(&before).find_map(|(stack, described)| {
                described.as_ref().filter(|d| d.key == after.key).and(stack.as_ref())
            });
            if source.is_none_or(|stack| menu.slot_holds(&*host, slot, stack).unwrap_or(0) < after.count) {
                return Step::Stop(CHANGED.0, CHANGED.1);
            }
        }
    }
    let clicks: Vec<_> = plan.clicks.iter().map(|slot| MenuClick::Pickup { slot: Some(*slot), button: MouseButton::Left }).collect();
    if !menu.click(host, &clicks) {
        return Step::Stop("Операция остановлена: окно недоступно.", "Operation stopped: window unavailable.");
    }
    r.expected = Some(plan.after);
    r.last = Instant::now();
    r.steps += 1;
    Step::Next
}

fn new_run(s: &State, l: &Layout, storage: bool, operation: model::Operation, policy: Option<Policy>) -> Run {
    let area = selected(l, storage).clone();
    let other = if storage { Some(l.player.clone()) } else { l.storage.clone() };
    Run {
        owner: l.owner,
        policy: policy.unwrap_or_else(|| s.preferences.policy(&area.key)),
        other_policy: other.as_ref().map(|a| s.preferences.policy(&a.key)).unwrap_or_default(),
        area,
        other,
        operation,
        expected: None,
        types: None,
        last: Instant::now() - Duration::from_secs(1),
        started: Instant::now(),
        steps: 0,
    }
}

fn poll_settings(host: &dyn ClientHost) {
    let dir = (!state(|s| s.loaded || s.loader.is_some())).then(|| settings_dir(host));
    state(|s| {
        if let Some(dir) = dir {
            let (sender, receiver) = mpsc::sync_channel(1);
            if std::thread::Builder::new().name("draimhorizon-inventory-tools".into()).spawn(move || {
                let read = match std::fs::read_to_string(dir.join("inventory_tools")) {
                    Ok(raw) => Ok(Some(raw)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e),
                };
                let _ = sender.send(read);
            }).is_ok() {
                s.loader = Some(receiver);
            }
        }
        if let Some(receiver) = &s.loader {
            match receiver.try_recv() {
                Ok(read) => {
                    match read {
                        Ok(Some(raw)) => match Preferences::decode(&raw) {
                            Ok(p) => { s.preferences = p; s.writable = true; }
                            Err(e) => s.error = Some(SettingsError::Decode(e)),
                        },
                        Ok(None) => s.writable = true,
                        Err(e) => s.error = Some(SettingsError::Read(e)),
                    }
                    s.loaded = true;
                    s.loader = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => s.loader = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(receiver) = &s.saver {
            match receiver.try_recv() {
                Ok(Ok(())) => { s.saver = None; s.editor = None; s.error = None; }
                Ok(Err(e)) => { s.saver = None; s.error = Some(SettingsError::Save(e)); }
                Err(mpsc::TryRecvError::Disconnected) => s.saver = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    });
}

pub fn tick(host: &mut dyn ClientHost) {
    if !host.on(ID) { reset(); return; }
    poll_settings(&*host);
    let owner = live_owner(&*host);
    let run = state(|s| {
        if s.layout.as_ref().is_some_and(|l| Some(l.owner) != owner) { s.observe(owner); }
        if let Some((l, storage, op, policy)) = s.request.take() { s.run = Some(new_run(s, &l, storage, op, policy)); }
        if s.run.as_ref().is_some_and(|r| r.last.elapsed() >= STEP) { s.run.take() } else { None }
    });
    let Some(mut r) = run else { return; };
    let language = language();
    match step(host, &mut r) {
        Step::Next => state(|s| { if s.run.is_none() && s.request.is_none() { s.run = Some(r); } }),
        Step::Pending => {
            if r.last.elapsed() > Duration::from_secs(2) {
                state(|s| s.finish(language.text("Освободи курсор. Предметы не выбрасываются.", "Free your cursor. Items are not dropped.")));
            } else {
                state(|s| { if s.run.is_none() && s.request.is_none() { s.run = Some(r); } });
            }
        }
        Step::Done => state(|s| s.finish(language.text("Готово", "Done"))),
        Step::Stop(ru, en) => state(|s| s.finish(language.text(ru, en))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_provenance_needs_a_matching_recent_block_or_entity_use() {
        let now = Instant::now();
        let chest = ("minecraft:chest".to_owned(), now);
        assert!(provenance("minecraft:generic_9x3", Some(&chest), None, now));
        assert!(!provenance("minecraft:hopper", Some(&chest), None, now));
        let old = ("minecraft:barrel".to_owned(), now - PROVENANCE);
        assert!(!provenance("minecraft:generic_9x3", Some(&old), None, now));
        let cart = ("minecraft:hopper", now);
        assert!(provenance("minecraft:hopper", None, Some(&cart), now));
        assert!(!provenance("minecraft:generic_9x3", None, Some(&cart), now));
        assert_eq!(entity_menu("minecraft:oak_chest_boat"), Some("minecraft:generic_9x3"));
        assert_eq!(entity_menu("minecraft:bamboo_chest_raft"), Some("minecraft:generic_9x3"));
        assert_eq!(entity_menu("minecraft:oak_boat"), None);
    }

    #[test]
    fn only_plain_storage_menus_get_storage_buttons() {
        for kind in ["minecraft:generic_9x3", "minecraft:generic_9x6", "minecraft:shulker_box", "minecraft:hopper", "minecraft:generic_3x3", "sunrise:mount1"] {
            assert!(plain(kind), "{kind}");
        }
        for kind in ["minecraft:merchant", "minecraft:furnace", "minecraft:crafting", "minecraft:anvil"] {
            assert!(!plain(kind), "{kind}");
        }
        assert_eq!((columns("minecraft:hopper", 5), columns("minecraft:generic_3x3", 9), columns("minecraft:generic_9x6", 54), columns("sunrise:mount0", 15)), (5, 3, 9, 5));
    }

    #[test]
    fn ignored_slots_never_enter_the_click_order() {
        let area = Area { key: "player".into(), label: "", slots: (9..36).collect(), columns: 9 };
        let mut policy = Policy::default();
        policy.ignored.insert(0);
        policy.ignored.insert(26);
        let rows = order(&area, &policy);
        assert_eq!((rows.len(), rows[0], rows[rows.len() - 1]), (25, 10, 34));
        policy.columns = true;
        let columns = order(&area, &policy);
        assert_eq!((columns[0], columns[1]), (18, 27));
    }
}
