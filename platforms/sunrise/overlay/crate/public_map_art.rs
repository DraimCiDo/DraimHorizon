//! Explicit local image-to-schematic export. Never opens a map, places blocks or uses the network.
use crate::{language::Language, map_art as art, schematic, writer};
use mod_api::{ClientHost, HostBlockStates as _, LevelRef, Text};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
    time::{SystemTime, UNIX_EPOCH},
};

const IMPORT: &str = "map-art-images";
const EXPORT: &str = "map-art-drafts";
const MOD: &str = "draimhorizon";
const MAX_FILE: usize = 8 * 1024 * 1024;
const MAX_SIDE: usize = 4096;
const MAX_PIXELS: usize = 4 * 1024 * 1024;
const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Error {
    Usage,
    Name,
    Folder,
    File,
    Size,
    Image,
    Palette,
    Plan,
    Exists,
    Disk,
    Busy,
    World,
}
impl Error {
    fn message(self, l: Language) -> &'static str {
        let (ru, en) = match self {
            Self::Usage => (
                "/horizonmapart folders | generate <файл.png|jpg|jpeg> | cancel",
                "/horizonmapart folders | generate <file.png|jpg|jpeg> | cancel",
            ),
            Self::Name => (
                "Укажите только имя PNG/JPEG: до 48 букв A–Z, цифр, '-' или '_'.",
                "Use a PNG/JPEG basename: up to 48 ASCII letters, digits, '-' or '_'.",
            ),
            Self::Folder => (
                "Папки недоступны. Создайте их: /horizonmapart folders. Ссылки не поддерживаются.",
                "Folders unavailable. Use /horizonmapart folders to create them. Links are not supported.",
            ),
            Self::File => (
                "Файл не найден в папке импорта или не является обычным файлом.",
                "Image not found in the import folder or not a regular file.",
            ),
            Self::Size => (
                "Изображение слишком велико: до 8 МиБ, 4096 пикселей по стороне и 4 194 304 пикселей всего.",
                "Image too large: 8 MiB, 4096 pixels per side, and 4,194,304 pixels total.",
            ),
            Self::Image => (
                "Не удалось прочитать статичное изображение PNG или JPEG.",
                "Could not read a still PNG or JPEG image.",
            ),
            Self::Palette => (
                "Клиент не предоставил цвета ковров или состояние основания.",
                "The client did not supply the carpet colors or floor state.",
            ),
            Self::Plan => (
                "Не удалось создать совместимый черновик схемы.",
                "Could not create a compatible schematic draft.",
            ),
            Self::Exists => (
                "Черновик с таким именем уже есть. Он не изменён.",
                "A draft with that name already exists and was not changed.",
            ),
            Self::Disk => (
                "Не удалось сохранить черновик в папке мода.",
                "Could not save the draft in the mod's folder.",
            ),
            Self::Busy => (
                "Обработка уже выполняется.",
                "An image is already being processed.",
            ),
            Self::World => (
                "Войдите в мир с включённым DraimHorizon.",
                "Join a world with DraimHorizon enabled.",
            ),
        };
        l.text(ru, en)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Format {
    Png,
    Jpeg,
}
#[derive(Clone, Debug)]
struct Input<'a> {
    basename: &'a str,
    stem: &'a str,
    format: Format,
}
fn input(basename: &str) -> Result<Input<'_>, Error> {
    let (stem, extension) = basename.rsplit_once('.').ok_or(Error::Name)?;
    let bad = stem.is_empty()
        || stem.len() > 48
        || !stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'));
    if bad {
        return Err(Error::Name);
    }
    let upper = stem.to_ascii_uppercase();
    let device = matches!(upper.as_str(), "CON" | "NUL" | "PRN" | "AUX")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit());
    if device {
        return Err(Error::Name);
    }
    let format = match extension.to_ascii_lowercase().as_str() {
        "png" => Format::Png,
        "jpg" | "jpeg" => Format::Jpeg,
        _ => return Err(Error::Name),
    };
    Ok(Input {
        basename,
        stem,
        format,
    })
}

