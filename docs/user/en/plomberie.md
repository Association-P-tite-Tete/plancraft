---
title: Plumbing
help_id: guide.plumbing
order: 12
---

## Fixtures

Washbasin, shower, bathtub, WC and sink are placed with `plumb.fixture.place`; each carries its
connection points (cold water, hot water, waste).

![Plumbing plan](/guide/captures/en/plomberie.png)

## Networks

Draw the pipes with `plumb.pipe.create`: diameter, material and slope are set with
`plumb.pipe.update`. Connections to fixtures and wall crossings are computed for you.

## Check

`plumb.check` reports unconnected fixtures, waste slopes that are too low and reversed flow
directions.

See also: [electrical](electricite.md), [kitchen](cuisine.md).
