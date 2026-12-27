---
title: Roof
help_id: guide.roof
order: 9
---

The Roof tool covers all the outer walls of the current level at once, with two slopes by default.

![Two-slope roof](/guide/captures/en/toiture.png)

## Place the roof

1. Show the top level of the house ([levels](niveaux.md)): its walls must form a closed outline.
2. In **{{t:trade-roof}}**, choose **{{t:tool-roof}}**.
3. In the desktop application, set the shape, the slope and the overhangs in the bar below the view,
   then click **{{t:commandbar-apply}}**. In the browser, click once in the view, then press Enter.

The roof is drawn as a dashed line on the plan (`roof.generate`). Without any setting, it has two
slopes at 35°. Gable walls rise to the slope by themselves.

## See all the roofs

In the list of levels, choose **{{t:levels-roof}}**: all the roofs appear from above, with their
slopes, over the walls they cover in grey (`view.show_level`). Click a slope to select its roof.
Picking a tool from another trade, such as the wall, goes back to the level under the roof, where you
can see what you place.

## Add a dormer or a roof window

In **{{t:trade-roof}}**, choose **{{t:tool-dormer}}** or **{{t:tool-roof-window}}**, then click the
place you want on a slope (`dormer.create`, `roof_window.place`). For a dormer, the click sets the foot
of its front. It must fit within the slope: otherwise, click lower or make it smaller.

To change a dormer you have placed, click it with **{{t:tool-select}}**: **{{t:inspector-title}}** shows
its shapes and dimensions. Another shape starts again from its usual slope; clear the
**{{t:inspector-field-slope_deg}}** field to return to it.

## "Check the roof" in the bottom bar

This message appears when a roof is not drawn as you set it: the walls have a shape it cannot follow,
or a dormer no longer fits within its slope. Click it: the roof appears, and
**{{t:inspector-title}}** tells you what to do.

## Adjust the roof

With **{{t:tool-select}}**, click the outline of the roof: its handles appear.

- A **square** on the edge moves the eaves or the verge: drag it to change the overhang.
- A **diamond** in the middle of a slope changes its pitch; the value is shown in degrees.

Delete removes the roof, and undo brings it back.

## See it in volume

Open the **{{t:views-tab-3d}}** tab in the desktop application ([sections and 3D](vues.md)).

See also: [structure](structure.md), [sections, façades and 3D](vues.md).
