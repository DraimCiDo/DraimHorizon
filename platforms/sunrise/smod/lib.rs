// Mod crate template: tools/sunrise.py smod appends `pub mod <name>;` for overlay/crate/*.rs.
// Mod crate: runs in the game process. Game-side modules may call it as `mod_draimhorizon::...`.
use mod_api::{
    self, ClientChatEvent, ClientChatReceivedEvent, ClientHost, ClientLevelUnloadEvent,
    ClientTickPreEvent,
    ComputeFovEvent, GuiLayerPreEvent, Hooks, ScreenClosingEvent, ScreenInitPostEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent,
    MouseScrollingEvent, PlayerTurnEvent, RegisterClientCommandsEvent,
    RegisterClientTooltipComponentFactoriesEvent, Registrar, RegistrationContext,
    RenderFramePreEvent, RenderHandEvent, RenderTooltipGatherComponentsEvent,
    RenderGuiPostEvent, RenderTooltipTextureEvent, ScreenCharTypedPreEvent, ScreenRenderPostEvent, ScreenKeyPressedPreEvent,
};

#[derive(Default)]
struct Mod {
    session: std::sync::Mutex<client_host::SessionBoundary>,
}

impl Mod {
    fn connection_boundary(&self) {
        public_economy::reset_receipts();
        public_share::reset();
        public_schematic_keys::reset();
        public_schematic_capture::reset();
        public_schematic_verify::reset();
        public_map_art::reset();
        public_claims::leave();
        native_session::clear();
        self.session.lock().unwrap_or_else(|e| e.into_inner()).clear();
        client_state::reset();
        frame_bridge::reset();
        public_click::reset();
        pat::end_frame();
        pat::publish_hand(None);
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn client_player_logging_in(&self, _: &mut dyn ClientHost, _: &mut mod_api::ClientPlayerLoggingInEvent) {
        self.connection_boundary();
    }

    fn client_player_logging_out(&self, host: &mut dyn ClientHost, _: &mut mod_api::ClientPlayerLoggingOutEvent) {
        public_click::suspend(host);
        public_player_helpers::cancel(host);
        self.connection_boundary();
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        frame_bridge::tick(&*host);
        use client_host::SessionHost as _;
        let current = public_session::PublicSession(host).remote_session();
        let changed = client_state::observe(
            &mut self.session.lock().unwrap_or_else(|e| e.into_inner()),
            current.as_ref(),
        );
        if changed {
            public_claims::leave();
            public_click::reset();
            public_share::reset();
            seed_world::reset(); public_seed::reset();
            pat::end_frame(); pat::publish_hand(None);
            public_teleport::reset();
        }
        if let Some(session) = current.as_ref() {
            public_session::initialize(host, session);
        }
        public_relay::tick(host);
        public_inventory_helpers::tick(host);
        public_inventory_sort::tick(host);
        public_ore::tick(host);
        public_click::release(host);
        public_player_helpers::tick(host);
        public_schematic_keys::tick(host);
        public_share::tick(host);
        public_schematic_ghost::tick(&*host);
        public_schematic_capture::tick(host);
        public_schematic_verify::tick(host);
        public_map_art::tick(host);
        public_chat::tick(&*host);
        if !TEST_PREVIEW { public_claims_memory::tick(host); }
        public_outgoing::tick(host);
        public_translation_editor::tick(host);
        public_menu::tick(host);
        public_commerce_preview::price_tick(host);
        public_economy::tick(&*host);
        public_hud::tick(host);
        public_map::tick(host);
        public_minimap::tick(host);
        public_teleport::tick(host);
        public_trust::tick(host);
        public_typed::tick(host);
        public_server_ui::tick(&*host);
        public_pat::tick(host);
        public_click::tick(host);
    }

    // The HUD's world markers, over the finished HUD.
    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        public_minimap::draw(host, event.draw);
        public_hud::draw(host, event.draw);
        public_commerce_preview::price_hud(host, event.draw);
        public_schematic_panel::draw_hud(host, event.draw);
        public_teleport::draw(host, event.draw);
        public_server_ui::draw(host, event.draw);
    }

    fn client_chat(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientChatEvent<'_>,
    ) -> mod_api::Flow {
        if public_outgoing::typed(host, event.message.as_str()) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }

    fn interaction_key_mapping_triggered(&self, host: &mut dyn ClientHost,
        event: &mut mod_api::InteractionKeyMappingTriggeredEvent) -> mod_api::Flow {
        public_inventory_sort::interaction(&*host, event.key, event.cancelled);
        let flow = public_block_protection::interaction(&*host, event);
        if matches!(flow, mod_api::Flow::Continue) && !event.cancelled
            && matches!(event.key, mod_api::InteractionKey::Attack)
        {
            public_claim_observations::attack(&*host);
        }
        flow
    }

