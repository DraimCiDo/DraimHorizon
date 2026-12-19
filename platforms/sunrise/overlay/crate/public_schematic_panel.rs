use crate::{
    gui_canvas::{self, Canvas, HostMeasure},
    language::Language,
    public_chat, public_map_art, public_schematic_capture,
    public_schematic_ghost::{self as ghost, Key},
    public_schematic_keys::{self as keys, MenuPlacement},
    public_schematic_verify,
    ui_canvas::Ui,
    ui_style::{self as style, Icon},
};
use mod_api::{ClientHost, DrawContext, HudMode};
pub(crate) use keys::World;
use std::sync::{Mutex, mpsc};

pub(crate) struct Snapshot {
    pub(crate) world: World,
    pub(crate) placements: Option<Vec<MenuPlacement>>,
    pub(crate) selected: Option<Key>,
    pub(crate) files: Files,
}
fn visible_selection(host: &dyn ClientHost) -> Option<Key> {
    ghost::selection(host).filter(|key| crate::schematic::safe_filename(&key.placement.file))
}
pub(crate) fn snapshot(host: &dyn ClientHost) -> Option<Snapshot> {
    let world = keys::current_world(host)?;
    let placements = keys::menu_placements(&world);
    let files = local_files(&world);
    Some(Snapshot {
        world,
        placements,
        files,
        selected: visible_selection(host),
    })
}
#[derive(Clone, Default)]
pub(crate) enum Files {
    #[default]
    Idle,
    Loading,
    Ready(Vec<String>),
    Failed,
}
type Scan = mpsc::Receiver<Result<Vec<String>, ghost::Failure>>;
#[derive(Default)]
struct Catalog {
    pending: Option<(World, Scan)>,
    result: Option<(World, Files)>,
}
static CATALOG: Mutex<Catalog> = Mutex::new(Catalog { pending: None, result: None });
fn catalog<T>(f: impl FnOnce(&mut Catalog) -> T) -> T {
    f(&mut CATALOG.lock().unwrap_or_else(|e| e.into_inner()))
}
fn local_files(world: &World) -> Files {
    catalog(|c| {
        if let Some((owner, rx)) = &c.pending {
            match rx.try_recv() {
                Ok(result) => {
                    c.result = Some((owner.clone(), result.map_or(Files::Failed, Files::Ready)));
                    c.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    c.result = Some((owner.clone(), Files::Failed));
                    c.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) if owner == world => return Files::Loading,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        c.result.as_ref().filter(|(owner, _)| owner == world)
            .map_or(Files::Idle, |(_, files)| files.clone())
    })
}
pub(crate) fn scan_files(host: &dyn ClientHost, expected: &World) -> Result<(), String> {
    let l = public_chat::settings(host).language;
    if crate::TEST_PREVIEW || expected.placement_scope().is_none() || keys::current_world(host).as_ref() != Some(expected) {
        return Err(changed(l));
    }
    let _ = local_files(expected);
    let dir = ghost::directory(host);
    catalog(|c| {
        if c.pending.is_some() {
            return Err(l.text("Папка уже проверяется.", "Scanning the folder already.").into());
        }
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("sunrise-schematic-files".into()).spawn(move || {
            let _ = tx.send(ghost::litematic_names(&dir));
        }).map_err(|_| l.text("Не удалось прочитать список файлов.", "Could not read the file list."))?;
        c.result = None;
        c.pending = Some((expected.clone(), rx));
        Ok(())
    })
}
pub(crate) fn create(host: &dyn ClientHost, expected: &World, file: &str) -> Result<String, String> {
    let l = public_chat::settings(host).language;
    if crate::TEST_PREVIEW || expected.placement_scope().is_none() || keys::current_world(host).as_ref() != Some(expected)
        || !matches!(local_files(expected), Files::Ready(files) if files.iter().any(|name| name == file))
    {
        return Err(changed(l));
    }
    keys::create_menu_placement(host, file)?;
    Ok(l.text("Проверяю файл перед сохранением. Результат будет в чате.",
        "Checking the file before saving. The result will appear in chat.").to_owned())
}
pub(crate) fn label(file: &str) -> String {
    file.chars()
        .filter(|ch| !ch.is_control())
        .take(96)
        .collect()
}
pub(crate) fn select(
    host: &dyn ClientHost,
    expected: &World,
    choice: &MenuPlacement,
) -> Result<(), String> {
    let current = keys::current_world(host);
    if current.as_ref() == Some(expected)
        && keys::choose_menu_placement(expected, choice)
    {
        Ok(())
    } else {
        Err(changed(public_chat::settings(host).language))
    }
}

#[derive(Clone)]
pub(crate) enum Tool {
    Preview(Key),
    Verify(Key),
    FirstCorner,
    SecondCorner,
    Capture,
    MapArtFolders,
}
fn changed(l: Language) -> String {
    l.text(
        "Мир или размещение изменились. Повторите выбор.",
        "The world or placement changed. Select again.",
    )
    .into()
}
impl Tool {
    pub(crate) fn run(self, host: &mut dyn ClientHost, expected: &World) -> Result<String, String> {
        let l = public_chat::settings(host).language;
        if keys::current_world(host).as_ref() != Some(expected) {
            return Err(changed(l));
        }
        let result = match self {
            Self::Preview(key) | Self::Verify(key)
                if visible_selection(host).as_ref() != Some(&key) =>
            {
                return Err(changed(l));
            }
            Self::Preview(_) => ghost::status(host),
            Self::Verify(_) => public_schematic_verify::command(host),
            Self::FirstCorner => public_schematic_capture::run_local(host, "corner1"),
            Self::SecondCorner => public_schematic_capture::run_local(host, "corner2"),
            Self::Capture => public_schematic_capture::run_local(host, "save"),
            Self::MapArtFolders => {
                return match public_map_art::run_local(host, "folders") {
                    Some(1) => Ok(l
                        .text(
                            "Папки готовы. /horizonmapart generate <имя файла>",
                            "Folders ready. /horizonmapart generate <filename>",
                        )
                        .into()),
                    _ => Err(l
                        .text("Проверьте ошибку в чате.", "See the error in chat.")
                        .into()),
                };
            }
        };
        match result {
            Some(1) => Ok(l
                .text("Подробности в чате.", "See chat for details.")
                .into()),
            _ => Err(l
                .text("Проверьте ошибку в чате.", "See the error in chat.")
                .into()),
        }
    }
}

pub(crate) fn draw_hud(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    if !host.playing()
        || host.hud_mode() != HudMode::AllVisible
        || host.mod_screen().is_some()
        || host.observed_screen_id().is_some()
        || host.reload_overlay_visible()
    {
        return;
    }
    let Some(key) = visible_selection(host) else {
        return;
    };
    let settings = public_chat::settings(host);
    let status = ghost::status_text(Some(&key), settings.language);
    let file = label(&key.placement.file);
    let measure = HostMeasure(host);
    let _ = draw.draw_gui(&mut |canvas| {
        let size = canvas.size();
        if size[0] < 240.0 || size[1] < 160.0 {
            return Ok(());
        }
        let mut recording = Canvas::new(size);
        let mut ui = Ui {
            canvas: &mut recording,
            measure: &measure,
            prefs: settings.appearance,
        };
        let width = (size[0] - 16.0).min(304.0);
        let x = (size[0] - width) * 0.5;
        ui.rounded([x, 6.0, width, 16.0], 4.0, 0xd0000000 | style::SURFACE);
        ui.icon(
            Icon::FileBox,
            [x + 4.0, 8.0, 12.0, 12.0],
            ui.prefs.accent.color(),
        );
        let file = ui.clip(&file, (width - 25.0) * 0.4);
        let line = ui.clip(&format!("{file} · {status}"), width - 25.0);
        ui.text(&line, [x + 20.0, 10.0], style::MUTED, 1.0);
        gui_canvas::replay(&recording.finish(), canvas);
        Ok(())
    });
}

#[cfg(test)]
pub(crate) fn sample() -> Snapshot {
    Snapshot {
        world: World {
            owner: (1, 5),
            level: mod_api::LevelRef::new(
                mod_api::WorldEpoch::new(5),
                mod_api::DimensionKey::OVERWORLD,
            ),
            dimension: "minecraft:overworld".into(),
            scope: "server#minecraft:overworld".into(),
            local: false,
        },
        placements: Some(Vec::new()),
        files: Files::Idle,
        selected: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_local_and_remote_worlds_have_distinct_placement_scopes() {
        let mut world = sample().world;
        assert_eq!(
            world.placement_scope(),
            Some("server#minecraft:overworld")
        );
        world.local = true;
        world.scope = "local://00000000000000000000000000000001/server#minecraft:overworld".into();
        assert_eq!(
            world.placement_scope(),
            (!crate::TEST_PREVIEW).then_some(world.scope.as_str())
        );
        assert_eq!(label("house\n.litematic"), "house.litematic");
        assert_eq!(label(&"я".repeat(200)).chars().count(), 96);
    }
}
