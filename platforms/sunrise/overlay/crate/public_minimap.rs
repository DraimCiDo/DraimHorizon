//! The live minimap on the public Sunrise path. On the client tick, terrain tiles around the player
//! come from public chunk snapshots (`public_minimap_scan`), the image is composed with the shared
//! map shading (`map_history::compose_minimap`) and uploaded as the mod's dynamic texture; on
//! `render_gui_post` it is drawn in the chosen corner with the native frame, compass letters,
//! scale bar and the player's arrow and face.
use crate::{
    claim_map as model,
    gui_canvas::{self, Canvas, HostMeasure},
    map_history as history,
    public_minimap_scan::{Layer, Scanner},
    ui_canvas::Ui,
};
use mod_api::{ClientHost, DrawContext, HudMode, Identifier};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::{Mutex, atomic::{AtomicU64, Ordering}},
    time::{Duration, Instant},
};

const ID: &str = "draimhorizon";
/// The image's side in texels, as natively.
const SIZE: usize = 128;
const TEXTURE: &str = "draimhorizon:minimap";
/// The scan's share of a client tick.
const SCAN_BUDGET: Duration = Duration::from_micros(400);
#[derive(Clone, Copy)]
pub(crate) struct Dot {
    pub point: [f64; 2],
    pub hostile: bool,
}

struct Nearby {
    owner: Owner,
    dimension: String,
    prefs: model::Preferences,
    time: Instant,
    dots: Vec<Dot>,
}

static NEARBY: Mutex<Option<Nearby>> = Mutex::new(None);

fn mob_color(p: model::Preferences, id: &str, category: mod_api::MobCategory) -> Option<bool> {
    use mod_api::MobCategory::*;
    if id == "minecraft:player" || matches!(category, Misc) {
        return None;
    }
    let hostile = matches!(category, Monster);
    p.mob_visible(id, hostile).then_some(hostile)
}

pub(crate) fn nearby(host: &dyn ClientHost, dimension: &str, prefs: model::Preferences) -> Vec<Dot> {
    use std::ops::ControlFlow;
    if crate::TEST_PREVIEW || prefs.mobs == 0 {
        return Vec::new();
    }
    let (Some(current), Some(player)) = (owner(host), host.local_player()) else { return Vec::new() };
    if player.dimension(host).is_none_or(|d| d.to_string() != dimension) {
        return Vec::new();
    }
    let (Some(level), Some([x, y, z])) = (player.level(host), player.entity().position(host)) else { return Vec::new() };
    if ![x, y, z].into_iter().all(f64::is_finite) {
        return Vec::new();
    }
    if let Some(cache) = NEARBY.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && cache.owner == current && cache.dimension == dimension && cache.prefs == prefs
        && cache.time.elapsed() < REFRESH
    {
        return cache.dots.clone();
    }
    let mut dots = Vec::new();
    let mut remaining = 512;
    let result = level.visit_entities_in(host, [x-96., y-48., z-96.], [x+96., y+48., z+96.], &mut |entity| {
        if remaining == 0 || dots.len() >= 128 { return ControlFlow::Break(()) }
        remaining -= 1;
        if entity.is_alive(host) == Some(true)
            && let Some(kind) = entity.kind(host)
            && let Some(category) = kind.category(host)
            && let Some(id) = kind.id(host)
            && let Some(hostile) = mob_color(prefs, &id, category)
            && let Some(nbt) = entity.client_nbt(host)
            && matches!(nbt.get(&"Invisible".into()), None | Some(mod_api::Tag::Byte(0)))
            && let Some([mx, _, mz]) = entity.position(host)
            && mx.is_finite() && mz.is_finite()
        {
            dots.push(Dot { point: [mx, mz], hostile });
        }
        ControlFlow::Continue(())
    });
    if result.is_err() { dots.clear() }
    *NEARBY.lock().unwrap_or_else(|e| e.into_inner()) = Some(Nearby {
        owner: current, dimension: dimension.to_owned(), prefs, time: Instant::now(), dots: dots.clone(),
    });
    dots
}

pub(crate) fn paint_dot(ui: &mut Ui<'_>, [x, y]: [f32; 2], hostile: bool) {
    ui.fill([x - 2.5, y - 2.5, 5., 5.], 0xeb101820);
    ui.fill([x - 1.5, y - 1.5, 3., 3.], if hostile { 0xffff5864 } else { 0xff70ecad });
}

#[test]
fn mob_modes_respect_species_filters_and_exclude_players_and_misc() {
    use mod_api::MobCategory::*;
    let mut p = model::Preferences::default();
    assert_eq!(mob_color(p, "minecraft:cow", Creature), Some(false));
    assert_eq!(mob_color(p, "minecraft:player", Creature), None);
    assert_eq!(mob_color(p, "minecraft:item", Misc), None);
    p.mobs = 2;
    assert_eq!(mob_color(p, "minecraft:cow", Creature), None);
    assert_eq!(mob_color(p, "minecraft:zombie", Monster), Some(true));
    p.toggle_mob(model::MOB_TYPES.iter().position(|id| *id == "zombie").unwrap());
    assert_eq!(mob_color(p, "minecraft:zombie", Monster), None);
    p.mobs = 0;
    assert_eq!(mob_color(p, "minecraft:creeper", Monster), None);
}

