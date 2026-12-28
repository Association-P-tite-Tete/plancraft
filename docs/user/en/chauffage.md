---
title: Heating and ventilation
help_id: guide.hvac
order: 13
---

Place the heating and ventilation equipment, enter the insulation, then read the checks in the
**{{t:panel-energy-name}}** panel.

## Place equipment

1. Open **{{t:trade-hvac}}** and choose a piece of equipment: **{{t:tool-hvac-radiator}}**,
   **{{t:tool-hvac-boiler}}**, **{{t:tool-hvac-extract-vent}}**…
2. Click a wall for a radiator, a boiler or an air inlet; click in the room for an outdoor unit, a
   tank, a ventilation unit or an extract vent, placed on the floor or the ceiling.
3. For underfloor heating, draw the outline of the zone and click the first point again.

Select a piece of equipment to enter its power, airflow or height in
**{{t:panel-inspector-name}}**.

## Enter the insulation

In **{{t:panel-inspector-name}}**:

- a wall or a slab shows λ and R for each of its materials; the value applies to the whole project. The R of
  an insulation depends on its thickness: also enter the thickness it is given for;
- a slab without known layers first needs its floor type, in the same panel;
- a window, in a wall or a roof, shows Uw and Sw, a door Ud, its undercut and transfer grille;
- a wall says what it touches where no room is drawn behind it: the outside, a neighbouring building,
  heated or not, or the ground. PlanCraft does not guess it. A party wall with a heated building counts
  no heat loss and is not checked. If only part of the wall is shared, split the wall first
  (`wall.split`);
- a room has the **{{t:inspector-field-heated}}** box.

Insulation laid on a suspended ceiling is entered when drawing the ceiling
([structure](structure.md)): it counts in the floor or attic above. To correct its thickness or give the λ of
the wool, select the room, or the floor above.

The insulation of a pitched roof cannot be described yet: its row says so, and its U is not calculated.

Take these values from the manufacturer's data sheet: PlanCraft does not suggest any.

## Read the checks

Open the **{{t:panel-energy-name}}** panel:

- **{{t:energy-tab-thermal}}** gives the area and U value of each element next to the outside or an
  unheated room, and the gap to the rule for new work. The postcode of the site is required;
- **{{t:energy-tab-ventilation}}** compares the required and installed airflow, room by room.

![Energy panel](/guide/captures/en/chauffage.png)

Each row gives its state and the rule that covers it: "{{t:energy-state-ok}}", the gap to close, the
value to enter, the reason a professional should review it, or "{{t:energy-state-existing}}". A wall that
faces both the outside and a garage has one row for each part.

Only the works are compared to the rule: new walls and floors with an insulating layer, new windows,
and existing walls that get new insulation. A door is compared only if it opens into a room used as
an entrance. Insulation added by changing the type of an existing wall does not show:
draw it as a lining, or mark the wall as new. In zone H3, also enter the ground altitude: the
requirements depend on it.

The thermal report is indicative: it does not count thermal bridges and does not replace a thermal
study or an energy performance certificate.

Below the table, PlanCraft says what it could not check: a room with no use or not closed, no kitchen
found, no rule for the country. Fix these before relying on "{{t:energy-state-ok}}".

Click a row to show the element in the plan. "{{t:energy-rule-unverified}}" marks a rule not yet
checked against the official text: confirm with your professional.

Commands for an assistant: `hvac.place`, `material.set_thermal`, `opening.set_thermal`,
`thermal.report`, `thermal.check`, `ventilation.check`.

See also: [plumbing](plomberie.md), [compliance](conformite.md).
