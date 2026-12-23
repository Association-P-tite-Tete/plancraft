---
title: Compliance
help_id: guide.checks
order: 13
---

## Reading the results

In **{{t:menu-view-panels}}**, the **{{t:panel-checks-name}}** panel gathers every check of the
project: country rules, stairs, drainage and kitchen (`checks.run`). The points are grouped into
errors, warnings and advice. The list updates when you change the plan; the
**{{t:panel-checks-source}}** choice shows a single check.

![Checks panel with a rule expanded](/guide/captures/en/conformite.png)

## Going to the object

A click on a point selects the object, opens its level and frames it in the view.

## Understanding a rule

Unfold a point that comes from a rule to read its text, source, version and verification date
(`rules.explain`). The mention **{{t:checks-rule-unverified}}** marks a rule not yet checked against
the official text: verify it before relying on it.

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

## Limits

An empty panel does not guarantee that the project is compliant: only the listed checks are made.
When the project has no country, no regulatory check is made and the panel says so.

See also: [rooms](pieces.md), [plumbing](plomberie.md), [kitchen](cuisine.md).