/// The image is composed again at least this often while tiles keep arriving.
const REFRESH: Duration = Duration::from_millis(150);
/// Preferences are read from disk again this often, so the menu's changes apply.
const PREFERENCES_EVERY: Duration = Duration::from_secs(2);
/// Chunks scanned around the player at most (the native radius is bounded by render distance).
const RADIUS_LIMIT: i32 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    account: u128,
    epoch: u64,
    server: Option<String>,
}

fn owner(host: &dyn ClientHost) -> Option<Owner> {
    let player = host.local_player()?;
    Some(Owner {
        account: player.uuid(),
        epoch: player.entity().epoch().get(),
        server: host
            .client_session()
            .client_server()
            .and_then(|server| server.address)
            .map(|address| address.to_ascii_lowercase()),
    })
}

fn same_scope(scope: Option<&(Owner, String, Layer)>, current: &Owner, dimension: &str) -> bool {
    scope
        .is_some_and(|(owner, saved_dimension, _)| owner == current && saved_dimension == dimension)
}

struct State {
    preferences: model::Preferences,
    preferences_at: Option<Instant>,
    scanner: Scanner,
    tiles: BTreeMap<(i32, i32), history::Tile>,
    scope: Option<(Owner, String, Layer)>,
    palette: Vec<u32>,
    texture: bool,
    shown: Option<Shown>,
    /// The marks drawn over the image, from the last snapshot.
    marks: std::sync::Arc<Vec<model::Mark>>,
    friend_color: u32,
    composed_at: Instant,
}

/// What the uploaded image shows.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    view: model::View,
    shading: bool,
    /// The player's yaw and position, for the arrow drawn over it.
    player: [f64; 2],
    /// The player's height, for the coordinates under the map.
    height: f64,
    yaw: f32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(|| State {
        preferences: model::Preferences::default(),
        preferences_at: None,
        scanner: Scanner::default(),
        tiles: BTreeMap::new(),
        scope: None,
        palette: Vec::new(),
        texture: false,
        shown: None,
        marks: std::sync::Arc::new(Vec::new()),
        friend_color: 0,
        composed_at: Instant::now(),
    }))
}

fn data_dir(host: &dyn ClientHost) -> std::path::PathBuf {
    crate::data_storage::settings_data_dir(|| {
        host.instance_dir()
            .join("sunrise-mods/.sunrise-mod-data")
            .join(ID)
    })
}

pub fn grid_step() -> u8 {
    state(|s| s.preferences.grid_step)
}

fn read_preferences(path: &Path) -> io::Result<model::Preferences> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(model::Preferences::default()),
        Err(error) => return Err(error),
    };
    if !metadata.is_file() || metadata.len() > 4096 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid map preferences file"));
    }
    let mut raw = String::new();
    fs::File::open(path)?.take(4097).read_to_string(&mut raw)?;
    if raw.len() > 4096 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Map preferences are too large"));
    }
    model::Preferences::decode(raw.trim()).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreferencesError { Changed, Unreadable, Save }

fn persist_preferences(
    path: &Path,
    expected: model::Preferences,
    next: model::Preferences,
) -> Result<(), PreferencesError> {
    if read_preferences(path).map_err(|_| PreferencesError::Unreadable)? != expected {
        return Err(PreferencesError::Changed);
    }
    let parent = path.parent().ok_or(PreferencesError::Save)?;
    fs::create_dir_all(parent).map_err(|_| PreferencesError::Save)?;
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let pending = parent.join(format!(
        ".claim_map.{}.{}.tmp", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed),
    ));
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&pending)
        .map_err(|_| PreferencesError::Save)?;
    let result = (|| {
        file.write_all(next.encode().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending, path)
    })();
    if result.is_err() { let _ = fs::remove_file(pending); }
    result.map_err(|_| PreferencesError::Save)
}

pub(crate) fn save_preferences(
    host: &dyn ClientHost,
    expected: model::Preferences,
    next: model::Preferences,
) -> Result<(), PreferencesError> {
    let next = next.normalized();
    let result = persist_preferences(&data_dir(host).join("claim_map"), expected, next);
    state(|s| {
        if result.is_ok() {
            s.preferences = next;
            s.preferences_at = Some(Instant::now());
        } else {
            s.preferences_at = None;
        }
    });
    result
}

pub(crate) fn preferences(host: &dyn ClientHost) -> model::Preferences {
    let due = state(|s| {
        s.preferences_at
            .is_none_or(|at| at.elapsed() >= PREFERENCES_EVERY)
    });
    if due {
        let preferences = read_preferences(&data_dir(host).join("claim_map")).unwrap_or_default();
        state(|s| {
            s.preferences = preferences;
            s.preferences_at = Some(Instant::now());
        });
    }
    state(|s| s.preferences)
}

/// The vanilla map colours by colour id, as RGB, from the game's table.
pub(crate) fn palette(host: &dyn ClientHost) -> Vec<u32> {
    use mod_api::HostBlockStates as _;
    let states = host.block_states();
    (0..64u8)
        .map(|id| {
            // `id * 4 + 2` is the colour at full brightness (`MapColor.Brightness.NORMAL`).
            states
                .map_color_rgba(id.wrapping_mul(4).wrapping_add(2))
                .map_or(0, |[r, g, b, _]| {
                    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
                })
        })
        .collect()
}

