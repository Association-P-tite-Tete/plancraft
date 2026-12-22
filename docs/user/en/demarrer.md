---
title: Getting started
help_id: guide.start
order: 1
---

PlanCraft draws house and renovation plans in 2D and 3D. Everything the interface does goes
through a registry **command**: the same action is available from the keyboard, the command line
or an AI assistant.

## Create a project

1. Choose **{{t:menu-file-new}}** (Ctrl+N). The project gets your country's profile: units,
   paper, drawing conventions and applicable rules (`project.new` command).
2. Give it a name and the client details in the project information (`project.set_info`).
3. Save with **{{t:menu-file-save}}** (Ctrl+S): a `.plancraft` file holds the whole project
   (`project.save`).

![Main window](/guide/captures/en/demarrer.png)

## Find your way

- The toolbar at the top holds the drawing tools; **{{t:tool-select}}** goes back to selection.
- The view in the middle shows the current level; **{{t:menu-view-fit}}** frames the whole plan.
- The right panel shows the properties of the selected object and the log.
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

## Set up the application

Ctrl+, opens the preferences: language, units of new projects, theme, automatic backup. Simple
mode hides advanced settings (`mode.set`).

Next pages: [walls](murs.md), then [openings](ouvertures.md).
