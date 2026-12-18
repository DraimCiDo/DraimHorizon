## DraimHorizon 1.9.0

- On Sunrise, add a guarded Review listing button for verified buy-now auction lots. It opens only the server's review screen, never a purchase.
- On Sunrise, add local schematic selection and block-state-only `.litematic` export with `/horizonselection`.
- On Sunrise, show verified, session-local `/claim info` observations on the explored map and opt-in 3D borders, without overriding known claims.

**Auction review.** In the full Sunrise profile, open `/ah` yourself and hover a supported buy-now listing. Use **Review listing** to open the server's review page. A changed listing or menu cancels the action; compact layouts keep the passive preview instead. The mod does not buy, bid, sell, scan other pages, or change server confirmations. Market previews stay read-only; commerce stays off in Test Preview.

**Local schematic capture.** Use `/horizonselection corner1` and `corner2` to mark a region, then `/horizonselection save <name>` to save a `.litematic` in the mod's `schematics` folder. Each save is limited to 32,768 cells and 16 loaded chunks. It never replaces existing files and excludes entities and block-entity data. It does not share, place, verify, or build the schematic.

**Observed claims.** Replies to a manually typed `/claim info` can add a temporary observation to the map and, with 3D borders enabled, the world view. Observations are limited to the supported server, current account and dimension. They do not overwrite known claims or persist across sessions. This does not restore action-bar claim observation.

Sunrise publication remains paused; no release upload or Discover functionality is enabled.
