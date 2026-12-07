---
title: "Mitase 0.3.5 release notes"
description: "Exact Rust native-test inventory, packaged proof projection checks, and clearer pull request review output."
sidebar_position: 16
---

# Mitase 0.3.5 release notes

Mitase 0.3.5 makes Rust native-test discovery follow the declarations Cargo
uses and strengthens the evidence shown during release smoke tests and pull
request review. The v0.3 sparse authoring model and Proof ownership semantics
remain in place.

## Changes

- Rust inventory follows nested and inline module declarations, literal
  `#[path]` overrides, Cargo target roots, and supported feature conditions.
  Native test identities include their module path and Cargo harness. If an
  active declaration cannot be resolved exactly, the affected inventory is
  reported as unavailable instead of complete.
- Packaged release smoke validates native-test projection rows, including
  exact identity, ownership status, Proof references, and source location.
- The opt-in pull request gate displays the exact implementation identities
  that were added or removed when a Criterion's implementation changes.
  Structured report output and gate decisions are unchanged.
- The installer selects `v0.3.5` by default. The candidate contract builds
  and verifies the four supported Linux and macOS archives from one source
  revision and promotes those same bytes.

## Compatibility and boundaries

Mitase remains pre-v1. This release does not preserve compatibility with old
internal formats and adds no migration path. Rust inventory remains static:
Mitase does not invoke Cargo tests, read test outcomes, judge assertions, or
modify the repository. Exact identities and ownership relationships describe
what is declared and resolvable in the inspected source.

Custom Cargo test harness representations and `cfg` values produced by build
scripts are outside this release's static Rust inventory support. They are
tracked separately in [#1192](https://github.com/ugoite/mitase/issues/1192) and
[#1193](https://github.com/ugoite/mitase/issues/1193).

Install the 0.3.5 Unix archive for your supported target, or use the
installer; the installer selects `v0.3.5` by default.

## Validation

The release candidate runs the root `mise run ci` gate, the v0.3.5 release
acceptance checks, generated-document freshness, the v0.3 cutover-debt audit,
and native package smoke on all four target runners. See the [release
acceptance record](./release-acceptance.md) and the [candidate identity
contract](./release-candidate-contract.md) for the exact source and artifact
promotion process.
