use crate::{
    client_state,
    language::Language,
    public_schematic_ghost as ghost,
    public_schematic_keys::{self, World},
    public_session::PublicSession,
    relay_dispatch,
    relay_types::Peer,
    schematic_places::Placement,
    schematic_share::{self as wire, Download, Frame, Listed},
};
use mod_api::ClientHost;
use std::{
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub(crate) enum Action {
    Offer(Peer, ghost::Key),
    View(Peer, Listed),
    Stop,
    Hide,
}

struct Outgoing {
    peer: Peer,
    key: ghost::Key,
    reader: Option<mpsc::Receiver<Option<Vec<u8>>>>,
    file: Option<(Listed, Vec<u8>)>,
    next: Option<u32>,
    sent: Option<Instant>,
    expires: Instant,
}

struct Incoming {
    peer: Peer,
    item: Listed,
    download: Download,
    ready: Option<Arc<Vec<u8>>>,
    requested: Option<Instant>,
    started: Instant,
}

#[derive(Default)]
struct State {
    world: Option<World>,
    peers: Vec<Peer>,
    offers: Vec<(Peer, Listed)>,
    outgoing: Option<Outgoing>,
    incoming: Option<Incoming>,
    failed: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn state<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(State::default))
}

pub(crate) fn reset() {
    state(|s| *s = State::default());
}

pub(crate) fn trusted(peer: &Peer) -> bool {
    client_state::state(|c| {
        c.connected
            && c.pins.as_ref().and_then(|p| p.get(&c.scope, peer.uuid)) == Some(peer.code.as_str())
            && c.party
                .as_ref()
                .is_some_and(|p| p.friends().iter().any(|f| f.uuid == peer.uuid))
    })
}

impl State {
    fn bind(&mut self, world: World, peers: Vec<Peer>) {
        if self.world.as_ref() != Some(&world) {
            *self = Self {
                world: Some(world),
                ..Self::default()
            };
        }
        self.peers = peers;
        self.offers.retain(|(peer, _)| self.peers.contains(peer));
        if self
            .incoming
            .as_ref()
            .is_some_and(|i| !self.peers.contains(&i.peer))
        {
            self.incoming = None;
        }
        if self
            .outgoing
            .as_ref()
            .is_some_and(|o| !self.peers.contains(&o.peer))
        {
            self.outgoing = None;
        }
    }

    fn receive(&mut self, peer: &Peer, frame: Frame) {
        let Some(world) = &self.world else { return };
        if !self.peers.contains(peer) {
            return;
        }
        match frame {
            Frame::List(items) => {
                self.offers.retain(|(p, _)| p != peer);
                self.offers.extend(
                    items
                        .into_iter()
                        .filter(|i| i.dimension == world.dimension)
                        .map(|i| (peer.clone(), i)),
                );
                if self.incoming.as_ref().is_some_and(|i| {
                    i.peer == *peer
                        && !self
                            .offers
                            .iter()
                            .any(|(p, item)| p == peer && item == &i.item)
                }) {
                    self.incoming = None;
                }
            }
            Frame::Want { hash, from } => {
                if let Some(o) = &mut self.outgoing
                    && o.peer == *peer
                    && let Some((item, _)) = &o.file
                    && item.hash == hash
                    && from < item.pieces()
                    && o.sent.is_some()
                    && o.next.is_none()
                {
                    o.next = Some(from);
                }
            }
            Frame::Piece {
                hash,
                index,
                count,
                data,
            } => {
                if let Some(i) = &mut self.incoming
                    && i.peer == *peer
                    && i.item.hash == hash
                    && i.ready.is_none()
                    && i.requested.is_some()
                    && let Some(data) = i.download.add(index, count, data)
                {
                    i.ready = Some(Arc::new(data));
                }
            }
        }
    }

