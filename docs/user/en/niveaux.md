---
title: Levels
help_id: guide.levels
order: 6
---

## Add a level

A project starts with a ground floor. Add an upper floor or a basement with `level.create`: storey
height and floor thickness are set with `level.update`.

![Levels](/guide/captures/en/niveaux.png)

## Switch level

The level selector in the toolbar changes the level being drawn. The level below can be shown
see-through to line up the walls (`view.set_ghost_level`).

## Delete

`level.delete` removes a level and everything on it; undo brings it back whole.

See also: [walls](murs.md), [rooms](pieces.md).
