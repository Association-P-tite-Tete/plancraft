---
title: Exporting
help_id: guide.export
order: 11
---

## PDF for printing

`export.pdf` produces a PDF of all sheets or a selection, to scale, with one layer per category
(walls, dimensions, texts…). This is the format to send to a client or to print.

![Export](/guide/captures/en/export.png)

The {{t:menu-file}} menu opens the same dialog for every format ({{t:menu-file-export}}, Ctrl+E): pick
the format, its options and the sheets. {{t:menu-file-print}} (Ctrl+P) prints the checked sheets;
keep the actual size (100%) so that the scale is right.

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

## Exchange with other software

- `export.dxf`: 2D plan for drawing software.
- `export.ifc`: building information model (BIM).
- `export.gltf` and `export.obj`: 3D model.
- `export.usdz`: 3D model for phones and tablets.
- `export.print3d`: model for 3D printing (STL or 3MF); its scale is required.
- `bcf.export`: issues to share with the other parties.
- `view.export`: SVG or PNG image of a plan, an elevation or a section.

The formats read and written are listed by `io.formats.list`.

See also: [sheets](feuilles.md).
