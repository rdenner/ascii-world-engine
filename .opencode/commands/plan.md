---
description: Create OpenSpec planning artifacts only
agent: plan
---

Create a complete OpenSpec plan for this request. This command is planning-only; do not edit implementation files or start implementation.

Read `openspec/config.yaml`, the relevant OpenSpec project context, existing specs, and the smallest set of source files needed to ground the proposal.
Use the existing OpenSpec CLI workflow and produce the proposal, design, delta specs, and tasks required by the configured spec-driven schema.
Keep proposal and design artifacts compact. State out-of-scope items and unresolved owner decisions explicitly.
Do not include exploratory findings or planning-chat content in implementation files.

After all required artifacts are ready, report the change name and path and instruct the user to start a fresh implementation session with:

`Implement OpenSpec change openspec/changes/<change-name>/`

User request:
$ARGUMENTS