/// What the map shows besides terrain, as the native snapshot builds it: the player's own claims,
/// online friends' shared claims, the player's waypoints and friends' last positions, plus
/// locally observed claims that do not override known claims.
fn source(
    position: [f64; 3],
    dimension: &str,
    yaw: f32,
    observations: Vec<model::Cell>,
) -> model::Snapshot {
    let own = crate::runtime::with_state(|s| s.shared_claims());
    let known = own.is_some();
    let you = crate::public_chat::state(|s| s.settings.language).text("Вы", "You");
    crate::client_state::state(|c| {
        let mut cells: Vec<_> = own
            .unwrap_or_default()
            .into_iter()
            .map(|claim| model::Cell {
                dimension: claim.dimension,
                x: claim.x,
                z: claim.z,
                owner: you.into(),
                reporter: None,
                own: true,
                foreign: false,
            })
            .collect();
        let mut marks = Vec::new();
        if let Some(store) = &c.waypoints {
            for w in store.all(&c.scope) {
                marks.push(model::Mark {
                    player: None,
                    friend: false,
                    skin: String::new(),
                    dimension: w.dimension.clone(),
                    position: [w.position[0], w.position[2]],
                    label: w.name.clone(),
                    color: w.color,
                });
            }
        }
        let online: Vec<_> = c
            .peers
            .iter()
            .filter(|peer| {
                c.tab_cache
                    .iter()
                    .any(|(uuid, name)| *uuid == peer.uuid && *name == peer.name)
                    && c.pins.as_ref().and_then(|p| p.get(&c.scope, peer.uuid))
                        == Some(peer.code.as_str())
            })
            .map(|peer| peer.uuid)
            .collect();
        if let Some(p) = &c.party {
            for friend in p.online(&online, crate::relay_dispatch::now(c)) {
                cells.extend(
                    friend
                        .claims
                        .clone()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|claim| model::Cell {
                            dimension: claim.dimension,
                            x: claim.x,
                            z: claim.z,
                            owner: friend.name.clone(),
                            reporter: None,
                            own: false,
                            foreign: false,
                        }),
                );
                marks.push(model::Mark {
                    player: Some(friend.uuid),
                    friend: true,
                    skin: String::new(),
                    dimension: friend.snapshot.dimension.clone(),
                    position: [friend.snapshot.position[0], friend.snapshot.position[2]],
                    label: friend.name.clone(),
                    color: c.visual.friend_color,
                });
            }
        }
        if !observations.is_empty() {
            let known_chunks: std::collections::BTreeSet<_> = cells
                .iter()
                .filter(|cell| cell.dimension == dimension)
                .map(|cell| (cell.x, cell.z))
                .collect();
            cells.extend(observations.into_iter().filter(|cell| {
                cell.dimension == dimension && !known_chunks.contains(&(cell.x, cell.z))
            }));
        }
        model::Snapshot {
            scope: c.scope.clone(),
            dimension: dimension.into(),
            player: position,
            player_uuid: c.own,
            player_skin: String::new(),
            yaw,
            cells,
            marks,
            mobs: Vec::new(),
            own_known: known,
            own_color: c.visual.own_color,
            friend_color: c.visual.friend_color,
        }
    })
}

fn texture_id() -> Option<Identifier> {
    Identifier::parse(TEXTURE).ok()
}

/// Drop the image and every tile (the mod or the minimap was switched off, or the world went).
pub fn reset(host: &mut dyn ClientHost) {
    let had = state(|s| {
        let had = s.texture;
        s.scanner.clear();
        s.tiles.clear();
        s.scope = None;
        s.shown = None;
        s.marks = std::sync::Arc::new(Vec::new());
        s.texture = false;
        had
    });
    if had && let Some(id) = texture_id() {
        let _ = host.release_dynamic_texture(&id);
    }
}

/// Whether there is a ceiling over the player at `head`: the Nether always, elsewhere a column
/// whose sky light at the player's block is zero, as the native live minimap selects its layer.
fn covered_above(
    host: &dyn ClientHost,
    level: mod_api::LevelRef,
    dimension: &str,
    position: [f64; 3],
    head: i32,
) -> bool {
    if dimension == "minecraft:the_nether" {
        return true;
    }
    let x = position[0].floor() as i32;
    let z = position[2].floor() as i32;
    // Client chunk lookup; `LevelRef::chunk_ref` is server-only.
    let Some(chunk) = host
        .chunk(level, [x >> 4, z >> 4])
        .and_then(|chunk| chunk.snapshot(host))
    else {
        return false;
    };
    if !chunk.has_light() {
        return false;
    }
    covered_by_sky(chunk.light(x.rem_euclid(16) as u8, head, z.rem_euclid(16) as u8))
}

/// Zero sky light hides the column from the sky; block light does not.
fn covered_by_sky(light: Option<(u8, u8)>) -> bool {
    light.is_some_and(|(sky, _)| sky == 0)
}

