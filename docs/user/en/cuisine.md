---
title: Kitchen
help_id: guide.kitchen
order: 13
---

## Cabinets

Place base, wall and tall cabinets with `kitchen.cabinet.place`, or a whole run along a wall with
`kitchen.run.create`. Width, height and fronts are set with `kitchen.cabinet.update`.

![Kitchen](/guide/captures/en/cuisine.png)

## Worktop and appliances

- `kitchen.worktop.create` lays the worktop on the base cabinets; `kitchen.cutout.add` cuts the
  sink or hob opening.
- `kitchen.appliance.place` places oven, hob, dishwasher, fridge.

## Check and present

`kitchen.check` checks each appliance's needs (sockets, water, waste); `kitchen.elevations`
produces the dimensioned wall elevations of the kitchen.

See also: [plumbing](plomberie.md), [electrical](electricite.md).
