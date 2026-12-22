---
title: AI assistant
help_id: guide.assistant
order: 12
---

## What the assistant does

An AI assistant (Claude or any MCP-compatible client) drives PlanCraft with the same commands as
you. It can read the project (`project.describe`), draw, dimension and check the rules.

![Assistant log](/guide/captures/en/assistant.png)

## Proposals

For a significant change, the assistant prepares a **proposal** (`proposal.create`): you see the
preview (`proposal.preview`), then accept it (`proposal.apply`) or reject it (`proposal.discard`).
Sensitive operations, such as deleting a load-bearing wall, always ask for your approval.

## Stay in control

Every assistant action is recorded in the log with its origin and can be undone like yours
(`history.undo`). The assistant reads your preferences but does not change them.

Connecting an assistant is described in the repository's technical MCP guide.

See also: [getting started](demarrer.md).
