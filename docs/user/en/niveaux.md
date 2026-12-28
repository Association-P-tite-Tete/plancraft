---
title: Levels
help_id: guide.levels
order: 7
---

A project starts with a ground floor. Upper floors, a basement and an attic are added in the
**{{t:panel-levels-name}}** panel.

## Add a level

1. Open the **{{t:panel-levels-name}}** panel: + button on the right, or the
   **{{t:menu-view-panels}}** menu.
2. Click **{{t:levels-add-above}}** or **{{t:levels-add-below}}**.
3. Give it a name, then click **{{t:levels-add-ok}}**.

![Levels](/guide/captures/en/niveaux.png)

## Switch level

The buttons in the top bar choose the level you are drawing; when there are too many for the bar, a
list replaces them. To line up the walls of a floor with
those underneath, choose **{{t:levels-ghost-below}}** in **{{t:levels-ghost}}**: the neighbouring level is
shown see-through.

**{{t:levels-roof}}**, last in the bar and first in the panel, shows all the roofs from above, over the
walls in grey ([roof](toiture.md)). Choose a level to go back to it.

## Set the heights

Double-click a value in the table to change it: elevation, storey height, floor thickness.
The ceiling height follows from them. Keep **{{t:levels-propagate}}** ticked so that the floors
above follow.

## Layers

The Layers tab hides or locks a category, for example dimensions or furniture.

## Delete

**{{t:levels-delete}}** removes a level and everything on it; Ctrl+Z brings it back whole. The only
level of a project cannot be deleted.

Commands for an assistant: `level.create`, `level.update`, `level.delete`.

See also: [walls](murs.md), [structure](structure.md), [roof](toiture.md).
