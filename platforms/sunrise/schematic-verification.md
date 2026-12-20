# Sunrise local schematic verification

On Sunrise Full, open **J → Schematics → Files** in a supported server world.
Choose **Save at feet** next to a captured or imported .litematic in the mod's
local schematics folder. The origin is the block occupied by your feet, rather
than the capture location. The client checks the file and preview limits before
adding and selecting a saved placement. Existing files and placements are kept.
Click **Files** again to refresh after a capture. To rerun a saved preview after
rejoining, choose it under **Placements**. Use **Tools → Verify selected
schematic** to compare it. This Files action is available on multiplayer and
in single-player worlds you opened yourself in Sunrise Full. In single player,
placements are saved per account, save folder and dimension; renaming the
world in-game does not move its placements. They are separate from server
placements and do not import Horizon single-player placements. Test Preview
does not support this Files action or single-player placements.

Select a visible saved placement with `/horizonschematic <number>`, then type
`/horizonschematic verify`. The client reads the same local schematic used by the
preview, applies the saved origin, mirror and rotation, and checks all layers
against block states from resident chunk snapshots. It does not load chunks.

- **Matched:** the resolved block and all its state properties matched.
- **Missing:** the expected block was known, but the snapshot contained air.
- **Mismatched:** the snapshot contained a different block or state.
- **Unloaded:** the client could not snapshot that chunk.
- **Unreadable:** the expected state is unknown, or the resident snapshot could
  not supply that cell, for example outside the level's build height.

A comparison with any unloaded or unreadable cells is incomplete, even if
everything else matched. These are one-time snapshot results, not a continuous
watch: each resident chunk is sampled once as the scan reaches it, at most
one new chunk per tick. Ordinary schematics are limited to 32,768 expected
non-air blocks in 32 distinct chunks. Sunrise Full also verifies a recognized
128 × 128 carpet Map Art draft (33,024 blocks including its floor and north
guide, up to 81 chunks after placement). A filename alone does not qualify.
The command does not check extra blocks in schematic air, block entity data
or entities, and does not change blocks, send commands to the server, or share
results.
