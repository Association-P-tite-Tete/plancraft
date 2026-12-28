---
title: Drawing walls
help_id: guide.walls
order: 3
---

Walls and partitions are drawn point by point, then split, joined, extended or offset.

## Draw

1. Choose the **{{t:tool-wall}}** tool.
2. Click the start point then each corner; type the length on the keyboard while drawing.
   Clicking the first point closes the outline. Angles settle every 15°: hold Alt to move
   freely, press F10 to turn this off or on.
3. Escape ends the drawing. Each segment becomes a wall (`wall.create`).

![Walls drawn](/guide/captures/en/murs.png)

## Thickness and build-up

Select a wall: the right panel shows its thickness, height and type. A wall type describes the
layers (structure, insulation, lining); change it with `wall.set_type`. Partitions and linings are
walls of a thinner type.

## Edit

- Drag an end to move a corner, then the end of the next wall to close the room again
  (`wall.update`).
- Delete a wall with the Delete key (`wall.delete`); the doors and windows it carries go with it,
  and undo brings them back.

## Demolish

To mark a wall as demolished or record a crack, see [renovation](renovation.md).

See also: [openings](ouvertures.md), [rooms](pieces.md), [structure](structure.md).
