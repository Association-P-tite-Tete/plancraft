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

## Set up the application

Ctrl+, opens the preferences: language, units of new projects, theme, automatic backup. Simple
mode hides advanced settings (`mode.set`).

Next pages: [walls](murs.md), then [openings](ouvertures.md).
