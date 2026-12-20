// Bounded ore mining jobs. Only server-confirmed block changes advance the count.
use super::{
    claim_borders_experimental::{MINABLE, ORES as MARKED, Ore},
    claim_borders_navigation as nav,
};
/// Only the ores are mining targets; chests and portals are highlight-only.
const ORES: &[Ore] = MARKED.split_at(MINABLE).0;
use std::{
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
pub const SCAN_RADIUS: i32 = 16;
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub cell: nav::Cell,
    pub ore: bool,
    pub falling: bool,
    /// Solid and safe to break: not bedrock-like and without a block entity.
    pub breakable: bool,
    /// Leaves, grass and the like: cleared on the way to a target, so a target behind them
    /// (a trunk inside its crown) counts as open.
    pub soft: bool,
    /// Water (or a waterlogged block): swum through to reach a target under water, not a
    /// hazard to mine beside.
    pub water: bool,
}
impl Default for Block {
    fn default() -> Self {
        Self {
            cell: nav::Cell::Unknown,
            ore: false,
            falling: false,
            breakable: false,
            soft: false,
            water: false,
        }
    }
}
/// What the miner can be told to collect besides the highlighted ores.
pub struct Target {
    pub label: &'static str,
    pub label_en: &'static str,
    pub blocks: &'static [&'static str],
}
const EXTRA: [Target; 15] = [
    Target {
        label: "Камень",
        label_en: "Stone",
        blocks: &[
            "minecraft:stone",
            "minecraft:deepslate",
            "minecraft:andesite",
            "minecraft:diorite",
            "minecraft:granite",
            "minecraft:tuff",
        ],
    },
    Target {
        label: "Булыжник",
        label_en: "Cobblestone",
        blocks: &[
            "minecraft:cobblestone",
            "minecraft:cobbled_deepslate",
            "minecraft:mossy_cobblestone",
        ],
    },
    Target {
        label: "Земля",
        label_en: "Dirt",
        blocks: &[
            "minecraft:dirt",
            "minecraft:grass_block",
            "minecraft:coarse_dirt",
            "minecraft:podzol",
            "minecraft:mycelium",
            "minecraft:rooted_dirt",
        ],
    },
    Target {
        label: "Песок",
        label_en: "Sand",
        blocks: &["minecraft:sand", "minecraft:red_sand"],
    },
    Target {
        label: "Гравий",
        label_en: "Gravel",
        blocks: &["minecraft:gravel"],
    },
    Target {
        label: "Глина",
        label_en: "Clay",
        blocks: &["minecraft:clay"],
    },
    Target {
        label: "Дерево",
        label_en: "Wood",
        blocks: &[
            "minecraft:oak_log",
            "minecraft:spruce_log",
            "minecraft:birch_log",
            "minecraft:jungle_log",
            "minecraft:acacia_log",
            "minecraft:dark_oak_log",
            "minecraft:mangrove_log",
            "minecraft:cherry_log",
            "minecraft:pale_oak_log",
            "minecraft:crimson_stem",
            "minecraft:warped_stem",
        ],
    },
    Target {
        label: "Обсидиан",
        label_en: "Obsidian",
        blocks: &["minecraft:obsidian", "minecraft:crying_obsidian"],
    },
    Target {
        label: "Светокамень",
        label_en: "Glowstone",
        blocks: &["minecraft:glowstone"],
    },
    Target {
        label: "Камень Незера",
        label_en: "Nether stone",
        blocks: &[
            "minecraft:netherrack",
            "minecraft:basalt",
            "minecraft:blackstone",
            "minecraft:soul_sand",
            "minecraft:soul_soil",
        ],
    },
    Target {
        label: "Песчаник",
        label_en: "Sandstone",
        blocks: &["minecraft:sandstone", "minecraft:red_sandstone"],
    },
    Target {
        label: "Эндерняк",
        label_en: "End stone",
        blocks: &["minecraft:end_stone"],
    },
    Target {
        label: "Тыквы и арбузы",
        label_en: "Pumpkins and melons",
        blocks: &["minecraft:pumpkin", "minecraft:melon"],
    },
    Target {
        label: "Призмарин",
        label_en: "Prismarine",
        blocks: &[
            "minecraft:prismarine",
            "minecraft:prismarine_bricks",
            "minecraft:dark_prismarine",
            "minecraft:sea_lantern",
            "minecraft:wet_sponge",
            "minecraft:sponge",
        ],
    },
    // Any block at all: the ones the player picked with the crosshair (`set_custom`).
    Target {
        label: "Свой блок",
        label_en: "Own block",
        blocks: &[],
    },
];
/// The target that mines whatever blocks the player picked (`set_custom`).
pub const CUSTOM: u8 = (ORES.len() + EXTRA.len() - 1) as u8;
static CUSTOM_BLOCKS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Sets the blocks of the "own block" target: any block of the world can be mined this way (a
/// sunken temple's prismarine, terracotta, wool, ice).
pub fn set_custom(blocks: Vec<String>) {
    *CUSTOM_BLOCKS.lock().unwrap_or_else(|e| e.into_inner()) = blocks;
}
pub fn custom() -> Vec<String> {
    CUSTOM_BLOCKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}
/// Adds the block to the "own block" target, or takes it out if it is in already. True when
/// it is in now.
pub fn toggle_custom(block: &str) -> bool {
    let mut list = CUSTOM_BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = list.iter().position(|b| b == block) {
        list.remove(at);
        false
    } else {
        list.push(block.to_owned());
        list.truncate(16);
        true
    }
}
/// Number of things the miner can collect: the highlighted ores, then the extra targets.
pub const COUNT: usize = ORES.len() + EXTRA.len();
/// (Russian label, English label, blocks) for a mining target index.
pub fn target(index: u8) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    let index = usize::from(index);
    if let Some(ore) = ORES.get(index) {
        return Some((ore.label, ore.label_en, ore.blocks));
    }
    EXTRA
        .get(index.checked_sub(ORES.len())?)
        .map(|t| (t.label, t.label_en, t.blocks))
}
/// The item whose icon stands for a mining target: the ores in `ORES` order, then `EXTRA`.
const ICONS: [&str; COUNT] = [
    "minecraft:diamond",
    "minecraft:ancient_debris",
    "minecraft:emerald",
    "minecraft:gold_ingot",
    "minecraft:iron_ingot",
    "minecraft:copper_ingot",
    "minecraft:redstone",
    "minecraft:lapis_lazuli",
    "minecraft:coal",
    "minecraft:quartz",
    "minecraft:stone",
    "minecraft:cobblestone",
    "minecraft:dirt",
    "minecraft:sand",
    "minecraft:gravel",
    "minecraft:clay",
    "minecraft:oak_log",
    "minecraft:obsidian",
    "minecraft:glowstone",
    "minecraft:netherrack",
    "minecraft:sandstone",
    "minecraft:end_stone",
    "minecraft:pumpkin",
    "minecraft:prismarine",
    "minecraft:spyglass",
];
/// The icon item of a mining target index.
pub fn icon(index: u8) -> Option<&'static str> {
    ICONS.get(usize::from(index)).copied()
}
/// Every target index as a bit.
pub const ALL: u32 = (1 << COUNT) - 1;
/// A job that collects whichever of the selected targets is nearest.
pub const ANY: u8 = 200;
static SELECTION: AtomicU32 = AtomicU32::new(1);
/// The targets an `ANY` job collects. Read by the search worker too.
pub fn select(mask: u32) {
    SELECTION.store(mask & ALL, Ordering::Relaxed);
}
pub fn selection() -> u32 {
    SELECTION.load(Ordering::Relaxed)
}
pub fn matches(ore: u8, name: &str) -> bool {
    let one = |i: u8| {
        if i == CUSTOM {
            CUSTOM_BLOCKS
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .any(|b| b == name)
        } else {
            target(i).is_some_and(|(_, _, blocks)| blocks.contains(&name))
        }
    };
    if ore == ANY {
        let mask = selection();
        return (0..COUNT as u8).any(|i| mask & (1 << i) != 0 && one(i));
    }
    one(ore)
}
/// Plants and leaves that stand between the player and the block to mine and are cleared out
/// of the way (they break at once and are of no value).
pub fn clearable(name: &str) -> bool {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    n.ends_with("_leaves")
        || n.ends_with("grass")
        || n.ends_with("fern")
        || n.ends_with("sapling")
        || n.ends_with("tulip")
        || n.ends_with("_roots")
        || matches!(
            n,
            "dead_bush"
                | "vine"
                | "snow"
                | "leaf_litter"
                | "poppy"
                | "dandelion"
                | "blue_orchid"
                | "allium"
                | "azure_bluet"
                | "oxeye_daisy"
                | "cornflower"
                | "lily_of_the_valley"
                | "sunflower"
                | "lilac"
                | "rose_bush"
                | "peony"
                | "pink_petals"
                | "wildflowers"
        )
}
pub fn falling(name: &str) -> bool {
    matches!(
        name,
        "minecraft:sand"
            | "minecraft:red_sand"
            | "minecraft:gravel"
            | "minecraft:anvil"
            | "minecraft:chipped_anvil"
            | "minecraft:damaged_anvil"
    ) || name.ends_with("_concrete_powder")
}
pub fn safe_target(
    at: nav::Pos,
    position: [f64; 3],
    block: &mut impl FnMut(nav::Pos) -> Block,
) -> bool {
    if !block(at).ore {
        return false;
    }
    if position[1] > f64::from(at[1])
        && position[1] <= f64::from(at[1]) + 1.2
        && (position[0] - f64::from(at[0]) - 0.5).abs() <= 0.82
        && (position[2] - f64::from(at[2]) - 0.5).abs() <= 0.82
    {
        return false;
    }
    // Sand and gravel are mined with more of the same above them (a dune wall, a desert): the
    // block above only drops into the gap. For other ore a falling block above is a risk.
    if !block(at).falling && block([at[0], at[1] + 1, at[2]]).falling {
        return false;
    }
    let neighbors = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .map(|d| block([at[0] + d[0], at[1] + d[1], at[2] + d[2]]));
    // Water beside the block is the way to it under water, not a hazard; lava and unknown
    // terrain are.
    neighbors
        .iter()
        .any(|b| b.cell == nav::Cell::Air || b.soft || b.water)
        && neighbors
            .iter()
            .all(|b| b.cell != nav::Cell::Unknown && (b.cell != nav::Cell::Hazard || b.water))
}
/// Why a search found nothing, for the status line: how many blocks of the kind were seen and
/// where each one was given up on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanStats {
    /// Blocks of the kind seen in the scanned cubes, buried ones included.
    pub seen: u32,
    /// Those with an open side: the ones that can be mined without digging.
    pub candidates: u32,
    /// No side of the block was safe to mine it from.
    pub unsafe_: u32,
    /// Safe, but nowhere to stand beside it.
    pub no_stand: u32,
    /// A place to stand, but no walking route to it.
    pub no_path: u32,
}
pub fn plan(
    start: nav::Pos,
    excluded: &[nav::Pos],
    block: impl FnMut(nav::Pos) -> Block,
    canceled: impl Fn() -> bool,
) -> Option<(nav::Pos, nav::Path)> {
    plan_with_stats(start, excluded, block, canceled, &mut PlanStats::default())
}
/// The nearest target that can be walked to, scanned outwards in growing cubes so that the
/// blocks beside the player are always looked at first and a slow scan still has something.
pub fn plan_with_stats(
    start: nav::Pos,
    excluded: &[nav::Pos],
    mut block: impl FnMut(nav::Pos) -> Block,
    canceled: impl Fn() -> bool,
    stats: &mut PlanStats,
) -> Option<(nav::Pos, nav::Path)> {
    let began = Instant::now();
    let mut candidates = Vec::new();
    let mut done = -1;
    'scan: for radius in [3, 6, 10, SCAN_RADIUS] {
        for y in -radius.min(12)..=radius.min(12) {
            for z in -radius..=radius {
                if canceled() {
                    return None;
                }
                if began.elapsed() > Duration::from_millis(400) {
                    break 'scan;
                }
                for x in -radius..=radius {
                    if x.abs().max(y.abs()).max(z.abs()) <= done {
                        continue;
                    }
                    let at = [start[0] + x, start[1] + y, start[2] + z];
                    if !block(at).ore || excluded.contains(&at) {
                        continue;
                    }
                    stats.seen += 1;
                    // A block with every side closed is dug to by `plan_buried`; the nearest
                    // ones are often the sand under the player's feet, which would crowd out
                    // the blocks that are open.
                    let sides = [
                        [1, 0, 0],
                        [-1, 0, 0],
                        [0, 1, 0],
                        [0, -1, 0],
                        [0, 0, 1],
                        [0, 0, -1],
                    ]
                    .map(|d| block([at[0] + d[0], at[1] + d[1], at[2] + d[2]]));
                    // Leaves count as open: a trunk inside its crown is reached by clearing them
                    // on the way. But a block with a side open to the air comes first: the trunk
                    // and stumps in the open before the logs buried in foliage (it went for the
                    // nearest log through the leaves, and gave up on it after clearing a few).
                    let bare = sides.iter().any(|b| b.cell == nav::Cell::Air || b.water);
                    let covered = !bare && sides.iter().any(|b| b.soft);
                    if bare || covered {
                        let penalty = if covered { 400 } else { 0 };
                        candidates.push((x * x + y * y + z * z + penalty, at));
                    }
                }
            }
        }
        done = radius;
        if candidates.len() >= 24 {
            break;
        }
    }
    stats.candidates = candidates.len() as u32;
    candidates.sort_unstable();
    candidates.truncate(32);
    // A target under water is swum to, not walked to: the nearest one that is safe to mine is
    // kept in case nothing on dry land can be reached.
    let mut swim: Option<nav::Pos> = None;
    // The first places to stand are searched for one by one (the nearest block is usually in
    // reach, and one short search finds the way at once). After two places out of reach, every
    // place the player can walk to is found in one go and the rest are looked up in it: a whole
    // failed search for each one out of reach used to take planning up to its time limit.
    let mut misses = 0;
    let mut reach: Option<Option<nav::Explored>> = None;
    for (_, target) in candidates {
        let (mut safe, mut stand) = (false, false);
        for [x, z] in [[1, 0], [-1, 0], [0, 1], [0, -1], [0, 0]] {
            // Standing below the block reaches up a trunk: logs several blocks above the ground,
            // from beside the trunk or from inside a wide one (a 2x2 spruce cut from below).
            let heights: &[i32] = if x == 0 && z == 0 {
                &[-2, -3, -4, -5]
            } else {
                &[0, -1, 1, -2, -3, -4, -5]
            };
            for &y in heights {
                if canceled() {
                    return None;
                }
                if began.elapsed() > Duration::from_millis(900) {
                    return None;
                }
                let at = [target[0] + x, target[1] + y, target[2] + z];
                if !safe_target(target, nav::center(at), &mut block) {
                    continue;
                }
                safe = true;
                if !nav::standable(at, &mut |p| block(p).cell) {
                    continue;
                }
                stand = true;
                if misses < 2 {
                    if let Some(path) = nav::search(start, at, |p| block(p).cell, &canceled)
                        && path.complete
                    {
                        return Some((target, path));
                    }
                    misses += 1;
                    continue;
                }
                let explored =
                    reach.get_or_insert_with(|| nav::explore(start, |p| block(p).cell, &canceled));
                if let Some(path) = explored.as_ref().and_then(|e| e.path_to(at)) {
                    return Some((target, path));
                }
            }
        }
        let wet = [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ]
        .iter()
        .any(|d| block([target[0] + d[0], target[1] + d[1], target[2] + d[2]]).water);
        if wet && safe && swim.is_none() {
            swim = Some(target);
        }
        if !safe {
            stats.unsafe_ += 1;
        } else if !stand {
            stats.no_stand += 1;
        } else {
            stats.no_path += 1;
        }
    }
    // Swum to from where the player is: the route is the start alone, the swimming is done by
    // the walker in the water (`navigation_view`), the job mines once in reach.
    swim.map(|target| {
        (
            target,
            nav::Path {
                nodes: vec![start],
                complete: true,
            },
        )
    })
}
/// Whether a target is reached by swimming: water beside it.
pub fn underwater(target: nav::Pos, mut block: impl FnMut(nav::Pos) -> Block) -> bool {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .iter()
    .any(|d| block([target[0] + d[0], target[1] + d[1], target[2] + d[2]]).water)
}
/// Air left (of 300 ticks) under which a miner under water swims up for breath, and the air it
/// waits for at the surface before diving again.
pub const AIR_LOW: i32 = 90;
pub const AIR_FULL: i32 = 290;
/// How far below a block the miner stands to reach it from a column of blocks it builds under
/// itself: four blocks (the eye is 1.62 up, the reach 4.5).
pub const PILLAR_BELOW: i32 = 4;
/// A block of the kind high over the miner that no place to stand reaches (the top of a tall
/// tree once its trunk is cut from below): the nearest one in the miner's column or the ones
/// beside it, six to twenty blocks up, with the miner's column open up to where it would have
/// to stand. The miner builds a column under itself to reach it, then takes the column down.
pub fn overhead(feet: nav::Pos, mut block: impl FnMut(nav::Pos) -> Block) -> Option<nav::Pos> {
    for up in 6..=20 {
        for [x, z] in [
            [0, 0],
            [1, 0],
            [-1, 0],
            [0, 1],
            [0, -1],
            [1, 1],
            [1, -1],
            [-1, 1],
            [-1, -1],
        ] {
            let at = [feet[0] + x, feet[1] + up, feet[2] + z];
            if !block(at).ore {
                continue;
            }
            // Room to climb: the column over the head is clear up to the standing place and
            // the head above it.
            let stand = at[1] - PILLAR_BELOW;
            let clear = (feet[1] + 2..=stand + 1).all(|y| {
                block([feet[0], y, feet[2]]).cell == nav::Cell::Air
                    || (x == 0 && z == 0 && y > stand)
            });
            if clear {
                return Some(at);
            }
        }
    }
    None
}
/// Half-size of the cube searched for ore that has no open face yet.
pub const BURIED_RADIUS: i32 = 24;
/// The nearest ore of the kind that can be reached by digging, whether or not it is exposed,
/// with the route that gets next to it. `hints` are ores the player already sees marked by
/// the ore experiment; they are tried first. Nothing here edits the world.
pub fn plan_buried(
    start: nav::Pos,
    excluded: &[nav::Pos],
    hints: &[nav::Pos],
    can_place: bool,
    block: impl FnMut(nav::Pos) -> Block,
    canceled: impl Fn() -> bool,
) -> Option<(nav::Pos, nav::DigPath)> {
    let began = nav::PlanningInstant::now();
    let block = std::cell::RefCell::new(block);
    let read = |at: nav::Pos| (*block.borrow_mut())(at);
    let distance = |at: nav::Pos| {
        let [x, y, z] = [at[0] - start[0], at[1] - start[1], at[2] - start[2]];
        x * x + y * y + z * z
    };
    let mut candidates: Vec<(i32, nav::Pos)> = Vec::new();
    for &at in hints {
        if read(at).ore && !excluded.contains(&at) && !candidates.iter().any(|c| c.1 == at) {
            // A marked ore wins over an unmarked one of similar distance.
            candidates.push((distance(at) / 2, at));
        }
    }
    for y in -BURIED_RADIUS..=BURIED_RADIUS {
        for z in -BURIED_RADIUS..=BURIED_RADIUS {
            if canceled() || began.elapsed() > Duration::from_millis(300) {
                return None;
            }
            for x in -BURIED_RADIUS..=BURIED_RADIUS {
                let at = [start[0] + x, start[1] + y, start[2] + z];
                if read(at).ore && !excluded.contains(&at) && !candidates.iter().any(|c| c.1 == at)
                {
                    candidates.push((distance(at), at));
                }
            }
        }
    }
    candidates.sort_unstable();
    candidates.truncate(12);
    for (_, target) in candidates {
        if canceled() || began.elapsed() > Duration::from_millis(900) {
            return None;
        }
        // Digging down to sand or gravel goes through more of it; for other ore a falling block
        // in or above the way is left alone.
        let falling_target = read(target).falling;
        let path = nav::search_dig(
            start,
            target,
            true,
            can_place,
            |at| read(at).cell,
            |at| {
                let b = read(at);
                b.cell == nav::Cell::Solid
                    && b.breakable
                    && (falling_target || (!b.falling && !read([at[0], at[1] + 1, at[2]]).falling))
            },
            &canceled,
        );
        if let Some(path) = path.filter(|p| p.complete) {
            return Some((target, path));
        }
    }
    None
}
/// The next block to mine without a step: of the blocks within reach, the one nearest to the
/// block that was just broken (a vein, a column of sand, the next log), the nearest to the eye
/// among equals. `None` when there is none.
pub fn next_in_reach(
    last: Option<nav::Pos>,
    eye: [f64; 3],
    candidates: &[nav::Pos],
) -> Option<nav::Pos> {
    let anchor = last.map_or(eye, nav::center);
    candidates.iter().copied().min_by(|a, b| {
        let key = |at: &nav::Pos| {
            (
                nav::distance(nav::center(*at), anchor),
                nav::distance(nav::center(*at), eye),
            )
        };
        let (ka, kb) = (key(a), key(b));
        ka.0.total_cmp(&kb.0)
            .then(ka.1.total_cmp(&kb.1))
            .then(a.cmp(b))
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Searching,
    Approaching,
    Breaking,
    Confirming,
    /// Walking to the items a broken block dropped, so they are picked up before moving on.
    Collecting,
    Done,
    NoTarget,
    Refused,
    Tool,
    Inventory,
    Timeout,
}
/// Why a mining job stands idle instead of stopping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// No suitable tool with durability to spare is carried.
    Tool,
    /// The inventory has no free slot for the drops.
    Inventory,
    /// On a trip to the storage container to empty the inventory.
    Storage,
}
#[derive(Clone, Debug)]
pub struct Job {
    pub ore: u8,
    /// Blocks to mine; 0 mines until stopped.
    pub limit: u16,
    pub confirmed: u16,
    pub active: bool,
    pub phase: Phase,
    pub target: Option<nav::Pos>,
    pub excluded: Vec<nav::Pos>,
    /// Blocks given up on since one was last broken: the job ends only when this many in a row
    /// cannot be reached, not after so many over its whole length.
    pub misses: u8,
    pub started_ms: u64,
    /// The block that was broken last: its drops are collected around it.
    pub last: Option<nav::Pos>,
    /// The current target is something in the way of the real one (grass, leaves): breaking it
    /// is not counted, and the search starts again afterwards.
    pub blocker: bool,
    /// How many times in a row the server refused the current block.
    pub refusals: u8,
    /// What the job is waiting for (shown as idle, not stopped).
    pub wait: Option<Wait>,
    /// How many such things were cleared for the current block.
    pub blockers: u8,
    /// The dropped item being walked to, items given up on, and when the player got there.
    pub collecting: Option<u32>,
    pub ignored: Vec<u32>,
    pub arrived_ms: Option<u64>,
    start_sequence: Option<i32>,
    await_sequence: Option<i32>,
}
impl Job {
    pub fn excavation(target: nav::Pos) -> Self {
        let mut job = Self::new(0, 1).unwrap();
        job.ore = u8::MAX;
        job.select(target);
        job.phase = Phase::Breaking;
        job
    }
    pub fn new(ore: u8, limit: u16) -> Option<Self> {
        if usize::from(ore) >= COUNT && ore != ANY {
            return None;
        }
        Some(Self {
            ore,
            limit,
            confirmed: 0,
            active: true,
            phase: Phase::Searching,
            target: None,
            excluded: Vec::new(),
            misses: 0,
            started_ms: 0,
            last: None,
            blocker: false,
            refusals: 0,
            wait: None,
            blockers: 0,
            collecting: None,
            ignored: Vec::new(),
            arrived_ms: None,
            start_sequence: None,
            await_sequence: None,
        })
    }
    pub fn select(&mut self, target: nav::Pos) {
        self.target = Some(target);
        self.phase = Phase::Approaching;
        self.start_sequence = None;
        self.await_sequence = None;
    }
    /// Aims at something that blocks the way to the real target; the real one is looked up again
    /// once it is out of the way.
    pub fn clear_blocker(&mut self, at: nav::Pos) {
        self.target = Some(at);
        self.blocker = true;
        self.blockers += 1;
        self.phase = Phase::Breaking;
        self.start_sequence = None;
        self.await_sequence = None;
    }
    pub fn skip(&mut self) {
        self.blocker = false;
        if let Some(target) = self.target.take()
            && !self.excluded.contains(&target)
        {
            // The oldest are let go: a block out of reach then may be within reach later.
            if self.excluded.len() >= 256 {
                self.excluded.remove(0);
            }
            self.excluded.push(target);
        }
        self.misses = self.misses.saturating_add(1);
        // A dig of one given block (a route that breaks its way, `excavation`) has nothing else
        // to look for: skipping its block ends it, so the route plans again at once. It went on
        // "searching" for good, and the route stood still until its time ran out.
        // 32 blocks in a row given up on ends the job; a long job used to end after 32 over
        // its whole length (tree tops out of reach), with reachable blocks all round.
        self.phase = if self.misses >= 32 || self.ore == u8::MAX {
            self.active = false;
            Phase::NoTarget
        } else {
            Phase::Searching
        };
        self.start_sequence = None;
        self.await_sequence = None;
    }
    pub fn sent(&mut self, at: nav::Pos, action: i32, sequence: i32) {
        if self.target != Some(at) || !self.active || self.phase != Phase::Breaking {
            return;
        }
        if action == 0 {
            self.start_sequence = Some(sequence);
        }
        if action == 3 {
            self.await_sequence = Some(sequence);
            self.phase = Phase::Confirming;
        }
    }
    pub fn predicted_missing(&mut self) {
        if self.phase == Phase::Breaking && self.start_sequence.is_some() {
            self.await_sequence = self.start_sequence;
            self.phase = Phase::Confirming;
        }
    }
    /// The server did not let the block go (or never answered): break it again, up to three
    /// times in a row, then leave an ore block alone; a dig route cannot go round it and stops.
    pub fn refuse(&mut self) {
        self.refusals += 1;
        self.start_sequence = None;
        self.await_sequence = None;
        if self.refusals < 3 {
            self.phase = Phase::Breaking;
        } else {
            self.refusals = 0;
            if self.ore == u8::MAX {
                self.active = false;
                self.phase = Phase::Refused;
            } else {
                self.skip();
            }
        }
    }
    pub fn acknowledge(&mut self, sequence: i32, still_ore: bool) {
        let awaited = if matches!(self.phase, Phase::Confirming | Phase::Timeout) {
            self.await_sequence
        } else if self.phase == Phase::Breaking {
            self.start_sequence
        } else {
            None
        };
        if awaited.is_none_or(|s| sequence < s) {
            return;
        }
        if still_ore {
            if matches!(self.phase, Phase::Confirming | Phase::Timeout) {
                self.refuse();
            }
            return;
        }
        self.broken();
    }
    /// The block was broken (the server said so, or it has stayed gone long enough that the
    /// server would have put it back if it refused): on to the next.
    pub fn broken(&mut self) {
        self.refusals = 0;
        self.misses = 0;
        if self.blocker {
            // Cleared: not a mined block. Look for the real target again.
            self.blocker = false;
            self.target = None;
            self.start_sequence = None;
            self.await_sequence = None;
            self.phase = Phase::Searching;
            return;
        }
        self.blockers = 0;
        self.confirmed += 1;
        self.last = self.target;
        self.target = None;
        self.start_sequence = None;
        self.await_sequence = None;
        self.collecting = None;
        self.arrived_ms = None;
        self.phase = if self.limit > 0 && self.confirmed >= self.limit {
            self.active = false;
            Phase::Done
        } else if self.ore == u8::MAX {
            Phase::Searching
        } else {
            Phase::Collecting
        };
    }
    pub fn resume(&mut self) {
        if self.limit > 0 && self.confirmed >= self.limit {
            return;
        }
        self.active = true;
        if self.phase == Phase::Timeout && self.await_sequence.is_some() {
            self.phase = Phase::Confirming;
        }
        if self.phase != Phase::Confirming {
            self.phase = Phase::Searching;
            self.target = None;
            self.start_sequence = None;
            self.await_sequence = None;
        }
    }
    pub fn awaiting_confirmation(&self) -> bool {
        self.await_sequence.is_some() && matches!(self.phase, Phase::Confirming | Phase::Timeout)
    }
}
#[cfg(test)]
mod tree_tests {
    use super::*;
    /// A 2x2 spruce at x, z in 0..=1: its logs from y = 6 to y = 15 (the lower part cut), with
    /// leaves around the top logs; ground below y = 0.
    fn spruce(at: nav::Pos) -> Block {
        let trunk = (0..=1).contains(&at[0]) && (0..=1).contains(&at[2]);
        if trunk && (6..=15).contains(&at[1]) {
            Block {
                cell: nav::Cell::Solid,
                ore: true,
                falling: false,
                breakable: true,
                soft: false,
                water: false,
            }
        } else if (9..=15).contains(&at[1])
            && (-1..=2).contains(&at[0])
            && (-1..=2).contains(&at[2])
        {
            Block {
                cell: nav::Cell::Solid,
                breakable: true,
                soft: true,
                water: false,
                ..Block::default()
            }
        } else if at[1] < 0 {
            Block {
                cell: nav::Cell::Solid,
                breakable: true,
                ..Block::default()
            }
        } else {
            Block {
                cell: nav::Cell::Air,
                ..Block::default()
            }
        }
    }
    #[test]
    fn a_log_in_the_open_is_mined_before_a_nearer_one_buried_in_leaves() {
        // Flat ground; a log up in a crown three blocks over the ground, two east, wrapped in
        // leaves on all six sides (reachable: from the ground beside it, below the crown), and a
        // log five blocks west standing in the open. The buried one is nearer.
        let covered = [2, 3, 0];
        let open = [-5, 0, 0];
        let world = |p: nav::Pos| {
            let leaf = p != covered
                && (p[0] - covered[0]).abs() <= 1
                && (p[2] - covered[2]).abs() <= 1
                && (-1..=1).contains(&(p[1] - covered[1]));
            Block {
                cell: if p[1] < 0 || p == covered || p == open || leaf {
                    nav::Cell::Solid
                } else {
                    nav::Cell::Air
                },
                ore: p == covered || p == open,
                breakable: true,
                soft: leaf,
                ..Block::default()
            }
        };
        let (target, path) = plan([0, 0, 0], &[], world, || false).unwrap();
        assert_eq!(target, open);
        assert!(path.complete);
    }
    #[test]
    fn a_long_job_ends_only_after_many_misses_in_a_row() {
        let mut job = Job::new(0, 0).unwrap();
        // Hundreds of blocks out of reach over the job, each time with a block mined between:
        // it goes on.
        for i in 0..300 {
            job.select([i, 64, 0]);
            job.skip();
            assert!(job.active, "stopped after {i} misses with mining between");
            job.select([i, 64, 1]);
            job.phase = Phase::Confirming;
            job.broken();
        }
        assert!(job.excluded.len() <= 256);
        // 32 in a row: it ends.
        for i in 0..32 {
            assert!(job.active);
            job.select([i, 70, 5]);
            job.skip();
        }
        assert!(!job.active);
        assert_eq!(job.phase, Phase::NoTarget);
    }
    #[test]
    fn a_dig_of_one_block_ends_when_its_block_is_skipped() {
        let mut dig = Job::excavation([3, 64, 0]);
        assert!(dig.active && dig.phase == Phase::Breaking);
        dig.skip();
        // Nothing else to look for: ended, so the route plans again instead of waiting.
        assert!(!dig.active);
        assert_eq!(dig.phase, Phase::NoTarget);
        // An ore job goes on looking after a skip.
        let mut ore = Job::new(0, 1).unwrap();
        ore.select([1, 2, 3]);
        ore.skip();
        assert!(ore.active && ore.phase == Phase::Searching);
    }
    #[test]
    fn a_tall_trunk_out_of_reach_is_climbed_to_and_leaves_count_as_open() {
        // Inside the cut trunk on the ground: nothing stands within reach, the trunk overhead
        // is found, at its lowest log.
        assert!(plan([0, 0, 0], &[], spruce, || false).is_none());
        let log = overhead([0, 0, 0], spruce).unwrap();
        assert_eq!(log, [0, 6, 0]);
        // From the top of a column four below it, the log is a target.
        let on_column = |at: nav::Pos| {
            if at[0] == 0 && at[2] == 0 && (0..2).contains(&at[1]) {
                Block {
                    cell: nav::Cell::Solid,
                    breakable: true,
                    ..Block::default()
                }
            } else {
                spruce(at)
            }
        };
        assert!(plan([0, 2, 0], &[], on_column, || false).is_some());
        // A log inside the crown (leaves on every outer side) is open: the leaves are cleared.
        assert!(safe_target([0, 12, 0], [-0.5, 12.0, 0.5], &mut spruce));
        // Nothing overhead on open ground.
        assert!(overhead([10, 0, 10], spruce).is_none());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_target_has_a_label_and_blocks_and_ores_keep_their_indices() {
        assert_eq!(COUNT, ORES.len() + 15);
        for index in (0..COUNT as u8).filter(|i| *i != CUSTOM) {
            let (ru, en, blocks) = target(index).unwrap();
            assert!(!ru.is_empty() && !en.is_empty() && !blocks.is_empty());
            assert!(blocks.iter().all(|b| b.starts_with("minecraft:")));
            assert!(matches(index, blocks[0]));
        }
        assert!(target(COUNT as u8).is_none());
        assert!(matches(0, "minecraft:diamond_ore"));
        assert!(matches(ORES.len() as u8, "minecraft:stone"));
        assert!(!matches(ORES.len() as u8, "minecraft:diamond_ore"));
        assert!(Job::new(COUNT as u8 - 1, 8).is_some());
        assert!(Job::new(ANY, 8).is_some());
        select(1 | 1 << ORES.len());
        assert!(matches(ANY, "minecraft:diamond_ore"));
        assert!(matches(ANY, "minecraft:stone"));
        assert!(!matches(ANY, "minecraft:oak_log"));
        select(u32::MAX);
        assert_eq!(selection(), ALL);
        select(1);
        assert!(Job::new(COUNT as u8, 8).is_none());
    }
    #[test]
    fn counts_only_confirmed_breaks_and_refuses_server_rejections() {
        let mut job = Job::new(0, 2).unwrap();
        job.select([2, 0, 0]);
        job.phase = Phase::Breaking;
        job.sent([2, 0, 0], 0, 5);
        job.acknowledge(5, true);
        assert_eq!(job.confirmed, 0);
        assert!(job.active);
        job.sent([2, 0, 0], 3, 6);
        job.acknowledge(5, false);
        assert_eq!(job.confirmed, 0);
        job.acknowledge(6, false);
        job.acknowledge(6, false);
        assert_eq!(job.confirmed, 1);
        job.select([3, 0, 0]);
        job.phase = Phase::Breaking;
        job.sent([3, 0, 0], 0, 7);
        job.sent([3, 0, 0], 3, 8);
        job.acknowledge(8, true);
        // A first refusal is tried again; three in a row leave an ore block alone.
        assert_eq!(
            (job.phase, job.active, job.refusals),
            (Phase::Breaking, true, 1)
        );
        for n in 0..2 {
            job.sent([3, 0, 0], 3, 20 + n);
            job.acknowledge(20 + n, true);
        }
        assert_eq!(job.phase, Phase::Searching);
        assert!(job.active && job.excluded.contains(&[3, 0, 0]));
        assert_eq!(job.confirmed, 1);
        // A dig route (a tunnel) stops after three refusals: it cannot go round the block.
        let mut dig = Job::excavation([4, 0, 0]);
        for n in 0..3 {
            dig.sent([4, 0, 0], 3, 30 + n);
            dig.acknowledge(30 + n, true);
        }
        assert_eq!(dig.phase, Phase::Refused);
        assert!(!dig.active);
    }
    /// A desert: sand to y = -1 (every sand block has more sand or air above it) and a dune
    /// wall of sand three blocks high at x = 4.
    fn desert(at: nav::Pos) -> Block {
        let sand = Block {
            cell: nav::Cell::Solid,
            ore: true,
            falling: true,
            breakable: true,
            soft: false,
            water: false,
        };
        if at[1] < 0 || (at[0] == 4 && (0..3).contains(&at[1])) {
            sand
        } else {
            Block {
                cell: nav::Cell::Air,
                ..Block::default()
            }
        }
    }
    #[test]
    fn sand_is_found_in_a_desert_even_with_sand_stacked_above_it() {
        let mut stats = PlanStats::default();
        let (target, path) =
            plan_with_stats([0, 0, 0], &[], desert, || false, &mut stats).expect("sand to mine");
        assert!(path.complete);
        assert!(stats.candidates > 0);
        // The nearest block is mined, not one far away.
        let d = target[0] * target[0] + target[1] * target[1] + target[2] * target[2];
        assert!(d <= 4, "{target:?}");
        // The dune wall: only its blocks count, and they are still reachable.
        let wall_only = |at: nav::Pos| {
            let mut b = desert(at);
            b.ore = at[0] == 4 && (0..3).contains(&at[1]);
            b
        };
        let (target, _) = plan([0, 0, 0], &[], wall_only, || false).expect("a wall block");
        assert_eq!(target[0], 4);
        // Other ore with a falling block above it is still left alone.
        let risky = |at: nav::Pos| {
            let mut b = desert(at);
            b.ore = at == [4, 0, 0];
            b.falling = at != [4, 0, 0];
            b
        };
        let mut stats = PlanStats::default();
        assert!(plan_with_stats([0, 0, 0], &[], risky, || false, &mut stats).is_none());
        assert_eq!((stats.candidates, stats.unsafe_), (1, 1));
    }
    /// A ridge: one sand column to y = -1 in the middle of pits whose floor is at y = -4.
    fn ridge(at: nav::Pos) -> Block {
        let sand = Block {
            cell: nav::Cell::Solid,
            ore: true,
            falling: true,
            breakable: true,
            soft: false,
            water: false,
        };
        if at[1] <= -4 || (at[0] == 0 && at[2] == 0 && at[1] <= -1) {
            sand
        } else {
            Block {
                cell: nav::Cell::Air,
                ..Block::default()
            }
        }
    }
    #[test]
    fn the_player_walks_down_a_three_block_drop_to_reach_the_sand() {
        // On the ridge every neighbour is three blocks lower: a walk steps off the edge.
        let (target, path) =
            plan([0, 0, 0], &[], ridge, || false).expect("a walk down into the pit");
        assert!(ridge(target).ore && path.complete);
        assert!(path.nodes.iter().any(|n| n[1] <= -3));
    }
    /// A sandstone canyon floor: rock everywhere but the player's cell and the one above it,
    /// with a layer of sand (the only ore) seven blocks up.
    fn canyon(at: nav::Pos) -> Block {
        let rock = Block {
            cell: nav::Cell::Solid,
            ore: false,
            falling: false,
            breakable: true,
            soft: false,
            water: false,
        };
        match at[1] {
            0 | 1 if at[0] == 0 && at[2] == 0 => Block {
                cell: nav::Cell::Air,
                ..Block::default()
            },
            y if y < 7 => rock,
            7 => Block {
                ore: true,
                falling: true,
                ..rock
            },
            _ => Block {
                cell: nav::Cell::Air,
                ..Block::default()
            },
        }
    }
    #[test]
    fn buried_ore_scan_stops_at_its_deadline() {
        let _clock = nav::TestClock::stepped(Duration::from_millis(300));
        let mut reads = 0;
        assert!(
            plan_buried(
                [0, 0, 0],
                &[],
                &[],
                true,
                |at| {
                    reads += 1;
                    canyon(at)
                },
                || false,
            )
            .is_none()
        );
        assert_eq!(reads, (2 * BURIED_RADIUS + 1) as usize);
    }
    #[test]
    fn a_way_up_is_dug_through_rock_to_sand_overhead() {
        let _clock = nav::TestClock::stepped(Duration::from_micros(1));
        // Nothing is open: no walk and nothing in reach, so the planner has to dig a stair up.
        assert!(plan([0, 0, 0], &[], canyon, || false).is_none());
        let (target, route) = plan_buried([0, 0, 0], &[], &[], true, canyon, || false)
            .expect("a stair dug up through the sandstone");
        assert_eq!(target[1], 7);
        assert!(
            route.complete && route.steps.len() >= 5,
            "{}",
            route.steps.len()
        );
        assert!(route.steps.iter().any(|step| !step.dig.is_empty()));
    }
    #[test]
    fn the_next_block_is_the_one_beside_the_last_break() {
        let eye = [0.5, 1.6, 0.5];
        let near_eye = [1, 0, 0];
        let beside_last = [3, 0, 1];
        assert_eq!(
            next_in_reach(Some([3, 0, 2]), eye, &[near_eye, beside_last]),
            Some(beside_last)
        );
        // With no block broken yet the nearest to the eye is taken.
        assert_eq!(
            next_in_reach(None, eye, &[beside_last, near_eye]),
            Some(near_eye)
        );
        assert_eq!(next_in_reach(None, eye, &[]), None);
    }
    #[test]
    fn instant_breaks_and_paused_inflight_confirmations_preserve_the_limit() {
        let mut job = Job::new(0, 1).unwrap();
        job.select([2, 0, 0]);
        job.phase = Phase::Breaking;
        job.sent([2, 0, 0], 0, 4);
        job.predicted_missing();
        job.active = false;
        job.acknowledge(4, false);
        assert_eq!(job.confirmed, 1);
        assert_eq!(job.phase, Phase::Done);
        job.resume();
        assert!(!job.active);
        assert!(Job::new(COUNT as u8, 1).is_none());
        // No limit is allowed now: 0 mines until stopped.
        assert!(Job::new(0, 0).is_some());
        let mut late = Job::excavation([1, 0, 0]);
        late.sent([1, 0, 0], 0, 5);
        late.sent([1, 0, 0], 3, 6);
        late.phase = Phase::Timeout;
        late.active = false;
        assert!(late.awaiting_confirmation());
        late.resume();
        assert_eq!(late.phase, Phase::Confirming);
        late.active = false;
        late.acknowledge(6, false);
        assert_eq!(late.phase, Phase::Done);
        assert!(!late.active);
        assert_eq!(late.confirmed, 1);
    }
    #[test]
    fn plans_a_dig_route_to_buried_ore_and_skips_excluded_or_unbreakable_rock() {
        let _clock = nav::TestClock::stepped(Duration::from_micros(1));
        let ore = [5, 0, 0];
        let world = |p: nav::Pos| Block {
            cell: if p[1] < 0 || (p[0] >= 1 && p[1] <= 20) {
                nav::Cell::Solid
            } else {
                nav::Cell::Air
            },
            ore: p == ore,
            falling: false,
            breakable: true,
            soft: false,
            water: false,
        };
        // Nothing is exposed, so the exposed-ore planner finds nothing here.
        assert!(plan([0, 0, 0], &[], world, || false).is_none());
        let (target, path) = plan_buried([0, 0, 0], &[], &[], false, world, || false).unwrap();
        assert_eq!(target, ore);
        assert!(path.complete);
        assert!(path.steps.iter().all(|s| !s.dig.is_empty()));
        let last = path.steps.last().unwrap().to;
        assert_eq!((last[0] - ore[0]).abs() + (last[2] - ore[2]).abs(), 1);
        // Excluded ore and a sealed-off ore are not routed to.
        assert!(plan_buried([0, 0, 0], &[ore], &[], false, world, || false).is_none());
        let sealed = |p: nav::Pos| Block {
            breakable: false,
            soft: false,
            water: false,
            ..world(p)
        };
        assert!(plan_buried([0, 0, 0], &[], &[], false, sealed, || false).is_none());
        assert!(plan_buried([0, 0, 0], &[], &[], false, world, || true).is_none());
        // A hint is accepted only while the world still shows an ore there.
        assert!(plan_buried([0, 0, 0], &[ore], &[[9, 0, 0]], false, world, || false).is_none());
        let (target, _) = plan_buried([0, 0, 0], &[], &[ore], false, world, || false).unwrap();
        assert_eq!(target, ore);
    }
    #[test]
    fn plans_only_reachable_exposed_ore_and_never_mines_its_support() {
        let mut controller = nav::Navigator::default();
        controller.begin([1, 0, 0], true);
        controller.precise = true;
        controller.accept(Some(nav::Path {
            nodes: vec![[0, 0, 0], [1, 0, 0]],
            complete: true,
        }));
        assert_ne!(
            controller.input([1.3, 0., 0.5], 0., true),
            nav::Input::default()
        );
        assert_eq!(controller.status, nav::Status::Walking);
        assert_eq!(
            controller.input([1.45, 0., 0.5], 0., true),
            nav::Input::default()
        );
        assert_eq!(controller.status, nav::Status::Arrived);
        let ore = [2, 0, 0];
        let mut block = |p: nav::Pos| Block {
            cell: if p == ore || p[1] < 0 {
                nav::Cell::Solid
            } else {
                nav::Cell::Air
            },
            ore: p == ore,
            falling: false,
            breakable: true,
            soft: false,
            water: false,
        };
        let (target, path) = plan([0, 0, 0], &[], &mut block, || false).unwrap();
        assert_eq!(target, ore);
        assert!(path.complete);
        assert!(!safe_target(ore, [2.5, 1., 0.5], &mut block));
        assert!(plan([0, 0, 0], &[ore], &mut block, || false).is_none());
        assert!(plan([0, 0, 0], &[], &mut block, || true).is_none());
        assert!(!safe_target(
            ore,
            [1.5, 0., 0.5],
            &mut |p| if p == [2, 1, 0] {
                Block {
                    cell: nav::Cell::Solid,
                    ore: false,
                    falling: true,
                    breakable: true,
                    soft: false,
                    water: false,
                }
            } else {
                block(p)
            }
        ));
        assert!(!safe_target(
            ore,
            [1.5, 0., 0.5],
            &mut |p| if p == [2, 1, 0] {
                Block {
                    cell: nav::Cell::Hazard,
                    ore: false,
                    falling: false,
                    breakable: true,
                    soft: false,
                    water: false,
                }
            } else {
                block(p)
            }
        ));
    }
    #[test]
    fn every_target_has_an_icon_item() {
        for i in 0..COUNT as u8 {
            let item = icon(i).unwrap();
            assert!(item.starts_with("minecraft:"), "{i}: {item}");
            // The icon is an item that the target actually yields or is made of.
            let (_, _, blocks) = target(i).unwrap();
            assert!(i == CUSTOM || !blocks.is_empty());
        }
        assert_eq!(icon(COUNT as u8), None);
    }
    #[test]
    fn any_block_can_be_picked_and_targets_under_water_are_swum_to() {
        set_custom(Vec::new());
        assert!(!matches(CUSTOM, "minecraft:white_terracotta"));
        assert!(toggle_custom("minecraft:white_terracotta"));
        assert!(matches(CUSTOM, "minecraft:white_terracotta"));
        assert!(!toggle_custom("minecraft:white_terracotta"));
        assert!(custom().is_empty());
        assert!(matches(CUSTOM - 1, "minecraft:prismarine_bricks"));
        // A prismarine block on the sea floor, water all around and above, no dry land: it is
        // the target, swum to from where the player is.
        let sea = |at: nav::Pos| {
            if at == [3, 0, 0] {
                Block {
                    cell: nav::Cell::Solid,
                    ore: true,
                    breakable: true,
                    ..Block::default()
                }
            } else if at[1] < 0 {
                Block {
                    cell: nav::Cell::Solid,
                    breakable: true,
                    ..Block::default()
                }
            } else {
                Block {
                    cell: nav::Cell::Hazard,
                    water: true,
                    ..Block::default()
                }
            }
        };
        let (target, path) = plan([0, 4, 0], &[], sea, || false).unwrap();
        assert_eq!(target, [3, 0, 0]);
        assert_eq!(path.nodes, vec![[0, 4, 0]]);
        assert!(underwater(target, sea));
        // Lava beside a block is still a reason to leave it.
        let lava = |at: nav::Pos| {
            if at == [3, 1, 0] {
                Block {
                    cell: nav::Cell::Hazard,
                    ..Block::default()
                }
            } else {
                sea(at)
            }
        };
        assert!(!safe_target([3, 0, 0], [0.5, 4.0, 0.5], &mut { lava }));
    }
    #[test]
    fn an_unlimited_job_collects_drops_after_each_block_and_never_finishes() {
        let mut job = Job::new(0, 0).unwrap();
        for n in 1..=100u16 {
            job.select([2, 0, 0]);
            job.phase = Phase::Breaking;
            job.sent([2, 0, 0], 0, i32::from(n));
            job.sent([2, 0, 0], 3, i32::from(n));
            job.acknowledge(i32::from(n), false);
            assert_eq!(job.confirmed, n);
            assert!(job.active);
            // The drops are picked up before the next block is looked for.
            assert_eq!(job.phase, Phase::Collecting);
            assert_eq!(job.last, Some([2, 0, 0]));
            job.phase = Phase::Searching;
        }
    }
    #[test]
    fn grass_and_leaves_in_the_way_are_cleared_without_counting() {
        assert!(clearable("minecraft:short_grass") && clearable("minecraft:oak_leaves"));
        assert!(clearable("minecraft:fern") && clearable("minecraft:poppy"));
        assert!(!clearable("minecraft:grass_block") && !clearable("minecraft:oak_log"));
        assert!(!clearable("minecraft:torch") && !clearable("minecraft:wheat"));
        let mut job = Job::new(ANY, 0).unwrap();
        job.select([4, 0, 0]);
        job.phase = Phase::Breaking;
        job.clear_blocker([3, 0, 0]);
        assert_eq!(
            (job.blockers, job.target, job.blocker),
            (1, Some([3, 0, 0]), true)
        );
        job.sent([3, 0, 0], 0, 1);
        job.sent([3, 0, 0], 3, 2);
        job.acknowledge(2, false);
        // Nothing was mined; the search starts over for the real target.
        assert_eq!(
            (job.confirmed, job.phase, job.target),
            (0, Phase::Searching, None)
        );
        assert!(!job.blocker && job.active);
        // A real block resets the count of blockers.
        job.blockers = 3;
        job.select([4, 0, 0]);
        job.phase = Phase::Breaking;
        job.sent([4, 0, 0], 0, 3);
        job.sent([4, 0, 0], 3, 4);
        job.acknowledge(4, false);
        assert_eq!((job.confirmed, job.blockers), (1, 0));
    }
}
