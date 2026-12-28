---
title: Solving a problem
help_id: guide.troubleshooting
order: 28
---

The most common difficulties, and what to do. In every case, Ctrl+Z undoes the last action.

![Help panel](/guide/captures/en/depannage.png)

## I cannot see my plan any more

Click **{{t:menu-view-fit}}**, above the view on the right: the view frames the whole level. If it stays
empty, check the level chosen in the top bar.

## The area of the room does not appear

A room is recognised only when all its walls touch. Look for the open corner, then use
**{{t:tool-wall-extend}}** or **{{t:tool-wall-join}}** ([walls](murs.md)).

## Nothing is placed when I click

- A door or a window is placed on a wall: click on it.
- A stair needs a level above ([structure](structure.md#stair)).
- Some tools wait for the Enter key to finish: guardrail, water network, roof.

## I cannot find a tool

Simple mode hides the advanced tools. Choose **{{t:mode-advanced}}** in the top bar to get
them back. The F1 key opens the help, with a search field.

## 3D or a section does not show

The browser shows only the plan. Open the project in the desktop application
([what changes](versions.md)).

## The browser shows an empty page

The message “This browser offers neither WebGPU nor WebGL2” means that graphics acceleration is off or
that the browser is too old.
Update it, then turn on graphics acceleration in its settings.

## Undo or redo is refused after reopening

After reopening, undo and redo only touch the project. An import that would read a file on your
computer again, such as an IFC, is therefore not redone: import it again.

## The application closed without warning

In the desktop application, PlanCraft sets your unsaved changes aside every two minutes, without
touching your file. The delay is set in the preferences. If this copy cannot be written, the bottom
bar says so: save the project.

At the next start, the **{{t:recovery-title}}** window offers the changes it kept:
**{{t:recovery-restore}}** takes them back, **{{t:recovery-compare}}** shows the difference with the
file, **{{t:recovery-discard}}** moves them to the archives, after a confirmation. If you close the
window without choosing, they are offered again next time. If several projects are offered, take them
back one at a time: the others come back at the next start.

Work put in the archives stays on your computer. To see it again, open **Preferences** (Ctrl+,),
**{{t:prefs-kept-title}}** tab: each line opens as a new project, to save where you like, or can be
deleted for good.

If the same project is open twice, each one has its own copy: closing or saving one does not touch the
work of the other.

## My printed plan is not to scale

In the print window, choose the actual size (100%), never “fit to page” ([exporting](export.md)).

## Report a defect

Describe what you were doing and what happened on
[the issues page](https://github.com/Association-P-tite-Tete/plancraft/issues). This page is public: do
not add any address, name or plan of a real home.

Give the version number too: **{{t:about-menu}}** (PlanCraft menu on Mac, **{{t:menu-help}}** menu
elsewhere, top of the page in the browser), then **{{t:about-copy}}**.
