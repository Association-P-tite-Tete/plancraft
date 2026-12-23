---
title: Drawing walls
help_id: guide.walls
order: 2
---

## Draw

1. Choose the **{{t:tool-wall}}** tool.
2. Click the start point then each corner; type the length on the keyboard while drawing.
   Clicking the first point closes the outline.
3. Escape ends the drawing. Each segment becomes a wall (`wall.create`).

![Walls drawn](/guide/captures/en/murs.png)

## Thickness and build-up

Select a wall: the right panel shows its thickness, height and type. A wall type describes the
layers (structure, insulation, lining); change it with `wall.set_type`. Partitions and linings are
walls of a thinner type.

## Edit

- Drag an end to move a corner: connected walls follow (`wall.update`).
- Delete a wall with the Delete key (`wall.delete`); the doors and windows it carries go with it,
  and undo brings them back.

## Demolish and record a defect

- In advanced mode, the **{{t:tool-renovation-demolish}}** tool (X key) marks the existing element you click
  as demolished; a hatched square follows the pointer (`phase.demolish`).
- The **{{t:tool-defect-add}}** tool places a numbered marker (`defect.add`). Placed on a wall, it follows
  the wall when it moves; if the wall is deleted, the marker stays where it is.
  Copying a wall does not copy its markers.
- The **{{t:panel-defects-name}}** panel lists the markers: drop a photo on a row and its thumbnail appears.

See also: [openings](ouvertures.md), [rooms](pieces.md).
