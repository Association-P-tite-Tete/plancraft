---
title: Dimensioning the plan
help_id: guide.dimensions
order: 6
---

## Automatic dimensions

Outer and inner dimension chains are computed from the walls and openings (`dimension.auto`).
Their style (unit, precision, arrows) is set with `dimension.auto_style`.

![Dimensioned plan](/guide/captures/en/cotes.png)

## Manual dimensions

Add a dimension between two points or two walls with `dimension.create`: it stays attached to the
objects and follows them when they move. A dimension whose object disappears is removed with it.

## Temporary dimensions

While moving, temporary dimensions show the distances to nearby walls (`dimension.temporary`);
type a value to place the object exactly.

See also: [sheets](feuilles.md).
