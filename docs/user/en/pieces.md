---
title: Rooms and areas
help_id: guide.rooms
order: 5
---

## Detected rooms

A closed outline of walls becomes a room without any action from you (`room.detect`). The list of
rooms on the level comes from `room.list`.

![Rooms and areas](/guide/captures/en/pieces.png)

## Name and use

Select a room to give it a name and a use (living room, bedroom, garage…) with `room.update`. The
use matters for areas: a garage is not part of the habitable area.

## Areas

`surface.report` gives the floor area and the habitable area of each room and each level, using
your country's method (habitable area, Carrez law, floor area in France). Parts under 1.80 m and
stairwells are deducted, with the reason.

## Rooms panel

In **{{t:menu-view-panels}}**, the **{{t:panel-rooms-name}}** panel lists the rooms of the level
with their areas. A click selects and frames the room, a double click renames it. Tick rooms, then
open **{{t:panel-lots-title}}** to group them into a unit.

## Shares

The **{{t:panel-shares-title}}** tab splits a base (1000, 10000…) between the lots by weighted area
(`shares.compute`). Each room use has its coefficient, and each lot a situation coefficient (floor,
orientation, view): in advanced mode, change them in the table (`weighting.set`). The
shares add up to the base. A room that is not closed is left out: the panel and the exported file say so. The table exports to a spreadsheet (`shares.export`). The
supplied coefficients are indicative: the surveyor confirms the split.

![Shares tab: coefficients and shares of two lots](/guide/captures/en/pieces-tantiemes.png)

## Materials

The **{{t:panel-materials-name}}** panel lists the materials of the project, then of the library,
with the area each one covers. Choose a material, then click a face with the **{{t:tool-brush}}**
(B key): the floor of a room, one side of a wall, in the plan or in 3D (`material.apply`). The
**{{t:tool-eyedropper}}** (I key) picks up the material of a face;
**{{t:material-panel-remove}}** takes it off. Taken up again without choosing a material, the brush
keeps the last one.

![Materials panel: oak parquet assigned to the living room floor, with its area](/guide/captures/en/pieces-materiaux.png)

See also: [walls](murs.md), [levels](niveaux.md).
