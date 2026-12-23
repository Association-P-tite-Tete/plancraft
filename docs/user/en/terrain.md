---
title: Site and sun
help_id: guide.site
order: 15
---

## Finding the parcel

In the Site panel, type an address or a cadastral reference, then “{{t:site-panel-search}}”: the nearest parcels are
listed (`cadastre.search`). Clicking a parcel imports its official outline and, when the box is
ticked, the existing buildings (`site.parcel.import_cadastre`). The search only runs when you ask
for it, and can be cancelled.

![Site panel](/guide/captures/en/terrain.png)

If the land registry service does not respond, draw the outline with the “{{t:tool-site-parcel}}” tool of the Site
trade (`site.parcel.set`).

## North, altitude and site features

Turn the north arrow or type the angle (`site.set_north`); on the keyboard, the arrow keys turn it
by one degree. The ground altitude is given in metres above sea level (`site.set_altitude`). The
tools of the Site trade place trees, access points, utilities and fences (`site.feature.place`).

## Site plan

“{{t:site-panel-siteplan-create}}” (`siteplan.create`) opens it in a tab; “{{t:site-panel-setbacks}}” adds the
distances from the house to the parcel limits (`siteplan.setback_dims`).

## Sun

Importing the parcel fills in the latitude and longitude; otherwise type them. Set the date and
time: the shadows of the 3D view follow (`sun.set`). In the
desktop application, the sun study writes one image per step to a folder (`sun.study`).

See also: [levels](niveaux.md), [page layout](feuilles.md).
