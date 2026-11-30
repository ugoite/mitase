---
title: "ADR 0006: External inventory evidence"
description: "Resolve dynamic native test identities and trusted checker entrypoints without moving execution into Mitase."
sidebar_position: 7
---

# ADR 0006: External inventory evidence

**Status:** Accepted  
**Date:** 2026-11-30  
**Amends:** ADR 0005 for v0.3.1 inventory resolution.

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
2. External evidence uses the bounded `mitase/test-inventory/v1` JSON snapshot
   contract. A snapshot binds a repository revision, inventory profile, test
   source files, selection configuration, checker manifests, and checker
   source entrypoints to current repository bytes. Stale, excluded, escaping,
   malformed, or ambiguous evidence is rejected. Partial or unknown evidence
   cannot become an active Proof owner.
3. A registered `mise.toml` check may own a Proof only when the external
   collector names its exact task and resolves it to one exact source symbol.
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
   partial or unknown rather than treated as complete.

## Consequences

The compiler can use exact identities produced by existing Vitest,
Playwright, Deno, and other repository tooling without requiring new
per-test authoring or static interpretation of arbitrary JavaScript
configuration. Strict validation can accept active exact owners from a
complete snapshot while rejecting stale or partial evidence. The snapshot
proves only static registration, identity, and applicability; execution,
assertion quality, and pass/fail status remain the responsibility of the
external CI workflow.

The schema and resolution details are documented in [External test
inventory](./external-test-inventory.md). A future change to accept other
external checker providers or runtime outcomes requires a separate product
decision; it must not weaken exact ownership or the frozen no-execution
boundary.
