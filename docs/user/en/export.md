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
4. Click **{{t:export-dialog-export}}**. In the browser, the file goes to your downloads.

![Export](/guide/captures/en/export.png)

## Which format to choose

| To | Format |
| --- | --- |
| Send or print a plan to scale | PDF (you need a [sheet](feuilles.md)) |
| Put the plan in a message or a document | PNG or SVG image |
| Work with a drafter, a surveyor, an engineer | DXF |
| Work with an architect who uses a building model | IFC |
| Open the house in 3D software | glTF or OBJ |
| See the house in augmented reality on a phone | USDZ |
| Print a scale model in 3D | STL or 3MF, with a scale to choose |

## Realistic image

In the {{t:menu-file-export}} dialog, the {{t:export-format-png_realistic}} format computes an image of
the current 3D view, with sun and sky light, soft shadows, reflections and materials. First place the
3D view where you want it, then choose:

- the quality: {{t:export-value-draft}} for a test, {{t:export-value-standard}} for a document,
  {{t:export-value-high}} for a large print;
- the lights on, for an evening image;
- the lawn and horizon around the house;
- a horizontal cut, for a furnished plan seen from above.

Library furniture, plants and appliances marked ◆ appear there with a detailed model, at the size and
position of the placed object.

It takes from a few seconds to several minutes depending on size and quality; you can cancel it. No AI
model is used.

## Print

**{{t:menu-file-print}}** (Ctrl+P) prints the ticked sheets; keep the actual size (100 %) so that the
scale is right.

Commands for an assistant: `export.pdf`, `view.export`, `export.dxf`, `export.ifc`,
`export.gltf`, `io.formats.list`.

See also: [layout](feuilles.md), [importing](importer.md).
