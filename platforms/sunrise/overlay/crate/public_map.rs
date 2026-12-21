//! Bounded public full-screen explored-map viewer on the Sunrise public path.
//!
//! The viewer is opened by the existing `map` key mapping (M) as a mod screen and draws through
//! `screen_render_post` with the public GuiCanvas recording (`public_chat_view::draw_on_screen`)
//! and a dynamic texture. Terrain is the player's explored terrain: tiles scanned from public
//! chunk snapshots by the live minimap are persisted through the shared `map_history` store and
//! composed off the game thread by the shared `map_worker` worker at the native
//! `claim_borders/maps` root and DHMAP02 format. The viewer can open the shared waypoint editor;
//! it does not generate seed terrain, change the map format.
use crate::{
    claim_map as model, client_state, language::Language, map_history as history, map_worker,
    public_chat, public_chat_view, public_claim_borders, public_claim_observations,
    public_minimap_scan::Layer, public_waypoint_editor,
    ui_canvas::Ui, ui_style as style, waypoints::Waypoint,
};
use mod_api::{ClientHost, DrawContext, Identifier, ScreenView};
use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

const ID: &str = "draimhorizon";
const TEXTURE: &str = "draimhorizon:mapview";
const VIEW_SIZE: usize = 512;
const BPP_MIN: f64 = 0.25;
const BPP_MAX: f64 = 64.0;
const CENTER_LIMIT: f64 = 29_999_984.0;
const UPLOAD_RETRY_MIN_MS: u64 = 500;
const UPLOAD_RETRY_MAX_MS: u64 = 10_000;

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

fn session_scope() -> String {
    client_state::state(|c| c.scope.clone())
}

struct Live {
    position: [f64; 3],
    dimension: String,
    yaw: f32,
    head: i32,
}

fn live(host: &dyn ClientHost) -> Option<Live> {
    let player = host.local_player()?;
    let entity = player.entity();
    let position = entity.position(host)?;
    let dimension = player.dimension(host)?.to_string();
    let yaw = host.camera().map_or(0.0, |camera| camera.yaw);
    Some(Live {
        position,
        dimension,
        yaw,
        head: (position[1] + 1.62).floor() as i32,
    })
}

struct Viewer {
    owner: Owner,
    scope: String,
    live_dimension: String,
    dimension: String,
    prefs: model::Preferences,
    /// Stored terrain context layer (i32::MAX surface or cave band), matching native storage.
    layer_id: i32,
    live_layer_id: i32,
    center: [f64; 2],
    bpp: f64,
    player: [f64; 2],
    yaw: f32,
    dragging: bool,
    map_aspect: f32,
    dimensions: Vec<String>,
    warning: Option<String>,
    /// Exact query/render context accepted for the pixels currently in the dynamic texture.
    /// Draw shows it only while the live desired query is identical (including aspect).
    shown: Option<map_worker::Query>,
    rendered_pins: Option<RenderedPins>,
}

struct MapState {
    owner: Option<Owner>,
    scope: String,
    root: PathBuf,
    worker: Option<map_worker::Handle>,
    worker_root: PathBuf,
    worker_failed: bool,
    /// True only for an allocation confirmed to exist by a successful create/update.
    texture: bool,
    force_refresh: bool,
    refresh_pending: Option<map_worker::Query>,
    upload_failed: bool,
    upload_backoff_ms: u64,
    upload_retry_at: Option<Instant>,
    viewer: Option<Viewer>,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            owner: None,
            scope: String::new(),
            root: PathBuf::new(),
            worker: None,
            worker_root: PathBuf::new(),
            worker_failed: false,
            texture: false,
            force_refresh: false,
            refresh_pending: None,
            upload_failed: false,
            upload_backoff_ms: 0,
            upload_retry_at: None,
            viewer: None,
        }
    }
}

static STATE: Mutex<Option<MapState>> = Mutex::new(None);

fn state<T>(f: impl FnOnce(&mut MapState) -> T) -> T {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(MapState::default))
}

fn texture_id() -> Option<Identifier> {
    Identifier::parse(TEXTURE).ok()
}

/// Drops the map dynamic texture allocation when one was recorded as owned.
fn drop_texture(host: &mut dyn ClientHost) {
    let owned = state(|s| {
        let owned = s.texture;
        s.texture = false;
        owned
    });
    if owned && let Some(id) = texture_id() {
        let _ = host.release_dynamic_texture(&id);
    }
}

fn reset_all(host: &mut dyn ClientHost) {
    drop_texture(host);
    let worker = state(|s| {
        let worker = s.worker.take();
        s.owner = None;
        s.scope.clear();
        s.root.clear();
        s.worker_root.clear();
        s.worker_failed = false;
        s.force_refresh = false;
        s.refresh_pending = None;
        s.upload_failed = false;
        s.upload_backoff_ms = 0;
        s.upload_retry_at = None;
        s.viewer = None;
        worker
    });
    drop(worker);
}

/// Clears the session-bound viewer but keeps the background explored-terrain worker (its store
/// is keyed by full scope contexts and continues flushing existing terrain).
fn reset_session(host: &mut dyn ClientHost) {
    drop_texture(host);
    state(|s| {
        s.owner = None;
        s.scope.clear();
        s.force_refresh = false;
        s.refresh_pending = None;
        s.upload_failed = false;
        s.upload_backoff_ms = 0;
        s.upload_retry_at = None;
        s.viewer = None;
    });
}

fn clear_viewer(host: &mut dyn ClientHost) {
    drop_texture(host);
    state(|s| {
        s.force_refresh = false;
        s.refresh_pending = None;
        s.upload_failed = false;
        s.upload_backoff_ms = 0;
        s.upload_retry_at = None;
        s.viewer = None;
    });
}

fn close_viewer(host: &mut dyn ClientHost) {
    clear_viewer(host);
    if host.mod_screen() == Some(ID) {
        host.mod_screen_close(ID);
    }
}

fn ensure_worker(host: &dyn ClientHost) {
    let root = host.config_dir().join("claim_borders").join("maps");
    let replace = state(|s| {
        if s.worker_failed {
            return None;
        }
        if s.worker.is_some() && s.worker_root == root {
            return None;
        }
        let old = s.worker.take();
        s.worker_root = root.clone();
        Some(old)
    });
    let Some(old) = replace else {
        return;
    };
    drop(old);
    match map_worker::Handle::spawn(root, crate::public_minimap::palette(host)) {
        Ok(handle) => {
            let mut extra = None;
            state(|s| {
                if s.worker.is_none() && !s.worker_failed {
                    s.worker = Some(handle);
                } else {
                    extra = Some(handle);
                }
            });
            drop(extra);
        }
        Err(_) => state(|s| s.worker_failed = true),
    }
}

/// Feeds newly scanned live-minimap tiles into the explored terrain store. Only canonical
/// surface contexts are persisted from this bounded slice; cave-band tiles keep their native
/// stored format and remaining limitations are reported to the integrator.
pub(crate) fn feed(
    host: &dyn ClientHost,
    dimension: &str,
    layer: Layer,
    prefs: &model::Preferences,
    tiles: &[((i32, i32), history::Tile)],
) {
    if !host.on(ID) || tiles.is_empty() || !prefs.remember {
        return;
    }
    let Some(current) = owner(host) else {
        return;
    };
    let scope = session_scope();
    let Some(context) = feed_context(&scope, dimension, layer, prefs) else {
        return;
    };
    let bound = state(|s| s.owner.as_ref() == Some(&current) && s.scope == scope);
    if !bound {
        return;
    }
    ensure_worker(host);
    state(|s| {
        if let Some(worker) = &s.worker {
            for (chunk, tile) in tiles {
                if !worker.tile(&context, *chunk, tile.clone()) {
                    break;
                }
            }
        }
    });
}

