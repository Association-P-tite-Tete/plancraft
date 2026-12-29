---
title: AI assistant
help_id: guide.assistant
order: 24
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

## Connect an AI

The first time, **{{t:commandbar-ask}}** opens the **{{t:panel-assistant-name}}** panel. Choose:

- **{{t:assistant-way-key}}**: Mistral, Google, OpenAI, Anthropic or another compatible address. The
  provider's button opens the page where you create your key; paste it, then **{{t:assistant-test}}**.
  Payment must be set up on your account there: a subscription to its application is not always enough.
- **{{t:assistant-way-local}}**: open Ollama or LM Studio, choose a model that can use tools, then
  **{{t:assistant-test}}**. Set its working memory ("Context length") to 64,000, otherwise it cannot read
  a whole project. Nothing is sent over the Internet, unless you turned on LM Link in LM Studio:
  another of your devices may then answer.

The test checks the key, the model and its access to tools, without sending anything from your project.
If it fails, the panel says why and what to do.

For a request, your sentence and the parts of the project needed for the answer are sent to the chosen
provider, which bills its use to your account; the panel gives an estimated price before you start, then
the tokens of the last request. The key is kept in the system keychain, never in the project, and is
sent only to that provider.

Whatever you choose, the AI has the same rights: it suggests, you approve.

## Stay in control

Every assistant action is recorded in the log with its origin and can be undone like yours
(`history.undo`). The assistant reads your preferences but does not change them.

Connecting an assistant is described in the repository's technical MCP guide.

See also: [getting started](demarrer.md).
