## DraimHorizon 1.9.2

**Sunrise Map Art draft import.** Run `/horizonmapart folders` to prepare the dedicated import and draft folders. Put a PNG or JPEG in `config/draimhorizon/map-art-images`, then run `/horizonmapart generate <filename>`. Use a filename, not a path. The result is a new `mapart-<name>.litematic` in `config/draimhorizon/map-art-drafts`, with a 128 × 128 flat carpet design and its support blocks. Existing drafts are never overwritten. Use `/horizonmapart cancel` to stop an active import.

The image must be at most 8 MiB, 4,096 pixels on either side, and 4,194,304 pixels total. Only single-image PNG and JPEG files are supported. This does not create an in-game Minecraft map, preview the full draft in the world, place blocks, or share files.

Sunrise publication remains paused; no release upload or Discover functionality is enabled.
