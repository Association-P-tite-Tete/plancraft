---
title: AI assistant
help_id: guide.assistant
order: 22
---

## What the assistant does

An AI assistant (Claude or any MCP-compatible client) drives PlanCraft with the same commands as
you. It can read the project (`project.describe`), draw, dimension and check the rules.

![Assistant log](/guide/captures/en/assistant.png)

## Proposals

For a significant change, the assistant prepares a **proposal** (`proposal.create`): you see the
preview (`proposal.preview`), then accept it (`proposal.apply`) or reject it (`proposal.discard`).
Sensitive operations, such as deleting a load-bearing wall, always ask for your approval.

In the application, the pending proposal is shown in a banner below the view, whether you asked for it
or a connected agent made it. Its preview is drawn on the plan as a magenta dashed line.
**{{t:proposal-banner-apply}}** (Enter) applies it, **{{t:proposal-banner-edit}}** changes its values,
**{{t:proposal-banner-discard}}** (Esc) removes it. If the project has changed in the meantime, the
proposal is kept and the conflicting objects are outlined.

## Asking inside the application

In the desktop application, **{{t:commandbar-ask}}** opens a field: write what you want, then press
Enter. The assistant answers with a proposal or a question. **{{t:commandbar-dictate}}** opens the same
field for your system's dictation; nothing is sent until you press Enter.

The first time, paste the API key of your account with the provider. It is kept in the system
keychain, never in the project. The text of the request and the parts of the project needed for the
answer are sent to that provider, which bills its use to your account.

## Stay in control

Every assistant action is recorded in the log with its origin and can be undone like yours
(`history.undo`). The assistant reads your preferences but does not change them.

Connecting an assistant is described in the repository's technical MCP guide.

See also: [getting started](demarrer.md).
