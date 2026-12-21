use crate::{
    language::Language,
    relay_dispatch,
    relay_types::Peer,
    seed_map as catalog,
    seed_poi::{Found, Poi},
};
use mod_api::{LegacyRandomSource, RandomSource};
use std::{
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy)]
struct Set {
    id: &'static str,
    spacing: i32,
    separation: i32,
    salt: i64,
    triangular: bool,
}

const SETS: &[Set] = &[
    Set {
        id: "village_plains",
        spacing: 34,
        separation: 8,
        salt: 10387312,
        triangular: false,
    },
    Set {
        id: "ancient_city",
        spacing: 24,
        separation: 8,
        salt: 20083232,
        triangular: false,
    },
    Set {
        id: "desert_pyramid",
        spacing: 32,
        separation: 8,
        salt: 14357617,
        triangular: false,
    },
    Set {
        id: "end_city",
        spacing: 20,
        separation: 11,
        salt: 10387313,
        triangular: true,
    },
    Set {
        id: "igloo",
        spacing: 32,
        separation: 8,
        salt: 14357618,
        triangular: false,
    },
    Set {
        id: "jungle_pyramid",
        spacing: 32,
        separation: 8,
        salt: 14357619,
        triangular: false,
    },
    Set {
        id: "fortress",
        spacing: 27,
        separation: 4,
        salt: 30084232,
        triangular: false,
    },
    Set {
        id: "monument",
        spacing: 32,
        separation: 5,
        salt: 10387313,
        triangular: true,
    },
    Set {
        id: "ocean_ruin_cold",
        spacing: 20,
        separation: 8,
        salt: 14357621,
        triangular: false,
    },
    Set {
        id: "pillager_outpost",
        spacing: 32,
        separation: 8,
        salt: 165745296,
        triangular: false,
    },
    Set {
        id: "ruined_portal",
        spacing: 40,
        separation: 15,
        salt: 34222645,
        triangular: false,
    },
    Set {
        id: "shipwreck",
        spacing: 24,
        separation: 4,
        salt: 165745295,
        triangular: false,
    },
    Set {
        id: "swamp_hut",
        spacing: 32,
        separation: 8,
        salt: 14357620,
        triangular: false,
    },
    Set {
        id: "trail_ruins",
        spacing: 34,
        separation: 8,
        salt: 83469867,
        triangular: false,
    },
    Set {
        id: "trial_chambers",
        spacing: 34,
        separation: 12,
        salt: 94251327,
        triangular: false,
    },
    Set {
        id: "mansion",
        spacing: 80,
        separation: 20,
        salt: 10387319,
        triangular: true,
    },
];

