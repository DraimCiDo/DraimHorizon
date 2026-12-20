//! Explicit block-only local capture from owned client chunk snapshots. Never loads or edits a world.
use crate::{language::Language, schematic, schematic_places, selection, writer};
use mod_api::{
    BlockState, ChunkSnapshot, ClientHost, HudMode, LevelRef, Text, WorldDepth, WorldDrawContext,
    WorldLine, WorldRenderView,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
type Pos = [i32; 3];
type Chunk = [i32; 2];
const CELLS: usize = 32_768;
const CHUNKS: usize = 16;
const SAMPLE_PER_TICK: usize = 512;
const BUDGET: Duration = Duration::from_millis(2);
const RANGE: f64 = 64.0;
const WORLD: u32 = 29_999_984;

#[derive(Clone, Debug, Eq, PartialEq)]
enum Place {
    Local(String),
    Remote(String),
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct World {
    place: Place,
    account: u128,
    level: LevelRef,
    dimension: String,
    epoch: u64,
}
fn world(host: &dyn ClientHost) -> Option<World> {
    if !host.on("draimhorizon") {
        return None;
    }
    let p = host.local_player()?;
    let server = host.client_session().client_server()?;
    let place = if server.integrated_local {
        Place::Local(server.save_folder.filter(|s| !s.is_empty())?.to_owned())
    } else {
        Place::Remote(
            server
                .address
                .filter(|s| !s.is_empty())?
                .to_ascii_lowercase(),
        )
    };
    Some(World {
        place,
        account: p.uuid(),
        level: p.level(host)?,
        dimension: p.dimension(host)?.to_string(),
        epoch: p.entity().epoch().get(),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Error {
    World,
    Busy,
    Corner,
    Size,
    Range,
    Unloaded,
    Height,
    State,
    Empty,
    Name,
    Exists,
    Disk,
    Cancelled,
    Usage,
}
impl Error {
    fn text(self, l: Language) -> &'static str {
        match self {
            Self::World => l.text("Сначала войдите в мир.", "Join a world first."),
            Self::Busy => l.text("Захват уже выполняется.", "Capture is already running."),
            Self::Corner => l.text("Отметьте оба угла или укажите три целых координаты.", "Mark both corners or enter three integer coordinates."),
            Self::Size => l.text("Максимум 32 768 ячеек в 16 загруженных чанках.", "Limit: 32,768 cells in 16 loaded chunks."),
            Self::Range => l.text("Координаты вне допустимой области захвата.", "Coordinates are outside the supported capture area."),
            Self::Unloaded => l.text("Часть выделения не загружена. Файл не создан.", "Part of the selection is not loaded. No file was created."),
            Self::Height => l.text("Выделение выходит за высоту мира.", "The selection lies outside the world's height."),
            Self::State => l.text("Состояние блока не удалось сохранить. Файл не создан.", "A block state could not be saved. No file was created."),
            Self::Empty => l.text("В выделении нет сохраняемых блоков.", "The selection contains no capturable blocks."),
            Self::Name => l.text("Имя: до 48 букв A–Z, цифр, '-' или '_', без расширения.", "Use up to 48 ASCII letters, digits, '-' or '_', without an extension."),
            Self::Exists => l.text("Схема с таким именем уже есть. Она не изменена.", "That schematic already exists and was not changed."),
            Self::Disk => l.text("Не удалось записать схему в папку мода.", "Could not write the schematic in the mod's folder."),
            Self::Cancelled => l.text("Захват отменён. Файл не создан.", "Capture cancelled. No file was created."),
            Self::Usage => l.text("/horizonselection corner1|corner2 [x y z], add [x y z], clear, save [имя], status", "/horizonselection corner1|corner2 [x y z], add [x y z], clear, save [name], status"),
        }
    }
}

#[derive(Clone, Debug)]
struct Region {
    name: String,
    lo: Pos,
    hi: Pos,
    size: Pos,
    cells: usize,
}
impl Region {
    fn at(&self, n: usize) -> (Pos, Pos) {
        let [sx, _, sz] = self.size.map(|v| v as usize);
        let rel = [
            (n % sx) as i32,
            (n / (sx * sz)) as i32,
            ((n / sx) % sz) as i32,
        ];
        (rel, std::array::from_fn(|i| rel[i] + self.lo[i]))
    }
    fn chunks(&self) -> impl Iterator<Item = Chunk> + '_ {
        let [x0, z0] = chunk(self.lo);
        let [x1, z1] = chunk(self.hi);
        (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| [x, z]))
    }
}

#[derive(Clone, Debug)]
struct Plan {
    base: Pos,
    regions: Vec<Region>,
    chunks: BTreeSet<Chunk>,
    cells: usize,
}
fn plan(selection: &selection::Selection, corners: [bool; 2]) -> Result<Plan, Error> {
    if !corners.into_iter().all(|c| c) {
        return Err(Error::Corner);
    }
    let (base, top) = selection.enclosing().ok_or(Error::Corner)?;
    if !valid_position(base) || !valid_position(top) {
        return Err(Error::Range);
    }
    if (0..3).any(|i| i64::from(top[i]) - i64::from(base[i]) > 4096) {
        return Err(Error::Size);
    }
    let mut plan = Plan {
        base,
        regions: Vec::new(),
        chunks: BTreeSet::new(),
        cells: 0,
    };
    for b in selection.boxes() {
        let (lo, hi) = b.bounds().ok_or(Error::Corner)?;
        let size = std::array::from_fn(|i| hi[i] - lo[i] + 1);
        if size.iter().any(|&v| v as u32 > schematic::MAX_SIDE) {
            return Err(Error::Size);
        }
        let cells = size.iter().map(|&v| v as usize).product();
        plan.cells += cells;
        if plan.cells > CELLS {
            return Err(Error::Size);
        }
        let region = Region {
            name: b.name.clone(),
            lo,
            hi,
            size,
            cells,
        };
        for chunk in region.chunks() {
            plan.chunks.insert(chunk);
            if plan.chunks.len() > CHUNKS {
                return Err(Error::Size);
            }
        }
        plan.regions.push(region);
    }
    Ok(plan)
}
fn chunk(at: Pos) -> Chunk {
    [at[0].div_euclid(16), at[2].div_euclid(16)]
}
fn valid_position([x, y, z]: Pos) -> bool {
    x.unsigned_abs() <= WORLD && z.unsigned_abs() <= WORLD && y.unsigned_abs() <= 2048
}
fn position(host: &dyn ClientHost, words: &[&str]) -> Result<Pos, Error> {
    let at = match words {
        [] => {
            if let Some(hit) = host.raycast(6.0) {
                [hit.block_x, hit.block_y, hit.block_z]
            } else {
                let at = host
                    .local_player()
                    .and_then(|p| p.entity().position(host))
                    .ok_or(Error::Corner)?;
                if at
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > f64::from(WORLD) + 1.0)
                {
                    return Err(Error::Range);
                }
                at.map(|v| v.floor() as i32)
            }
        }
        [x, y, z] => [x.parse::<i32>(), y.parse(), z.parse()]
            .map(|v| v.map_err(|_| Error::Corner))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| Error::Corner)?,
        _ => return Err(Error::Corner),
    };
    valid_position(at).then_some(at).ok_or(Error::Range)
}

