//! Explicit, one-shot block comparison against resident chunk snapshots. No writes or server calls.
use crate::{language::Language, public_schematic_ghost as ghost};
use mod_api::{BlockKey, BlockState, ChunkSnapshot, ClientHost, LevelRef, Text};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

type Pos = [i32; 3];
type Chunk = [i32; 2];
const MAX_BLOCKS: usize = 32_768;
const MAX_CHUNKS: usize = 32;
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
    worker: Option<(Ticket, mpsc::Receiver<Result<ghost::Shape, ghost::Failure>>)>,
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
            let _ = tx.send(ghost::read_all(&directory, &placement, MAX_BLOCKS));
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
fn required_chunks(cells: &[ghost::Cell]) -> Option<BTreeSet<Chunk>> {
    let mut chunks = BTreeSet::new();
    for &(at, _) in cells {
        chunks.insert(chunk(at));
        if chunks.len() > MAX_CHUNKS {
            return None;
        }
    }
    Some(chunks)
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
    snapshots: BTreeMap<Chunk, ChunkSnapshot>,
    air: [Option<BlockKey>; 3],
    // Outer None: not resolved yet. Inner None: unknown or unsupported by this SDK.
    resolved: Vec<Option<Option<BlockState>>>,
    at: usize,
    totals: Totals,
}
#[derive(Clone, Copy)]
enum Refusal {
    Empty,
    TooManyChunks,
}
impl Scan {
    fn start(host: &dyn ClientHost, ticket: Ticket, shape: ghost::Shape) -> Result<Self, Refusal> {
        if shape.cells.is_empty() {
            return Err(Refusal::Empty);
        }
        let chunks = required_chunks(&shape.cells).ok_or(Refusal::TooManyChunks)?;
        let snapshots = chunks
            .into_iter()
            .filter_map(|at| {
                let snapshot = host.chunk(ticket.owner.level, at)?.snapshot(host)?;
                (snapshot.pos() == at).then_some((at, snapshot))
            })
            .collect();
        let air = AIR.map(|name| host.block_key(name));
        let resolved = vec![None; shape.palette.len()];
        Ok(Self {
            ticket,
            shape,
            snapshots,
            air,
            resolved,
            at: 0,
            totals: Totals::default(),
        })
    }

    fn step(&mut self, host: &dyn ClientHost) -> bool {
        let now = Instant::now();
        for n in 0..MAX_PER_TICK {
            let Some(&(p, id)) = self.shape.cells.get(self.at) else {
                return true;
            };
            let live = observe_block(p, self.snapshots.get(&chunk(p)), &self.air);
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
                    Some((ticket.clone(), Err(ghost::Failure::Worker)))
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
            Ok(shape) => match Scan::start(host, ticket, shape) {
                Ok(new) => scan = Some(new),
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
                        "Схема занимает больше 32 чанков. Сверка не запущена.",
                        "The schematic touches more than 32 chunks. No comparison was run.",
                    ),
                ),
            },
            Err(ghost::Failure::TooLarge) => tell(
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
    fn distinct_loaded_chunk_candidates_are_bounded_and_floor_negative_positions() {
        let cells = [([-17, 64, -1], 0), ([-16, 64, 0], 0), ([-15, 65, 0], 1)];
        assert_eq!(
            required_chunks(&cells),
            Some(BTreeSet::from([[-2, -1], [-1, 0]]))
        );
        let far = (0..=MAX_CHUNKS)
            .map(|x| ([(x * 16) as i32, 64, 0], 0))
            .collect::<Vec<_>>();
        assert_eq!(required_chunks(&far), None);
    }
}
