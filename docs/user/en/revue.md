---
title: Sharing for review
help_id: guide.review
order: 19
---

A client or a contractor can look at your plan, measure and leave remarks in their browser, without
installing PlanCraft and without being able to change your project.

![Remarks panel](/guide/captures/en/revue.png)

## Sending the plan

1. Open the **{{t:panel-issues-name}}** panel with the + button of the right column.
2. Click **{{t:export-format-review}}** (`review.export`). The desktop application writes a folder: send all of
   it, or just its `index.html` file. The browser version puts that page straight into your downloads.
3. Send the file by email or by message.

To attach only some of the sheets, or none, use **{{t:menu-file-export}}** and tick them.

## What the page holds

Anyone who has the file can see all of it: read it again before sending. It holds:

- the plan of **every level**, with room names, dimensions, texts and the defects noted during a
  visit;
- the chosen **sheets**, with their title block: your company, the client and the address if they are
  on it.

What you have hidden in the plan (a trade, an object, a layer) is left out of the page. To show it
anyway, use **{{t:menu-file-export}}** and tick
**{{t:export-option-review-export-include-hidden}}**. Sheets always keep all their content.

The page does not hold your project file.

## What the person sees

They double-click the file to open it, even offline. They pick a level, hide a trade, then:

- **{{t:review-measure}}**: they touch two points and read the distance;
- **{{t:review-remark}}**: they touch a spot, write their remark and their name;
- **{{t:review-pdf}}**: they get your sheets, to scale.

When they are done, **{{t:review-send}}** puts a `.bcf` file in their downloads. They send it back to
you.

## Reading the remarks

Drop the file you received onto the view, or click **{{t:issue-panel-import}}** (`bcf.import`). The
**{{t:panel-issues-name}}** panel lists them. Click a remark to go to the spot and select the object it
points to (`issue.open`). A target marks the exact spot. Opening the same file again does not create duplicates.

BCF is an open format: an architect or an engineering office can send you remarks the same way from
their own software, in version 3.0.

See also: [exporting](export.md), [sheets](feuilles.md).