/// Once a client tick: scan nearby terrain within a budget and refresh the image.
pub fn tick(host: &mut dyn ClientHost) {
    if !host.on(ID) {
        reset(host);
        return;
    }
    let p = preferences(&*host);
    if !p.minimap {
        reset(host);
        return;
    }
    let Some(player) = host.local_player() else {
        reset(host);
        return;
    };
    let reads = (|| {
        let entity = player.entity();
        let position = entity.position(&*host)?;
        let dimension = player.dimension(&*host)?.to_string();
        let level = player.level(&*host)?;
        let yaw = host.camera().map_or(0.0, |camera| camera.yaw);
        Some((position, dimension, level, yaw))
    })();
    let Some((position, dimension, level, yaw)) = reads else {
        reset(host);
        return;
    };
    let Some(scope) = owner(&*host) else {
        reset(host);
        return;
    };
    let expected_owner = scope.clone();
    let expected_dimension = dimension.clone();
    let observation_scope = p
        .friends
        .then(|| crate::public_claim_observations::session(&*host))
        .flatten();
    let head = (position[1] + 1.62).floor() as i32;
    let covered = covered_above(&*host, level, &dimension, position, head);
    let layer = p
        .layer
        .live_minimap_ceiling(head, covered)
        .map_or(Layer::Surface, Layer::Below);
    let view = model::View {
        center: [position[0], position[2]],
        blocks_per_pixel: p.zoom,
    };
    let center = (
        (position[0].floor() as i32) >> 4,
        (position[2].floor() as i32) >> 4,
    );
    let radius = ((p.zoom * 4.0).ceil() as i32 + 1).clamp(1, RADIUS_LIMIT);
    let image = state(|s| {
        if s.palette.is_empty() {
            s.palette = palette(&*host);
        }
        let dimension_now = dimension.clone();
        let mut scanned_tiles: Vec<((i32, i32), history::Tile)> = Vec::new();
        let key = (scope, dimension, layer);
        if s.scope.as_ref() != Some(&key) {
            s.scanner.clear();
            s.tiles.clear();
            s.shown = None;
            s.marks = std::sync::Arc::new(Vec::new());
            s.scope = Some(key);
        }
        let before = Instant::now();
        let scanned = s
            .scanner
            .update(&*host, level, center, radius, layer, SCAN_BUDGET);
        for (at, color, height, depth) in s.scanner.tiles_since(before) {
            let tile = history::Tile {
                color: *color,
                height: *height,
                depth: *depth,
                rgb: [0; 256],
            };
            s.tiles.insert(at, tile.clone());
            scanned_tiles.push((at, tile));
        }
        let old = s.tiles.len();
        s.tiles.retain(|&(x, z), _| {
            (x - center.0).abs() <= radius + 2 && (z - center.1).abs() <= radius + 2
        });
        let removed = old != s.tiles.len();
        let shown = Shown {
            view,
            shading: p.shading,
            player: view.center,
            height: position[1],
            yaw,
        };
        let moved = s.shown.is_none_or(|last| {
            last.shading != p.shading
                || last.view.blocks_per_pixel != view.blocks_per_pixel
                || last
                    .view
                    .center
                    .into_iter()
                    .zip(view.center)
                    .any(|(a, b)| (a - b).abs() >= f64::from(p.zoom) / 4.0)
        });
        if !(moved || removed || scanned != 0 || s.composed_at.elapsed() >= REFRESH) {
            // The arrow still follows every tick.
            if let Some(last) = &mut s.shown {
                last.player = view.center;
                last.height = position[1];
                last.yaw = yaw;
            }
            return None;
        }
        let mut pixels = history::compose_minimap(
            &s.tiles,
            view.center,
            view.blocks_per_pixel,
            &s.palette,
            p.shading,
        );
        // Claims are painted into the image, as natively.
        let observations = crate::public_claim_observations::nearby(
            observation_scope.as_ref(),
            center,
            radius + 2,
        );
        let source = source(position, &dimension_now, yaw, observations);
        model::paint_aspect(&mut pixels, SIZE, view, &dimension_now, &source, p, 1.0);
        let mut marks: Vec<_> = source
            .marks
            .into_iter()
            .filter(|m| m.dimension == dimension_now)
            .collect();
        marks.sort_by_key(|m| (m.player.is_some(), m.friend));
        s.marks = std::sync::Arc::new(marks);
        s.friend_color = source.friend_color;
        s.composed_at = Instant::now();
        s.shown = Some(shown);
        Some((pixels, s.texture, scanned_tiles))
    });
    let Some((pixels, existed, scanned_tiles)) = image else {
        return;
    };
    if !scanned_tiles.is_empty() {
        crate::public_map::feed(&*host, &expected_dimension, layer, &p, &scanned_tiles);
    }
    let Some(id) = texture_id() else {
        return;
    };
    // Uploaded outside the lock: the host call can be slow. `existed` is the previous allocation
    // flag; success is tracked only on an Ok result, and a lost/unknown device returns to create.
    let uploaded = if existed {
        host.update_dynamic_texture(&id, SIZE as u32, SIZE as u32, &pixels)
    } else {
        host.create_dynamic_texture(&id, SIZE as u32, SIZE as u32, 1, &pixels)
    };
    let uploaded_ok = uploaded.is_ok();
    let allocation_kept = match &uploaded {
        Ok(()) => true,
        Err(mod_api::DynamicTextureError::Unknown)
        | Err(mod_api::DynamicTextureError::Unavailable)
        | Err(mod_api::DynamicTextureError::NotOwned) => false,
        Err(mod_api::DynamicTextureError::NameTaken) => true,
        Err(_) => existed,
    };
    // A successful create must still be released if the owner changed before the upload result
    // was recorded; reset() releases only when this flag is set.
    if uploaded_ok {
        state(|s| s.texture = true);
    }
    if owner(&*host).as_ref() != Some(&expected_owner) {
        reset(host);
        return;
    }
    state(|s| {
        if same_scope(s.scope.as_ref(), &expected_owner, &expected_dimension) {
            s.texture = allocation_kept;
            if !uploaded_ok {
                // An old allocation can still contain the previous world's image: hide it; a
                // lost allocation clears the flag so the next attempt creates it again.
                s.shown = None;
            }
        }
    });
}

