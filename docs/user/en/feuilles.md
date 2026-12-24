---
title: Page layout
help_id: guide.sheets
order: 16
---

## Sheets

A sheet is a page in the project's paper size (A4, A3…) on which you place views: plan,
elevation, section, 3D. Create it with `sheet.create` and adjust it with `sheet.update`.

![Sheets panel: views to place and title block fields](/guide/captures/en/feuilles.png)

## Title block

The title block fills in the project name, client, scale and date by itself (`titleblock.apply`).
Fill the free fields with `titleblock.set_fields`.

## Revisions

Each issue to the client can be recorded as a revision (`sheet.revision.add`): index, date and
description show in the table above the title block.

See also: [export](export.md), [dimensions](cotes.md).
