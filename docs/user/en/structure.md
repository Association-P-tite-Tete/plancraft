---
title: Slabs, stairs and linings
help_id: guide.structure
order: 8
---

These tools complete the walls: slabs, floor openings, suspended ceilings, linings, boxings, stairs and
guardrails. They are in **{{t:trade-structure}}**, below the drawing tools. Simple
mode shows the suspended ceiling, the stair and the guardrail; the others need advanced mode.

![Stair in the living room](/guide/captures/en/structure.png)

## Slab, floor opening and suspended ceiling

These three tools draw a closed area. A slab is created by itself under closed rooms; use the tool for
a terrace or a balcony.

- **Inside a room**: choose **{{t:tool-slab}}**, **{{t:tool-shaft}}** or **{{t:tool-dropceiling}}**,
  then Shift+click in the room. The tool takes its outline.
- **By hand**: click each corner, then click the first one again to close.

A floor opening is a hole in the floor, for a stair for instance (`slab_opening.create`).

For an insulated suspended ceiling, enter the thickness of the insulation in
**{{t:inspector-field-insulation}}**, below the view. It counts in the thermal check
([heating](chauffage.md)), the quantities and the section.

## Stair

A stair joins two levels: add the upper floor first ([levels](niveaux.md)).

1. Go back to the starting level and choose **{{t:tool-stair}}**.
2. Click the foot of the stair, then a second point in the climbing direction.
3. The number of steps and the length are computed from the storey height (`stair.create`).

Then select the stair to change its width, its going or its arrival level in
**{{t:panel-inspector-name}}**. The **{{t:panel-checks-name}}** panel reports a stair that is too
steep ([compliance](conformite.md)).

## Guardrail and boxing

1. Choose **{{t:tool-railing}}** or **{{t:tool-boxing}}**.
2. Click the points of the line, then press Enter.

The guardrail follows the clicked line (`railing.create`). The boxing covers a duct or a pipe
(`boxing.create`).

## Lining a wall

A lining adds insulation and a board on one face of a wall.

1. Choose **{{t:tool-lining}}**.
2. In the bar below the view, change the fixing mode, the insulation (10 cm at first) and the board if
   you need to.
3. Click the wall, on the side of the face to line (`lining.create`).

With the keyboard: choose the wall first, then the tool. The side of the wall is then set in the bar,
and **{{t:commandbar-apply}}** adds the lining.

The area of the room shrinks by the thickness of the lining.

See also: [walls](murs.md), [roof](toiture.md).
