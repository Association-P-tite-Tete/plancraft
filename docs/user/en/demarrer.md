---
title: Getting started
help_id: guide.start
order: 1
---

PlanCraft draws house and renovation plans in 2D and 3D. Everything the interface does goes
through a registry **command**: the same action is available from the keyboard, the command line
or an AI assistant.

## Create a project

1. Choose **{{t:menu-file-new}}** (Ctrl+N). The country you choose sets the paper, the
   drawing conventions and the applicable rules; the units, suggested from your preferences, can be
   changed at the **{{t:newproject-step-options}}** step (`project.new` command).
2. Give it a name and the client details in the project information (`project.set_info`).
3. Save with **{{t:menu-file-save}}** (Ctrl+S): a `.plancraft` file holds the whole project
   (`project.save`). The first time, the desktop application asks where to put it; in the browser, the
   project [stays on this device](versions.md#where-your-projects-are).

![Main window](/guide/captures/en/demarrer.png)

## Find your way

- The left column sorts the tools by trade: click a trade, then a tool in the list beside it.
  **{{t:tool-select}}**, in the dark bar below the view, goes back to selection.
- A tool with a shortcut shows its letter in the palette: type it in the view to pick the tool.
  A letter typed while drawing or entering a value does not change the tool.
- The view in the middle shows the current level; **{{t:menu-view-fit}}**, above it on the right,
  frames the whole plan.
- On the right, tabs give the list of objects, the properties of the selected object, the library
  and the log; the “+” button opens the other panels.
- Every action can be undone with **{{t:menu-edit-undo}}** (Ctrl+Z), including the assistant's
  (`history.undo`).

## Select and edit

- Click an element to select it; Shift+click adds it to the selection or removes it.
- Drag a rectangle from left to right to select what it fully contains, from right to left to
  select everything it touches (`selection.set`).
- Drag the central square to move the selection, the circle to rotate it in 15° steps
  (`edit.move`, `edit.rotate`). While dragging, type a distance or an angle, then Enter.
- Ctrl+C, Ctrl+V and Ctrl+D copy, paste and duplicate; Delete removes (`edit.delete`).
- Right-click opens the selection menu: duplicate, mirror, array, delete, properties.

## Use the keyboard only

- F6 moves to the next area of the window (tools, view, command bar, panels), Shift+F6 to the
  previous one; Tab goes from button to button.
- In the view, the arrow keys move a marker on the grid (ten times finer with Shift), Space
  clicks, Enter finishes the drawing. Escape drops it, except for a wall or a
  partition: the segments already placed are kept.
- The **{{t:panel-outline-name}}** panel arranges the objects in a tree: arrow keys to browse
  and expand, Enter to select, Shift+Enter to add to the selection, M to hide.

## Set up the application

Ctrl+, opens the preferences: language, units of new projects, theme, automatic backup. Simple
mode hides advanced settings (`mode.set`).

Next page: [your first plan](premierplan.md), step by step. See also: [walls](murs.md),
[shortcuts](raccourcis.md), [browser or desktop](versions.md).