    fn poll(&mut self, now: Instant, selected: Option<&ghost::Key>) -> Option<(Peer, Frame)> {
        if let Some(o) = &mut self.outgoing {
            if Some(&o.key) != selected || now >= o.expires {
                let peer = o.peer.clone();
                self.outgoing = None;
                return Some((peer, Frame::List(Vec::new())));
            }
            if let Some(rx) = &o.reader {
                match rx.try_recv() {
                    Ok(Some(bytes)) => {
                        let p = &o.key.placement;
                        let listed = Listed {
                            id: 1,
                            name: p.file.clone(),
                            dimension: self.world.as_ref()?.dimension.clone(),
                            origin: p.origin,
                            rotation: p.rotation,
                            hash: wire::content_hash(&bytes),
                            size: bytes.len() as u32,
                        };
                        o.file = Some((listed, bytes));
                        o.reader = None;
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    _ => {
                        self.failed = true;
                        self.outgoing = None;
                        return None;
                    }
                }
            }
            if let Some((item, bytes)) = &o.file {
                if o.sent
                    .is_none_or(|t| now.duration_since(t) > Duration::from_secs(30))
                {
                    o.sent = Some(now);
                    return Some((o.peer.clone(), Frame::List(vec![item.clone()])));
                }
                if let Some(n) = o.next {
                    let piece = wire::pieces(bytes, item.hash, n).next()?;
                    o.next = (n + 1 < item.pieces()).then_some(n + 1);
                    return Some((o.peer.clone(), piece));
                }
            }
        }
        if let Some(i) = &mut self.incoming
            && i.ready.is_none()
        {
            if now.duration_since(i.started) > Duration::from_secs(120) {
                self.incoming = None;
                self.failed = true;
                return None;
            }
            if i.requested
                .is_none_or(|t| now.duration_since(t) > Duration::from_secs(5))
            {
                i.requested = Some(now);
                return Some((
                    i.peer.clone(),
                    Frame::Want {
                        hash: i.item.hash,
                        from: i.download.next_missing()?,
                    },
                ));
            }
        }
        None
    }
}

pub(crate) fn receive(host: &dyn ClientHost, peer: &Peer, body: &str) {
    if !trusted(peer) {
        return;
    }
    let Some(world) = public_schematic_keys::current_world(host) else {
        return;
    };
    if let Ok(frame) = Frame::decode(body) {
        state(|s| {
            if s.world.as_ref() == Some(&world) {
                s.receive(peer, frame);
            }
        });
    }
}

pub(crate) fn tick(host: &mut dyn ClientHost) {
    if crate::TEST_PREVIEW {
        return;
    }
    let Some(world) = public_schematic_keys::current_world(host).filter(|w| !w.local) else {
        reset();
        return;
    };
    let peers: Vec<Peer> = relay_dispatch::feature_peers(&mut PublicSession(host))
        .into_iter()
        .filter(trusted)
        .take(32)
        .collect();
    let scope = client_state::state(|c| c.scope.clone());
    crate::public_seed::send(&scope, &peers);
    let selected = ghost::selection(host);
    let frame = state(|s| {
        s.bind(world, peers);
        s.poll(Instant::now(), selected.as_ref())
    });
    if let Some((peer, frame)) = frame
        && trusted(&peer)
        && relay_dispatch::is_single_peer(&peer.code, peer.uuid, &peer.name)
    {
        let _ = relay_dispatch::feature_send(&peer.code, &frame.encode());
    }
}

pub(crate) fn rows(
    world: &World,
    selected: Option<ghost::Key>,
    l: Language,
) -> Vec<(String, Action)> {
    state(|s| {
        let mut rows = Vec::new();
        if s.world.as_ref() != Some(world) {
            return rows;
        }
        if let Some(o) = &s.outgoing {
            rows.push((
                format!(
                    "{} · {}",
                    l.text("Прекратить отправку", "Stop sharing"),
                    o.peer.name
                ),
                Action::Stop,
            ));
        } else if let Some(key) =
            selected.filter(|k| k.placement.visible && k.placement.rotation < 4)
        {
            for peer in &s.peers {
                rows.push((
                    format!(
                        "{} {} · {}",
                        l.text(
                            "Отправить файл и координаты →",
                            "Share file and coordinates with"
                        ),
                        peer.name,
                        key.placement.file
                    ),
                    Action::Offer(peer.clone(), key.clone()),
                ));
            }
        }
        if s.failed {
            rows.push((
                l.text(
                    "Ошибка передачи или файл >384 КиБ. Закрыть",
                    "Transfer failed or file >384 KiB. Dismiss",
                )
                .into(),
                Action::Stop,
            ));
        }
        if let Some(i) = &s.incoming {
            let label = if i.ready.is_some() {
                l.text("Скрыть", "Hide")
            } else {
                l.text("Отменить загрузку", "Cancel download")
            };
            rows.push((
                format!("{label} · {} · {}", i.peer.name, i.item.name),
                Action::Hide,
            ));
        } else {
            for (p, item) in &s.offers {
                rows.push((
                    format!(
                        "{} · {} · {}",
                        l.text("Показать", "View"),
                        p.name,
                        item.name
                    ),
                    Action::View(p.clone(), item.clone()),
                ));
            }
        }
        rows
    })
}

pub(crate) fn act(host: &dyn ClientHost, world: &World, action: Action) -> bool {
    if crate::TEST_PREVIEW
        || world.local
        || public_schematic_keys::current_world(host).as_ref() != Some(world)
    {
        return false;
    }
    let selected = ghost::selection(host);
    let root = ghost::directory(host);
    let now = Instant::now();
    state(|s| {
        if s.world.as_ref() != Some(world) {
            return false;
        }
        match action {
            Action::Stop => {
                if let Some(o) = &mut s.outgoing {
                    o.expires = now;
                }
                s.failed = false;
            }
            Action::Hide => s.incoming = None,
            Action::Offer(peer, key) => {
                let p = &key.placement;
                if !s.peers.contains(&peer)
                    || s.outgoing.is_some()
                    || selected.as_ref() != Some(&key)
                    || !p.visible
                    || p.rotation >= 4
                    || p.file.chars().count() > 48
                    || !ghost::litematic_name(&p.file)
                {
                    return false;
                }
                let (tx, rx) = mpsc::sync_channel(1);
                let file = p.file.clone();
                if std::thread::Builder::new()
                    .name("sunrise-share-read".into())
                    .spawn(move || {
                        let _ = tx.send(ghost::share_bytes(&root, &file));
                    })
                    .is_err()
                {
                    return false;
                }
                s.outgoing = Some(Outgoing {
                    peer,
                    key,
                    reader: Some(rx),
                    file: None,
                    next: None,
                    sent: None,
                    expires: now + Duration::from_secs(300),
                });
                s.failed = false;
            }
            Action::View(peer, item) => {
                if s.incoming.is_some() || !s.offers.iter().any(|(p, i)| p == &peer && i == &item) {
                    return false;
                }
                s.incoming = Some(Incoming {
                    peer,
                    download: Download::new(&item),
                    item,
                    ready: None,
                    requested: None,
                    started: now,
                });
                s.failed = false;
            }
        }
        true
    })
}

pub(crate) fn preview(world: &World) -> Option<(Placement, Arc<Vec<u8>>)> {
    state(|s| {
        if s.world.as_ref() != Some(world) {
            return None;
        }
        let i = s.incoming.as_ref()?;
        let data = i.ready.clone()?;
        let file = format!("@friend/{}/{}", i.peer.uuid, i.item.cache_name());
        Some((
            Placement {
                scope: world.scope.clone(),
                file,
                origin: i.item.origin,
                rotation: i.item.rotation,
                visible: true,
            },
            data,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_selected_current_friend_can_supply_a_preview() {
        let mut s = State::default();
        let world = crate::public_schematic_panel::sample().world;
        let p = Peer {
            name: "Alex".into(),
            code: "a".into(),
            uuid: 2,
        };
        let q = Peer {
            code: "b".into(),
            ..p.clone()
        };
        s.bind(world.clone(), vec![p.clone()]);
        let bytes = vec![1; 700];
        let item = Listed {
            id: 1,
            name: "x.litematic".into(),
            dimension: world.dimension.clone(),
            origin: [0; 3],
            rotation: 0,
            hash: wire::content_hash(&bytes),
            size: 700,
        };
        let list = Frame::List(vec![item.clone()]);
        s.receive(&q, list.clone());
        assert!(s.offers.is_empty());
        s.receive(&p, list);
        assert!(s.incoming.is_none());
        let now = Instant::now();
        s.incoming = Some(Incoming {
            peer: p.clone(),
            download: Download::new(&item),
            item: item.clone(),
            ready: None,
            requested: None,
            started: now,
        });
        assert!(matches!(
            s.poll(now, None),
            Some((_, Frame::Want { from: 0, .. }))
        ));
        for f in wire::pieces(&bytes, item.hash, 0) {
            s.receive(&q, f);
        }
        assert!(s.incoming.as_ref().unwrap().ready.is_none());
        for f in wire::pieces(&bytes, item.hash, 0) {
            s.receive(&p, f);
        }
        assert_eq!(s.incoming.as_ref().unwrap().ready.as_deref(), Some(&bytes));
        s.bind(world, vec![q]);
        assert!(s.incoming.is_none() && s.offers.is_empty());
    }
}
