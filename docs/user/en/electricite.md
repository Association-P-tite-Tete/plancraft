---
title: Electrical
help_id: guide.electrical
order: 11
---

## Place devices

Sockets, switches, light points and equipment are placed with `elec.place`. A wall device snaps to
the nearest wall and follows it; symbols follow the project's drawing conventions.

![Electrical plan](/guide/captures/en/electricite.png)

## Controls and circuits

- Link a switch to the points it controls with `elec.link`.
- Create the distribution board (`elec.panel.create`) and its circuits (`elec.circuit.create`),
  then assign the devices (`elec.circuit.assign`).

## Check

`rules.check` compares the project with the country's rules, including those for the electrical
installation, and lists the gaps. `elec.list` gives the device inventory.

See also: [plumbing](plomberie.md).
