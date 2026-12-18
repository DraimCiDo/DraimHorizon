# Sunrise local schematic capture

1. In a world, aim at a block and run `/horizonselection corner1`. Mark the other
   corner with `/horizonselection corner2`. Each command also accepts exact
   block coordinates, for example `/horizonselection corner2 -12 66 8`. Without
   coordinates, a missed ray uses the block the player's feet occupy.
2. Use `/horizonselection add` to start another region, or
   `/horizonselection status` to see the total size. The complete selection is
   outlined in the world. `/horizonselection clear` cancels a pending capture.
3. Run `/horizonselection save my_build` to write `my_build.litematic` to the mod's
   `schematics` folder. Omit the name to use a timestamp. An existing file is
   never replaced.

The mod snapshots every selected chunk before scanning, refuses an unloaded
chunk or a selection outside the build height, and limits a save to 32,768
cells and 16 distinct chunks. A world, account, dimension, or successful
resource reload change cancels an unfinished save. The export contains block
states, but no entities, container contents, sign text, or other block entity
data. It uses the shared Litematica format and the selection's minimum corner
as the origin. This command does not create a placement, build, send a command
to the server, or share a file.
