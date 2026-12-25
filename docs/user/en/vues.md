---
title: Sections, façades and 3D
help_id: guide.views
order: 15
---

A section or an elevation draws itself from the plan and follows its changes. Showing them, and 3D,
needs the desktop application; the browser shows the plan.

![Section line on the plan](/guide/captures/en/vues.png)

## Lighten the plan: one trade at a time

Above the plan, one button per trade shows or hides what it holds: **{{t:views-trade-structure}}**,
**{{t:views-trade-rooms}}**, **{{t:views-trade-electricity}}**, **{{t:views-trade-water}}**,
**{{t:views-trade-kitchen-bath}}** and **{{t:views-trade-dimensions}}**.

- One click turns a trade off, another turns it back on. A full dot means shown.
- A double-click (or Shift + click) keeps only this trade, with walls and rooms.
- **{{t:views-trades-all}}** brings everything back.
- Washbasins, showers and toilets show with **{{t:views-trade-water}}** as well as with
  **{{t:views-trade-kitchen-bath}}**.
- In a narrow window, each trade shows its icon; hover to read its name.

Nothing is deleted (`view.visibility.set`): sheets and exports always show every trade. Choosing a
tool turns its trade back on. PlanCraft remembers these settings when you reopen the project.

## See in 3D

1. Above the view, click **+ {{t:views-tab-3d}}**.
2. Drag with the right or middle button to turn around the house.
3. The wheel moves closer and further away.

A left click selects the object under the pointer: its properties open on the right, as on the plan.

## Cut the house

1. In advanced mode, in **{{t:trade-dimensions}}**, choose **{{t:tool-section}}**.
2. Click a point on one side of the house, then a point on the other side: the line must cross it.
3. The section opens in a new tab (`section.create`). The arrows of the line show the side looked at.

## Show a wall or a façade

- **One wall**: in advanced mode, choose **{{t:tool-elevation}}** and click the wall. A tab shows
  this wall alone, from the front, with its openings (`elevation.create`).
- **A whole façade, roof included**: draw a section outside, in front of the house, from end to end
  and a little wider than the house. Nothing is cut: the view shows the façade. From left to right,
  the line looks towards the top of the plan.

## Two views side by side

**{{t:views-split}}** shows two tabs together: the plan on the left, 3D or a section on the right. The
cross of a tab closes it without deleting the view.

See also: [page layout](feuilles.md), [roof](toiture.md).
