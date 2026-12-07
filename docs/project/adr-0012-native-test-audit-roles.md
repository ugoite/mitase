---
title: "ADR 0012: Native test audit roles"
description: "Keep one exact Proof owner while auditing supporting and regression tests."
sidebar_position: 13
---

# ADR 0012: Native test audit roles

**Status:** Accepted
**Date:** 2026-12-07
**Amends:** ADR 0008 for explicit native-test review roles and ADR 0009 for
the adopted `MITASE-TEST-001` gate.

## Context

ADR 0005 assigns one exact primary owner to each current Proof. ADRs 0008 and
0009 also expose active native tests without a Proof owner and let repositories
promote that finding to an error. A complete reverse inventory can contain
additional tests that reinforce an existing guarantee or protect an
implementation boundary, without defining a new normative guarantee. Requiring
each one to become a primary Proof owner conflicts with the single-owner rule.

## Decision

1. Keep one eligible exact primary owner per current Proof. Multiple distinct
   exact candidates remain `MITASE-PROOF-003`; the native-test report marks
   those candidates `unknown` with reason `conflicting-proof-owners`.
2. `validation.native_test_audit` optionally points to one repository-relative,
   versioned `mitase/native-test-audit/v1` manifest. Each group has a unique ID,
   one configured inventory profile, a non-empty rationale, and exact canonical
   native-test identities. Group roles are `supports-proof`, with one exact
   current Proof reference, or `regression`, with no Proof reference.
3. A valid audit assignment is a review fact. It does not create a Proof
   owner, obligation, coverage edge, inventory record, execution result, or
   completeness. It is projected on the exact `proofs.native_tests` row.
   Unknown IDs, invalid or duplicate group membership, inactive identities,
   unknown profiles, and invalid Proof references are fixed errors.
4. `MITASE-TEST-001` continues to report active exact tests without a Proof
   owner or a valid audit assignment. Standard reports the fact as info and
   Strict as warning. An explicit `error` override makes the same set a gate.
   Invalid audit entries never exempt a test. Incomplete collections remain
   incomplete and cannot establish that all tests were reviewed.
5. The audit manifest is loaded from the same workspace snapshot as
   `mitase.yaml` and repository inventory. A configured path that cannot be
   read or resolves outside the workspace is rejected. Validation, LSP, graph
   reports, and PR reports consume one shared profile assessment.
6. Changes to an active test's audit assignment are review-required in the PR
   gate. Removing an assignment while the exact test remains active is a
   deterministic regression. Tests removed or known inactive on both
   applicable sides do not require a surviving assignment.
7. The graph exchange contract is `mitase/graph-report/v3`. The PR context
   contract is `mitase/pr-context-report/v7` and includes native-test audit
   assignment changes. These are pre-v1 machine contracts and need no
   compatibility adapter.
8. Native test inventory remains static. Mitase does not execute build scripts,
   test harnesses, or test runners, and it does not assess assertion meaning.

## Consequences

Repositories can keep a complete native inventory, record a concise rationale
for groups of supporting or regression tests, and keep each semantic Criterion
and Proof sparse. The exact identities and their role assignments stay
reviewable in repository files. New and changed assignments receive PR review
context, and unregistered tests remain subject to the existing strict gate.
