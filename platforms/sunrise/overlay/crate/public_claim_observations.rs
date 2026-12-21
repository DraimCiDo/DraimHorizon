use crate::{claim_map, claim_observations as model, public_session, runtime};
use mod_api::ClientHost;
use std::{
    collections::{BTreeSet, VecDeque},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(10);
const PENDING_LIMIT: usize = 8;
const MAX_COORDINATE: f64 = 30_000_000.0;
const MAX_DRAWN_CLAIMS: usize = 192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Session {
    server: String,
    account: u128,
    epoch: u64,
    dimension: String,
}

pub(crate) fn session(host: &dyn ClientHost) -> Option<Session> {
    if crate::TEST_PREVIEW || !host.on(runtime::ID) {
        return None;
    }
    let server = host.client_session().client_server()?;
    let address = server.address?;
    if server.integrated_local || !runtime::is_horizon_smp(address) {
        return None;
    }
    let player = host.local_player()?;
    Some(Session {
        server: address.to_ascii_lowercase(),
        account: player.uuid(),
        epoch: player.entity().epoch().get(),
        dimension: player.dimension(host)?.to_string(),
    })
}

#[derive(Default)]
struct State {
    session: Option<Session>,
    breaks: model::BreakEvidence,
    pending: VecDeque<(i32, i32, Instant)>,
    book: model::Observations,
}

impl State {
    fn attack(&mut self, current: Session, pos: [i32; 3], now: u64) {
        if self.session.as_ref() != Some(&current) {
            *self = Self { session: Some(current.clone()), ..Self::default() };
        }
        self.breaks.attempt(&current.dimension, pos, now);
    }

    fn denial(&mut self, current: &Session, text: &str, reporter: String, now: u64) -> bool {
        if self.session.as_ref() != Some(current) { return false }
        let Some((claim, owner)) = self.breaks.denial(&current.dimension, text, now) else { return false };
        let at = self.book.revision.saturating_add(1);
        self.book.merge(model::Record { claim, owner: Some(owner), at, reporter }, at).unwrap_or(false)
    }

    fn prune(&mut self, now: Instant) {
        self.pending
            .retain(|(_, _, at)| now.saturating_duration_since(*at) < WINDOW);
    }

    fn request(&mut self, session: Session, x: i32, z: i32, now: Instant) {
        if self.session.as_ref() != Some(&session) {
            *self = Self {
                session: Some(session),
                ..Self::default()
            };
        }
        self.prune(now);
        self.pending.retain(|(px, pz, _)| (*px, *pz) != (x, z));
        if self.pending.len() == PENDING_LIMIT {
            self.pending.pop_front();
        }
        self.pending.push_back((x, z, now));
    }

    fn accept(
        &mut self,
        current: &Session,
        reply: (i32, i32, Option<String>),
        reporter: String,
        now: Instant,
    ) -> bool {
        if self.session.as_ref() != Some(current) {
            return false;
        }
        let (x, z, owner) = reply;
        self.prune(now);
        let Some(i) = self
            .pending
            .iter()
            .position(|(px, pz, _)| (*px, *pz) == (x, z))
        else {
            return false;
        };
        self.pending.remove(i);
        let at = self.book.revision.saturating_add(1);
        self.book
            .merge(
                model::Record {
                    claim: runtime::Claim {
                        dimension: current.dimension.clone(),
                        x,
                        z,
                    },
                    owner,
                    at,
                    reporter,
                },
                at,
            )
            .unwrap_or(false)
    }

    fn nearby(&self, current: &Session, center: (i32, i32), radius: i32) -> Vec<claim_map::Cell> {
        if self.session.as_ref() != Some(current) {
            return Vec::new();
        }
        self.book
            .records
            .values()
            .filter(|record| {
                (record.claim.x / 16).abs_diff(center.0) <= radius as u32
                    && (record.claim.z / 16).abs_diff(center.1) <= radius as u32
            })
            .filter_map(cell)
            .collect()
    }

    fn for_render(
        &self,
        current: &Session,
        dimension: &str,
        center: [f64; 2],
        half_span: [f64; 2],
        confirmed: &BTreeSet<(i32, i32)>,
    ) -> Vec<claim_map::Cell> {
        if self.session.as_ref() != Some(current)
            || current.dimension != dimension
            || !center.iter().all(|v| v.is_finite())
            || !half_span.iter().all(|v| v.is_finite() && *v > 0.0)
        {
            return Vec::new();
        }
        let [cx, cz] = center;
        let [hx, hz] = half_span;
        let mut candidates: Vec<_> = self
            .book
            .records
            .values()
            .filter(|record| {
                let at = (record.claim.x, record.claim.z);
                let (x, z) = (f64::from(at.0), f64::from(at.1));
                record.owner.is_some()
                    && record.claim.dimension == dimension
                    && x < cx + hx
                    && x + 16.0 > cx - hx
                    && z < cz + hz
                    && z + 16.0 > cz - hz
                    && !confirmed.contains(&at)
            })
            .collect();
        if candidates.len() > MAX_DRAWN_CLAIMS {
            let distance = |record: &model::Record| {
                (f64::from(record.claim.x) + 8.0 - cx).hypot(f64::from(record.claim.z) + 8.0 - cz)
            };
            candidates.select_nth_unstable_by(MAX_DRAWN_CLAIMS, |left, right| {
                distance(left)
                    .total_cmp(&distance(right))
                    .then(left.claim.cmp(&right.claim))
            });
            candidates.truncate(MAX_DRAWN_CLAIMS);
        }
        candidates.into_iter().filter_map(cell).collect()
    }
}

fn cell(record: &model::Record) -> Option<claim_map::Cell> {
    Some(claim_map::Cell {
        dimension: record.claim.dimension.clone(),
        x: record.claim.x,
        z: record.claim.z,
        owner: record.owner.clone()?,
        reporter: Some(record.reporter.clone()),
        own: false,
        foreign: true,
    })
}

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    f(&mut STATE
        .get_or_init(|| Mutex::new(State::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner()))
}

fn chunk(v: f64) -> Option<i32> {
    (v.is_finite() && v.abs() <= MAX_COORDINATE).then(|| v.floor() as i32 & !15)
}

pub(crate) fn typed(host: &dyn ClientHost, command: &str) {
    if command != "claim info" {
        return;
    }
    let Some(current) = session(host) else {
        return;
    };
    let Some(position) = host
        .local_player()
        .and_then(|player| player.entity().position(host))
    else {
        return;
    };
    let (Some(x), Some(z)) = (chunk(position[0]), chunk(position[2])) else {
        return;
    };
    state(|s| s.request(current, x, z, Instant::now()));
}

fn server_reply(system: bool, overlay: bool, line: &str) -> Option<(i32, i32, Option<String>)> {
    if !system || overlay || line.len() > 256 {
        return None;
    }
    model::reply(runtime::strip_formatting(line).trim())
}

fn elapsed_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub(crate) fn attack(host: &dyn ClientHost) {
    let Some(current) = session(host) else { return };
    if let Some(mod_api::CrosshairTarget::Block { pos, .. }) = host.crosshair_target() {
        state(|s| s.attack(current, [pos.x, pos.y, pos.z], elapsed_ms()));
    }
}

pub(crate) fn action_bar(host: &dyn ClientHost, line: &str) {
    if line.len() > 256 { return }
    let text = runtime::strip_formatting(line);
    if model::denied_owner(&text).is_none() { return }
    let Some(current) = session(host) else { return };
    let Some((_, reporter)) = public_session::players(host).0.into_iter().find(|(id, _)| *id == current.account)
    else { return };
    state(|s| s.denial(&current, &text, reporter, elapsed_ms()));
}

pub(crate) fn received(host: &dyn ClientHost, system: bool, overlay: bool, line: &str) {
    let Some(reply) = server_reply(system, overlay, line) else {
        return;
    };
    let Some(current) = session(host) else {
        return;
    };
    let Some((_, reporter)) = public_session::players(host)
        .0
        .into_iter()
        .find(|(id, _)| *id == current.account)
    else {
        return;
    };
    state(|s| s.accept(&current, reply, reporter, Instant::now()));
}

pub(crate) fn nearby(
    current: Option<&Session>,
    center: (i32, i32),
    radius: i32,
) -> Vec<claim_map::Cell> {
    current.map_or_else(Vec::new, |current| {
        state(|s| s.nearby(current, center, radius))
    })
}

pub(crate) fn for_render(
    current: &Session,
    dimension: &str,
    center: [f64; 2],
    half_span: [f64; 2],
    confirmed: &BTreeSet<(i32, i32)>,
) -> Vec<claim_map::Cell> {
    state(|s| s.for_render(current, dimension, center, half_span, confirmed))
}

pub(crate) fn reset() {
    state(|s| *s = State::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNED: &str = "This chunk (x -32 to -17, z 48 to 63) is Alex's.";
    const FREE: &str = "This chunk (x -32 to -17, z 48 to 63) is free: /claim it.";

    fn scope() -> Session {
        Session {
            server: "playhorizon.dev".into(),
            account: 42,
            epoch: 5,
            dimension: "minecraft:overworld".into(),
        }
    }

    #[test]
    fn overlay_denial_requires_one_recent_target_in_the_same_session() {
        let mut s = State::default();
        let current = scope();
        let line = "This land is claimed by Alex.";
        let deny = |s: &mut State, c: &Session, n| s.denial(c, line, "Steve".into(), n);
        assert!(!deny(&mut s, &current, 1));
        s.attack(current.clone(), [-17, 64, 48], 10);
        assert!(!deny(&mut s, &Session { epoch: 6, ..current.clone() }, 11));
        assert!(deny(&mut s, &current, 12));
        assert!(!deny(&mut s, &current, 13));
        assert_eq!(s.nearby(&current, (-2, 3), 0).len(), 1);
        s.attack(current.clone(), [0, 64, 0], 15);
        s.attack(current.clone(), [16, 64, 0], 16);
        assert!(!deny(&mut s, &current, 17));
        s.attack(current.clone(), [16, 64, 0], 5000);
        assert!(!deny(&mut s, &current, 9001));
        assert_eq!(s.book.records.len(), 1);
    }

    #[test]
    fn only_a_non_overlay_system_reply_can_match_the_exact_recent_typed_chunk() {
        let start = Instant::now();
        let current = scope();
        let mut state = State::default();
        let owned = || server_reply(true, false, OWNED).unwrap();
        assert!(server_reply(false, false, OWNED).is_none());
        assert!(server_reply(true, true, OWNED).is_none());
        assert!(server_reply(true, false, "This land is claimed by Alex.").is_none());
        assert!(
            server_reply(
                true,
                false,
                "This chunk (x -32 to -16, z 48 to 63) is Alex's."
            )
            .is_none()
        );
        assert_eq!(chunk(-16.1), Some(-32));
        assert_eq!(chunk(f64::NAN), None);
        assert!(!state.accept(&current, owned(), "Player".into(), start));
        state.request(current.clone(), -32, 48, start);
        assert!(!state.accept(
            &current,
            (-32, 32, Some("Alex".into())),
            "Player".into(),
            start
        ));
        assert!(state.accept(&current, owned(), "Player".into(), start));
        assert!(!state.accept(&current, owned(), "Player".into(), start));
        let cells = state.nearby(&current, (-2, 3), 1);
        assert_eq!(cells.len(), 1);
        assert!(cells[0].foreign);
        assert!(!cells[0].own);
        assert_eq!(cells[0].owner, "Alex");
        assert_eq!(cells[0].reporter.as_deref(), Some("Player"));
        assert!(state.nearby(&current, (0, 0), 1).is_empty());
        state.request(current.clone(), -32, 48, start);
        assert!(state.accept(
            &current,
            server_reply(true, false, FREE).unwrap(),
            "Player".into(),
            start,
        ));
        assert!(state.nearby(&current, (-2, 3), 1).is_empty());
    }

    #[test]
    fn render_only_draws_current_unconfirmed_owned_chunks_near_the_view() {
        let start = Instant::now();
        let current = scope();
        let mut state = State::default();
        for i in 0..MAX_DRAWN_CLAIMS + 10 {
            let x = i as i32 * 16;
            state.request(current.clone(), x, -16, start);
            assert!(state.accept(
                &current,
                (x, -16, Some("Alex".into())),
                "Player".into(),
                start
            ));
        }
        state.request(current.clone(), 32, -16, start);
        assert!(state.accept(&current, (32, -16, None), "Player".into(), start));
        let confirmed = BTreeSet::from([(0, -16), (16, -16)]);
        let visible = |dim, center, half| state.for_render(&current, dim, center, half, &confirmed);
        let all = visible("minecraft:overworld", [0.0, -8.0], [5000.0, 100.0]);
        assert_eq!(all.len(), MAX_DRAWN_CLAIMS);
        assert!(all.iter().any(|cell| cell.x == 48));
        assert!(
            all.iter()
                .all(|cell| cell.x > 32 && cell.foreign && cell.owner == "Alex")
        );
        assert!(
            !all.iter()
                .any(|cell| cell.x == (MAX_DRAWN_CLAIMS + 9) as i32 * 16)
        );
        let clipped = visible("minecraft:overworld", [63.0, -8.0], [2.0, 3.0]);
        assert_eq!(
            clipped.iter().map(|cell| cell.x).collect::<Vec<_>>(),
            [48, 64]
        );
        assert!(visible("minecraft:the_nether", [0.0, -8.0], [5000.0, 100.0]).is_empty());
        assert!(visible("minecraft:overworld", [f64::NAN, -8.0], [5000.0, 100.0]).is_empty());
        let stale = Session {
            epoch: current.epoch + 1,
            ..current.clone()
        };
        assert!(
            state
                .for_render(
                    &stale,
                    &stale.dimension,
                    [0.0, 0.0],
                    [5000.0, 100.0],
                    &confirmed
                )
                .is_empty()
        );
    }

    #[test]
    fn observations_never_follow_a_different_account_world_realm_or_dimension() {
        let start = Instant::now();
        let current = scope();
        let mut state = State::default();
        state.request(current.clone(), -32, 48, start);
        let owned = || server_reply(true, false, OWNED).unwrap();
        for other in [
            Session {
                account: 43,
                ..current.clone()
            },
            Session {
                epoch: 6,
                ..current.clone()
            },
            Session {
                server: "a.playhorizon.dev".into(),
                ..current.clone()
            },
            Session {
                dimension: "minecraft:the_nether".into(),
                ..current.clone()
            },
        ] {
            assert!(!state.accept(&other, owned(), "Player".into(), start));
            assert!(state.nearby(&other, (-2, 3), 1).is_empty());
        }
        assert!(!state.accept(&current, owned(), "Player".into(), start + WINDOW));
        assert!(state.pending.is_empty());
        for i in 0..=PENDING_LIMIT {
            state.request(current.clone(), -(i as i32) * 16, 0, start);
        }
        assert_eq!(state.pending.len(), PENDING_LIMIT);
        assert!(!state.accept(&current, (0, 0, None), "Player".into(), start));
    }
}