fn map_rect(size: [f32; 2]) -> [f32; 4] {
    let x = 16.0;
    let y = 46.0;
    let w = (size[0] - 32.0).max(80.0);
    let h = (size[1] - 46.0 - 42.0).max(80.0);
    [x, y, w, h]
}

fn clip_map(ui: &mut Ui<'_>, [x, y, width, height]: [f32; 4]) {
    ui.canvas.push_clip([x, y, x + width, y + height]);
}

fn close_rect(size: [f32; 2]) -> [f32; 4] {
    [size[0] - 92.0, 12.0, 76.0, 22.0]
}

fn active(host: &dyn ClientHost, screen: &ScreenView<'_>) -> bool {
    if !host.on(ID) || screen.mod_screen != Some(ID) {
        return false;
    }
    let Some(current) = owner(host) else {
        return false;
    };
    let scope = session_scope();
    state(|s| {
        s.viewer
            .as_ref()
            .is_some_and(|v| viewer_matches(v, &current, &scope))
    })
}

fn layer_context_id(prefs: &model::Preferences, head: i32) -> i32 {
    prefs
        .layer
        .scan_ceiling(head)
        .map_or(i32::MAX, |y| y.div_euclid(16))
}

fn viewer_matches(viewer: &Viewer, current: &Owner, scope: &str) -> bool {
    viewer.owner == *current && viewer.scope == scope
}

fn desired_query(v: &Viewer, aspect: f32) -> map_worker::Query {
    map_worker::Query {
        context: history::Context {
            scope: format!("{}#atlas{}", v.scope, v.prefs.profile),
            dimension: v.dimension.clone(),
            layer: v.layer_id,
            persistent: v.prefs.remember,
        },
        render: history::Render {
            center: v.center,
            bpp: v.bpp,
            aspect: f64::from(aspect.clamp(0.1, 32.0)),
            size: VIEW_SIZE,
            shading: v.prefs.shading,
        },
        full: false,
        browse_saved_layer: false,
        refresh: false,
    }
}

/// The texture may be drawn only when its accepted query is exactly the current desired query
/// (including center, zoom, aspect, shading, dimension and height layer).
fn accepted_matches(viewer: &Viewer, texture_allocated: bool, desired: &map_worker::Query) -> bool {
    texture_allocated
        && viewer
            .shown
            .as_ref()
            .is_some_and(|accepted| accepted == desired)
}

/// Maps one dynamic-texture result to `(allocation exists, upload succeeded)`. A failed create
/// never claims an allocation; Unknown/Unavailable/NotOwned return to create; NameTaken means an
/// allocation exists to update; other failures keep a previously existing allocation.
fn upload_outcome(
    existed: bool,
    result: &Result<(), mod_api::DynamicTextureError>,
) -> (bool, bool) {
    let uploaded_ok = result.is_ok();
    let allocation_kept = match result {
        Ok(()) => true,
        Err(mod_api::DynamicTextureError::Unknown)
        | Err(mod_api::DynamicTextureError::Unavailable)
        | Err(mod_api::DynamicTextureError::NotOwned) => false,
        Err(mod_api::DynamicTextureError::NameTaken) => true,
        Err(_) => existed,
    };
    (allocation_kept, uploaded_ok)
}

/// The stored context for one scanned tile batch: same native atlas scope/path/dimension/layer
/// formula; this bounded slice persists canonical surface scans only and honors Remember.
fn feed_context(
    scope: &str,
    dimension: &str,
    layer: Layer,
    prefs: &model::Preferences,
) -> Option<history::Context> {
    if scope.is_empty() || !prefs.remember {
        return None;
    }
    let Layer::Surface = layer else {
        return None;
    };
    Some(history::Context {
        scope: format!("{}#atlas{}", scope, prefs.profile),
        dimension: dimension.to_owned(),
        layer: i32::MAX,
        persistent: true,
    })
}

fn clamp_center(center: &mut [f64; 2]) {
    for axis in center {
        *axis = axis.clamp(-CENTER_LIMIT, CENTER_LIMIT);
    }
}

/// Once a client tick: bind the live session, handle the map key and screen, query the worker
/// and upload a fresh image when it matches the current exact request.
pub fn tick(host: &mut dyn ClientHost) {
    if !host.on(ID) {
        reset_all(host);
        return;
    }
    let Some(current_owner) = owner(&*host) else {
        reset_session(host);
        return;
    };
    let scope = session_scope();
    if scope.is_empty() {
        reset_session(host);
        return;
    }
    let root = host.config_dir().join("claim_borders").join("maps");
    let root_changed = state(|s| s.root != root && !s.root.as_os_str().is_empty());
    let changed = state(|s| {
        s.owner.is_some()
            && (s.owner.as_ref() != Some(&current_owner) || s.scope != scope || s.root != root)
    });
    if changed {
        let had_viewer = state(|s| s.viewer.is_some());
        reset_session(host);
        if root_changed {
            let old = state(|s| {
                s.root.clear();
                s.worker_root.clear();
                s.worker.take()
            });
            drop(old);
        }
        if had_viewer && host.mod_screen() == Some(ID) {
            host.mod_screen_close(ID);
        }
    }
    state(|s| {
        if s.owner.is_none() {
            s.owner = Some(current_owner.clone());
            s.scope = scope.clone();
            s.root = root.clone();
        }
    });
    let screen_open = host.mod_screen() == Some(ID);
    if !screen_open && state(|s| s.viewer.is_some()) {
        state(|s| s.viewer = None);
    }
    if !screen_open && state(|s| s.texture) {
        drop_texture(host);
    }
    if !screen_open {
        let clicked = host
            .mod_key_mapping(ID, "map")
            .ok()
            .and_then(|key| key.consume_click(host).ok())
            .unwrap_or(false);
        if clicked && host.playing() && host.observed_screen_id().is_none() {
            let prefs = crate::public_minimap::preferences(&*host);
            if let Some(live) = live(&*host) {
                let layer_id = layer_context_id(&prefs, live.head);
                if host.mod_screen_open(ID) {
                    state(|s| {
                        // Reopening can hit the worker cache after the GUI texture was released.
                        s.force_refresh = true;
                        s.refresh_pending = None;
                        s.upload_failed = false;
                        s.upload_backoff_ms = 0;
                        s.upload_retry_at = None;
                        s.viewer = Some(Viewer {
                            owner: current_owner.clone(),
                            scope: scope.clone(),
                            live_dimension: live.dimension.clone(),
                            dimension: live.dimension.clone(),
                            prefs,
                            layer_id,
                            live_layer_id: layer_id,
                            center: [live.position[0], live.position[2]],
                            bpp: f64::from(prefs.zoom).clamp(BPP_MIN, BPP_MAX),
                            player: [live.position[0], live.position[2]],
                            yaw: live.yaw,
                            dragging: false,
                            map_aspect: 1.0,
                            dimensions: Vec::new(),
                            warning: None,
                            shown: None,
                            rendered_pins: None,
                        });
                    });
                }
            }
        }
    }
    let Some(live) = live(&*host) else {
        if state(|s| s.viewer.is_some()) {
            close_viewer(host);
        }
        return;
    };
    if state(|s| s.viewer.is_none()) {
        return;
    }
    let mut close = false;
    let mut query: Option<map_worker::Query> = None;
    state(|s| {
        let Some(v) = s.viewer.as_mut() else {
            return;
        };
        if !viewer_matches(v, &current_owner, &scope) {
            close = true;
            return;
        }
        if v.live_dimension != live.dimension {
            close = true;
            return;
        }
        v.player = [live.position[0], live.position[2]];
        v.yaw = live.yaw;
        let live_layer = layer_context_id(&v.prefs, live.head);
        if live_layer != v.live_layer_id {
            v.live_layer_id = live_layer;
            if v.dimension == v.live_dimension {
                v.layer_id = live_layer;
            }
        }
        let layer_id = if v.dimension == v.live_dimension {
            v.live_layer_id
        } else {
            i32::MAX
        };
        if layer_id != v.layer_id {
            v.layer_id = layer_id;
        }
        query = Some(desired_query(v, v.map_aspect));
    });
    if close {
        close_viewer(host);
        return;
    }
    let Some(query) = query else {
        return;
    };
    ensure_worker(&*host);
    let has_worker = state(|s| s.worker.is_some());
    if !has_worker {
        state(|s| {
            if let Some(v) = s.viewer.as_mut() {
                v.warning = Some(
                    public_chat::state(|c| c.settings.language)
                        .text(
                            "Карта недоступна: фоновый обработчик не запущен.",
                            "Map unavailable: background worker not running.",
                        )
                        .into(),
                );
            }
        });
        return;
    }
    state(|s| {
        if let Some(pending) = s.refresh_pending.clone() {
            if pending != query {
                s.refresh_pending = None;
            } else {
                return;
            }
        }
        let now = Instant::now();
        if s.upload_retry_at.is_some_and(|at| now < at) {
            return;
        }
        if let Some(worker) = &s.worker {
            let mut request = query.clone();
            if s.force_refresh {
                request.refresh = true;
                s.refresh_pending = Some(query.clone());
            }
            worker.query(request);
        }
    });
    let image = state(|s| s.worker.as_ref().and_then(|w| w.take()));
    let Some(image) = image else {
        return;
    };
    // Only the exact live expected request (including aspect/render) may replace the texture.
    if image.query != query {
        return;
    }
    let still_same = state(|s| {
        s.viewer.as_ref().is_some_and(|v| {
            viewer_matches(v, &current_owner, &scope)
                && v.dimension == query.context.dimension
                && v.layer_id == query.context.layer
        })
    });
    if !still_same {
        return;
    }
    let Some(id) = texture_id() else {
        return;
    };
    let existed = state(|s| s.texture);
    let uploaded = if existed {
        host.update_dynamic_texture(&id, VIEW_SIZE as u32, VIEW_SIZE as u32, &image.pixels)
    } else {
        host.create_dynamic_texture(&id, VIEW_SIZE as u32, VIEW_SIZE as u32, 1, &image.pixels)
    };
    let (allocation_kept, uploaded_ok) = upload_outcome(existed, &uploaded);
    // Record a successful allocation before the owner/screen recheck so a later reset releases
    // it rather than leaking it.
    if uploaded_ok {
        state(|s| s.texture = true);
    }
    let still_live = owner(&*host).as_ref() == Some(&current_owner)
        && session_scope() == scope
        && host.mod_screen() == Some(ID);
    if !still_live {
        reset_session(host);
        return;
    }
    let now = Instant::now();
    state(|s| {
        s.texture = allocation_kept;
        if s.refresh_pending.as_ref() == Some(&query) {
            s.refresh_pending = None;
        }
        if uploaded_ok {
            s.force_refresh = false;
            s.upload_failed = false;
            s.upload_backoff_ms = 0;
            s.upload_retry_at = None;
        } else {
            s.force_refresh = true;
            s.upload_failed = true;
            s.upload_backoff_ms = if s.upload_backoff_ms == 0 {
                UPLOAD_RETRY_MIN_MS
            } else {
                (s.upload_backoff_ms * 2).min(UPLOAD_RETRY_MAX_MS)
            };
            s.upload_retry_at = Some(now + Duration::from_millis(s.upload_backoff_ms));
        }
        if let Some(v) = s.viewer.as_mut() {
            if uploaded_ok {
                v.shown = Some(query.clone());
                v.dimensions = image.dimensions;
                v.warning = image.warning;
            } else {
                v.shown = None;
            }
        }
    });
}

