---
name: maintaining-documentation
description: Maintains accurate, consistent Virtual Desktop Rail contributor documentation. Use when adding, modifying, or removing functionality, changing development processes, or identifying outdated, incomplete, or misleading documentation.
---

# Maintain Virtual Desktop Rail documentation

Read [the contributor index](../../../.devdocs/README.md) and the relevant subject
document. Check current claims against the implementation, tests, and existing
guidance.
When changing native behavior, presentation, performance expectations or verification
claims, read the relevant subject in
[Engineering evidence](../../../.devdocs/Engineering-Evidence.md).

Write for a contributor trying to understand or change the app. Start with what the
app promises, then follow the events, decisions, effects, and observations that make
it work. Explain the constraints behind consequential choices and the specific
tradeoffs that ruled out plausible alternatives. Keep details that govern correctness
or help diagnose a failure. Link to the user guide for controls and to source for
implementation details that are easy to look up.

Revise the owning section in place when behavior changes. Give durable knowledge one
home. Apply the same standard to focused documents under `.devdocs`.

- **Architecture** explains the current design. Preserve the rules for live identity,
  focus, action ordering, fresh baselines and keeping blocking work off the UI thread.
- **Development** gives reproducible build, run, package and contribution procedures.
- **Testing** explains how to verify behavior and what each method establishes.
- **Engineering evidence** retains experiments, measured baselines, rejected
  alternatives and verification limitations that cannot be recovered from code.
  Organize entries by subject with finding, relevance, environment/build, method,
  limitations, source and supersession status; its introduction defines the format.
- **Troubleshooting** describes recurring symptoms, known causes and discriminating
  checks. Capture the lesson from an investigation in present tense.
- **Status and roadmap** tracks current limitations, unresolved verification and
  decisions with their acceptance criteria. Close resolved items in place.

A rejected design belongs in Architecture when its rationale still explains the current choice.
A finding from a run belongs in Engineering evidence when it informs future work
but cannot be recovered from code. Link to it from the current contract, procedure
or open question it supports. Keep routine results in PRs or CI.

Before removing or condensing documentation, compare the old and new text. Account
for each durable finding by retaining it, linking to its existing home, or identifying
why it is obsolete. Preserve scoped results and failed experiments with their limits;
historical evidence does not certify current builds. Update superseded entries in
place and repair inbound links.

Review the diff for stale claims, duplicate guidance and broken links. Each retained
detail should explain the design, enable a procedure, diagnose a recurring failure
or inform a current decision. Report task-specific verification with the change.
