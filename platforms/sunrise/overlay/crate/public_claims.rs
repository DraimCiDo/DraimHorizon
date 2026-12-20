//! Own claims on the public Sunrise path: the mod's background `/claims` on Horizon SMP, its
//! reply parsed into the claim state and hidden through the same bounded reply window as on
//! Horizon (`claim_replies`).
use crate::{claim_replies, economy, runtime};
use mod_api::ClientHost;
use std::sync::atomic::{AtomicBool, Ordering};

/// The Economy "hide routine command replies" preference, read once per refresh.
static QUIET: AtomicBool = AtomicBool::new(true);

fn read_quiet(host: &dyn ClientHost) -> bool {
    let path = crate::data_storage::settings_data_dir(|| {
        host.instance_dir()
            .join("sunrise-mods/.sunrise-mod-data")
            .join(runtime::SETTINGS_ID)
    })
    .join("economy");
    let preferences = read_bounded(&path)
        .and_then(|raw| economy::Preferences::decode(raw.trim()).ok())
        .unwrap_or_default();
    preferences.flag("quiet")
}

/// Settings files are tiny; a larger one is refused before it is read into memory.
pub const SETTING_LIMIT: u64 = 8192;

/// A setting file's text, or None when missing, unreadable or larger than [`SETTING_LIMIT`].
pub fn read_bounded(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut raw = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(SETTING_LIMIT + 1)
        .read_to_string(&mut raw)
        .ok()?;
    (raw.len() as u64 <= SETTING_LIMIT).then_some(raw)
}

/// The Economy "hide routine command replies" preference as last read.
pub fn quiet() -> bool {
    QUIET.load(Ordering::Relaxed)
}

/// The once-per-connection refresh on Horizon SMP. Returns the send error to show, if any.
pub fn refresh(host: &mut dyn ClientHost, scope: Option<&str>) -> Option<String> {
    if let Some(scope) = scope {
        claim_replies::bind(scope);
    }
    QUIET.store(read_quiet(&*host), Ordering::Relaxed);
    runtime::with_state(|s| s.begin_refresh());
    let mut due = true;
    let mut error = None;
    // `send` runs with the window unlocked: the command path runs every mod's hooks.
    claim_replies::refresh(&mut due, || match host.send_chat("/claims") {
        Ok(()) => true,
        Err(e) => {
            error = Some(e);
            false
        }
    });
    error
}

/// A server line before anything else sees it: a complete claims list answering the pending
/// refresh becomes the claim state, and the reply window remembers it.
pub fn observe(system: bool, line: &str) {
    if system {
        runtime::with_state(|s| s.receive_chat(line));
        claim_replies::on_server_line(line);
    }
}

/// A message about to be shown. Every shown message spends the window; true hides the
/// automatic refresh's own list, which is always a server line.
pub fn deliver(system: bool, line: &str) -> bool {
    let hide = claim_replies::on_shown_line(line, QUIET.load(Ordering::Relaxed));
    system && hide
}

pub fn typed(command: &str) {
    if command.split_whitespace().eq(["claims"]) {
        claim_replies::manual();
        runtime::with_state(|s| s.begin_refresh());
    }
}

pub fn command(host: &mut dyn ClientHost, action: &str) -> Option<i32> {
    use crate::client_host::SessionHost as _;
    let usage = "[DraimHorizons] /claimborders [toggle|on|off|refresh|status]";
    let line = match action {
        "refresh" => {
            let horizon = crate::public_session::PublicSession(&mut *host)
                .remote_session()
                .is_some_and(|session| runtime::is_horizon_smp(&session.address));
            if !horizon || host.local_player().is_none() {
                "[DraimHorizons] Refreshing claims works only on Horizon SMP (play.playhorizon.dev).".to_owned()
            } else {
                claim_replies::manual();
                runtime::with_state(|s| s.begin_refresh());
                match host.send_chat("/claims") {
                    Ok(()) => "[DraimHorizons] Requested /claims from the server.".to_owned(),
                    Err(error) => format!("[DraimHorizons] {error}"),
                }
            }
        }
        "toggle" | "on" | "off" => {
            let enabled = runtime::with_state(|s| {
                s.enabled = match action {
                    "on" => true,
                    "off" => false,
                    _ => !s.enabled,
                };
                s.enabled
            });
            if enabled {
                "[DraimHorizons] Borders ON. Run /claims or /claimborders refresh to load claims.".to_owned()
            } else {
                "[DraimHorizons] Borders OFF.".to_owned()
            }
        }
        "status" => {
            let (enabled, count) = runtime::with_state(|s| (s.enabled, s.count()));
            format!(
                "[DraimHorizons] Borders {}. {} claimed chunks loaded. /claims refreshes server data.",
                if enabled { "ON" } else { "OFF" },
                count
            )
        }
        _ => usage.to_owned(),
    };
    let _ = host.chat_line(mod_api::Text::literal(line));
    Some(1)
}

/// The connection ended: no reply attribution carries over.
pub fn leave() {
    claim_replies::leave();
    runtime::with_state(|state| state.clear());
    crate::public_claims_memory::reset();
    crate::public_claim_observations::reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "Your chunks (2 of 10): overworld at x 0 z 0; overworld at x 16 z 0";

    #[test]
    fn the_automatic_list_becomes_the_claim_state_and_is_hidden_only_when_quiet() {
        leave();
        runtime::with_state(|s| s.begin_refresh());
        assert!(claim_replies::arm());
        QUIET.store(true, Ordering::Relaxed);
        observe(true, LIST);
        assert_eq!(runtime::with_state(|s| s.count()), 2);
        assert!(deliver(true, LIST), "the automatic reply is hidden");
        // Every shown message spends the window: once it is used up, a list is shown.
        assert!(!deliver(true, "Welcome back"));
        observe(true, LIST);
        assert!(!deliver(true, LIST));
        // A player's line is never hidden, even when it repeats the list.
        leave();
        assert!(claim_replies::arm());
        observe(false, LIST);
        assert!(!deliver(false, LIST));
        // Without the quiet preference the list is still parsed, but shown.
        leave();
        runtime::with_state(|s| s.begin_refresh());
        assert!(claim_replies::arm());
        QUIET.store(false, Ordering::Relaxed);
        observe(true, LIST);
        assert_eq!(runtime::with_state(|s| s.count()), 2);
        assert!(!deliver(true, LIST));
        QUIET.store(true, Ordering::Relaxed);
        assert_eq!(runtime::with_state(|s| s.shared_claims().unwrap().len()), 2);
        leave();
        assert_eq!(runtime::with_state(|s| s.count()), 0);
        assert!(runtime::with_state(|s| s.shared_claims()).is_none());
        assert!(crate::public_claims_memory::own().is_none());
    }

    #[test]
    fn oversized_setting_files_are_refused() {
        let dir = std::env::temp_dir().join(format!("dh-claims-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let small = dir.join("small");
        let large = dir.join("large");
        std::fs::write(&small, "quiet=1").unwrap();
        std::fs::write(&large, vec![b'x'; SETTING_LIMIT as usize + 1]).unwrap();
        assert_eq!(read_bounded(&small).as_deref(), Some("quiet=1"));
        assert_eq!(read_bounded(&large), None);
        assert_eq!(read_bounded(&dir.join("missing")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
