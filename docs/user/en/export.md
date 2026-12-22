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

## Exchange with other software

- `export.dxf`: 2D plan for drawing software.
- `export.ifc`: building information model (BIM).
- `export.gltf` and `export.obj`: 3D model.
- `view.export`: SVG or PNG image of the view.

The formats read and written are listed by `io.formats.list`.

See also: [sheets](feuilles.md).