fn dir(path: &Path) -> Result<PathBuf, Error> {
    if !fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) {
        return Err(Error::Folder);
    }
    path.canonicalize().map_err(|_| Error::Folder)
}
fn child(parent: &Path, name: &str, create: bool) -> Result<PathBuf, Error> {
    let path = parent.join(name);
    if create {
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(Error::Folder),
        }
    }
    let resolved = dir(&path)?;
    if resolved != path {
        return Err(Error::Folder);
    }
    Ok(resolved)
}
fn folders(config: &Path, create: bool) -> Result<(PathBuf, PathBuf), Error> {
    // Config is the one root supplied by the host, never a path from the command.
    let parent = config.parent().ok_or(Error::Folder)?;
    let parent = dir(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })?;
    let name = config
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(Error::Folder)?;
    let config = child(&parent, name, create)?;
    let root = child(&config, MOD, create)?;
    Ok((child(&root, IMPORT, create)?, child(&root, EXPORT, create)?))
}

fn regular(path: &Path) -> Result<Metadata, Error> {
    let meta = fs::symlink_metadata(path).map_err(|_| Error::File)?;
    if !meta.is_file() {
        return Err(Error::File);
    }
    Ok(meta)
}
#[cfg(unix)]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}
#[cfg(not(unix))]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    // Portable consistency check in addition to the canonical path/symlink checks.
    a.len() == b.len()
        && a.created().ok() == b.created().ok()
        && a.modified().ok() == b.modified().ok()
}
fn read_import(root: &Path, input: &Input<'_>) -> Result<Vec<u8>, Error> {
    let path = root.join(input.basename);
    let before = regular(&path)?;
    if before.len() > MAX_FILE as u64 {
        return Err(Error::Size);
    }
    if path.canonicalize().ok().as_ref() != Some(&path) {
        return Err(Error::File);
    }
    let file = File::open(&path).map_err(|_| Error::File)?;
    let opened = file.metadata().map_err(|_| Error::File)?;
    if !opened.is_file()
        || !same_file(&before, &opened)
        || !same_file(&opened, &regular(&path)?)
        || path.canonicalize().ok().as_ref() != Some(&path)
    {
        return Err(Error::File);
    }
    let mut bytes = Vec::new();
    file.take((MAX_FILE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::File)?;
    if bytes.len() > MAX_FILE {
        return Err(Error::Size);
    }
    Ok(bytes)
}

fn pixels([w, h]: [usize; 2]) -> Result<usize, Error> {
    if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
        return Err(Error::Size);
    }
    w.checked_mul(h)
        .filter(|n| *n <= MAX_PIXELS)
        .ok_or(Error::Size)
}
fn rgba(raw: &[u8], count: usize, channels: usize) -> Result<Vec<u8>, Error> {
    if !(1..=4).contains(&channels) || raw.len() != count * channels {
        return Err(Error::Image);
    }
    let mut output = Vec::with_capacity(count * 4);
    for p in raw.chunks_exact(channels) {
        let c = match channels {
            1 => [p[0], p[0], p[0], 255],
            2 => [p[0], p[0], p[0], p[1]],
            3 => [p[0], p[1], p[2], 255],
            4 => [p[0], p[1], p[2], p[3]],
            _ => return Err(Error::Image),
        };
        output.extend_from_slice(&c);
    }
    Ok(output)
}
fn decode(bytes: &[u8], format: Format) -> Result<([usize; 2], Vec<u8>), Error> {
    if bytes.len() > MAX_FILE {
        return Err(Error::Size);
    }
    match format {
        Format::Png => {
            if !bytes.starts_with(PNG_MAGIC) || bytes.get(8..16) != Some(b"\0\0\0\rIHDR") {
                return Err(Error::Image);
            }
            let size = |i| {
                bytes
                    .get(i..i + 4)
                    .and_then(|b| b.try_into().ok())
                    .map(u32::from_be_bytes)
                    .map(|v| v as usize)
                    .ok_or(Error::Image)
            };
            let dim = [size(16)?, size(20)?];
            let count = pixels(dim)?;
            let mut decoder = png::Decoder::new_with_limits(
                Cursor::new(bytes),
                png::Limits {
                    bytes: 32 * 1024 * 1024,
                },
            );
            decoder
                .set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
            decoder.set_ignore_text_chunk(true);
            decoder.set_ignore_iccp_chunk(true);
            let mut reader = decoder.read_info().map_err(|_| Error::Image)?;
            if reader.info().animation_control().is_some()
                || [reader.info().width as usize, reader.info().height as usize] != dim
            {
                return Err(Error::Image);
            }
            let len = reader
                .output_buffer_size()
                .filter(|n| *n <= count * 4)
                .ok_or(Error::Image)?;
            let mut raw = vec![0; len];
            let out = reader.next_frame(&mut raw).map_err(|_| Error::Image)?;
            if out.bit_depth != png::BitDepth::Eight
                || out.color_type == png::ColorType::Indexed
                || [out.width as usize, out.height as usize] != dim
            {
                return Err(Error::Image);
            }
            reader.finish().map_err(|_| Error::Image)?;
            Ok((
                dim,
                rgba(
                    raw.get(..out.buffer_size()).ok_or(Error::Image)?,
                    count,
                    out.color_type.samples(),
                )?,
            ))
        }
        Format::Jpeg => {
            if !bytes.starts_with(&[0xff, 0xd8]) {
                return Err(Error::Image);
            }
            let options = zune_jpeg::zune_core::options::DecoderOptions::default()
                .set_max_width(MAX_SIDE)
                .set_max_height(MAX_SIDE)
                .jpeg_set_max_scans(64);
            let mut decoder = zune_jpeg::JpegDecoder::new_with_options(bytes, options);
            decoder.decode_headers().map_err(|error| {
                if matches!(error, zune_jpeg::errors::DecodeErrors::LargeDimensions(_)) {
                    Error::Size
                } else {
                    Error::Image
                }
            })?;
            let info = decoder.info().ok_or(Error::Image)?;
            let dim = [usize::from(info.width), usize::from(info.height)];
            let count = pixels(dim)?;
            let raw = decoder.decode().map_err(|_| Error::Image)?;
            let channels = match raw.len() {
                n if n == count => 1,
                n if n == count * 3 => 3,
                _ => return Err(Error::Image),
            };
            Ok((dim, rgba(&raw, count, channels)?))
        }
    }
}

