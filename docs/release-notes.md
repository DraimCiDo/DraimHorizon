## DraimHorizon 1.9.1

- On Sunrise, add a read-only catalogue of verified buy-now auction lots on the open page, with quantities, total prices, sellers and expiry text. Hover a row to locate its native slot.
- On Sunrise, add one-time local verification of a selected saved schematic against resident chunk snapshots. Distinguish matched, missing, mismatched, unloaded and unreadable blocks.

**Auction catalogue.** In the full Sunrise profile, manually open a recognized paged `/ah` menu to see verified listings beside the inventory when there is room. Scroll the catalogue to see more entries on that same page. Hovering a row points to the exact native slot and does not click it. The existing Review listing button still only opens the server's review screen on a separate explicit click. The catalogue does not navigate server pages, buy, bid, sell, or change confirmations; Market remains read-only. Replaced or unrecognized menus close the catalogue. Test Preview still leaves commerce off.

**Local schematic verification.** Select a visible saved placement with `/horizonschematic <number>`, then run `/horizonschematic verify`. The comparison applies the saved placement's origin, mirror and rotation and checks up to 32,768 expected non-air blocks in 32 distinct chunks. It does not load chunks, check schematic air or block entity data, place blocks, or share results. Unloaded or unreadable cells make the result incomplete.

Sunrise publication remains paused; no release upload or Discover functionality is enabled.
