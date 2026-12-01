---
title: "ADR 0009: Strict ownership audit defaults"
description: "Use exact discovered test ownership and changed-artifact ownership as default review facts."
sidebar_position: 10
---

# ADR 0009: Strict ownership audit defaults

**Status:** Accepted
**Date:** 2026-12-01
**Amends:** ADR 0008 for v0.3.2 diagnostic severity.

## Context

Proof ownership prevents multiple tests from claiming the same obligation, but
an exact discovered test can remain after its specification relation is
removed. Likewise, change validation can identify a changed semantic artifact
without requiring that it have a resolved specification owner. The ownership
facts already exist; both were weaker review defaults than the strict preset's
purpose implies.

## Decision

1. Native-test ownership remains a derived fact in `ProofAssessment`. Standard
   reports an exact active unclaimed test as informational; Strict reports the
   same fact as a warning. Repositories may configure the finding as an error
   when their discovered inventory supports that gate. This does not create a
   Requirement-per-test rule.
2. Changed semantic-artifact ownership is required by default in change
   validation. The existing explicit `require_owned_changes: false` setting
   remains available as a deliberate narrow-scope choice. Support artifacts,
   inactive code, and deleted unowned transitions retain their existing
   handling; individual private helpers do not require authored entries.
3. Presets do not change inventory, Proof ownership, or change facts. Their
   default diagnostic severity remains the only difference. Configured rule
   severity may make an adopted review finding stricter or less visible.
4. Mitase does not run tests, decide assertion meaning, create specification
   entries, or modify a repository. Execution and cleanup remain with external
   repository tooling.

## Consequences

Strict validation makes discovered unclaimed tests visible and change
validation checks exact semantic ownership without requiring a complete
per-symbol authoring catalog. Existing configs that explicitly disable change
ownership continue to express that choice; new and minimal configurations use
the safer default.
