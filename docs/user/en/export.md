---
title: Exporting
help_id: guide.export
order: 18
---

An export makes a file that other people can open without PlanCraft. Your project does not change.

## Export

1. Open **{{t:menu-file-export}}** (Ctrl+E).
2. Choose a format, then its options.
3. For a PDF, tick the sheets you want.
4. Click **{{t:export-dialog-export}}**. PlanCraft tells you which folder the file is in;
   **{{t:export-dialog-reveal}}** (Finder on Mac) shows it there. In the browser, it goes to your
   downloads.

![Export](/guide/captures/en/export.png)

## Which format to choose

| To | Format |
| --- | --- |
| Send or print a plan to scale | PDF (you need a [sheet](feuilles.md)) |
| Put the plan in a message or a document | PNG or SVG image |
| Getting feedback from a client or a contractor | [Share for review](revue.md) |
| Work with a drafter, a surveyor, an engineer | DXF |
| Work with an architect who uses a building model | IFC |
| Open the house in 3D software | glTF or OBJ |
| See the house in augmented reality on a phone | USDZ |
| Print a scale model in 3D | STL or 3MF, with a scale to choose |

The IFC file holds walls, floors, openings, rooms, roofs, railings, drop ceilings and wall linings,
furniture, sanitary fixtures, electrical devices, pipes, heating and ventilation. Gables, dormers
and roof windows are in it too; a dormer is drawn by its surfaces, with the wall thickness where you entered it, and the French
window of a roof terrace is listed as a window. Roof framing, worktops and boxings are not in it yet.
A staircase is listed without its shape.

## Print

**{{t:menu-file-print}}** (Ctrl+P) prints the ticked sheets; keep the actual size (100 %) so that the
scale is right.

Commands for an assistant: `export.pdf`, `view.export`, `export.dxf`, `export.ifc`,
`export.gltf`, `io.formats.list`.

See also: [layout](feuilles.md), [importing](importer.md).