fn collect_loaded<T>(
    chunks: &BTreeSet<Chunk>,
    mut read: impl FnMut(Chunk) -> Option<T>,
) -> Result<BTreeMap<Chunk, T>, Error> {
    chunks
        .iter()
        .map(|&at| read(at).map(|value| (at, value)).ok_or(Error::Unloaded))
        .collect()
}
fn snapshot(
    host: &dyn ClientHost,
    world: &World,
    plan: &Plan,
) -> Result<BTreeMap<Chunk, ChunkSnapshot>, Error> {
    let chunks = collect_loaded(&plan.chunks, |at| {
        host.chunk(world.level, at)
            .and_then(|c| c.snapshot(host))
            .filter(|s| s.pos() == at)
    })?;
    for region in &plan.regions {
        for at in region.chunks() {
            let snap = &chunks[&at];
            let end = snap
                .min_y()
                .checked_add(snap.height())
                .ok_or(Error::Height)?;
            if snap.height() <= 0 || region.lo[1] < snap.min_y() || region.hi[1] >= end {
                return Err(Error::Height);
            }
        }
    }
    Ok(chunks)
}

#[derive(Default)]
struct Capture {
    owner: Option<World>,
    serial: u64,
    selection: selection::Selection,
    corners: [bool; 2],
    scan: Option<Scan>,
    writing: Option<mpsc::Receiver<(u64, Result<Staged, Error>)>>,
}
static CAPTURE: Mutex<Option<Capture>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut Capture) -> T) -> T {
    f(CAPTURE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Capture::default))
}
impl Capture {
    fn observe(&mut self, world: Option<World>) {
        if self.owner != world {
            self.clear();
            self.owner = world;
        }
    }
    fn clear(&mut self) {
        self.serial = self.serial.wrapping_add(1);
        self.selection.clear();
        self.corners = [false; 2];
        self.scan = None;
    }
    fn current(&self, owner: Option<&World>, serial: u64) -> bool {
        owner.is_some() && self.owner.as_ref() == owner && self.serial == serial
    }
}
pub(crate) fn reset() {
    state(|s| {
        s.clear();
        s.owner = None;
    });
}

