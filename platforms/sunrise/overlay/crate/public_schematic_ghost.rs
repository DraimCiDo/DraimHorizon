//! Read-only beta for a selected saved placement. No network, input injection or world edits.
use crate::{
    public_schematic_keys, schematic,
    schematic_places::{LayerMode, Placement},
};
use mod_api::{
    ClientHost, HudMode, LevelRef, ModelInstance, ModelRef, WorldDrawContext, WorldRenderView,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::Read,
    ops::Range,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

const MAX_COMPRESSED: usize = 8 * 1024 * 1024;
const MAX_SHAPE: usize = 4096;
const DRAFT_WIDTH: usize = 128;
const DRAFT_ROWS: usize = DRAFT_WIDTH + 1;
const DRAFT_BLOCKS: usize = DRAFT_WIDTH * 2 * DRAFT_ROWS;
const MAX_INSTANCES: usize = 256;
const MAX_WORLD_READS: usize = 512;
const RESOLVE_PER_TICK: usize = 48;
const RANGE_SQUARED: f64 = 48.0 * 48.0;
const COLOR: u32 = 0xaaff_ffff;

pub(crate) type Cell = ([i32; 3], usize);

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Key {
    owner: (u128, u64),
    pub(crate) placement: Placement,
}

#[derive(Debug)]
pub(crate) struct Shape {
    pub(crate) cells: Vec<Cell>,
    pub(crate) palette: Vec<String>,
    sections: Vec<([i32; 3], Range<usize>)>,
}

#[derive(Default)]
struct Preview {
    key: Option<Key>,
    serial: u64,
    models_epoch: u64,
    pending: Option<mpsc::Receiver<(u64, Result<Shape, Failure>)>>,
    loaded: Option<Result<Arc<Shape>, Failure>>,
    models: Vec<Option<ModelRef>>,
    cursor: usize,
    sweep: Sweep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    File,
    Invalid,
    TooLarge,
    Layer,
    Worker,
}

static PREVIEW: Mutex<Preview> = Mutex::new(Preview {
    key: None,
    serial: 0,
    models_epoch: 0,
    pending: None,
    loaded: None,
    models: Vec::new(),
    cursor: 0,
    sweep: Sweep {
        level: None,
        next: 0,
        retained: Vec::new(),
    },
});

fn update<T>(f: impl FnOnce(&mut Preview) -> T) -> T {
    f(&mut PREVIEW.lock().unwrap_or_else(|e| e.into_inner()))
}

impl Preview {
    fn switch(&mut self, key: Option<Key>) {
        self.key = key;
        self.serial = self.serial.wrapping_add(1);
        self.loaded = None;
        self.models.clear();
        self.cursor = 0;
        self.sweep = Sweep::default();
    }

    fn result(&mut self, serial: u64, result: Result<Shape, Failure>) {
        if serial == self.serial {
            self.loaded = Some(result.map(Arc::new));
        }
    }
}

pub(crate) fn retry() {
    update(|p| p.switch(None));
}

pub(crate) fn reload_models() {
    update(|p| {
        p.models_epoch = p.models_epoch.wrapping_add(1);
        p.models.clear();
        p.cursor = 0;
        p.sweep = Sweep::default();
    });
}

fn selected(host: &dyn ClientHost) -> Option<Key> {
    if !host.playing() { return None }
    let world = public_schematic_keys::current_world(host)?;
    if let Some((placement, _)) = crate::public_share::preview(&world) {
        return Some(Key { owner: world.owner, placement });
    }
    selection(host)
}

/// Command callbacks can run with the chat screen still open.
pub(crate) fn selection(host: &dyn ClientHost) -> Option<Key> {
    let world = public_schematic_keys::current_world(host)?;
    let placement = public_schematic_keys::selected_placement(&world)?;
    Some(Key { owner: world.owner, placement })
}

pub(crate) fn directory(host: &dyn ClientHost) -> PathBuf {
    crate::data_storage::settings_data_dir(|| {
        host.instance_dir()
            .join("sunrise-mods/.sunrise-mod-data/draimhorizon")
    })
}

fn bounded(reader: impl Read, max: usize) -> Result<Vec<u8>, Failure> {
    let mut bytes = Vec::new();
    reader
        .take((max + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Invalid)?;
    if bytes.len() > max {
        return Err(Failure::TooLarge);
    }
    Ok(bytes)
}

fn serialized(state: &schematic::BlockState) -> String {
    if state.properties.is_empty() {
        return state.name.clone();
    }
    let props = state
        .properties
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(",");
    format!("{}[{props}]", state.name)
}

pub(crate) fn share_bytes(directory: &Path, file: &str) -> Option<Vec<u8>> {
    if !litematic_name(file) { return None }
    let dir = schematic_directory(directory).ok()??;
    let path = dir.join(file);
    if !fs::symlink_metadata(&path).ok()?.is_file() || path.canonicalize().ok()?.parent()? != dir { return None }
    let bytes = bounded(File::open(path).ok()?, crate::schematic_share::MAX_FILE).ok()?;
    let shape = schematic::decode(&unpack(bytes.clone()).ok()?).ok()?;
    (shape.format == "litematic" && !shape.blocks.is_empty()).then_some(bytes)
}

fn read_shapes(directory: &Path, placement: &Placement) -> Result<Shape, Failure> {
    let (blueprint, directory) = read_blueprint(directory, placement)?;
    let layers = read_layers(&directory.join("schematic_layers"))?;
    prepare_preview(blueprint, placement, layers)
}

/// Verification ignores the visual layer preference. Only the exact native draft layout
/// qualifies for the Full Map Art limit; a prefix or matching cell count is not enough.
pub(crate) fn read_all(
    directory: &Path,
    placement: &Placement,
    max_blocks: usize,
) -> Result<(Shape, bool), Failure> {
    let (blueprint, _) = read_blueprint(directory, placement)?;
    let draft = !crate::TEST_PREVIEW
        && blueprint.blocks.len() > max_blocks
        && map_art_draft(&placement.file, &blueprint);
    let limit = if draft { DRAFT_BLOCKS } else { max_blocks };
    Ok((
        prepare(blueprint, placement, (LayerMode::All, 0), limit)?,
        draft,
    ))
}

const MAX_LOCAL_FILES: usize = 256;

pub(crate) fn litematic_name(file: &str) -> bool {
    schematic::safe_filename(file) && file.to_ascii_lowercase().ends_with(".litematic")
}

fn schematic_directory(directory: &Path) -> Result<Option<PathBuf>, Failure> {
    let candidate = directory.join("schematics");
    match fs::symlink_metadata(&candidate) {
        Ok(meta) if meta.file_type().is_dir() => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        _ => return Err(Failure::File),
    }
    let root = directory.canonicalize().map_err(|_| Failure::File)?;
    let schematics = candidate.canonicalize().map_err(|_| Failure::File)?;
    if schematics.parent() != Some(&root) {
        return Err(Failure::File);
    }
    Ok(Some(schematics))
}

/// Only list ordinary suitable files in this instance's established local folder.
pub(crate) fn litematic_names(directory: &Path) -> Result<Vec<String>, Failure> {
    let Some(schematics) = schematic_directory(directory)? else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    for (index, entry) in fs::read_dir(schematics)
        .map_err(|_| Failure::File)?
        .enumerate()
    {
        if index == MAX_LOCAL_FILES {
            return Err(Failure::TooLarge);
        }
        let entry = entry.map_err(|_| Failure::File)?;
        if let Ok(name) = entry.file_name().into_string()
            && litematic_name(&name)
            && entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            names.push(name);
        }
    }
    names.sort_unstable();
    Ok(names)
}

/// Use the same decoder, read limits and transform as the preview. Neither source blocks
/// nor NBT payloads are copied into placement settings.
pub(crate) fn validate_new_litematic(
    directory: &Path,
    placement: &Placement,
) -> Result<(), Failure> {
    if !litematic_name(&placement.file) {
        return Err(Failure::File);
    }
    let _ = schematic_directory(directory)?.ok_or(Failure::File)?;
    let (blueprint, _) = read_blueprint(directory, placement)?;
    if blueprint.format != "litematic" || blueprint.blocks.is_empty() {
        return Err(Failure::Invalid);
    }
    prepare_preview(blueprint, placement, (LayerMode::All, 0)).map(|_| ())
}

fn read_blueprint(
    directory: &Path,
    placement: &Placement,
) -> Result<(schematic::Blueprint, PathBuf), Failure> {
    if !schematic::safe_filename(&placement.file) {
        return Err(Failure::File);
    }
    let directory = directory.canonicalize().map_err(|_| Failure::File)?;
    let schematics = directory
        .join("schematics")
        .canonicalize()
        .map_err(|_| Failure::File)?;
    if schematics.parent() != Some(&directory) {
        return Err(Failure::File);
    }
    let candidate = schematics.join(&placement.file);
    let meta = fs::symlink_metadata(&candidate).map_err(|_| Failure::File)?;
    if !meta.file_type().is_file() {
        return Err(Failure::File);
    }
    let path = candidate.canonicalize().map_err(|_| Failure::File)?;
    if path.parent() != Some(&schematics) {
        return Err(Failure::File);
    }
    let file = File::open(path).map_err(|_| Failure::File)?;
    let bytes = bounded(file, MAX_COMPRESSED)?;
    let plain = unpack(bytes)?;
    let shape = schematic::decode(&plain).map_err(|_| Failure::Invalid)?;
    Ok((shape, directory))
}

fn unpack(bytes: Vec<u8>) -> Result<Vec<u8>, Failure> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        bounded(
            flate2::read::MultiGzDecoder::new(bytes.as_slice()),
            schematic::MAX_BYTES,
        )
    } else {
        Ok(bytes)
    }
}