/// `screen_render_post`: the manual explored-map panel, image, player marker and controls.
pub fn draw(host: &dyn ClientHost, screen: &ScreenView<'_>, draw: &mut dyn DrawContext) -> bool {
    if !active(host, screen) {
        return false;
    }
    let size = [screen.rect[2], screen.rect[3]];
    let rect = map_rect(size);
    let aspect = if rect[3] > 0.0 {
        (rect[2] / rect[3]).clamp(0.1, 32.0) as f32
    } else {
        1.0
    };
    let language = public_chat::state(|s| s.settings.language);
    let death = host.local_player().and_then(|player| player.last_death_location(host));
    let snapshot = state(|s| {
        let tex = s.texture;
        let failed = s.worker_failed;
        let upload_failed = s.upload_failed;
        s.viewer.as_mut().map(|v| {
            v.map_aspect = aspect;
            let desired = desired_query(v, aspect);
            let shown = accepted_matches(v, tex, &desired);
            v.rendered_pins = None;
            Snapshot {
                pin_view: pin_view(v, rect),
                scope: v.scope.clone(),
                dimension: v.dimension.clone(),
                live_dimension: v.live_dimension.clone(),
                layer_id: v.layer_id,
                center: v.center,
                bpp: v.bpp,
                aspect: f64::from(aspect),
                player: v.player,
                yaw: v.yaw,
                warning: v.warning.clone(),
                shown,
                worker_failed: failed,
                upload_failed,
                last_death: death.as_ref().and_then(|death| last_death_point(death, &v.dimension)),
                label_death: v.prefs.labels,
                dots: Vec::new(),
                claim_prefs: v.prefs,
            }
        })
    });
    let Some(mut snapshot) = snapshot else {
        return false;
    };
    if snapshot.shown && snapshot.dimension == snapshot.live_dimension {
        snapshot.dots = crate::public_minimap::nearby(host, &snapshot.dimension, snapshot.claim_prefs);
    }
    let pins = if snapshot.shown {
        visible_pins(&snapshot.scope, &snapshot.pin_view, snapshot.aspect)
    } else {
        Vec::new()
    };
    let observed_claims = observed_claim_overlay(host, &snapshot);
    let editor_owner = (!pins.is_empty() && size[0] >= 240.0 && size[1] >= 200.0)
        .then(|| public_waypoint_editor::owner(host))
        .flatten()
        .filter(|owner| owner.scope == snapshot.scope);
    let mut painted = false;
    public_chat_view::draw_on_screen(host, draw, |_, ui| {
        let edit_hint = editor_owner.is_some() && unique_pin(&pins, rect, screen.mouse).is_some();
        paint(ui, size, &snapshot, (&pins, edit_hint), &observed_claims, language, screen.mouse);
        painted = true;
    });
    if painted && let Some(owner) = editor_owner
    {
        state(|s| {
            if let Some(v) = s.viewer.as_mut()
                && v.scope == snapshot.scope
                && pin_view(v, rect) == snapshot.pin_view
            {
                v.rendered_pins = Some(RenderedPins {
                    view: snapshot.pin_view,
                    owner,
                    pins,
                });
            }
        });
    }
    true
}

struct Snapshot {
    pin_view: PinView,
    scope: String,
    dimension: String,
    live_dimension: String,
    layer_id: i32,
    center: [f64; 2],
    bpp: f64,
    aspect: f64,
    player: [f64; 2],
    yaw: f32,
    warning: Option<String>,
    shown: bool,
    worker_failed: bool,
    upload_failed: bool,
    last_death: Option<[f64; 2]>,
    label_death: bool,
    dots: Vec<crate::public_minimap::Dot>,
    claim_prefs: model::Preferences,
}