/// The minimap's rectangle on a GUI of `size`, in its corner (0 top left, 1 top right,
/// 2 bottom left, 3 bottom right), clear of the hotbar at the bottom.
fn rect(size: [f32; 2], p: &model::Preferences) -> [f32; 4] {
    let side = f32::from(p.size).clamp(48.0, (size[0].min(size[1]) - 8.0).max(48.0));
    let x = if p.corner % 2 == 0 {
        4.0
    } else {
        size[0] - side - 4.0
    };
    let y = if p.corner < 2 {
        4.0
    } else {
        size[1] - side - 26.0
    };
    [x, y, side, side]
}

/// The corner the shown minimap takes and how far from that corner's top or bottom edge it
/// and its coordinates reach, for HUD cards stacked beside it.
pub fn occupied(size: [f32; 2]) -> Option<(u8, f32)> {
    let (p, shown) = state(|s| (s.preferences, s.shown.is_some()));
    if !shown || !p.minimap {
        return None;
    }
    let [_, y, _, side] = rect(size, &p);
    let edge = if p.corner < 2 { y + side } else { size[1] - y };
    Some((p.corner, edge + if p.coordinates { 32.0 } else { 0.0 }))
}

/// `render_gui_post`: the image, frame and player arrow, when there is an image.
pub fn draw(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    if !host.on(ID) || host.hud_mode() != HudMode::AllVisible {
        return;
    }
    let Some(current) = owner(host) else {
        return;
    };
    let Some(dimension) = host
        .local_player()
        .and_then(|player| player.dimension(host))
        .map(|dimension| dimension.to_string())
    else {
        return;
    };
    let (p, shown, texture, marks, friend_color) = state(|s| {
        (
            s.preferences,
            s.shown,
            s.texture && same_scope(s.scope.as_ref(), &current, &dimension),
            s.marks.clone(),
            s.friend_color,
        )
    });
    let (Some(shown), true) = (shown, texture && p.minimap) else {
        return;
    };
    let measure = HostMeasure(host);
    let prefs = crate::public_chat::settings(host).appearance;
    let language = crate::public_chat::state(|s| s.settings.language);
    let uuid = Some(current.account);
    let dots = nearby(host, &dimension, p);
    let mouse = host.cursor();
    let _ = draw.draw_gui(&mut |canvas| {
        let mut recording = Canvas::new(canvas.size());
        let mut ui = Ui {
            canvas: &mut recording,
            measure: &measure,
            prefs,
        };
        let marks = Marks {
            dots: &dots,
            marks: &marks,
            friend_color,
            dimension: &dimension,
            mouse,
        };
        paint(&mut ui, &p, shown, uuid, language, &marks);
        gui_canvas::replay(&recording.finish(), canvas);
        Ok(())
    });
}

/// The marks to draw over the image.
struct Marks<'a> {
    dots: &'a [Dot],
    marks: &'a [model::Mark],
    friend_color: u32,
    dimension: &'a str,
    mouse: [f32; 2],
}

