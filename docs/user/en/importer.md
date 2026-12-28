---
title: Starting from an existing plan
help_id: guide.import
order: 20
---

A scan, a photo of a plan, a PDF or a drawing file goes under your drawing and serves as a model to
follow.

![Imported plan under the drawing](/guide/captures/en/importer.png)

## Place the plan

1. Open your project and show the right level.
2. Drag the file from your computer into the view.

| File | Result |
| --- | --- |
| PNG, JPG, TIF, WebP | image under the plan (`underlay.import`) |
| PDF | its first page under the plan (`underlay.import`) |
| DXF | lines of the drawing, at the size given by the file (`import.dxf`) |
| glTF (`.glb`, `.gltf`), OBJ | 3D object in the project library (`import.model`) |
| BCF (`.bcf`) | [remarks you received](revue.md) (`bcf.import`) |
| `.plancraft` | opens this project instead of the other one |

Dropped with no project open, the file creates a new one.

An image can hold up to 178 million pixels in colour, or 536 in greyscale: an A0 plan scanned in
colour at 300 dots per inch fits. If it is too large, it is refused with its size and the size
accepted: reduce it, or convert it to greyscale.

## Set the scale

A DXF carries its dimensions. An image or a PDF is placed at a provisional scale: the
**{{t:tool-underlay-scale}}** tool opens by itself to set it.

1. Click one end of a length you know: a dimension of the plan, the façade…
2. Click the other end. One more click corrects this second point.
3. Type the real length, for example `8.40 m`, then Enter.

Choose the longest length you know: the click error matters less. To do it again, take the tool from
**{{t:trade-dimensions}}** (`underlay.scale`), then check another length with **{{t:tool-dimension}}**.

## Draw over it

Trace the walls by clicking on those of the model ([walls](murs.md)). Type the lengths measured on site
rather than trusting the line: a scan is often distorted. A closed room is filled and hides the model
below; draw the outer walls first, then the partitions from the dimensions.

## Add a 3D object

A piece of furniture found as glTF or OBJ is dropped the same way. A form asks for its name, category,
licence and author, written on the page where you found it. After **{{t:model-import-apply}}**, the
object follows the pointer: click to place it. It stays in the project library. Only the CC0, CC BY
and CC BY-SA licences are accepted.

See also: [your first plan](premierplan.md), [exporting](export.md).
