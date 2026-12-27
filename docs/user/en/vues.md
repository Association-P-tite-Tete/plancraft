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

## Find an object

On the right, the **{{t:panel-outline-name}}** tab shows everything in the project (`project.tree`).

1. Choose **{{t:outline-group-category}}** (the displayed level, by trade) or
   **{{t:outline-group-room}}** (the whole house, level by level, with the roof first).
2. Expand a branch with its arrow, or type a word: the name of an object, a room.
3. Click an object: it is selected on the plan, and the **{{t:panel-inspector-name}}** tab shows its
   settings. Clicking an object on the plan shows it in the tree.

The eye on a row hides the object, or the whole branch, on the plan only.
**{{t:views-trades-all}}** brings everything back.

## See in 3D

1. Above the view, click **+ {{t:views-tab-3d}}**.
2. Drag with the right or middle button to turn around the house.
3. The wheel moves closer and further away.

A left click selects the object under the pointer: its properties open on the right, as on the plan.

Above the 3D view, the tools change what you see, never the project (`view.3d.mode`):

- **{{t:views-3d-roof}}** takes the roofs off: you see the rooms of the top floor.
- **{{t:views-3d-levels}}** chooses the floors to show.
- **{{t:views-3d-cut}}** cuts the house at the height of the slider.
- **{{t:views-3d-walk}}** puts you at eye height in the largest room: move and turn with the arrow
  keys. A second click takes you back outside.
- **{{t:views-3d-image}}** opens the export, set to the view on screen.
- **{{t:views-3d-all}}** brings the whole house back.

Below the view, drag the **{{t:views-3d-sun}}** slider: the shadows follow the time. The time you
choose is kept in the project when you let go or stop typing (`sun.set`). First say where the house
is, in the Site panel.

## Cut the house

1. In advanced mode, in **{{t:trade-dimensions}}**, choose **{{t:tool-section}}**.
2. Click a point on one side of the house, then a point on the other side: the line must cross it.
3. The section opens in a new tab (`section.create`). The arrows of the line show the side looked at.

## Show a wall or a façade

- **One wall**: in advanced mode, choose **{{t:tool-elevation}}** and click the wall, on the side
  to show. A tab shows that side of the wall, from the front, with its openings (`elevation.create`).
- **A whole façade, roof included**: choose **{{t:tool-facade}}** and click an outside wall. A tab
  shows the house from outside, facing this wall. To get them all at once, tick
  **{{t:inspector-field-all_facades}}** in the bar before you click.

## Two views side by side

**{{t:views-split}}** shows two tabs together: the plan on the left, 3D or a section on the right. The
cross of a tab closes it without deleting the view.

See also: [page layout](feuilles.md), [roof](toiture.md).
