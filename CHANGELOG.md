# История версий

## 1.15.0

- Read the play.playhorizon.dev chat format (`Name »  message`) as player chat, with the head, name, translation, repeats and the "global chat off" switch. Joins, leaves, deaths, advancements and whispers that the server decorates the same way stay events and whispers. The same words typed by a player stay a message.
- Recognize a `[Mod]` or `[Admin]` tag before the sender in server team chat and in decorated server lines, and show it as the cosmetic staff badge.
- Add a team chat colour on Horizon (Settings → Chat → Appearance → "Team chat colour", RU: «Цвет командного чата»). It opens the colour wheel and is saved only on Done. The default is `#77D9B0`.
- Add a switch on Horizon (Settings → Chat → Appearance) that inverts Alt in chat: messages show the original text, and holding Alt shows the translation. The default stays translation first.
- Show an Accept/Decline card for `/tpahere` requests, titled "Teleport to" (RU: «Телепорт к игроку») with a portal icon, on Horizon and Sunrise. A newer request from the same player replaces the older card.

## 1.12.0

- Integrate the updated Horizon SMP auction layout, verified native listing reviews, sale receipts with validated fee and net amounts, and cosmetic staff badges tied to server chat provenance.
- Include the Sunrise Full map, claims, schematic and Map Art changes below in the shared Launcher and SMP candidate.
- Keep translation page navigation and Save/Cancel usable after a resize. Stop hidden inventory search from intercepting input on Horizon and Sunrise.
- Add the Sunrise Full acceptance ledger for separate fresh and upgraded profiles, and make the mining and navigation route tests deterministic under CPU contention.
- Target the official Horizon Nightly at `c666da0` and use Horizon's native reconnect tracker and refusal policy.

## 1.11.0

- On the Sunrise explored map, press L to center the view on your last death in the dimension you are viewing. This does not change the dimension, height layer or zoom.

## 1.10.0

- Sunrise Full can save, preview and verify local schematic placements in single-player worlds. Placements stay separate by account, save folder and dimension, and existing multiplayer placements are unchanged.

## 1.9.13

- Keep waypoints, the last-death marker, the player arrow and compass labels visible at the right and bottom edges of the Sunrise explored map. Waypoint drawing and right-click selection now use the same bounds.

## 1.9.12

- Fix Sunrise Full verification of exported 128 × 128 Map Art placements, including their floor and guide row. The scanner reads only resident chunks, at most one new chunk per tick; ordinary schematic limits stay unchanged.

## 1.9.11

- On Sunrise Full, J → Trading shows distinct sale receipts observed on the official Horizon SMP during the current session. It does not import history, send commands, or buy or sell anything.

## 1.9.10

- On Sunrise Full, preview compatible 128 × 128 Map Art drafts after manually copying the exported .litematic into the mod's managed schematics folder and choosing it under J → Schematics → Files. The separate 32,768-block verification cap is unchanged.

## 1.9.9

- On Sunrise Full, keep the read-only auction catalogue when players use SMP's numbered spectral page arrows. The adjacent page and its exact return arrow must both match.
- On Sunrise Full, show localized cosmetic Mod and Admin labels on supported Horizon SMP live chat, whisper, join, leave and death messages. Roles are not used as identity or permissions.

## 1.9.8

- On Sunrise Full, keep the read-only auction catalogue on pages opened by verified manual Next or Previous clicks. Each page is read separately, and the mod never navigates, reviews or trades from a followed page.

## 1.9.7

- On Sunrise, keep checking visible schematic positions beyond the nearest already-built blocks so nearby gaps can appear in the ghost preview. The existing per-frame limits are unchanged.

## 1.9.6

- On Sunrise Full, use J → Schematics → Files to save and select a placement at your feet from an existing local .litematic. The file is validated before saving; existing files and placements are kept, and no blocks are placed.

## 1.9.5

- Run the pull-request Sunrise SDK check for the Full package only. The Test Preview profile and its release workflow are unchanged.

## 1.9.4

- Add a dedicated pull-request check for Sunrise Full and Test Preview packages using the pinned official SDK. The check does not publish artifacts or releases.

## 1.9.3

- On Sunrise, add a localized Schematics tab with saved-placement selection, preview status, verification, capture tools and Map Art folders. The HUD shows the current selection's preview status.

## 1.9.2

- On Sunrise, add an opt-in Map Art import from a local PNG or JPEG into a new 128 × 128 carpet `.litematic` draft. No blocks are placed and existing drafts are not overwritten.

## 1.9.1

- On Sunrise, add a read-only catalogue of verified buy-now auction lots on the open page, with quantities, total prices, sellers and expiry text. Hover a row to locate its native slot.
- On Sunrise, add one-time local verification of a selected saved schematic against resident chunk snapshots. Distinguish matched, missing, mismatched, unloaded and unreadable blocks.

## 1.9.0

- On Sunrise, add a guarded Review listing button for verified buy-now auction lots. It opens only the server's review screen, never a purchase.
- On Sunrise, add local schematic selection and block-state-only `.litematic` export with `/horizonselection`.
- On Sunrise, show verified, session-local `/claim info` observations on the explored map and opt-in 3D borders, without overriding known claims.

## 1.8.0

- On Sunrise, render translucent models from a selected saved schematic in nearby visible loaded sections, only where the destination block is air.
- Add a read-only Sunrise tooltip preview for supported SMP market and auction inventories opened by manually typing `/market`, `/shop`, or `/ah`. The current Test Preview build still leaves commerce off.

## 1.7.0

- Show the player’s most recent death on the Sunrise explored map in its recorded dimension.

## 1.6.0

- Restore the Map and claims tab in Sunrise's J menu for available map preferences and optional 3D claim borders.
- On Sunrise, add confirmed replies to manually typed SMP `/claim info` to the current session's minimap observations. These observations do not change claims or persist across sessions.
- On Sunrise, show an orientation marker at the selected visible schematic placement's origin in nearby loaded terrain. The marker does not render or place schematic blocks.

## 1.5.0

- On Sunrise, right-click a visible waypoint on the explored map to open the existing editor. Overlapping markers must be separated by zooming before they can be selected.

## 1.4.2

- Show Horizon SMP nearby chat (`[Nearby] name: text`) as player messages with incoming translation, and translate only the text of a typed `/pc` message.
- Label the teleport request help, the sent `/tpahere` confirmation and the `/claim show` chunk border replies in chat.

## 1.4.1

- Pause the Sunrise package: releases build, check and publish only the Horizon `.hmod`, and the Sunrise Dev pin no longer blocks a Horizon release.

## 1.4.0

- Add SMP Teams command shortcuts to J and a Teams chat channel with incoming and outgoing translation on Horizon and Sunrise.
- Give server advancement, home, teleport and team replies dedicated chat labels and preserve the original text in history.
- On Horizon, paste signed world seeds from the clipboard and return to the map settings in J when closing the seed editor.

## 1.3.3

- Name the workspace package `draimhorizon` and preserve the existing Rust library imports.
- Clear Sunrise claim data when the player leaves or changes account or server.
- Defer Sunrise block-break starts until the game has a chance to send the hotbar slot selected by Auto Tools.

## 1.3.2

- Remove the /ah and /market tools (economy book, background market queries, commerce screen, market HUD and Trades key) from Sunrise only, retiring the `live-commerce-inventory` native callback. Horizon keeps them; economy preferences are preserved.

- Retire the Sunrise `clickthrough-local` callback: Sunrise single player uses the remote interaction path, and its client never calls `use_item_as_player`.

- Observe typed Sunrise chat commands through the chat input and the public Enter key, retiring `outgoing-translation`: typed whispers are translated publicly, typed teleport, trust and `/claims` commands reach their public owners, auto-trust runs on the public path and `/claimborders` actions are public. Fix the keypad Enter key name.

- Remove from Sunrise only the features its public API cannot replace: chat validation-error capture, remote clickthrough, the villager trade click and action-bar claim observations. Horizon keeps them.

- Capture Sunrise client chat notices through the replaceable `Chat::add` and retire the `chat`, `chat-capture` and `chat-capture-player` callbacks, whose server and player lines already reach the public chat.

- Record typed Sunrise `/claim` and `/unclaim` for their server confirmation in the public claim memory, and retire the `command` and `claim-break-evidence` callbacks. Observed land from `/claim info` is not collected on Sunrise yet.

- Draw the Sunrise server and economy sidebar cards, the custom Tab list with pages, distances and ping, and the server tick rate through the public API, retiring the `server-tps-packets` and `custom-tab` callbacks. The cards stack beside the public minimap.

- Draw opt-in 3D claim borders on Sunrise as public world lines, and retire the native search highlight callback in favour of the public item decorations. 17 native callbacks remain.

- Open the Sunrise waypoint editor at the player's position with the waypoint key, as on Horizon.

- Pat players on Sunrise through the public API: the Pat key, the aimed player, relay pat events with their trust and distance checks, and the first- and third-person arms.

- Sort, top up, restock and move items on Sunrise through the public API: the S/F/R/T buttons, middle-click sorting, the sort editor and its saved `inventory_tools` settings, with verified ordinary pickup clicks. Storage trust comes from the used block or storage vehicle. This retires `inventory-open`, `inventory-entity`, `inventory-block` and `inventory-tools-below-items`; 13 native callbacks remain.

- Highlight ores in loaded chunks on Sunrise through the public API: the Experiments tab of the J menu, the ore key and through-wall outlines from chunk snapshots scanned off the game thread. Seed-based ore prediction is removed from Sunrise only, since its client has no public world generator. This retires `render`; 12 native callbacks remain.

- Disable on Sunrise only the features its public API cannot carry, tracked in issue #97: schematics, claim observations from other players' land, native world map extras (mob/death layer, map waypoint editing, map art), the native J menu screens and the Seed tab. This drops the last 12 native callbacks; the Sunrise package has no rejected rows and ships only the frame bridge and nickname suggestion native rows listed in `platforms/sunrise/preview.toml`, so the unused native game modules are no longer compiled by the launcher. Horizon and saved data are unchanged.

## 1.3.1

- Audit the five Sunrise chat capture and outgoing translation callbacks against the pinned public API and record why each remains a full-package gate.

## 1.3.0

- Replace Sunrise QOL input hooks with public schematic key edges and click mapping holds, including hold mode and input release on lifecycle changes.

- Restore Sunrise preview Auto Eat and Auto Tools using public item components, predicted inventory swaps, hotbar selection and input mappings.

- Share the Auto Eat input controller across native adapters and test selection, manual interruption, stack replacement and timeout handling.

- Flush pending chat history and native stores from the Sunrise client shutdown event.

- Use Sunrise login and logout events for session cleanup, including same-server reconnects and disconnects before a player exists.

- Route third-person pat poses through public Sunrise player and humanoid events with frame-scoped model selection.

- Show saved waypoints on the Sunrise explored map with names on hover.

- Restore discrete Auto Click pulses in the Sunrise preview using ordinary input mappings. Keep the button and pace session-local and start disabled on every world change.

- Open Sunrise settings through the registered Options toggle and public tick. Add sidebar navigation with shared Lucide icons and a compact layout. Drain pending explored-map writes on normal client shutdown.

## 1.2.0

- Open the Sunrise explored map with M. Reuse minimap surface scans and the existing atlas store. Refresh the image when reopening the same view and hide stale images during navigation.

## 1.1.0

- Recover the Sunrise minimap texture after an unknown/lost allocation, keep refused uploads hidden and release a successful stale-session allocation.

- Bind experimental ore predictions to the explicitly selected world seed, invalidate generators and results after seed changes, and require input before prediction. Loaded-chunk highlighting remains independent of a seed.

- Read loaded client chunks through Sunrise's side-shared Host::chunk API for minimap terrain and cave-light detection; the previous server-only lookup returned no snapshots on a client.

- Suppress the independently drawn focused vanilla chat history on Sunrise through the public placement event while preserving the chat input, widgets and vanilla mode. The modern cards still replace the HUD chat slot.

- Preserve the frame's real WorldLook in the Horizon ghost-render adapter, fixing the native launcher's missing-look build error. Compile the separate modified render crate during source checks.

- Replace the built-in Seed Map world seed with explicit, blank-by-default session input. Add Sunrise J World seed controls and a native seed-entry form, refuse invalid 64-bit values, bind predictions and found POIs to the chosen seed, cancel old workers and retain existing saved POI files. The full Sunrise generator remains migration work.
- Document the owner-confirmed Horizon SMP join workaround for pinned Sunrise Dev's native route: disable unused built-in GeckoLib using its normal mod switch when its required animation payload is absent on the server. Keep payload admission checks and dependent content requirements intact.

## 1.0.1

- Prepare the first owner-requested test prerelease. Add an explicit Sunrise preview profile containing the public Hooks crate and the two implemented native adapters; temporarily disable unported native features and their shortcuts without deleting settings or source. Require that exact test package's SDK and staged-client checks before immutable GitHub prerelease publication; keep the default full migration and its acceptance gates intact.

- Add Sunrise's public J waypoint editor for names, decimal coordinates, colors and marker kinds, including keyboard/clipboard editing and compact RU/EN layouts. Keep marker identity, reject changed records or sessions, and replace live data only after saving successfully. Retain the separate native popup and generic input migration gates.

- Integrate claim memory into the full Sunrise migration: restore cached own claims, request the background `/claims` list, persist settled records on one bounded worker and exchange owner/single-peer-bound `[DHC1]` pages. Match asynchronous results and exit retries to their exact write IDs. Keep this slice disabled in the initial test preview; native reader/writer ownership and observations remain migration work.

- Pick the minimap's cave layer underground outside the Nether on Sunrise from the public chunk snapshot's sky light at the player's head, matching the native live minimap; unlit snapshots keep the surface layer.

- Add Sunrise's public J Waypoints list with coordinates, bounded paging, create-here names and confirmed deletion through the existing waypoint command/store. Bind actions to account/server/world and the displayed record; preserve data on failed saves and keep unavailable storage read-only. Retain the native waypoint editor migration gates.

- Move Sunrise glow-berry protection to the public pre-action event, sharing Horizon's cave-vine policy. Preserve entity precedence, live block reads, both hands, held mining, sneak bypass and swing cancellation. Expose the saved switch in J Helpers, apply successful saves immediately and reject older reads; retain the independent clickthrough gates.

- Expose the migrated Auto Totem and hotbar refill in Sunrise's public J Helpers page. Keep existing preferences, disable controls until settings load, reject pre-save worker results, and lay out six tabs without losing compact chat controls in English or Russian.

- Preserve Sunrise helper ordering by observing hotbar refill after the totem's predicted swap, including refusal; reset observations when a screen opens even between ticks.

- Move Sunrise Auto Totem and hotbar refill to public ticks and ordinary predicted menu swaps. Bind observations to account/world/menu, forget them behind screens or on disable, preserve last-item-only refill and totem priority, and remove their duplicate native execution. Auto Eat, Auto Tools and Auto Click remain separate migration gates.

- Update the compatibility and migration notes with verified Horizon compilation, the current Sunrise API/probe results and retained callback gates; remove obsolete automation and roster-limit claims.

- Remove Show Invisible Entities only from Sunrise at the owner's request: omit its menu control and native renderer/modules, stop reading or writing its legacy preference there, and retain the complete Horizon feature and saved data.

- Replace Sunrise's chat-input layout callback with public screen initialization and widget bounds, preserving space for the translation button on compact GUIs and resize. Keep native input content, caret and selection.

- Publish Sunrise nickname completions from the guarded native bridge using the full server roster. Bind suggestions to account/server/world, expire them after 500 ms, preserve native Tab/caret/selection handling, and clear them for chat search or disabled command input.

- Discover Sunrise friends and relay peers from the full server-listed roster through the session-bound native bridge. Refresh at most five times per second, expire after 500 ms, bound the snapshot to 2048 profiles and label the public 80-row fallback as partial.

- Replace Sunrise's legacy chat drawing callback with the public feed and request-card renderers. Preserve modern-off, hidden chat, commands-only visibility and F1 behavior while retaining separate capture/input migration gates.

- Bind Sunrise request cards and bounded queued answers to the exact account, server and world. Keep the public auto-trust sender disconnected until typed manual revocations are preserved; retain the native controller and grants.

- Port read-only Sunrise inventory search to public screen events and item decorations, preserving bounded UTF-8 editing, Ctrl-F, clipboard, result counts, commerce exclusions and item highlighting. Keep Horizon's native adapter and manual sorting controls.

- Replace Sunrise's vanilla-sidebar suppression hook with public `gui_layer_pre`, using the same economy preferences as native commerce. Refresh bounded settings on a background worker; retain the independent custom sidebar renderer.

- Bind Sunrise's live minimap to the local player, server and world epoch, including single-player saves. Hide stale terrain across transitions or failed texture uploads, and clip coordinate chips within compact GUI bounds.

- Draw HUD world markers on Sunrise's public canvas: own waypoints and online friends with faces, crosshair distance, Lucide icons and scaled labels, hidden with F1. Horizon now builds the same markers through the shared `hud_markers` module.
- Add the Sunrise public minimap: terrain scanned from public chunk snapshots within a per-tick budget, composed with the shared map shading, uploaded as a dynamic texture and drawn with the native frame, compass, scale bar, player arrow, claims, waypoints, friends and the coordinates chip. Mobs, the last-death marker, claim memory/observations and non-Nether cave detection are not yet included.
- Load own claims on Sunrise: the automatic `/claims` reply on Horizon SMP is parsed into the claim state (minimap claims) and hidden with the same reply window as on Horizon when routine replies are quiet. A typed `/claims` cannot be observed through the public API yet.
- Show teleport and trade request cards on Sunrise: exact server requests appear at the top of the HUD with Accept/Decline and the 60 s bar, answered from the chat screen on Horizon SMP.
- Keep Sunrise's public auto-trust sender and acknowledgement observer disconnected until typed manual revocations are observable; preserve the native controller and per-account cache.
- Restore formatting, Clippy and tests after retiring the automation tabs.
- Keep the nickname-only chat hook on Sunrise's render crate after retiring the shared bot hook. Include it in the explicit SDK registry compilation probe.

- Remove the entire Baritone tab and Experiments > Automation, including navigation, automatic mining/building, farm/drain/storage jobs and their input hooks, commands and hotkeys. Preserve existing saved data.
- Keep Auto Eat, Auto Tools and Auto Click. Replace the former Controls helper category with Auto Click only; remove Auto Resume and Human Look.
- Keep manual schematic loading, previews, editing, materials, layers, capture, sharing, verification and map art; remove only Build. Keep nickname suggestions independent of the retired bot handler.

- Inline local Rust includes across Sunrise's split gameplay crates for source staging. Mount the frame bridge in the merged source owner for that check while retaining its SDK-indexed destination in the shipping package.

- Replace the completed outgoing-button drawing and manual camera-turn native hooks with public Sunrise events. Native automation reads the same three-second manual-camera lease; unrelated chat/gameplay callbacks remain enabled for migration.

- Specialize source-stage client module gates only when the original Cargo compilation proves that package's client feature was enabled. Preserve unknown conditions, source originals and SDK replacement checks.

- Add the guarded Sunrise frame bridge foundation: owned player/frame samples and bounded deferred commands tied to the actual account, server and world epoch at execution. Compile this adapter independently through the official SDK; keep unported native hooks as mandatory failures.

- Place Sunrise support modules in the pinned SDK's split gameplay sources, including overlay and synthetic relay modules. Preserve native hook rows and acceptance checks; unsupported hooks still block installation.

- Add Sunrise's public J menu with Friends, Requests, Find Player, Network and Chat pages. Confirm the displayed identity and sharing before friendship actions; recheck session, UUID and peer key at execution. Support declining requests and remove friends by exact UUID, refusing ambiguous nicknames. Preserve the parent menu when editing translation languages.

- Share relay lifecycle, consent processing, paced message delivery and party/friend/waypoint commands between Horizon and Sunrise public ticks. Recheck account/server ownership before commands and transport creation, including state reset during host callbacks.

- Open Sunrise translation-language preferences with a right click on the chat direction button. Preserve the actual chat parent, cancel unsaved drafts across session changes, and retain selections when saving fails.

- Integrate Sunrise public canvas drawing, chat cards/history, incoming translation and queued outgoing translation. Recheck account/server scope before chat capture and replies, cache appearance/toggle settings outside frame drawing, and keep translated slash-prefixed text in signed chat rather than executing commands.

- Expose the existing relay and translation workers to Sunrise public controllers with explicitly pinned registry dependencies. Add an isolated official-SDK registry build without changing the full package acceptance gates.

- Prepare a separate managed relay Compose deployment on TCP 9443 with externally managed TLS, explicit empty shared credentials, config validation and rollback instructions. Include managed templates while excluding real environment files and TLS keys from deployment archives.

- Keep friends pinned to their accepted identity across the public-relay migration. A matching UUID/nickname no longer causes automatic key replacement or transfers existing consent to a new key.
- Use the project-operated WSS relay automatically without player-entered addresses or bearer tokens. Replace network setup fields with status and retry controls. Keep identity/friend/consent storage unchanged and retain private relay settings for rollback without forwarding their credentials. Disable the former private Shared DeepL fallback while preserving personal keys.
- Refresh the official Horizon Nightly source pin and hashes to `7ec3f5b`. Adapt empty armor rendering and synthetic item construction to this build, and read the active container acknowledgement independently of inventory state. Native validation remains required.
- Introduce a shared session host for relay identity, player-list reads and local notices. Sunrise observes account/server boundaries through public `client_tick_pre` and `client_level_unload` events. Share the relay/session state owner with public lifecycle callbacks so account, realm and unload changes also discard transport handles and pending work. Initialize the existing friendship/pin/waypoint stores through the public host and preserve the saved auto-connect choice, including the legacy launcher directory before synchronizing the typed setting snapshot. Full social/menu dispatch migration remains pending.
- Compile and test Sunrise's public API crate independently in CI without weakening the full native package and source-staging gates.
- Validate native support-module destinations against the pinned SDK's indexed gameplay files, including Sunrise's split gameplay crates. Obsolete `sunrise-client/src/game.rs` destinations now fail preflight instead of being accepted by a path-prefix check.
- Include same-name SDK candidates and their explicit refusal reasons in missing-hook diagnostics. Candidates are diagnostic hints only; no hook is automatically retargeted or accepted.

## 1.0.0

- Rewrite the README around installation, current client verification, relay data handling and upgrade behavior. Move detailed feature instructions into `docs/features.md`.

- Restore Horizon Nightly packaging and native validation for `.hmod`.
- Track the latest published Sunrise Dev release. Update the development target to Dev `814d486`.
- Move Sunrise first-person pat rendering to the public hand-render hook.
- Move existing launcher data from `claim_borders` to `draimhorizon` on upgrade when the new directory is absent. Existing `draimhorizon` data takes precedence when both directories are present.
- Stagger relay reconnects after a shared interruption and test recovery across a relay restart.

## 0.46.0

- Private messages are translated when outgoing translation is on. In `/msg`, `/tell`, `/w` and `/whisper` (followed by a player name), and in `/r` and `/reply`, only the message text goes to the translator; the command and recipient are sent exactly as typed. Long translations are split so that every line, prefix included, fits the 256-character limit, and a failed translation sends the original whisper. A translated `/r` or `/reply` is sent as `/msg` to whoever whispered last when Enter was pressed, so a whisper arriving during translation cannot redirect it. Other commands still go to the game untouched.
- Polish chat is now detected in automatic mode. Polish typed without diacritics (`siema co tam`, `gdzie jest baza`) used to look like unidentified ASCII and was skipped as English, so it was never translated; it is now recognised by common words and by Polish-only letters, also after an English greeting. Finnish, Dutch, Swedish, Danish, Czech and Turkish gained the same word lists (and letter markers for Czech and Turkish), which also fixes their source badges.
- Added regression tests for whisper parsing, prefixed splitting and the new language detection, including English lines that must still be left alone.

## 0.45.3

- Обновлён пакет для Sunrise до DEV `ba1f24e` (`dev-2026-11-26-ba1f24e`, Java 26.3). Хеш `crates/sunrise-client/src/net.rs` не изменился, но две используемые модом API — да, поэтому адаптеры обновлены.
- В этой сборке динамические текстуры стали отдельными GPU-текстурами: `HudAtlas` больше не хранит их таблицу и `dynamic_names()`. Карта мира, Seed Map и миникарта создаются и обновляются через `Game.dynamic_textures` и рисуются `HudBatch::dynamic_texture`, а пиксели Seed Map теперь идут прямо в текстуру, без патча атласа. Раньше отрисовка шла через атлас, из-за чего миникарта показывала отсутствующую текстуру, а карты — только метки.
- `SystemToast::update` получил параметр `ToastClock`: общий вызов для Horizon остаётся прежним, а правило `[[rewrite]]` в `platforms/sunrise/platform.toml` передаёт `ToastClock::Real`, сохраняя отсчёт по реальному времени.
- После обновления клиента до этой Dev-сборки установите новый `.smod` и пересоберите нативные моды: нативная сборка работает ровно с одной версией игры.
- Проверки Horizon и выпуск `.hmod` остаются приостановленными, пока репозитории horizon-rust недоступны.

