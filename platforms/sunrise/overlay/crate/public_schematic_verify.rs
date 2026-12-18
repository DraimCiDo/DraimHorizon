//! Explicit, one-shot block comparison against resident chunk snapshots. No writes or server calls.
use crate::{language::Language, public_schematic_ghost as ghost};
use mod_api::{BlockKey, BlockState, ChunkSnapshot, ClientHost, LevelRef, Text};
use std::{
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

type Pos = [i32; 3];
type Chunk = [i32; 2];
const MAX_BLOCKS: usize = 32_768;
const MAX_CHUNKS: usize = 32;
// An unaligned 128 by 129 footprint (including the guide row) spans at most 9 by 9.
const MAX_DRAFT_CHUNKS: usize = 81;
const MAX_PER_TICK: usize = 512;
const BUDGET: Duration = Duration::from_millis(2);
const AIR: [&str; 3] = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];

#[derive(Clone, Debug, Eq, PartialEq)]
struct Owner {
    /// Includes server, dimension, account, player epoch, origin, rotation and the selected file.
    selection: ghost::Key,
    level: LevelRef,
}
fn owner(host: &dyn ClientHost) -> Option<Owner> {
    Some(Owner {
        selection: ghost::selection(host)?,
        level: host.local_player()?.level(host)?,
    })
}

#[derive(Clone, Debug)]
struct Ticket {
    serial: u64,
    owner: Owner,
}

#[derive(Default)]
struct Verifier {
    serial: u64,
    worker: Option<(Ticket, mpsc::Receiver<Result<ghost::Shape, Refusal>>)>,
    scan: Option<Scan>,
}
static VERIFIER: Mutex<Option<Verifier>> = Mutex::new(None);
fn state<T>(f: impl FnOnce(&mut Verifier) -> T) -> T {
    f(VERIFIER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Verifier::default))
}
impl Verifier {
    fn accepts(&self, ticket: &Ticket, current: Option<&Owner>) -> bool {
        ticket.serial == self.serial && current == Some(&ticket.owner)
    }
}
pub(crate) fn reset() {
    state(|s| {
        s.serial = s.serial.wrapping_add(1);
        s.scan = None;
        // A decoding worker has no world handles; keep it until drained rather than starting
        // another decoder when a user changes dimensions / toggles the mod repeatedly.
    });
}