fn candidate(set: Set, seed: i64, rx: i32, rz: i32) -> [f64; 2] {
    let mixed = seed
        .wrapping_add(set.salt)
        .wrapping_add(i64::from(rx).wrapping_mul(341873128712))
        .wrapping_add(i64::from(rz).wrapping_mul(132897987541));
    let mut random = LegacyRandomSource::new(mixed);
    let bound = set.spacing - set.separation;
    [rx, rz].map(|r| {
        let n = random.next_int_bound(bound);
        let offset = if set.triangular {
            (n + random.next_int_bound(bound)) / 2
        } else {
            n
        };
        (f64::from(r) * f64::from(set.spacing) + f64::from(offset)) * 16. + 8.
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub scope: String,
    pub seed: Option<i64>,
    pub sharing: bool,
    pub group: usize,
}

struct Layer {
    choice: Choice,
    found: Found,
    last: Option<Instant>,
    cursor: usize,
    frames: Vec<String>,
}

static LAYER: Mutex<Option<Layer>> = Mutex::new(None);
fn lock() -> std::sync::MutexGuard<'static, Option<Layer>> {
    LAYER.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn reset() {
    *lock() = None;
}
pub(crate) fn choice(scope: &str) -> Choice {
    lock()
        .as_ref()
        .filter(|l| l.choice.scope == scope)
        .map(|l| l.choice.clone())
        .unwrap_or_else(|| Choice {
            scope: scope.to_owned(),
            seed: None,
            sharing: false,
            group: 0,
        })
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn sets(dimension: usize) -> impl Iterator<Item = Set> {
    SETS.iter().copied().filter(move |s| {
        catalog::structure_index(s.id)
            .is_some_and(|i| catalog::STRUCTURES[i].group.dimension() == dimension)
    })
}
fn dim(id: &str) -> Option<usize> {
    catalog::DIMENSIONS.iter().position(|v| *v == id)
}

pub(crate) fn label(c: &Choice, dimension: &str, l: Language) -> String {
    let Some(d) = dim(dimension) else {
        return "—".into();
    };
    let Some(set) = sets(d).nth(c.group % sets(d).count().max(1)) else {
        return "—".into();
    };
    match set.id {
        "village_plains" => l.text("Деревни", "Villages"),
        "fortress" => l.text("Крепости / бастионы", "Fortresses / bastions"),
        "ocean_ruin_cold" => l.text("Руины", "Ocean ruins"),
        _ => catalog::STRUCTURES[catalog::structure_index(set.id).unwrap()].label_in(l),
    }
    .to_owned()
}

pub(crate) fn apply(expected: &Choice, value: &str, action: u8) -> bool {
    if crate::TEST_PREVIEW || expected.scope.is_empty() || choice(&expected.scope) != *expected {
        return false;
    }
    let mut guard = lock();
    if action == 0 {
        let Ok(seed) = crate::seed_world::parse(value) else {
            return false;
        };
        if seed == expected.seed {
            return true;
        }
        *guard = if let Some(seed) = seed {
            let Ok(found) = Found::empty(&expected.scope, seed) else {
                return false;
            };
            Some(Layer {
                choice: Choice {
                    seed: Some(seed),
                    sharing: false,
                    group: 0,
                    ..expected.clone()
                },
                found,
                cursor: 0,
                last: None,
                frames: Vec::new(),
            })
        } else {
            None
        };
        return true;
    }
    let Some(layer) = guard.as_mut().filter(|l| l.choice == *expected) else {
        return false;
    };
    match action {
        1 => layer.choice.group = layer.choice.group.wrapping_add(1),
        2 => {
            layer.choice.sharing = !layer.choice.sharing;
            layer.cursor = 0;
            layer.last = None;
        }
        _ => return false,
    }
    true
}

pub(crate) struct Point {
    pub at: [f64; 2],
    pub found: bool,
    pub by: String,
    pub poi: Poi,
}

pub(crate) fn points(
    c: &Choice,
    dimension: &str,
    center: [f64; 2],
    bpp: f64,
    aspect: f64,
) -> Vec<Point> {
    let (Some(seed), Some(d)) = (c.seed, dim(dimension)) else {
        return Vec::new();
    };
    let Some(set) = sets(d).nth(c.group % sets(d).count().max(1)) else {
        return Vec::new();
    };
    let view = crate::claim_map::View {
        center,
        blocks_per_pixel: bpp as f32,
    };
    let Some(([x, z], [end_x, end_z])) = catalog::region_bounds(view, aspect as f32, set.spacing)
    else {
        return Vec::new();
    };
    if (end_x - x + 1) * (end_z - z + 1) > 1024 {
        return Vec::new();
    }
    let guard = lock();
    let Some(layer) = guard.as_ref().filter(|l| l.choice == *c) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for rx in x..=end_x {
        for rz in z..=end_z {
            let at = candidate(set, seed, rx, rz);
            if let Some(poi) = Poi::new(d, set.id, at) {
                result.push(Point {
                    at,
                    found: layer.found.contains(&poi),
                    by: layer.found.marked_by(&poi).unwrap_or_default().into(),
                    poi,
                });
            }
        }
    }
    result
}

pub(crate) fn toggle(c: &Choice, poi: Poi) {
    if let Some(layer) = lock().as_mut().filter(|l| l.choice == *c)
        && layer.found.toggle(poi, now()).is_ok()
    {
        layer.frames = layer.found.frames();
        layer.cursor = 0;
    }
}

pub(crate) fn receive(scope: &str, peer: &Peer, body: &str) {
    if let Some(layer) = lock()
        .as_mut()
        .filter(|l| l.choice.scope == scope && l.choice.sharing)
        && layer.found.receive(body, &peer.name, now()) == Ok(true)
    {
        layer.frames = layer.found.frames();
    }
}

pub(crate) fn send(scope: &str, peers: &[Peer]) {
    if peers.is_empty() {
        return;
    }
    let next = {
        let mut guard = lock();
        let Some(l) = guard
            .as_mut()
            .filter(|l| l.choice.sharing && l.choice.scope == scope && !l.frames.is_empty())
        else {
            return;
        };
        let total = peers.len() * l.frames.len();
        if l.last.is_some_and(|at| {
            at.elapsed() < Duration::from_secs(if l.cursor == 0 { 30 } else { 1 })
        }) {
            return;
        }
        l.cursor %= total;
        let msg = (
            &peers[l.cursor % peers.len()],
            l.frames[l.cursor / peers.len()].clone(),
        );
        l.cursor = (l.cursor + 1) % total;
        l.last = Some(Instant::now());
        msg
    };
    let (p, body) = next;
    if relay_dispatch::is_single_peer(&p.code, p.uuid, &p.name) {
        let _ = relay_dispatch::feature_send(&p.code, &body);
    }
}

#[test]
fn candidates_remain_inside_their_region_across_negative_world_coordinates() {
    for s in SETS {
        assert!(catalog::structure_index(s.id).is_some());
        for region in [-100, -1, 0, 1, 100] {
            for at in candidate(*s, i64::MAX, region, region) {
                let offset = (at as i32 - 8).div_euclid(16) - region * s.spacing;
                assert!((0..s.spacing - s.separation).contains(&offset));
            }
        }
    }
}
