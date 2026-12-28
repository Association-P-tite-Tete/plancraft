---
title: Roof
help_id: guide.roof
order: 9
---

The Roof tool covers one building of the current level at once, with two slopes by default.

![Two-slope roof](/guide/captures/en/toiture.png)

## Place the roof

1. Show the top level of the house ([levels](niveaux.md)): its walls must form a closed outline.
2. In **{{t:trade-roof}}**, choose **{{t:tool-roof}}**.
3. In the desktop application, set the shape, the slope and the overhangs in the bar below the view,
   then click **{{t:commandbar-apply}}**. In the browser, click once in the view, then press Enter.

The roof is drawn as a dashed line on the plan (`roof.generate`). Without any setting, it has two
slopes at 35°. Gable walls rise to the slope by themselves.

Select the roof to change its shape, slope, thickness and overhangs in the properties.

## House, garage and garden wall

The roof goes on the largest closed building of the level, then keeps it: enlarging an outbuilding or
drawing a garden wall does not move it. To cover a detached garage, place a second roof: it goes on
the largest building still uncovered. If two are the same size, it is the one on the left. When all of
them are covered, the new roof goes on the largest one, and a message says so.

A party wall that goes on behind the house does not enlarge it: the roof stops at the house.

Two walls that miss each other by 5 cm or less still close the house. Beyond that, or if you delete a
wall, the roof stays in place and a message says that the house is not closed.
If you delete the whole house, its roof is no longer drawn and does not go to the garage: it comes back
when you draw the house again in the same place.

An open porch or canopy attached to the house stays outside the roof. To cover it, select the roof,
then choose **{{t:levels-choice-roof-attached-action}}** in the inspector.

In an older project, the roof keeps the area it had, garden wall and outbuilding included. To limit it
to the house, select it, then choose **{{t:levels-choice-roof-follow-action}}**: its quantities change
too. If you had set a side with no effect, because the roof could not follow the walls, that setting may
now apply: check each slope.

## Cover an annex against the house

For an attached garage, a conservatory or a lean-to, take **{{t:tool-roof-annex}}**, then click in the
room to cover: a line surrounds it when the pointer is over it. The roof stops against the wall of the
house (`roof.generate`).

It has a single slope, at 15°. Select it to change its shape, its pitch and the way the water runs in
**{{t:inspector-title}}**:

- **{{t:inspector-value-outward}}**: the top of the roof is against the house;
- **{{t:inspector-value-inward}}**: the front of the annex is higher, and the water runs against the
  house. A piece of advice reminds you to plan a box gutter; the quantities include it, with its
  downpipe.

If the roof passes in front of an upstairs window, a message says so and blocks nothing.

If the house has no upper floor, its roof already covers the annex: a message then points out the two
roofs on top of each other. PlanCraft does not yet join an annex roof into the roof of the house.

## See all the roofs

In the list of levels, choose **{{t:levels-roof}}**: all the roofs appear from above, with their
slopes, over the walls they cover in grey (`view.show_level`). Click a slope to select its roof.
Picking a tool from another trade, such as the wall, goes back to the level under the roof, where you
can see what you place.

## Add a dormer or a roof window

In **{{t:trade-roof}}**, choose **{{t:tool-dormer}}** or **{{t:tool-roof-window}}**, then click the
place you want on a slope (`dormer.create`, `roof_window.place`). For a dormer, the click sets the foot
of its front. It must fit within the slope: otherwise, click lower or make it smaller.

A dormer that starts from the wall adjusts to its window: its small roof starts 20 cm above it, a little
more in a thick wall, and
follows it when you change it. To choose the height yourself, enter **{{t:inspector-field-height_mm}}**;
clear the field to go back to the window. Dormers already in your projects keep their height.

To change a dormer you have placed, click it with **{{t:tool-select}}**: **{{t:inspector-title}}** shows
its shapes and dimensions. Another shape starts again from its usual slope; clear the
**{{t:inspector-field-slope_deg}}** field to return to it.

The walls and roof of a dormer are drawn without thickness until you give one:
**{{t:inspector-field-cheek_thickness_mm}}**, **{{t:inspector-field-front_thickness_mm}}** and
**{{t:inspector-field-roof_thickness_mm}}**. Enter the real thickness of your build, insulation included:
PlanCraft suggests none. It is taken inwards: the dormer keeps its size seen from outside, and the window
drawn by default shrinks if needed, without changing shape, to stay whole between the side walls and
under the roof. Thicknesses that leave no room for the window are refused. A window whose size you chose
is never changed. The 3D view, sections, quantities and 3D printing use the thickness; IFC export does
not yet. Clear the field to remove it.

## "Check the roof" in the bottom bar

This message appears when a roof is not drawn as you set it (the walls have a shape it cannot follow,
or a dormer no longer fits within its slope), when the house is not closed, or when a garage or an
outbuilding has no roof. Click it: the roof appears, and
**{{t:inspector-title}}** tells you what to do.

## Adjust the roof

With **{{t:tool-select}}**, click the outline of the roof: its handles appear.

- A **square** on the edge moves the eaves or the verge: drag it to change the overhang.
- A **diamond** in the middle of a slope changes its pitch; the value is shown in degrees.

Delete removes the roof, and undo brings it back.

## See it in volume

Open the **{{t:views-tab-3d}}** tab in the desktop application ([sections and 3D](vues.md)).

A sloping ceiling stops at the edge of dormers and roof windows, and their sides are lined up to the
roof. If a ceiling still crosses a window, the **{{t:panel-checks-name}}** panel reports it and gives
the height that clears it. It also reports a ceiling that goes above the roof, as in an extension lower
than the house.

See also: [structure](structure.md), [sections, façades and 3D](vues.md).
