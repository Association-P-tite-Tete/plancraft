---
title: Takeoff and estimate
help_id: guide.takeoff
order: 12
---

## Takeoff

In **{{t:menu-view-panels}}**, the **{{t:panel-takeoff-name}}** panel gives the quantities read from
the plan (`takeoff.compute`), grouped by lot, room or phase. A click on a line selects its objects.

![Quantities panel](/guide/captures/en/metres.png)

## Estimate

The Estimate tab applies your prices to the quantities (`estimate.build`): net total, VAT per rate
and gross total. The margin you type is for reading only: it is not written to the project. A line
without a price is flagged; the price you type joins your library (`pricebook.set`).

## Freezing prices

**{{t:panel-estimate-freeze}}** copies the prices of your library into the project, dated today
(`pricebook.freeze`). The estimate no longer moves when the library changes. A single undo removes
all the frozen prices.

## Spreadsheet

**{{t:panel-takeoff-export}}** writes the open tab as XLSX, ODS or CSV (`takeoff.export`,
`estimate.export`).

See also: [rooms](pieces.md), [exporting](export.md).