fn paint(
    ui: &mut Ui<'_>,
    p: &model::Preferences,
    shown: Shown,
    uuid: Option<u128>,
    language: crate::language::Language,
    marks: &Marks<'_>,
) {
    let [x, y, w, h] = rect(ui.canvas.size(), p);
    let view = shown.view;
    ui.canvas.texture(
        TEXTURE,
        [x, y, w, h],
        [SIZE as i32, SIZE as i32],
        0xffffffff,
    );
    // The player's arrow and face, inside the map.
    let at = view.pixel_aspect(shown.player, SIZE as f32, 1.0);
    let at = [x + at[0] / SIZE as f32 * w, y + at[1] / SIZE as f32 * h];
    ui.canvas
        .push_clip([x + 1.0, y + 1.0, x + w - 1.0, y + h - 1.0]);
    for dot in marks.dots {
        let [u, v] = view.pixel_aspect(dot.point, SIZE as f32, 1.0);
        paint_dot(ui, [x + u / SIZE as f32 * w, y + v / SIZE as f32 * h], dot.hostile);
    }
    if p.marks {
        paint_marks(ui, [x, y, w, h], view, shown.player, language, marks);
    }
    let yaw = shown.yaw.to_radians();
    let dir = [-yaw.sin(), yaw.cos()];
    let right = [dir[1], -dir[0]];
    ui.canvas.quad(
        [
            [at[0] + dir[0] * 14.0, at[1] + dir[1] * 14.0],
            [at[0] + right[0] * 4.0, at[1] + right[1] * 4.0],
            [at[0] - right[0] * 4.0, at[1] - right[1] * 4.0],
            [at[0] + dir[0] * 14.0, at[1] + dir[1] * 14.0],
        ],
        0xfff0cc73,
    );
    ui.rect([at[0] - 6.0, at[1] - 6.0, 12.0, 12.0], 0xffe7f8ff);
    if let Some(uuid) = uuid {
        ui.canvas
            .face(uuid, [at[0] - 5.0, at[1] - 5.0], 10.0, true, 0xffffffff);
    }
    ui.canvas.pop();
    // The native frame: a border, compass letters and the scale bar.
    for r in [
        [x - 1.0, y - 1.0, w + 2.0, 1.0],
        [x - 1.0, y + h, w + 2.0, 1.0],
        [x - 1.0, y, 1.0, h],
        [x + w, y, 1.0, h],
    ] {
        ui.fill(r, 0xff6c7e91);
    }
    for (text, at) in [
        ("N", [x + w / 2.0 - 3.0, y + 3.0]),
        ("S", [x + w / 2.0 - 3.0, y + h - 10.0]),
        ("W", [x + 3.0, y + h / 2.0 - 4.0]),
        ("E", [x + w - 9.0, y + h / 2.0 - 4.0]),
    ] {
        ui.fill([at[0] - 1.0, at[1] - 1.0, 8.0, 10.0], 0xc0101720);
        ui.text(text, at, if text == "N" { 0xf0cc73 } else { 0xc8d2dd }, 1.0);
    }
    if let Some((blocks, pixels)) =
        model::scale_bar(f64::from(view.blocks_per_pixel) * SIZE as f64, w, w * 0.28)
    {
        let bx = x + 6.0;
        let by = y + h - 6.0;
        let text = if blocks >= 1000.0 {
            format!("{} {}", blocks / 1000.0, language.text("км", "km"))
        } else {
            format!("{blocks:.0} {}", language.text("м", "m"))
        };
        let label_width = (pixels + 5.0).max(ui.width(&text) + 6.0);
        ui.fill([bx - 2.0, by - 13.0, label_width + 2.0, 17.0], 0xc0101720);
        ui.fill([bx, by, pixels, 1.0], 0xffe3e9ed);
        for xx in [bx, bx + pixels] {
            ui.fill([xx, by - 2.0, 1.0, 3.0], 0xffe3e9ed);
        }
        ui.text(&text, [bx, by - 11.0], 0xd9e1e8, 1.0);
    }
    if p.coordinates {
        coordinates(
            ui,
            [x, y, w, h],
            p.corner,
            marks.dimension,
            [shown.player[0], shown.height, shown.player[1]],
            language,
        );
    }
}

/// The coordinates beside the minimap, as natively: each axis as a dim letter and a bright value;
/// in the Nether a second row gives the overworld position (the game's 8:1 rule). Under the map
/// in the top corners, above it in the bottom ones.
fn coordinates(
    ui: &mut Ui<'_>,
    map: [f32; 4],
    corner: u8,
    dimension: &str,
    player: [f64; 3],
    language: crate::language::Language,
) {
    let block = |v: f64| (v.floor() as i64).to_string();
    let mut rows: Vec<(&str, u32, Vec<(&str, String)>)> = Vec::new();
    if dimension == "minecraft:the_nether" {
        rows.push((
            language.text("Незер", "Nether"),
            0xe39ca8,
            vec![
                ("X", block(player[0])),
                ("Y", block(player[1])),
                ("Z", block(player[2])),
            ],
        ));
        rows.push((
            language.text("Мир", "Overworld"),
            0x9ce3ba,
            vec![("X", block(player[0] * 8.0)), ("Z", block(player[2] * 8.0))],
        ));
    } else {
        rows.push((
            "",
            0,
            vec![
                ("X", block(player[0])),
                ("Y", block(player[1])),
                ("Z", block(player[2])),
            ],
        ));
    }
    let tag_w = rows
        .iter()
        .map(|(tag, _, _)| {
            if tag.is_empty() {
                0.0
            } else {
                ui.width(tag) + 8.0
            }
        })
        .fold(0.0, f32::max);
    let row_w = |ui: &Ui<'_>, axes: &[(&str, String)]| {
        axes.iter()
            .map(|(label, value)| ui.width(label) + 3.0 + ui.width(value) + 9.0)
            .sum::<f32>()
    };
    let inner = rows
        .iter()
        .map(|(_, _, axes)| tag_w + row_w(ui, axes))
        .fold(0.0, f32::max);
    let screen = ui.canvas.size();
    let height = if rows.len() > 1 { 30.0 } else { 16.0 };
    let [x, y, width, height] = coordinate_rect(screen, map, corner, inner + 14.0, height);
    ui.rounded([x, y, width, height], 4.0, 0xe0182230);
    let accent = ui.prefs.accent.color();
    ui.fill([x + 5.0, y + 4.0, 2.0, height - 8.0], 0xff000000 | accent);
    ui.canvas
        .push_clip([x + 9.0, y, x + width - 3.0, y + height]);
    for (i, (tag, tag_color, axes)) in rows.iter().enumerate() {
        let ty = y + 4.0 + i as f32 * 13.0;
        let mut tx = x + 10.0;
        if !tag.is_empty() {
            ui.text(tag, [tx, ty], *tag_color, 1.0);
        }
        tx += tag_w;
        for (label, value) in axes {
            ui.text(label, [tx, ty], 0x8fa9bb, 1.0);
            tx += ui.width(label) + 3.0;
            ui.text(value, [tx, ty], 0xf0f4f8, 1.0);
            tx += ui.width(value) + 9.0;
        }
    }
    ui.canvas.pop();
}

