//! Read-only inventory search through public screen events and item decorations.
use crate::{input, inventory_preferences, ui_style as style};
use mod_api::{ClientHost, DrawContext, ItemStack, MenuRef, Registrar, RegistrationContext, ScreenView};
use std::{collections::{BTreeSet, HashSet}, sync::{Mutex, OnceLock}};

const ID: &str = "draimhorizon";
const LIMIT: usize = 96;
const SLOT_LIMIT: usize = 2048;
static REGISTERED: OnceLock<HashSet<mod_api::ItemKey>> = OnceLock::new();

fn borders(x: f32, y: f32) -> [[f32; 4]; 4] {
    [[x-1.0,y-1.0,18.0,1.0], [x-1.0,y+16.0,18.0,1.0],
        [x-1.0,y,1.0,16.0], [x+16.0,y,1.0,16.0]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Owner { account: u128, epoch: u64, menu: MenuRef }

fn live_owner(host: &dyn ClientHost) -> Option<Owner> {
    let player = host.local_player()?;
    Some(Owner { account: player.uuid(), epoch: player.entity().epoch().get(), menu: player.container_menu(host)? })
}

fn eligible(host: &dyn ClientHost, screen: &ScreenView<'_>) -> bool {
    host.on(ID) && screen.id == "inventory" && screen.mod_screen.is_none()
        && !screen.title.is_some_and(|title| inventory_preferences::economic_title(&host.text_string(title)))
}

#[derive(Default)]
struct State {
    home: Option<(u128, u64)>,
    owner: Option<Owner>,
    text: input::TextInput,
    field: input::SearchFocus,
    pressed: BTreeSet<i32>,
}

impl State {
    fn observe(&mut self, next: Option<Owner>) {
        if self.owner != next {
            self.field.draw(None);
            self.pressed.clear();
            self.owner = next;
        }
        if let Some(owner) = next {
            let home = (owner.account, owner.epoch);
            if self.home != Some(home) {
                self.text = input::TextInput::default();
                self.home = Some(home);
            }
        }
    }
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    f(&mut STATE.get_or_init(|| Mutex::new(State::default())).lock().unwrap_or_else(|e| e.into_inner()))
}

fn activate(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Option<Owner> {
    let owner = eligible(host, screen).then(|| live_owner(host)).flatten();
    state(|s| s.observe(owner));
    owner
}

pub fn shown(host: &dyn ClientHost, screen: &ScreenView<'_>) { let _ = activate(host, screen); }
pub fn closing(screen: &ScreenView<'_>) {
    if screen.id == "inventory" { state(|s| s.observe(None)); }
}
pub fn reset() { state(|s| *s = State::default()); }

fn current_rect(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Option<[f32; 4]> {
    let size = host.window_size()?;
    let scale = host.gui_scale()?.max(1);
    input::search_rect(screen.rect, size.map(|dimension| dimension.div_ceil(scale) as f32))
}

fn item_text(host: &dyn ClientHost, stack: &ItemStack) -> String {
    let id = stack.item().id(host).unwrap_or_default();
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let key = path.replace('/', ".");
    let fallback = path.replace('_', " ");
    let item = host.translate(&format!("item.{namespace}.{key}")).unwrap_or_else(|| fallback.clone());
    let block = host.translate(&format!("block.{namespace}.{key}")).unwrap_or(fallback);
    let custom = stack.custom_name(host).ok().flatten().map(|text| host.text_string(&text)).unwrap_or_default();
    format!("{id} {item} {block} {}", crate::runtime::strip_formatting(&custom))
}

pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) {
    let Some(owner) = activate(host, screen) else { return; };
    let query = state(|s| s.text.value.clone());
    let (mut found, mut total) = (0, 0);
    let boxes = owner.menu.slot_boxes(host).unwrap_or_default();
    let mut extra = Vec::new();
    for slot in 0..owner.menu.slot_count(host).unwrap_or(0).min(SLOT_LIMIT) {
        if let Some(stack) = owner.menu.slot(host, slot).flatten() {
            total += 1;
            if input::matches(&query, &item_text(host, &stack)) {
                found += 1;
                // Content-mod items do not exist in RegistrationContext's frozen vanilla
                // registry. Paint their visible live menu slots without double borders.
                if !query.trim().is_empty()
                    && !REGISTERED.get().is_some_and(|keys| keys.contains(&stack.item()))
                    && let Some(Some(rect)) = boxes.get(slot)
                    && rect.iter().all(|v| v.is_finite()) && rect[2] == 16.0 && rect[3] == 16.0
                { extra.push([rect[0], rect[1]]); }
            }
        }
    }
    crate::public_chat_view::draw_on_screen(host, draw, |host, ui| {
        if live_owner(host) != Some(owner) { return; }
        for [x, y] in &extra {
            for rect in borders(*x, *y) { ui.fill(rect, 0xe9000000 | ui.prefs.accent.color()); }
        }
        let rect = input::search_rect(screen.rect, ui.canvas.size());
        let Some((rect, value, focus, cursor)) = state(|s| {
            if s.owner != Some(owner) { return None; }
            s.field.draw(rect);
            Some((rect?, s.text.value.clone(), s.field.focused, s.text.cursor))
        }) else { return; };
        let accent = ui.prefs.accent.color();
        ui.rounded(rect, 3.0, if focus { 0xf0223043 } else { 0xe9182230 });
        ui.icon(style::Icon::Search, [rect[0]+5.0,rect[1]+4.0,9.0,9.0], accent);
        let count = if !value.is_empty() && rect[2] >= 150.0 { format!("{found} / {total}") } else { String::new() };
        let count_width = if count.is_empty() { 0.0 } else { ui.width(&count) + 6.0 };
        let clear = if value.is_empty() { 0.0 } else { 17.0 };
        let width = (rect[2] - 22.0 - clear - count_width).max(4.0);
        let language = crate::public_chat::state(|s| s.settings.language);
        let mut text = if value.is_empty() && !focus {
            language.text("Поиск предмета", "Search items").to_owned()
        } else if focus {
            format!("{}│{}", &value[..cursor], &value[cursor..])
        } else { value.clone() };
        while ui.width(&text) > width && text.chars().count() > 1 {
            text.drain(..text.chars().next().unwrap().len_utf8());
        }
        ui.canvas.push_clip([rect[0]+17.0, rect[1], rect[0]+17.0+width, rect[1]+rect[3]]);
        ui.text(&text, [rect[0]+18.0,rect[1]+5.0], if value.is_empty() && !focus {0x9aacc0} else {0xe3ebf3},1.0);
        ui.canvas.pop();
        if !count.is_empty() { ui.text(&count,[rect[0]+rect[2]-clear-count_width,rect[1]+5.0],0x9aacc0,1.0); }
        if !value.is_empty() { ui.icon(style::Icon::Close,[rect[0]+rect[2]-13.0,rect[1]+4.0,9.0,9.0],0xb8c9d7); }
    });
}

pub fn pressed(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    let Some(owner) = activate(host, screen) else { return false; };
    let current = current_rect(host, screen);
    state(|s| {
        if s.owner == Some(owner)
            && let Some(rect) = s.field.current(current).filter(|rect| style::contains(*rect, screen.mouse))
        {
            s.pressed.insert(button);
            if button == 0 {
                if !s.text.value.is_empty() && screen.mouse[0] >= rect[0] + rect[2] - 17.0 { s.text = input::TextInput::default(); }
                s.field.focused = true;
            }
            true
        } else { s.field.focused = false; false }
    })
}

pub fn released(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    activate(host, screen).is_some() && state(|s| s.pressed.remove(&button))
}

pub fn typed(host: &dyn ClientHost, screen: &ScreenView<'_>, c: char, modifiers: u32) -> bool {
    let Some(owner) = activate(host, screen) else { return false; };
    let rect = current_rect(host, screen);
    state(|s| {
        if s.owner != Some(owner) || s.field.current(rect).is_none() || !s.field.focused { return false; }
        if modifiers & 2 == 0 { s.text.insert(&c.to_string(), LIMIT); }
        true
    })
}

pub fn key(host: &dyn ClientHost, screen: &ScreenView<'_>, key: &str, modifiers: u32) -> bool {
    let Some(owner) = activate(host, screen) else { return false; };
    let rect = current_rect(host, screen);
    let (handled, edit) = state(|s| {
        if s.owner != Some(owner) || s.field.current(rect).is_none() { return (false,input::Edit::Ignored); }
        if key == "key.keyboard.f" && modifiers & 2 != 0 {
            s.field.focused = true; s.text.anchor = Some(0); s.text.cursor = s.text.value.len();
            return (true, input::Edit::Handled);
        }
        if !s.field.focused { return (false,input::Edit::Ignored); }
        if matches!(key,"key.keyboard.escape"|"key.keyboard.enter") {
            s.field.focused=false; return (true,input::Edit::Handled);
        }
        (true,s.text.key(key,modifiers & 2 != 0,modifiers & 1 != 0))
    });
    match edit {
        input::Edit::Copy(text) => { let _ = host.set_clipboard_text(&text); }
        input::Edit::Paste => {
            if let Some(text) = host.clipboard_text() {
                state(|s| if s.owner == Some(owner) && s.field.focused { s.text.insert(&text,LIMIT); });
            }
        }
        _ => {}
    }
    handled
}

struct Highlight;
#[mod_api::sunrise_part]
impl mod_api::ItemPart for Highlight {
    fn item_decorations(&self, host: &dyn ClientHost, event: &mut mod_api::ItemDecorationsEvent<'_>) {
        if !host.on(ID) { return; }
        let Some(owner) = live_owner(host) else { return; };
        let query = state(|s| (s.owner == Some(owner)).then(|| s.text.value.clone()));
        let Some(query) = query.filter(|query| !query.trim().is_empty()) else { return; };
        if !input::matches(&query,&item_text(host,event.stack)) { return; }
        let color = 0xe9000000 | crate::public_chat::settings(host).appearance.accent.color();
        for rect in borders(event.x, event.y) { let _ = event.draw.fill(rect,color); }
    }
}

pub fn register(registrar: &mut dyn Registrar, context: &RegistrationContext) {
    let mut registered = HashSet::new();
    if let Some(items) = context.registry("minecraft:item") {
        for id in items {
            let key = registrar.item_key(id);
            if registered.insert(key) { registrar.item_part(key,Highlight); }
        }
    }
    let _ = REGISTERED.set(registered);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner(account: u128, epoch: u64, generation: u64) -> Owner {
        // Synthetic handles for controller tests; no game object or inventory write is used.
        let entity = mod_api::EntityRef::new(mod_api::WorldEpoch::new(epoch), 1);
        let player = mod_api::__private::game::player_ref(entity, account);
        Owner { account, epoch, menu: mod_api::__private::game::menu_ref(player, 1, generation) }
    }

    #[test]
    fn menus_retain_the_query_but_never_focus_or_clicks_from_another_owner() {
        let mut state = State::default();
        let first = owner(1, 2, 3);
        state.observe(Some(first));
        state.text.insert("diamond", LIMIT);
        state.field.focused = true;
        state.pressed.insert(0);
        state.observe(Some(owner(1, 2, 4)));
        assert_eq!(state.text.value, "diamond");
        assert!(!state.field.focused && state.pressed.is_empty());
        state.observe(Some(owner(9, 2, 4)));
        assert!(state.text.value.is_empty());
        state.text.insert("gold", LIMIT);
        state.observe(Some(owner(9, 8, 4)));
        assert!(state.text.value.is_empty());
    }

    #[test]
    fn unicode_edits_are_bounded_and_all_query_words_match() {
        let mut state = State::default();
        state.text.insert("Алмазный_меч",LIMIT);
        assert!(input::matches(&state.text.value,"minecraft:diamond_sword Алмазный меч"));
        state.text.key("key.keyboard.a",true,false);
        state.text.insert(&"Я".repeat(200),LIMIT);
        assert_eq!(state.text.value.chars().count(),LIMIT);
        assert!(state.text.value.is_char_boundary(state.text.cursor));
        state.observe(None);
        assert!(!state.field.focused && state.pressed.is_empty());
    }
}
