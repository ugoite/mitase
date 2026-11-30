---
title: "Mitase 0.3.0 release notes"
description: "The breaking sparse-authoring and proof-ownership release."
sidebar_position: 11
---

# Mitase 0.3.0 release notes

Mitase 0.3.0 is a breaking pre-v1 release. It makes the authoring language
sparse and derives implementation relationships and proof ownership from the
smallest set of independent declarations.

## Changes

- Authoring v3 uses typed collections and ID-keyed mappings. A single
  requirement can state its meaning and link one exact implementation and one
  exact native test; Criterion, Feature, Binding, and Proof nodes are derived
  where their meaning is unambiguous.
- A current Criterion creates a proof obligation. Strict validation requires
  an exact implementation and exactly one active native-test owner. Multiple
  independent observation boundaries can be represented with explicit
  `proofs` entries.
- CLI JSON uses `mitase/cli/v2`. Graph and facet reports plus query, PR, LSP,
  and editor surfaces consume the shared proof assessment and project its
  resolved relationships.
- Inventory and resolution retain exact Rust and TypeScript identities,
  source spans, conditional reachability, and ownership scope. Mitase remains
  read-only and does not execute tests or repository commands.
- Ambiguous or dynamically configured JavaScript/TypeScript test identities
  fail closed and cannot become proof owners. Suite/project qualifiers and
  some Deno/Node runner modes remain limited in v0.3 (#1120, #1121, #1122).
- Self-specification now uses sparse authoring. Release acceptance checks that
  retired parsers, duplicate evaluators, and migration guides are absent from
  active product paths.

## Breaking change

Mitase 0.3.0 accepts `mitase/config/v2` and authoring v3. Previous source and
configuration formats are rejected. CLI responses use `mitase/cli/v2` without
an older output adapter. The v0.3 product does not include a migration command
or compatibility parser. Earlier release tags and artifacts remain immutable
history.

Install the 0.3.0 Unix archive for your supported target, or use the installer
from this release. The installer now selects `v0.3.0` by default.

## Validation

The release gate validates the repository's strict self-specification,
representative Ugoite and facet workspaces, packaged-binary smoke checks, and
the cutover-debt audit. See the [release acceptance record](./release-acceptance.md)
for the M5 resource profile and the
[candidate identity contract](./release-candidate-contract.md) for artifact
verification and promotion details.