fn coordinate_rect(
    screen: [f32; 2],
    map: [f32; 4],
    corner: u8,
    width: f32,
    height: f32,
) -> [f32; 4] {
    let width = width.min((screen[0] - 12.0).max(1.0));
    let height = height.min((screen[1] - 8.0).max(1.0));
    let x = if corner % 2 == 0 {
        map[0]
    } else {
        map[0] + map[2] - width
    };
    let y = if corner < 2 {
        map[1] + map[3] + 3.0
    } else {
        map[1] - height - 3.0
    };
    [
        x.clamp(0.0, (screen[0] - width).max(0.0)),
        y.clamp(0.0, (screen[1] - height).max(0.0)),
        width,
        height,
    ]
}

/// Waypoint icons and friends' faces, as the native minimap draws them; a friend under the
/// cursor gets its name and distance.
fn paint_marks(
    ui: &mut Ui<'_>,
    rect: [f32; 4],
    view: model::View,
    player: [f64; 2],
    language: crate::language::Language,
    marks: &Marks<'_>,
) {
    let xy = |world: [f64; 2]| {
        let point = view.pixel_aspect(world, SIZE as f32, 1.0);
        [
            rect[0] + point[0] / SIZE as f32 * rect[2],
            rect[1] + point[1] / SIZE as f32 * rect[3],
        ]
    };
    let inside = |at: [f32; 2]| crate::ui_style::contains(rect, at);
    for mark in marks.marks {
        let at = xy(mark.position);
        if !inside(at) {
            continue;
        }
        if let Some(uuid) = mark.player {
            let size = 8.0;
            let color = if mark.friend {
                marks.friend_color
            } else {
                0xe9c66b
            };
            ui.fill(
                [
                    at[0] - size * 0.5 - 1.0,
                    at[1] - size * 0.5 - 1.0,
                    size + 2.0,
                    size + 2.0,
                ],
                0xff000000 | color,
            );
            ui.canvas.face(
                uuid,
                [at[0] - size * 0.5, at[1] - size * 0.5],
                size,
                true,
                0xffffffff,
            );
            let mouse = marks.mouse;
            if mark.friend
                && (mouse[0] - at[0]).abs() <= size * 0.6
                && (mouse[1] - at[1]).abs() <= size * 0.6
            {
                let distance = (mark.position[0] - player[0]).hypot(mark.position[1] - player[1]);
                let text = format!("{} · {distance:.0} {}", mark.label, language.text("м", "m"));
                let width = (ui.width(&text) + 8.0).min(rect[2] - 4.0);
                let x = (at[0] - width / 2.0).clamp(
                    rect[0] + 2.0,
                    (rect[0] + rect[2] - width - 2.0).max(rect[0] + 2.0),
                );
                let y = (at[1] + size / 2.0 + 3.0).min(rect[1] + rect[3] - 12.0);
                ui.fill([x, y, width, 11.0], 0xee101b28);
                let text = ui.clip(&text, width - 4.0);
                ui.text(&text, [x + 4.0, y + 2.0], 0xbce8d7, 1.0);
            }
        } else {
            let kind = if mark.friend {
                crate::waypoints::MarkerKind::Pin
            } else {
                crate::hud_markers::waypoint_kind(marks.dimension, mark.position)
            };
            ui.icon(
                crate::public_hud::icon(kind),
                [at[0] - 5.0, at[1] - 5.0, 10.0, 10.0],
                mark.color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn map_preferences_save_checks_the_previous_value_and_preserves_bad_files() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("draim-map-prefs-{}-{nonce}", std::process::id()));
        let path = dir.join("claim_map");
        let before = model::Preferences::default();
        let saved = model::Preferences { coordinates: !before.coordinates, ..before };
        let stale_write = model::Preferences { grid: !before.grid, ..before };
        assert_eq!(persist_preferences(&path, before, saved), Ok(()));
        assert_eq!(read_preferences(&path).unwrap(), saved);
        assert_eq!(persist_preferences(&path, before, stale_write), Err(PreferencesError::Changed));
        assert_eq!(read_preferences(&path).unwrap(), saved);

        for bad in ["{broken".to_owned(), "{\"schema\":2}".to_owned(), "x".repeat(4097)] {
            fs::write(&path, &bad).unwrap();
            assert_eq!(persist_preferences(&path, saved, stale_write), Err(PreferencesError::Unreadable));
            assert_eq!(fs::read_to_string(&path).unwrap(), bad);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    use super::*;
    use crate::gui_canvas::{Measure, Op};

    struct Fixed;
    impl Measure for Fixed {
        fn width(&self, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
    }

    #[test]
    fn terrain_cannot_cross_accounts_servers_worlds_or_dimensions() {
        let current = Owner {
            account: 1,
            epoch: 2,
            server: Some("play.example".into()),
        };
        let scope = (
            current.clone(),
            "minecraft:overworld".into(),
            Layer::Surface,
        );
        assert!(same_scope(Some(&scope), &current, "minecraft:overworld"));
        assert!(!same_scope(None, &current, "minecraft:overworld"));
        assert!(!same_scope(Some(&scope), &current, "minecraft:the_nether"));
        for other in [
            Owner {
                account: 3,
                ..current.clone()
            },
            Owner {
                epoch: 4,
                ..current.clone()
            },
            Owner {
                server: Some("other.example".into()),
                ..current.clone()
            },
        ] {
            assert!(!same_scope(Some(&scope), &other, "minecraft:overworld"));
        }
        let local = Owner {
            server: None,
            ..current
        };
        let local_scope = (local.clone(), "minecraft:overworld".into(), Layer::Surface);
        let another_save = Owner {
            epoch: 5,
            ..local.clone()
        };
        assert!(same_scope(
            Some(&local_scope),
            &local,
            "minecraft:overworld"
        ));
        assert!(!same_scope(
            Some(&local_scope),
            &another_save,
            "minecraft:overworld"
        ));
    }

    #[test]
    fn long_coordinates_stay_clipped_inside_a_compact_gui() {
        for corner in 0..4 {
            let screen = [240.0, 200.0];
            let map = rect(
                screen,
                &model::Preferences {
                    corner,
                    size: 192,
                    ..model::Preferences::default()
                },
            );
            let mut canvas = Canvas::new(screen);
            let mut ui = Ui {
                canvas: &mut canvas,
                measure: &Fixed,
                prefs: crate::ui_style::Preferences::default(),
            };
            coordinates(
                &mut ui,
                map,
                corner,
                "minecraft:the_nether",
                [-29_999_999.0, -64.0, 29_999_999.0],
                crate::language::Language::Russian,
            );
            let ops = canvas.finish();
            let (clip, children) = ops
                .iter()
                .find_map(|op| match op {
                    Op::Scope {
                        scissor: Some(clip),
                        children,
                        ..
                    } => Some((*clip, children)),
                    _ => None,
                })
                .expect("coordinate text must have its own clip");
            assert!(clip[0] >= 0.0 && clip[1] >= 0.0);
            assert!(clip[0] + clip[2] <= screen[0] && clip[1] + clip[3] <= screen[1]);
            assert!(children.iter().any(|op| matches!(op, Op::Text { .. })));
        }
    }

    #[test]
    fn the_map_sits_in_its_corner_clear_of_the_hotbar() {
        let p = model::Preferences {
            corner: 3,
            size: 112,
            ..model::Preferences::default()
        };
        assert_eq!(rect([480.0, 270.0], &p), [364.0, 132.0, 112.0, 112.0]);
        let p = model::Preferences { corner: 0, ..p };
        assert_eq!(rect([480.0, 270.0], &p), [4.0, 4.0, 112.0, 112.0]);
    }

    #[test]
    fn the_image_is_drawn_first_with_the_arrow_inside_and_the_frame_over_it() {
        let p = model::Preferences::default();
        let shown = Shown {
            view: model::View {
                center: [0.0, 0.0],
                blocks_per_pixel: 1.0,
            },
            shading: true,
            player: [0.0, 0.0],
            height: 64.0,
            yaw: 0.0,
        };
        let mut canvas = Canvas::new([480.0, 270.0]);
        let mut ui = Ui {
            canvas: &mut canvas,
            measure: &Fixed,
            prefs: crate::ui_style::Preferences::default(),
        };
        let waypoint = model::Mark {
            player: None,
            friend: false,
            skin: String::new(),
            dimension: "minecraft:overworld".into(),
            position: [10.0, 10.0],
            label: "Base".into(),
            color: 0xffcc55,
        };
        let outside = model::Mark {
            position: [5000.0, 0.0],
            ..waypoint.clone()
        };
        let all = [waypoint, outside];
        let marks = Marks {
            dots: &[],
            marks: &all,
            friend_color: 0x55bbff,
            dimension: "minecraft:overworld",
            mouse: [0.0, 0.0],
        };
        paint(
            &mut ui,
            &p,
            shown,
            Some(9),
            crate::language::Language::English,
            &marks,
        );
        let ops = canvas.finish();
        assert!(matches!(&ops[0], Op::Texture { id, .. } if id == TEXTURE));
        let Op::Scope {
            scissor: Some(clip),
            children,
            ..
        } = &ops[1]
        else {
            panic!("{ops:?}");
        };
        let [x, y, w, h] = rect([480.0, 270.0], &p);
        assert_eq!(*clip, [x + 1.0, y + 1.0, w - 2.0, h - 2.0]);
        assert!(
            children
                .iter()
                .any(|op| matches!(op, Op::Face { uuid: 9, .. }))
        );
    }

    #[test]
    fn only_zero_sky_light_marks_a_non_nether_ceiling() {
        assert!(covered_by_sky(Some((0, 15))));
        assert!(!covered_by_sky(Some((1, 0))));
        assert!(!covered_by_sky(None));
    }
}