## 0.45.2

- Обновлён пакет для Sunrise до DEV `6a02076` (`dev-2026-11-25-6a02076`, Java 26.3). Закреплённый хеш `crates/sunrise-client/src/net.rs` не изменился, поэтому адаптеры и цели хуков править не потребовалось: все 69 инъекций находятся в новом дереве, а подготовленный клиент Sunrise компилируется с внедрённым модом.
- После обновления клиента до этой Dev-сборки установите новый `.smod` и пересоберите нативные моды: нативная сборка работает ровно с одной версией игры.
- Проверки Horizon и выпуск `.hmod` остаются приостановленными, пока репозитории horizon-rust недоступны.

## 0.45.1

- Fixed the game freezing right after joining play.playhorizon.dev on Sunrise. The automatic background `/claims` refresh sent its command while holding the claims-reply lock; Sunrise passes the mod's own unattended commands back through the mod's command hook, which took the same lock again and blocked the game thread forever. The refresh now decides under the lock, sends unlocked and records the result afterwards.
- The mod's own automatic `/claims` is no longer mistaken for a typed one when Sunrise echoes it through the command hook, so its list stays hidden as intended. A `/claims` the player types still cancels hiding.
- Added regression tests for the re-entrant send (fails with a timeout on the old code) and for telling the echo apart from a typed command.

## 0.45.0

- Added a local PNG/JPG map-art generator under Schematics: 1–4 map tiles, carpet/wool/concrete/custom palettes, selectable floor/support material, flat/staircase modes, height limits, fit/crop/stretch, transparency background and dithering. Predicts game map colours, lists materials and saves a grid-aligned Litematica preview.

- Added Java structure-block `.nbt` imports (plain or GZip), including block properties, sparse structures and deterministic selection of the first alternative palette. Files appear in Schematics and use the existing preview, materials, rotation and building workflow.
- Enabled `.nbt` files in encrypted friend sharing and its local cache, including uppercase `.NBT` names. Entity and block-entity payloads are counted and skipped.
- Added authored structure fixtures, a compressed demo and regression coverage for valid structures, malformed sizes/positions/palettes, file paths and sharing.

## 0.44.8

- Fixed the Sunrise trading workspace being cut off on the right and bottom: panel and detail scissors now follow the centred window in screen coordinates, including after GUI-size changes.
- Restored smooth zoom on Z with frame-timed entry, wheel changes and release. Wheel ownership follows the held key instead of a camera flag cleared every frame, so it works before camera extraction and between game ticks.
- Added regression coverage for trading-panel clipping at several viewport sizes and zoom timing at 30/60/144 FPS, wheel limits, release and blocked contexts.

## 0.44.7

- Updated the Sunrise package to DEV `bdad86d` (`dev-2026-11-25-bdad86d`) and refreshed its source hash.
- Adapted command dispatch and typed client-command registration after Sunrise removed its old command hook. Shared command observers still see server-bound commands; handled mod commands stay local.
- Replaced the removed local-chat helper with client-source chat delivery, capturing local notices once without server-message parsing.
- Migrated zoom to Sunrise's FOV modifier and player-turn events, preserving wheel steps and first-person spyglass priority. Replaced removed player/data-directory helpers and explicitly borrowed the shared HUD corner layout.
- Adapted inventory highlights, settings actions, chat drafts and GUI item seeds. Seed Map samples candidate chunks from resource definitions and uses the public generator to validate starts after upstream made placement helpers private.

## 0.44.6

- Marked Sunrise as supported in the client documentation and removed the experimental label from its CI workflow.
- Temporarily paused Horizon checks and both source-stage builds while the horizon-rust repositories are unavailable. Sunrise pin checks, SDK validation, runtime tests and relay tests remain enabled. Releases publish only the Sunrise `.smod` and its checksum during the outage.

## 0.44.5

- Fixed native compatibility checks for both clients. The Horizon visibility overlay uses the current renderer signature, and Sunrise staging uses Cargo's build-script output directory and inlines the generated host module.

## 0.44.4

- Maintenance: fixed the failing CI pin checks by moving the Horizon pin to the official Nightly `f1bb66f` (hashes of `game.rs` and `hud.rs` refreshed). The PR guard no longer checks pull requests authored by `arismoko`. The Sunrise Dev pin policy comes with its own pull request. The hooks are validated by the native compatibility workflow.

## 0.44.3

