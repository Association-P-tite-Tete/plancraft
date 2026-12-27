---
title: Electrical
help_id: guide.electrical
order: 11
---

Place sockets, switches and lights on the plan, connect them, then sort them into circuits in the
consumer unit.

## Place devices

1. Open **{{t:trade-electricity}}** and choose **{{t:tool-outlet}}**, **{{t:tool-switch}}** or
   **{{t:tool-light}}**. Advanced mode offers about thirty more.
2. Click against a wall: the device sticks to it and will follow it. A light goes anywhere in the
   room.

Select a device to change its type or height in **{{t:panel-inspector-name}}**.

![Electrical plan](/guide/captures/en/electricite.png)

## Complete the electrics

The software suggests the sockets, lights and switches missing in the rooms of the displayed level,
based on the rules of your country.

1. Give each room its use: bedroom, kitchen, living room…
2. Open the **{{t:panel-checks-name}}** panel and click **{{t:panel-elec-autoplace}}**. In advanced
   mode, the button is also in the **{{t:panel-elec-name}}** panel.
3. The suggested devices appear dashed on the plan. Click **{{t:proposal-banner-apply}}** to place
   them, or **{{t:proposal-banner-discard}}**.

Your own devices are counted and do not move. A single undo removes everything that was placed. Then
move whatever does not suit you. The switches placed are not connected to the lights: do it as shown
below. Also check the bathrooms: distances around the shower or the bath
are not checked.

## Connect a switch to its lights

In advanced mode, choose **{{t:tool-elec-link}}** (L key), click the switch, then each point it
controls, and press Enter. A curved line shows the link.

## Create circuits

1. Place a **{{t:tool-panel}}** with a click on the plan.
2. Open the **{{t:panel-elec-name}}** panel: + button on the right.
3. In **{{t:panel-elec-new-circuit}}**, choose the use: sockets, lighting, cooking…
   The cable size and the breaker rating are suggested.
4. Select the devices on the plan (Shift+click to add more), then click
   **{{t:panel-elec-assign}}** under the circuit. Its mark is written next to each device.

**{{t:panel-elec-diagram}}** draws the diagram of the consumer unit.

## Check

The **{{t:panel-checks-name}}** panel compares the project with the rules of your country, including
those for electrical installations: see [compliance](conformite.md). It does not replace the opinion
of an electrician.

Commands for an assistant: `elec.place`, `elec.link`, `elec.autoplace`, `elec.circuit.create`, `elec.list`.

See also: [plumbing](plomberie.md).
