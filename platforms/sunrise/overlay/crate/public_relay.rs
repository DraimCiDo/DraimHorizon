//! The relay on the public Sunrise path: the shared `relay_dispatch` controller, driven from the
//! public client tick with the public transport. Friend consent frames and the friend status
//! round work as on Horizon. Frames of features that have no public adapter yet (claim
//! observations and memory, schematic previews, found POIs, pats) are recognised and not handed
//! to anything; each family is logged once per connection so the gap stays visible.
use crate::{
    client_host::SessionHost,
    party,
    public_session::PublicSession,
    relay_dispatch::{self as dispatch, RelayHost, TransportConfig},
    relay_transport,
    relay_types::{Peer, Transport},
};
use mod_api::{ClientHost, LivingRef};
use std::sync::Mutex;

/// Feature families seen this connection without a public adapter, logged once each.
static UNPORTED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// The feature a relay frame belongs to, when it is not a party frame.
fn family(body: &str) -> Option<&'static str> {
    [
        ("[DHO1] ", "claim observations"),
    ]
    .into_iter()
    .find(|(prefix, _)| body.starts_with(prefix))
    .map(|(_, name)| name)
}

impl RelayHost for PublicSession<'_> {
    fn language(&self) -> crate::language::Language {
        crate::public_chat::state(|s| s.settings.language)
    }

    fn spawn_transport(&mut self, config: TransportConfig) -> Result<Box<dyn Transport>, String> {
        let handle = relay_transport::Handle::spawn(relay_transport::Config {
            url: config.url,
            realm: relay_transport::realm_id(&config.address),
            uuid: config.uuid,
            name: config.name,
            identity_path: config.identity_path,
            access_token: config.access_token,
        })?;
        Ok(Box::new(handle))
    }

    fn deliver_feature(
        &mut self,
        peer: &Peer,
        body: &str,
        tab: &[(u128, String)],
        single: bool,
        friend: bool,
    ) -> bool {
        if body.starts_with(crate::seed_poi::PREFIX) {
            if !crate::TEST_PREVIEW && single && friend && crate::public_share::trusted(peer) {
                let scope = crate::client_state::state(|c| c.scope.clone());
                crate::public_seed::receive(&scope, peer, body);
            }
            return true;
        }
        if body.starts_with(crate::schematic_share::PREFIX) {
            if !crate::TEST_PREVIEW && single && friend { crate::public_share::receive(&*self.0, peer, body); }
            return true;
        }
        if !crate::TEST_PREVIEW && body.starts_with("[DHC1] ") {
            crate::public_claims_memory::receive(&*self.0, peer, body, tab, single);
            return true;
        }
        if body.starts_with(crate::patting::PREFIX) {
            crate::public_pat::receive(peer, body, tab);
            return true;
        }
        let Some(name) = family(body) else {
            return false;
        };
        let mut seen = UNPORTED.lock().unwrap_or_else(|e| e.into_inner());
        if !seen.contains(&name) {
            seen.push(name);
            eprintln!("[DraimHorizon] relay {name} are not handled on Sunrise 814d486 yet");
        }
        true
    }

    fn network_connected(&mut self) {
        UNPORTED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        crate::public_share::reset();
        crate::public_claims_memory::network_reset();
    }

    fn claims_sync(&mut self) {
        let horizon = self
            .remote_session()
            .is_some_and(|remote| crate::runtime::is_horizon_smp(&remote.address));
        if horizon {
            let scope = crate::public_chat::session_scope(&*self.0);
            if let Some(error) = crate::public_claims::refresh(&mut *self.0, scope.as_deref()) {
                self.session_notice(&format!("[Party] {error}"));
            }
        }
    }

    // The public chat's translators use providers directly, never the relay connection.
    fn translators_changed(&mut self) {}

    fn party_snapshot(&mut self) -> Option<party::Snapshot> {
        let host: &dyn ClientHost = &*self.0;
        let player = host.local_player()?;
        let entity = player.entity();
        let position = entity.position(host)?;
        let dimension = player.dimension(host)?.to_string();
        let living = LivingRef::new(entity);
        Some(party::Snapshot {
            dimension,
            position,
            health: f64::from(living.health(host)?),
            max_health: f64::from(living.max_health(host).unwrap_or(20.0)),
        })
    }
}

/// `/party`, `/friend`, `/wp` and `/waypoint`, with the words after the command name.
pub fn command(host: &mut dyn ClientHost, name: &str, args: &str) -> Option<i32> {
    if !host.on("draimhorizon") {
        return None;
    }
    let mut session = PublicSession(host);
    let Some(remote) = session.remote_session() else {
        session.session_notice("[Horizon] Join a world first.");
        return None;
    };
    crate::public_session::initialize(session.0, &remote);
    if !dispatch::session_matches(&remote) {
        session.session_notice("[Horizon] The session changed or its settings are unavailable.");
        return None;
    }
    let words: Vec<&str> = args.split_whitespace().collect();
    let result = if matches!(name, "wp" | "waypoint") {
        dispatch::waypoint_command(&mut session, &words)
    } else {
        dispatch::party_command(&mut session, &words)
    };
    match result {
        Ok(lines) => {
            for line in lines {
                session.session_notice(&line);
            }
            Some(1)
        }
        Err(error) => {
            session.session_notice(&format!("[Horizon] {error}"));
            None
        }
    }
}

/// The client executor of one of those commands: its optional `args` text goes to [`command`].
pub fn executor(
    name: &'static str,
) -> impl Fn(&mut dyn ClientHost, &mod_api::CommandInvocation) -> Option<i32> + Send + Sync + 'static
{
    move |host, invocation| {
        let args = invocation
            .arguments
            .iter()
            .find_map(|argument| match &argument.value {
                mod_api::CommandArgumentValue::String(value) if argument.name == "args" => {
                    Some(value.as_str())
                }
                _ => None,
            })
            .unwrap_or("");
        command(host, name, args)
    }
}

/// Once a client tick: connect when wanted, apply relay events and send the friend round. With
/// the mod off, the transport and every queue are dropped, as on Horizon.
pub fn tick(host: &mut dyn ClientHost) {
    if !host.on("draimhorizon") {
        dispatch::disable();
        return;
    }
    let mut session = PublicSession(host);
    let Some(remote) = session.remote_session() else {
        dispatch::disable();
        return;
    };
    if !dispatch::session_matches(&remote) {
        return;
    }
    dispatch::auto_connect(&mut session);
    dispatch::poll(&mut session);
    dispatch::send_round(&mut session);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_frames_are_recognised_and_party_frames_are_not() {
        assert_eq!(family("[DHO1] {}"), Some("claim observations"));
        assert_eq!(family(&format!("{}x", crate::patting::PREFIX)), None);
        assert_eq!(family(&format!("{}[\"i\"]", party::PREFIX)), None);
    }
}