fn tell(host: &mut dyn ClientHost, message: impl Into<String>) {
    let _ = host.chat_line(Text::literal(message.into()));
}
pub(crate) fn command(host: &mut dyn ClientHost) -> Option<i32> {
    let l = crate::public_chat::settings(host).language;
    let Some(owner) = owner(host) else {
        tell(
            host,
            l.text(
                "Выберите видимое сохранённое размещение схемы.",
                "Select a visible saved schematic placement.",
            ),
        );
        return Some(0);
    };
    let ticket = state(|s| {
        if s.worker.is_some() || s.scan.is_some() {
            return None;
        }
        s.serial = s.serial.wrapping_add(1);
        Some(Ticket {
            serial: s.serial,
            owner,
        })
    });
    let Some(ticket) = ticket else {
        tell(
            host,
            l.text(
                "Проверка уже выполняется.",
                "A verification is already running.",
            ),
        );
        return Some(0);
    };
    let directory = ghost::directory(host);
    let placement = ticket.owner.selection.placement.clone();
    let (tx, rx) = mpsc::sync_channel(1);
    let worker = std::thread::Builder::new()
        .name("sunrise-schematic-verify".into())
        .spawn(move || {
            let result = ghost::read_all(&directory, &placement, MAX_BLOCKS)
                .map_err(Refusal::Read)
                .and_then(|(mut shape, draft)| {
                    group_cells(
                        &mut shape.cells,
                        if draft { MAX_DRAFT_CHUNKS } else { MAX_CHUNKS },
                    )?;
                    Ok(shape)
                });
            let _ = tx.send(result);
        });
    if worker.is_err() {
        tell(
            host,
            l.text(
                "Не удалось запустить проверку.",
                "Could not start verification.",
            ),
        );
        return Some(0);
    }
    state(|s| s.worker = Some((ticket, rx)));
    tell(
        host,
        l.text(
            "Читаю схему для сверки всех слоёв…",
            "Reading the schematic to check all layers…",
        ),
    );
    Some(1)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Observed<B> {
    Unloaded,
    Unreadable,
    Air,
    Block(B),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResultKind {
    Matched,
    Missing,
    Mismatched,
    Unloaded,
    Unreadable,
}
fn classify<B: Eq>(expected: Option<B>, observed: Observed<B>) -> ResultKind {
    match (expected, observed) {
        (_, Observed::Unloaded) => ResultKind::Unloaded,
        (None, _) | (_, Observed::Unreadable) => ResultKind::Unreadable,
        (Some(_), Observed::Air) => ResultKind::Missing,
        (Some(expect), Observed::Block(live)) if expect == live => ResultKind::Matched,
        (Some(_), Observed::Block(_)) => ResultKind::Mismatched,
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Totals {
    matched: usize,
    missing: usize,
    mismatched: usize,
    unloaded: usize,
    unreadable: usize,
}
impl Totals {
    fn record(&mut self, kind: ResultKind) {
        *match kind {
            ResultKind::Matched => &mut self.matched,
            ResultKind::Missing => &mut self.missing,
            ResultKind::Mismatched => &mut self.mismatched,
            ResultKind::Unloaded => &mut self.unloaded,
            ResultKind::Unreadable => &mut self.unreadable,
        } += 1;
    }
    fn complete(&self, expected: usize) -> bool {
        expected > 0
            && self.unloaded == 0
            && self.unreadable == 0
            && self.matched + self.missing + self.mismatched == expected
    }
    fn report(&self, l: Language, expected: usize) -> String {
        let heading = if !self.complete(expected) {
            l.text("Сверка неполная", "Incomplete comparison")
        } else if self.matched == expected {
            l.text(
                "Все ожидаемые блоки совпали на снимке",
                "All expected blocks matched in the snapshots",
            )
        } else {
            l.text(
                "На снимке есть различия",
                "Differences found in the snapshots",
            )
        };
        format!(
            "{heading}: {expected}. {} {} · {} {} · {} {} · {} {} · {} {}.",
            l.text("Совпало", "Matched"),
            self.matched,
            l.text("Отсутствует", "Missing"),
            self.missing,
            l.text("Не совпало", "Mismatched"),
            self.mismatched,
            l.text("Не загружено", "Unloaded"),
            self.unloaded,
            l.text("Не удалось прочитать", "Unreadable"),
            self.unreadable,
        )
    }
}
fn chunk(at: Pos) -> Chunk {
    [at[0].div_euclid(16), at[2].div_euclid(16)]
}
// Runs on the file worker, never the game tick. Grouping makes both loaded and
// unavailable chunks single-pass; a 33k-cell draft does not retain 81 snapshots.
fn group_cells(cells: &mut [ghost::Cell], max: usize) -> Result<(), Refusal> {
    if cells.is_empty() {
        return Err(Refusal::Empty);
    }
    cells.sort_unstable_by_key(|(p, _)| chunk(*p));
    if cells
        .chunk_by(|(a, _), (b, _)| chunk(*a) == chunk(*b))
        .count()
        > max
    {
        return Err(Refusal::TooManyChunks);
    }
    Ok(())
}

#[derive(Default)]
struct ChunkCursor<S> {
    at: Option<Chunk>,
    snapshot: Option<S>,
}

impl<S> ChunkCursor<S> {
    // At most one new lookup per tick, including misses. A partially processed
    // chunk reuses its original snapshot across ticks; a missing chunk stays missing.
    fn enter(
        &mut self,
        at: Chunk,
        budget: &mut bool,
        load: impl FnOnce(Chunk) -> Option<S>,
    ) -> bool {
        if self.at == Some(at) {
            return true;
        }
        if !*budget {
            return false;
        }
        *budget = false;
        self.snapshot = None;
        self.at = Some(at);
        self.snapshot = load(at);
        true
    }
}
fn observe_block(
    p: Pos,
    snapshot: Option<&ChunkSnapshot>,
    air: &[Option<BlockKey>; 3],
) -> Observed<BlockState> {
    let Some(snapshot) = snapshot else {
        return Observed::Unloaded;
    };
    let Some(block) =
        snapshot.block_state(p[0].rem_euclid(16) as u8, p[1], p[2].rem_euclid(16) as u8)
    else {
        return Observed::Unreadable;
    };
    if air.contains(&Some(block.block())) {
        Observed::Air
    } else {
        Observed::Block(block)
    }
}

struct Scan {
    ticket: Ticket,
    shape: ghost::Shape,
    cursor: ChunkCursor<ChunkSnapshot>,
    air: [Option<BlockKey>; 3],
    // Outer None: not resolved yet. Inner None: unknown or unsupported by this SDK.
    resolved: Vec<Option<Option<BlockState>>>,
    at: usize,
    totals: Totals,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Refusal {
    Empty,
    TooManyChunks,
    Read(ghost::Failure),
}
impl Scan {
    fn start(host: &dyn ClientHost, ticket: Ticket, shape: ghost::Shape) -> Self {
        let air = AIR.map(|name| host.block_key(name));
        let resolved = vec![None; shape.palette.len()];
        Self {
            ticket,
            shape,
            cursor: ChunkCursor {
                at: None,
                snapshot: None,
            },
            air,
            resolved,
            at: 0,
            totals: Totals::default(),
        }
    }

    fn step(&mut self, host: &dyn ClientHost) -> bool {
        let now = Instant::now();
        let mut lookup = true;
        for n in 0..MAX_PER_TICK {
            let Some(&(p, id)) = self.shape.cells.get(self.at) else {
                return true;
            };
            if !self.cursor.enter(chunk(p), &mut lookup, |at| {
                let snapshot = host.chunk(self.ticket.owner.level, at)?.snapshot(host)?;
                (snapshot.pos() == at).then_some(snapshot)
            }) {
                break;
            }
            let live = observe_block(p, self.cursor.snapshot.as_ref(), &self.air);
            let result = if live == Observed::Unloaded {
                ResultKind::Unloaded
            } else if self.air[0].is_none() {
                ResultKind::Unreadable
            } else {
                let expected = *self.resolved[id]
                    .get_or_insert_with(|| host.block_state_id(&self.shape.palette[id]));
                classify(expected, live)
            };
            self.totals.record(result);
            self.at += 1;
            if n % 32 == 31 && now.elapsed() >= BUDGET {
                break;
            }
        }
        self.at == self.shape.cells.len()
    }
}

pub(crate) fn tick(host: &mut dyn ClientHost) {
    if !state(|s| s.scan.is_some() || s.worker.is_some()) || host.reload_overlay_visible() {
        return;
    }
    let current = owner(host);
    let (mut scan, ready) = state(|s| {
        let ready = s
            .worker
            .as_ref()
            .and_then(|(ticket, rx)| match rx.try_recv() {
                Ok(result) => Some((ticket.clone(), result)),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some((ticket.clone(), Err(Refusal::Read(ghost::Failure::Worker))))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            });
        if ready.is_some() {
            s.worker = None;
        }
        let ready = ready.filter(|(ticket, _)| s.accepts(ticket, current.as_ref()));
        let scan = s
            .scan
            .take()
            .filter(|scan| s.accepts(&scan.ticket, current.as_ref()));
        (scan, ready)
    });
    let l = crate::public_chat::settings(host).language;
    if let Some((ticket, result)) = ready {
        match result {
            Ok(shape) => scan = Some(Scan::start(host, ticket, shape)),
            Err(Refusal::Empty) => tell(
                    host,
                    l.text(
                        "В схеме нет ожидаемых блоков.",
                        "The schematic has no expected non-air blocks.",
                    ),
                ),
                Err(Refusal::TooManyChunks) => tell(
                    host,
                    l.text(
                        "Схема превышает лимит чанков для этого типа файла. Сверка не запущена.",
                        "The schematic exceeds the chunk limit for this file type. No comparison was run.",
                    ),
                ),
            Err(Refusal::Read(ghost::Failure::TooLarge)) => tell(
                host,
                l.text(
                    "Файл слишком велик для сверки (максимум 32 768 блоков).",
                    "Schematic too large to compare (maximum 32,768 expected blocks).",
                ),
            ),
            Err(_) => tell(
                host,
                l.text(
                    "Не удалось прочитать схему. Сверка не запущена.",
                    "Could not read the schematic. No comparison was run.",
                ),
            ),
        }
    }

    let Some(mut scan) = scan else {
        return;
    };
    let done = scan.step(host);
    let latest = owner(host);
    let report = state(|s| {
        if !s.accepts(&scan.ticket, latest.as_ref()) {
            return None;
        }
        if done {
            Some(scan.totals.report(l, scan.shape.cells.len()))
        } else {
            s.scan = Some(scan);
            None
        }
    });
    if let Some(report) = report {
        tell(host, report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_state_comparison_never_confuses_unloaded_missing_or_wrong_properties() {
        let expected = Some(42u32);
        assert_eq!(classify(expected, Observed::Block(42)), ResultKind::Matched);
        assert_eq!(
            classify(expected, Observed::Block(43)),
            ResultKind::Mismatched
        );
        assert_eq!(classify(expected, Observed::Air), ResultKind::Missing);
        assert_eq!(classify(expected, Observed::Unloaded), ResultKind::Unloaded);
        assert_eq!(
            classify(expected, Observed::Unreadable),
            ResultKind::Unreadable
        );
        assert_eq!(
            classify::<u32>(None, Observed::Block(42)),
            ResultKind::Unreadable
        );
        assert_eq!(
            classify::<u32>(None, Observed::Unloaded),
            ResultKind::Unloaded
        );
        assert_eq!(
            observe_block([-1, 64, -1], None, &[None; 3]),
            Observed::Unloaded
        );
    }

    #[test]
    fn incomplete_counts_cannot_claim_everything_matched() {
        assert!(!Totals::default().complete(0));
        let mut totals = Totals::default();
        for result in [
            ResultKind::Matched,
            ResultKind::Unloaded,
            ResultKind::Unreadable,
        ] {
            totals.record(result);
        }
        assert!(!totals.complete(3));
        assert!(
            totals
                .report(Language::English, 3)
                .starts_with("Incomplete comparison")
        );
        let exact = Totals {
            matched: 3,
            ..Totals::default()
        };
        assert!(!exact.complete(4));
        assert!(
            exact
                .report(Language::English, 3)
                .starts_with("All expected blocks matched")
        );
    }

    #[test]
    fn chunk_grouping_keeps_cells_and_bounds_ordinary_and_draft_work() {
        let mut cells = [([-15, 65, 0], 1), ([-17, 64, -1], 0), ([-16, 64, 0], 0)];
        assert_eq!(group_cells(&mut cells, 2), Ok(()));
        assert_eq!(chunk(cells[0].0), [-2, -1]);
        assert_eq!(chunk(cells[1].0), [-1, 0]);
        assert_eq!(chunk(cells[2].0), [-1, 0]);
        assert_eq!(group_cells(&mut [], 32), Err(Refusal::Empty));
        let mut draft = (-14..114)
            .flat_map(|x| (4..133).flat_map(move |z| (0..2).map(move |y| ([x, y, z], y as usize))))
            .collect::<Vec<_>>();
        assert_eq!(draft.len(), 33_024);
        assert_eq!(
            group_cells(&mut draft, MAX_CHUNKS),
            Err(Refusal::TooManyChunks)
        );
        assert_eq!(group_cells(&mut draft, 80), Err(Refusal::TooManyChunks));
        assert_eq!(group_cells(&mut draft, MAX_DRAFT_CHUNKS), Ok(()));
        draft.push(([2000, 0, 2000], 0));
        assert_eq!(
            group_cells(&mut draft, MAX_DRAFT_CHUNKS),
            Err(Refusal::TooManyChunks)
        );
    }

    #[test]
    fn cursor_captures_once_per_chunk_including_misses_and_never_advances_on_deferral() {
        let mut cursor = ChunkCursor::<u8>::default();
        let mut lookup = true;
        assert!(cursor.enter([0, 0], &mut lookup, |_| None));
        assert!(cursor.enter([0, 0], &mut lookup, |_| panic!("re-read a missing chunk")));
        assert!(!cursor.enter([1, 0], &mut lookup, |_| panic!("exceeded tick budget")));
        assert_eq!(cursor.at, Some([0, 0]));
        lookup = true;
        assert!(cursor.enter([1, 0], &mut lookup, |_| Some(42)));
        assert_eq!(cursor.snapshot, Some(42));
        lookup = true;
        assert!(cursor.enter([1, 0], &mut lookup, |_| panic!("re-read a loaded chunk")));
        assert!(cursor.enter([2, 0], &mut lookup, |_| None));
        assert_eq!(cursor.snapshot, None);
    }
}