/// A registry/resource reload invalidates a job, not the user's saved selection corners.
pub(crate) fn reload() {
    state(|s| {
        s.serial = s.serial.wrapping_add(1);
        s.scan = None;
    });
}

struct Scan {
    serial: u64,
    name: String,
    data: PathBuf,
    data_version: i32,
    regions: Vec<writer::Region>,
    plan: Plan,
    chunks: BTreeMap<Chunk, ChunkSnapshot>,
    states: HashMap<BlockState, writer::State>,
    region: usize,
    cursor: usize,
    visited: usize,
}
impl Scan {
    fn read(&mut self, host: &dyn ClientHost) -> Result<bool, Error> {
        let now = Instant::now();
        for n in 0..SAMPLE_PER_TICK {
            let Some(r) = self.plan.regions.get(self.region) else {
                return Ok(true);
            };
            let (rel, pos) = r.at(self.cursor);
            let block = self.chunks[&chunk(pos)]
                .block_state(
                    pos[0].rem_euclid(16) as u8,
                    pos[1],
                    pos[2].rem_euclid(16) as u8,
                )
                .ok_or(Error::State)?;
            let state = match self.states.entry(block) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let desc = host.block_state_string(block).ok_or(Error::State)?;
                    let parsed = schematic::BlockState::parse(&desc).map_err(|_| Error::State)?;
                    e.insert(if parsed.air() {
                        writer::State::air()
                    } else {
                        writer::State {
                            name: parsed.name,
                            properties: parsed.properties,
                        }
                    })
                }
            };
            if state.name != "minecraft:air" {
                self.regions[self.region].set(rel[0], rel[1], rel[2], state);
            }
            self.cursor += 1;
            self.visited += 1;
            if self.cursor == r.cells {
                self.cursor = 0;
                self.region += 1;
            }
            if n % 32 == 31 && now.elapsed() >= BUDGET {
                break;
            }
        }
        Ok(self.region == self.plan.regions.len())
    }
}

fn data_folder(host: &dyn ClientHost) -> PathBuf {
    crate::data_storage::settings_data_dir(|| {
        host.instance_dir()
            .join("sunrise-mods/.sunrise-mod-data/draimhorizon")
    })
}
fn time_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
fn clean_name(name: &str) -> Result<String, Error> {
    if name.is_empty()
        || name.len() > 48
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(Error::Name);
    }
    let upper = name.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "NUL" | "PRN" | "AUX")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit())
    {
        return Err(Error::Name);
    }
    Ok(format!("{name}.litematic"))
}

