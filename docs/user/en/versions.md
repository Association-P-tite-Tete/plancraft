---
title: Browser or desktop application
help_id: guide.versions
order: 26
---

PlanCraft has two versions: one opens in the browser, with nothing to install, the other is a desktop
application for Windows, macOS and Linux. The project file is the same. The website announces the
versions available.

The Windows installer is not signed yet: Windows shows a warning before running it. The Mac one is
signed and checked by Apple.

![PlanCraft in the browser](/guide/captures/en/versions.png)

## What changes

| | Browser | Desktop |
| --- | --- | --- |
| Draw and edit the plan | yes | yes |
| See 3D, sections and elevations | no | yes |
| Compose a sheet with the mouse | no | yes |
| Export the plan, the sheets and 3D | yes | yes |
| Set a tool before placing (bar below the view) | yes | yes |
| Buyer's pack | no | yes |
| Built-in assistant | no | yes |

## Where your projects are

- **Browser**: in this browser, on this device. The **{{t:web-stored}}** button lists them. Your
  projects are not sent to a server. Clearing the browser data deletes them too: keep a copy with
  **{{t:menu-file-save_as}}**.
- **Desktop**: in the `.plancraft` file you save, wherever you want.

## Move from one to the other

Save the project in a file, then open this file on the other side with **{{t:menu-file-open}}** or by
dropping it in the window.

## Install a new version

- **Browser**: nothing to do, the site always opens the latest version.
- **Desktop**: at startup, a banner at the bottom of the window announces the new version.
  **{{t:update-action-install}}** downloads it and puts it in place, **{{t:update-action-notes}}** shows what
  changes, **{{t:update-action-later}}** closes the banner until the next start. Nothing is installed
  without your click, nor while a project is not saved.

The Help menu, **{{t:update-menu}}**, starts the search whenever you want. An update whose signature is
not PlanCraft's is refused. On Linux, only the AppImage package replaces itself this way; with the DEB
package, download the new version from its notes.

The search sends GitHub the version of PlanCraft, the system and the processor type, nothing else about
you or your projects. To stop it, untick it in the preferences, **{{t:prefs-group-updates}}**.

See also: [getting started](demarrer.md), [solving a problem](depannage.md).
