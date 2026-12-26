---
title: Compliance
help_id: guide.checks
order: 20
---

## Reading the results

In **{{t:menu-view-panels}}**, the **{{t:panel-checks-name}}** panel gathers every check of the
project: country rules, stairs, drainage, electricity and kitchen (`checks.run`). The points are
grouped into errors, warnings and advice. The list updates when you change the plan; the
**{{t:panel-checks-source}}** choice shows a single check.

![Checks panel with a rule expanded](/guide/captures/en/conformite.png)

## Going to the object

A click on a point selects the object, opens its level and frames it in the view.

## Understanding a rule

Unfold a point that comes from a rule to read its text, source, version and verification date
(`rules.explain`). The mention **{{t:checks-rule-unverified}}** marks a rule not yet checked against
the official text: verify it before relying on it.

## Electrical installation

As soon as a device or a panel is drawn, the installation is compared with the housing rules in force
at the project date (`elec.check`):

- sockets, lighting points and controls of each room, by use and area;
- a circuit reserved for each large appliance and for the kitchen sockets;
- outlets, cable and breaker of each circuit, residual current devices of the panel.

What could not be checked appears as advice: room without a use, no panel, sockets and lamps on no
circuit. In a living room open to a kitchen, the limit between the two is not drawn: its findings are
warnings, to be verified.

A switch placed in the hallway counts for the room it lights if it is [linked](electricite.md) to its
lamp. Shower room zones and communication outlets are not checked. These rules come from public guides, not
from the text of the standard, and the panel says so at the top: have the installation approved by an electrician.

## Decent housing

In advanced mode, the **{{t:panel-decency-title}}** tab checks, dwelling by dwelling, that one main
room reaches the area and the height, or the volume, of the country's rule (`decency.check`). Each
criterion shows the measured value and the minimum. Under a sloped ceiling, the height used is the
lowest of the habitable part, and the volume follows the slope. A room with no ceiling defined takes
the level height, and the panel says so. A divided project gives one result
per dwelling lot.

![Decent housing tab](/guide/captures/en/conformite-decence.png)

This check stops at the national criterion. Local health regulations may be stricter: check them with
the town hall. A house share with individual leases has its own criteria, which PlanCraft does not
check.

## What is checked, and what is not

Below the results, the panel says how many country rules were compared with the plan. The list of
rules that were not evaluated unfolds: each rule opens on its text, and the check that covers it
separately is named when there is one. The others are for you to check. Two more lists name the rules
with nothing to compare in the plan and those that the chosen profile leaves out.

The **{{t:panel-checks-profile}}** list sets the regulatory profile of the project (new for sale, new for yourself, renovation, rental):
only the rules that concern it are applied. With the Rental profile, the stair of a new house built to
be rented is not checked: the panel says so.

On upper floors, a low window gives a warning as long as no protection is drawn. Place a high enough
guardrail right at the window, across its full width, or draw the balcony floor and its guardrail.

## Limits

An empty panel does not guarantee that the project is compliant: only the listed checks are made.
When no rule could be compared with the plan, the panel says so at the top.
When the project has no country, no regulatory check is made and the panel says so.

See also: [rooms](pieces.md), [plumbing](plomberie.md), [kitchen](cuisine.md).