fn palette(
    host: &dyn ClientHost,
    request: &art::Request,
) -> Result<(Vec<art::Material>, schematic::BlockState), Error> {
    let facts = host.block_states();
    let names = request.names().map_err(|_| Error::Palette)?;
    let colors = names
        .into_iter()
        .map(|name| {
            let state = host
                .block_key(&name)
                .and_then(|key| host.block_state_default(key))
                .ok_or(Error::Palette)?;
            let base = facts
                .map_color(state)
                .filter(|id| (1..=63).contains(id) && *id != 12)
                .ok_or(Error::Palette)?;
            let mut shades = [[0; 3]; 3];
            for (shade, rgb) in shades.iter_mut().enumerate() {
                let rgba = facts
                    .map_color_rgba(base * 4 + shade as u8)
                    .filter(|v| v[3] == 255)
                    .ok_or(Error::Palette)?;
                *rgb = [rgba[0], rgba[1], rgba[2]];
            }
            Ok(art::Material {
                state: schematic::BlockState::parse(&name).map_err(|_| Error::Palette)?,
                shades,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let floor = schematic::BlockState::parse(&request.floor).map_err(|_| Error::Palette)?;
    let floor_state = host
        .block_key(&floor.name)
        .and_then(|key| host.block_state_default(key))
        .ok_or(Error::Palette)?;
    if facts.collision_is_full_block(floor_state) != Some(true) {
        return Err(Error::Palette);
    }
    Ok((colors, floor))
}

fn now() -> std::time::Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}
struct Draft {
    folder: PathBuf,
    temp: PathBuf,
    name: String,
}
impl Drop for Draft {
    fn drop(&mut self) {
        if dir(&self.folder).ok().as_ref() == Some(&self.folder) {
            let _ = fs::remove_file(&self.temp);
        }
    }
}
fn not_present(path: &Path) -> Result<(), Error> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err(Error::Exists),
        _ => Err(Error::Disk),
    }
}
impl Draft {
    fn publish(self) -> Result<String, Error> {
        if dir(&self.folder).ok().as_ref() != Some(&self.folder)
            || regular(&self.temp).is_err()
            || self.temp.canonicalize().ok().as_ref() != Some(&self.temp)
        {
            return Err(Error::Disk);
        }
        fs::hard_link(&self.temp, self.folder.join(&self.name)).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                Error::Exists
            } else {
                Error::Disk
            }
        })?;
        Ok(self.name.clone())
    }
}
fn draft(
    folder: &Path,
    name: String,
    data_version: i32,
    layout: &art::Plan,
    serial: u64,
) -> Result<Draft, Error> {
    not_present(&folder.join(&name))?;
    let regions = art::regions(layout).map_err(|_| Error::Plan)?;
    let meta = writer::Metadata {
        name: name.clone(),
        author: "DraimHorizon".into(),
        description: "Local map art draft".into(),
        time_ms: now().as_millis().min(i64::MAX as u128) as i64,
        data_version,
    };
    let nbt = writer::write(&meta, &regions);
    schematic::decode(&nbt).map_err(|_| Error::Plan)?;
    if dir(folder).ok().as_deref() != Some(folder) {
        return Err(Error::Disk);
    }
    let temp = folder.join(format!(
        ".map-art-{}-{}-{serial}.part",
        std::process::id(),
        now().as_nanos()
    ));
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(|_| Error::Disk)?;
    let stage = Draft {
        folder: folder.to_path_buf(),
        temp,
        name,
    };
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    encoder.write_all(&nbt).map_err(|_| Error::Disk)?;
    let file = encoder.finish().map_err(|_| Error::Disk)?;
    if file.metadata().map_err(|_| Error::Disk)?.len() > MAX_FILE as u64 {
        return Err(Error::Size);
    }
    file.sync_all().map_err(|_| Error::Disk)?;
    Ok(stage)
}
fn generate(
    config: &Path,
    basename: &str,
    request: art::Request,
    colors: Vec<art::Material>,
    floor: schematic::BlockState,
    data_version: i32,
    serial: u64,
) -> Result<Draft, Error> {
    let input = input(basename)?;
    let (import, export) = folders(config, false)?;
    let name = format!("mapart-{}.litematic", input.stem);
    not_present(&export.join(&name))?;
    let bytes = read_import(&import, &input)?;
    let (dim, rgba) = decode(&bytes, input.format)?;
    let plan = art::generate(request, dim, &rgba, &colors, floor).map_err(|_| Error::Plan)?;
    draft(&export, name, data_version, &plan, serial)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Owner {
    local: bool,
    address: String,
    level: LevelRef,
    account: u128,
    epoch: u64,
}
fn owner(host: &dyn ClientHost) -> Option<Owner> {
    if !host.on(MOD) {
        return None;
    }
    let player = host.local_player()?;
    let server = host.client_session().client_server()?;
    let address = if server.integrated_local {
        server.save_folder?
    } else {
        server.address?
    };
    if address.is_empty() {
        return None;
    }
    Some(Owner {
        local: server.integrated_local,
        address: address.to_owned(),
        level: player.level(host)?,
        account: player.uuid(),
        epoch: player.entity().epoch().get(),
    })
}
struct Job {
    owner: Owner,
    serial: u64,
    receiver: mpsc::Receiver<Result<Draft, Error>>,
}
#[derive(Default)]
struct State {
    serial: u64,
    job: Option<Job>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(State::default))
}
pub(crate) fn reset() {
    state(|s| s.serial = s.serial.wrapping_add(1));
}
fn tell(host: &mut dyn ClientHost, text: impl Into<String>) {
    let _ = host.chat_line(Text::literal(text.into()));
}
pub(crate) fn tick(host: &mut dyn ClientHost) {
    if !state(|s| s.job.is_some()) {
        return;
    }
    let current = owner(host);
    let done = state(|s| {
        let job = s.job.as_ref()?;
        let result = match job.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Disconnected) => Err(Error::Disk),
            Err(mpsc::TryRecvError::Empty) => return None,
        };
        let current = Some(&job.owner) == current.as_ref() && s.serial == job.serial;
        s.job = None;
        current.then(|| result.and_then(Draft::publish))
    });
    let l = crate::public_chat::settings(host).language;
    if let Some(result) = done {
        match result {
            Ok(name) => tell(
                host,
                format!(
                    "{} config/{MOD}/{EXPORT}/{name}",
                    l.text("Черновик сохранён:", "Draft saved:")
                ),
            ),
            Err(error) => tell(host, error.message(l)),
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
            mod_api::CommandArgumentValue::String(value) if arg.name == "args" => {
                Some(value.as_str())
            }
            _ => None,
        })
        .unwrap_or("");
    run_local(host, words)
}