    fn client_pick(&self, host: &mut dyn ClientHost, event: &mut mod_api::ClientPickEvent<'_>) {
        public_clickthrough::pick(host, event);
        public_player_helpers::pick(host, event);
    }

    fn client_mining_predict(&self, host: &dyn ClientHost, event: &mut mod_api::ClientMiningPredictEvent) -> mod_api::Flow {
        public_player_helpers::mining_predict(host, event)
    }

    fn key_mapping_pre(&self, host: &mut dyn ClientHost, event: &mut mod_api::KeyMappingPreEvent<'_>) -> mod_api::Flow {
        if event.pressed { public_player_helpers::manual_press(host, event.mapping); }
        mod_api::Flow::Continue
    }

    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut mod_api::SubmitCustomGeometryEvent<'_>) {
        public_claim_borders::submit(host, event.draw);
        public_ore::submit(host, event.draw);
        public_schematic_anchor::submit(host, event.view, event.draw);
        public_schematic_ghost::submit(host, event.view, event.draw);
        public_schematic_capture::submit(host, event.view, event.draw);
    }

    fn client_packet(&self, host: &mut dyn ClientHost, event: &mut mod_api::ClientPacketEvent<'_>) {
        public_messages::packet(host, event.packet.id.as_str());
        public_server_ui::packet(&*host, event.packet.id.as_str());
        public_commerce_preview::packet(&*host, event.packet.id.as_str());
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut mod_api::InputKeyEvent<'_>) {
        public_server_ui::key(&*host, event.key, event.action == mod_api::KeyAction::Press);
    }

    fn client_chat_received(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientChatReceivedEvent<'_>,
    ) -> mod_api::Flow {
        if public_chat::received(&*host, event) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }

    // Chat cards replace the vanilla chat layer; the screen hooks track the chat screen and its
    // wheel and clicks over the cards. Other screen features chain their own calls here.
    fn gui_layer_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut GuiLayerPreEvent<'_>,
    ) -> mod_api::Flow {
        if public_economy::gui_layer(host, event.layer)
            || public_server_ui::gui_layer(host, event.layer, event.draw)
            || public_chat_view::gui_layer(host, event.layer, event.draw) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }
    fn customize_chat_overlay(&self, host: &mut dyn ClientHost, event: &mut mod_api::CustomizeChatOverlayEvent) {
        public_chat_view::customize_overlay(&*host, event);
    }
    fn screen_init_post(&self, host: &dyn ClientHost, event: &mut ScreenInitPostEvent<'_>) {
        // A screen can open and close between ticks; manual item moves must not look consumed.
        public_inventory_helpers::reset();
        public_chat_view::screen_shown(event.screen, true);
        public_inventory_search::shown(host, event.screen);
        public_inventory_sort::shown(host, event.screen);
        public_commerce_preview::shown(host, event.screen);
        if event.screen.id == "chat" && host.on("draimhorizon") {
            public_outgoing::layout_input(event.screen, event.widgets);
        }
    }
    fn screen_closing(&self, host: &dyn ClientHost, event: &mut ScreenClosingEvent<'_>) {
        if event.screen.id == "chat" { suggest::reset(); typed_commands::clear(); }
        public_chat_view::screen_shown(event.screen, false);
        public_map::closing(host, event.screen);
        public_translation_editor::closing(event.screen);
        public_menu::closing(event.screen);
        public_inventory_search::closing(event.screen);
        public_inventory_sort::closing(event.screen);
        public_merchant::stop();
        public_commerce_preview::closing(event.screen);
    }
    fn screen_mouse_scrolled_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> mod_api::Flow {
        if event.screen.id == "inventory" && public_inventory_sort::editing() { return mod_api::Flow::Cancel; }
        if public_commerce_preview::catalogue_scrolled(&*host, event.screen, event.scroll[1]) {
            return mod_api::Flow::Cancel;
        }
        if public_map::scrolled(&*host, event.screen, event.scroll[1]) {
            return mod_api::Flow::Cancel;
        }
        if public_menu::scrolled(&*host, event.screen, event.scroll[1]) {
            return mod_api::Flow::Cancel;
        }
        if public_chat_view::scrolled(&*host, event.screen, event.scroll[1]) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        public_merchant::stop();
        if public_map::pressed(host, event.screen, event.button) { return mod_api::Flow::Cancel; }
        if public_inventory_search::pressed(&*host, event.screen, event.button) { return mod_api::Flow::Cancel; }
        if public_inventory_sort::pressed(&*host, event.screen, event.button, event.modifiers) { return mod_api::Flow::Cancel; }
        if public_translation_editor::pressed(host, event.screen, event.button) {
            return mod_api::Flow::Cancel;
        }
        if public_menu::pressed(host, event.screen, event.button) {
            return mod_api::Flow::Cancel;
        }
        if event.screen.id == "chat"
            && host.on("draimhorizon")
            && public_outgoing::pressed(
                host,
                [event.screen.rect[2], event.screen.rect[3]],
                event.screen.mouse,
                event.button,
            )
        {
            return mod_api::Flow::Cancel;
        }
        if public_teleport::pressed(&*host, event.screen, event.button) {
            return mod_api::Flow::Cancel;
        }
        if public_commerce_preview::review_pressed(
            event.screen, event.button, event.modifiers, event.double_click,
        ) {
            return mod_api::Flow::Cancel;
        }
        if public_chat_view::pressed(&*host, event.screen, event.button) {
            mod_api::Flow::Cancel
        } else {
            public_commerce_preview::page_pressed(
                &*host, event.screen, event.button, event.modifiers, event.double_click,
            );
            mod_api::Flow::Continue
        }
    }

    fn screen_mouse_button_pressed_post(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ScreenMouseButtonPressedPostEvent<'_>,
    ) {
        public_merchant::pressed(host, event.screen, event.button, event.modifiers, event.double_click, event.was_click_handled);
        public_commerce_preview::page_post(&*host, event.screen, event.was_click_handled);
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> mod_api::Flow {
        if public_commerce_preview::review_released(host, event.screen, event.button, event.modifiers)
            || public_map::released(&*host, event.screen, event.button)
            || public_inventory_search::released(&*host, event.screen, event.button)
            || public_inventory_sort::released(event.button) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }

    fn screen_mouse_dragged_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ScreenMouseDraggedPreEvent<'_>,
    ) -> mod_api::Flow {
        if public_map::dragged(&*host, event.screen, event.button, event.delta) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }

    fn register(&self, registrar: &mut dyn Registrar, context: &RegistrationContext) {
        mod_entry::register(registrar);
        public_inventory_search::register(registrar, context);
    }
    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        mod_entry::commands(event.commands);
    }
    fn compute_fov(&self, host: &dyn ClientHost, event: &mut ComputeFovEvent) {
        camera_zoom::fov(host, &mut event.degrees);
    }
    fn player_turn(&self, host: &dyn ClientHost, event: &mut PlayerTurnEvent) {
        camera_zoom::turn(host, &mut event.x, &mut event.y);
    }
    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        public_click::frame(host);
        public_server_ui::frame();
        public_pat::frame();
        public_player_helpers::frame(host);
        frame_bridge::tick(&*host);
        camera_zoom::frame(&*host, event.elapsed);
    }
    // The wheel steps the zoom factor while zoomed, in place of the hotbar.
    fn mouse_scrolling(
        &self,
        host: &mut dyn ClientHost,
        event: &mut MouseScrollingEvent,
    ) -> mod_api::Flow {
        if camera_zoom::scroll(&*host, event.accumulated[1]) {
            mod_api::Flow::Cancel
        } else {
            mod_api::Flow::Continue
        }
    }
    fn register_client_tooltip_component_factories(
        &self,
        _: &RegistrationContext,
        event: &mut RegisterClientTooltipComponentFactoriesEvent<'_>,
    ) {
        event
            .factories
            .register::<shulker_peek_tooltip::Contents, shulker_peek_tooltip::Grid>(|contents| {
                shulker_peek_tooltip::Grid(contents.0.clone())
            });
    }
    fn render_tooltip_gather_components(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderTooltipGatherComponentsEvent<'_>,
    ) -> mod_api::Flow {
        shulker_peek_tooltip::gather(host, event.stack, &mut event.elements);
        mod_api::Flow::Continue
    }
    fn render_tooltip_texture(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderTooltipTextureEvent<'_>,
    ) {
        shulker_peek_tooltip::tint(
            host,
            event.stack,
            &mut event.background,
            &mut event.border_top,
            &mut event.border_bottom,
        );
    }
    // Sunrise builds the screen-render view (and calls `native_screen_render_post`, where the
    // `menu-render` injection draws the mod screens) only while a mod listens to the hook.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if public_translation_editor::draw(host, event.screen, event.draw) {
            return;
        }
        if public_map::draw(host, event.screen, event.draw) {
            return;
        }
        if public_menu::draw(host, event.screen, event.draw) {
            return;
        }
        public_inventory_search::draw(host, event.screen, event.draw);
        public_inventory_sort::draw(host, event.screen, event.draw);
        public_commerce_preview::draw(host, event.screen, event.draw);
        // The outgoing-translation button on the chat screen.
        if event.screen.id == "chat" && host.on("draimhorizon") {
            public_chat_view::draw_on_screen(host, event.draw, |host, ui| {
                public_outgoing::draw(host, ui, event.screen.mouse)
            });
        }
    }
    fn render_player_pre(&self, host: &dyn ClientHost, event: &mut mod_api::RenderPlayerPreEvent<'_>) -> mod_api::Flow {
        if host.on("draimhorizon") {
            pat::record(event.who.name, event.player.id);
            pat::begin_player(event.player.id, event.who.local);
        }
        else { pat::end_player(); }
        mod_api::Flow::Continue
    }
    fn humanoid_setup_anim(&self, _: &dyn ClientHost, event: &mut mod_api::HumanoidSetupAnimEvent<'_>) {
        pat::humanoid(event);
    }
    fn render_player_post(&self, _: &dyn ClientHost, _: &mut mod_api::RenderPlayerPostEvent<'_>) {
        pat::end_player();
    }
    fn render_frame_post(&self, _: &mut dyn ClientHost, _: &mut mod_api::RenderFramePostEvent) {
        pat::end_frame();
    }
    // The menu mixin receives typed characters only while a mod listens.
    fn screen_char_typed_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> mod_api::Flow {
        if event.screen.id == "inventory" && public_inventory_sort::editing() { return mod_api::Flow::Cancel; }
        if public_inventory_search::typed(&*host, event.screen, event.c, event.modifiers)
            || public_menu::typed(&*host, event.screen, event.c, event.modifiers) { mod_api::Flow::Cancel }
        else { mod_api::Flow::Continue }
    }
    fn screen_key_pressed_pre(&self, host: &mut dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> mod_api::Flow {
        // Ctrl-F changes the game's private chat-search state during this event.
        // Drop old names before the native screen updates its new query.
        if event.screen.id == "chat" && ((event.key == "key.keyboard.f" && event.modifiers & 2 != 0)
            || typed_commands::ENTER_KEYS.contains(&event.key)) { suggest::reset(); }
        if public_map::key(host, event.screen, event.key, event.modifiers)
            || public_inventory_sort::key(&*host, event.screen, event.key, event.modifiers)
            || public_inventory_search::key(&*host, event.screen, event.key, event.modifiers)
            || public_menu::key(&*host, event.screen, event.key, event.modifiers)
            || public_typed::key(host, event.screen, event.key, event.repeat) { mod_api::Flow::Cancel }
        else { mod_api::Flow::Continue }
    }
    fn render_hand(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderHandEvent<'_, '_>,
    ) -> mod_api::Flow {
        if host.on("draimhorizon") {
            pat::render_hand(event.render);
        }
        mod_api::Flow::Continue
    }
    fn client_resources_reloaded(&self, _: &dyn mod_api::ClientReloadHost, _: &mut mod_api::ClientResourcesReloadedEvent) {
        public_schematic_ghost::reload_models();
        public_schematic_capture::reload();
        public_schematic_verify::reset();
        public_map_art::reset();
    }

    fn client_stopping(&self, _: &mut dyn ClientHost, _: &mut mod_api::ClientStoppingEvent) {
        public_chat::finish();
        public_map::finish();
        native_session::finish();
    }

    fn client_level_unload(&self, host: &mut dyn ClientHost, _: &mut ClientLevelUnloadEvent<'_>) {
        public_click::suspend(host);
        public_schematic_keys::reset();
        public_schematic_capture::reset();
        public_schematic_verify::reset();
        public_map_art::reset();
        public_player_helpers::cancel(host);
        seed_world::reset(); public_seed::reset();
        public_click::reset();
        frame_bridge::reset();
        suggest::reset();
        public_map::reset(host);
        public_minimap::reset(host);
        self.session.lock().unwrap_or_else(|e| e.into_inner()).clear();
        client_state::reset();
        public_inventory_search::reset();
        public_inventory_sort::reset();
        public_ore::reset();
        public_inventory_helpers::reset();
        public_chat::level_unload();
        public_server_ui::reset();
        public_claims::leave();
        public_teleport::reset();
        public_trust::reset();
        public_typed::reset();
        public_economy::reset_receipts();
        public_chat_view::reset();
        public_outgoing::reset();
        public_translation_editor::reset();
        public_menu::reset();
        pat::end_frame(); pat::publish_hand(None); pat::forget();
    }
}

/// (subject DER, SPKI DER, optional name-constraints DER) of each Mozilla root.
pub fn tls_roots_der() -> Vec<(&'static [u8], &'static [u8], Option<&'static [u8]>)> {
    webpki_roots::TLS_SERVER_ROOTS
        .iter()
        .map(|t| {
            (
                t.subject.as_ref(),
                t.subject_public_key_info.as_ref(),
                t.name_constraints.as_ref().map(|n| n.as_ref()),
            )
        })
        .collect()
}
