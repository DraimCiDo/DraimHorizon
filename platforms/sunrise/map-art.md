# Sunrise local map-art draft

1. In a world, run `/horizonmapart folders` to create the mod's import and draft
   folders under the instance's `config/draimhorizon` directory.
2. Put one still PNG or JPEG in `map-art-images`. Use a basename such as
   `picture.png`: up to 48 ASCII letters, digits, hyphens or underscores,
   followed by the extension. Paths and files reached through links are refused.
3. Run `/horizonmapart generate picture.png`. Read the local result in chat.
   The draft is `map-art-drafts/mapart-picture.litematic`. An existing draft
   is never replaced. `/horizonmapart cancel` cancels unfinished work.

The draft is one flat 128×128 image of carpets over a cobblestone floor, with
the shared planner's northern guide row, white transparency background,
contained aspect ratio and dithering. Colors are read from this client's map
palette. Files are limited to 8 MiB, 4096 pixels per side, and 4,194,304
pixels total; animated PNGs are refused. PNG and JPEG use the same pinned
pure-Rust codecs as this Sunrise build, with no system libraries.

This only writes a local schematic draft. It does not create a placement,
open or write a map, place any blocks, read any other files, send a server
command, or share an image or schematic. The draft uses the existing
Litematica format. In Sunrise Full, manually copy the exported draft to the
instance's managed `schematics` folder, then use **J → Schematics → Files →
Save at feet** in a supported server world. Preview the selected placement or
choose **Tools → Verify selected schematic** to compare its blocks against
available chunks. Unloaded chunks are reported, not loaded.