fn observed_claim_overlay(host: &dyn ClientHost, snapshot: &Snapshot) -> Vec<model::OverlayRect> {
    if !snapshot.shown || !snapshot.claim_prefs.friends || snapshot.dimension != snapshot.live_dimension {
        return Vec::new();
    }
    let Some(scope) = public_claim_observations::session(host) else {
        return Vec::new();
    };
    let confirmed = public_claim_borders::known_claim_chunks(&snapshot.dimension);
    let half_height = 64.0 * snapshot.bpp;
    let cells = public_claim_observations::for_render(
        &scope,
        &snapshot.dimension,
        snapshot.center,
        [half_height * snapshot.aspect, half_height],
        &confirmed,
    );
    let prefs = model::Preferences { grid: false, ..snapshot.claim_prefs };
    model::overlay_rects(
        model::View {
            center: snapshot.center,
            blocks_per_pixel: snapshot.bpp as f32,
        },
        &snapshot.dimension,
        &model::Snapshot { cells, ..model::Snapshot::default() },
        prefs,
        snapshot.pin_view.rect,
    )
}

fn last_death_point(death: &mod_api::GlobalPos, dimension: &str) -> Option<[f64; 2]> {
    if death.dimension().to_string() != dimension {
        return None;
    }
    let position = death.pos();
    Some([f64::from(position.x) + 0.5, f64::from(position.z) + 0.5])
}

fn center_on_last_death(
    viewer: &mut Viewer,
    current: &Owner,
    scope: &str,
    live_dimension: &str,
    death: Option<&mod_api::GlobalPos>,
) {
    if viewer.dragging
        || !viewer_matches(viewer, current, scope)
        || viewer.live_dimension != live_dimension
    {
        return;
    }
    if let Some(mut point) = death.and_then(|death| last_death_point(death, &viewer.dimension)) {
        clamp_center(&mut point);
        viewer.center = point;
    }
}

fn paint_last_death(ui: &mut Ui<'_>, rect: [f32; 4], view: &Snapshot, language: Language) {
    let Some(at) = view.last_death.and_then(|point|
        project(rect, view.center, view.bpp, view.aspect, point))
    else {
        return;
    };
    let [x, y] = at;
    clip_map(ui, rect);
    ui.fill([x - 6.0, y - 6.0, 12.0, 12.0], 0xef351b27);
    ui.icon(style::Icon::Close, [x - 5.0, y - 5.0, 10.0, 10.0], 0xff879b);
    if view.label_death {
        let label = ui.clip(language.text("Последняя смерть", "Last death"), rect[2] - 12.0);
        let width = ui.width(&label) + 8.0;
        let left = (x + 8.0).min(rect[0] + rect[2] - width).max(rect[0]);
        let top = (y + 8.0).min(rect[1] + rect[3] - 15.0).max(rect[1]);
        ui.fill([left, top, width, 15.0], 0xef351b27);
        ui.text(&label, [left + 4.0, top + 3.0], 0xff879b, 1.0);
    }
    let _ = ui.canvas.pop();
}

fn dimension_label(dimension: &str) -> &str {
    dimension.strip_prefix("minecraft:").unwrap_or(dimension)
}

fn project(rect: [f32; 4], center: [f64; 2], bpp: f64, aspect: f64, point: [f64; 2]) -> Option<[f32; 2]> {
    let span = 128.0 * bpp;
    let u = 0.5 + (point[0] - center[0]) / (span * aspect);
    let v = 0.5 + (point[1] - center[1]) / span;
    ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v))
        .then_some([rect[0] + rect[2] * u as f32, rect[1] + rect[3] * v as f32])
}

#[derive(PartialEq)]
struct PinView {
    rect: [f32; 4],
    center: [f64; 2],
    bpp: f64,
    dimension: String,
    layer_id: i32,
}

struct MapPin {
    at: [f32; 2],
    waypoint: Waypoint,
}

struct RenderedPins {
    view: PinView,
    owner: public_waypoint_editor::Owner,
    pins: Vec<MapPin>,
}

fn pin_view(viewer: &Viewer, rect: [f32; 4]) -> PinView {
    PinView {
        rect,
        center: viewer.center,
        bpp: viewer.bpp,
        dimension: viewer.dimension.clone(),
        layer_id: viewer.layer_id,
    }
}

fn visible_pins(scope: &str, view: &PinView, aspect: f64) -> Vec<MapPin> {
    client_state::state(|c| {
        if c.scope != scope {
            return Vec::new();
        }
        let Some(store) = &c.waypoints else {
            return Vec::new();
        };
        store.all(scope).into_iter()
            .filter(|w| w.dimension == view.dimension)
            .filter_map(|w| {
                let at = project(view.rect, view.center, view.bpp, aspect, [w.position[0], w.position[2]])?;
                Some(MapPin { at, waypoint: w.clone() })
            })
            .take(96)
            .collect()
    })
}

fn pin_hit(at: [f32; 2], mouse: [f32; 2]) -> bool {
    (mouse[0] - at[0]).abs() <= 6.0 && (mouse[1] - at[1]).abs() <= 6.0
}

fn unique_pin(pins: &[MapPin], rect: [f32; 4], mouse: [f32; 2]) -> Option<&Waypoint> {
    if !style::contains(rect, mouse) {
        return None;
    }
    let mut hits = pins.iter().filter(|pin| pin_hit(pin.at, mouse));
    let first = hits.next()?;
    hits.next().is_none().then_some(&first.waypoint)
}

fn pins(ui: &mut Ui<'_>, rect: [f32; 4], visible: &[MapPin], mouse: [f32; 2]) {
    if visible.is_empty() {
        return;
    }
    clip_map(ui, rect);
    let mut hover = None;
    for pin in visible {
        let [x, y] = pin.at;
        let w = &pin.waypoint;
        ui.fill([x - 6.0, y - 6.0, 12.0, 12.0], 0xcc101622);
        ui.icon(crate::public_hud::icon(w.kind), [x - 5.0, y - 5.0, 10.0, 10.0], w.color);
        if style::contains(rect, mouse) && pin_hit(pin.at, mouse) {
            hover = Some((x, y, w.name.as_str()));
        }
    }
    if let Some((x, y, name)) = hover {
        let label = ui.clip(name, rect[2] - 12.0);
        let width = ui.width(&label) + 8.0;
        let left = (x - width * 0.5).min(rect[0] + rect[2] - width).max(rect[0]);
        let top = if y - rect[1] < 24.0 { y + 8.0 } else { y - 24.0 };
        ui.fill([left, top, width, 15.0], 0xef101622);
        ui.text(&label, [left + 4.0, top + 3.0], style::TEXT, 1.0);
    }
    let _ = ui.canvas.pop();
}

