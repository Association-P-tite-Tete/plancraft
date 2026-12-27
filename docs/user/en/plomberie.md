---
title: Plumbing
help_id: guide.plumbing
order: 12
---

Place the sanitary fixtures, then draw the water supplies and the drains that serve them.

## Place fixtures

1. Open **{{t:trade-water}}** and choose **{{t:tool-sink}}**, **{{t:tool-wc}}** or
   **{{t:tool-shower}}**. Advanced mode adds the bathtub, the kitchen sink, the washing machine, the
   hot water tank…
2. Click near a wall: the fixture backs onto it.

Select a fixture to change its size or rotation in **{{t:panel-inspector-name}}**. Its water and
drain points are drawn on the symbol.

![Plumbing plan](/guide/captures/en/plomberie.png)

## Draw the networks

In advanced mode:

1. Choose **{{t:tool-drop}}** for water or **{{t:tool-drain}}** for waste.
2. Click the fixture, then each change of direction.
3. Enter ends the drawing.

Cold water is blue, waste is brown. A red message about the slope appears when the water would not
flow: draw towards a stack that is lower down.

## Check

The `plumb.check` command reports fixtures that are not connected, slopes that are too low and
opposite flow directions.

Commands for an assistant: `plumb.fixture.place`, `plumb.pipe.create`, `plumb.pipe.update`.

See also: [electrical](electricite.md), [heating and ventilation](chauffage.md), [kitchen](cuisine.md).
