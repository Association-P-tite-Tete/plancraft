---
title: Printing and exporting
help_id: guide.export
order: 18
---

An export makes a file that other people can open without PlanCraft. Your project does not change.

## Print or make a PDF

1. Open **{{t:menu-file-print}}** (Ctrl+P). You need at least one [sheet](feuilles.md).
2. Choose **{{t:print-dialog-paper}}** or **{{t:print-dialog-pdf}}**.
3. Tick the sheets you want.
4. Click the button at the bottom right: it says how many sheets will go.

![Print window](/guide/captures/en/export-imprimer.png)

On paper, keep the actual size (100 %) in the printer window: the scale stays right. On Mac and Linux,
the sheets first open in your PDF reader, which prints them.

## Export

1. Open **{{t:menu-file-export}}** (Ctrl+E).
2. Choose what the file is for. On the right, PlanCraft says what it contains.
3. Change the settings if needed. The most technical ones are under **{{t:export-dialog-more}}**.
4. Click **{{t:export-dialog-export}}**. PlanCraft tells you which folder the file is in;
   **{{t:export-dialog-reveal}}** (Finder on Mac) shows it there. In the browser, it goes to your
   downloads.

![Export window](/guide/captures/en/export.png)

## What to choose

| For | Choice | File |
| --- | --- | --- |
| An architect, an engineer | {{t:export-family-model}} | IFC |
| A drafter, a surveyor | {{t:export-family-plan}} | DXF or DWG |
| Passing on the points to settle | {{t:export-family-remarks}} | BCF |
| Putting the plan in a message or a document | {{t:export-family-image}} | PNG or SVG |
| Getting feedback from a client or a contractor | {{t:export-family-review}} ([review](revue.md)) | web page |
| Seeing the house at home with a phone | {{t:export-family-room}} | USDZ |
| 3D software | {{t:export-family-mesh}} | glTF or OBJ |
| A 3D printer | {{t:export-family-maquette}} | STL or 3MF |

The IFC file holds walls, floors, openings, rooms, roofs, railings, drop ceilings and wall linings,
furniture, sanitary fixtures, electrical devices, pipes, heating and ventilation. Gables, dormers
and roof windows are in it too; a dormer is drawn by its surfaces, with the wall thickness where you entered it, and the French
window of a roof terrace is listed as a window. Roof framing, worktops and boxings are not in it yet.
A staircase is listed without its shape.

DWG needs the desktop application and a converter installed on the computer.

Commands for an assistant: `export.pdf`, `view.export`, `export.dxf`, `export.ifc`,
`export.gltf`, `io.formats.list`.

See also: [layout](feuilles.md), [importing](importer.md).