fn paint(
    ui: &mut Ui<'_>,
    size: [f32; 2],
    snapshot: &Snapshot,
    markers: (&[MapPin], bool),
    observed_claims: &[model::OverlayRect],
    language: Language,
    mouse: [f32; 2],
) {
    let rect = snapshot.pin_view.rect;
    let (visible_pins, edit_hint) = markers;
    let [w, h] = size;
    ui.fill([0.0, 0.0, w, h], 0xf0141a26);
    let title = language.text("Исследованная карта", "Explored map");
    ui.text(
        &ui.clip(title, (w - 130.0).max(40.0)),
        [16.0, 14.0],
        style::TEXT,
        1.0,
    );
    let close = close_rect(size);
    ui.button(close, language.text("Закрыть", "Close"), false, mouse);
    let dim = dimension_label(&snapshot.dimension);
    let layer = if snapshot.layer_id == i32::MAX {
        language.text("Поверхность", "Surface").to_owned()
    } else {
        format!("{} {}", language.text("Пещеры", "Caves"), snapshot.layer_id)
    };
    let zoom = format!(
        "{:.2} {}",
        snapshot.bpp,
        language.text("бл/тк", "blocks/px")
    );
    let info = format!(
        "{} · {} · {} · x {:.0} z {:.0}",
        dim, layer, zoom, snapshot.center[0], snapshot.center[1]
    );
    ui.text(
        &ui.clip(&info, (w - 32.0).max(40.0)),
        [16.0, 29.0],
        style::MUTED,
        1.0,
    );
    ui.fill(
        [rect[0] - 2.0, rect[1] - 2.0, rect[2] + 4.0, rect[3] + 4.0],
        0xff2c394b,
    );
    if snapshot.shown {
        ui.canvas.texture(
            TEXTURE,
            rect,
            [VIEW_SIZE as i32, VIEW_SIZE as i32],
            0xffffffff,
        );
        for claim in observed_claims {
            ui.fill(claim.rect, claim.color);
        }
        if !snapshot.dots.is_empty() {
            clip_map(ui, rect);
            for dot in &snapshot.dots {
                if let Some(at) = project(rect, snapshot.center, snapshot.bpp, snapshot.aspect, dot.point) {
                    crate::public_minimap::paint_dot(ui, at, dot.hostile);
                }
            }
            let _ = ui.canvas.pop();
        }
        seed_layer(ui, snapshot, language, mouse);
        paint_last_death(ui, rect, snapshot, language);
        pins(ui, rect, visible_pins, mouse);
        if snapshot.dimension == snapshot.live_dimension
            && let Some(at) = project(rect, snapshot.center, snapshot.bpp, snapshot.aspect, snapshot.player)
        {
            clip_map(ui, rect);
            let yaw = snapshot.yaw.to_radians();
            let dir = [-yaw.sin(), yaw.cos()];
            let right = [dir[1], -dir[0]];
            ui.canvas.quad(
                [
                    [at[0] + dir[0] * 14.0, at[1] + dir[1] * 14.0],
                    [at[0] + right[0] * 5.0, at[1] + right[1] * 5.0],
                    [at[0] - right[0] * 5.0, at[1] - right[1] * 5.0],
                    [at[0] + dir[0] * 14.0, at[1] + dir[1] * 14.0],
                ],
                0xfff0cc73,
            );
            ui.rect([at[0] - 4.0, at[1] - 4.0, 8.0, 8.0], 0xffe7f8ff);
            let _ = ui.canvas.pop();
        }
    } else {
        ui.fill(rect, 0xff101622);
        let failed = snapshot.worker_failed || snapshot.upload_failed;
        let message = if snapshot.worker_failed {
            language.text("Обработчик карты недоступен.", "Map worker unavailable.")
        } else if snapshot.upload_failed {
            language.text(
                "Изображение карты недоступно — повторяем попытку…",
                "Map image unavailable — retrying…",
            )
        } else {
            language.text("Загрузка исследованной карты…", "Loading explored map…")
        };
        let clipped = ui.clip(message, (rect[2] - 24.0).max(40.0));
        let width = ui.width(&clipped);
        ui.text(
            &clipped,
            [
                rect[0] + ((rect[2] - width) * 0.5).max(6.0),
                rect[1] + (rect[3] * 0.5),
            ],
            if failed { style::BAD } else { style::MUTED },
            1.0,
        );
    }
    // Compass labels inside the map corners.
    clip_map(ui, rect);
    let [x, y, mw, mh] = rect;
    for (text, at) in [
        ("N", [x + mw * 0.5 - 3.0, y + 3.0]),
        ("S", [x + mw * 0.5 - 3.0, y + mh - 12.0]),
        ("W", [x + 3.0, y + mh * 0.5 - 4.0]),
        ("E", [x + mw - 9.0, y + mh * 0.5 - 4.0]),
    ] {
        ui.rect([at[0] - 1.0, at[1] - 1.0, 8.0, 10.0], 0xd0101720);
        ui.canvas.text(text, at, 0xffdbe6f2, false);
    }
    let _ = ui.canvas.pop();
    if h >= 200.0 && snapshot.last_death.is_some() {
        let death_hint = language.text("L · К месту гибели", "L · Center on last death");
        ui.text(
            &ui.clip(death_hint, (w - 32.0).max(0.0)),
            [16.0, h - 40.0],
            style::MUTED,
            1.0,
        );
    }
    let hint = if edit_hint {
        language.text("ПКМ по метке — редактировать", "Right-click the waypoint to edit")
    } else {
        language.text(
            "Перетаскивание — сдвиг · Колесо — масштаб · C — к игроку · Tab — измерение · Esc — закрыть",
            "Drag to pan · Wheel to zoom · C recenter · Tab stored dimension · Esc close",
        )
    };
    let hint = ui.clip(hint, (w - 32.0).max(40.0));
    ui.text(&hint, [16.0, h - 28.0], style::MUTED, 1.0);
    if let Some(warning) = &snapshot.warning {
        let line = ui.clip(warning, (w - 32.0).max(40.0));
        ui.text(&line, [16.0, h - 16.0], style::BAD, 1.0);
    }
}

fn seed_layer(ui: &mut Ui<'_>, v: &Snapshot, l: Language, mouse: [f32;2]) {
    let c = crate::public_seed::choice(&v.scope);
    if c.seed.is_none() { return }
    let rect = v.pin_view.rect;
    let points = crate::public_seed::points(&c, &v.dimension, v.center, v.bpp, v.aspect);
    clip_map(ui, rect);
    let mut label = format!("{} · {}", l.text("Кандидаты", "Candidates"), crate::public_seed::label(&c, &v.dimension, l));
    if points.is_empty() { label = l.text("Приблизьте карту", "Zoom in").into(); }
    for p in points {
        let Some([x,y]) = project(rect, v.center, v.bpp, v.aspect, p.at) else { continue };
        ui.icon(style::Icon::Pin, [x-5., y-5., 10., 10.], if p.found { 0x6acfa3 } else { 0xffc859 });
        if (x-mouse[0]).abs() <= 5. && (y-mouse[1]).abs() <= 5. {
            label = format!("{} · {} {} · {}", label, p.at[0], p.at[1], p.by);
        }
    }
    let label = ui.clip(&label, rect[2]-16.);
    ui.fill([rect[0]+4.,rect[1]+4.,ui.width(&label)+8.,14.],0xdf101622);
    ui.text(&label,[rect[0]+8.,rect[1]+7.],0xffc859,1.);
    let _ = ui.canvas.pop();
}

fn mark_candidate(rect: [f32;4], mouse: [f32;2]) {
    if !style::contains(rect, mouse) { return }
    let Some((scope, dimension, center, bpp, aspect)) = state(|s| {
        let v = s.viewer.as_ref()?;
        let aspect = f64::from(v.map_aspect);
        if !accepted_matches(v, s.texture, &desired_query(v, v.map_aspect)) { return None }
        Some((v.scope.clone(),v.dimension.clone(),v.center,v.bpp,aspect))
    }) else { return };
    let c = crate::public_seed::choice(&scope);
    let mut hits = crate::public_seed::points(&c,&dimension,center,bpp,aspect).into_iter().filter(|p| {
        project(rect,center,bpp,aspect,p.at).is_some_and(|[x,y]| (x-mouse[0]).abs() <= 5. && (y-mouse[1]).abs() <= 5.)
    });
    if let Some(p) = hits.next() && hits.next().is_none() { crate::public_seed::toggle(&c,p.poi); }
}

fn edit_pin(host: &mut dyn ClientHost, screen: &ScreenView<'_>, rect: [f32; 4]) {
    if screen.rect[2] < 240.0 || screen.rect[3] < 200.0 {
        return;
    }
    let Some(dimension) = host.local_player().and_then(|p| p.dimension(host).map(|d| d.to_string())) else {
        return;
    };
    let candidate = state(|s| {
        let viewer = s.viewer.as_ref()?;
        let frame = viewer.rendered_pins.as_ref()?;
        if viewer.dragging || viewer.live_dimension != dimension
            || frame.view != pin_view(viewer, rect)
            || !accepted_matches(viewer, s.texture, &desired_query(viewer, viewer.map_aspect))
        {
            return None;
        }
        let original = unique_pin(&frame.pins, rect, screen.mouse)?.clone();
        Some((frame.owner.clone(), original))
    });
    if let Some((owner, original)) = candidate
        && crate::public_menu::edit_waypoint_from_map(host, owner, original)
    {
        clear_viewer(host);
    }
}

