---
title: Rooms and areas
help_id: guide.rooms
order: 5
---

As soon as walls form a closed outline, the room is coloured and its area is written in the middle.

![Rooms and areas](/guide/captures/en/pieces.png)

No area shown? The outline is not closed: bring the wall ends together, see
[solving a problem](depannage.md).

## Name and use

1. Click **{{t:tool-select}}**, then the inside of the room.
2. In **{{t:panel-inspector-name}}**, type its name and choose its use: living room, bedroom, garage…

The use matters for areas: a garage does not count in the habitable area.

## Areas

The **{{t:panel-rooms-name}}** panel gives two areas: floor area, and habitable area with the method of your
country. Parts under
1.80 m and stair openings are deducted from the habitable area. `surface.report` gives the detail,
with the reason for each deduction.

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