- chore(ci): bump the actions group with 5 updates (#76). Replace this line with a concrete entry.

## 0.44.2

- Maintenance: added the owner's AI-assistant instructions and guides (`AGENTS.md`, `CLAUDE.md`, `.ai-playbook/`), a pull request template, automatic pull request labels, `CODEOWNERS`, and Dependabot for GitHub Actions. The version workflow now commits as the repository owner. Updated the Horizon pin to the official Nightly `2b77287` (hashes of `game.rs` and `hud.rs` refreshed); the hooks are validated by the native compatibility workflow.

## 0.44.1

- Updated the Horizon `.hmod` to the official Nightly `8f83e5c`. This Nightly split `remote/mod.rs` into thin wrappers whose bodies live in submodules, so the Baritone chunk-unload hook (`bar-unload`, before `Streaming::take_remote_columns`) now targets `remote::level_state::forget_remote_columns_body`. The other hook targets are unchanged.

## 0.44.0

- New **Storage sorter** (Automation → Sorting, `/dsort`): a copper-golem-style job that empties input containers into the containers of a marked storage zone. An item goes to a container whose item frame shows it, else to an unframed container already holding it, else to the overflow container, else (optionally) to an empty unframed container; anything else stays in the input. "Sort now" runs once, "Watch" checks the inputs every 30 seconds, "Survey" opens unseen containers to learn their contents.
- Item frames within 24 blocks and the containers of the zone are indexed while the player is near the storage and kept per world (up to 2048 containers); double chests are one entry whichever half carries the frame. Only items taken from an input are carried off, full containers are skipped for the run, and the zone, inputs and overflow are drawn in the world.
- Native check: the Sorting mode button has the Lucide chest icon in compact panels (the first Horizon client compile stopped at a non-exhaustive match without it).
- Copper chests (every weathering stage, waxed or not) count as containers for the sorter, the farm's storage and mining trips.
## 0.43.2

- Updated Sunrise map uploads and drawing to use Nightly `9425651`'s live GUI texture atlas. Releases that change the Sunrise port wait for native validation at the release commit.

## 0.43.1

- Updated the Sunrise `.smod` to the official Nightly `9425651` (2026-11-20). The mod scans and draws the minimap through Sunrise's dynamic textures, and uses Sunrise's official auto-reconnect and client identity. Updated the chat, terrain and block-write hooks for this port.

## 0.43.0

- World Map and Seed Map display terrain on Horizon. Their 768×768 and 256×256 images use separate regions of the game's mod-image atlas slot. Rebuilding the renderer or reloading resources refreshes both images.

## 0.42.4

- Updated the Horizon `.hmod` to the official Nightly `0a875da` (2026-11-20). Horizon Launcher excluded 0.42.2 from this Nightly because the mod was built for `dd67b76`.
- Removed four launcher-only shims because this Nightly's generated patch crate now defines those modules. Keeping both definitions broke native compilation.

## 0.42.2

- CI: the Horizon native check restored a build cache made for the previous Nightly pin and failed in `horizon-client-lib`'s build script (`discovering ingredient tests: No such file or directory`), so 0.42.1 was not published. The cache key now carries `hashFiles('compatibility.json')` and no longer falls back to another pin's cache. No mod changes.

## 0.42.1

- **Horizon: the `.hmod` now builds in Horizon Launcher.** 0.42.0 was published with a `.hmod` that stopped at `E0603` in the launcher's native build: the launcher copies a hooked function with its module's imports into its own crate, and the game's `pub(crate)` re-exports (`TryIntoApi`, `TryIntoEngine`, `CartKind`, `ExecutionRole`, `EntityCullDecision`, `cull_box`) are out of reach there. Four launcher-only shim modules (`platforms/horizon/overlay/shims`) shadow the game's `api_values`, `minecarts`, `execution_role` and `entity_culling` with the same items, the types taken from the crates that define them. They are skipped in the source stage, where the real modules exist.
- The relay's key-exchange crates (`curve25519-dalek`, `chacha20poly1305`, `hkdf`, `sha2`) are not linked into the prebuilt game's patched crate, so the Horizon mod crate carries them and the game-side relay module reaches them through it. `platforms/horizon/smod/Cargo.lock` is the game's own lock pruned to this crate, because the launcher refuses a lock that changes the game's dependency graph (`curve25519-dalek` takes the game's feature set).
- **Correction to 0.42.0:** its notes said the package was checked by a native build. That was `cargo-horizon-mod build`, which only packs the file. The check that matters is the launcher's own compile: `horizon-launcher native-build --version <installed Nightly> --server-output <new folder> target/horizon/smod/draimhorizon` (no instance is read or changed) now reports `66 functions patched by 76 mixins` with no errors. It has still not been run in a game client.
- The Horizon pin moves to the newer official Nightly `dd67b76` (published while this fix was in progress; 83 files differ). On it the SDK function index and the source stage pass; the launcher compile above was run on `6d765e0`, the newest Nightly installed in the launcher used for testing.
- Generator: platform modules marked `launcher_only` are left out of the source stage.

## 0.42.0

- **Horizon: the mod follows the official Nightly `6d765e0` again, and ships as a `.hmod`.** The Nightly moved its game code into areas, replaced the hand-written native hooks with typed events and builds native mods from a flat project against a prebuilt game (it publishes the Mod SDK `sdk-6d765e0…` with each Nightly). The old stage-and-`.hnmod` route could not follow, and every Horizon check on `main` failed on the stale `9f42064` pin. The `.hnmod` is no longer produced; current launchers refuse it.
- Horizon now uses the route Sunrise already had. `tools/sunrise.py` selects its product with `DRAIM_TARGET=horizon|sunrise`; `platforms/horizon` holds the retargeted hooks, overlays and mod crate entry, derived from the shared bundle. `python tools/package_flat.py horizon` writes `draimhorizons-<version>.hmod`, `DRAIM_TARGET=horizon python tools/sunrise.py smod-check --fetch` checks every hook against the SDK's function index, and `... stage --check` compiles the modified `horizon-client`. CI (`horizon-compatibility.yml`, `release.yml`) runs those and attaches the `.hmod` and `.smod` to a release. `tools/stage.py` and `tools/package.py` are removed.
- horizon-mixins moves to `e59da90` with the launcher's `narrow-reference-rule` patch (`tools/mixins/`), the pin this Nightly's SDK records.
- Checked locally on the exact Nightly: the package passes the launcher's own reader (`cargo-horizon-mod check`) and a native `cargo-horizon-mod build` against the SDK, and the modified client compiles. It has not been run in game.
- **Not ported yet on Horizon:** the third-person patting arm (`pat-arm`; Horizon's `BodyPose` hook is the route) and the two map images of the World map and Seed Map (the HUD atlas has no mod slot any more and runtime sprites stop at 256 px). See `platforms/horizon/README.md`.
- **Sunrise: key bindings set to a mouse button now work.** Horizon's `native_key` receives mouse buttons as `key.mouse.*`; Sunrise's `native_input_key` is keyboard-only. `platforms/sunrise/platform.toml` already declared the two mouse hooks `menu-mouse` and `bar-click-mouse` on `native_mouse_button_post`, but `tools/sunrise.py generate` only emitted rows present in the shared manifest and silently ignored them, so no released `.smod` carried them (a binding like `key.draimhorizon.pat:key.mouse.4` did nothing). Platform-only injection rules are now emitted as complete rows (`kind` defaults to `HEAD`); one that is not `drop` and lacks `target` or `helper` stops the build.
- Mouse buttons are only forwarded while playing, so a menu or screen click never fires a mod key. The GLFW index to name map now also covers buttons 6-8 (`key.mouse.6`-`key.mouse.8`), matching Sunrise's `keybinds::mouse_name`.
- Tests: `PlatformOnlyInjectionTests` covers the emitted rows, the loud failure and the generated project's `menu-mouse`/`bar-click-mouse` rows.
- **Sunrise: nickname completion no longer fails on every second letter.** `/tpa m` listed names, `/tpa ma` nothing, `/tpa mar` names again. The list was queued by the game for the text of one keystroke and taken by the chat screen's `update_command_info` hook on the next edit, where the stale queue made the hook skip the vanilla update without applying anything. The game now only publishes the online names and its filter (`suggest::publish_nicknames`), and the hook builds the list from the text the screen holds at that moment (`suggest::nicknames`). Input that lists no names, or has no match, takes the vanilla update and the server's suggestions; Tab uses the native pending list immediately. Horizon's shared behaviour is unchanged.
- **Sunrise: `/r hello` is no longer red.** Client commands were registered as bare literals, so the chat tree rejected every argument (`Incorrect argument for command at position 2`). Each command now has a usage (`r [message:text]`, `reply [message:text]`, `party|friend|wp|waypoint|dfarm [args:text]`, `claimborders [action:word]`, bare `horizonmenu`) matching what its handler accepts; the line still reaches the mod's command hook as typed and never goes to the server.
- Tests: `ClientCommandUsageTests`, `SunriseSuggestTests` and the mod crate's `suggest` unit tests (run through `rustc --test`).
- Not verified in game: pressing a mouse-bound key, typing `/tpa m`, `ma`, `mar` and Tab, and `/r hello` in a running Sunrise client.
- Friends → Important has a colour picker: the colour chip beside the Colour field opens a dialog with a saturation/value square, a hue bar, a live `#RRGGBB` readout, a preview of the chosen colour and the eight presets, plus Done and Cancel [Esc]. Dragging the square or the bar previews the colour live; Done keeps it and stores it for a saved player, while Cancel or Esc restores the colour the dialog opened with. The eight quick swatches stay on the page next to the paging arrows, and the hex field still takes a typed value. A name without a rule keeps the picked colour until Save. No saved rule, pin, colour value or chat behaviour changes: the picker writes the same `priority` settings the hex field does.

## 0.41.6

- Fixed Sunrise Launcher `E_INTERNAL_MISSING` for `sunrise_client_lib::net::ingress::Producer`. Removed five `shape_only` layout records from the SMP adapter's declared-internals table; only the exposed `Session` declaration is emitted into the main `.smod`. The native helpers and brand policy are unchanged.
- SDK preflight and packaged `smod-check` now reject shape-only, cfg-gated, ambiguous and changed declarations using the launcher's resolution rules, rather than accepting a matching catalog hash alone. Added regression coverage and an optional checker using the actual Sunrise resolver. No client, SDK or player-cache edits are required.

## 0.41.5

- **Sunrise: a test login on playhorizon.dev now explains itself.** Each official-SMP join writes `DraimHorizon: Horizon SMP brand <outcome>` to `latest.log` (`Queued`, `TimedOut`, `Unavailable` or `AlreadyAttempted`; other servers write nothing). The line goes through the game's own `log`, as the already replaced `connect_server_with_options` does; `smp-compat/check_helpers.py` now type-checks the helpers with that crate and passes on the SDK of Sunrise Nightly `2d81263`.
- `platforms/sunrise/smp-compat/README.md` documents what Horizon's server checks after the brand, from its public code at Nightly `9f42064`: the brand gate (handled), a shared mod list and a content registry hash (both only on servers that run such mods, and never faked), and the `horizon:*` announcements Sunrise ignores safely. A table maps each log outcome and server message to its cause and next step.
- Version follows the 0.41 line of this pull request.

## 0.41.4

- **Sunrise: the Horizon SMP brand adapter is now part of the main `.smod`.** No companion mod is needed. `tools/sunrise.py smod` copies the two mixins of `platforms/sunrise/smp-compat` (`register-smp-session` on `sunrise_client_lib::net::Session::poll`, `announce-horizon-brand` on `sunrise_client_lib::net::receive_brand`) into the package under `src/mixins/smp/`, their shared rendezvous and address policy into the mod crate as `mod_draimhorizon::smp_brand`, and the six `internals` fingerprints they read into `sunrise-mod.toml`. When playhorizon.dev announces `horizon`, the client queues a second `minecraft:brand = horizon` before the known-pack reply; every other server keeps Sunrise's own brand.
- The adapter's pin moved from `234db8d` to the current Sunrise Nightly `2d81263`. The SDK of that build still indexes both targets as replaceable and the six internal fingerprints are unchanged; `smp-compat/verify_sdk.py` and `check_helpers.py` pass on it, and the helpers also type-check in their packaged form (calling `mod_draimhorizon::smp_brand`) against the SDK's engine and API metadata with Rust 1.99.1. `smod` now refuses to build if the adapter's pin and `compatibility.json` differ, so a Sunrise pin update has to recheck the fingerprints.
- The standalone packaging of the adapter is removed (`smp-compat/stage_project.py`); `smp-compat` keeps its source, declaration, checkers and tests. New tests cover the folded mixins, the `internals` table and the pin rule; with the SDK present, the packed `.smod` is checked to carry both mixins with fingerprints equal to the SDK catalog.
- Not verified: a launcher build of this package and a live login on playhorizon.dev. Horizon-specific channels after the brand (`horizon:block_registry`, `horizon:mod_list`, see `smp-compat/protocol-audit.md`) are not bridged yet.

## 0.41.3

- **The client now always announces itself as `horizon` to playhorizon.dev.** The official SMP does not authenticate client software: it reads one string, the serverbound `minecraft:brand` custom payload of the configuration phase, and disconnects anyone whose value is not exactly `horizon`. Stock Horizon sends `vanilla` first and re-announces `horizon` only after the server says it is Horizon, which works on the SMP but leaves the first brand in the server log and depends on that exchange happening. With this change the *first* brand is already `horizon` on the official domain, and every other destination keeps the client's own bytes, so a Paper or vanilla server still sees an unmodified client and nothing changes for it. The decision is taken on the network thread from the address the player typed (`horizon_client::net::run` head hook), because an SRV record resolves the connect host and port (`play.playhorizon.dev` → `:24454`) and a friend tunnel hides the destination; `brand()` itself has no host context, so it reads the per-connection decision recorded there. The engine's own server-brand-driven upgrade is untouched and becomes a no-op on the SMP.
- This is a policy filter, not authentication: the brand is a client-asserted string with no attestation behind it, so the real identity remains the Microsoft account (online-mode). Nothing here is hidden from the server, and nothing changes on any other server, on singleplayer or over LAN.
- The rule lives in `mixins/draimhorizon/brand_policy.rs`, which the network thread compiles into `horizon_client::net` (the reusable client library cannot call the gameplay crate's `claim_borders::is_horizon_smp`, so the same matcher is stated where it can be used; both are covered by tests with the same accept and reject sets, including `evilplayhorizon.dev`, `playhorizon.dev.evil.com` and `playhorizon.devx`). Tests in the pure crate cover the encoding (`\x07horizon`, a protocol String), the vanilla pass-through and the per-connection reset. No UI, setting or RU/EN label: the behavior is invisible.
- Sunrise keeps its engine's brand exchange; the two hooks and the policy module are dropped by `platforms/sunrise/platform.toml` with the reason recorded there, and the separate `platforms/sunrise/smp-compat` mod already coordinates the brand for Sunrise.

## 0.41.2

- **The published release now carries the build that was tested.** The `v0.41.1` pre-release was published at 22:13Z from an earlier commit (`325334c`), before the Sunrise `.smod` work landed; re-running the release workflow on `57e25c4` found the tag already present and only refreshed its title and notes, so `draimhorizons-0.41.1.smod` on that release is the previous flat bundle, not the one `tools/sunrise.py smod` produces from this tree. 0.41.2 re-packs the same sources under a new tag: `draimhorizons-0.41.2.smod`, `draimhorizons-0.41.2.hnmod` and `draimhorizons-relay-0.41.2.tar.gz`, each with a `.sha256` beside it, rebuilt by the release workflow from this commit. `v0.41.1` is left in place and is superseded.
- No runtime behavior changed relative to 0.41.1's sources. The `.hmod` is still not attached: Horizon Launcher 0.2.70+ needs a published Horizon mod SDK, which Nightly `9f42064` does not have yet (`tools/package_flat.py horizon` still writes it locally). Note that `v0.41.1` does carry a `.hmod`, because its assets predate that change.
- Verification for this release: the Horizon client check against Nightly `9f42064`, `python tools/sunrise.py smod-check --fetch` against Sunrise Nightly `2d81263`, and the release workflow's format, lint, test and relay jobs, all on the published commit. The attached checksums were re-downloaded and verified after publication.

## 0.41.1

- **Sunrise: installable and working.** The release now carries `draimhorizons-0.41.1.smod`, built from the shared sources by `tools/sunrise.py smod` and packed by `tools/package_flat.py sunrise`. It was built by Sunrise Launcher 1.0.1 against Sunrise Nightly `2d81263` and checked in game: HUD and minimap, J menu, world and seed map images (also after a resource reload), waypoints, chat badges and translation, ores, inventory tools, schematics, Baritone commands, the Options → Mods entry with key bindings, and command completion. Install it with **Mods → Add from GitHub** and the release link.
- Sunrise adaptations: the relay client is compiled as game-side code (the launcher refuses its TLS and crypto crates as mod dependencies; root certificates come from the mod crate); `impl Game` blocks become extension traits; map images use Sunrise's dynamic textures; HUD text gets an alpha channel; Sunrise hooks that only run while a mod listens get no-op listeners; navigation input, mouse buttons, tooltips, ticks and key handling are mapped to Sunrise's hook points. Differences from Horizon: a separate data folder, English key labels and settings text, and a settings switch instead of a button.
- Sunrise pin moved to Nightly `2d81263`. New `python tools/sunrise.py smod-check [--fetch]` validates the `.smod` against that Nightly's SDK (package check, replaceable targets, module destinations); `sunrise-compatibility.yml` runs it. The source-level `stage --check` passes again.
- **Horizon:** use the `.hnmod` with a launcher that still builds it (0.2.69 or older). Horizon Launcher 0.2.70+ refuses `.hnmod` and builds native mods only from a published Horizon mod SDK, which the official Nightly `9f42064` does not have yet, so the `.hmod` is not attached to the release. `tools/package_flat.py horizon` still writes it for when an SDK appears.
- `v0.41.0` was published as a pre-release with only the `.hnmod`; it is superseded by 0.41.1.

## 0.41.0

- Release title is now "DraimHorizon <version> - Horizon & Sunrise". Re-running the release workflow on a branch with `prerelease=true` refreshes the title and notes of an existing pre-release and leaves its artifacts alone.
- Both client pins are now checked against the published Nightlies. `python tools/compatibility.py` reports the Horizon and the Sunrise pin together (Horizon stale: error; Sunrise stale: warning, or an error with `--strict-sunrise`). New scheduled workflow `nightly-pins.yml` runs the strict check daily and explains a stale pin in the job summary; `sunrise-compatibility.yml` has a strict `pins` job. README gains a **Clients** table with the status and pin of each client. Added unit tests for the pin check.
- Sunrise port, source level. `tools/sunrise.py stage` exports the pinned Sunrise Nightly, pastes the build-script and local includes the mixin tool cannot read, applies the generated bundle with Sunrise's own horizon-mixins build (`e59da90` plus its patch) and `--check` compiles the modified `sunrise-client`; it now exits 0 (576 compile errors at the first run). 75 of the 79 hooks apply: moved targets are resolved automatically, `native_hud`, `native_key`, `native_tick`, `native_frame`, movement input, interaction, tooltip colours and hand pose are rebound to their Sunrise counterparts (`draw_extras` before `native_render_gui_post`, `native_input_key`, `native_client_tick_pre`, ...), `chat_line` is Sunrise's `add_chat_line`, and a platform shim maps the `Game::native_*` helpers to Sunrise's. Still dropped: command-name completion, the Options → Mods list entry and its two settings buttons. Not verified: a real Sunrise launcher/SDK build or a live server. New `platforms/sunrise/platform.toml`, `platforms/sunrise/overlay/`, `.github/workflows/sunrise-compatibility.yml` (separate from the Horizon release gate) and `tools/tests/test_sunrise.py`.
- Added an experimental, separate Sunrise SMP adapter under `platforms/sunrise/smp-compat`. Two existing current-SDK replacements (`Session::poll` and `receive_brand`) coordinate a second `horizon` brand before the known-pack acknowledgement, only for the official SMP domain. No Sunrise/Horizon source or SDK changes are required by this route. SDK contracts and both native helpers type-check against the published SDK; synchronization and wire tests pass. A complete launcher build and live SMP login are still unverified. The earlier proposed upstream hook patch is removed.
- Version checks now also synchronize the Sunrise compatibility project's package and manifest. Pinned the hash of the Sunrise network source used by the adapter.
- Sunrise groundwork (experimental, work in progress). `compatibility.json` now also pins the official Sunrise Nightly (`sunrise-org/sunrise`, tag `nightly`) and the horizon-mixins tool Sunrise itself uses, and `python tools/compatibility.py` reports a stale Sunrise pin (a warning by default, an error with `--strict-sunrise`; `--update-sunrise --sunrise PATH` refreshes it). New `tools/sunrise.py` derives a Sunrise mixin bundle from the shared Horizon sources instead of forking them: `resolve` lists where each of the 79 hook targets lives in Sunrise, `generate` writes the translated manifest and sources from `platforms/sunrise/platform.toml` and its overlay. Nothing about the Horizon build, the `.hnmod` bundle or runtime behavior changes in this version, and no claim is made yet that the mod runs on Sunrise.

## 0.40.9

- Server commands are now sent only on Horizon SMP (`play.playhorizon.dev` and its subdomains). In single player and on other servers the mod no longer runs /claims, /bal, /worth or /market by itself, and its manual refresh buttons and `/claimborders refresh` say they work only on Horizon SMP.

## 0.40.8

- Added the official Lucide `file-box` icon to the Schematics menu destination in English and Russian.

## 0.40.7

- Merge compatibility: integrated published 0.40.6 without replacing its expanded Ores highlights, per-kind caps, persistent in-flight marks or chest/portal tile icons. QOL controls and all command-reply review fixes remain intact. Published 0.40.6, 0.40.5 and earlier changelog entries are preserved below.

- P2 review fix: overlapping indistinguishable economy requests (repeated manual `/worth`, `/bal` or `/balance`, or a manual request behind an identical automatic one) now retain manual protection through the existing ten-second bound. Quote, item-limit and Moves lines of ONE worth response no longer consume multiple waiters or an automatic look-alike allowance. Matching observed replies still grant the existing trailing three-second grace; unrelated output does not. The four-entry/overflow bound and automatic two-message/four-second window are unchanged. Without request IDs, identical late replies outside these bounds can still be misattributed.
- P2 review fix: economy attribution binds to the current remote server/profile before scope loading and at command/chat hooks. First scope initialization preserves only manual protection, including a command typed before the first frame and chat delivered before loading; automatic scheduling cannot rearm over it. Real server/account changes, disconnect and mod-off discard old automatic attribution, recognition, queues and books; disabling Economy clears its attribution. Same-scope frames preserve pending waits. Parser/cache updates and scanner command handling are unchanged.
- Regression coverage: real-parser quote + item-limit + Moves for repeated manual worth and automatic-in-flight + manual worth, delayed manual visibility and no rearm inside the bound; native command → first scope adoption → due automatic scheduler → parser/delivery for bal/balance/worth, same-scope frames, identity changes, disconnect/mod-off and Economy disabled. No new live-server acceptance is claimed.
- Auto Tools has an optional **Trigger only when holding tool** toggle (QOL → Gear, directly under Auto Tools; Russian: «Только с инструментом в руке»), saved as `auto_tools_only_holding_tool` and off by default, so existing behavior is unchanged. When on, hotbar switching runs only while the selected main-hand stack is a nonempty pickaxe, axe or shovel; swords, food, hoes, shears, an empty hand and off-hand tools do not trigger it. The held stack is re-evaluated each tick. Only the item category is tested, not block suitability or wear; mining/farming/construction tool selection is unchanged.
- Auto Tools now searches the hotbar only by default, and a new independent **Allow from inventory** toggle (QOL → Gear, next to the held-tool toggle; Russian: «Разрешить из инвентаря»; saved as `auto_tools_from_inventory`, off by default) lets it use main-inventory tools. This fixes a ranking bug: a fresher inventory tool used to outrank a usable worn hotbar tool and was then rejected, leaving no switch at all; the search domain is now cut before ranking, so a tool outside it never suppresses a usable hotbar one. With the toggle on, an inventory tool is brought in through the existing rate-limited, locally predicted inventory-to-hotbar swap (one swap per 250 ms, never a selected index outside the hotbar), then selected normally. The held-tool condition still blocks all automatic selection and inventory moves for a non-tool in hand. Manual Auto Tools only: automated mining, construction, farming and their tool selection are unchanged, and durability protection still applies.
- Tests: pure rule tests (all materials and categories, rejected items, zero-count stack, unsuited or worn held tool, setting default) and an English/Russian menu test (row position, bounds across menu sizes, toggle action).
- Auto Eat has an optional **Eat to heal** toggle (QOL → Survival, directly under Auto Eat; Russian: «Есть для лечения»), saved as `auto_eat_to_heal` and off by default. With Auto Eat and the toggle on and the living player below their actual maximum health (the `minecraft:max_health` attribute, not a fixed 20), a selected safe food may be eaten even when it overfills the missing hunger. A food that fits in full is still chosen first; otherwise the smallest positive-nutrition allowed food is used (lowest slot on ties). It never eats at a full hunger bar, and invalid, non-finite or zero health, full health or the toggle off give the old no-waste behavior. It only permits wasting hunger while injured: it is not a custom HP target, does not heal instantly or directly, and healing still depends on the server's natural regeneration. Pending meals re-check health and the toggle every tick and stop if overfilling no longer applies. The allowlist, risky-food exclusion, stack food overrides/removals, attack/use interruption, slot restoration and farm supply rules are unchanged.
- Tests: pure rules (setting default, injury with custom max/zero/NaN/dead, eligibility, ranking and ties, risky foods), native stack-component healing and pending-meal tests, and an English/Russian menu test.
- **Helpers is now its own tab, named QOL in English** (Russian name unchanged: «Помощники»), in the J menu between Trading and Experiments, instead of a section of Experiments. It had grown too long for one list, so it is split by what you want to do: **Survival** (Auto Eat with Allowed foods and Eat to heal, Auto Totem, Protect glow berry vines, Show invisible entities), **Gear** (Auto Fill, Auto Tools with Trigger only when holding tool and Allow from inventory, Shulker preview) and **Controls** (Auto Resume, Human Look, Auto Click with its Button and Rate, Auto reconnect). Russian: Выживание, Снаряжение, Управление. A switch and the choices that depend on it stay together on one page, with the dependent choices indented under it; while the switch above is off they are dimmed and say what they need («нужна Авто-еда», «нужны Авто-инстр.», "needs Auto Eat", "needs Auto Tools") but can still be set. Experiments keeps its own sections: Ores and **Automation (Farm and Drain, unchanged from upstream)**. The Baritone and Schematics tabs are also unchanged. QOL's third group is called Controls on purpose and is not the Experiments → Automation section; Farm, Drain and Baritone tasks are not in QOL.
- Navigation: the left rail now holds nine destinations above Settings (Helpers/QOL joins Baritone and Schematics from the new base), so it needs a 302-high panel to keep every target at least 18 high; shorter panels use the compact Section button, whose two-column list shrinks its rows to fit the panel instead of running past it. Keyboard: Tab / Shift+Tab walk the QOL categories (Tab no longer focuses a hidden text field there), Page Up / Page Down page the rows or the food tiles, Escape leaves the food picker before it closes the menu, and the mouse wheel pages rows. Leaving the tab or switching category closes the food picker; the allowed-food selection and every helper setting, key and default are unchanged. No automation algorithm changed.
- Experiments warning: Helpers used to be reachable only after accepting the Experiments warning. Switching a helper **on** while the warning is not yet accepted still shows it (and returns to Helpers after Confirm); switching off, choosing foods, button and rate, or browsing never asks, and accepting once covers every tab.
- Tests: every QOL control is reached through real category and page actions at five menu sizes in both languages, no overlap or off-screen controls; the QOL helpers are not listed under Experiments and no Farm, Drain, Baritone or Schematics control is in QOL (those stay where they were); English/Russian control parity; switch-with-choices grouping and idle choices; food-picker round trip and selection kept across category and tab switches; keyboard paths; rail targets; consent gate. The held-tool, Eat to heal and Allow from inventory policy assertions are unchanged (their setup now enables the parent switch and the experiments consent).
- QOL also takes over four switches from Settings → General, as requested: **Protect glow berry vines**, **Show invisible entities**, **Shulker preview** and **Auto reconnect** (the last in QOL → Controls). Their keys, defaults, actions and runtime behavior are unchanged, and the old Settings entries are gone. Every boolean in QOL, including the choices under Auto Eat and Auto Tools, is now a switch with an on/off word instead of relying on the selection colour alone.
- Show invisible entities keeps its safeguards in its new place: turning it on before the experimental warning is accepted shows the warning and returns to QOL; the label itself says "ban risk" (Russian: «риск бана») even where hints are hidden; a saved "on" without consent is shown as inactive and the renderer still requires the mod on, consent accepted and the saved setting true. The other three moved switches never needed consent and still do not.
- Review fixes. **Auto Eat consent:** Auto Eat is on by default, and its picker used to sit behind the Experiments warning; with the picker now in QOL a fresh profile could pick foods and start eating without ever accepting it. Eating, pending meals and the farm's food restocking now require the saved switch (still on by default) **and** the accepted experimental warning. Choosing foods ahead of time and switching Auto Eat off still work without it, and switching it on still asks; while the warning is unaccepted the switch's hint says it won't eat yet (Russian: «Не ест без согласия на эксперименты…»). The saved `auto_eat` value and its default are unchanged.
- Review fixes. **Page Up / Page Down in QOL:** Horizon names these keys `key.keyboard.page.up` / `page.down`; the menu matched `page_up` / `page_down`, so the keys were swallowed and paged nothing. They now page the QOL rows and the food picker. The same spelling slip is fixed for keypad Enter in the translation editor (`key.keyboard.keypad.enter`, not `kp.enter`).
- Review fixes. **Eat to heal at fractional maxima:** injury is now decided as Horizon does (`f32` health against the `f32`-narrowed maximum attribute). A full bar at a custom maximum such as 20.3 (stored as 20.299999) no longer counts as injured, so it no longer allows oversized meals at full health; any real shortfall still does, with no tolerance added. Dead, non-finite and non-positive values are still never injured.
- Tests: the default-on, no-consent profile through the same raw settings the adapter reads; a menu check of that snapshot (hint, foods selectable ahead, off allowed, on prompts); page keys through the production key dispatch using Horizon's emitted names, and a native test that those names equal `keybinds::key_name`; injury at maxima that round down and up, one float step below the maximum, integer and custom maxima, and invalid inputs.
- **Hide routine command replies now hides only replies to the mod's own automatic checks.** The mod's background `/worth` and `/bal` queries used to open a 10-second window in which any matching line was hidden, so a `/worth` or `/bal` you typed yourself could be hidden too, and an identical line could be hidden again and again. Now, when an automatic routine command was actually sent (not when the send was refused or turned into a confirmation), the next **two** incoming chat messages are watched: a message is hidden only if it is that command's own recognized output (its item's quote, limits or "doesn't trade" line, or the balance); every message, hidden or not, spends the budget, then the window closes, with a 4-second expiry as a stale-state guard. Any `worth`, `bal` or `balance` you type cancels the window at once and holds routine sends for 3 seconds, so its reply is not treated as automatic; this is best-effort, not a guarantee: the server tags no reply with a request id, so a reply already in flight or arriving within the short window can still be misattributed, and a manual command typed before the window closes may leave an automatic line visible or, rarely, the wrong line hidden. Only one routine query is outstanding at a time. Each delivery is decided once at the chat-capture hook, so the same text arriving separately is judged on its own, and the old 3-second identical-text bridge is no longer used for these replies. Lines other features silence (claims, auto trust) are untouched, and the cache still updates from hidden and visible replies. Setting key, default and command syntax are unchanged.
- Caveat: two messages is the owner's working assumption, not a verified server guarantee. A `/worth` answer can run to three or four lines (quote, selling limit, "you may sell", market moves), and any line after the second is shown. This was not live-tested (no isolated test client/account was available); anything unrecognized or beyond the window stays visible.
- Tests: the window rules (budget, unrelated messages, item mismatch, Sold/Bought, errors, expiry, quiet off, manual cancel and hold, no overwrite), and a native test of the real `server` → `deliver` seam (hidden once with the cache updated, manual visible, per-delivery decisions, other silence producers kept, no scope or no quiet hides nothing).
- **Typed `/claims` is no longer hidden.** The chat hook silenced every successfully parsed claims list unconditionally (through the old 3-second identical-text bridge), so with "Hide routine command replies" on, a `/claims` you typed showed no `Your chunks (N of M): …` line at all. Now a claims list is only remembered for its own delivery, and it is hidden only when the mod's own background refresh (the one made when you join a server) was actually sent and the list is one of the next two incoming messages (same two-message window and 4-second expiry as the economy replies, kept in its own state so it works with the Economy module off). A typed `/claims` cancels that window before it is sent and also holds the background refresh back for a few seconds (the refresh stays owed and goes out afterwards, once), even if the command was typed before the mod's first frame of the connection. The window and any pending recognition are dropped when the connection ends, the mod is switched off or the server/account changes, whether or not claims are cached. Refreshes you ask for (the menu button, `/party sync`, `/claimborders refresh`) are not background ones and their list is shown. Claim state and the map update from every list, hidden or shown; a malformed, partial or unrecognized line is never hidden. (The `/claim info` and auto-trust hiding that this sentence once left alone are corrected in the next entries.) As with the economy replies, the window is best-effort and the two-message budget is not a verified server guarantee; it was not live-tested.
- Tests: the real parser and window state through the same two calls the hooks make (typed list visible, automatic list hidden with the map updated, zero claims, formatted text, malformed and partial lists, unrelated messages and repeats, manual cancel and no rearm, quiet off, reset), plus a wiring test that the hooks use origin rather than the blanket silencer.
- Saved menu view: the QOL tab is stored as `tab=helpers` with a new optional `hc=` category key; a view saved by the published version as `tab=experimental;exp=helpers` opens the QOL tab, and every other published view value (including `exp=automation`, Farm and Drain pages, Baritone and Schematics) restores as before.
- Initially integrated onto the published 0.40.4 base (Baritone navigation port, Schematics tab, Litematica material list and writer, global chat switch, minimised-window support), then updated to the published 0.40.6 base as unreleased version 0.40.7. The rail, tab list, view state, client view model and actions keep both upstream work and the changes above.
- Test namespace compatibility: the four test-only imports in the Baritone A* open-set and Elytra flight tests now name their sibling modules relative to the file (`super::super::baritone_*`), so they resolve both in the pure crate and in the injected client's `game` namespace and the native test build compiles. No runtime code changed.
- **Which replies the mod hides, audited and corrected.** Every command-specific hiding path was traced from the chat hook to the capture hook. Four families were hiding replies, and the owner decided each one: **`/claim info`** is never run automatically (it only reads the chunk you stand on when *you* type it), so its reply is now **shown by default**, still recorded for the map, the ownership book and sharing exactly as before; a new separate switch **Hide /claim info replies** (Russian: «Скрывать ответ /claim info») in **Map and claims → Storage**, off by default and independent of "Hide routine command replies", hides it for those who want that, and takes effect at once without reconnecting. **`/trust <player>`**, **`/claims`** and **`/worth` / `/bal` / `/balance`** hide only the replies to the mod's own automatic sends; the ones you type are always sent as written and their replies are shown. Nothing else is hidden (`/claim`, `/unclaim`, `/untrust`, `/buy`, `/sell`, errors, Sold/Bought lines and other chat are never touched), and the global chat toggle and chat tabs are unrelated and unchanged.
- How it works now: the old shared list of "recently hidden" lines is gone. Each family consumes recognition for one delivery; automatic hiding uses the bounded two-incoming-message window after a send that really went out. A typed `/trust`, `/untrust`, `/claims`, `/worth`, `/bal` or `/balance` cancels the matching window and holds that family's automatic sends while its answer is awaited, with a ten-second limit. Automatic trust grants, pending expiry, consent and friend pinning are unchanged. Economy waits match the typed item's own output and canonicalize `balance` as `bal`; unrelated balance, quote or buy/sell output never releases them. Overlapping indistinguishable economy requests wait through their bound rather than counting look-alike lines (which can be parts of one response); claims/trust retain their separate bounded response counts. The three-second trailing grace starts at an observed matching reply, and overflow holds to its deadline. This is best effort, not a guarantee: replies have no request IDs, and an identical late manual line beyond the wait/grace can still be attributed to a new automatic query and hidden. The two-message budget remains an assumption, not a verified server rule. No fresh live-server acceptance is claimed.
- Tests: `/claim info` visible by default and recorded, switch on and off, malformed, unrequested and reset-scope replies never hidden, identical line decided per delivery; automatic `/trust` acknowledgement hidden once with the grant recorded, typed `/trust` and `/untrust` visible, errors and other players' lines visible, resets; the typed-command wait and its bound; wiring checks that the capture hook uses the per-delivery decisions and the old bridge is gone; the switch's placement and states in both languages and at small sizes.

## 0.40.6

- Ores experiment: the highlight now reads every loaded chunk within its 128-block range (it read only the 3x3 chunks around the player), and moving to another chunk keeps the old marks until the new scan arrives instead of clearing them, so portals ahead appear and stay while flying. Chests, Ender chests and portals are capped at 64 marks each so a base full of chests cannot hide a portal.
- Ores experiment tiles for the new kinds show their own icons (chest, Ender chest, End portal frame, obsidian for the Nether portal) instead of the stone, cobblestone, dirt and sand icons of the mining list; the highlighted blocks are still the portals themselves.

## 0.40.5

- Experiments → Ores can now also highlight **Chests** (chest and trapped chest in one button), **Ender chest**, **End portal** (portal and portal frame) and **Nether portal**, through walls with the same cages as ores, off until enabled and range-limited like them. They are highlight-only: the miner's targets, its saved selection and its ore hints are unchanged (`experimental::MINABLE`). Seed prediction does not predict them. Test: the new kinds classify their blocks only when enabled.

## 0.40.4

- Baritone navigation, step 1: the pure core of Baritone 1.21.4 (goals, movement costs, the A* search, all movements including parkour and pillar, the movement executor, path executor and pathing behavior) is added under `mixins/draimhorizon/baritone/`, taken with its authorship from luhnox's Horizon port (LGPL-3.0, see `NOTICE.md` there; the rest of DraimHorizon stays MIT). The upstream desktop-notification call is not ported.
- Baritone navigation, step 2: the rest of the port (game bridge, commands, processes, hooks) is merged into the mod manifest and builds against the current official Nightly `9f42064`; the only incompatibility found was that the sort hooks moved to `game::extras::sorting`. The Baritone tab has a switch (off by default, needs the experiments consent) and buttons, so nothing has to be typed with `#`: Pause, Resume and Cancel; X/Y/Z fields with Go; a block field with Mine; Farm, Explore, Follow (players) and Come. A button builds the same command line the `#` command would (`Menu::baritone_line`) and runs it through the port; a destination or block that is missing or malformed starts nothing, and with the switch off a button answers that Baritone must be turned on first. The `#` commands still work when the switch is on. The upstream Options > Mods page is not hooked. The package bundle now carries the LGPL texts (`tools/package.py` allows `baritone/LICENSE`, `COPYING`, `LICENSE-Part-2.jpg`, `NOTICE.md`). The old navigation, mining and farm are untouched; the farm and mining do not use the new planner yet.
- Baritone tab: a tab of its own, Baritone, now sits under Experiments in the J menu (rail and compact top row) and asks for the same experiments consent. It describes the port and its status; the controls arrive with the game integration. The Baritone section inside Experiments is renamed Automation (Автоматизация). Test: the tab's position, labels in both languages at compact and wide sizes, and the consent prompt.
- Baritone tab, step 3: the tab has three sections. **Tasks** (switch, pause/resume/cancel, go, mine, farm, explore, follow, come); **Build** (schematic picker over the schematics folder with Build at X/Y/Z or at the player, and Tunnel with height/width/depth or straight ahead; the file is copied into the port's own folder because it reads one word, so names with spaces are refused); **Settings** (place, break, parkour, diagonal descend, water bucket landing, sprint, draw the path, max fall, saved by the port, plus the engine switch). A status line at the foot shows the process in control and the time left, read from the port twice a second. Bad input (a half-typed origin, tunnel sizes outside the port's limits) starts nothing.
- Engine switch (Settings, off by default): the farm's walking between crops, storages and tables, and the mining job's walk to its ore, are planned and walked by the port (`baritone_bridge.rs`, MIT, with its pure logic in `baritone_walk.rs`). The farm keeps harvesting, planting, storages and selling, mining keeps ore choice, breaking, hauling and safety; the port may not break or place blocks on these walks (`allowBreak` and `allowPlace` are off for their duration and put back, never saved). While the port walks, the old movement stays out and Pause, Stop and Cancel end the walk. A walk that finds no way is reported as unreachable like before. The player's own movement no longer pauses a port walk; use Cancel.
- `baritone::enabled` reads its settings at most twice a second instead of twice every tick.
- Review fixes for the engine walks: the temporary `allowBreak`/`allowPlace` of a walk no longer reach `settings.txt` when another setting is changed during it and are given back if the port is switched off mid-walk; a farm walk that was cancelled or replaced is reported as failed instead of reading the old walk's state, and a mining approach whose port walk vanished counts as having no way; a request the port cannot take for 40 ticks fails instead of silencing the old movement for good; the schematic copied for Build is limited to 4 MB and copied only when missing or older.

- Baritone tab, step 4 (menu skeleton): seven sections shown four at a time with `<` `>`: **Tasks**, **Navigation** (X/Y/Z and Go), **Mining** (block and Mine), **Tunnel** (height/width/depth), **Bridge** (placeholder), **Build** and **Settings**; the tunnel field moved out of Build. The Drain mode of Experiments → Automation is renamed **Осушение** (Drain). The farm and mining walk with the port whenever Baritone is on: the "Farm and mining: classic/Baritone" switch is gone, and with Baritone off they walk as before. Test: every section is reachable by paging and every control fits at 360×200 and 800×500.
- The J menu opens on the tab it was left on, with the page of each tab (Baritone section, Automation mode and Farm page, Settings and Chat pages, claims, friends filter, trading group), also after the game is restarted (`menu_view` in the mod's settings, written only when it changes). A kept Experiments or Baritone tab is not shown until the experiments consent is given, and unknown or damaged saved values are ignored.
- Fixes from a test of the build. **Bridge** and the tunnel's floor now ask for a block only in empty cells (air, water, plants): the builder had been told to replace the ground under the bridge too, so it stood digging it up and then reported it was out of materials. The plain **Tunnel** (1 wide, 2 high) is dug with the port's own `tunnel`, which walks right up to the rock and digs as it goes and bridges a gap by itself, and is stopped at its length; other sizes still use the builder. **Elytra**: a button in Navigation flies to the typed X/Y/Z or the chosen waypoint (sets the goal, then `elytra`; the port's warning about the feature counts as accepted by pressing it). **Mining** shows icon tiles again, twelve to a row and two rows to a page (only blocks that have an item), our sets first. The Baritone action keys show their effect, and what the port is doing with the time left, in a line at the top of the screen. **Global chat** moved to Settings → Chat → Appearance, so Anti-spam is as it was (its rows no longer overlap). **Farm**: the walk to a dropped item now ends within a block of it (the pickup range) instead of in its block, which a replanted crop could make unreachable.
- The farm's message when it cannot open a container now names the container's coordinates and the block the aim hit instead of it (`Could not open the storage: no clear line of sight to it (container: x y z; the aim hit: composter x y z)`), so a neighbour in the way can be told from a crop or a wall.
- Schematic editor: **Page Down** moves the preview down (it was only Shift + Page Up); rebindable in Options → Mods.
- Friends on older builds got no preview from a mirrored one (they drop a list with a turn above 3), so only the turn is shared.
- A schematic file kept as plain NBT (the way a friend's shared preview is cached) is read again instead of failing with "invalid gzip header".
- The list of schematic files no longer vanishes a moment after it is read (it shared the farm and build state, which is dropped when the world's scope changes, as it did in single player). It is kept on its own.
- **Schematics, from Litematica** (LGPL-3.0, ported into `mixins/draimhorizon/litematica/`, see its `NOTICE.md`): a **verifier** (Verify) that compares the selected preview with the world and marks the differences by Litematica's types (missing, extra, wrong block, wrong state) in its colours, nearest first, counted on the preview card, with a report to the clipboard; a **material list** with what is needed, what is missing in the world, what stands there as another block and what you hold (a shulker box counts what it holds), sorted like Litematica's; **mirror** of a preview (across Z or X, with the states of doors, stairs, chests and rails mirrored the way the game does), kept with the preview (friends see the preview turned but not mirrored: older builds refuse a list with a mirror in it); **area selection** (corner 1 and 2 at the block you aim at or stand on, several regions) and **Save area**, which writes it as a `.litematic` file in the schematics folder (blocks only: no containers' contents, sign text or entities). The packager now refuses a bundle without the licence files of the ported code.
- **Schematics** moved out of Experiments → Automation (which is now Farm and Drain) into a tab of its own under Baritone. Previews, layers, the build and the sharing of shown previews with friends work as before.
- A Baritone task now keeps going with the window minimised or in the background again (the pause-on-lost-focus option is off in memory while the port works; it was only done for our own tasks).
- **Elytra** in Navigation is now a switch: with it on, Go and the Start key fly to the X/Y/Z or waypoint. From the ground the port jumps and glides by itself (it no longer looks for a ledge to jump off; `elytraAutoJump` is turned off), and in flight it just starts the route. The Mining picker fills the whole width: 24 tiles to a row, four rows to a page.
- Farm (Automation → Farm) is regrouped into pages so each fits the smallest panel: **Crops** (the crop icons, radius, levels), **Options** (replant, bone meal, auto-sell, the wait spot), **Chests** (the Harvest / Seeds / Meal containers with where each is, kept per world) and **Plots** (the plot list). New `/dfarm chest <harvest|seeds|meal>` sets the container you aim at, like the button, and `/dfarm chest clear <role|all>` forgets one or all (RU names work too); the containers are remembered per world and role like the plots. Harvesting, planting, the containers' use, bone meal and bone-block crafting are unchanged, and the farm walks with the port whenever Baritone is on.
- Action keys: Start, Pause and Stop follow the tab used last. On the Baritone tab Start runs the section on screen (go to the typed place, waypoint or player; mine the chosen blocks; tunnel; bridge; build the chosen schematic at X/Y/Z or at you; on Tasks it resumes), Pause pauses and Stop cancels (ending a mining unload too), and a Start after Pause resumes the same task. The home page names the assigned keys. There is no preview on the tab. On Automation (Farm, Drain, Schematics) they work as before, and Drain now starts the port's builder.
- Tunnel, Bridge and Drain run on the port's builder. **Tunnel** (Baritone tab): length, width and height steppers, a **Floor** switch (on by default: the builder lays a layer of a block you carry, cobblestone first, under the cleared space, so the bot does not drop into a gap; with no block carried it says so and digs without one) and a Tunnel button, ahead the way you look; the port's own `#tunnel` only clears air and places no floor. **Bridge**: length and width and a floor layer of a carried block ahead of you. **Drain** (Automation, renamed Осушение): the same radius, pattern (fill / lines / grid) and spacing, but built as a schematic of the chosen pattern, asking for sand, red sand or gravel only in water and seagrass cells of the pattern's columns down to the old depth, so no ordinary block is left in the water; the port walks, aims and places. The Tunnel and Bridge modes of Automation are gone, the shapes are in `baritone_shapes.rs` and tested (boxes, centring, floor layer, drain columns, block choice). The old 4000 placements limit of Drain is not kept.
- Review fixes: the port's files moved to `claim_borders/baritone` (the CI namespace check failed on 14 calls using the id `baritone`; a folder `baritone` left by the first build, with the settings and the cached world, is moved in once); the walk's temporary `allowBreak`/`allowPlace` are now kept out of `settings.txt` whichever command saves (`#set`, `#set save`, the tab), the player's latest choice being what is written and put back; **Start after Pause** resumes the paused task instead of sending a new goal to a paused port; the **global chat filter** also acts on public lines delivered as server messages (`<name> text` from a plugin), in both the modern and the vanilla chat; **Cancel**, the Stop key and `#cancel` now end the mining watch and abort its unloading (no more clicks, shulker placing or breaking, walking or a new `mine` afterwards), and so does switching the port off.
- Mining moved to the Baritone tab. **Mining** lists every block of the game (filter, pages) after our preset sets, remembers the choice, and **Mine** runs Baritone's `mine` on it; the typed block id of the old mode is gone, and so is the Mining mode of Automation. A watcher (`baritone_bridge`, decisions in `baritone_walk::mine_step`, tested) unloads when the inventory is full: it stops the port, runs the existing shulker box / storage trip (`haul_view`: put a carried shulker down, fill it, break it, pick it up, or walk to the set container) and starts `mine` again; with neither it says so and stops. A trip to the storage walked as the farm's walk and was cancelled by the farm's own bookkeeping when the port walked; it now has its own walk owner.
- Chat: a **Global chat** switch (J → Settings → Chat → Spam; off = friends only). With it off, public messages of anyone but friends and important players (the priority list) are dropped on arrival and are not shown or counted as unread, in the mod's chat and in the vanilla one. System lines, whispers, joins, deaths and the other events always stay. Settings saved before the switch read as global chat on. A server whose chat does not look like `<name> message` is not recognised as public chat and is left alone.
- Navigation moved to the Baritone tab: **Navigation** has the X/Y/Z fields with Go, and a **Waypoint** and a **Player** chooser (the same dropdowns as before; a waypoint is walked to with `goto`, a player followed with `follow player`). The Navigation mode of Automation is gone, and so is its preview: Baritone draws its own path (Settings → Draw the path). The action keys follow the tab on screen: on the Baritone tab Start runs the section's task, Pause pauses and Stop cancels it; on Automation they work as before.
- Performance: with Baritone off the port no longer does anything on the game thread. Its hooks (look, block changes, interactions, toast, beacon, chunk unloads) return at once on one atomic flag instead of entering the port and building it, `stop` runs once after the port was on instead of every tick, the chunk hook keeps no chunks, and a block change no longer clones the block name. The chunk packer and search budgets stay upstream's (4 and 6 ms, 25 ms): a first try at shortening them (1 ms, 10 ms) made the game slower and was taken out.
- The chunk cache packer waits after a tick that took over 4 ms (it always packs a chunk, which is tens of milliseconds in an unoptimized `dev` build and made the game run at a few frames a second); it now uses about a tenth of the time at most.
- Frame cost of the mod: `client::frame` rebuilt the map's source (every claim, mark and mob, the avatars) on every frame, about a quarter of a frame at 300 frames a second in a profile. It is rebuilt once a tick now (every frame while the mod's screen is open); the player's own place and heading on the minimap still follow every frame (`map_view::pose`).
- Profiler: Baritone tab > Settings > Profile writes the cost of the port's sections (per second: calls, total ms, mean µs, max ms, busiest first) to `profile.txt` in the port's data folder once a second, to find what is slow in a real game. It also times the mod's own tick and frame and the frame interval, works with the port off, keeps the slowest second in `profile-peak.txt`, is off by default and costs one atomic read per section while off.

- Map: the last death point can now be removed like a regular waypoint. Double-clicking it with the left mouse button hides it from the map, the Death button and the status line. The game's own last-death state (used by the recovery compass) is not changed, and a new death shows the point again.
- Farm (Experiments → Baritone): the harvest, seeds and bone-meal containers the player points at are now remembered. They are saved per world and role in the settings, so they survive a restart and a reconnect instead of having to be set again. Aiming at nothing useful while one is set still clears it. Encoding and decoding live in `farm_storage` with a round-trip test (bad lines dropped, a role of a world keeps its last line, bounded to 96 entries).

## 0.40.3

- Auto Eat now has a saved allowed-food filter under Experiments → Helpers. Select food-item icon tiles like mining targets, with highlighted selection, hover names and hunger values, and paging for small menus. The list starts empty; only explicitly selected safe foods can be consumed. English and Russian controls are included.
- Auto Eat never wastes hunger points: it waits until the entire food value fits, with no oversized-food fallback. The old fixed 14/20 trigger no longer delays smaller selected snacks. Saturation is not part of the check. Pending meals recheck the selected item and allowlist before using it, and farm food-availability checks respect the same filter.
- Review correction: candidate selection, pending meals and farm food availability resolve each stack's effective food component through Horizon's consumption resolver, instead of using registry defaults. Modified bread restoring 8 points waits until 12/20; removed or zero-nutrition food components are not edible supplies. Four native regressions cover larger/smaller overrides, removal/zero nutrition and same-item component changes. Test-only module paths also work inside the injected client.

## 0.40.2

- Chat row cache: pressure no longer flushes the whole cache. Entries are evicted one at a time, least recently used first (a hit or insert refreshes an entry; an ordered index finds the oldest in O(log n), hits stay a bucket lookup), so rows still painted survive a resize drag that produces a new exact-width layout every frame. Widths are still compared as exact `f32` bits: no rounding, throttling or geometry change. Count and character budgets are updated on every insert and eviction. Oversized layouts are rejected without evicting anything; Full/Cut variants and forced hash collisions stay separate entries when one of them is evicted.
- Chat row cache: the name/original/translation digest is computed once per card query (`Inputs::new`) and shared by `get`, `insert` and the Full/Cut variants, instead of up to four times for a cold full + cut query and twice for a warm one. Stored inputs are still compared structurally after the bucket lookup, and hits borrow the entry strings.
- Interface shape cache: replacing an existing key now removes its old run from the vertex budget first, so growth and shrinkage no longer drift the accounted total, and a replacement at the run-count limit no longer flushes unrelated runs. A rejected (empty or oversized) replacement drops the stale run.
- Tests: LRU retention under count and byte pressure with exact-ulp widths, collisions and Full/Cut namespaces surviving eviction, oversized insertions, a counted shared content digest across full + cut get and insert, and shape-cache replacement growth, shrinkage, identical replacement, count limit and budget overflow.

## 0.40.1

- Custom chat does less repeated work per frame; what is drawn is meant to stay identical. Wrapped rows are cached per card under structural inputs compared on every hit (no hash-only equality): text, translation, repetitions, UI language, presentation flags, available width and the font identity (atlas revision and font epoch). Full and row-cut variants are separate entries, bounded by count and size. Nothing is formatted or wrapped once no card fits, and drawing stops at the first faded card instead of walking the 500-entry history. Cache misses retain the original prefix-by-prefix wrapping and clipping checks, including resource-pack glyphs with negative advances; a narrow final string width cannot hide an overflowing prefix.
- The history is no longer deep-copied every frame: one shared snapshot is rebuilt only when the feed (new revision counter on every mutation) or the translation target changes. Pinned rows stop at the first expired entry.
- Chat heads are unchanged: the player roster is still refreshed on every frame that has chat history, exactly as before. Optimizing that roster/skin maintenance is deferred.
- Translation scheduling matches the previous per-render loop. `Translator::try_submit` distinguishes Queued, Skipped and Busy (`submit` keeps its boolean meaning). Lines judged as needing no translation are remembered per text, successful or unchanged results stay settled so they are not sent again, a full queue is offered again on the very next render with no added delay, and failures keep their 15 s exponential backoff. Unchanged scenes skip the scan. A frame-for-frame test compares the scheduler to the old loop.
- Sidebar: the economy lock is released before the cards are drawn; clipped labels are cached by font identity, width and text; static decoration (card background, stripes, Lucide strokes) is replayed from the exact vertices drawing produced, keyed by atlas, theme, colour and rectangle. FPS/TPS/balance values are still drawn live every frame.
- Chat clipping still uses the client's own `HudBatch::clip_since`: an experimental allocation-free replacement was dropped because it was not reliably faster and would duplicate engine code.
- Tests: production card-row construction and invalidation (every input, rebuilt font/atlas with the same epoch, forced hash collisions, full/cut namespaces), feed snapshots and revisions, fade cut-off equivalence, wrapping equivalence, scheduler equivalence, head retention across faded periods, label and shape caches.

## 0.40.0

- Friends keep their place when their relay identity changes. A reinstall, a new PC or a reset data folder gives a friend a new key, and until now every frame from the new key was dropped, so the friend had to be removed and added again on both sides. Now, when the relay directory lists exactly one identity for a friend's UUID, the old pinned key is no longer connected, and that account is on the game server's player list under the same nickname, the new key is pinned automatically, the session restarts, and an English/Russian notice in chat and the Friends tab says so. If anything is ambiguous (two keys for one account, the friend is not on the server, a malformed code) nothing is changed and the row reads "Key changed · waiting to verify the identity".
- If the friend lost the friendship altogether (fresh install, no data), the mod invites them once after three unanswered handshakes, so they only have to accept. Accepting replaces the old friendship record on our side instead of being refused as a mismatch (`Party::reinvite`; the old rejection still applies to unsolicited acceptances).
- A friend who forgot us and invites again from the key we already pinned is relinked without a click; the invitation popup is replaced by "Friendship with X was relinked automatically". An invitation from a different key still needs a manual accept.
- The decision is a pure function (`relay_settings::rekey_target`) with tests for the single-identity, old-key-still-live, two-new-keys, wrong-nickname, absent-friend and malformed-code cases; the party tests cover relinking both for a peer that kept its record and for one that has none.
- Trade-off: UUIDs and nicknames in the relay are self-claimed, so this trusts a new key for an existing friend without comparing codes out of band. The relay is token-gated and private, adoption needs the server's own player list to show the same account, and the notice names the friend so a surprise can be undone by removing them.

## 0.39.23

- Review fixes: oversized auction caches retain newest lots together with their item details, trimming oldest quarters; encoding runs on the persistence worker. Direct purchases require a matching live listing seen within 120 seconds; older listings require confirmation. Window tokens are reused, refused stack IDs are remembered per window, and scans share one window-absence timer. Completed terminal-page scans allow a bounded 2% discrepancy in the server listing count.
- Invisible-entity rendering now requires experimental consent and shows an English/Russian server-rules and ban warning, including in compact settings. Ore controls and all five tile rows fit the minimum menu height without overlapping.
- Updated to official Horizon Nightly `9f42064c11efe7ef3e5ed2baad7ddc2a3b36eea0`, adapting the five hooks moved by its gameplay-module refactor.
- Added an off-by-default **Show invisible entities** switch in **J → Settings → General**, with English and Russian labels. It restores the models of invisible players and mobs on this client, with normal range, frustum culling and depth testing; it does not reveal through walls or entities the server has not sent.
- The renderer borrows entities unchanged: potion timers, invisibility metadata, server gameplay and other players' views remain untouched. Disabling the switch or DraimHorizon immediately removes the additional models.
- Experiments → Ores adds saved 1 chunk, 3x3 and 5x5 SMP seed prediction ranges, centred on the player's chunk. Existing preferences retain the 1-chunk default. The 5x5 option is labelled heavy; generation remains cancellable on the background worker with shared terrain/decorating halos. English and Russian controls and status reflect the selected range; loaded-chunk highlighting and the existing 256-highlight / 128-block limits remain unchanged.
- The auction catalogue opens at once with the lots saved from last time, and a fresh walk of the auction starts on every open. Lots, their prices, sellers, expiry and exact item stacks (enchantments, names, icons, hover details) are kept in the existing per-server-and-account economy file, so the file still reads in older builds and a file without lots loads as before. Saved lots are checked and bounded when restored (at most 5000, expired or malformed rows are dropped, the stack text is capped) and are never counted as trade opportunities.
- Saved lots are shown as an unverified snapshot: dimmed, with the age of the data in the header (`saved data, last seen 3 h ago`, `Refreshing · page 4 · 120 lots · saved 3 h ago`; Russian and English). Expired lots are not listed or bought. A click buys without the question only a lot the current walk has seen; a saved lot always asks, and the question says the data is saved.
- Every new opening of the catalogue walks the auction again, even right after a walk finished; frames of one opening, a walk already running and a window swapped for a moment (1.5 s) never start a second one. Refresh walks again inside an opening.
- Only a walk that reaches a settled terminal listing page and accounts for the home page's listing count, allowing at most `N / 50` unseen listings, removes lots it did not see. A multi-page walk must end on a listing page that has its previous-page button. A blank or half-filled page (the server's window is opened empty and filled by later packets) is waited for, and a page with nothing to click ends the walk only when seen unchanged on a later frame. An empty auction is complete only when the server's count is zero. Anything else (page or time limit, closing, disconnect, module off, a purchase, a count beyond this tolerance) keeps the saved lots; a full cache makes room by dropping the oldest saved lot the walk has not seen.
- Browsing during the walk is stable: lots that arrive join at the end instead of re-sorting under the pointer (the order is recomputed when the search, the sort or Refresh changes). A purchase acts on the lot as it was drawn and is refused, with a message, if that lot has since disappeared, expired or changed price or seller. The confirmation keeps showing the lot as it was chosen.
- The server's own page is no longer drawn or clickable for the frames between a page change and the next scan tick while the catalogue walks; a window closed for a moment (the server swapping windows) no longer resets the catalogue or the walk, a window that stays closed stops it. Switching to the server view (F8) stops the walk instead of letting it click pages under the player.

## 0.39.22

- Auto Click hits mobs. It only held the button down, which goes on breaking a block but never attacks: hitting a mob takes a click. Every pulse is now a real click as well (on a server into the game's click queue, in single player into the tick's clicks), so the mob under the crosshair is hit at the chosen pace; at the top rate it clicks once a game tick while the button is held. With the right button each pulse uses the item once.
- Breaking is much faster in every Baritone task (mining, routes that dig, tunnels, harvesting). A block that is gone on screen now counts as broken at once and the next one is started; the miner no longer waits for the server's answer after each block (it waited at least 0.7 s, more on a busy server). A block the server puts back is mined again, and one that comes back three times is left alone (a protected block), so nothing is dug for ever. A block broken at the first swing (Efficiency V on soft blocks) before its dig was numbered counted as a miss, and enough misses ended the job; it now counts as mined. The head turns to the next block faster too. The game's own short pause between two broken blocks is kept.
- The Schematics tab is laid out anew, in two columns. On the left the schematics folder is a list (the mouse wheel scrolls it a row at a time, a click chooses a file) with **Refresh** and **Open folder** buttons above it; the drop-down file button is gone. On the right is everything for the preview: XYZ and turn, Place preview and Build, the move buttons, Turn, To me, View, Show/Hide, Delete, Materials, layers, and the previews of this world. **Materials** (it was "Materials → clipboard") copies the blocks the schematic needs to the clipboard, and says so in its tooltip. Open folder and Materials carry the official Lucide `folder-open` and `clipboard-list` icons.
- Schematics in single player: the file list was read only by Refresh, and moving between a server and a single-player world dropped it, so the tab said the folder was empty. It is now read again every few seconds while the menu is open, in any world.
- The preview panel on the screen says how many blocks the file has and, within 64 blocks, how many are still to place and how many stand wrongly. A file that already matches the world draws no ghosts at all, and the panel now says so instead of showing an empty box.
- The preview panel on the screen is redrawn as a card: the file under the Lucide layers icon, its place, turn and layer in a muted line, status chips (blocks in the file, still to place nearby, wrong nearby, or "nearby all matches"), and the editor's keys as key caps with what each does: the four move keys on a row of their own, the others in two columns. Page Up shows as PGUP; it was shown as UP, the same as the arrow key.
- Preview layers, each player's own choice: all layers, one layer, or every layer up to one (to look inside a build). It applies to every preview the player sees, friends' too, and is kept in their settings; the chosen layer is outlined in the box and named on the panel.
- The import limits in the guide match the reader (256 blocks to a side, 262 144 blocks).

## 0.39.21

- A farm bot no longer stands in front of an open chest for good. A chest window that opened after the trip had given up on the click (on a slow server it can open seconds later) was left open with nothing to drive it, and the farm waited behind it for hours. Such a window is now used for the trip if one is under way; a container window open with no trip behind it is closed after six seconds while the farm runs, and a trip that keeps a window open for 40 seconds ends and is tried again later.
- Bone meal no longer sends the farm round the bed. The click aimed at points half a block up and higher, above a young crop (an eighth of a block high), so the ray met the crop beside it or the farmland; after ten misses the farm gave up on the crop and walked to the next young one, and the next. Clicks on a block now also try points across its real height.

## 0.39.20

- The farm's status line at the top shows what it sold: how many items (counted from the hand going down after each `/sell hand`) and, when the server sends its "Sold … for …" messages, the money they brought since the job started, e.g. "Farm: 242 · sold 640 (+1 280.00)".
- Selling keeps the seeds of crops that are their own seed: carrots and potatoes keep a stack (64) for sowing; whole stacks above it are sold, the smallest first. Before, auto-sell could sell the carrots the farm needed to replant.
- The farm harvests with the item with the most Fortune when there is one (selected, from the hotbar, or swapped in from the inventory), so crops drop more. Breaking a crop wears no tool. The seed fetch no longer swaps a Fortune tool out of the hotbar, and the Fortune swap prefers a slot without seeds, so the two never trade places at every crop.

## 0.39.19

- Farm plot commands work on servers with their own `/farm` command. The server's suggestions took the Enter key and the line went to the server, so `/farm pos1`, `/farm pos2` and `/farm save` did nothing. The mod now also catches the line in the native command hook, and a new `/dfarm` alias (offered by completion) never clashes with a server command.
- The farm no longer stops with "Material missing (hotbar, off hand, inventory)" with seeds in the inventory. Each move of seeds from the inventory to the hotbar counted against a limit of 24 for the whole job, so after a while no more seeds were brought over. The limit now counts only moves in a row that bring nothing.
- The farm no longer walks round a crop it is about to harvest. It aimed at the middle of the block, above the top of short ripe crops (carrots, potatoes, beetroot), so the ray met a neighbouring crop or the farmland and the farm went to the next spot round the crop. It now aims low in the crop and tries other points of it from where it stands before it moves.
- A farm resumed after a server restart keeps the square it was started on. Without marked plots it took the square round wherever the bot was when the server went down.
- Farm auto-sell sells the harvest at once instead of storing it. Between two crops, once a stack of 32 has gathered or there is nothing to harvest, the crops' yield is sold with `/sell hand` and not carried to the harvest chest. When the command does not work, selling stops for five minutes and the harvest goes to the chest.
- Villager auto-trade: Shift-click an offer in a villager's trading window to repeat the trade for as long as it goes (the price from the whole inventory, until the villager's stock runs out). Each round is the game's own: the offer is selected, then the result is taken with a shift-click. It stops when nothing more is paid, the offer sells out or the window closes.

## 0.39.18

- Routes that break and place blocks no longer stand still. A block the route's dig could not take (the miner's safety checks) left the dig "searching" for good, so the route waited until its time ran out; it now ends at once and the route is planned again. A full inventory no longer stops a route's dig (the drop stays on the ground) nor starts a storage trip in the middle of the route. A step that makes no progress is planned again after 20 seconds (45 before).
- Elytra: the jump presses that spread them were taken for the player's own keys, and the task paused in mid-air. Falling to spread them now does nothing else that tick, so the glide goes on to the landing without a pause.
- Jumps across gaps: the walker backs up to the rear of the block it jumps from, sprints at the gap and jumps at the very edge; it jumped a quarter of a block in, from a standstill, and fell short of three-block gaps. The keys follow the head as on any step, so the run goes the right way whatever it faces.
- Drops and jumps are preferred to long ways round: each block of drop past three costs a step and a half (it was four steps), within the safe height; a jump across a gap costs less too. Stairs right on the way are still taken over a drop.
- Mining is faster and goes on longer. A block that stays gone for 0.7 s counts as broken without waiting for the server's answer (which came late on a busy server, and the miner stood for five seconds); no answer at all is a refusal after 2.5 s (5 s). The job ends only after 32 blocks in a row it cannot reach, not 32 over its whole length (tree tops out of reach made it say no ore was found with logs all round). Logs with a side open to the air are mined before ones buried in foliage.
- Farm: in a marked plot all plain soil (dirt, grass, path) with air above is tilled; a new plot had no farmland to go by and was tilled only a little at each pass. Each part of the field gets only its own crop (another crop no longer stands in, which sowed the field with whatever seeds were at hand). A trip for seeds that fails counts as finding none for a while, so the farm stops asking for them again and again. The field is looked at again a fifth of a second after a crop is done (half a second before).

## 0.39.17

- Large `.litematic` (and `.schem`) files are read: up to 256 blocks to a side, 4 194 304 cells and 262 144 blocks that are not air (it was 128, 64³ and 32 768, and the preview of a larger build stayed empty). A file that cannot be read now says why, in the previews list and on the preview panel, and Refresh in the Schematics tab reads it again; it used to be dropped without a word.
- Schematic previews are shared with friends. The player's shown previews of the world (the five placed last) are listed to every friend online over the encrypted relay as `[DHS1]` frames, again when they are moved, turned, hidden or removed and when a friend comes online; a friend without the file asks for it and gets it in pieces (600 bytes a frame, four a second, files up to 384 KiB), checked against its hash and kept by content in `shared-schematics/`, so the same file is fetched once. Friends see the preview (ghost blocks and box) where the owner placed it, in the same dimension, and list it under the previews of the world with who placed it and how much of the file has come; they can show or hide it on their own screen (kept across sessions), and only the owner moves, turns, hides or removes it. Frames are taken only from friends (pinned relay identity, its only session), pieces only from the friend who listed the file, and a friend's previews go when the friend goes offline. Files are read, written and looked for on threads of their own.
- The previews of the world are paged in the Schematics tab when they do not fit (they were cut off).

## 0.39.16

- Falling into water with elytra on no longer leaves the player unable to swim. The server keeps the glide flag after a fall into water (vanilla ends a glide on the ground, not in a liquid), and the mod's handling of a glide with no route took the movement keys away whenever the flag was set, with or without a task running; only taking the elytra off gave them back. It now applies only while a task is running and the player is really gliding through the air, never in water or lava.
- Mining with elytra on: the miner no longer waits as if in the air while it swims under water with the glide flag still set.

## 0.39.15

- Seed Map found marks are shared with friends. A structure marked as looted (or unmarked) on the Seed Map now shows the same way on every friend's Seed Map, and hovering it says who marked it ("Found by Alex"). Marks are sent over the existing end-to-end encrypted relay as a new `[DHF1]` frame (up to six structures a frame, well under 1 KiB) to every friend online (one frame a second, so a relay with a message quota is not exceeded), again when they change and when a friend comes online; they are accepted only from friends (the friend's pinned relay identity and its only session, in the server's player list) and only for the same seed. The friend's name comes from the relay, never from the frame, and friends' marks are not passed on to others.
- The newer setting of a structure wins, so a mark and a later unmark by different friends end the same everywhere; an unmark is kept (as not found) so it reaches friends too, and redelivered older frames change nothing. Times from a friend more than five minutes ahead of this clock are refused, and a frame is checked whole before any of it is taken.
- Found marks are loaded when the world is joined (not only when the Seed Map opens), so friends' marks arrive while the map is closed; friends' changes are saved within three seconds and on leaving the world. The file gains the state, time and author of each mark (schema 2); existing files (schema 1) are read as the player's own marks.

## 0.39.14

- The full map (M) opens on the selection made last: explored terrain or the Seed Map, and the world chosen in each (overworld, Nether, End). It used to open on explored terrain in the player's world every time. The choice is kept in the settings, so it holds after a restart too. A world other than the player's is shown at the player's place carried over to it (a Nether block for eight overworld ones; the middle of the End). Opening the map on a point (from a waypoint) still shows that point.

## 0.39.13

- **Protect glow berry vines** now also blocks right-click berry harvesting, including held use and either hand. Sneak bypasses both harvesting and breaking protection. The existing saved toggle is reused; entity interactions and other blocks remain unchanged. Updated English and Russian hints.

## 0.39.12

- Optional **J → Settings → General → Protect glow berry vines** prevents initial and held punches from breaking either cave-vine section, with or without berries. Sneak to deliberately break them; right-click harvesting and entity attacks are unchanged. Off by default; saved in the legacy settings namespace. English and Russian controls are included.

- Patting fixes: releasing the Pat key in chat or while unfocused no longer consumes the next press. Local and remote third-person poses use model join identities as well as server entity ids, so a valid remote player with entity id 0 animates independently of the local model.
- Experiments → Ores: ten directly toggled ore icon tiles replace the ore type selector and visibility checkbox; saved ore choices are unchanged.
- Seed map: structure and biome filter labels are centred and wrap at spaces onto up to three rows; the bottom hint wraps in narrow windows. Regression tests cover label wrapping and English/Russian chip sizing.
- Patting: aim at another player within 3 blocks (its hit box, no block in between) and press the new **Pat** key (**K** by default, rebindable under Options → Mods → Settings) for two gentle pats over 0.8 seconds, with a 1-second cooldown. The hand comes down on top of the other player's head. One press is one gesture; holding the key repeats nothing. The first-person hand (empty or holding an item, mirrored for a left main hand) and the player's own third-person model raise the arm; nothing is attacked, used, mined or placed and no chat is sent. It does nothing while a screen, chat or dialog is open, while dead or spectating, or while an item is in use. Aiming at no player in reach shows "No player in reach" above the hotbar.
- The pat reaches the other player only over the existing end-to-end encrypted relay, as a new `[DHT1]` message (schema 1: target UUID, event id, send time, dimension). Older clients ignore it, so friendship, telemetry and claim sharing keep working with them. The sender is the authenticated relay identity matched to the server's player list, never a name in the message; a pat for someone else, from another dimension, more than 30 seconds off the recipient's clock, a repeated event id, a patter not loaded within 6 blocks, or more than one pat per sender in 0.7 s (eight from everyone in 4 s) is dropped. Accepted pats raise the patter's arm on the recipient's screen (at most eight at once) and show "*name* patted you" above the hotbar. Pats in flight are forgotten on a change of server, account or dimension.
- **J → Settings → General**: **Who can pat you** — friends only (default; the friend's pinned relay identity must match), everyone (still needs a relay identity that matches the player list and is the only one for that UUID) or nobody — and **Pat notification** (on by default). Both are saved in the mod's settings, in Russian and English.
- Tests: key edges, cooldown, two-pat timing, bounded poses, expiry, independent remote arms, consent per policy, spoofed or ambiguous identities, wrong target, self, replay, clock window, burst limits, dimension and distance, malformed and newer-schema bodies, bounded inbox and stale-world events.

## 0.39.11

- Farm plots: the player marks a field by hand and it is kept. Stand on one corner and type `/farm pos1`, on the opposite corner (higher or lower is fine) `/farm pos2`; the corners and the box between them are drawn in yellow. `/farm save [name]` keeps it as a plot of this world (server and dimension), `/farm clear` drops the marks, `/farm list` lists the plots in chat. Only these subcommands are the mod's; any other `/farm` command still goes to the server.
- The Farm tab lists the plots of the world with **Farm: on/off**, **Show/Hide** and **Del.** (paged when they do not fit); shown plots are outlined in the world, green when farmed, grey when not.
- The farm works every enabled plot of the world it is in, wherever the player stands when it starts, so after a reconnect it finds its field again (it used to take the player's position at that moment as the middle of the field, and worked the wrong place or nothing). Each plot is shared between the selected crops like the square field, every level between the two corners counts (plus a block above and below), turning plots on or off applies while the farm runs, walking back goes to a place to stand in the middle of the nearest plot, and drops and the composter are looked for by the plots. Without enabled plots the farm works the square around the start as before. A plot has a side of at most 64 and at most 12 levels; the enabled plots of a world together at most 16 384 cells (the farm reads them twice a second on the game thread).
- The farm has no harvest limit any more: the Limit control is gone and the farm works until it is stopped.
- Schematic previews are kept per world across restarts again: they were keyed by a value that counted up at every resource reload and started again with the game. Previews kept the old way are read under the new key.

## 0.39.10

- Route planning is several times faster. Each search keeps the cells it reads in a box around the start, so a cell is read from the world once instead of by every move that passes it (the planner tried 98 moves from each cell, each looking at a dozen cells), and its tables use a fast hasher for block positions. On generated hilly terrain with trees, ponds and walls (`cargo run --release --example route_bench`): a 25-block walk 2.2 ms to 0.5 ms, an 80-block one 11 ms to 5.5 ms, a 140-block one 65 ms to 14 ms, and a goal that cannot be reached (which uses the whole search) 950 ms to about 160-250 ms; the whole set 1089 ms to under 200 ms, with 20 to 80 times fewer reads. On equal estimates the deeper cell is tried first.
- The miner finds its next block faster when the nearest ones are out of reach: after two places to stand that cannot be walked to, every place in reach is found in one search and the rest are looked up in it, instead of a whole failed search for each (six walled-in blocks: 12.8 ms to 2 ms; up to the 900 ms limit before on real ground).
- The planner thread reads blocks faster: the chunk read last is kept, and block states are looked up with the fast hasher.
- Tasks wait less: the next route is asked for 100 ms after the last one (it was 350 ms, standing still between legs; a retry after a failed plan keeps 350 ms, so the bounded retries still give the world time to load), a followed player who moved is re-planned for after 250 ms (500 ms), and a tool swap is allowed every 250 ms (600 ms, at every change between pickaxe and shovel in a tunnel). A planner still holding a cancelled query is asked again on a following tick instead of pausing the task with "Planner busy".
- Tests: the cell cache answers as the world does inside and outside its box (each cell inside read once); exploring reaches exactly the places a search reaches, by walkable steps.

## 0.39.9

- Human look no longer gets in Baritone's way. A walker with the human look stood still at corners until it counted as stuck: its head already looked round the corner along the way ahead while the cell it had to finish lay a little behind it, and it waited to turn round for a turn that never came. Finishing a step now walks the last bit in any direction; turning round first is kept for a way on that really lies behind.
- The player moving the mouse is now read from the game's own look input (mouse or controller) instead of guessed from the camera having moved. A turn made by a task (the human look, opening a door, the storage trip, the pillar, a glide) is never taken for the mouse, so mining and placing (tunnel, bridge, drain, farm, schematics) no longer pause after such a turn. Moving the mouse hands the camera to the player for three seconds in every task: mining, placing, opening and the storage trip wait to aim and go on afterwards (placing, a door being opened, breaking a shulker box on the storage trip and breaking a mined block keep their time limits held back meanwhile); nothing is paused for it. The docs no longer say that moving the camera pauses a task.
- With the human look switched off (or the mouse holding the camera) gliding on elytra is still steered (it is flown by the look), and swimming to a block or along the route under water goes every way instead of waiting for the head to come round.
- Lava: a place to stand diagonally next to lava (or another hazard) is no longer taken; a corner of lava was as easy to slip into as its side.
- New scenario tests from the test checklist: lava walked round, a three-block drop taken straight off, levels 32 blocks up and down found, a goal 120 blocks away round a long wall found in one search, iron doors not opened, and a tick-by-tick walking simulation (open field, round a wall, a one-wide zigzag corridor) that arrives without circling with and without the human look.

## 0.39.8

- Schematic previews show real blocks: every block still to be placed is drawn where it goes as a translucent ghost of that very block (its own model and texture, turned the way the preview is turned, so stairs, logs and doors face the right way; chests, signs and other block entities included) instead of a blue square, and a block standing there wrongly as a red box. Ghosts are drawn in a pass of their own after the world, hidden behind terrain, only their near faces, and without the faces between two ghost cubes.
- Ghosts are built within 64 blocks of the player, one 16x16x16 section at a time, nearest first, within 3 ms per tick; a section is rebuilt only when its blocks change (one placed, a chunk loaded) or the preview is moved, turned, shown or hidden. The world's depth is kept for the pass only while there are ghosts. Hidden with F1 and while the mod is switched off.
- The ghost rendering follows Horizonmatica by keksi2k (MIT License); its license is in `notices/LICENSE-horizonmatica`.

## 0.39.7

- README rewritten to cover every feature, grouped into World, Chat and people, Items and trading, Baritone, and Helpers and interface. The target Nightly is now given as `fdc87ae` (it said `2ebf00a`).
- New plain illustration cards: the shared route planner (slabs, doors, ladders, gap jumps, drops, elytra, swimming), mining (trees, pillars, under water), the farm (crop quadrants, harvest/seed/bone meal chests, composter), tunnel, bridge and drain, schematics (hologram and preview editor keys) and the helpers. The trading card now shows the auction catalogue and the purchase confirmation.

## 0.39.6

- Flight routing on elytra: a glide is flown toward the landing (the first point of the route below, or the goal while the route is planned again), turning aside from walls and blocks in the way (six blocks of open air ahead are looked for at the body's height and the block below, in turns up to all the way round), circling over the landing while still high to lose height, holding a descent that ends at the landing on the way, and levelling out low over it so that it touches down softly. The pitch follows the look quickly while gliding. Gliding never pauses a task any more (it did as soon as the route had no point at hand, and after landing far off the line).
- Damage, a shove or a moment in the air pause nothing: being knocked off the route (even forty blocks) or landing off the line plans again from where the walker is (only a jump of more than 64 blocks, a teleport, pauses); tunnel and bridge wait for the ground instead of pausing when knocked into the air or gliding; mining waits in the air instead of pausing.

## 0.39.5

- Mining under water: the route is planned from the water too (the planner waited for the feet to touch the ground, which never happens while swimming, so nothing was ever planned), a route answer from a moment ago is not a reason to pause there, and a mining job does not swim off to the shore while it looks for the next block; it swims to the block and mines it.
- Partial blocks: a step is reached when the walker is across it and on its level, a slab, a bed or a trapdoor lifting the feet up to a block. It used to wait for the exact height, stood still on a slab or a trapdoor and planned again after a couple of seconds.
- Following and walking: a route answered while the walker had moved on (after a jump, following a moving player) is planned again from where it stands instead of pausing the task.
- Elytra: worn with durability to spare, any drop the route needs is taken, however high (the planner looks down the whole column for the ground, and such drops cost little more than walking): the walker spreads them while falling (a jump press in the air) and glides toward where the route goes, looking a little down, until it lands.
- Doors, gates and trapdoors when held up: if the walker makes no progress for a moment, a closed door, fence gate or wooden trapdoor under its feet, at them or one step toward the next point is opened (a player followed through a door that shut behind them, a trapdoor under the feet over a ladder).
- Snow layers: the body stands on one layer less than snow looks; up to five layers are walked over, six and seven are stood on like a block, eight are a block.
- Drops of three blocks and more: a step down the edge counted as being off the route (its landing is more than 2.6 blocks from where the walker stands), so the walker stood and planned again and again; the distance is now taken from the step under way (this also covers jumps across gaps).
- Straight down (into a ladder shaft, through an opened trapdoor): the walker lets go and falls instead of walking on and stepping off the hole; a trapdoor under the feet over a ladder is opened when it holds the walker up.
- Doors, gates and trapdoors opened on the way are closed behind also when the walk ends right after them (a gate used to stay open).
- Mining no longer pauses itself: its smooth turn to the next block was taken for the player moving the camera (logs left uncut, the job paused at a tree).
- Mining storage: an inventory without a single free slot also sends the miner to the shulker box or the storage (drops of other kinds, sticks and saplings, could not be picked up and the miner went back and forth).
- Tunnel and bridge are not paused by water or a moment in the air at the edge; the walker swims the player out.
- Human look: a steady glance down at the way ahead (more on the way down, less on the way up) that changes slowly, instead of the exact angle to each next cell, which made the head nod at every step.
- Remembered routes work for walks to coordinates and waypoints too, not only for farm and storage walks.
- Doors and gates: one right in front of the walker, the way it goes, is opened at once even if the route did not plan through it; when no way is found and a shut door, gate or trapdoor stands beside, it is opened and the route planned again; the click aims at where the block really is (a door's panel at the side of its cell, a gate's bar).
- Navigation goals given as a block (the ground under the feet, a waypoint saved on it) are walked to where one stands there, up to three blocks up or down; the search reaches up and down as far as the goal is, with no fixed limit, and wide searches look 160 blocks around (legs of up to 140 blocks).
- Mining no longer pauses when the walk's look turns the head as it reaches a block, nor for the task's own presses (breaking a shulker box, a click on a door).
- Tunnel and bridge: vines under the passage are covered by the floor and vines in it walked through (the tunnel stopped with "no floor"); passage jobs step in every direction again instead of standing still to turn, which held the tunnel up; the walk's look does not turn the head while a block is placed, and the gradual turn to a block is only for big turns (the bridge used to spin before each block).
- Hanging vines are climbed up or down, not walked along over a drop; turning round before walking back is used only while the head really turns (human look on, the mouse not holding the camera).
- Schematics tab: buttons for everything the keys do. Place preview (at XYZ, or where the player stands when XYZ is empty), Build, Show/Hide and Delete preview; the editor row moves the selected preview a block along X, Y and Z, turns it, brings it here and turns the camera to it; the schematics folder is listed on the tab (click a file to choose it, paged) and read again whenever the tab opens; the previews of this world are listed beside it.
- Water is no longer a hazard like lava in the shared planner: a place right by the water can be stood on (a shore, the rim of a pool, the edge of a pit in the sea used to be off limits, and the walker stood "stuck"), a walk starts from the water and climbs out along its route, and swimming follows the route instead of only heading for the nearest dry ground. Lava and the other hazards are still kept away from; digging still leaves blocks beside water alone.
- Elytra: over the landing while still high, the glide circles round it to lose height, and low over it levels out, so it does not dive into the ground; a narrow shaft still gives no room to glide.
- Farm: trampled beds are tilled first (they waited behind every ripe crop and were never reached), and dirt in a bed next to farmland on two sides or more counts as trampled too, also when it was trampled before the farm started.
- Farm: the bone meal a composter pops out is picked up (dropped items are collected around the composter and the containers too, not only on the field).
- Near the goal (the last step and a half) the walker steps in any direction instead of turning round first: with the human look on it overshot, turned and circled round its goal, or stopped by a chest as stuck. Places to work from are never on top of a chest, barrel or other container.
- Running jumps across gaps: the planner takes a jump of two to four blocks straight on (gaps of one to three blocks, level or one block down, with the air above the gap clear), dearer than walking round. The walker runs at it with the sprint key and jumps at the edge. Farm level routes never jump.

## 0.39.4

- One unreleased UI update on top of upstream 0.39.3. Local test iterations share this version; earlier unpublished 0.40.x/0.41.0 labels have been consolidated, not released.
- Trading is a dedicated navigation destination with grouped preferences and a workspace entry; compact navigation uses a labelled Section chooser. Settings retain readable switches, numeric readouts and named corner choices in Russian and English.
- The trading workspace supports full-width compact details, bounded detail scrolling, Back to list and responsive sorting. Inventory tools are grouped into Sorting, Buttons and Safety with explicit directional controls. Appearance, Helpers and translation-language dialogs retain readable controls and clear Save/Cancel paths.
- Map/filter controls name their states and provide clear closing actions. Waypoint-list deletion asks for confirmation; auction/Market confirmations use consistent frames and action-specific labels. Original-message badges follow the UI language without changing message data.
- Fixed overlapping Baritone footer content: mining storage/custom-block controls, status/auto-eat and action-key hints occupy distinct reserved rows. Compact key hints reserve space for Settings/language controls; schematic footer actions use the same separation.
- Integrated current upstream 0.39.3 gameplay changes, preserving its Human look helper, arbitrary mining blocks, farm options and schematic previews alongside the UI work. Helper pagination derives its row count from the available helpers rather than a fixed count.
- Reorganized the J menu so each feature keeps its preferences: **Map and claims** holds the claims list plus Map, Borders, Colors and Storage; **Chat** holds style, notifications, anti-spam, DeepL and the translation switches; **Settings** keeps General, Network, Player list and Sidebar. The map's Settings button opens Map and claims → Map.
- Paired `Name − value` / `Name + value` buttons are now one stepper row with a value cell and − / + buttons. Choices show the value on the right with a chevron; switch rows no longer look selected; text inputs are inset; arrow paging buttons use Lucide chevrons; single-page settings hide paging. Helper descriptions start with a capital letter.
- Explored/Seed map tools read "Zoom in"/"Zoom out", use Lucide locate and skull icons for Center and Death, and the tool column is wide enough for "Terrain: Surface". Seed-map status text no longer overlaps the tools. Settings → Network no longer shows a Back button that led to General. The claims list explains an empty list.
- Translation languages (right-click the chat's language button) is a centred card: **My messages** (I write in → Send as) and **Chat messages** (Chat is in → Show as), every language visible at once with a check on the chosen one, a clearer "Translate chat only from common languages" switch and Cancel/Save. Paging appears only on very small GUIs.
- **Auction catalogue.** Opening the auction walks every page of All listings in the background (about 200 ms after each page arrives) and shows only the catalogue: every lot in one list, searchable by item, seller or #number and sortable by unit price, lot price, ending soon or newest, with one pager. Clicking a lot asks for confirmation (item, seller, time left, price, balance after, and that `/ah buy <number>` buys at once with no undo); **Ask before buying at the auction** (Trading → General, or the switch inside the confirmation) turns the question off so a click buys immediately, except lots taking bids and purchases the known balance cannot cover; auction-style lots point to the server view. Right-click still sets a price alert. My listings and Mail open the server's pages, Refresh walks again, F8 shows the server window. Reopening within 15 s reuses the last walk.
- Clicking the catalogue's own controls (search, sort, pager, price alert) no longer stops the background walk. The trading workspace opens again after its market/auction scan instead of leaving the auction window open, and the catalogue's close button returns to the game.
- Market screens use one pager that continues across server pages; market items show their unit price and 24-hour trend. Auction and market windows are compact by default, with a "Large auction and market windows" switch under Trading → General for GUI scale 2 on 1080p/1440p.
- Single player no longer sends automatic `/claims` and `/bal` requests to Horizon's own server, which only raised the unknown-command confirmation.
- Explored map no longer turns blurry when zoomed out (past about 200 m on the scale bar). Wide views used one averaged colour per chunk once more than 18 saved regions were visible; they now sample shaded per-region overviews at 2, 4 or 8 blocks per texel, built on the map worker within a 40 ms budget per redraw (centre first, chunk colours as placeholders until done), kept in memory up to 32 MB and updated as terrain is explored. Saved map files are unchanged.
- Added regression coverage for navigation, settings reachability, modal geometry, language choices, detail scrolling and Baritone footer separation. Offline layout previews are not in-game screenshots; live SMP interaction requires separate verification.

## 0.39.3

- Routing for every Baritone task (walk, follow, mining, tunnel, bridge, farm, drain, schematics): steps across corners when both sides of the corner are open, so open ground is crossed diagonally instead of in a staircase.
- Partial blocks are judged by their real shape instead of being obstacles: up to 0.6 high (bottom slab, carpet, bed, snow layer, stonecutter) is stepped over without a jump; about a block high and covering nearly the whole cell (stairs, top slab, chest, composter, soul sand, cauldron, hopper) is stood on; fences, walls, panes, bars and fence gates are a block and a half high and never stood on.
- Wooden doors and fence gates on a route are opened by hand when reached (the walker stops, aims and clicks, up to five tries) and the ones it opened are closed behind it; iron doors are not. Ladders and vines are climbed up (jump key) and down, and left at the top onto what they lean on.
- Far walks: each leg ends on the ground nearest to the height the walk is heading for, not on the highest block in the column, which led bots onto roofs and trees above the farm. Partial routes favour the goal's height too.
- Wide search: a goal more than 24 blocks off or more than three blocks higher or lower is planned over 96 blocks around (up to 150,000 cells, 0.7 s on the planner thread) instead of 32, so a second floor whose only way down is a slope forty blocks away is planned in one go. Far walks take legs of up to 72 blocks.
- Remembered routes: a walk that arrives (to the farm, a storage, the safe spot) is kept as the cells it went through, per world, up to 32 routes; a later walk between the same places that starts near the route follows it point by point instead of searching again, in either direction. If the remembered way is blocked, it plans afresh.
- Walking like a person, for every task: the head turns toward where the walk goes (a few blocks ahead along the route, a little down, with a slight sway), easing in at up to 22 degrees a tick, so corners are taken in a curve; a way on that lies behind is turned to first instead of being walked to backwards or sideways; between two plans (a leg ends, a route is planned again) the walker keeps going straight for up to half a second when the cell ahead is firm instead of freezing. Aiming at a door, a chest, a crop or a block to mine turns the head over a few ticks too, instead of snapping to it.
- Mining, tall trees: a log inside its crown counts as reachable (the leaves are cut on the way); a 2x2 trunk is also cut from inside, standing under the logs; and when the rest of a tall trunk hangs more than five blocks up with nowhere to stand, the miner builds a column of dirt, netherrack or cobblestone under itself up to four blocks under the lowest log, cuts what it reaches, and digs the column away again from the top. Before, a big spruce stopped at "Finding ore…" once its lower logs were cut.
- Human look switch (Experiments → Helpers, on by default). Moving the mouse lends the camera to the player for three seconds after it stops, without pausing the task; then the bot looks where it goes again.
- Tunnel, bridge and drain move the way the walker does: they turn the head toward where they go and turn round instead of walking backwards (only fine positioning on an edge may step back or aside). Placing a block turns the head to it over a few ticks before the exact aim, in every task (bridge, tunnel floor, drain, schematics, sowing).
- In the water, every task swims: jump held to stay at the surface, toward the nearest dry ground, head turned that way; a tunnel or bridge job waits on dry ground instead of pausing. Lava stays a hazard the planner walks around.
- Mining: the column under the miner is built from any plain building block, earth and stone first and the mined block too (the same tool takes it down), and the right tool is taken to dig it away.
- Mining any block: a new "Own block" tile and button on the Mining tab. Aim at any block of the world and press the button to add its kind (again to take it out, at nothing to clear the list, up to 16 kinds, kept in the settings); the tile then mines all of them. A "Prismarine" tile mines prismarine, prismarine bricks, dark prismarine, sea lanterns and sponges.
- Mining under water: blocks with water beside them are targets (water no longer counts as a hazard beside a block; lava still does). The miner swims to the block (up with jump, down with sneak, head turned to it), holds still once it is in reach and mines it. When the air runs low (under 90 of 300) it swims straight up and waits at the surface until it is full again, then dives back. With Water Breathing (a potion of 3 or 8 minutes, or Conduit Power) it does not go up at all; and in the water during any task, when Water Breathing is missing or has under ten seconds left, a potion of Water Breathing from the inventory is drunk (into the hand, then back to the slot that was held), so the bot does not need to surface. The glass bottles drunk potions leave behind (one per slot) are put together into one stack while a task runs.
- Mining with shulker boxes: when the inventory fills up and a shulker box with room is carried, it is put down beside the miner, filled with what was mined, broken with the right tool and picked up again, and mining goes on where it was; without one, the storage container is used as before.
- Farm: "Levels: flat / ±2 / ±3 / ±4 / ±6 / ±8" for fields on several levels; beds that far above or below the start belong to the field (flat: one block of unevenness). The composter is looked for by the containers first, then by the field.
- Trips to the safe spot and back to the beds may break blocks and bridge gaps when there is no way on foot, like every other walk.
- Schematic previews: the preview key on the Schematics tab places the chosen file as a hologram in the world (its box, and near the player every block still to be placed in blue and every block standing there wrongly in red; what is built is not drawn). Previews are kept per world in the settings across sessions, several per world, listed on the Schematics tab with Show/Hide and Delete; clicking one selects it. The selected one is moved and turned with keys while a panel on the screen shows its file, coordinates, turn and the keys: arrow keys move it with the camera (forward, back, left, right), Page Up raises it (with Shift lowers it), Home turns it a quarter, End moves it to the player, Insert shows or hides it, Delete removes it (all rebindable in Options → Mods). Start builds the selected preview as it stands; stopping the bot leaves the preview in place.
- Schematics: a running build is kept in the settings (server, file, origin, rotation) until it is finished or stopped with the stop key, and is loaded and carried on again after a server restart or a restart of the game (placed blocks are skipped).
- A far walk no longer goes back and forth: a leg that would end where the leg before the last one ended is skipped for another direction.
- Farm: the start is remembered with its height. A bot above the field (on a roof, a tree) no longer counts as being at the beds; it walks back down. Dropped items are only chased at the field's level.
- Farm: with several crops selected the field is shared fairly (two: halves, three: thirds, four: the four corners of the square), each part sown with its own crop; thin lines on the ground show the parts. Before, the first crop with seeds at hand took every empty bed.
- Farm menu: under the container buttons the menu lists what each is bound to, with coordinates (harvest, seeds, meal, safe spot, composter), and each bound block has a coloured frame in the world (orange, green, white, blue, brown).
- Farm: a meal or seeds container found empty is not visited again for 15 minutes; the farm sows, harvests and idles as usual meanwhile instead of walking to the empty chest every minute.
- Farm: composter. With bone meal on and a composter within the field or eight blocks around, spare wheat and beetroot seeds go into it while the meal stock is under 64, and the bone meal it makes is taken out and picked up. When meal runs out and no seeds are spare, two stacks are fetched from the seeds container to compost.
- Drops: one rule for every task, in the shared planner. Three blocks are always stepped off (no damage). When nothing else leads down (a roof, a cliff above the farm) a longer drop is taken if its fall damage is at most three points and leaves more than ten: six blocks without protection. Feather Falling (three a level) and Protection (one a level) on the armour cut the damage by 4 % a point (at most 80 %), so Feather Falling IV boots allow eight blocks and full protection twelve. Each block beyond three costs as much as four steps, so stairs or a slope nearby are taken first. Eating on its own makes up the points.
- Wooden trapdoors: walked over when shut on the floor; opened when they are a hatch at head height, shut at the top of their cell, or in the way of a climb up or down a ladder; passed when open; closed again behind like doors. Iron trapdoors are not opened. The cell over the top of a ladder holds the body, so a hatch over a ladder shaft is climbed through.
- Farm: every farmland block of the field is remembered; one trampled to dirt (a jump, a fall, a mob) is tilled again with any hoe in the inventory and sown on the next look.
- Farm: a hungry farmer (food bar at seven shanks or less) with nothing to eat bakes up to three loaves of bread from three wheat each at a crafting table within eight blocks; eating on its own then eats them.
- Farm: the harvest is taken away when the field is idle, when two slots or fewer are free, when twelve stacks have gathered, or when three or more have waited four minutes; not only when the inventory is full, and not after every crop.

## 0.39.2

- Farm: on the way to unload, a bot that carries wheat looks for a crafting table nearby (eight blocks, twice a second). If it finds one it goes there first and crafts hay bales, then carries on with the unload; if not, the wheat goes into the container as it is. A table that cannot be used is not tried again for 90 seconds, so it never holds the unload back.
- Farm: **Auto sell**, a switch on the Farm tab (off by default). When the harvest container is full (the unload trip moves nothing any more), the bot sells the harvest instead of giving up: each stack of what the chosen crops yield (harvest and hay bales, never seeds) is swapped into the selected hotbar slot and `/sell hand` is sent, one stack after another, until none is left. The market pays for crops, so a full chest no longer stops the income. If a stack does not shrink after three commands (no such command, nothing is bought), the selling stops with a message and starts again after the next failed unload. Selling needs chat commands enabled in the chat settings.

## 0.39.1

- Farm: the spare seeds now reach the seeds container. The unload trip to the harvest container reset the "unload" flag, so the follow-up trip to the seeds container only happened once three or fewer inventory slots were free, which a few stacks of seeds never cause. The flag stays set after the harvest trip when seeds are left, so the seeds trip follows it.
- Farm: hay bales. When wheat is farmed and a crafting table stands within eight blocks of the bot, a stack of nine or more wheat is crafted into hay bales before the unload (the table is opened like a container, wheat goes one per cell into the 3x3 grid, up to four bales a round, shift-click on the result), and the bales go to the harvest container with the rest. There is no switch for it; without a table nothing changes.

## 0.39.0

- A bot task picks itself up again after the server restarts and the client reconnects. The last task you start (walk to a point or a waypoint, follow a player, mining, tunnel, bridge, farm, drain) is remembered. If it is still running when the connection goes (or was running in the last five seconds, since a lost connection pauses it a moment before the reset), it is marked, and once you are back on the same server, in the world and with the chunks around you loaded for six seconds, it is started again as if you had pressed Start. It tries every five seconds, up to six times, and gives up after fifteen minutes. A task you stop yourself (Stop), one that had finished and one that was only a preview do not come back; a different server leaves it waiting. A switch "Auto Resume: on/off" in Experiments > Helpers turns it off (on by default).
- Schematic builds are not resumed (they need the file loaded again).
- Farm: three containers instead of one: **Harvest**, **Seeds** and **Meal** (bone meal), set from three buttons to the right of the crop icons (aim at a chest, barrel or shulker box and press; press elsewhere to clear). Without a seeds container everything goes to the harvest one, as before.
- Farm: carrots and potatoes are both a seed and a crop, so after a harvest each stack beyond the one kept for replanting goes to whichever of the harvest and the seeds container has had less so far: about half and half. Wheat goes to the harvest container, its seeds to the seeds container.
- Farm: bone meal. With "Bone meal: on" (a new switch on the Farm tab), when nothing is ripe or empty the farm feeds the crops that are still growing: it holds the bone meal and clicks the crop, up to eight doses until it ripens, then goes on. It fetches meal from its container when the stock is under eight.
- Farm: bone blocks. If the Meal container holds bone blocks, the farm takes the stack it needs (never more than 64 blocks) and crafts bone meal in the inventory (one block makes nine; never more than 64 meal), so the meal container can hold blocks to save room.
- Farm: a safe point you set. A fourth button beside the containers, "Spot": stand where you want the idle farm to wait (a nook, behind a wall) and press it; pressed again at the same place it is cleared. After six seconds with nothing to do (waiting for crops, no seeds, no light) the farm walks to the point and waits there; the next ripe or empty bed, or a crop to feed, sends it back. With no point set the farm stays where it is.
- Farm and mining: a container 80 or 800 blocks away is reached, and the way back. The planner only sees 32 blocks around its start, so a walk to a farther goal is now taken in legs of up to 24 blocks, each ending on a standable cell toward the goal. A leg that has no way (a cliff, a river, a wall) is tried toward another end (turned 35, 70 or 110 degrees to either side, then at a shorter reach of 14 blocks) before the walk gives up, and the legs have a budget so that it cannot go round in circles. The time allowed for a storage trip grows with its length (two blocks a second, at least 90 seconds). This is why the farm stood still after a trip to a distant storage: the way back to the beds was longer than the planner can see. It helps the mining storage trips too.
- Farm: Pause and Start again no longer ends in "Idle" with a blank reason while crops are ripe. The old target, the idle flag, a pending trip and the walk home are cleared, and the first look at the beds comes at once.
- Walking: a player who touches or walks past the bot no longer holds it for a couple of seconds. After a few ticks without progress with a body (a player, a mob) within a block, it steps away from it instead of pushing into it, and the stall does not count as stuck; being shoved more than 2.6 blocks off the route plans the route again from where it stands (before it paused the walk); only a jump of eight blocks or more (a teleport) is still a pause. A walker that makes no progress (it was stuck on a half block) now jumps every half second and then steps aside, instead of pushing on until it counts as stuck.
- New tests: the carrot/potato split, the bone meal and bone block plan and the crafting amount, the ends of a leg, a shove off the route, jumping and stepping aside when there is no progress.
- Not verified in game.

## 0.38.3

- Auto Click, in Experiments > Helpers: presses a mouse button again and again at a pace you choose. A switch ("Auto Click: on/off"), the button (left or right, "Button: left"/"right") and the rate (1, 2, 3, 4, 5, 6, 8, 10, 12, 15 or 20 clicks a second; the last one holds the button down). It works while you play by hand: with a screen open (inventory, chat, menu) or a task running (walking, mining, a build, the farm, drain) it does nothing, and it presses on top of whatever you hold yourself. It is applied last, after the tasks have read the buttons, so its presses are not taken for you taking the wheel. A key can switch it too: "DraimHorizons: auto click" in Controls, unbound until you bind one. The press count follows the rate whatever the frame rate (tested at 4, 7 and 16 ms frames); a stall is not paid back with a burst. Pure pace logic in `autoclick.rs` with tests.
- Drain: falling into the water swims back to shore again. A regression from 0.35: when the bot hung over the edge to place a block and slipped off, the first tick in the air (not on the ground yet) paused the whole drain job, so by the time it was in the water the swim-back found no running job. Slipping off the edge no longer pauses a drain job, and the swim-back also takes the player out of the water when a drain job is paused.
- Not verified in game.

## 0.38.2

- Mining no longer goes idle when the player stands where the planner sees no floor: on an edge with the middle of the body over a gap, in the air after a jump or a fall, at the lip of a pit. The planner refused to start from such a spot, so every route read "no route" (31 of 31 in the screenshot). It now plans from the nearest place that can be stood on: the cell itself, one up, down to the three-block drop limit, then the four neighbours. The real position is still the one the answer is checked against. This covers the mining search, the dig route and the walk.
- New test for the start finder (flat ground, a jump, an edge, nothing firm anywhere).
- Not verified in game.

## 0.38.1

- Mining with nothing open around: standing in sandstone with sand overhead, the planner digs a stair up through the rock to the sand. A new test pins it (sand seven blocks up, rock everywhere else: a route of at least five steps that breaks blocks).
- Mining no longer stops for good after a fixed number of dug routes: the budget (24 routes, 3 failures) now counts only those without a mined block in between, and a confirmed break resets it. A long job in a desert, which needs many routes one after the other, goes on; a route that keeps failing still ends it.
- After a storage trip the miner walks back to where it stopped before it goes on (0.38.0), and the farm walks back to its beds when it is far from them (0.36.1), so a distant storage is not a problem for either.
- Not verified in game.

## 0.38.0

- Mining has a storage, like the farm: a chest, barrel or shulker box set from the Mining tab ("Storage: ..." under the targets; aim at the container and press it, press again elsewhere to clear). It is the same storage the farm uses.
- When the inventory is full (every slot taken and every stack of the mined kind at its limit), the miner no longer just waits: it walks to the storage (a spot within reach with a clear line to it, another spot if the chest is hidden from the first), opens it, shift-clicks everything it does not need across and walks back to where it stopped, then goes on mining by itself. It keeps tools and armour (anything that wears), food, a totem and one stack of the mined block to build with; the rest, sand and gravel included, goes into the container.
- If the container is full or cannot be reached, the miner stands idle ("Idle: free an inventory slot") and tries again after one to two minutes. Without a storage set, nothing changes.
- The walk to the storage starts the navigator over, which would drop the mining job; the job is put aside for the trip and put back after it.
- New pure `deposit_mined` plan in `farm_storage.rs` with a test.
- Not verified in game.

## 0.37.13

- Walking: the route planner now steps off drops of up to three blocks (three blocks cost no health); before it only managed one. Dunes and pits are full of drops of two and three blocks, so on a ridge between pits every walk ended at once: "seen/open 131/65, no route 32" while sand lay all around. This also helps every other walking task. The longer drops are refused as before.
- Mining: before any search, a block of the kind within reach (4.2 blocks of the eye) and in plain sight is dug at once from where the player stands. No route is needed for it, and none can exist on a ridge. Walking, and digging a way, come only when nothing is in reach.
- New tests: a walk down a three-block drop to the sand; the planner refuses drops over three blocks as before.
- Not verified in game.

## 0.37.12

- Mining: "seen: 483, unsafe 32/0/0" meant that the 32 nearest blocks of sand were all buried (the ones under the player's feet), so none could be mined from outside and the open ones farther away were never looked at. The search now looks only at blocks with an open side (the buried ones are dug to by the route planner) and counts how many it saw and how many are open: "Finding ore… · seen/open: 483/57 · ...".
- Mining digs a way when it cannot walk: the "dig and place blocks to get there" route is allowed with any digging tool in the inventory (the right one is taken for each block) instead of only with a pickaxe and a free slot, so a buried or unreachable block is reached by breaking through and building up, as the tunnel and the bridge do.
- "Inventory full" for mining now means that every slot is taken and every stack of the mined kind is at its limit: sand laid one by one across the inventory still has room, so the miner goes on picking it up. The same rule applies when a mining job is started or resumed.
- Not verified in game.

## 0.37.11

- Mining goes on block after block: right after a break is confirmed, the job looks for the next block of the chosen kind that is within reach (4.2 blocks of the eye), in plain sight and safe to break, takes the one nearest to the block just broken (the next of a vein, the next of a column of sand, the next log) and hits it at once, with no stop to pick up drops, no search and no step. Only when nothing is left in reach does it pick up the drops around and search for the next place, as before. In a desert this means sand is dug without a pause for as long as there is sand within reach, then the player walks on to the next spot.
- Targets that sight does not confirm are not chained: the existing check (aim, the block really under the crosshair, grass and leaves cleared) still decides, and a block that cannot be hit is left and another is taken.
- New pure `next_in_reach` in `mining.rs` with a test.
- Not verified in game.

## 0.37.10

- Mining sand and gravel (a desert): the search threw out any block with sand or gravel above it, and in a desert or under a dune wall that is nearly every block, so it found nothing and sat on "Finding ore… 0". Sand and gravel are now mined with more of the same above them (the block above only drops into the gap); other ore with a falling block above it is still left alone. Digging to buried sand or gravel goes through more of it.
- The search looks at the blocks next to the player first (cubes of 3, 6, 10 and 16 blocks), looks at up to 32 candidates, and a slow scan keeps what it found instead of giving up with nothing.
- When blocks of the chosen kind are around but none can be mined, the status line says why: "Finding ore… · seen: 41 · unsafe/no footing/no route: 0/3/38". If it ever stays at "Finding ore…" again, those three numbers say which step to fix.
- New test: sand in a desert, in a dune wall, and ore with a falling block above it.
- Not verified in game.

## 0.37.9

- /shop is redirected to /market: when you type /shop (or click it in chat), the mod runs /market instead, so the one Market view and its prices are used. Typed with arguments (/shop something) it goes to the server unchanged. The menu title "Shop" / "Магазин" is still read as the Market as in 0.37.8.
- Not verified in game.

## 0.37.8

- /shop is the same menu as /market on the server: a menu titled "Shop" or "Магазин" is now read and shown as the Market (the custom Market view, prices and the hover note) the way "Market" is. The mod still asks for the market with /market itself.
- Not verified in game (the title the server gives /shop was assumed to be "Shop" or "Market").

## 0.37.7

- Waypoints tab: the list used the old 96 px rail width, so its "World" bar and rows slid under the rail; it now uses the shared rail width and starts on the same left edge as the title.
- Waypoint editor and the quick waypoint (X): a new pop-up on the shared pop-up frame (shadow, thin border, icon and title over a rule). Every field has a caption above it (Name, Type, Colour (HEX), Coordinates); the colour swatches are bigger and the chosen one is ringed; X, Y and Z are three equal boxes with the letter over each, and the world's name is on the right. Coordinates are whole blocks ("-1898"), not "-1897.59938...".
- Appearance pop-up (Settings > General): the same frame, the title and the line under it no longer overlap, and the on/off rows are real switches.
- Every button whose caption is "Name: on/off" and wide enough (120 px) is drawn with a switch in any window that uses the shared button, not only in the J menu; the match is case-insensitive.
- Coordinates under the minimap: dim axis letters with bright values, in a chip with the accent stripe. In the Nether a second row gives the overworld position (x and z times 8), with a red "Nether" and a green "Overworld" tag.
- Not verified in game.

## 0.37.6

- Shulker box tooltip: only the name and the grid of items now. The game's own list of the contents ("6 x Iron Ingot ... and 20 more...") is gone, since the grid shows the same thing. Lore that is not that list stays. The tooltip is drawn by the mod in the game's own tooltip style (box, text and the dye colour) for a shulker box that holds something; empty boxes and every other item keep the plain game tooltip. Recipe book and trading hovers still show the game's list.
- Not verified in game.

## 0.37.5

- J menu shell, rebuilt on one grid: the rail is drawn as often as it is laid out (the selected tab no longer sticks out past the rail, a regression of 0.37.2: the rail background stayed 96 px while the buttons were 112), the window has rounded corners, a soft shadow and a thin border, the rail is an inset plate, and the line about the tab sits under the title on the same left edge.
- Market item page: the figures of the item (1 h, 24 h, volume, base price) are tiles with a green or red stripe for up and down, in two or three columns instead of loose lines; "coins" is translated to "монет" everywhere in the Market text.
- Auction lot page: a lot's "#7833 1 Wooden Pickaxe" subtitle reads "Lot #7833 · ×1"; the duplicate Back button is gone (one button per kind).
- Translation: a failed translation service no longer writes a "[Translation] Service unavailable" line into the chat on every message; the translation button turns red for a minute and its tooltip says the original text was sent.
- Not verified in game.

## 0.37.4

- Auction lots (F8 view): a fixed-price lot card now shows the price per unit on the right in gold (green when it is within your favorite threshold), the lot price below it, and the seller with the time left (1d 20h) on the second line, instead of one long line cut off at the seller's name. Bidding lots keep the old card.
- Auction: a sort button next to the search field cycles the order of the page: the server's order, unit price (cheapest first), lot price (cheapest first). It sorts what the server shows on the current page.
- Not verified in game.

## 0.37.3

- Market and Auction windows (the F8 custom view): the search is a real input field with a magnifier icon, an accent outline while you type and a "Search by name…" hint when empty (it used to be a flat "Search:" button). The balance sits in a pill, a thin divider separates the header, and the two cramped bottom lines became one row: the status on the left and the "Standard view · F8" switch on the right. The page arrows moved down a little to make room.
- Not verified in game.

## 0.37.2

- Interface: every "Name: on/off" row in the J menu (the map, chat, HUD and TAB settings, the Helpers tab and so on) is now drawn as a name on the left and a real switch on the right (accent colour when on, grey when off) instead of "on"/"off" inside the text. Narrow buttons (under 120 px) keep the text. New pure `switch_label` in `ui_style.rs` with a test for both languages.
- Not verified in game.

## 0.37.1

- Interface, first step: the Economy window grows with the screen (up to 640 x 360 instead of 520 x 300), and its Overview shows balance, priced items and auction lots as three cards. Every tab and button that had no icon now has one (Auction, Market, Plan, Check hand, and the settings tabs General, Connection, Map, TAB, HUD, and the map sub-tabs), all from the Lucide set. The sidebar of the J menu is wider (112 instead of 96 px) so "Experiments" is no longer cut off.
- Not verified in game.

## 0.37.0

- New Experiments > Helpers tab (RU "Вспомогательные") with four switches, working while you play by hand, not only in tasks:
  - Auto Eat: eats on its own when the food bar is low (on by default, as before). It no longer needs a task to be running; by hand it waits while the attack or use button is held and gives way if one is pressed during a meal.
  - Auto Totem: when the off hand is empty (the totem was used), a totem from the inventory goes there.
  - Auto Fill: when the last item of a hotbar stack is used up, the same item from the inventory goes into the same slot (a block you build with, a tool that broke). Nothing is refilled behind an open screen, so a stack you move out by hand stays out.
  - Auto Tools: while you hold the attack button, the hotbar tool that fits the block under the crosshair is selected (axe for wood, pickaxe for stone, and so on); the held one stays if it fits. Tools only from the hotbar, bedrock and tasks are left alone.
  - Totem, Fill and Tools are off until turned on. All swaps are spaced 350 ms apart so the server answers each one.
- Not verified in game.

## 0.36.3

- Drain: faster filling. A column took about 0.8 s per block (a dropped block was waited for until it sank, then the next one went in). A cell that just received a falling block is now left alone for 450 ms and the next scan follows after 70 ms (was 800 and 120), and the wait-and-look poll is 50 ms. A pond should fill roughly twice as fast; the server still has to acknowledge every placement. If the server turns a placement down because the block has not sunk yet, the cell is retried later; tell me the timings if it does.
- Not verified in game.

## 0.36.2

- Drain: a block was placed too far away. The reach was measured to the middle of the cell, but the click lands on the face of the block under it, up to a block further, so the server could refuse it. A cell is now chosen only within 3.3 blocks of the eye (was 3.7) and a face is clicked only when the real click point is within 4.1 blocks; otherwise the player walks closer first. The same click limit applies to farm and schematic placements.
- Drain lines and grid: it stood on the line it had built and said "no firm block to click on at the edge" with cells left. A sand block counted as firm only after being watched for 1.5 s without a gap of a second, and a job that is waiting looks only every 1 to 2.5 s, so the count never got there. The count now restarts only when the cell was seen empty (or not looked at for 20 s), so the line it stands on is firm and it goes on along the line by itself.
- Not verified in game.

## 0.36.1

- Shulker box preview (like the ShulkerPeek mod; not a Baritone feature): hover a shulker box that holds something, in the inventory, a chest, the creative tabs, the recipe book or chat, and its tooltip shows the contents as the familiar 9x3 grid with the items and their counts under the name and lore. The tooltip takes the colour of the box's dye (cyan box, teal tooltip; a black box gets a neutral grey). Empty boxes keep the plain tooltip. It is drawn through the game's tooltip component and colour hooks, so it works in every screen that shows an item tooltip. A switch in J > Settings > General ("Shulker preview") turns it off; on by default. New pure `shulker_peek.rs` with tests.
- Farm: when the player is far from the beds, or the chunks they are in are not loaded, the field read as empty from a distance and the job went to "waiting for ripe crops". It now walks back to the beds first (status "walking back to the beds"); if there is no way back it idles and asks again instead of waiting for crops that are not there.
- Not verified in game.

## 0.36.0

- A task no longer pauses when you open the inventory, the chat, the mod's own menu or the map. Before, any open screen paused navigation, mining, tunnel, bridge, drain, farm and schematics (and a click inside the inventory counted as taking the wheel). Now walking goes on as usual (the movement hook is not stopped by a screen) and the jobs keep their state; the things the game does not take behind a screen (a hit, a placed block, a use click, eating) simply wait and carry on the moment the screen is closed. Escape's pause menu, the title screen, signs and books still pause, as does your own movement, jump, sneak or attack input.
- Not verified in game.

## 0.35.2

- Drain: "No firm block to click on at the edge" ended the job as finished-with-a-pause while water was still left. It no longer ends it: the job waits, keeps saying why ("no firm block to click on at the edge, waiting (stand on a block by the water)") and looks again every couple of seconds. Only when no water cell is left is it done.
- Drain: a sand or gravel block now counts as something to stand or hang on when it rests on a solid block that cannot fall (as before) or has stayed where it is for 1.5 s. The 0.35.0 rule (support only) could not tell that a sand line you had built was firm if nothing solid could be found below it, and then no cell had an anchor at all, which is what stopped the job at the very start.
- Not verified in game.

## 0.35.1

- Removed the instruction requiring Russian replies to the owner from AGENTS.md. Public README and artwork remain English.

## 0.35.0

- Idle mode everywhere: a job no longer stops because something is missing or went wrong; it stands idle, says why in the status line ("Idle: ...") and looks again, until you stop it yourself. Mining waits for a suitable tool or a free inventory slot, gives up a block that does not break after 30 s or that the server refuses three times and goes on to the next, and keeps asking the planner when it is slow. Tunnel and Bridge stopped for any reason except your own pause (no blocks, no floor, a chunk not loaded, protected or hazardous block, no face to place on, a server refusal, a timeout) wait 3 s and try again by themselves. Drain waits for sand or gravel, for a route to a cell, and leaves a cell it cannot place. Farm and schematics leave a refused cell for a while, wait for a route, a free slot or the blocks, and a trip to the storage that fails no longer pauses the job.
- A progress watchdog for Farm, Drain and schematics: a job that does nothing for 20 s without saying why (a cell it cannot place, a route it cannot walk) is shaken loose; the cell is left for 10 s and the status says "got stuck, looking for another target".
- Drain: the "stays on one column" rule could hold the bot on a column it could not reach for good, which looked like "it just stops" with the status still "Running". It now waits only for a block that has just sunk (under a second) and leaves any cell given up on.
- Drain: sand and gravel only count as something to stand or hang on when they rest on a solid block that cannot fall. A block dropped into the surface is solid for a moment and then sinks; the bot used to stand on, or hang over, such a block and fall into the water with it. Routes along a laid line, the edge hang and the swim back to dry ground use the same rule.
- Tunnel and mining: "Server refused the break" - the tool change had to reach the server before the first hit (the server works out the break time with the item it believes is in hand and refused a block the client broke too fast); now the slot change gets a tick first. A refused block is also broken again up to three times; an ore block refused three times in a row is left alone, a tunnel or dig route stops only after three.
- Not verified in game.

## 0.34.6

- Farm: the items a harvest drops (and anything else lying in or around the farm) are picked up. Between two crops the bot walks to the nearest item that is still on the ground within the farm's radius plus three blocks and waits for the pickup; an item it cannot reach or take is given up on after a few seconds. Before, a bed's drops stayed on the ground unless the bot happened to walk over them.
- Farm: beds at other heights are found. The scan looked at one layer only (the height the bot started at), so a raised bed or a terrace was invisible; it now looks from two blocks below the start to two above.
- Farm: when no route to a bed or to the storage chest exists, the bot no longer pauses the job. It first tries a second pass over the same spots that may break and place blocks to get there (only after the plain walking route failed everywhere), and if that fails too it idles ("no route to the bed, looking again" / "no route to the storage, carrying on with the crops") and tries again later.
- Not verified in game.

## 0.34.5

- Farm: it can jump again. Routes among the crops were kept level (no jumps) to spare the farmland, which also stopped the bot from climbing a raised bed to reach the crops in its middle. Jumping up onto farmland is harmless (only landing on it from a drop tramples it), so the farm walks normally, still without breaking or placing blocks on the way.
- Farm storage: a chest in sight of the farm bed was not opened because crops stood in the line of the aim ray. The click now tries the middle, the top and the four sides of the chest; the spots the bot walks to for it are limited to those with a clear line to the chest (checked block by block, plants count); and when nothing of the chest is in sight from where it stands, it moves to another spot (up to three tries) instead of clicking at the same place.
- Half blocks in passages: slabs, carpets, snow layers and pressure plates (anything at most half a block high) are walked through by Navigation and the farm instead of being obstacles, and stairs and top slabs count as blocks to climb. Tunnel and Bridge treat a half block as something solid to stand on or to break. The shape is read from the block's real outline, new pure `navigation::low_shape` and `classify_shape` with tests.
- Not verified in game.

## 0.34.4

- Tools: a tool is kept in reserve before it breaks, now in proportion to its durability (about half a percent: 10 points on a netherite tool, 7 on a diamond one, at least 3) instead of a flat 10, and a fresh tool (over a fifth of its durability left) is used before a worn one, so two pickaxes (hotbar and inventory) share the wear and the job only stops when every suitable one is nearly worn out.
- Mining and Tunnel: blocks that need no tool (dirt, sand, gravel, leaves) are broken by hand when none of the carried tools is the right kind for them, instead of stopping with "A suitable tool is required".
- Tunnel and Bridge: when no face of a neighbouring block can be clicked to place a floor block, other points of each face are tried (the middle, then four offsets and two corners) before giving up, and at the edge the job waits 1.5 s before stopping with "No face to place a block on", which was stopping it on a dropped item or a late block update.
- Not verified in game.

## 0.34.3

- Mining: blocks at the foot and the top of a tree (or any block hidden behind grass, ferns, flowers or leaves) were skipped for good, because the aim ray met the plant first and the miner took that for an unreachable block, so only the clear middle of a trunk was cut. Now it breaks the plant or leaf block in the way first (not counted as a mined block, at most six per block, never torches, crops or anything of value) and then goes back to the block it wanted.
- Mining: the standing spots reach one block further up a trunk (up to five blocks below the log).
- Not verified in game. Logs far above the ground still need climbing, which is not implemented.

## 0.34.2

- Drain: it now places only sand, red sand and gravel. Any other block (it used to fall back to the cheapest building block when no sand was carried) would have been left standing in the water; with none of the three in the inventory the job says "Sand or gravel is required".
- Drain: one column at a time. The bot stays on a column, dropping the next block as soon as the last one has sunk (about 0.8 s instead of 1.4 s), until its surface cell is solid, and only then moves to the nearest next column, instead of hopping between columns while each one sinks.
- Not verified in game.

## 0.34.1

- Farm: the way to the storage chest is no longer restricted to one level. Walking among the crops stays level (no jumping onto farmland), but a trip to the chest uses the normal route, which climbs steps and goes around obstacles, so a chest on another height or well away from the beds can be reached (long routes are planned in segments as chunks load). The route still never breaks or places blocks.
- Farm: harvesting used to reset the walking mode to the unrestricted one while a crop was being broken, which could let the bot jump or dig on the way; harvest routes are now level and never break or place blocks.
- Not verified in game.

## 0.34.0

- Drain patterns: the Drain tab has a **Pattern** button (fill, lines, grid) and a **Spacing** button (3 to 8). Lines lay a row of blocks on the water surface every N blocks along the x axis, starting with the row the player stands on; the grid adds columns, so the water is cut into squares (spacing 3 leaves 2x2 squares). One block per surface cell, taken from the inventory (a block that stays put is preferred over sand and gravel). The job grows along its own blocks: it plans a route over the solid cells already laid to the spot next to the next cell, walks out along them sneaking (so a one-wide line is never walked off), hangs over the edge and places. A cell with no such route is left for a few seconds and the job goes on. New pure `draining::in_pattern` and `draining::flat_path` with tests.
- Farm: waiting for ripe crops, for light or for seeds is shown as "Idle" and the job carries on by itself, instead of looking paused. Farm routes are level and never jump (jumping onto farmland tramples it).
- Not verified in game.

## 0.33.0

- Mining and Tunnel find tools on their own: a pickaxe, axe or shovel anywhere in the hotbar or inventory counts (before, only the tool already in hand did, so both reported "hold a tool"). The right one for the block is put in hand, swapped up from the inventory when needed, and the old slot is not touched afterwards.
- Mining no longer stops with "No reachable ore found": it keeps searching every couple of seconds while blocks load and the player moves.
- Auto-eat: while a task runs and the food bar is at 7 shanks or below, the best fitting safe food (no rotten flesh, spider eye, raw chicken, golden apples...) is taken from the hotbar or inventory, eaten, and the old slot restored. A switch beside the status line of every Baritone tab ("Eat: on/off") turns it off; on by default.
- Bridge: width 1-3 next to the length (the floor is laid column by column).
- Farm: several crops can be picked at once (the icons toggle; one always stays selected). Each ripe crop is harvested and seeds of any selected crop are planted. With no seeds on hand and none in the storage the job idles ("Idle: no seeds, waiting for crops to ripen") and goes on when crops ripen, instead of pausing. The storage deposit keeps a stack of seeds per selected crop.
- Farm and Drain: the two glowing corner cubes that looked like stray holograms are replaced by an outline of the working area on the ground and a cube on the block being worked on.
- Drain: when the player falls into the water together with the block, the job swims back to the nearest dry ground and carries on instead of pausing.
- Coming back to the window no longer pauses a task: the click that focuses the window, and keys still held, are ignored for 1.5 s.
- Not verified in game.

## 0.32.0

- Farm storage: a **Storage** button on the Farm tab takes the chest, trapped chest, barrel or shulker box under the crosshair as the farm's storage (aim at it, open the menu, press the button; aiming at anything else while one is set clears it). It is your container, not the nearest one, and is remembered for the current world. When the inventory is nearly full, or no ripe crops are left, the farm walks to the container, opens it, shift-clicks the harvest into it (keeping a stack of seeds for replanting) and closes it. When the seeds run out it takes up to two stacks of seeds from the container instead of stopping. A container that is full, that cannot be opened (three tries) or that holds no seeds ends the job with a message. New pure `farm_storage.rs` with tests; furnaces, hoppers and other non-storage containers are not accepted.
- Not compiled against the game's own server and not verified in game.

## 0.31.0

- horizon-baritone bridge removed: every Baritone tab runs on the built-in drivers. The `baritone_bridge` module, its hook wiring and the documentation section are gone.
- Mining: no block limit any more; pick what to farm and start/stop with the action keys. After each broken block the miner now walks to the items it dropped and waits for them to be picked up (items it cannot reach or take are given up on after a few seconds) before looking for the next block. The nearest block is always taken next, so a vein or a whole trunk is worked through; standing spots up to four blocks below a log let it reach high up a trunk. The status line shows the running count and "Collecting drops".
- Navigation: blocks with no collision (ferns, grass, flowers, saplings, crops, torches, rails, redstone parts) are walked through like air. A bridge no longer stops in a fern.
- Bridge and Tunnel: whatever stands in the way is broken (bridge included), falling blocks above no longer stop a tunnel, a slab or stair under the path counts as floor, and the pause reasons are specific (cannot break this block, no floor, no face to place on) instead of "check the passage". Only unbreakable blocks (bedrock, chests) still stop the job.
- Drain: far faster (a placement every ~0.1-0.2 s instead of ~0.4-1.9 s) and a cell that is refused or unreachable is skipped for a few seconds instead of stopping the whole task; the end message counts skipped cells.
- Farm: crops need light 9 or more (sky or block light), so in a dark cave the server refuses every seed. The farm now skips unlit cells and says "No light on the farmland: crops need a light source (level 9+)" instead of failing with "Server refused". Also: a seed placement was declared refused when the server's acknowledgement arrived before the block update, and the click could be made before the new hotbar slot reached the server. The slot change now gets one tick to arrive and the block is checked again for 0.9 s before "Server refused".
- Farm: the crop is picked from four item icons (wheat, carrot, potato, beetroot; the name is the tooltip) instead of a button that cycles through them.
- A running task keeps working when the window is minimised or loses focus: "pause when the window loses focus" is switched off in memory (never saved) while a task runs and restored afterwards.
- TAB: with 80 or more players the list is split into four columns.
- Not verified in game.

## 0.30.0

- Player list (TAB): compact and redrawn. Rows are 16 px instead of 22, cells 168 px instead of 230, so more players fit on screen and more columns open on a normal window. The "PLAYER / ms" header rows are gone; the title carries the online count and a coloured TPS badge. Ping is shown as four signal bars that fill with connection quality, with the milliseconds beside them when the cell is wide enough. Rounded rows, a thin accent line, smaller faces; friends keep the green tint, the check mark and the distance.
- Sidebar: the two plain text cards are now a header with an accent bar and icon rows: FPS (gauge), TPS (activity), Online (people), Playtime (clock), Balance (coins) and the richest players, with muted names, right-aligned coloured values (FPS and TPS turn green, amber or red) and zebra striping. Three new official Lucide icons (`gauge`, `activity`, `coins`) added through `tools/update_lucide.py`; existing icon geometry is unchanged.
- Existing settings (columns, opacity, TPS, ping, distance, sidebar scale, width, corner and opacity) keep working.
- Not verified in game; layout checked only by compiling the real client.

## 0.29.7

- Mining: the target grid shows item icons (diamond, ingots, redstone, logs, stone, …) instead of text chips. The name appears as a tooltip on hover, in Russian or English; the selected state is unchanged. Tiles are 22 px squares, so far more fit in a row and the grid pages less. New `mining::icon` with a test that every target has an icon.
- horizon-baritone bridge: when that mod is installed and on but does not accept the command (for example it is built for another Nightly), the tab now runs the built-in driver and says so in chat. Before, the tab stopped with "Baritone did not accept the command", which left Navigation, Mining, Tunnel, Farm and Schematics dead whenever the mod was outdated.
- Not compiled against the real client and not verified in game.

## 0.29.6

- Drain fix: with sand or gravel the first cell next to the shore was never filled ("Осушение: 0 · Нет доступной грани … луч прицела упирается в соседний блок"). The only block to click on was the shore's wall facing the water, which cannot be hit from inland: the aim ray meets the block's top first, and the walking spots exclude every cell next to water. The drain now walks over the edge of the shore block, sneaking (the same hang as when bridging), until that wall is in the ray, and places from there. Each cell gets at most 3.5 s for this before the next spot is tried. New pure `draining::edge_stand` with a test.
- Drain is a built-in driver and does not use the horizon-baritone bridge, so it does not depend on that mod being updated to the current Nightly.
- Not compiled against the real client and not verified in game: the view layer builds only in the native-client workflow, which was not run here.

## 0.29.5

- Bridge to horizon-baritone (luhnox/horizon-baritone, a native port of Baritone 1.21.4): when that mod is installed and on, Navigation, Mining, Tunnel (without Floor), Farm and unrotated Schematics hand their task to it as `goto` / `goal` / `follow player` / `mine` / `tunnel` / `farm` / `build` through Horizon's native command hook, and the action keys send `pause` / `resume` / `cancel`. A command no mod ran never reaches the server. Bridge, Drain, Floor and rotated schematics keep the built-in drivers. New pure module `baritone_bridge.rs` with tests.
- Mining: the target button became a grid of toggles, like the structure filters on the map. Several targets can be selected at once; the miner takes the nearest of any of them and uses the Ores overlay marks of every selected ore as hints. The grid pages on small panels.
- Schematics: the file button did nothing when the folder was empty. It now creates and opens the schematic folder in the system file manager (and copies the path); with files present it opens a list to pick from, with an entry to open the folder. The bottom button opens the folder too.
- Farm: seeds were aimed at a point above the farmland's 15/16-high top, so the ray went past it onto the next crop or block and nothing was sown. The aim now targets the real top face; when the client's dry run cannot model seed planting, the click is sent and the server's answer confirms the crop.
- Drain fix: water deeper than 12 blocks reported hundreds of cells "without support" and did nothing. With sand or gravel the bot now drops blocks into the surface cell beside a solid block, so any depth fills from the bottom; other blocks keep the bottom-up mode and report that deep water needs sand or gravel. The task ends after several empty scans instead of one, because a sinking block briefly leaves its cell empty.
- Not compiled locally beyond the pure modules; not verified in game.

## 0.29.4

- The Baritone action keys also work while the menu is open on a Baritone tab and no text field is focused (the game does not deliver keys to the mod while a screen is open). Start closes the menu and begins the task; errors are shown in the menu feedback.
- Baritone keys have defaults: Numpad 1 preview, 2 start/resume, 3 pause, 4 stop (changeable in Options > Mods), so a task can be started without first assigning keys. The idle status now says to press the Start key instead of "No destination".
- Mining can collect 13 more targets besides the ores: stone, cobblestone, dirt, sand, gravel, clay, wood, obsidian, glowstone, nether stone, sandstone, end stone, pumpkins and melons. A pickaxe, axe or shovel is accepted; tunnels and dig routes still require a pickaxe.
- Baritone mining messages ask for a suitable tool (pickaxe, axe or shovel) instead of only a pickaxe. Tunnels and dig routes still need a pickaxe.
- New workflow `auto-version.yml`: a same-repository pull request that leaves the version unchanged gets its patch version raised automatically, with a stub CHANGELOG entry and release note from the title (`tools/auto_version.py`, tested in `tools/tests`). Forks are not touched. Commits pushed with the workflow token do not start other workflows; the merge to main runs the full verification.
- Not compiled or tested in game yet beyond the pure modules and CI.

## 0.29.3

- Baritone > Navigation: coordinates are three separate X / Y / Z fields (pasting `x y z` fills all three). The Preview / Go / Resume / Stop buttons are removed from every Baritone tab; use the four configurable keys (preview, start/resume, pause, stop) in Options > Mods. Entered settings now survive closing and reopening the menu.
- Navigation no longer gets stuck: when no walkable route exists or the character stalls, it plans again with permission to break blocks and place a block under a gap, executes the route step by step, re-plans after every route and stops with a visible reason after a bounded number of failures. Vertical pillaring is not supported.
- Mining: uses the same ore table as the Ores experiment. Overlay marks are tried first, then loaded chunks are scanned (radius 24); buried ore is reached by a dug route.
- Tunnel and Bridge spend any suitable building block the player carries (hotbar, off hand or inventory), not a fixed list. Stone-like blocks go first. Shulker boxes, chests and other containers, redstone parts, workstations, TNT, slabs, stairs, ores, storage blocks of metals and gems, and anything that is not a plain solid cube are never placed; the check also uses the game's own block data.
- New Baritone > Drain tab: fills a pond from the bottom up within a radius of 3–12 with blocks from the inventory, sand and gravel included, only on cells that rest on something solid. Walks to the next cell when it is out of reach, stops when no supported cell remains and reports how many were left.
- Tunnel: looks ahead and keeps walking instead of working one block at a time. The vanilla 5-tick destroy delay still bounds the rate per block, even with Efficiency 5 and Haste 2.
- Bridge: no sneaking while walking onto confirmed blocks; blocks from the off hand and the inventory (moved into the hotbar) are used.
- Farm: seeds are found in any inventory area, standing spots are ordered so the aim ray does not hit neighbouring crops, and the status line shows why nothing was sown. The root cause of the old behaviour was not reproduced in game.
- View-layer code was not compiled locally; only the pure modules were tested. Compile the real client with the native-client workflow.

## 0.29.2

- Fix the build: pin `rust-toolchain.toml` to Rust 1.99.1 instead of 1.83.0. The crates use `edition = "2024"` and `rust-version = "1.95"`, which Rust 1.83 cannot parse, so a local `cargo build` through rustup failed before compiling anything.
- Align `.github/workflows/horizon-compatibility.yml` with `release.yml` and `docs/development.md`: install and use Rust 1.99.1 rather than 1.83.0.
- Fix `python3 tools/stage.py` failing with `pinned source hash mismatch: crates/horizon-client/src/game.rs`. The pin already targeted official Nightly `fdc87ae`, but the recorded `game.rs` hash still belonged to the previous Nightly `2ebf00a`, whose `game.rs` upstream has since split into several modules. Refresh it with `tools/compatibility.py --update`; the other nine pinned hashes already matched.
- Checked against `fdc87ae`: all four injection targets that live in `game.rs` still exist, and `screen_over_playing`, used by two adapters, moved to `game/pointer_capture.rs` as `pub(super)`, so it stays reachable from the injected modules. Applying the mixins and compiling the real client are still to be confirmed by CI.
- No runtime behavior, settings or data formats change. Keep the official Nightly pin and the legacy settings namespace.

## 0.29.1 (PR #14 review, unreleased)

- Register configurable Baritone start/resume, pause and stop keys in Horizon's Options > Mods page. Bindings are unassigned by default and use Horizon's existing persistence; ignore releases, obstructed gameplay, modifiers and conflicting gameplay/native-mod bindings. Starting an active job does not restart it.
- Reject action-plan steps beside unknown terrain, including adjacent support and overhead cells. Dig/Bridge routes remain diagnostic only: no unverified world edits or action routes are fed to walking input.
- Clear stale coordinate fallback and show a localized notice when a selected navigation player or waypoint disappears. Adapt the waypoint regression to explicit dropdown selection.
- Restore PR #14 verification, fix the previously failing waypoint test and Clippy errors, and format the author's new planner/UI code.
- Preserve the author's facing-based construction, default floor, compact controls, target dropdowns and bounded recovery. Keep the official Nightly 2ebf00a pin and legacy settings namespace.
- Remaining PR requirements: sequential server-confirmed Dig/Bridge execution, full permissions/tool/resource safety integration and live in-game end-to-end validation. This review build is not a completed autonomous action navigator.

## 0.28.1

- Chat translation no longer touches messages that are already in the target language. Translating into English, lines such as `im at spawn` were sent to the provider and shown back rewritten (`I'm at spawn`). They are now skipped before sending when the local detector identifies the target language, or when plain-ASCII text cannot be identified and the target is English, as before language selection existed.
- A provider result is discarded when the provider reports the text was already in the target language, or when only case, spacing or punctuation changed.
- An explicit **Input** / **Chat from** language is trusted, except that a source equal to the target is never translated. With a non-Latin source such as Russian, text containing none of that script (for example `yea i know`) is left alone instead of being forced through the provider as Russian and rewritten.
- Outgoing messages use the same rule, so an unnecessary translation no longer ends with a "service unavailable" notice.

## 0.28.0

- Add Baritone > Farm: choose wheat, carrots, potatoes or beetroot, radius 3–12, harvest limit or continuous operation, and optional replanting. Harvest only mature crops, count server-confirmed breaks, and plant empty farmland with seeds from the hotbar.
- Add Baritone > Schematics: import Sponge/WorldEdit .schem v2/v3 and Litematica .litematic v4–v7, including signed and multiple regions. Select integer XYZ origin and 0/90/180/270 rotation, preview up to 256 nearby block outlines, copy the material list, and build from hotbar items.
- Decode bounded GZip/NBT imports on an idle worker. Reject path traversal, oversized files/regions, malformed palettes and versions newer than the client. Ignore entities and block-entity NBT.
- Reuse normal movement, attack and use input. Check each dry placement against expected states and confirm all affected cells after the server acknowledgement; pause on conflicts, unavailable material, manual input, refusals or timeouts. Do not demolish occupied schematic cells.
- Keep farm routes level to avoid automatic jump instructions. Preserve pending acknowledgements across pause/resume, restore the original hotbar selection, and discard jobs/import results on account/world changes.
- Keep the official Nightly 2ebf00a pin and existing settings/data namespace.

## 0.27.0

- Add Baritone Tunnel and Bridge modes with cardinal direction, length, preview, pause/resume and stop. Tunnels support widths 1–3, heights 2–3 and optional floor filling.
- Clear tunnel sections from top to bottom using ordinary digging and server acknowledgements. Stop at fluids, unloaded terrain, falling blocks, containers, unbreakable blocks or unsuitable tools.
- Build a one-block-wide floor from suitable full blocks in the hotbar. Approach the edge while sneaking, validate the clicked support face and a dry placement preview, then wait for the server before walking onto the new floor.
- Restore the original hotbar slot after automatic placement while respecting manual slot changes. Keep pending confirmations through pause/resume and cancel construction on world/account changes.
- Keep the official Nightly 2ebf00a pin, existing navigation/following/ore mining and saved user data.

## 0.26.0

- Target the latest official Horizon Nightly 2026-11-07 source 2ebf00a, with refreshed source hashes and native validation.
- Add Baritone > Mining: choose an ore and a 1–64 block limit, preview or mine reachable exposed ore from loaded chunks. Use ordinary attack processing and count only server-confirmed block changes.
- Mining checks the held pickaxe, remaining durability, a free inventory slot, actual reach and entity obstruction. Avoid support under the player, adjacent fluids and falling blocks above the ore; stop on server rejection or timeout.

- Add an experimental native walking navigator in the Baritone tab: enter XYZ or select a waypoint in the current dimension, preview a route, start, pause, resume and stop.
- Calculate bounded A* segments on a background worker using snapshots of loaded server chunks. Render the remaining route and a localized HUD status with distance.
- Walk and jump up one full block using normal movement input. Avoid unknown terrain, hazardous blocks, unsupported shapes and drops greater than one block.
- Follow a nearby loaded player by UUID, maintain a short distance and replan as the player moves. Stop moving immediately when the target disappears; stop following after a 10-second loss and require Resume.
- Replan automatically when terrain changes or movement stalls, with at most three recovery attempts near one location. Wait for landing before planning another segment.
- Pause on manual movement and open screens. Cancel pending work and clear the destination on disconnect, dimension/account/world changes or mod disable.
- This is an independent Rust navigator, not the Java Baritone library. Block placement, tunneling, farming, schematics and flight are not included.

## 0.25.1

- Split experimental settings into Ores and Baritone tabs in Russian and English, including compact layouts.
- Preserve ore settings and the existing consent gate. Switching tabs never enables highlighting.
- Baritone is an informational placeholder; movement automation is not integrated in this build.

## 0.25.0

- Presence uses one-line, direction-colored Lucide status marks before the name. Normal joins/leaves are green/red; friends and important players use cyan/lavender.
- Add a saved Icon and name / Text presence setting. Text mode restores localized joined/left and first-visit labels.
- Merge PR #11: launcher bundle ID is draimhorizon; old settings/data remain under claim_borders. This is a manual reinstall migration, not an in-place launcher update; custom bindings and activation state may reset.
- Retain the official Nightly policy and verified 6560641 source; do not adopt the main snapshot from the older PR.

## 0.24.1

- Target the official Horizon Nightly 2026-11-07 source commit 6560641, instead of Horizon main.
- Resolve and check the published Nightly tag in the compatibility tool and release CI. Keep the tested full commit SHA and source hashes reproducible.
- Document the mandatory official Nightly policy in AGENTS.md; add regression checks for annotated tags, missing tags and avoiding a main fallback.

## 0.24.0

- Show X/Y/Z in one styled minimap coordinate strip; allow editing all three coordinates in the X waypoint editor.
- Use compact + / minus presence events while retaining their original server text.
- Include ordinary messages from friends and important players in the Friends chat view, without moving messages out of other tabs.
- Enable auto reconnect on first use, with a saved toggle, Horizon's countdown, cancellation and bounded backoff. Do not reconnect after manual exit or permanent access/authentication refusals.
- Use top settings tabs, centered language controls and a centered Experiments confirmation with Lucide warning/check icons and soft action colors.
- Require official Lucide UI and documentation icons in AGENTS.md.
- Refresh Horizon compatibility to 6cc93d1.

- Chat translation button is now a compact 39 px direction tag (for example `EN>RU`; `?` means auto-detected input) with no `:...` suffix. The chat input box starts right after it. Left click toggles outgoing translation; right click opens a full-screen **Translation languages** screen.
- Four independent choices — **Input** (language you write in, or Auto detect), **Output** (language sent), **Chat into** (language incoming chat is translated into) and **Chat from** (language incoming chat is written in, or Auto detect) — each from 20 common languages: English, Russian, Finnish, Polish, German, French, Spanish, Italian, Portuguese, Ukrainian, Dutch, Swedish, Danish, Czech, Turkish, Arabic, Hindi, Japanese, Korean, Chinese. An explicit Input or Chat from is sent to Google (`sl`) and DeepL (`source_lang`). Choosing **Chat from** fixes short messages that auto-detection skips; it also bypasses the common-languages filter.
- First start after the update keeps the previous behaviour instead of Auto: RU interface gives `RU>EN`, EN interface gives `EN>RU`, and received chat is translated into the interface language. The result is saved once; existing choices are never overwritten.
- **Auto-translate: common languages only** (on by default) skips text whose detected language is outside those 20, without a network request. The filter reuses the detector that already labels each chat line with its language badge (script plus common-word vocabulary), so what is skipped matches what you see; text it cannot identify is translated.
- The common-languages filter skips a line only when the language detector positively identifies an uncommon language (for example Greek, Hebrew or Thai script). Tiny words, typos, slang and mixed lines (for example `claim команда`) are translated instead of silently dropped.
- Translation into English no longer requires Cyrillic source text; all targets share one eligibility rule.
- Settings are stored atomically in `translation_preferences`; an invalid file is never overwritten, the screen shows an error and keeps your selection. Esc cancels, Enter saves, and the unsent chat draft and caret are preserved.
- Relay 1.3.0 accepts the 20 DeepL targets and an optional validated source language; older clients keep working, but the shared DeepL fallback needs this relay for non-RU/EN targets.

## 0.23.1

- Target current Horizon main c78187d; prevent release with a stale source pin.
- Use official Lucide outlines, a single-line DraimHorizon title and an icon-only settings button.
- Compact waypoint rows and delete own Seed Map waypoints with a double left click.
- Ask once for explicit consent before opening Experiments; declining keeps features unchanged.
- Launcher limitation: GitHub native mod rows still display the stable bundle ID; Horizon Launcher needs display-name support.

## 0.23.0

- Gray original-language badges appear after chat and private messages in normal and compact layouts. Provider detection refines the local estimate, and unknown text uses ??.
- README now explains each feature visually with instructions and real chat examples.
- Expanded AGENTS.md and added a synchronized major/minor/patch version manager. Every tracked change requires a version increment.

## 0.22.7

### English
- Seed Map searches wide views progressively in cached 1024-block tiles instead of dropping whole structure sets or stopping at 512 candidates. The 2 km landscape view is fully covered; progress is shown while new tiles load. POI clustering is world-aligned and type-specific, so panning does not arbitrarily swap a village for a mineshaft icon.

### Русский
- Seed Map последовательно ищет структуры в кешируемых областях по 1024 блока вместо пропуска целых наборов или остановки на 512 кандидатах. Широкий вид с линейкой 2 км покрывается полностью; во время загрузки новых областей показан прогресс. Группировка POI привязана к миру и типу структуры, поэтому перемещение карты не подменяет деревню значком шахты.

## 0.22.6

### English
- Seed Map: click an individual POI to mark it found and dim its icon; click again to undo. Marks persist locally per server/world, account, seed and dimension. Dragging still pans; zoom into clusters before marking individual locations.
- Chat wraps at spaces instead of splitting words that fit on a full line. Explicit newlines are preserved; oversized words/URLs retain a character-wrapping fallback to avoid clipping.
- Localize live claim-list dimensions and observed-owner labels on the claims screen and map; waypoint dimension labels also follow the RU/EN switch. Owner and reporter names remain unchanged.
- Preserve leading colons in chat messages such as `:3` and `:`; repeat filtering no longer merges them with messages lacking those colons.
- Settings → Chat → Appearance: **Compact messages** reduces card padding and gaps without changing font size or multiline spacing. The setting persists; normal spacing remains the default.
- Fullscreen claim fills, outlines and the chunk grid are drawn independently of terrain. Borders retain screen-pixel thickness during fractional panning and in wide viewports.
- Terrain shading reads neighbouring region heights, removing artificial lines on continuous slopes at 256-block boundaries.
- A world-aligned, buffered terrain image is reused during small drags; unchanged results no longer trigger full texture uploads. The buffer preserves the previous visible texel density.
- Views exceeding the detailed-region cache use existing chunk overviews instead of repeatedly decoding and evicting the visible regions. Distant terrain is therefore coarser; saved exploration and its file format are unchanged.

### Русский
- Seed Map: щелчок по отдельной структуре отмечает её найденной и затемняет значок; повторный щелчок снимает отметку. Отметки сохраняются локально отдельно для сервера/мира, аккаунта, сида и измерения. Перетаскивание двигает карту; для отметки отдельной структуры в группе сначала приблизьте карту.
- Чат переносит текст по пробелам, не разрывая слова, помещающиеся в полную строку. Явные переводы строк сохраняются; слишком длинные слова и ссылки переносятся по символам, чтобы избежать обрезания.
- Названия измерений в списке приватов, подписи наблюдений в меню и на карте, а также измерения в метках учитывают переключатель RU/EN. Ники владельцев и наблюдателей не изменяются.
- Сохраняются начальные двоеточия в сообщениях чата, например `:3` и `:`; фильтр повторов больше не объединяет их с сообщениями без этих двоеточий.
- Настройки → Чат → Оформление: «Компактные сообщения» уменьшают вертикальные отступы карточек и промежутки между ними, не меняя размер шрифта и межстрочный интервал. Параметр сохраняется; прежний вид остаётся по умолчанию.
- Заливка приватов, контуры и сетка чанков полноэкранной карты рисуются отдельно от рельефа. Толщина контуров в экранных пикселях сохраняется при дробном смещении и в широких окнах.
- Затенение рельефа использует высоты соседних регионов, убирая искусственные линии на непрерывных склонах через каждые 256 блоков.
- При небольшом перетаскивании переиспользуется привязанный к миру снимок рельефа с запасом по краям; неизменённые результаты больше не загружают текстуру заново. Прежняя плотность видимых пикселей сохранена.
- Если видимая область превышает кеш подробных регионов, используются существующие обзоры чанков вместо постоянного чтения и вытеснения регионов. Дальний рельеф становится грубее; сохранённая карта и формат её файлов не изменены.

## 0.22.5

- Переключатель RU/EN теперь охватывает карту, Seed Map, экономику и торги, инструменты инвентаря, оформление, подсветку руд, окна телепортации и дополнительные подписи чата и relay.
- Описание мода и подписи клавиш в Options → Mods, а также предупреждения инвентаря и оформления обновляются при смене языка.

## 0.22.4

- Relay 1.2.0 поддерживает общий резерв DeepL. Оператор хранит API-ключ на сервере, а игроки используют токен приватного relay.
- Личный ключ DeepL можно сохранить и удалить в меню J → Настройки → Чат → DeepL.
- При сбое одного адреса Google мод использует доступный адрес. Подписи входов, выходов и первого визита переключаются между RU и EN локально.

## 0.22.3

- Меню J переключается между русским и английским. В английском режиме входящие переводятся на EN, исходящие на RU.
- DeepL используется как резерв для Google при наличии локального ключа.
- В «Друзья → Важные» можно сохранять и удалять правила по нику, включая офлайн-игроков.
- 3D-границы приватов выключены по умолчанию. Для включения используйте `/claimborders on` или настройки карты.

## 0.22.2

- Миникарта под крышей, в Незере и в режиме «Пещеры» обновляет срез по текущей высоте игрока с шагом в один блок. Рельеф берётся из загруженных чанков.

## 0.22.1

- `/pay` и другие команды с ником первым аргументом используют штатный выпадающий список Horizon: фильтрация по префиксу, Tab/Shift+Tab, стрелки, мышь и Escape. Имена берутся из текущего списка игроков; сумма перевода и текст сообщений не заменяются.
- Под миникартой дополнительно показана высота Y.
- Из скорборда, HUD, торговых карточек и настроек убраны отменённые дневные лимиты продаж. Старые нулевые/неизвестные лимиты больше не блокируют оценки и подтверждение продажи; проверки свежести цены, предмета, истории обратной продажи и явное подтверждение сохранены.
- Поиск и обычные кнопки сортировки инвентаря рисуются до переносимого предмета и его подсказки. Модальное редактирование сортировки остаётся поверх окна.
- Вместо нарисованных условных пиктограмм на карте и миникарте показываются настоящие головы: проекция частей baked-модели с текущей текстурой конкретного моба из атласа Horizon. Сохраняются форма головы, уши/морда и варианты текстур; ресурсы Minecraft в мод не включаются.

## 0.22.0

- Единые настройки открываются нижней шестерёнкой: основные, связь и друзья, карта/приваты, чат, торги, TAB и Scoreboard. Параметры TAB и Scoreboard отделены от торгов; прежняя вкладка «Опции» удалена.
- Баланс скорборда распознаёт сокращения k/M/B и обновляется в фоне без открытия Торгов. Остаток продаж запрашивается отдельно; при отсутствии серверных данных вместо «— / —» показывается пояснение. В SMP 0.33+ дневные лимиты продаж удалены; отсутствие ответа не считается нулевым или бесконечным лимитом.
- Друзья: заявки с галочкой и крестиком находятся в «С модом», без отдельной вкладки приглашений. Relay и Auto Trust перенесены в настройки, проценты HP убраны.
- Приваты: список известных действующих чанков, поиск по владельцу, фильтры своих/дружественных и чужих. Кеш чужих территорий остаётся последним известным снимком, а не гарантией текущего владения.
- Вкладка чата содержит перевод входящих и исходящих сообщений. Оформление, уведомления и антиспам перенесены в общие настройки; отдельной вкладки «Важные» нет. Эксперименты получили иконку.
- На карте и миникарте мобы показаны небольшими оригинальными иконками голов вместо квадратных точек. Фильтр типов на исследованной карте сохраняется между входами; категории и отдельные типы комбинируются.
- Метки: увеличенные карточки, цветная плитка иконки, отдельная строка координат и больше воздуха между действиями. Торги и серверные карточки стали компактнее.
- Seed Map: города Края без корабля и города с кораблём/элитрами выбираются независимо. Корабль определяется по реальным частям структуры генератора; прежний фильтр городов мигрирует на оба вида.
- Source pin Horizon остаётся f319701; после установки нужна пересборка нативных модов. Игровую проверку ресурсов, масштабов GUI и соответствия прогноза серверной генерации следует выполнить в клиенте.

## 0.21.1

- Исправлено переключение исследованной карты на Y-срез при изменении высоты и освещения. Поверхность теперь режим по умолчанию; старый «Авто» мигрирует в поверхность.
- Пещеры включаются вручную; сканирование и история используют одну каноническую высоту внутри 16-блочной полосы, без пересчёта при каждом изменении Y на блок.
- Поверхность другого измерения больше не подменяется случайным сохранённым пещерным слоем. Подсказка кнопки рельефа показывает текущий режим; пещерный режим подсвечивается.
- Сохранённая история не удаляется; отсутствующая поверхность заполняется при повторном посещении территории.

## 0.21.0

- Быстрые действия в списке друзей: выбрать игрока и нажать «Запрос ТП» или «Обмен» для `/tpa <ник>` и `/trade <ник>`. В компактном интерфейсе кнопка телепорта называется «ТП»; подсказки показывают команды.
- Доступность определяется присутствием на игровом сервере независимо от relay; перед отправкой повторно проверяются UUID и ник. Офлайн-игрокам и себе запросы не отправляются.
- После отправки меню закрывается; сервер управляет принятием запросов, телепортом и обменом. Действия дружбы и авто trust сохранены.

## 0.20.0

- Важные игроки видны во вкладке друзей с цветной звездой и подписью. Это не выдаёт статус взаимной дружбы и доступ к телеметрии.
- Локальная история современного чата: до 500 сообщений отдельно для каждого сервера и профиля, включая ЛС, исходный текст и готовый перевод. Архивные сообщения не создают непрочитанное, уведомления и повторный перевод.
- J → Эксперименты: разрешение подсветки руд, выбор типов и источника. По умолчанию запрещена; O переключает разрешённую подсветку, после входа в мир она всегда выключена.
- Режим загруженных чанков показывает данные клиента в ближайших 3×3 чанках; добытые блоки исчезают. Экспериментальный прогноз сида SMP рассчитывается в фоне для текущего чанка и рисуется разорванными рамками. До 256 ближайших меток в радиусе 128 блоков.
- Прогноз не учитывает добычу, серверные datapack, старую генерацию и изменения мира; точность совпадения руд с сервером требует игровой проверки. Переводчик не изменён.

## 0.19.0

- M открывает исследованную карту; полноэкранный интерфейс с компактными инструментами, вкладками измерений и плавным перемещением/масштабированием готового изображения.
- Цвета верхних текстур блоков текущего ресурс-пака, биомная окраска и усиленное затенение рельефа. Палитра готовится в фоне; сбор цветов ограничен 16 чанками за проход.
- Формат истории v2 сохраняет цвета поверхности; регионы v1 читаются и обновляются без потери исследования при повторном посещении.
- Seed Map показывает одно выбранное измерение. Вместо списка — поиск, категории и плитки фильтров с иконками предметов. Метки используют те же иконки, плотные группы имеют счётчик.
- Полный каталог 34 структур vanilla, включая все варианты, шахты, ископаемые Незера и руины троп. Поиск использует штатные правила размещения, частоты и исключения. Старые фильтры мигрируют.

## 0.18.0

- M открывает Seed Map с тремя независимыми панелями измерений; J — меню настроек. Прежняя стандартная пара мигрирует один раз; прочие пользовательские переназначения сохранены.
- Сид SMP -3292718948513116954, расчёт биомов Y64 и проверенных структур штатным генератором vanilla Java 26.3 в отменяемом фоновом потоке.
- Сохраняемые фильтры биомов, отдельных типов структур и Claims; координаты и подсказки при наведении.
- Приваты, игроки, метки и смерть сохраняются; исследованная карта доступна отдельной кнопкой.
- Независимый зум/перемещение панелей, ограниченный поиск при далёком масштабе, ошибки ресурсов без блокировки интерфейса.

## 0.17.0

- Карта показывает последнюю смерть по данным Horizon. Кнопка «Смерть» открывает её измерение и центрирует карту.
- Современный чат получил вкладки «ЛС», «Пати» и «Торги» со счётчиками непрочитанного. ЛС выделяются и переводятся, `/r` и `/reply` отвечают последнему отправителю. Tab подставляет онлайн-ник в `/tp`, `/msg` и `/trade`.
- Избранное аукциона сохраняет пороги за штуку для каждого сервера и подсвечивает подходящие лоты на открытой странице.
- Зум камеры на Z с колесом, плавным переходом и снижением чувствительности мыши.

## 0.16.0

- F8 и кнопка стандартного вида сохраняют выбор для всех страниц и следующих запусков; аукцион и Market настраиваются независимо. F8 работает и для возврата из стандартного вида.
- Серверные подтверждения выставления и продажи лотов выделяются цветом и закрепляются в блоке важных сообщений; обычный поток чата не вытесняет недавние уведомления.
- Совместимость обновлена до Horizon Nightly 2026-11-05 · `f319701` (native hooks API 409).

## 0.15.2

- Обновлена точная совместимость с Horizon Nightly 2026-11-04 · `67dad0d` вместо `f42ef42`; пересчитаны контрольные суммы исходников.
- horizon-mixins закреплён на `e8cd0aa`, как в лаунчере этого nightly; недоступная прежняя ревизия `10fdf8b` больше не нужна.
- Обновлена проверка настоящего клиента в CI и инструкция по пересборке.

## 0.14.0

- Единые полупрозрачные панели со скруглениями, мягкими тенями и спокойной палитрой для всех экранов мода.
- Контурные иконки навигации, действий, HUD и сортировки без дополнительных игровых ресурсов.
- Плавное появление окон/карточек и подсветка наведения/выбора; интерактивные области остаются на месте.
- Общие настройки оформления на Ctrl+, и через шестерёнку: фон, акцент, эффекты, тени, контраст; предпросмотр, отмена и сохранение.
- Более понятные заголовки и пояснения; локализованные названия обычных предметов в торговле и поиск по кириллице.
- Новые проверки геометрии, анимаций и настроек; прежние данные и pins Horizon/relay совместимы.

## 0.13.0

- Открытие опорного хранилища сквозь рамки, светящиеся рамки и таблички; Shift сохраняет обычное действие, отдельные переключатели.
- Сортировка основных 27 слотов инвентаря и обычных хранилищ, включая шалкеры, воронки, раздатчики, выбрасыватели и грузовые слоты животных. Хотбар, экипировка и служебные слоты исключены.
- Вертикальные кнопки S/F/R/T у обеих областей: сортировка, дополнение стаков, пополнение имеющихся видов, перенос.
- Порядок по ID, имени и количеству; строки/столбцы; разовый режим через Shift/Ctrl/Alt + СКМ.
- Редактор Ctrl+O/E: исключения слотов, видимость, включение, смещения, шаблоны, сброс и отмена.
- Защита виртуальных серверных окон и торговых меню; проверка каждой перестановки штатным движком меню перед отправкой обычных кликов.
- Сохраняется точная совместимость с Horizon f42ef42 и relay 1.1.0.

## 0.12.0

- Совместимость с Horizon f42ef42, новые контрольные суммы точного исходного commit.
- Зафиксировано исправление horizon-mixins из PR #25 для встроенных атрибутов Rust в новом клиенте.
- Изолированный remote workflow: тесты, clippy, стадирование, регрессии инструмента, настоящая компиляция клиента и валидатор пакета.
- Совместимые прежние настройки, ID мода и relay 1.1.0.

## 0.11.0

- TPS в sidebar и Tab: сглаженная оценка по серверным пакетам времени, состояния ожидания/паузы, переключатели отображения.

- Исправлены реальные ответы `/worth` с запятой, дробными ценами, односторонней торговлей и неторгуемыми товарами; автоматические ответы скрываются до штатного и кастомного чата.
- Исправлен голод опроса большого списка товаров; опрос работает только при открытом торговом UI, неподдерживаемые товары исключаются до ручной перепроверки.
- Торги на B: компактное окно, без sidebar, сортировка AH, полноценные условные расчёты за весь лот и по остаткам лимитов. Маленькие подсказки вне инвентаря вместо полосы на весь экран.
- Все налоги удалены из модели, настроек и интерфейса; старые значения больше не восстанавливаются.
- Новый прозрачный Tab с тремя колонками и читаемым пингом; новый sidebar с финансовыми блоками и понятным остатком дневного лимита, без дублирующего HUD.
- Наблюдения чужих приватов через `/claim info`: сохранение, общий обмен, снятие устаревшей отметки при подтверждённом свободном чанке, красные границы и клетки на картах, без требования мода/дружбы у владельца.

## 0.10.0

- DraimHorizons: новое публичное название и имена релизных архивов, совместимый прежний ID и конфигурация.
- Экономика: наблюдаемые цены, история, Market/AH, ручной безопасный обход страниц, целая стоимость лота, лимиты, cooldown покупок, условные оценки прибыли и подтверждаемая продажа руки.
- TAXES отключены: нулевые Market/VAT по умолчанию, старые счета игнорируются, отдельный учёт неизвестной комиссии объявления.
- Расширенные настройки экономики, HUD и серверных подсказок; свои sidebar/Tab с переключателями, друзьями, пингом и страницами.
- Автоматический trust взаимным друзьям с подтверждением сервера и уважением ручного untrust.
- Метки двойным ПКМ на карте и клавишей X; расстояние при наведении на голову друга.
- Карточки trade accept/deny; настраиваемые важные игроки в чате и закреплённые сообщения.

## 0.9.0

- Асинхронный перевод исходящего русского чата на английский: отдельная настройка, сохранение порядка/оригинала, обычная подписанная отправка, исключение команд и возврат к оригиналу при ошибке.
- Постоянный кеш своих и чужих приватных территорий; начальный `/claims` только без сохранённых данных, обновление по успешным claim/unclaim.
- Независимый от пати E2E-обмен списками территорий между всеми участниками мода одного сервера/relay, атомарная сборка страниц, закрепление ключа и сохранение офлайн.
- Карточки TPA с точными серверными командами, кнопками, оставшимся временем и полоской на 60 секунд; защита от повторного/просроченного клика.
- Мобы на миникарте и большой карте: категории, высота и режимы радара.

## 0.8.0

- Постоянное хранилище исследованного рельефа по серверам/аккаунтам, мирам, измерениям и пещерным слоям; восемь переключаемых атласов.
- Фоновая атомарная запись регионов, ограниченный кеш и очередь, обзор для далёкого масштаба, сохранение при выходе и изоляция повреждённых файлов.
- Большая карта с текстурой 512×512, широким видом и нижней панелью управления; тени высот/воды без прежней шахматной яркости.
- Компас, направление игрока и масштабная линейка на обеих картах; G переключает сетку.
- Страница «Память» в Клеймах, настройки теней и записи; старые карты не стираются при переключении.

## 0.7.0

- Автоподключение сохранённого relay и настройка его включения.
- Списки пользователей мода, друзей и приглашений вместо ручного ввода кодов; принятие и отклонение запросов, закрепление ключа выбранного контакта.
- Головы вместо текстовых мировых меток игроков, нативная интерполяция близких сущностей и буфер снимков для дальних.
- Головы игроков и друзей с рамками на картах; цветные ромбы waypoints.
- Распознавание системных событий чата по ключам компонентов независимо от локализации и поддержка русских текстовых объявлений.
- Сортировка верхних слотов сундука на СКМ обычными кликами с проверкой плана и остановкой при изменении содержимого.
- Удалён старый Party / HP HUD. Relay 1.1.0 остаётся совместимым.

## 0.6.0

- Большая карта J и миникарта на штатном движке Horizon: рельеф загруженных чанков, слои приватных участков, игрока, друзей и waypoints.
- Зум к курсору, перетаскивание, выбор измерения, переход к игроку/своим участкам и информация о чанке под указателем.
- Клеймы разделены на карту, 3D-границы, HEX-цвета и сортируемый список; шаг сетки 3D и толщина линий доступны в меню.

- Сохраняемые настройки ширины, высоты, масштаба, угла экрана и сдвигов чата.
- Четыре режима уведомлений, отдельные переключатели входов/выходов и смертей, длительность и прозрачность фона.
- Объединение повторов со счётчиком ×N, режимы подряд/за интервал и игнорирование временного префикса.
- Клик по карточке в открытом чате переключает оригинал и перевод; учитываются масштаб, положение и границы карточки.
- Relay 1.1.0 остаётся совместимым.

## 0.5.0

- Relay 1.1.0: без квот подключений/IP/realm и частоты по умолчанию; начальный каталог не забивает очередь.
- Передача координат до 20 Гц, объединение старых снимков в обе стороны, heartbeat и восстановление после обрыва, интерполяция.
- Список до 64 друзей, компактное меню с боковой навигацией в стиле социальных панелей.
- Карточки чата с головами, отдельные уведомления входов/выходов и смертей, устранение дублирующих объявлений первого входа.
- Фоновый автоперевод на русский через Google с переключателем и сохранением оригинала.
- Полноценный курсор и выделение в полях; исправлена лишняя V при вставке.

## 0.4.0

- Отдельный WebSocket relay: E2E-шифрование, закрепление ключей друзей, взаимные приглашения по коду.
- Настройка URL/токена и управление подключением в меню Party; обмен через `/msg` удалён.
- Готовый сервис с Docker Compose/Caddy и отдельным архивом для своего хоста.
- Меньшие метки фиксированного экранного размера без расширения вдали.
- Интеграционные проверки двух Rust-клиентов, Python relay и запуска контейнера.

## 0.3.0

- Игровое меню M с вкладками Waypoints, Party и Claim Borders; клавиша переназначается.
- Списки, страницы, поля ввода и кнопки заменяют необходимость управления только командами.
- Визуальные настройки границ сохраняются: свои/дружеские территории, цвета, прозрачность, дальность, вертикальный охват.
- Режим сквозь блоки и сетка вокруг игрока для ориентации в пещерах.
- Отдельное подтверждение подписанного обмена в меню; общий переключатель не меняет отдельные флаги видимости.
- Тег и GitHub Release v0.3.0 для обновления через GitHub-источник Horizon Launcher.

## 0.2.0

- Взаимные приглашения в друзья, сохранение по серверу и аккаунту, удаление.
- Клиентский обмен через `/msg` с явным выбором signed/unsigned на каждом подключении.
- Проверка UUID/онлайн-профиля, сессий, порядка кадров и полноты страниц приватов.
- HUD онлайн-друзей с процентом HP; метки и голубые границы друзей.
- Waypoints: создание, название, цвет, удаление, сохранение, расстояние и затухание.
- Исправлены встречные приглашения и транзакционное сохранение дружбы.
- Настройки Codex GPT-6.1 Sol / Medium; Token Optimizer 5.13.63, balanced.

## 0.1.0

- Зелёные границы собственных приватов из ответа Horizon SMP `/claims`.
- Координаты сервера трактуются как начала чанков в блоках: область 16×16.
- Внешний контур смежных чанков без общей внутренней стенки.
- Переключение видимости и ручное обновление через `/claimborders`.
- Изоляция измерений, сброс при переподключении и командах изменения приватов.
- Проверка полноты ответа, координат, размера и срока ожидания.
- Целевая ревизия Horizon: `c9d474d`.
