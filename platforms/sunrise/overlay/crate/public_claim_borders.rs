//! Opt-in 3D claim borders on the public Sunrise path: own and friends' claims as outer cages,
//! submitted as world lines each view, depth-tested or through walls as the settings choose.
use crate::{client_state, public_claim_observations, runtime, visualization};
use mod_api::{ClientHost, HudMode, WorldDepth, WorldDrawContext, WorldLine};
use std::collections::BTreeSet;

const ID: &str = "draimhorizon";

fn territories(dimension: &str) -> Vec<(i32, i32)> {
    let names: Vec<String> = client_state::state(|c| {
        c.party
            .as_ref()
            .map(|p| {
                p.friends()
                    .into_iter()
                    .map(|f| f.name.to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    });
    let mut land: Vec<(i32, i32)> = crate::public_claims_memory::others()
        .into_iter()
        .filter(|(name, _)| names.contains(&name.to_ascii_lowercase()))
        .flat_map(|(_, land)| land)
        .filter(|c| c.dimension == dimension)
        .map(|c| (c.x, c.z))
        .collect();
    land.extend(client_state::state(|c| {
        if crate::relay_dispatch::now(c).saturating_sub(c.cached_at) <= 1000
            && c.relay != client_state::Relay::Off
        {
            c.cached_territories
                .iter()
                .filter(|c| c.dimension == dimension)
                .map(|c| (c.x, c.z))
                .collect()
        } else {
            Vec::new()
        }
    }));
    land.sort();
    land.dedup();
    land
}

fn own_territories(dimension: &str) -> Vec<(i32, i32)> {
    runtime::with_state(|s| s.shared_claims())
        .unwrap_or_default()
        .into_iter()
        .filter(|claim| claim.dimension == dimension)
        .map(|claim| (claim.x, claim.z))
        .collect()
}

pub(crate) fn known_claim_chunks(dimension: &str) -> BTreeSet<(i32, i32)> {
    own_territories(dimension)
        .into_iter()
        .chain(territories(dimension))
        .collect()
}

/// `submit_custom_geometry`: the cages around the player, rebuilt from the current claim state.
pub fn submit(host: &dyn ClientHost, draw: &mut dyn WorldDrawContext) {
    if !host.on(ID) || host.hud_mode() != HudMode::AllVisible || !runtime::with_state(|s| s.enabled)
    {
        return;
    }
    let Some(player) = host.local_player() else {
        return;
    };
    let (Some(position), Some(dimension)) = (
        player.entity().position(host),
        player.dimension(host).map(|d| d.to_string()),
    ) else {
        return;
    };
    let settings: visualization::Settings = client_state::state(|c| c.visual.clone());
    let own = if settings.own_visible || settings.friends_visible {
        own_territories(&dimension)
    } else {
        Vec::new()
    };
    let friends = if settings.friends_visible {
        territories(&dimension)
    } else {
        Vec::new()
    };
    let observed = if settings.friends_visible
        && let Some(scope) = public_claim_observations::session(host)
    {
        let confirmed = own.iter().chain(&friends).copied().collect();
        let half_span = [f64::from(settings.distance); 2];
        public_claim_observations::for_render(
            &scope,
            &dimension,
            [position[0], position[2]],
            half_span,
            &confirmed,
        )
        .into_iter()
        .map(|cell| (cell.x, cell.z))
        .collect()
    } else {
        Vec::new()
    };
    let own = if settings.own_visible {
        own
    } else {
        Vec::new()
    };
    let depth = if settings.through_walls {
        WorldDepth::ThroughWalls
    } else {
        WorldDepth::Tested
    };
    let spacing = crate::public_minimap::grid_step();
    let mut lines = Vec::new();
    for (claims, color) in [
        (friends, settings.styled_color(true)),
        (own, settings.styled_color(false)),
        (
            observed,
            (settings.styled_color(true) & 0xff00_0000) | 0xe45b65,
        ),
    ] {
        for (start, end) in
            visualization::geometry_with_spacing(claims, position, &settings, spacing)
        {
            lines.push(WorldLine::new(
                start,
                end,
                color,
                settings.line_width,
                depth,
            ));
        }
    }
    if !lines.is_empty() {
        let _ = draw.lines(&lines);
    }
}
