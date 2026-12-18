## DraimHorizon 1.9.10

**Preview 128 × 128 Map Art drafts in Sunrise Full.** Manually copy the exported
`.litematic` from `config/draimhorizon/map-art-drafts` into the instance's
managed `schematics` folder, then choose it in J → Schematics → Files. The
preview only draws missing blocks in loaded, visible terrain within range.
Nothing is placed or sent to the server.

The 4,096-block preview limit still applies to ordinary schematics. The
separate Verify tool still stops at 32,768 expected blocks, so it cannot
verify a complete 33,024-block Map Art draft. The Test Preview profile and
publication workflows are unchanged.
