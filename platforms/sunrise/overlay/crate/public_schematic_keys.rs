//! Public key edges share the selected placement with the native schematic menu.
use crate::schematic_places as model;
use mod_api::{ClientHost, ClientServer, LevelRef};
use std::{io::{Read, Write}, path::PathBuf, sync::{Mutex, mpsc}};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub loaded: bool,
    pub list: Vec<model::Placement>,
    pub active: Option<usize>,
}
#[derive(Default)]
struct State {
    path: Option<PathBuf>, places: Places, revision: u64,
    keys: [bool; 10], owner: Option<(u128, u64)>,
    pending: Option<mpsc::Receiver<Result<(u64, Places), String>>>,
    error: Option<String>,
    creation: bool,
    world: Option<World>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(STATE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(State::default))
}
fn path(host: &dyn ClientHost) -> PathBuf {
    crate::data_storage::settings_data_dir(|| host.instance_dir().join("sunrise-mods/.sunrise-mod-data/draimhorizon")).join("schematic_places")
}
fn decode(raw: &str) -> Result<Places, String> {
    let list = model::decode(raw);
    if raw.lines().filter(|l| !l.trim().is_empty()).count() != list.len() {
        return Err("Invalid schematic placements; the original file was preserved.".into());
    }
    let list = list.into_iter().map(|mut p| { p.scope = model::stable_world(&p.scope); p }).collect();
    Ok(Places { loaded: true, list, active: None })
}
fn read_creation(path: &std::path::Path) -> Result<String, String> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if !m.file_type().is_file() => {
            return Err("Placement settings must be an ordinary local file.".into());
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    read(path)
}
fn read(path: &std::path::Path) -> Result<String, String> {
    let mut raw = String::new();
    match std::fs::File::open(path) {
        Ok(file) => { file.take(262145).read_to_string(&mut raw).map_err(|e| e.to_string())?; }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    if raw.len() > 262144 { return Err("Schematic placement file exceeds the size limit.".into()); }
    Ok(raw)
}
/// Native menu reads and edits invalidate older worker results.
pub fn with_places<T>(path: PathBuf, raw: Option<String>, f: impl FnOnce(&mut Places) -> T) -> T {
    state(|s| {
        if s.path.as_ref() != Some(&path) {
            s.path = Some(path); s.places = Places::default(); s.revision = s.revision.wrapping_add(1);
        }
        if !s.places.loaded {
            match decode(raw.as_deref().unwrap_or("")) {
                Ok(p) => s.places = p,
                Err(e) => s.error = Some(e),
            }
        }
        let before = s.places.clone();
        let result = f(&mut s.places);
        if s.places != before { s.revision = s.revision.wrapping_add(1); }
        result
    })
}
const KEYS: [&str; 10] = [
    "schematic_toggle", "schematic_remove", "schematic_rotate", "schematic_here",
    "schematic_forward", "schematic_back", "schematic_left", "schematic_right",
    "schematic_up_down", "schematic_down",
];
/// Only the selection is per login. Do not edit the saved placements or visibility on a switch.
fn observe_owner(s: &mut State, owner: Option<(u128, u64)>, keys: [bool; 10]) {
    if s.owner != owner {
        s.owner = owner;
        s.places.active = None;
        s.keys = keys;
        s.revision = s.revision.wrapping_add(1);
    }
}
pub fn reset() { state(|s| { observe_owner(s, None, [false; 10]); observe_world(s, None); s.keys = [false; 10]; }); }

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct World {
    pub(crate) owner: (u128, u64),
    pub(crate) level: LevelRef,
    pub(crate) local: bool,
    pub(crate) dimension: String,
    pub(crate) scope: String,
}
impl World {
    pub(crate) fn placement_scope(&self) -> Option<&str> {
        (!self.local || !crate::TEST_PREVIEW).then_some(self.scope.as_str())
    }
    fn matches(&self, s: &State) -> bool {
        s.owner == Some(self.owner) && (!self.local || s.world.as_ref() == Some(self))
    }
}
fn observe_world(s: &mut State, world: Option<World>) {
    if s.world != world {
        if s.world.as_ref().is_some_and(|world| world.local)
            || world.as_ref().is_some_and(|world| world.local)
        {
            s.places.active = None;
        }
        s.world = world;
        s.revision = s.revision.wrapping_add(1);
    }
}
fn scope_for(server: ClientServer<'_>, uuid: u128, dimension: &str) -> Option<String> {
    if !server.integrated_local {
        let address = server.address.filter(|address| !address.is_empty() && !address.starts_with("local://"))?;
        return Some(format!("{address}#{dimension}"));
    }
    let folder = server.save_folder.filter(|folder| {
        !folder.trim().is_empty()
            && !matches!(*folder, "." | "..")
            && !folder.chars().any(|c| c.is_control() || matches!(c, '/' | '\\'))
    })?;
    let folder = folder.replace('%', "%25").replace('#', "%23").replace(':', "%3a");
    let scope = format!("local://{uuid:032x}/{folder}#{dimension}");
    (scope.len() <= 512).then_some(scope)
}
pub(crate) fn current_world(host: &dyn ClientHost) -> Option<World> {
    if !host.on("draimhorizon") {
        return None;
    }
    let player = host.local_player()?;
    let server = host.client_session().client_server()?;
    let owner = (player.uuid(), player.entity().epoch().get());
    let dimension = player.dimension(host)?.to_string();
    Some(World {
        owner,
        level: player.level(host)?,
        local: server.integrated_local,
        scope: scope_for(server, owner.0, &dimension)?,
        dimension,
    })
}
fn new_placement(scope: &str, file: &str, pos: [f64; 3]) -> Option<model::Placement> {
    if scope.is_empty() || scope.len() > 512 || scope.chars().any(char::is_control)
        || !crate::public_schematic_ghost::litematic_name(file)
        || pos.iter().any(|v| !v.is_finite())
    {
        return None;
    }
    let [x, y, z] = pos.map(f64::floor);
    if x.abs() > 29_999_984.0 || z.abs() > 29_999_984.0 || y.abs() > 2048.0 {
        return None;
    }
    Some(model::Placement {
        scope: scope.to_owned(), file: file.to_owned(), origin: [x as i32, y as i32, z as i32],
        rotation: 0, visible: true,
    })
}
fn appended(raw: &str, before: &Places, placement: model::Placement) -> Result<(String, Places), String> {
    let mut next = decode(raw)?;
    if next.list != before.list {
        return Err("Placement settings changed; reopen the menu before retrying.".into());
    }
    if next.list.len() >= model::MAX {
        return Err("Saved placement limit reached. No existing placement was removed.".into());
    }
    if next.list.iter().any(|p| p.scope == placement.scope
        && p.file.eq_ignore_ascii_case(&placement.file) && p.origin == placement.origin)
    {
        return Err("A placement for this file already exists at these coordinates.".into());
    }
    // Preserve all existing bytes, even valid legacy rows and line endings.
    let mut after = raw.to_owned();
    if !after.is_empty() && !after.ends_with('\n') {
        after.push('\n');
    }
    after.push_str(&model::encode(std::slice::from_ref(&placement)));
    if after.len() > 262144 {
        return Err("Placement settings would exceed the size limit.".into());
    }
    next.active = Some(next.list.len());
    next.list.push(placement);
    Ok((after, next))
}
fn write_append(path: &std::path::Path, old: &str, new: &str) -> Result<(), String> {
    let saved = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        _ => return Err("Placement settings must be an ordinary local file.".into()),
    };
    let pending = path.with_extension(format!("{}.create-pending", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&pending)
        .map_err(|e| e.to_string())?;
    let written = (|| {
        file.write_all(new.as_bytes()).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        if read_creation(path)? != old {
            return Err("Placement settings changed; the existing file was not replaced.".into());
        }
        if saved {
            std::fs::rename(&pending, path)
        } else {
            // Creating the first settings file must fail if it appeared concurrently.
            std::fs::hard_link(&pending, path)
        }.map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(pending);
    written
}
pub(crate) fn create_menu_placement(host: &dyn ClientHost, file: &str) -> Result<(), String> {
    if crate::TEST_PREVIEW {
        return Err("New local placements require Sunrise Full.".into());
    }
    let expected = current_world(host).ok_or("Join a supported world first.")?;
    let scope = expected.placement_scope().ok_or("Join a supported world first.")?;
    let player = host.local_player().ok_or("Player unavailable.")?;
    let owner = expected.owner;
    let pos = player.entity().position(host).ok_or("Player position unavailable.")?;
    let placement = new_placement(scope, file, pos).ok_or("Invalid schematic name or position.")?;
    let path = path(host);
    let root = crate::public_schematic_ghost::directory(host);
    let (revision, before) = state(|s| {
        if s.owner != Some(owner) || s.world.as_ref() != Some(&expected)
            || s.path.as_ref() != Some(&path) || !s.places.loaded || s.pending.is_some()
        {
            return Err("Placements are not ready. Wait and try again.");
        }
        Ok((s.revision, s.places.clone()))
    })?;
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new().name("sunrise-create-schematic-placement".into()).spawn(move || {
        let work = (|| {
            use crate::public_schematic_ghost::{self as ghost, Failure};
            ghost::validate_new_litematic(&root, &placement).map_err(|e| match e {
                Failure::TooLarge => "This file exceeds the Full preview size limit.",
                Failure::Invalid => "The file is not a valid, non-empty Litematica blueprint here.",
                _ => "This local .litematic file could not be opened safely.",
            })?;
            let old = read_creation(&path)?;
            let (new, next) = appended(&old, &before, placement)?;
            state(|s| {
                if s.revision != revision || s.owner != Some(owner)
                    || s.world.as_ref() != Some(&expected)
                {
                    return Err("The world or selection changed; the placement was not saved.".into());
                }
                write_append(&path, &old, &new)
            })?;
            Ok((revision, next))
        })();
        let _ = tx.send(work);
    }).map_err(|e| e.to_string())?;
    state(|s| { s.pending = Some(rx); s.creation = true; });
    Ok(())
}

/// Return only geometry inputs. The renderer never reads a file or holds this lock across a host call.
pub(crate) fn selected_anchor(world: &World) -> Option<([i32; 3], u8)> {
    state(|s| selection(s, world).map(|p| (p.origin, p.rotation)))
}
pub(crate) fn selected_placement(world: &World) -> Option<model::Placement> {
    state(|s| selection(s, world).cloned())
}
fn selection<'a>(s: &'a State, world: &World) -> Option<&'a model::Placement> {
    if !world.matches(s) {
        return None;
    }
    placement(s, world.owner, world.placement_scope()?)
}
fn placement<'a>(s: &'a State, owner: (u128, u64), scope: &str) -> Option<&'a model::Placement> {
    if s.owner != Some(owner) || !s.places.loaded { return None; }
    let p = s.places.list.get(s.places.active?)?;
    (p.visible && p.scope == scope).then_some(p)
}
#[derive(Clone, Debug)]
pub(crate) struct MenuPlacement {
    index: usize,
    revision: u64,
    pub(crate) value: model::Placement,
    pub(crate) selected: bool,
}
fn menu_entries(s: &State, owner: (u128, u64), scope: &str) -> Option<Vec<MenuPlacement>> {
    if s.owner != Some(owner) || !s.places.loaded || s.pending.is_some() {
        return None;
    }
    Some(s.places.list.iter().enumerate().filter(|(_, p)| selectable(p, scope)).map(|(index, p)| {
        MenuPlacement { index, revision: s.revision, value: p.clone(), selected: s.places.active == Some(index) }
    }).collect())
}
fn selectable(p: &model::Placement, scope: &str) -> bool {
    p.visible && p.scope == scope && crate::schematic::safe_filename(&p.file)
}
fn choose(s: &mut State, owner: (u128, u64), scope: &str, choice: &MenuPlacement) -> bool {
    if s.owner != Some(owner) || !s.places.loaded || s.pending.is_some() || s.revision != choice.revision
        || !s.places.list.get(choice.index).is_some_and(|p| p == &choice.value && selectable(p, scope))
    {
        return false;
    }
    s.places.active = (s.places.active != Some(choice.index)).then_some(choice.index);
    s.revision = s.revision.wrapping_add(1);
    true
}
pub(crate) fn menu_placements(world: &World) -> Option<Vec<MenuPlacement>> {
    state(|s| {
        if !world.matches(s) { return None; }
        menu_entries(s, world.owner, world.placement_scope()?)
    })
}
pub(crate) fn choose_menu_placement(world: &World, choice: &MenuPlacement) -> bool {
    let Some(scope) = world.placement_scope() else { return false; };
    if !state(|s| world.matches(s) && choose(s, world.owner, scope, choice)) { return false; }
    crate::public_schematic_ghost::retry();
    true
}
pub fn command(host: &mut dyn ClientHost, invocation: &mod_api::CommandInvocation) -> Option<i32> {
    let args = invocation.arguments.iter().find_map(|arg| match &arg.value {
        mod_api::CommandArgumentValue::String(value) if arg.name == "args" => Some(value.as_str()), _ => None,
    }).unwrap_or("");
    let world = current_world(host)?;
    let scope = world.placement_scope()?;
    if args.trim() == "status" { return crate::public_schematic_ghost::status(host); }
    if args.trim() == "verify" { return crate::public_schematic_verify::command(host); }
    let selected = args.trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    let lines = state(|s| {
        if !s.places.loaded || (world.local && !world.matches(s)) { return vec!["Placements are loading. Try again after joining the world.".to_owned()]; }
        let visible: Vec<_> = s.places.list.iter().enumerate()
            .filter(|(_, p)| p.scope == scope && (!world.local || selectable(p, scope)))
            .map(|(i, p)| (i, p.file.clone())).collect();
        if let Some((index, _)) = selected.and_then(|i| visible.get(i)) {
            s.places.active = Some(*index); s.revision = s.revision.wrapping_add(1);
        }
        visible.into_iter().enumerate().map(|(i, (index, file))| {
            format!("{} {}. {}", if s.places.active == Some(index) { "*" } else { " " }, i + 1, file)
        }).collect::<Vec<_>>()
    });
    let l = crate::public_chat::settings(host).language;
    if selected.is_some() { crate::public_schematic_ghost::retry(); }
    let help = l.text("Выберите размещение: /horizonschematic <номер>. У видимого размещения отмечается начало: красная ось X, синяя Z. Бета-проекция показывает пустые места для блоков рядом. Состояние: /horizonschematic status. Сверка блоков: /horizonschematic verify. Клавиши настраиваются в управлении.",
        "Select a placement: /horizonschematic <number>. A visible placement shows its origin: red X, blue Z. The beta shows schematic blocks at empty positions nearby. Use /horizonschematic status for the preview and /horizonschematic verify to compare blocks. Bind its keys in Controls.");
    let _ = host.chat_line(mod_api::Text::literal(help));
    for line in lines { let _ = host.chat_line(mod_api::Text::literal(line)); }
    Some(1)
}
fn edges(previous: &mut [bool; 10], current: [bool; 10], playing: bool) -> [bool; 10] {
    let fresh = std::array::from_fn(|i| playing && current[i] && !previous[i]);
    *previous = current;
    fresh
}
fn edit(p: &mut Places, scope: &str, fresh: [bool; 10], feet: [i32; 3], yaw: f32, shift: bool) -> bool {
    let Some(index) = p.active.filter(|i| p.list.get(*i).is_some_and(|pl| pl.scope == scope)) else { return false; };
    let pl = &mut p.list[index];
    let shown = pl.visible;
    if fresh[0] { pl.visible = !pl.visible; }
    if shown {
        if fresh[2] { pl.rotation = pl.rotation / 4 * 4 + (pl.rotation % 4 + 1) % 4; }
        if fresh[3] { pl.origin = feet; }
        let up = if fresh[8] { if shift { -1 } else { 1 } } else { 0 } - i32::from(fresh[9]);
        pl.origin = model::nudge(pl.origin, yaw, i32::from(fresh[4]) - i32::from(fresh[5]),
            i32::from(fresh[7]) - i32::from(fresh[6]), up);
    }
    if fresh[1] { p.list.remove(index); p.active = None; }
    true
}
pub fn tick(host: &mut dyn ClientHost) {
    let path = path(host);
    let current = host.local_player().map(|p| (p.uuid(), p.entity().epoch().get()));
    let playing = host.on("draimhorizon") && host.playing() && host.window_focused()
        && host.is_mouse_grabbed() && !host.is_paused() && !host.reload_overlay_visible()
        && host.mod_screen().is_none() && host.observed_screen_id().is_none();
    let world = current_world(host);
    let keys = KEYS.map(|id| host.mod_key_mapping("draimhorizon", id).ok()
        .and_then(|k| k.is_down(host).ok()).unwrap_or(false));
    let (fresh, created) = state(|s| {
        if s.path.as_ref() != Some(&path) {
            s.path = Some(path.clone()); s.places = Places::default(); s.revision = s.revision.wrapping_add(1);
        }
        observe_owner(s, current, keys);
        observe_world(s, world.as_ref().filter(|_| !crate::TEST_PREVIEW).cloned());
        let mut created = false;
        let fresh = edges(&mut s.keys, keys, playing);
        if let Some(rx) = &s.pending {
            match rx.try_recv() {
                Ok(Ok((revision, places))) => {
                    if revision == s.revision { s.places = places; s.revision = s.revision.wrapping_add(1); created = s.creation; }
                    else if s.creation { s.places.loaded = false; }
                    s.creation = false;
                    s.pending = None;
                }
                Ok(Err(e)) => { s.pending = None; s.creation = false; s.error = Some(e); }
                Err(mpsc::TryRecvError::Disconnected) => { s.pending = None; s.creation = false; s.error = Some("Placement worker stopped.".into()); }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        (fresh, created)
    });
    if created {
        crate::public_schematic_ghost::retry();
        let l = crate::public_chat::settings(host).language;
        let _ = host.chat_line(mod_api::Text::literal(l.text(
            "Размещение сохранено и выбрано. Блоки не установлены.",
            "Placement saved and selected. No blocks were placed.",
        )));
    }
    if let Some(error) = state(|s| s.error.take()) {
        let _ = host.chat_line(mod_api::Text::literal(error)); return;
    }
    if !playing { return; }
    let Some(player) = host.local_player() else { return; };
    let Some(world) = world else { return; };
    let Some(scope) = world.placement_scope() else { return; };
    let Some(position) = player.entity().position(host) else { return; };
    let mut feet = position.map(|x| x.floor().clamp(i32::MIN as f64, i32::MAX as f64) as i32);
    let block = world.level.block_state(host, feet).and_then(|b| host.block_state_string(b));
    if block.as_deref().is_some_and(|b| b.starts_with("minecraft:farmland") || b.starts_with("minecraft:dirt_path"))
        && position[1] - f64::from(feet[1]) > 0.8 { feet[1] = feet[1].saturating_add(1); }
    let yaw = if world.local {
        player.entity().rotation(host).map(|[yaw, _]| yaw)
    } else {
        crate::frame_bridge::snapshot(host).map(|s| s.yaw)
    };
    let Some(yaw) = yaw.filter(|yaw| yaw.is_finite()) else { return; };
    let shift = player.is_secondary_use_active(host) == Some(true);
    let job = state(|s| {
        if s.pending.is_some() || !world.matches(s) { return None; }
        let mut next = s.places.clone();
        if next.loaded && (!fresh.iter().any(|k| *k) || !edit(&mut next, scope, fresh, feet, yaw, shift)) { return None; }
        Some((s.revision, s.places.clone(), next))
    });
    let Some((revision, before, next)) = job else { return; };
    let (tx, rx) = mpsc::sync_channel(1);
    let result = std::thread::Builder::new().name("draimhorizon-schematic-keys".into()).spawn(move || {
        let work = (|| {
            let raw = read(&path)?;
            if !before.loaded { return decode(&raw); }
            if model::encode(&decode(&raw)?.list) != model::encode(&before.list) {
                return Err("Schematic placements changed outside this editor; reopen the preview before retrying.".into());
            }
            // Native menu edits take this same mutex. Check and replace together
            // so an old key job cannot overwrite a newer menu selection or edit.
            state(|s| -> Result<(), String> {
                if s.revision != revision { return Err("Placement edit superseded.".into()); }
                let pending = path.with_extension(format!("{}.pending", std::process::id()));
                let result = (|| {
                    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&pending)?;
                    file.write_all(model::encode(&next.list).as_bytes())?;
                    file.sync_all()
                })();
                if let Err(e) = result { let _ = std::fs::remove_file(&pending); return Err(e.to_string()); }
                if let Err(e) = std::fs::rename(&pending, &path) {
                    let _ = std::fs::remove_file(pending); return Err(e.to_string());
                }
                Ok(())
            })?;
            Ok(next)
        })();
        let _ = tx.send(work.map(|p| (revision, p)));
    });
    if result.is_ok() { state(|s| s.pending = Some(rx)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Places {
        Places { loaded: true, active: Some(0), list: vec![model::Placement {
            scope: "server#dim".into(), file: "house".into(), origin: [0; 3], rotation: 8, visible: true,
        }] }
    }
    #[test]
    fn selection_is_scoped_and_reconnect_does_not_change_saved_placements() {
        let owner = (10, 7);
        let mut s = State { owner: Some(owner), places: sample(), ..State::default() };
        assert_eq!(placement(&s, owner, "server#dim").map(|p| (p.origin, p.rotation)), Some(([0; 3], 8)));
        assert!(placement(&s, owner, "other#dim").is_none());
        assert!(placement(&s, (11, 7), "server#dim").is_none());
        s.places.list[0].visible = false;
        assert!(placement(&s, owner, "server#dim").is_none());
        let saved = s.places.list.clone();
        let rev = s.revision;
        observe_owner(&mut s, Some((10, 8)), [true; 10]);
        assert_ne!(s.revision, rev);
        assert_eq!(s.places.active, None);
        assert_eq!(s.places.list, saved);
        assert!(placement(&s, (10, 8), "server#dim").is_none());
    }
    #[test]
    fn menu_selects_only_displayed_current_safe_placements_and_can_clear() {
        let owner = (10, 7);
        let scope = "server#dim";
        let mut places = sample();
        places.active = None;
        places.list[0].file = "house.litematic".into();
        for (file, world, visible) in [
            ("../other.litematic", scope, true), ("hidden.litematic", scope, false),
            ("other.litematic", "other#dim", true),
        ] {
            places.list.push(model::Placement {
                scope: world.into(), file: file.into(), origin: [0; 3], rotation: 0, visible,
            });
        }
        let mut s = State { owner: Some(owner), places, ..State::default() };
        let visible = menu_entries(&s, owner, scope).unwrap();
        assert_eq!(visible.len(), 1);
        assert!(menu_entries(&s, (11, 7), scope).is_none());
        let shown = &visible[0];
        let saved = s.places.list.clone();
        assert!(!choose(&mut s, (10, 8), scope, shown));
        assert!(!choose(&mut s, owner, "other#dim", shown));
        s.places.list[0].rotation = 1;
        assert!(!choose(&mut s, owner, scope, shown));
        s.places.list[0] = saved[0].clone();
        assert!(choose(&mut s, owner, scope, shown));
        assert!(!choose(&mut s, owner, scope, shown));
        let current = menu_entries(&s, owner, scope).unwrap();
        assert!(current[0].selected);
        assert!(choose(&mut s, owner, scope, &current[0]));
        assert_eq!(s.places.active, None);
        assert_eq!(s.places.list, saved);
        observe_owner(&mut s, Some((10, 8)), [false; 10]);
        assert!(!choose(&mut s, owner, scope, &current[0]));
    }

    #[test]
    fn appending_preserves_existing_bytes_and_selects_only_the_new_visible_row() {
        let raw = "server#dim\tOld.litematic\t1\t2\t3\t0\t1\r\n";
        let before = decode(raw).unwrap();
        let new = new_placement("server#dim", "New.LITEMATIC", [-0.5, 65.4, -16.01]).unwrap();
        let (after, next) = appended(raw, &before, new.clone()).unwrap();
        assert!(after.starts_with(raw));
        assert_eq!(new.origin, [-1, 65, -17]);
        assert_eq!(next.list[..1], before.list);
        assert_eq!(next.list[1], new);
        assert_eq!(next.active, Some(1));
        assert_eq!(decode(&after).unwrap().list, next.list);
        assert!(appended(raw, &before, before.list[0].clone()).is_err());
        assert!(appended("", &before, new.clone()).is_err());
        assert!(appended("invalid row", &before, new.clone()).is_err());
        let full = model::encode(&vec![before.list[0].clone(); model::MAX]);
        assert!(appended(&full, &decode(&full).unwrap(), new).is_err());
        for file in ["../bad.litematic", "C:bad.litematic", ".hidden.litematic", "good.schem"] {
            assert!(new_placement("server#dim", file, [0.0; 3]).is_none());
        }
        assert!(new_placement("server#dim", "ok.litematic", [f64::NAN; 3]).is_none());
        assert!(new_placement("server\t#dim", "ok.litematic", [0.0; 3]).is_none());
        assert!(new_placement("server#dim", "ok.litematic", [200.0, 65.0, 30_000_000.0]).is_none());
    }
    #[test]
    fn append_does_not_replace_changed_settings_or_reuse_a_foreign_temporary_file() {
        let root = std::env::temp_dir().join(format!(
            "sunrise-append-placement-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("schematic_places");
        write_append(&path, "", "first").unwrap();
        assert!(write_append(&path, "stale", "changed").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
        let pending = path.with_extension(format!("{}.create-pending", std::process::id()));
        std::fs::write(&pending, "other job").unwrap();
        assert!(write_append(&path, "first", "changed").is_err());
        assert_eq!(std::fs::read_to_string(&pending).unwrap(), "other job");
        std::fs::remove_file(pending).unwrap();
        write_append(&path, "first", "first\nsecond").unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "first\nsecond");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn placement_jobs_do_not_cross_the_level_or_server_boundary() {
        let mut s = State::default();
        let first = LevelRef::new(mod_api::WorldEpoch::new(1), mod_api::DimensionKey::OVERWORLD);
        let same_dimension_new_level = LevelRef::new(mod_api::WorldEpoch::new(2), mod_api::DimensionKey::OVERWORLD);
        let world = |level, scope: &str| World {
            owner: (1, 1),
            level,
            local: false,
            dimension: "minecraft:overworld".into(),
            scope: scope.into(),
        };
        observe_world(&mut s, Some(world(first, "same#dimension")));
        let revision = s.revision;
        observe_world(&mut s, Some(world(first, "same#dimension")));
        assert_eq!(s.revision, revision);
        observe_world(&mut s, Some(world(same_dimension_new_level, "same#dimension")));
        assert_ne!(s.revision, revision);
        let revision = s.revision;
        observe_world(&mut s, Some(world(same_dimension_new_level, "other#dimension")));
        assert_ne!(s.revision, revision);
    }

    fn integrated(save_folder: Option<&str>) -> ClientServer<'_> {
        ClientServer {
            name: Some("Workshop"),
            address: None,
            integrated_local: true,
            is_lan: false,
            save_folder,
        }
    }

    #[test]
    fn owned_save_keys_stay_distinct_from_each_other_and_from_legacy_server_rows() {
        let dim = "minecraft:overworld";
        let a = scope_for(integrated(Some("Workshop")), 42, dim).unwrap();
        let same_save = ClientServer { name: Some("Renamed world"), ..integrated(Some("Workshop")) };
        assert_eq!(scope_for(same_save, 42, dim), Some(a.clone()));
        let b = scope_for(integrated(Some("Workshop-2")), 42, dim).unwrap();
        assert_ne!(a, b);
        assert_ne!(a, scope_for(integrated(Some("Workshop")), 43, dim).unwrap());
        assert_ne!(a, scope_for(integrated(Some("Workshop")), 42, "minecraft:the_nether").unwrap());
        let loopback = ClientServer {
            address: Some("127.0.0.1:25565"),
            integrated_local: false,
            ..integrated(None)
        };
        let remote = scope_for(loopback, 42, dim).unwrap();
        assert_eq!(remote, "127.0.0.1:25565#minecraft:overworld");
        assert_ne!(remote, a);
        assert_eq!(scope_for(ClientServer { address: Some("Server.Example:25565"), ..loopback }, 42, dim).unwrap(),
            "Server.Example:25565#minecraft:overworld");
        for bad in [None, Some(""), Some(" "), Some("."), Some(".."), Some("path/to/save"), Some("path\\save"), Some("bad\tname")] {
            assert!(scope_for(ClientServer { address: loopback.address, ..integrated(bad) }, 42, dim).is_none());
        }
        let punctuated = scope_for(integrated(Some("Workshop#1:large")), 42, dim).unwrap();
        let literal_percent = scope_for(integrated(Some("Workshop%231%3alarge")), 42, dim).unwrap();
        assert!(punctuated.ends_with("/Workshop%231%3alarge#minecraft:overworld"));
        assert_ne!(punctuated, literal_percent);
        assert!(scope_for(ClientServer { address: Some("local://an-invalid-address"), ..loopback }, 42, dim).is_none());
        assert_ne!(a, scope_for(integrated(Some("workshop")), 42, dim).unwrap());
        let raw = "127.0.0.1:25565#minecraft:overworld\tOld.litematic\t1\t2\t3\t0\t1\r\n";
        let local = new_placement(&a, "Local.litematic", [2.0, 64.0, -3.0]).unwrap();
        let (after, next) = appended(raw, &decode(raw).unwrap(), local.clone()).unwrap();
        assert!(after.starts_with(raw));
        assert_eq!(model::stable_world(&a), a);
        assert_eq!(decode(&after).unwrap().list, next.list);
        assert!(selectable(&local, &a));
        assert!(!selectable(&local, &remote) && !selectable(&local, &b));
    }

    #[test]
    fn selected_local_placement_is_refused_when_live_level_or_save_changes() {
        let dimension = "minecraft:overworld";
        let world = |folder, epoch| World {
            owner: (42, 1),
            level: LevelRef::new(mod_api::WorldEpoch::new(epoch), mod_api::DimensionKey::OVERWORLD),
            local: true,
            dimension: dimension.into(),
            scope: scope_for(integrated(Some(folder)), 42, dimension).unwrap(),
        };
        let a = world("Workshop", 1);
        let b = world("Workshop-2", 1);
        let reloaded = world("Workshop", 2);
        let Some(scope) = a.placement_scope() else {
            assert!(crate::TEST_PREVIEW);
            return;
        };
        let mut s = State {
            owner: Some(a.owner),
            places: Places {
                loaded: true,
                list: vec![new_placement(scope, "Local.litematic", [2.0, 64.0, -3.0]).unwrap()],
                active: None,
            },
            ..State::default()
        };
        observe_world(&mut s, Some(a.clone()));
        let row = &menu_entries(&s, a.owner, scope).unwrap()[0];
        assert!(choose(&mut s, a.owner, scope, row));
        assert_eq!(selection(&s, &a).map(|p| p.origin), Some([2, 64, -3]));
        assert!(selection(&s, &b).is_none());
        assert!(selection(&s, &reloaded).is_none());

        observe_world(&mut s, Some(reloaded.clone()));
        assert!(selection(&s, &a).is_none());
        assert!(selection(&s, &reloaded).is_none());
        assert!(!choose(&mut s, reloaded.owner, scope, row));
        let current = &menu_entries(&s, reloaded.owner, scope).unwrap()[0];
        assert!(choose(&mut s, reloaded.owner, scope, current));
        assert!(selection(&s, &reloaded).is_some());
        observe_world(&mut s, None);
        assert!(selection(&s, &reloaded).is_none());
        assert_eq!(s.places.list.len(), 1);
    }

    #[test]
    fn movement_preserves_mirror_and_only_edits_the_selected_world() {
        let mut p = sample();
        let mut keys = [false; 10]; keys[2] = true; keys[4] = true; keys[8] = true;
        assert!(!edit(&mut p, "other#dim", keys, [9; 3], 0.0, false));
        assert!(edit(&mut p, "server#dim", keys, [9; 3], 0.0, true));
        assert_eq!(p.list[0].rotation, 9);
        assert_eq!(p.list[0].origin, [0, -1, 1]);
        p.list[0].visible = false;
        edit(&mut p, "server#dim", keys, [9; 3], 0.0, true);
        assert_eq!(p.list[0].origin, [0, -1, 1]);
    }
    #[test]
    fn held_keys_do_not_repeat_or_replay_after_a_screen() {
        let mut old = [false; 10]; let mut pressed = old; pressed[0] = true;
        assert!(edges(&mut old, pressed, true)[0]);
        assert!(!edges(&mut old, pressed, true)[0]);
        edges(&mut old, [false; 10], false);
        edges(&mut old, pressed, false);
        assert!(!edges(&mut old, pressed, true)[0]);
    }
}
