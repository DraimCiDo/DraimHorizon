// This module lives beside finish_render_frame. All returned data is owned by the mod crate.
use sunrise_gameplay_common::game::native_hooks::base::BaseGameExt1 as _;

pub fn scope(game: &crate::game::ClientGame<'_>) -> Option<mod_draimhorizon::frame_bridge::Scope> {
    if !game.on("draimhorizon") { return None; }
    let server = game.native_client_server()?;
    let address = server.address?;
    if server.integrated_local || address.is_empty() { return None; }
    let player = game.client_local_player()?;
    Some(mod_draimhorizon::frame_bridge::Scope {
        address: address.to_ascii_lowercase(), uuid: player.uuid(), epoch: player.entity().epoch().get(),
    })
}

pub fn frame(game: &mut crate::game::ClientGame<'_>) {
    use mod_draimhorizon::frame_bridge as bridge;
    // Public listeners may stop while disabled. Discard pending input and refill state.
    let enabled = game.on("draimhorizon");
    mod_draimhorizon::native_session::frame(enabled);
    if !enabled {
        mod_draimhorizon::public_click::suspend(game);
        mod_draimhorizon::public_player_helpers::cancel(game);
        mod_draimhorizon::pat::end_frame();
        mod_draimhorizon::pat::publish_hand(None);
        mod_draimhorizon::public_inventory_helpers::reset();
        mod_draimhorizon::public_click::reset();
    }
    let actual = scope(game);
    let sample = actual.as_ref().and_then(|scope| {
        let player = game.common.player.as_ref()?;
        // Peek only. The original body still consumes this sample and dispatches its post event.
        let (world_partial_tick, partial_tick) = game.client.extras.frame_partial_ticks
            .unwrap_or_else(|| game.frame_partial_ticks());
        Some(bridge::Snapshot {
            scope: scope.clone(), position: [player.position.x, player.position.y, player.position.z],
            yaw: game.common.yaw, pitch: game.common.pitch, dimension: game.common.dim.id().to_owned(),
            tick: game.common.ticks as u64, world_partial_tick, partial_tick,
        })
    });
    bridge::publish(sample);
    let count = game.client.remote.as_ref().map_or(0, |r| r.chat_received as u64);
    let added = mod_draimhorizon::public_messages::fresh(actual.as_ref(), count);
    if added > 0 {
        let chat = &game.client.chat_ui.chat;
        let components = chat.recent_components(added);
        let lines = chat.recent_lines(added);
        for (component, line) in components.iter().zip(lines.iter()).rev() {
            mod_draimhorizon::public_messages::capture(&component.to_string(), line);
        }
    }
    if mod_draimhorizon::public_messages::pending(actual.as_ref())
        && game.client.titles.overlay_time >= 55
        && let Some(message) = game.client.titles.overlay.as_ref()
    {
        mod_draimhorizon::public_messages::overlay(game, &message.plain());
    }
    let trade = game.common.station.as_ref().and_then(|s| s.merchant.as_ref())
        .map(|m| (m.scroll, m.focused, m.session.selection_hint));
    mod_draimhorizon::public_merchant::frame(game, trade);
    if let Some(owner) = actual.as_ref().filter(|owner| bridge::roster_due(owner)) {
        let rows = game.client.remote.as_ref().and_then(|remote| {
            if remote.listed.len() > bridge::ROSTER_LIMIT { return None; }
            remote.listed.iter().map(|uuid| remote.tab_players.get(uuid)
                .map(|player| (*uuid, player.name.clone()))).collect()
        });
        if scope(game).as_ref() == Some(owner) { bridge::publish_roster(owner, rows); }
    }
    crate::game::client_side::chat::draimhorizon_nicknames::publish(game, actual.as_ref());
    if let Some(operation) = bridge::take_operation(actual.as_ref()) {
        // A second actual-game check is adjacent to the call; no lock is held across game hooks.
        if scope(game).as_ref() == Some(&operation.scope) {
            let _ = crate::game::client_side::draimhorizon_bridge_ops::command(game, &operation.command);
        }
    }
}
