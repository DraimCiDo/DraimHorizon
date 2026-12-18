//! Read-only beta for a selected saved placement. No network, input injection or world edits.
use crate::{
    public_schematic_keys, schematic,
    schematic_places::{LayerMode, Placement},
};
use mod_api::{ClientHost, HudMode, ModelInstance, ModelRef, WorldDrawContext, WorldRenderView};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};

const MAX_COMPRESSED: usize = 8 * 1024 * 1024;
const MAX_SHAPE: usize = 4096;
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
    });
}

fn selected(host: &dyn ClientHost) -> Option<Key> {
    host.playing().then(|| selection(host)).flatten()
}

/// Command callbacks can run with the chat screen still open.
pub(crate) fn selection(host: &dyn ClientHost) -> Option<Key> {
    if !host.on("draimhorizon") {
        return None;
    }
    let player = host.local_player()?;
    let server = host.client_session().client_server()?.address?;
    let dimension = player.dimension(host)?;
    let owner = (player.uuid(), player.entity().epoch().get());
    let placement =
        public_schematic_keys::selected_placement(owner, &format!("{server}#{dimension}"))?;
    Some(Key { owner, placement })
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

fn read_shapes(directory: &Path, placement: &Placement) -> Result<Shape, Failure> {
    let (blueprint, directory) = read_blueprint(directory, placement)?;
    let layers = read_layers(&directory.join("schematic_layers"))?;
    prepare(blueprint, placement, layers, MAX_SHAPE)
}

/// Verification deliberately ignores the visual layer preference.
pub(crate) fn read_all(
    directory: &Path,
    placement: &Placement,
    max_blocks: usize,
) -> Result<Shape, Failure> {
    let (blueprint, _) = read_blueprint(directory, placement)?;
    prepare(blueprint, placement, (LayerMode::All, 0), max_blocks)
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
    for (index, entry) in fs::read_dir(schematics).map_err(|_| Failure::File)?.enumerate() {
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
pub(crate) fn validate_new_litematic(directory: &Path, placement: &Placement) -> Result<(), Failure> {
    if !litematic_name(&placement.file) {
        return Err(Failure::File);
    }
    let _ = schematic_directory(directory)?.ok_or(Failure::File)?;
    let (blueprint, _) = read_blueprint(directory, placement)?;
    if blueprint.format != "litematic" || blueprint.blocks.is_empty() {
        return Err(Failure::Invalid);
    }
    prepare(blueprint, placement, (LayerMode::All, 0), MAX_SHAPE).map(|_| ())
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
    Ok(Shape { cells, palette })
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
        let (tx, rx) = mpsc::sync_channel(1);
        let spawn = std::thread::Builder::new()
            .name("sunrise-ghost-read".into())
            .spawn(move || {
                let _ = tx.send((id, read_shapes(&path, &key.placement)));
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
    let Some((shape, models)) = update(|p| {
        if p.key.as_ref() != Some(&key) {
            return None;
        }
        let shape = Arc::clone(p.loaded.as_ref()?.as_ref().ok()?);
        (!p.models.is_empty()).then(|| (shape, p.models.clone()))
    }) else {
        return;
    };
    let visible: HashSet<_> = view.sections.iter().map(|s| s.origin).collect();
    let camera = view.camera_position();
    let mut candidates: Vec<_> = shape
        .cells
        .iter()
        .filter_map(|&(at, slot)| {
            let model = models.get(slot).copied().flatten()?;
            let distance = distance(at, camera);
            if distance > RANGE_SQUARED
                || !distance.is_finite()
                || !visible.contains(&at.map(|n| n.div_euclid(16) * 16))
            {
                return None;
            }
            Some((distance, at, model))
        })
        .collect();
    let nearest = |a: &(f64, [i32; 3], ModelRef), b: &(f64, [i32; 3], ModelRef)| {
        a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
    };
    if candidates.len() > MAX_WORLD_READS {
        candidates.select_nth_unstable_by(MAX_WORLD_READS, nearest);
        candidates.truncate(MAX_WORLD_READS);
    }
    candidates.sort_unstable_by(nearest);
    let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"]
        .map(|name| host.block_key(name));
    let mut chunks = HashMap::new();
    let mut batches: HashMap<ModelRef, Vec<ModelInstance>> = HashMap::new();
    // Bound actual world reads as well as geometry, even for an already fully built schematic.
    let mut drawn = 0;
    for (_, at, model) in candidates {
        let chunk = [at[0].div_euclid(16), at[2].div_euclid(16)];
        if !*chunks
            .entry(chunk)
            .or_insert_with(|| host.chunk(level, chunk).is_some())
        {
            continue;
        }
        let Some(existing) = level.block_state(host, at) else {
            continue;
        };
        if !air.contains(&Some(existing.block())) {
            continue;
        }
        batches
            .entry(model)
            .or_default()
            .push(ModelInstance::at(at.map(f64::from), u32::MAX).with_color(COLOR));
        drawn += 1;
        if drawn == MAX_INSTANCES {
            break;
        }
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
    update(|p| match (key, p.key.as_ref() == key, p.loaded.as_ref()) {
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
                "Превышен лимит бета-проекции: 4096 блоков или размер файла.",
                "Preview beta limit exceeded: 4096 blocks or file size.",
            )
            .into(),
        (_, true, Some(Err(_))) => l
            .text(
                "Не удалось прочитать файл схемы или настройку слоёв.",
                "Could not read the schematic or layer preference.",
            )
            .into(),
        _ => l.text("Читается схема…", "Reading schematic…").into(),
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
            "sunrise-local-litematic-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        ));
        fs::create_dir_all(root.join("schematics")).unwrap();
        let data = root.join("schematics");
        use crate::writer::{Metadata, Region, State};
        let mut region = Region::new("One", [0; 3], [1; 3]).unwrap();
        region.set(0, 0, 0, &State { name: "minecraft:stone".into(), properties: BTreeMap::new() });
        let bytes = crate::writer::write(
            &Metadata { name: "Fixture".into(), author: "".into(), description: "".into(),
                data_version: 3953, time_ms: 0 },
            &[region],
        );
        fs::write(data.join("test.LITEMATIC"), &bytes).unwrap();
        fs::write(data.join("corrupt.litematic"), [1, 2, 3]).unwrap();
        fs::write(data.join("other.nbt"), &bytes).unwrap();
        fs::create_dir(data.join("directory.litematic")).unwrap();
        fs::write(root.join("outside.litematic"), &bytes).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("outside.litematic"), data.join("escape.litematic")).unwrap();

        assert_eq!(litematic_names(&root).unwrap(), ["corrupt.litematic", "test.LITEMATIC"]);
        let mut p = placement();
        p.file = "test.LITEMATIC".into();
        assert_eq!(validate_new_litematic(&root, &p), Ok(()));
        assert_eq!(read_all(&root, &p, MAX_SHAPE).unwrap().cells[0].0, p.origin);
        p.file = "corrupt.litematic".into();
        assert_eq!(validate_new_litematic(&root, &p), Err(Failure::Invalid));
        p.file = "escape.litematic".into();
        assert_eq!(validate_new_litematic(&root, &p), Err(Failure::File));
        p.file = "../outside.litematic".into();
        assert_eq!(validate_new_litematic(&root, &p), Err(Failure::File));
        fs::remove_dir_all(root).unwrap();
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
            }),
        );
        assert!(p.loaded.is_none());
        assert_eq!(bounded([0u8; 3].as_slice(), 2), Err(Failure::TooLarge));
        assert_eq!(bounded([0u8; 3].as_slice(), 3).unwrap(), [0; 3]);
    }
}