/// `screen_mouse_button_pressed_pre`: pan, edit a shown waypoint, or close.
pub fn pressed(host: &mut dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    if !active(&*host, screen) {
        return false;
    }
    let size = [screen.rect[2], screen.rect[3]];
    let rect = map_rect(size);
    if button == 2 { mark_candidate(rect, screen.mouse); return true }
    if button == 1 {
        edit_pin(host, screen, rect);
        return true;
    }
    if button != 0 {
        return true;
    }
    if style::contains(close_rect(size), screen.mouse) {
        close_viewer(host);
        return true;
    }
    state(|s| {
        if let Some(v) = s.viewer.as_mut() {
            v.dragging = style::contains(rect, screen.mouse);
        }
    });
    true
}

/// `screen_mouse_button_released_pre`: end a drag but keep the screen open.
pub fn released(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> bool {
    if !active(host, screen) {
        return false;
    }
    if button == 0 {
        state(|s| {
            if let Some(v) = s.viewer.as_mut() {
                v.dragging = false;
            }
        });
    }
    true
}

/// `screen_mouse_dragged_pre`: pan the view by GUI pixels while the left button is held.
pub fn dragged(
    host: &dyn ClientHost,
    screen: &ScreenView<'_>,
    button: i32,
    delta: [f32; 2],
) -> bool {
    if !active(host, screen) {
        return false;
    }
    if button == 0 && delta.iter().all(|d| d.is_finite()) {
        let rect = map_rect([screen.rect[2], screen.rect[3]]);
        state(|s| {
            if let Some(v) = s.viewer.as_mut()
                && v.dragging
            {
                let step = 128.0 * v.bpp / f64::from(rect[3].max(1.0));
                v.center[0] -= f64::from(delta[0]) * step;
                v.center[1] -= f64::from(delta[1]) * step;
                clamp_center(&mut v.center);
            }
        });
    }
    true
}

/// `screen_mouse_scrolled_pre`: wheel zoom, centered on the current map center.
pub fn scrolled(host: &dyn ClientHost, screen: &ScreenView<'_>, amount: f64) -> bool {
    if !active(host, screen) {
        return false;
    }
    if amount.is_finite() && amount != 0.0 {
        let factor = if amount > 0.0 { 1.0 / 1.15 } else { 1.15 };
        state(|s| {
            if let Some(v) = s.viewer.as_mut() {
                v.bpp = (v.bpp * factor).clamp(BPP_MIN, BPP_MAX);
            }
        });
    }
    true
}

/// `screen_key_pressed_pre`: keyboard read-only navigation and close.
pub fn key(host: &mut dyn ClientHost, screen: &ScreenView<'_>, key: &str, modifiers: u32) -> bool {
    if !active(&*host, screen) {
        return false;
    }
    match key {
        "key.keyboard.escape" | "key.keyboard.m" => {
            close_viewer(host);
        }
        "key.keyboard.c" => {
            if let Some(live) = live(&*host) {
                state(|s| {
                    if let Some(v) = s.viewer.as_mut() {
                        v.dimension = live.dimension.clone();
                        v.live_dimension = live.dimension;
                        v.center = [live.position[0], live.position[2]];
                        let layer = layer_context_id(&v.prefs, live.head);
                        v.live_layer_id = layer;
                        v.layer_id = layer;
                    }
                });
            }
        }
        "key.keyboard.l" if modifiers == 0 && host.window_focused() => {
            if let Some(current) = owner(&*host)
                && let Some(player) = host.local_player()
                && let Some(live_dimension) = player.dimension(&*host)
            {
                let scope = session_scope();
                let live_dimension = live_dimension.to_string();
                let death = player.last_death_location(&*host);
                state(|s| {
                    if let Some(viewer) = s.viewer.as_mut() {
                        center_on_last_death(
                            viewer, &current, &scope, &live_dimension, death.as_ref(),
                        );
                    }
                });
            }
        }
        "key.keyboard.left" | "key.keyboard.a" | "key.keyboard.right" | "key.keyboard.d"
        | "key.keyboard.up" | "key.keyboard.w" | "key.keyboard.down" | "key.keyboard.s" => {
            let (dx, dz) = match key {
                "key.keyboard.left" | "key.keyboard.a" => (-1.0, 0.0),
                "key.keyboard.right" | "key.keyboard.d" => (1.0, 0.0),
                "key.keyboard.up" | "key.keyboard.w" => (0.0, -1.0),
                _ => (0.0, 1.0),
            };
            state(|s| {
                if let Some(v) = s.viewer.as_mut() {
                    let step = 32.0 * v.bpp;
                    v.center[0] += dx * step;
                    v.center[1] += dz * step;
                    clamp_center(&mut v.center);
                }
            });
        }
        "key.keyboard.tab" => {
            let dimensions = state(|s| {
                s.viewer.as_ref().map(|v| {
                    let mut dims = v.dimensions.clone();
                    if dims.is_empty() {
                        dims.push(v.live_dimension.clone());
                    }
                    let current = dims
                        .iter()
                        .position(|d| *d == v.dimension)
                        .unwrap_or(dims.len().saturating_sub(1));
                    (dims, current)
                })
            });
            if let Some((dims, current)) = dimensions {
                state(|s| {
                    if let Some(v) = s.viewer.as_mut() {
                        if dims.len() > 1 {
                            let next = dims[(current + 1) % dims.len()].clone();
                            v.dimension = next;
                        } else if dims.len() == 1 {
                            v.dimension = dims[0].clone();
                        }
                        v.layer_id = if v.dimension == v.live_dimension {
                            v.live_layer_id
                        } else {
                            i32::MAX
                        };
                    }
                });
            }
        }
        _ => {}
    }
    true
}

/// `screen_closing`: the screen closed without our key handler (Escape/gamepad/replacement).
pub fn closing(host: &dyn ClientHost, screen: &ScreenView<'_>) {
    if screen.mod_screen == Some(ID) && host.on(ID) {
        state(|s| s.viewer = None);
    }
}

/// Wait only at application shutdown, outside the UI state lock.
pub fn finish() {
    if let Some(worker) = state(|s| s.worker.take()) {
        worker.finish();
    }
}

/// Level unload: drop the viewer and texture but keep the background explored-terrain worker
/// flushing, so stored terrain survives a world/session transition.
pub fn reset(host: &mut dyn ClientHost) {
    drop_texture(host);
    state(|s| {
        s.owner = None;
        s.scope.clear();
        s.force_refresh = false;
        s.refresh_pending = None;
        s.upload_failed = false;
        s.upload_backoff_ms = 0;
        s.upload_retry_at = None;
        s.viewer = None;
        if let Some(worker) = &s.worker {
            worker.flush();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_death_uses_the_authoritative_dimension_and_block_center() {
        let death = mod_api::GlobalPos::new(
            Identifier::parse("minecraft:the_nether").unwrap(),
            mod_api::BlockPos::new(-8, 41, 12),
        );
        let point = last_death_point(&death, "minecraft:the_nether").unwrap();
        assert_eq!(point, [-7.5, 12.5]);
        assert_eq!(last_death_point(&death, "minecraft:overworld"), None);
        let rect = [10.0, 20.0, 256.0, 128.0];
        assert_eq!(project(rect, point, 1.0, 2.0, point), Some([138.0, 84.0]));
        assert_eq!(project(rect, [500.0, 500.0], 1.0, 2.0, point), None);
    }

    #[test]
    fn center_on_last_death_pans_only_the_current_view_after_rechecking_the_session() {
        let mut viewer = sample_viewer();
        viewer.dimension = "minecraft:the_nether".into();
        viewer.layer_id = 4;
        viewer.bpp = 3.0;
        viewer.center = [30.0, 40.0];
        let query = desired_query(&viewer, 1.0);
        viewer.shown = Some(query.clone());
        let owner = viewer.owner.clone();
        let scope = viewer.scope.clone();
        let live_dimension = viewer.live_dimension.clone();
        let death = |dim: &str, x, z| mod_api::GlobalPos::new(
            Identifier::parse(dim).unwrap(),
            mod_api::BlockPos::new(x, 64, z),
        );
        let nether_death = death("minecraft:the_nether", -8, 12);
        let overworld_death = death("minecraft:overworld", 8, 12);
        let stale_owners = [
            Owner { account: owner.account + 1, ..owner.clone() },
            Owner { epoch: owner.epoch + 1, ..owner.clone() },
            Owner { server: Some("other.example".into()), ..owner.clone() },
        ];
        for stale in &stale_owners {
            center_on_last_death(&mut viewer, stale, &scope, &live_dimension, Some(&nether_death));
        }
        center_on_last_death(&mut viewer, &owner, "other scope", &live_dimension, Some(&nether_death));
        center_on_last_death(&mut viewer, &owner, &scope, "minecraft:the_end", Some(&nether_death));
        center_on_last_death(&mut viewer, &owner, &scope, &live_dimension, None);
        center_on_last_death(&mut viewer, &owner, &scope, &live_dimension, Some(&overworld_death));
        viewer.dragging = true;
        center_on_last_death(&mut viewer, &owner, &scope, &live_dimension, Some(&nether_death));
        assert!(desired_query(&viewer, 1.0) == query, "rejected action changed the query");
        assert!(viewer.dragging);

        viewer.dragging = false;
        center_on_last_death(&mut viewer, &owner, &scope, &live_dimension, Some(&nether_death));
        assert_eq!(viewer.center, [-7.5, 12.5]);
        assert_eq!(viewer.live_dimension, live_dimension);
        let mut moved = query;
        moved.render.center = [-7.5, 12.5];
        assert!(desired_query(&viewer, 1.0) == moved, "pan changed more than the center");
        assert!(!accepted_matches(&viewer, true, &moved));

        let distant = death("minecraft:the_nether", i32::MAX, i32::MIN);
        center_on_last_death(&mut viewer, &owner, &scope, &live_dimension, Some(&distant));
        assert_eq!(viewer.center, [CENTER_LIMIT, -CENTER_LIMIT]);
    }

    #[test]
    fn current_dimension_death_has_a_localized_center_hint_at_minimum_size() {
        use crate::gui_canvas::{Canvas, Measure, Op};

        struct Font;
        impl Measure for Font {
            fn width(&self, text: &str) -> f32 {
                text.chars().count() as f32 * 6.0
            }
        }

        let size = [320.0, 240.0];
        let viewer = sample_viewer();
        let mut snapshot = Snapshot {
            pin_view: pin_view(&viewer, map_rect(size)),
            scope: viewer.scope,
            dimension: viewer.dimension,
            live_dimension: viewer.live_dimension,
            layer_id: viewer.layer_id,
            center: viewer.center,
            bpp: viewer.bpp,
            aspect: 1.0,
            player: viewer.player,
            yaw: 0.0,
            warning: Some("Status".into()),
            shown: true,
            worker_failed: false,
            upload_failed: false,
            last_death: Some([9.5, 3.5]),
            label_death: false,
            dots: Vec::new(),
            claim_prefs: viewer.prefs,
        };

        let hint_position = |snapshot: &Snapshot, language, expected: &str| {
            let mut canvas = Canvas::new(size);
            let mut ui = Ui { canvas: &mut canvas, measure: &Font, prefs: style::Preferences::default() };
            paint(&mut ui, size, snapshot, (&[], true), &[], language, [0.0; 2]);
            canvas.finish().into_iter().find_map(|op| match op {
                Op::Text { text, at, .. } if text == expected => Some(at),
                _ => None,
            })
        };
        for (language, text) in [
            (Language::English, "L · Center on last death"),
            (Language::Russian, "L · К месту гибели"),
        ] {
            let at = hint_position(&snapshot, language, text).expect("center hint");
            assert!(at[1] > map_rect(size)[1] + map_rect(size)[3]);
            assert!(at[1] < size[1] - 28.0);
        }
        snapshot.last_death = None;
        assert!(hint_position(&snapshot, Language::English, "L · Center on last death").is_none());
    }

    #[test]
    fn map_projection_tracks_pan_zoom_and_clips_invalid_points() {
        let rect = [10.0, 20.0, 256.0, 128.0];
        let at = |center, bpp, point| project(rect, center, bpp, 2.0, point);
        assert_eq!(at([8.0, -4.0], 1.0, [8.0, -4.0]), Some([138.0, 84.0]));
        assert_eq!(at([0.0; 2], 2.0, [256.0, -128.0]), Some([266.0, 20.0]));
        assert_eq!(at([0.0; 2], 1.0, [256.0, -128.0]), None);
        assert_eq!(at([0.0; 2], 1.0, [f64::NAN, 1.0]), None);
    }

    #[test]
    fn waypoint_hit_requires_a_unique_shown_pin_inside_the_map() {
        let rect = [10.0, 20.0, 80.0, 80.0];
        let pin = |id, at| MapPin {
            at,
            waypoint: Waypoint {
                id,
                name: format!("Pin {id}"),
                dimension: "minecraft:overworld".into(),
                position: [0.0, 64.0, 0.0],
                color: 0xffcc55,
                kind: crate::waypoints::MarkerKind::Pin,
            },
        };
        let pins = [pin(5, [10.0, 50.0]), pin(6, [19.0, 50.0])];
        assert_eq!(unique_pin(&pins, rect, [11.0, 50.0]).map(|w| w.id), Some(5));
        assert_eq!(unique_pin(&pins, rect, [24.0, 50.0]).map(|w| w.id), Some(6));
        for mouse in [[7.0, 50.0], [15.0, 50.0], [50.0, 50.0], [f32::NAN, 50.0]] {
            assert!(unique_pin(&pins, rect, mouse).is_none());
        }
    }

    #[test]
    fn edge_waypoint_is_drawn_and_hit_in_the_same_map_rectangle() {
        use crate::gui_canvas::{Canvas, Measure, Op};

        struct Font;
        impl Measure for Font {
            fn width(&self, text: &str) -> f32 { text.chars().count() as f32 * 6.0 }
        }

        let size = [320.0, 240.0];
        let rect = map_rect(size);
        let at = [rect[0] + rect[2] - 3.0, rect[1] + rect[3] - 3.0];
        let pins_at_edge = [MapPin {
            at,
            waypoint: Waypoint {
                id: 7, name: "Edge".into(), dimension: "minecraft:overworld".into(),
                position: [0.0, 64.0, 0.0], color: 0xffcc55, kind: crate::waypoints::MarkerKind::Pin,
            },
        }];
        assert_eq!(unique_pin(&pins_at_edge, rect, at).map(|p| p.id), Some(7));
        assert!(unique_pin(&pins_at_edge, rect, [at[0] + 4.0, at[1]]).is_none());
        let mut canvas = Canvas::new(size);
        let mut ui = Ui { canvas: &mut canvas, measure: &Font, prefs: style::Preferences::default() };
        pins(&mut ui, rect, &pins_at_edge, at);
        let ops = canvas.finish();
        let scissor = ops.iter().find_map(|op| match op {
            Op::Scope { scissor, children, .. } if children.iter().any(|child|
                matches!(child, Op::Text { text, .. } if text == "Edge")
            ) => *scissor,
            _ => None,
        });
        assert_eq!(scissor, Some(rect));
    }

    #[test]
    fn map_rect_and_controls_fit_a_minimum_gui() {
        for size in [[320.0, 240.0], [640.0, 480.0], [2560.0, 1440.0]] {
            let rect = map_rect(size);
            assert!(rect[0] >= 0.0 && rect[1] >= 0.0);
            assert!(rect[0] + rect[2] <= size[0]);
            assert!(rect[1] + rect[3] <= size[1]);
            let close = close_rect(size);
            assert!(close[0] >= 0.0 && close[0] + close[2] <= size[0]);
        }
    }

    #[test]
    fn zoom_and_center_are_bounded() {
        let mut bpp = 2.0_f64;
        for _ in 0..100 {
            bpp = (bpp / 1.15).clamp(BPP_MIN, BPP_MAX);
        }
        assert_eq!(bpp, BPP_MIN);
        for _ in 0..100 {
            bpp = (bpp * 1.15).clamp(BPP_MIN, BPP_MAX);
        }
        assert_eq!(bpp, BPP_MAX);
        let mut center = [CENTER_LIMIT * 2.0, -CENTER_LIMIT * 2.0];
        clamp_center(&mut center);
        assert_eq!(center, [CENTER_LIMIT, -CENTER_LIMIT]);
    }

    #[test]
    fn stored_context_scope_matches_the_native_atlas_formula() {
        let prefs = model::Preferences {
            profile: 3,
            ..model::Preferences::default()
        };
        let context = history::Context {
            scope: format!(
                "{}#atlas{}",
                "play.example#0000000000000000000000000000002a", prefs.profile
            ),
            dimension: "minecraft:overworld".into(),
            layer: i32::MAX,
            persistent: true,
        };
        assert_eq!(
            context.scope,
            "play.example#0000000000000000000000000000002a#atlas3"
        );
        assert_eq!(model::Layer::Surface.scan_ceiling(-10), None);
        assert_eq!(
            model::Layer::Cave
                .scan_ceiling(-10)
                .map(|y| y.div_euclid(16)),
            Some(-1),
            "height band is canonical for the stored context"
        );
    }

    #[test]
    fn feed_context_is_scoped_by_profile_surface_layer_and_remember() {
        let prefs = model::Preferences {
            profile: 3,
            remember: true,
            ..model::Preferences::default()
        };
        let context = feed_context(
            "play.example#0000000000000000000000000000002a",
            "minecraft:overworld",
            Layer::Surface,
            &prefs,
        )
        .unwrap();
        assert_eq!(
            context.scope,
            "play.example#0000000000000000000000000000002a#atlas3"
        );
        assert_eq!(context.dimension, "minecraft:overworld");
        assert_eq!(context.layer, i32::MAX);
        assert!(context.persistent);
        // Cave-height public scans are not persisted by this bounded slice.
        assert!(
            feed_context(
                "play.example#0000000000000000000000000000002a",
                "minecraft:overworld",
                Layer::Below(15),
                &prefs,
            )
            .is_none()
        );
        let forget = model::Preferences {
            remember: false,
            ..prefs
        };
        assert!(
            feed_context(
                "play.example#0000000000000000000000000000002a",
                "minecraft:overworld",
                Layer::Surface,
                &forget,
            )
            .is_none()
        );
        assert!(feed_context("", "minecraft:overworld", Layer::Surface, &forget).is_none());
    }

    #[test]
    fn viewer_is_bound_to_live_account_world_epoch_server_and_scope() {
        let owner = Owner {
            account: 7,
            epoch: 2,
            server: Some("play.example".into()),
        };
        let viewer = Viewer {
            owner: owner.clone(),
            scope: "play.example#00000000000000000000000000000007".into(),
            live_dimension: "minecraft:overworld".into(),
            dimension: "minecraft:overworld".into(),
            prefs: model::Preferences::default(),
            layer_id: i32::MAX,
            live_layer_id: i32::MAX,
            center: [0.0, 0.0],
            bpp: 2.0,
            player: [0.0, 0.0],
            yaw: 0.0,
            dragging: false,
            map_aspect: 1.0,
            dimensions: Vec::new(),
            warning: None,
            shown: None,
            rendered_pins: None,
        };
        assert!(viewer_matches(
            &viewer,
            &owner,
            "play.example#00000000000000000000000000000007"
        ));
        for other in [
            Owner {
                account: 8,
                ..owner.clone()
            },
            Owner {
                epoch: 3,
                ..owner.clone()
            },
            Owner {
                server: Some("other.example".into()),
                ..owner.clone()
            },
        ] {
            assert!(!viewer_matches(
                &viewer,
                &other,
                "play.example#00000000000000000000000000000007"
            ));
        }
        assert!(!viewer_matches(
            &viewer,
            &owner,
            "play.example#00000000000000000000000000000008"
        ));
    }

    #[test]
    fn stored_layer_context_uses_the_canonical_cave_band() {
        let surface = model::Preferences {
            layer: model::Layer::Surface,
            ..model::Preferences::default()
        };
        let cave = model::Preferences {
            layer: model::Layer::Cave,
            ..model::Preferences::default()
        };
        assert_eq!(layer_context_id(&surface, -10), i32::MAX);
        assert_eq!(layer_context_id(&cave, -10), -1);
        assert_eq!(layer_context_id(&cave, 5), 0);
        assert_eq!(layer_context_id(&cave, 31), 1);
    }

    fn sample_viewer() -> Viewer {
        Viewer {
            owner: Owner {
                account: 7,
                epoch: 2,
                server: Some("play.example".into()),
            },
            scope: "play.example#00000000000000000000000000000007".into(),
            live_dimension: "minecraft:overworld".into(),
            dimension: "minecraft:overworld".into(),
            prefs: model::Preferences::default(),
            layer_id: i32::MAX,
            live_layer_id: i32::MAX,
            center: [0.0, 0.0],
            bpp: 2.0,
            player: [0.0, 0.0],
            yaw: 0.0,
            dragging: false,
            map_aspect: 1.0,
            dimensions: Vec::new(),
            warning: None,
            shown: None,
            rendered_pins: None,
        }
    }

    #[test]
    fn accepted_imagery_is_hidden_after_pan_zoom_aspect_dimension_or_height_change() {
        let mut viewer = sample_viewer();
        let accepted = desired_query(&viewer, 1.0);
        viewer.shown = Some(accepted.clone());
        assert!(accepted_matches(&viewer, true, &accepted));
        assert!(!accepted_matches(&viewer, false, &accepted));
        // Aspect is part of the accepted render context.
        assert!(!accepted_matches(
            &viewer,
            true,
            &desired_query(&viewer, 2.0)
        ));
        // Pan, zoom, dimension and height-layer changes all hide the old texture.
        viewer.center[0] = 8.0;
        assert!(!accepted_matches(
            &viewer,
            true,
            &desired_query(&viewer, 1.0)
        ));
        viewer.center[0] = 0.0;
        viewer.bpp = 4.0;
        assert!(!accepted_matches(
            &viewer,
            true,
            &desired_query(&viewer, 1.0)
        ));
        viewer.bpp = 2.0;
        viewer.dimension = "minecraft:the_nether".into();
        assert!(!accepted_matches(
            &viewer,
            true,
            &desired_query(&viewer, 1.0)
        ));
        viewer.dimension = "minecraft:overworld".into();
        viewer.layer_id = 3;
        assert!(!accepted_matches(
            &viewer,
            true,
            &desired_query(&viewer, 1.0)
        ));
    }

    #[test]
    fn texture_ownership_follows_create_and_update_results() {
        use mod_api::DynamicTextureError as E;
        assert_eq!(upload_outcome(false, &Err(E::BadSize)), (false, false));
        assert_eq!(upload_outcome(false, &Err(E::Unknown)), (false, false));
        assert_eq!(upload_outcome(false, &Err(E::NameTaken)), (true, false));
        assert_eq!(upload_outcome(true, &Err(E::Unknown)), (false, false));
        assert_eq!(upload_outcome(true, &Err(E::BadSize)), (true, false));
        assert_eq!(upload_outcome(true, &Ok(())), (true, true));
        assert_eq!(upload_outcome(false, &Ok(())), (true, true));
    }
}