fn read_layers(path: &Path) -> Result<(LayerMode, i32), Failure> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => {
            let file = File::open(path).map_err(|_| Failure::Layer)?;
            let bytes = bounded(file, 64).map_err(|_| Failure::Layer)?;
            Ok(LayerMode::decode(
                std::str::from_utf8(&bytes).map_err(|_| Failure::Layer)?,
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((LayerMode::All, 0)),
        _ => Err(Failure::Layer),
    }
}

fn map_art_draft(file: &str, shape: &schematic::Blueprint) -> bool {
    let Some(stem) = file
        .strip_prefix("mapart-")
        .and_then(|name| name.strip_suffix(".litematic"))
    else {
        return false;
    };
    !stem.is_empty()
        && stem.len() <= 48
        && stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        && shape.format == "litematic"
        && shape.ignored_data == 0
        && shape.blocks.len() == DRAFT_BLOCKS
        && shape.blocks.iter().enumerate().all(|(i, (at, block))| {
            let x = (i / (2 * DRAFT_ROWS)) as i32;
            let y = (i / DRAFT_ROWS % 2) as i32;
            let z = (i % DRAFT_ROWS) as i32 - 1;
            *at == [x, y, z]
                && block.properties.is_empty()
                && if y == 0 || z == -1 {
                    block.name == "minecraft:cobblestone"
                } else {
                    block
                        .name
                        .strip_prefix("minecraft:")
                        .and_then(|name| name.strip_suffix("_carpet"))
                        .is_some_and(|dye| crate::map_art::DYES.contains(&dye))
                }
        })
}

fn prepare_preview(
    shape: schematic::Blueprint,
    placement: &Placement,
    layers: (LayerMode, i32),
) -> Result<Shape, Failure> {
    let draft = !crate::TEST_PREVIEW
        && shape.blocks.len() > MAX_SHAPE
        && map_art_draft(&placement.file, &shape);
    let mut shape = prepare(
        shape,
        placement,
        layers,
        if draft { DRAFT_BLOCKS } else { MAX_SHAPE },
    )?;
    if draft {
        shape.build_index();
    }
    Ok(shape)
}

fn prepare(
    shape: schematic::Blueprint,
    placement: &Placement,
    layers: (LayerMode, i32),
    max_blocks: usize,
) -> Result<Shape, Failure> {
    if shape.blocks.len() > max_blocks {
        return Err(Failure::TooLarge);
    }
    let shape = shape
        .transformed(placement.origin, placement.rotation)
        .map_err(|_| Failure::Invalid)?;
    let bottom = shape.blocks.iter().map(|(p, _)| p[1]).min().unwrap_or(0);
    let mut indices = BTreeMap::new();
    let mut palette = Vec::new();
    let cells = shape
        .blocks
        .into_iter()
        .filter(|(p, b)| !b.air() && layers.0.shows(layers.1, p[1] - bottom))
        .map(|(p, b)| {
            let idx = *indices.entry(b.clone()).or_insert_with(|| {
                palette.push(serialized(&b));
                palette.len() - 1
            });
            (p, idx)
        })
        .collect();
    Ok(Shape {
        cells,
        palette,
        sections: Vec::new(),
    })
}

fn section_at(at: [i32; 3]) -> [i32; 3] {
    at.map(|n| n.div_euclid(16) * 16)
}

fn section_near(origin: [i32; 3], camera: [f64; 3]) -> bool {
    let distance = (0..3)
        .map(|axis| {
            let lower = f64::from(origin[axis]) + 0.5;
            let c = camera[axis];
            (c - c.clamp(lower, lower + 15.0)).powi(2)
        })
        .sum::<f64>();
    distance <= RANGE_SQUARED
}

impl Shape {
    fn build_index(&mut self) {
        self.cells.sort_by_key(|(at, _)| section_at(*at));
        for (i, (at, _)) in self.cells.iter().enumerate() {
            let origin = section_at(*at);
            if let Some((_, span)) = self.sections.last_mut().filter(|(key, _)| *key == origin) {
                span.end = i + 1;
            } else {
                self.sections.push((origin, i..i + 1));
            }
        }
    }

    fn visible_indices(
        &self,
        visible: &HashSet<[i32; 3]>,
        camera: [f64; 3],
        next: usize,
    ) -> impl Iterator<Item = usize> + use<> {
        let mut spans: Vec<_> = self
            .sections
            .iter()
            .filter(|(origin, _)| visible.contains(origin) && section_near(*origin, camera))
            .map(|(_, span)| span.clone())
            .collect();
        let split = spans.partition_point(|span| span.end <= next);
        if split < spans.len() {
            spans.rotate_left(split);
            let start = spans[0].start;
            if start < next {
                spans[0].start = next;
                spans.push(start..next);
            }
        }
        spans.into_iter().flatten()
    }
}

pub(crate) fn tick(host: &dyn ClientHost) {
    let key = selected(host);
    let start = update(|p| {
        if p.key != key {
            p.switch(key.clone());
        }
        if let Some(rx) = &p.pending {
            match rx.try_recv() {
                Ok((id, shape)) => {
                    p.pending = None;
                    p.result(id, shape);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    p.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        (p.loaded.is_none() && p.pending.is_none())
            .then_some(p.serial)
            .zip(key)
    });
    if let Some((id, key)) = start {
        let path = directory(host);
        let shared = public_schematic_keys::current_world(host).and_then(|w| crate::public_share::preview(&w))
            .filter(|(p, _)| p == &key.placement).map(|(_, bytes)| bytes);
        let (tx, rx) = mpsc::sync_channel(1);
        let spawn = std::thread::Builder::new()
            .name("sunrise-ghost-read".into())
            .spawn(move || {
                let result = if let Some(bytes) = shared {
                    unpack((*bytes).clone())
                        .and_then(|plain| schematic::decode(&plain).map_err(|_| Failure::Invalid))
                        .and_then(|shape| prepare_preview(shape, &key.placement, (LayerMode::All, 0)))
                } else {
                    read_shapes(&path, &key.placement)
                };
                let _ = tx.send((id, result));
            });
        update(|p| {
            if spawn.is_ok() {
                p.pending = Some(rx);
            } else {
                p.result(id, Err(Failure::Worker));
            }
        });
    }

    if host.reload_overlay_visible() {
        return;
    }
    let work = update(|p| {
        let resolved = p.loaded.as_ref()?.as_ref().ok()?;
        let limit = (p.cursor + RESOLVE_PER_TICK).min(resolved.palette.len());
        (p.cursor < limit).then(|| {
            (
                p.serial,
                p.models_epoch,
                p.cursor,
                Arc::clone(resolved),
                limit,
            )
        })
    });
    let Some((id, epoch, index, shape, limit)) = work else {
        return;
    };
    let models = shape.palette[index..limit]
        .iter()
        .map(|name| {
            let state = host.block_state_id(name)?;
            host.render_assets().block_state_model(state).ok()
        })
        .collect::<Vec<_>>();
    update(|p| {
        if p.serial == id && p.models_epoch == epoch && p.cursor == index {
            p.models.extend(models);
            p.cursor = limit;
        }
    });
}

fn distance(at: [i32; 3], camera: [f64; 3]) -> f64 {
    (0..3)
        .map(|i| (f64::from(at[i]) + 0.5 - camera[i]).powi(2))
        .sum()
}

#[derive(Clone, Copy)]
struct Candidate<T> {
    index: usize,
    at: [i32; 3],
    distance: f64,
    model: T,
}

#[derive(Clone, Default)]
struct Sweep {
    level: Option<LevelRef>,
    next: usize,
    retained: Vec<usize>,
}
impl Sweep {
    fn for_level(&mut self, level: LevelRef) {
        if self.level != Some(level) {
            *self = Self {
                level: Some(level),
                ..Self::default()
            };
        }
    }

    fn sample<T: Copy>(
        &mut self,
        candidates: &[Candidate<T>],
        is_air: impl FnMut([i32; 3]) -> bool,
    ) -> Vec<Candidate<T>> {
        let start = candidates.partition_point(|c| c.index < self.next);
        self.sample_iter(
            candidates[start..]
                .iter()
                .chain(&candidates[..start])
                .copied(),
            |index| {
                let i = candidates.binary_search_by_key(&index, |c| c.index).ok()?;
                Some(candidates[i])
            },
            is_air,
        )
    }

    fn sample_iter<T: Copy>(
        &mut self,
        candidates: impl Iterator<Item = Candidate<T>>,
        current: impl Fn(usize) -> Option<Candidate<T>>,
        mut is_air: impl FnMut([i32; 3]) -> bool,
    ) -> Vec<Candidate<T>> {
        let mut air = Vec::new();
        let mut reads = 0;
        for &index in &self.retained {
            if let Some(candidate) = current(index) {
                reads += 1;
                if is_air(candidate.at) {
                    air.push(candidate);
                }
            }
        }
        for candidate in candidates {
            if self.retained.binary_search(&candidate.index).is_ok() {
                continue;
            }
            if reads == MAX_WORLD_READS {
                self.next = candidate.index;
                break;
            }
            reads += 1;
            if is_air(candidate.at) {
                air.push(candidate);
            }
        }
        air.sort_unstable_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then_with(|| a.at.cmp(&b.at))
        });
        air.truncate(MAX_INSTANCES);
        self.retained = air.iter().map(|c| c.index).collect();
        self.retained.sort_unstable();
        air
    }
}

fn candidate<T: Copy>(
    index: usize,
    &(at, slot): &Cell,
    models: &[Option<T>],
    visible: &HashSet<[i32; 3]>,
    camera: [f64; 3],
) -> Option<Candidate<T>> {
    let model = models.get(slot).copied().flatten()?;
    let distance = distance(at, camera);
    (distance <= RANGE_SQUARED && visible.contains(&section_at(at))).then_some(Candidate {
        index,
        at,
        distance,
        model,
    })
}

fn candidates<T: Copy>(
    cells: &[Cell],
    models: &[Option<T>],
    visible: &HashSet<[i32; 3]>,
    camera: [f64; 3],
) -> Vec<Candidate<T>> {
    cells
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| candidate(index, cell, models, visible, camera))
        .collect()
}

pub(crate) fn submit(
    host: &dyn ClientHost,
    view: &WorldRenderView<'_>,
    draw: &mut dyn WorldDrawContext,
) {
    if host.hud_mode() != HudMode::AllVisible || host.reload_overlay_visible() {
        return;
    }
    let Some(key) = selected(host) else {
        return;
    };
    let Some(player) = host.local_player() else {
        return;
    };
    if player
        .dimension(host)
        .is_none_or(|d| d.to_string() != view.camera.dimension)
    {
        return;
    }
    let Some(level) = player.level(host) else {
        return;
    };
    let Some((serial, models_epoch, shape, models, mut sweep)) = update(|p| {
        if p.key.as_ref() != Some(&key) || p.models.is_empty() {
            return None;
        }
        let shape = Arc::clone(p.loaded.as_ref()?.as_ref().ok()?);
        p.sweep.for_level(level);
        Some((
            p.serial,
            p.models_epoch,
            shape,
            p.models.clone(),
            p.sweep.clone(),
        ))
    }) else {
        return;
    };
    let visible: HashSet<_> = view.sections.iter().map(|s| s.origin).collect();
    let camera = view.camera_position();
    let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"]
        .map(|name| host.block_key(name));
    let mut chunks = HashMap::new();
    let is_air = |at: [i32; 3]| {
        let chunk = [at[0].div_euclid(16), at[2].div_euclid(16)];
        if !*chunks
            .entry(chunk)
            .or_insert_with(|| host.chunk(level, chunk).is_some())
        {
            return false;
        }
        level
            .block_state(host, at)
            .is_some_and(|existing| air.contains(&Some(existing.block())))
    };
    let projected = if shape.sections.is_empty() {
        sweep.sample(&candidates(&shape.cells, &models, &visible, camera), is_air)
    } else {
        let lookup = |i| candidate(i, shape.cells.get(i)?, &models, &visible, camera);
        let visible = shape.visible_indices(&visible, camera, sweep.next);
        sweep.sample_iter(visible.filter_map(lookup), lookup, is_air)
    };
    let current = update(|p| {
        if p.serial != serial || p.models_epoch != models_epoch || p.sweep.level != sweep.level {
            return false;
        }
        p.sweep = sweep;
        true
    });
    if !current {
        return;
    }
    let mut batches: HashMap<ModelRef, Vec<ModelInstance>> = HashMap::new();
    for Candidate { at, model, .. } in projected {
        batches
            .entry(model)
            .or_default()
            .push(ModelInstance::at(at.map(f64::from), u32::MAX).with_color(COLOR));
    }
    for (model, instances) in batches {
        let _ = draw.draw_model_instances(model, &instances);
    }
}

pub(crate) fn status(host: &mut dyn ClientHost) -> Option<i32> {
    let l = crate::public_chat::settings(host).language;
    let message = status_text(selection(host).as_ref(), l);
    let _ = host.chat_line(mod_api::Text::literal(message));
    Some(1)
}
pub(crate) fn status_text(key: Option<&Key>, l: crate::language::Language) -> String {
    update(|p| {
        match (key, p.key.as_ref() == key, p.loaded.as_ref()) {
        (None, _, _) => l
            .text(
                "Выберите видимое сохранённое размещение.",
                "Select a visible saved placement.",
            )
            .into(),
        (_, true, Some(Ok(shape))) => format!(
            "{} {} · {} {}/{}",
            l.text("Блоки в слое", "Blocks in selected layers"),
            shape.cells.len(),
            l.text("модели", "models"),
            p.models.iter().flatten().count(),
            shape.palette.len()
        ),
        (_, true, Some(Err(Failure::TooLarge))) => l
            .text(
                "Превышен размер файла или лимит проекции: 4096 блоков, кроме совместимых черновиков Map Art.",
                "File size or preview limit exceeded: 4096 blocks, except compatible Map Art drafts.",
            )
            .into(),
        (_, true, Some(Err(_))) => l
            .text(
                "Не удалось прочитать файл схемы или настройку слоёв.",
                "Could not read the schematic or layer preference.",
            )
            .into(),
        _ => l.text("Читается схема…", "Reading schematic…").into(),
    }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn placement() -> Placement {
        Placement {
            scope: "server#dimension".into(),
            file: "demo.schem".into(),
            origin: [5, 64, -2],
            rotation: 1,
            visible: true,
        }
    }
    #[test]
    fn capture_format_is_listed_and_can_start_a_bounded_preview() {
        let root = std::env::temp_dir().join(format!(
            "sunrise-local-litematic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        fs::create_dir_all(root.join("schematics")).unwrap();
        let data = root.join("schematics");
        use crate::writer::{Metadata, Region, State};
        let mut region = Region::new("One", [0; 3], [1; 3]).unwrap();
        region.set(
            0,
            0,
            0,
            &State {
                name: "minecraft:stone".into(),
                properties: BTreeMap::new(),
            },
        );
        let bytes = crate::writer::write(
            &Metadata {
                name: "Fixture".into(),
                author: "".into(),
                description: "".into(),
                data_version: 3953,
                time_ms: 0,
            },
            &[region],
        );
        fs::write(data.join("test.LITEMATIC"), &bytes).unwrap();
        fs::write(data.join("corrupt.litematic"), [1, 2, 3]).unwrap();
        fs::write(data.join("other.nbt"), &bytes).unwrap();
        fs::create_dir(data.join("directory.litematic")).unwrap();
        fs::write(root.join("outside.litematic"), &bytes).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            root.join("outside.litematic"),
            data.join("escape.litematic"),
        )
        .unwrap();

        assert_eq!(
            litematic_names(&root).unwrap(),
            ["corrupt.litematic", "test.LITEMATIC"]
        );
        let mut p = placement();
        p.file = "test.LITEMATIC".into();
        assert_eq!(validate_new_litematic(&root, &p), Ok(()));
        assert_eq!(
            read_all(&root, &p, MAX_SHAPE).unwrap().0.cells[0].0,
            p.origin
        );
        p.file = "corrupt.litematic".into();
        assert_eq!(validate_new_litematic(&root, &p), Err(Failure::Invalid));
        p.file = "escape.litematic".into();
        assert_eq!(validate_new_litematic(&root, &p), Err(Failure::File));
        p.file = "../outside.litematic".into();
        assert_eq!(validate_new_litematic(&root, &p), Err(Failure::File));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn generated_flat_map_art_uses_indexed_preview_without_raising_the_general_limit() {
        use crate::{map_art, writer};
        use std::io::Write;

        let art = map_art::generate(
            map_art::Request::default(),
            [1, 1],
            &[42, 42, 42, 255],
            &[map_art::Material {
                state: schematic::BlockState::parse("red_carpet").unwrap(),
                shades: [[42; 3]; 3],
            }],
            schematic::BlockState::parse("cobblestone").unwrap(),
        )
        .unwrap();
        let nbt = writer::write(
            &writer::Metadata {
                name: "mapart-sample.litematic".into(),
                author: "DraimHorizon".into(),
                description: "Local map art draft".into(),
                data_version: 42,
                time_ms: 0,
            },
            &map_art::regions(&art).unwrap(),
        );
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&nbt).unwrap();
        let root = std::env::temp_dir().join(format!(
            "sunrise-map-art-index-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        let folder = root.join("schematics");
        fs::create_dir_all(&folder).unwrap();
        let mut p = placement();
        p.file = "mapart-sample.litematic".into();
        fs::write(folder.join(&p.file), gz.finish().unwrap()).unwrap();
        let mut decoded = schematic::decode(&nbt).unwrap();
        assert_eq!(decoded.blocks.len(), 33_024);
        assert!(map_art_draft(&p.file, &decoded));
        assert!(!map_art_draft("ordinary.litematic", &decoded));
        assert!(!map_art_draft("mapart-../sample.litematic", &decoded));
        let verification = read_all(&root, &p, 32_768);
        if crate::TEST_PREVIEW {
            assert!(matches!(verification, Err(Failure::TooLarge)));
            assert_eq!(validate_new_litematic(&root, &p), Err(Failure::TooLarge));
        } else {
            let (all, draft) = verification.unwrap();
            assert!(draft);
            assert_eq!(all.cells.len(), DRAFT_BLOCKS);
            assert_eq!(validate_new_litematic(&root, &p), Ok(()));
            let mut other = p.clone();
            other.file = "ordinary.litematic".into();
            fs::copy(folder.join(&p.file), folder.join(&other.file)).unwrap();
            assert!(matches!(
                read_all(&root, &other, 32_768),
                Err(Failure::TooLarge)
            ));
            let shape = read_shapes(&root, &p).unwrap();
            assert_eq!(shape.cells.len(), DRAFT_BLOCKS);
            assert!(!shape.sections.is_empty());
            assert!(shape.sections.iter().all(|(origin, span)| {
                shape.cells[span.clone()]
                    .iter()
                    .all(|(at, _)| section_at(*at) == *origin)
            }));
            assert!(shape.cells.iter().any(|(at, id)| {
                *at == [p.origin[0] + 1, p.origin[1] + 1, p.origin[2]]
                    && shape.palette[*id] == "minecraft:cobblestone"
            }));
            let carpets = prepare_preview(decoded.clone(), &p, (LayerMode::Single, 1)).unwrap();
            assert_eq!(carpets.cells.len(), DRAFT_WIDTH * DRAFT_ROWS);
            assert!(carpets.cells.iter().all(|(at, _)| at[1] == p.origin[1] + 1));
        }
        let wrong = decoded.blocks[DRAFT_ROWS + 1].1.clone();
        decoded.blocks[DRAFT_ROWS + 1].1 = schematic::BlockState::parse("command_block").unwrap();
        assert!(!map_art_draft(&p.file, &decoded));
        decoded.blocks[DRAFT_ROWS + 1].1 = wrong;
        let old = decoded.blocks[0].0;
        decoded.blocks[0].0 = decoded.blocks[1].0;
        assert!(!map_art_draft(&p.file, &decoded));
        decoded.blocks[0].0 = old;
        decoded.ignored_data = 1;
        assert!(!map_art_draft(&p.file, &decoded));
        decoded.ignored_data = 0;
        decoded.blocks.push((
            [128, 0, 0],
            schematic::BlockState::parse("cobblestone").unwrap(),
        ));
        assert!(matches!(
            prepare_preview(decoded, &p, (LayerMode::All, 0)),
            Err(Failure::TooLarge)
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn indexed_sweep_wraps_fairly_and_expires_nonresident_or_out_of_range_ghosts() {
        let mut shape = Shape {
            cells: (0..128)
                .flat_map(|x| (0..128).map(move |z| ([x - 32, 0, z - 32], 0)))
                .collect(),
            palette: vec!["minecraft:cobblestone".into()],
            sections: Vec::new(),
        };
        shape.build_index();
        let camera = [0.0; 3];
        let visible: HashSet<_> = shape.sections.iter().map(|(origin, _)| *origin).collect();
        let far = [80, 0, 80];
        assert!(visible.contains(&far));
        assert!(!section_near(far, camera));
        let expected = candidates(&shape.cells, &[Some(())], &visible, camera);
        let cursor = expected[MAX_WORLD_READS].index;
        let lookup = |i| candidate(i, shape.cells.get(i)?, &[Some(())], &visible, camera);
        let order: Vec<_> = shape
            .visible_indices(&visible, camera, cursor)
            .filter_map(lookup)
            .map(|c| c.index)
            .collect();
        let split = expected.partition_point(|c| c.index < cursor);
        assert_eq!(
            order,
            expected[split..]
                .iter()
                .chain(&expected[..split])
                .map(|c| c.index)
                .collect::<Vec<_>>(),
        );
        let mut sweep = Sweep::default();
        let mut seen = HashSet::new();
        for _ in 0..expected.len().div_ceil(MAX_WORLD_READS - MAX_INSTANCES) {
            let mut frame = HashSet::new();
            let projected = sweep.sample_iter(
                shape
                    .visible_indices(&visible, camera, sweep.next)
                    .filter_map(lookup),
                lookup,
                |at| {
                    assert!(frame.insert(at));
                    seen.insert(at);
                    section_at(at) != [0; 3]
                },
            );
            assert!(frame.len() <= MAX_WORLD_READS);
            assert!(projected.len() <= MAX_INSTANCES);
            assert!(projected.iter().all(|c| section_at(c.at) != [0; 3]));
        }
        assert_eq!(seen.len(), expected.len());
        let next = sweep.next;
        assert!(!sweep.retained.is_empty());
        let empty = HashSet::new();
        let hidden = |i| candidate(i, shape.cells.get(i)?, &[Some(())], &empty, camera);
        assert!(
            sweep
                .sample_iter(
                    shape
                        .visible_indices(&empty, camera, next)
                        .filter_map(hidden),
                    hidden,
                    |_| panic!("invisible ghost requested a read")
                )
                .is_empty()
        );
        assert!(sweep.retained.is_empty());
        assert_eq!(shape.visible_indices(&visible, [f64::NAN; 3], 0).count(), 0);
    }

    #[test]
    fn shape_uses_transformed_block_properties_and_existing_layer_preference() {
        let blueprint = schematic::Blueprint {
            data_version: 0,
            ignored_data: 0,
            format: "test",
            blocks: vec![
                ([0, 0, 0], schematic::BlockState::parse("stone").unwrap()),
                (
                    [1, 1, 0],
                    schematic::BlockState::parse("oak_stairs[facing=north,half=bottom]").unwrap(),
                ),
            ],
        };
        let shape = prepare(blueprint, &placement(), (LayerMode::Single, 1), MAX_SHAPE).unwrap();
        assert_eq!(shape.cells, vec![([5, 65, -1], 0)]);
        assert_eq!(
            shape.palette,
            ["minecraft:oak_stairs[facing=east,half=bottom]"]
        );
    }

    #[test]
    fn gzip_is_checked_and_plain_input_is_preserved() {
        use std::io::Write;
        let plain = vec![10, 0, 0, 0];
        let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        zip.write_all(&plain).unwrap();
        let mut zip = zip.finish().unwrap();
        assert_eq!(unpack(zip.clone()).unwrap(), plain);
        assert_eq!(unpack(plain.clone()).unwrap(), plain);
        let last = zip.len() - 1;
        zip[last] ^= 0x80;
        assert_eq!(unpack(zip), Err(Failure::Invalid));
    }

    #[test]
    fn stationary_built_nearest_prefix_does_not_hide_the_next_missing_block() {
        let missing = [16, 0, 0];
        let mut cells: Vec<Cell> = (0..512).map(|n| ([n % 8, n / 8 % 8, n / 64], 0)).collect();
        cells.push((missing, 0));
        let camera = [0.0; 3];
        assert!(
            cells[..512]
                .iter()
                .all(|(at, _)| distance(*at, camera) < distance(missing, camera))
        );
        let visible = HashSet::from([[0; 3], [16, 0, 0]]);
        let candidates = candidates(&cells, &[Some(())], &visible, camera);
        assert_eq!(candidates.len(), 513);
        let mut sweep = Sweep::default();
        let mut reads = 0;
        assert!(
            sweep
                .sample(&candidates, |at| {
                    reads += 1;
                    at == missing
                })
                .is_empty()
        );
        assert_eq!(reads, MAX_WORLD_READS);
        let projected = sweep.sample(&candidates, |at| at == missing);
        assert_eq!(
            projected.iter().map(|c| c.at).collect::<Vec<_>>(),
            [missing]
        );
        let projected = sweep.sample(&candidates, |at| at == missing);
        assert_eq!(
            projected.iter().map(|c| c.at).collect::<Vec<_>>(),
            [missing]
        );
        let mut first = None;
        assert!(
            sweep
                .sample(&candidates, |at| {
                    first.get_or_insert(at);
                    false
                })
                .is_empty()
        );
        assert_eq!(first, Some(missing));
        assert!(sweep.retained.is_empty());
    }

    #[test]
    fn sweep_reaches_every_candidate_while_drawing_and_reading_at_most_the_limits() {
        let cells: Vec<Cell> = (0..4096)
            .map(|n| ([n % 16, n / 16 % 16, n / 256], 0))
            .collect();
        let visible = HashSet::from([[0; 3]]);
        let candidates = candidates(&cells, &[Some(())], &visible, [0.0; 3]);
        assert_eq!(candidates.len(), MAX_SHAPE);
        let mut sweep = Sweep::default();
        let mut seen = HashSet::new();
        for _ in 0..MAX_SHAPE.div_ceil(MAX_WORLD_READS - MAX_INSTANCES) {
            let mut frame = HashSet::new();
            let projected = sweep.sample(&candidates, |at| {
                assert!(frame.insert(at), "duplicate read in the same frame");
                seen.insert(at);
                true
            });
            assert_eq!(frame.len(), MAX_WORLD_READS);
            assert_eq!(projected.len(), MAX_INSTANCES);
            assert!(
                projected
                    .windows(2)
                    .all(|pair| pair[0].distance <= pair[1].distance)
            );
        }
        assert_eq!(seen.len(), MAX_SHAPE);
    }

    #[test]
    fn changing_visibility_and_level_cannot_reuse_old_ghosts() {
        let cells = [
            ([0; 3], 0),
            ([16, 0, 0], 0),
            ([64, 0, 0], 0),
            ([1, 0, 0], 1),
        ];
        let models = [Some(()), None];
        let first = candidates(
            &cells,
            &models,
            &HashSet::from([[0; 3], [64, 0, 0]]),
            [0.0; 3],
        );
        let second = candidates(&cells, &models, &HashSet::from([[16, 0, 0]]), [0.0; 3]);
        let mut preview = Preview::default();
        let current = LevelRef::with_generation(
            mod_api::WorldEpoch::new(1),
            mod_api::DimensionKey::OVERWORLD,
            1,
        );
        let next = LevelRef::with_generation(
            mod_api::WorldEpoch::new(1),
            mod_api::DimensionKey::OVERWORLD,
            2,
        );
        preview.sweep.for_level(current);
        assert_eq!(preview.sweep.sample(&first, |_| true)[0].at, [0; 3]);
        let mut read = Vec::new();
        assert!(
            preview
                .sweep
                .sample(&second, |at| {
                    read.push(at);
                    false
                })
                .is_empty()
        );
        assert_eq!(read, [[16, 0, 0]]);
        preview.sweep.next = 512;
        preview.sweep.for_level(next);
        assert_eq!(preview.sweep.next, 0);
        assert!(preview.sweep.retained.is_empty());
        preview.switch(None);
        assert!(preview.sweep.level.is_none());
    }

    #[test]
    fn old_background_result_cannot_reappear_after_changing_selection() {
        let mut p = Preview::default();
        p.switch(Some(Key {
            owner: (1, 2),
            placement: placement(),
        }));
        let old = p.serial;
        p.switch(None);
        p.result(
            old,
            Ok(Shape {
                cells: vec![],
                palette: vec![],
                sections: vec![],
            }),
        );
        assert!(p.loaded.is_none());
        assert_eq!(bounded([0u8; 3].as_slice(), 2), Err(Failure::TooLarge));
        assert_eq!(bounded([0u8; 3].as_slice(), 3).unwrap(), [0; 3]);
    }
}
