---
title: Starting from an existing plan
help_id: guide.import
order: 18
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
| `.plancraft` | opens this project instead of the other one |

Dropped with no project open, the file creates a new one.

## Check the scale

A DXF carries its dimensions. An image or a PDF is placed at a provisional scale: always check a known
length with the **{{t:tool-dimension}}** tool.

Setting the scale with the mouse does not exist yet. It is done with the `underlay.calibrate` command,
from the command line or through an [AI assistant](assistant.md): two points of the image and their
real distance.

## Draw over it

Trace the walls by clicking on those of the model ([walls](murs.md)). Type the lengths measured on site
rather than trusting the line: a scan is often distorted. A closed room is filled and hides the model
below; draw the outer walls first, then the partitions from the dimensions.

See also: [your first plan](premierplan.md), [exporting](export.md).
