---
title: "ADR 0006: External inventory evidence"
description: "Resolve dynamic native test identities and trusted checker entrypoints without moving execution into Mitase."
sidebar_position: 7
---

# ADR 0006: External inventory evidence

**Status:** Accepted
**Date:** 2026-11-30, amended for v0.3.3
**Amends:** ADR 0005 for v0.3.1 inventory resolution; amendments define v0.3.2 identity checks and v0.3.3 strict completeness behavior.

## Context

ADR 0005 makes exact static native test identity a prerequisite for Proof
ownership. That boundary is sound, but repositories also use existing runner
APIs and dynamic configuration to collect tests. Deno tasks can delegate to
Vitest or Playwright while their active configuration lives in JavaScript or
TypeScript. Guessing from a manifest or source filename would make those
identities unreliable; requiring each test or runner command to be copied into
Mitase authoring would recreate the duplicated inventory that sparse
authoring removed.

Some repositories also have independent trusted checks that are not tests,
such as a registered parity check. A command string or task name alone is not
a behavioral proof. The exact registered check must resolve to a source
entrypoint whose static identity and current contents Mitase can verify.

## Decision

1. Existing static inventory providers remain the preferred source of native
   identities. An external repository collector may supply exact test
   declarations when static discovery cannot resolve the runner's selected
   inventory. It records runner identity and version, exact source identity,
   selection inputs, source location, and applicability. Mitase does not
   invoke the collector or runner.
2. External evidence uses the bounded `mitase/test-inventory/v2` JSON snapshot
   contract. A snapshot binds a repository revision, inventory profile, test
   source files, selection configuration, checker manifests, and checker
   source entrypoints to current repository bytes. Stale, excluded, escaping,
   malformed, or ambiguous evidence is rejected. Configured Vitest and
   Playwright scopes are derived from discovered runner configuration files;
   direct Deno test scopes are derived from `deno.json` and `deno.jsonc` tasks
   and their statically bounded arguments. If a direct task has dynamic or
   unsupported selection syntax, the manifest root is required instead of
   omitting the scope. An absent collection is reported as `missing`, not
   complete. Partial or
   unknown test evidence cannot become an active Proof owner. A selected
   collection may resolve an exact active owner, but its scope remains
   `selected-only`.
3. A registered `mise.toml` check may own a Proof only when the external
   collector names an exact task present in the current `[tasks]` table and
   resolves it to exactly one active source symbol. File digest validation
   does not replace either identity check. Distinct tasks in one manifest are
   distinct checker artifacts; path and an optional test identity are not a
   merge key.
   Authoring names the task identity with `mise.toml#check=<task>`; commands,
   arguments, environment, and results are never copied into Mitase data.
   Other arbitrary scripts and task declarations are not promoted to owners.
4. The external snapshot is a temporary file outside the repository checkout,
   selected through `MITASE_TEST_INVENTORY`. It is an input to inventory
   resolution, not a new source of specification intent. No tests are run and
   no results or assertion semantics are inferred.
5. Dynamic runner configuration remains outside Mitase. The snapshot contract
   does not require a particular runner, CI platform, collector implementation,
   or repository-specific adapter. Unresolved discovery must be reported as
   partial or unknown rather than treated as complete. Required scopes are
   derived from repository manifests; exact collections and identities are
   reported by the native collector. Input digests bind declared inputs but
   cannot prove that no applicable test was omitted. `complete` remains a
   trusted collector assertion, and CI is responsible for validating the
   collection command and result. Inventory completeness does not assert that
   tests were executed or passed.
6. Every configured runner scope is assessed from the resolved snapshot. A
   `complete` scope is accepted; `missing`, `selected-only`, `partial`, and
   `unknown` each produce `MITASE-INVENTORY-002` (Warning in Standard, Error
   in Strict by default). Repositories may configure a weaker severity when
   they intentionally validate a subset. An invalid or stale snapshot remains
   the fixed `MITASE-INVENTORY-001` error and does not emit a duplicate
   completeness finding.
   Repository fixtures are not implicitly production runner scopes: the
   Mitase self-workspace excludes `fixtures/**`, and acceptance evaluates each
   fixture as its own workspace with its own configured inventory boundary.
7. Checker evidence retains the exact registered Mise task identity, manifest,
   resolved source entrypoint, and the basis for the task-to-entrypoint
   relation. Task registration is confirmed from `mise.toml`. Mitase marks a
   relation `manifest-direct-script` only for a shell-free `deno run` command
   with one literal script path equal to the entrypoint path. This confirms
   file launch identity, not that the selected symbol runs or that its checks
   pass. Wrappers, composed tasks, quoted or dynamic commands, and other
   launchers remain `external-collector` evidence. The exact entrypoint must
   still resolve to one active source symbol. Mitase does not interpret or
   execute the task.

## Consequences

The compiler can use exact identities produced by existing Vitest,
Playwright, Deno, and other repository tooling without requiring new
per-test authoring or static interpretation of arbitrary JavaScript
configuration. Strict validation can accept active exact owners only when
all configured inventory scopes are complete; incomplete scope states fail
by default while remaining explicitly diagnosable in Standard. The snapshot
proves only static registration, identity, and applicability; execution,
assertion quality, and pass/fail status remain the responsibility of the
external CI workflow.

The schema and resolution details are documented in [External test
inventory](./external-test-inventory.md). A future change to accept other
external checker providers or runtime outcomes requires a separate product
decision; it must not weaken exact ownership or the frozen no-execution
boundary.
