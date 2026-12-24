---
title: Dimensioning the plan
help_id: guide.dimensions
order: 6
---

A dimension writes a length on the plan. It stays attached to the walls and changes with them.

## Add a dimension

In advanced mode:

1. Open **{{t:trade-dimensions}}** and choose **{{t:tool-dimension}}** (D key).
2. Click the two points to measure, for example two wall corners.
3. Click a third time where the dimension line should be written.

**{{t:tool-dimension-angular}}** measures the angle between two walls: click each wall, then the place
for the text.

![Dimensioned plan](/guide/captures/en/cotes.png)

## Write on the plan

- **{{t:tool-annotation-text}}**: click the place, type, Enter.
- **{{t:tool-annotation-leader}}**: click the object to point at, then the place for the text; type,
  Enter.
- **{{t:tool-level-mark}}** (advanced mode): writes the height of the floor at the clicked point.

## Dimension the whole plan at once

The `dimension.auto` command computes the outer and inner dimension chains. Ask an
[assistant](assistant.md) for it, or type it in the command bar of the desktop application.

Commands for an assistant: `dimension.create`, `dimension.auto_style`.

See also: [layout](feuilles.md), [exporting](export.md).
