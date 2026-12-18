## DraimHorizon 1.8.0

- On Sunrise, render translucent models from a selected saved schematic in nearby visible loaded sections, only where the destination block is air.
- Add a read-only Sunrise tooltip preview for supported SMP market and auction inventories opened by manually typing `/market`, `/shop`, or `/ah`. The current Test Preview build still leaves commerce off.

**Schematic preview beta.** On a multiplayer world, use `/horizonschematic <number>` to select an
existing visible placement and `/horizonschematic status` for model counts or file errors. It uses
the existing schematic file, placement, and layer preferences. The preview handles up to 4096
non-air source blocks and shows at most 256 models per view within 48 blocks. It skips occupied
positions and unknown models. There is no new schematic-import screen, verification, capture,
sharing, or automatic building.

**Market preview beta.** Available on the supported SMP in the full Sunrise profile with the
existing economy and overlay options enabled. It only reads the recognized inventory opened by
your own command and exact supported tooltip fields. It does not send commands, search listings,
buy, sell, bid, or interfere with inventory clicks.

Sunrise publication remains paused; no release upload or Discover functionality is enabled.
