---
title: Keyboard and mouse shortcuts
help_id: guide.shortcuts
order: 27
---

The gestures and keys to know to draw faster. On a Mac, Cmd replaces Ctrl.

![Shortcut letters in the palette](/guide/captures/en/raccourcis.png)

## Mouse

| Gesture | Effect |
| --- | --- |
| Wheel | zoom around the pointer |
| Drag with the right or middle button | move the view; in 3D, turn |
| Click | select |
| Shift+click | add to the selection or remove from it |
| Right-click | object menu |

## Stylus and fingers

On a tablet, in the browser, a round button in a corner of the plan replaces the tool column on the
left: touch it, then a trade, then a tool.

| Gesture | Effect |
| --- | --- |
| Stylus stroke with a tool | draw: one stroke makes a wall or a partition |
| Stylus tap | place a point, a device or a piece of furniture; select |
| Finish button in the bar | end a drawing placed point by point |
| One finger | move the view; without a stylus, draw |
| Stylus button | object menu, or move the view |
| Two fingers | move the view and zoom |
| Long press on the chosen object | object menu |
| Long press on the round button | choose the corner it sits in (`ui.layout.set`) |

A hand resting on the screen during a stroke is ignored.

## On a phone

The plan takes the top of the screen; everything else is under the thumb. The bottom bar leads to
**{{t:nav-plan}}**, **{{t:nav-survey}}**, **{{t:nav-sheets}}** and **{{t:nav-journal}}**. Just above
it:

- **{{t:nav-tools}}** opens the trades, then their tools;
- **{{t:commandbar-ask}}** opens the request to the assistant, press and hold to dictate; in the browser,
  the assistant still points to the desktop application;
- **{{t:nav-menu}}** gathers files, levels, the mode, the saved state and the alerts.

One finger moves the plan while no tool is chosen; two fingers zoom. On a chosen object, a finger on
a handle moves that handle. With the phone on its side, the open sheet sits to the right of the plan.
Typing the name of a tool to find it is not offered on a phone: use **{{t:nav-tools}}**. A very narrow
window on a computer gets the same layout.

## Tools

| Key | Tool |
| --- | --- |
| M | {{t:tool-wall}} |
| C | {{t:tool-partition}} |
| X | {{t:tool-renovation-demolish}} |
| P | {{t:tool-door}} |
| F | {{t:tool-window}} |
| B | {{t:tool-brush}} |
| I | {{t:tool-eyedropper}} |
| L | {{t:tool-elec-link}} |
| E | {{t:tool-plumb-network}} |
| D | {{t:tool-dimension}} |

## While drawing

| Key | Effect |
| --- | --- |
| Digits then Enter | give the exact length |
| Enter | finish |
| Escape | wall and partition: finish and keep what is placed; other tools: give up |
| Escape, with nothing being drawn | go back to selection |
| Alt held down | suspend snapping |
| F9 | show or hide the grid |
| F10 | lock or free the angles |
| F, G | flip the door to the other side, change its hinges |
| Tab | change the direction of a dimension |

## File and edit

| Key | Effect |
| --- | --- |
| Ctrl+O, Ctrl+S | open, save |
| Ctrl+E, Ctrl+P | export, print |
| Ctrl+Z, Ctrl+Shift+Z | undo, redo |
| Ctrl+C, Ctrl+V, Ctrl+D | copy, paste, duplicate |
| Delete | delete the selection |
| R | rotate the selection |
| Ctrl+, | preferences |
| F1 | help for the tool or the panel |

In the desktop application only: Ctrl+N creates a project, Ctrl+0 frames the whole plan, Ctrl+Tab goes to
the next view. Ctrl+W closes the view on screen; once only the plan is left, it closes the project.

## Change a shortcut

1. Open **Preferences** (Ctrl+,), then the **{{t:keymap-title}}** tab.
2. Search for the tool or the menu entry, then click its key.
3. Type the new shortcut. It works at once, without a restart.

Escape keeps the current shortcut, Delete removes it. A tool takes a single letter, Ctrl
with a letter, or a function key. A menu needs Ctrl or a function key. R, F1, F6, F9 and F10 keep their
role. If the key is already in use, the name of the action that holds it appears below
the row. The arrow to the right of a row and **{{t:keymap-reset-all}}** go back to the original shortcuts.

**{{t:keymap-cheatsheet}}** writes a page to print, with the shortcuts you chose. It is also in the
**{{t:menu-help}}** menu of the desktop application.

Drawing without a mouse: see [use the keyboard only](demarrer.md#use-the-keyboard-only).