pub(crate) fn run_local(host: &mut dyn ClientHost, words: &str) -> Option<i32> {
    let l = crate::public_chat::settings(host).language;
    let Some(owner) = owner(host) else {
        tell(host, Error::World.message(l));
        return Some(0);
    };
    if words.len() > 96 {
        tell(host, Error::Usage.message(l));
        return Some(0);
    }
    let words: Vec<_> = words.split_ascii_whitespace().collect();
    let config = host.config_dir().to_path_buf();
    let result: Result<String, Error> = match words.as_slice() {
        ["folders"] => folders(&config, true).map(|_| {
            l.text(
                "Папки готовы: config/draimhorizon/map-art-images и map-art-drafts.",
                "Folders ready: config/draimhorizon/map-art-images and map-art-drafts.",
            )
            .into()
        }),
        ["cancel"] => {
            reset();
            Ok(l.text(
                "Незавершённый импорт отменён.",
                "Any unfinished import was cancelled.",
            )
            .into())
        }
        ["generate", basename] => (|| {
            input(basename)?;
            let serial = state(|s| {
                if s.job.is_some() {
                    return Err(Error::Busy);
                }
                s.serial = s.serial.wrapping_add(1);
                Ok(s.serial)
            })?;
            let request = art::Request::default();
            let (colors, floor) = palette(host, &request)?;
            let data_version = host.server_data_version();
            let basename = (*basename).to_owned();
            let (sender, receiver) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("sunrise-map-art".into())
                .spawn(move || {
                    let _ = sender.send(generate(
                        &config,
                        &basename,
                        request,
                        colors,
                        floor,
                        data_version,
                        serial,
                    ));
                })
                .map_err(|_| Error::Disk)?;
            state(|s| {
                s.job = Some(Job {
                    owner,
                    serial,
                    receiver,
                })
            });
            Ok(l.text(
                "Готовлю локальный 128×128 черновик карты…",
                "Preparing a local 128×128 map-art draft…",
            )
            .into())
        })(),
        _ => Err(Error::Usage),
    };
    match result {
        Ok(message) => {
            tell(host, message);
            Some(1)
        }
        Err(e) => {
            tell(host, e.message(l));
            Some(0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;

    fn tmp() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "draim-map-art-test-{}-{}",
            std::process::id(),
            now().as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        path
    }

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[40, 50, 60, 90])
                .unwrap();
        }
        bytes
    }

    #[test]
    fn png_and_jpeg_use_bounded_header_checks_and_exact_channels() {
        let bytes = png();
        assert_eq!(
            decode(&bytes, Format::Png).unwrap(),
            ([1, 1], vec![40, 50, 60, 90])
        );
        assert_eq!(decode(&bytes, Format::Jpeg), Err(Error::Image));
        // A 1×1 gray JPEG authored for this test.
        let jpeg = base64::engine::general_purpose::STANDARD.decode("/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4nICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/wAALCAABAAEBAREA/8QAFAABAAAAAAAAAAAAAAAAAAAAAf/EABQQAQAAAAAAAAAAAAAAAAAAAAD/2gAIAQEAAD8AH//Z").unwrap();
        assert_eq!(
            decode(&jpeg, Format::Jpeg).unwrap(),
            ([1, 1], vec![127, 127, 127, 255])
        );
        let mut huge = bytes;
        huge[16..20].copy_from_slice(&4097u32.to_be_bytes());
        assert_eq!(decode(&huge, Format::Png), Err(Error::Size)); // before PNG allocation
        assert_eq!(pixels([4096, 4096]), Err(Error::Size));
        assert_eq!(decode(&jpeg[..10], Format::Jpeg), Err(Error::Image));
    }

    #[test]
    fn validated_basenames_reject_paths_and_windows_devices() {
        for bad in [
            "../a.png",
            "one/two.png",
            r"C:\a.jpg",
            "x:alt.jpg",
            ".png",
            "foo..png",
            "aux.jpg",
            "lPt9.png",
            "a,b.jpg",
            "foo.webp",
        ] {
            assert!(matches!(input(bad), Err(Error::Name)), "{bad}");
        }
        assert_eq!(input("My-Art1.PNG").unwrap().format, Format::Png);
        assert_eq!(input("A.jpeg").unwrap().format, Format::Jpeg);
    }

    #[cfg(unix)]
    #[test]
    fn import_folder_file_and_output_reject_symlinks() {
        use std::os::unix::fs::symlink;
        let root = tmp();
        let outside = tmp();
        let config = root.join("config");
        let (import, export) = folders(&config, true).unwrap();
        let image = outside.join("outside.png");
        fs::write(&image, png()).unwrap();
        symlink(&image, import.join("image.png")).unwrap();
        assert_eq!(
            read_import(&import, &input("image.png").unwrap()),
            Err(Error::File)
        );
        symlink(&image, export.join("mapart-image.litematic")).unwrap();
        assert_eq!(
            not_present(&export.join("mapart-image.litematic")),
            Err(Error::Exists)
        );
        fs::rename(&import, import.with_file_name("former-import")).unwrap();
        symlink(&outside, &import).unwrap();
        assert_eq!(folders(&config, false), Err(Error::Folder));
        assert_eq!(fs::read(image).unwrap(), png());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn explicit_png_build_roundtrips_with_guide_row_and_no_overwrite() {
        let root = tmp();
        let config = root.join("config");
        let (imports, drafts) = folders(&config, true).unwrap();
        fs::write(imports.join("sample.png"), png()).unwrap();
        let colors = || {
            vec![art::Material {
                state: schematic::BlockState::parse("red_carpet").unwrap(),
                shades: [[42; 3]; 3],
            }]
        };
        let floor = || schematic::BlockState::parse("cobblestone").unwrap();
        let pending = generate(
            &config,
            "sample.png",
            art::Request::default(),
            colors(),
            floor(),
            42,
            1,
        )
        .unwrap();
        let pending2 = generate(
            &config,
            "sample.png",
            art::Request::default(),
            colors(),
            floor(),
            42,
            2,
        )
        .unwrap();
        let path = drafts.join("mapart-sample.litematic");
        assert!(!path.exists());
        assert_eq!(pending.publish().unwrap(), "mapart-sample.litematic");
        assert_eq!(pending2.publish(), Err(Error::Exists));
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(File::open(&path).unwrap())
            .read_to_end(&mut bytes)
            .unwrap();
        let result = schematic::decode(&bytes).unwrap();
        assert_eq!(result.data_version, 42);
        assert_eq!(result.blocks.len(), 33_024);
        assert!(
            result
                .blocks
                .iter()
                .any(|(at, state)| *at == [0, 0, -1] && state.name == "minecraft:cobblestone")
        );
        assert!(
            result
                .blocks
                .iter()
                .any(|(at, state)| *at == [127, 1, 127] && state.name == "minecraft:red_carpet")
        );
        assert_eq!(
            generate(
                &config,
                "sample.png",
                art::Request::default(),
                colors(),
                floor(),
                42,
                3
            )
            .err(),
            Some(Error::Exists)
        );
        fs::remove_dir_all(root).unwrap();
    }
}