fn start(host: &dyn ClientHost, owner: &World, name: String) -> Result<(), Error> {
    let (serial, plan) = state(|s| {
        if s.scan.is_some() || s.writing.is_some() {
            return Err(Error::Busy);
        }
        Ok((s.serial, plan(&s.selection, s.corners)?))
    })?;
    let chunks = snapshot(host, owner, &plan)?;
    let regions = plan
        .regions
        .iter()
        .map(|r| {
            writer::Region::new(
                &r.name,
                std::array::from_fn(|i| r.lo[i] - plan.base[i]),
                r.size,
            )
            .ok_or(Error::Size)
        })
        .collect::<Result<_, _>>()?;
    let observed = world(host);
    let data = data_folder(host);
    let data_version = host.server_data_version();
    state(|s| {
        if observed.as_ref() != Some(owner) || !s.current(observed.as_ref(), serial) {
            return Err(Error::Cancelled);
        }
        s.scan = Some(Scan {
            serial,
            name,
            data,
            data_version,
            regions,
            plan,
            chunks,
            states: HashMap::new(),
            region: 0,
            cursor: 0,
            visited: 0,
        });
        Ok(())
    })
}

struct Staged {
    temp: PathBuf,
    directory: PathBuf,
    name: String,
}
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temp);
    }
}
impl Staged {
    fn finish(self) -> Result<String, Error> {
        if self.directory.canonicalize().ok().as_ref() != Some(&self.directory) {
            return Err(Error::Disk);
        }
        fs::hard_link(&self.temp, self.directory.join(&self.name)).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                Error::Exists
            } else {
                Error::Disk
            }
        })?;
        Ok(self.name.clone())
    }
}
fn stage(
    data: &Path,
    name: String,
    data_version: i32,
    regions: Vec<writer::Region>,
    serial: u64,
) -> Result<Staged, Error> {
    if regions.iter().all(|r| r.blocks() == 0) {
        return Err(Error::Empty);
    }
    let meta = writer::Metadata {
        name: name.clone(),
        author: "DraimHorizon".into(),
        description: String::new(),
        time_ms: time_seconds().min((i64::MAX / 1000) as u64) as i64 * 1000,
        data_version,
    };
    let bytes = writer::write(&meta, &regions);
    // Round-trip through the same bounded importer before emitting a file.
    schematic::decode(&bytes).map_err(|_| Error::State)?;
    fs::create_dir_all(data).map_err(|_| Error::Disk)?;
    let data = data.canonicalize().map_err(|_| Error::Disk)?;
    let dir = data.join("schematics");
    match fs::create_dir(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(Error::Disk),
    }
    let directory = dir.canonicalize().map_err(|_| Error::Disk)?;
    if directory != dir || !directory.is_dir() {
        return Err(Error::Disk);
    }
    match fs::symlink_metadata(directory.join(&name)) {
        Ok(_) => return Err(Error::Exists),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(Error::Disk),
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp = directory.join(format!(
        ".capture-{}-{nanos}-{serial}.part",
        std::process::id()
    ));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|_| Error::Disk)?;
    let stage = Staged {
        temp,
        directory,
        name,
    };
    let mut gzip = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    gzip.write_all(&bytes).map_err(|_| Error::Disk)?;
    let file: File = gzip.finish().map_err(|_| Error::Disk)?;
    if file.metadata().map_err(|_| Error::Disk)?.len() > 8 * 1024 * 1024 {
        return Err(Error::Size);
    }
    file.sync_all().map_err(|_| Error::Disk)?;
    Ok(stage)
}
fn tell(host: &mut dyn ClientHost, result: Result<String, Error>) -> Option<i32> {
    let l = crate::public_chat::settings(host).language;
    let message = result.unwrap_or_else(|e| e.text(l).into());
    let _ = host.chat_line(Text::literal(message));
    Some(1)
}
pub(crate) fn tick(host: &mut dyn ClientHost) {
    let current = world(host);
    let (scan, written) = state(|s| {
        s.observe(current.clone());
        let mut done = None;
        if let Some(rx) = &s.writing {
            match rx.try_recv() {
                Ok((serial, staged)) => {
                    if s.current(current.as_ref(), serial) {
                        done = Some((serial, staged));
                    }
                    s.writing = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => s.writing = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        (s.scan.take(), done)
    });
    let l = crate::public_chat::settings(host).language;
    if let Some((serial, staged)) = written {
        let latest = world(host);
        let result = state(|s| {
            s.current(latest.as_ref(), serial)
                .then(|| staged.and_then(Staged::finish))
        });
        if let Some(result) = result {
            let _ = tell(
                host,
                result.map(|name| {
                    format!("{} {name}", l.text("Схема сохранена:", "Schematic saved:"))
                }),
            );
        }
    }
    let Some(mut scan) = scan else {
        return;
    };
    let done = scan.read(host);
    let latest = world(host);
    if !state(|s| s.current(latest.as_ref(), scan.serial)) {
        return;
    }
    match done {
        Err(e) => {
            let _ = tell(host, Err(e));
        }
        Ok(false) => state(|s| s.scan = Some(scan)),
        Ok(true) => {
            let serial = scan.serial;
            let (tx, rx) = mpsc::sync_channel(1);
            let result = std::thread::Builder::new()
                .name("sunrise-capture-write".into())
                .spawn(move || {
                    let _ = tx.send((
                        serial,
                        stage(
                            &scan.data,
                            scan.name,
                            scan.data_version,
                            scan.regions,
                            serial,
                        ),
                    ));
                });
            if result.is_ok() {
                state(|s| s.writing = Some(rx));
            } else {
                let _ = tell(host, Err(Error::Disk));
            }
        }
    }
}

pub(crate) fn command(
    host: &mut dyn ClientHost,
    invocation: &mod_api::CommandInvocation,
) -> Option<i32> {
    let words = invocation
        .arguments
        .iter()
        .find_map(|arg| match &arg.value {
            mod_api::CommandArgumentValue::String(text) if arg.name == "args" => {
                Some(text.as_str())
            }
            _ => None,
        })
        .unwrap_or("");
    run_local(host, words)
}

pub(crate) fn run_local(host: &mut dyn ClientHost, words: &str) -> Option<i32> {
    let l = crate::public_chat::settings(host).language;
    let Some(owner) = world(host) else {
        return tell(host, Err(Error::World));
    };
    if words.len() > 128 {
        return tell(host, Err(Error::Usage));
    }
    let words: Vec<_> = words.split_ascii_whitespace().collect();
    state(|s| s.observe(Some(owner.clone())));
    let result = match words.as_slice() {
        ["corner1" | "corner2" | "add", tail @ ..] => position(host, tail).and_then(|at| {
            let snap = host
                .chunk(owner.level, chunk(at))
                .and_then(|c| c.snapshot(host))
                .ok_or(Error::Unloaded)?;
            if snap
                .block_state(
                    at[0].rem_euclid(16) as u8,
                    at[1],
                    at[2].rem_euclid(16) as u8,
                )
                .is_none()
            {
                return Err(Error::Height);
            }
            state(|s| {
                if s.scan.is_some() || s.writing.is_some() {
                    return Err(Error::Busy);
                }
                if words[0] == "add" {
                    if !s.selection.is_empty() && s.corners != [true; 2] {
                        return Err(Error::Corner);
                    }
                    s.selection.new_box(at, "Region").ok_or(Error::Size)?;
                    s.corners = [true; 2];
                } else {
                    let first = words[0] == "corner1";
                    s.selection.set_corner(
                        if first {
                            selection::Corner::One
                        } else {
                            selection::Corner::Two
                        },
                        at,
                    );
                    s.corners[usize::from(!first)] = true;
                }
                Ok(format!(
                    "{} {} {} {}",
                    l.text("Отмечено:", "Marked:"),
                    at[0],
                    at[1],
                    at[2]
                ))
            })
        }),
        ["clear"] => {
            state(Capture::clear);
            Ok(l.text(
                "Выделение очищено. Незавершённый захват отменён.",
                "Selection cleared. Any unfinished capture was cancelled.",
            )
            .into())
        }
        ["status"] => state(|s| {
            if let Some(scan) = &s.scan {
                Ok(format!(
                    "{} {}/{}",
                    l.text("Чтение:", "Reading:"),
                    scan.visited,
                    scan.plan.cells
                ))
            } else if s.writing.is_some() {
                Ok(l.text("Запись…", "Writing…").into())
            } else {
                plan(&s.selection, s.corners).map(|p| {
                    format!(
                        "{} {} · {} {}",
                        p.cells,
                        l.text("ячеек", "cells"),
                        p.regions.len(),
                        l.text("рег.", "regions")
                    )
                })
            }
        }),
        ["save"] | ["save", _] => {
            let name = words.get(1).map_or_else(
                || format!("selection-{}", schematic_places::file_stamp(time_seconds())),
                |&n| n.into(),
            );
            clean_name(&name)
                .and_then(|name| start(host, &owner, name))
                .map(|()| {
                    l.text("Читаю загруженные блоки…", "Reading loaded blocks…")
                        .into()
                })
        }
        _ => Err(Error::Usage),
    };
    tell(host, result)
}
pub(crate) fn submit(
    host: &dyn ClientHost,
    view: &WorldRenderView<'_>,
    draw: &mut dyn WorldDrawContext,
) {
    if host.hud_mode() != HudMode::AllVisible {
        return;
    }
    let Some(owner) = world(host) else {
        return;
    };
    if owner.dimension != view.camera.dimension {
        return;
    }
    let plan = state(|s| {
        (s.owner.as_ref() == Some(&owner))
            .then(|| plan(&s.selection, s.corners).ok())
            .flatten()
    });
    let Some(plan) = plan else {
        return;
    };
    let eye = view.camera_position();
    let mut lines = Vec::new();
    for r in plan.regions {
        let (lo, hi) = (r.lo.map(f64::from), r.hi.map(|v| f64::from(v) + 1.0));
        if (0..3).any(|i| !eye[i].is_finite() || eye[i] < lo[i] - RANGE || eye[i] > hi[i] + RANGE) {
            continue;
        }
        if r.chunks().any(|at| host.chunk(owner.level, at).is_none()) {
            continue;
        }
        for axis in 0..3 {
            for a in [false, true] {
                for b in [false, true] {
                    let mut from = lo;
                    let j = (axis + 1) % 3;
                    let k = (axis + 2) % 3;
                    if a {
                        from[j] = hi[j];
                    }
                    if b {
                        from[k] = hi[k];
                    }
                    let mut to = from;
                    to[axis] = hi[axis];
                    lines.push(WorldLine::new(
                        from,
                        to,
                        0xff60_e0ff,
                        2.0,
                        WorldDepth::Tested,
                    ));
                }
            }
        }
    }
    if !lines.is_empty() {
        let _ = draw.lines(&lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn select(a: Pos, b: Pos) -> selection::Selection {
        let mut out = selection::Selection::default();
        out.set_corner(selection::Corner::One, a);
        out.set_corner(selection::Corner::Two, b);
        out
    }

    #[test]
    fn reversed_negative_corners_keep_the_old_origin_and_xzy_order() {
        let selection = select([0, 65, 16], [-2, 64, 15]);
        assert_eq!(plan(&selection, [true, false]).unwrap_err(), Error::Corner);
        let plan = plan(&selection, [true; 2]).unwrap();
        assert_eq!(plan.base, [-2, 64, 15]);
        assert_eq!(plan.cells, 12);
        assert_eq!(
            plan.chunks,
            BTreeSet::from([[-1, 0], [-1, 1], [0, 0], [0, 1]])
        );
        assert_eq!(plan.regions[0].at(4), ([1, 0, 1], [-1, 64, 16]));
        assert_eq!(plan.regions[0].at(11), ([2, 1, 1], [0, 65, 16]));
    }

    #[test]
    fn rejects_missing_chunks_oversize_or_invalid_paths_without_substitution() {
        let plan1 = plan(&select([-1, 1, 0], [0, 1, 0]), [true; 2]).unwrap();
        assert_eq!(
            collect_loaded(&plan1.chunks, |at| (at == [-1, 0]).then_some(4)),
            Err(Error::Unloaded)
        );
        assert_eq!(
            plan(&select([0, 0, 0], [255, 255, 255]), [true; 2]).unwrap_err(),
            Error::Size
        );
        assert_eq!(
            plan(&select([0, 0, 0], [256, 0, 0]), [true; 2]).unwrap_err(),
            Error::Size
        );
        assert!(!valid_position([i32::MIN, 0, 0]));
        for invalid in [
            "", "..", "foo/bar", "a\\b", "abc.txt", "NUL", "lPt1", "bad name",
        ] {
            assert_eq!(clean_name(invalid), Err(Error::Name), "{invalid}");
        }
        assert_eq!(clean_name("House-1").unwrap(), "House-1.litematic");
    }

    #[test]
    fn identity_change_or_cancel_cannot_commit_an_old_snapshot() {
        let owner = World {
            place: Place::Remote("example.net".into()),
            account: 1,
            dimension: "minecraft:overworld".into(),
            epoch: 5,
            level: LevelRef::new(
                mod_api::WorldEpoch::new(5),
                mod_api::DimensionKey::OVERWORLD,
            ),
        };
        let variations = [
            World {
                place: Place::Remote("other.net".into()),
                ..owner.clone()
            },
            World {
                account: 2,
                ..owner.clone()
            },
            World {
                dimension: "minecraft:the_nether".into(),
                ..owner.clone()
            },
            World {
                epoch: 6,
                ..owner.clone()
            },
        ];
        for next in variations {
            let mut s = Capture::default();
            s.observe(Some(owner.clone()));
            let token = s.serial;
            assert!(s.current(Some(&owner), token));
            assert!(!s.current(Some(&next), token));
            s.observe(Some(next.clone()));
            assert!(!s.current(Some(&next), token));
            let token = s.serial;
            s.clear();
            assert!(!s.current(Some(&next), token));
        }
    }

    fn demo_region() -> writer::Region {
        let mut r = writer::Region::new("Box", [0; 3], [2, 1, 1]).unwrap();
        r.set(
            1,
            0,
            0,
            &writer::State {
                name: "minecraft:oak_stairs".into(),
                properties: BTreeMap::from([("facing".into(), "west".into())]),
            },
        );
        r
    }

    #[test]
    fn writes_importable_gzip_without_overwriting_even_if_the_name_appears_later() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let data =
            std::env::temp_dir().join(format!("draim-capture-test-{}-{nanos}", std::process::id()));
        fs::create_dir(&data).unwrap();
        let name = clean_name("tiny").unwrap();
        let staged = stage(&data, name.clone(), 42, vec![demo_region()], 1).unwrap();
        let blocked = stage(&data, name.clone(), 42, vec![demo_region()], 2).unwrap();
        let temp = blocked.temp.clone();
        let path = data.join("schematics").join(&name);
        assert!(!path.exists());
        assert_eq!(staged.finish().unwrap(), name);
        assert_eq!(blocked.finish(), Err(Error::Exists));
        assert!(!temp.exists());
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(File::open(&path).unwrap())
            .read_to_end(&mut bytes)
            .unwrap();
        let shape = schematic::decode(&bytes).unwrap();
        assert_eq!(shape.data_version, 42);
        assert_eq!(
            shape.blocks,
            vec![(
                [1, 0, 0],
                schematic::BlockState::parse("oak_stairs[facing=west]").unwrap()
            )]
        );
        fs::remove_file(path).unwrap();
        fs::remove_dir(data.join("schematics")).unwrap();
        fs::remove_dir(data).unwrap();
    }
}
