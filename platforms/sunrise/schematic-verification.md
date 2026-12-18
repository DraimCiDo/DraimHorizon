# Sunrise local schematic verification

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
watch. The command checks up to 32,768 expected non-air blocks in 32 distinct
chunks on worlds supported by the saved placement selector. It does not check
extra blocks in schematic air, block entity data or entities, and does not
change blocks, send commands to the server, or share results.
