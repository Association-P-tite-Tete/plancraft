---
title: Renovation and survey
help_id: guide.renovation
order: 10
---

Draw the house as it is first, then what you demolish and what you build: PlanCraft keeps the three
states in the same plan.

![Partition to demolish and recorded defect](/guide/captures/en/renovation.png)

## Draw the existing state

1. In the top bar, click **{{t:renovation-phase-existing}}**. The banner
   “{{t:renovation-banner-existing}}” reminds you of this mode.
2. Draw the walls, doors and windows as usual.
3. Click **{{t:renovation-phase-new}}**: everything you draw next is new.

An element drawn in the wrong state is corrected with a right-click:
**{{t:renovation-mark-existing}}** or **{{t:renovation-mark-new}}**.

## Demolish

1. In advanced mode, choose **{{t:tool-renovation-demolish}}** (X key). A hatched square follows the
   pointer.
2. Click the existing element to demolish (`phase.demolish`). It stays on the plan, marked to
   demolish.

A new element is not demolished: remove it with Delete.

## Show one state or another

The buttons of the legend, in the bottom bar, choose what the view shows: **{{t:legend-phase-kept}}**,
**{{t:legend-phase-demolished}}**, **{{t:legend-phase-new}}** or **{{t:legend-phase-overlay}}**, which
shows everything.

## Record defects

Crack, damp, damaged wood: note them on the plan during the visit.

1. Choose **{{t:tool-defect-add}}** and click the place: a numbered marker appears (`defect.add`).
   Placed on a wall, it follows the wall when it moves; if the wall is deleted, the marker stays where
   it is.
2. Select the marker to choose its type and its severity from 1 to 3, and to write a comment in
   **{{t:panel-inspector-name}}**.
3. Open the **{{t:panel-defects-name}}** panel with the + button of the right column. It lists the
   markers; drop a photo on a row to add it. Its GPS
   position and file name do not go into the project; tick **{{t:defect-panel-keep-gps}}** first to
   keep the position (JPEG photos only). Undoing that addition is not enough to remove the position
   from the saved file: it stays there as long as the addition can be redone.
4. **{{t:defect-panel-report}}** produces a PDF with the marked plan and the list.

Copying a wall does not copy its markers.

See also: [walls](murs.md), [buyer's pack](dossier.md).
