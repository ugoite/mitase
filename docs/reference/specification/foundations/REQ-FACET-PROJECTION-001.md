---
title: "REQ-FACET-PROJECTION-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-FACET-PROJECTION-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-FACET-PROJECTION-001#criterion.facet-projection
- REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
- REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
- REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
- REQ-FACET-PROJECTION-001#binding.proof-facet-projection-default
- REQ-FACET-PROJECTION-001#binding.proof-facet-projection-cli-default
- REQ-FACET-PROJECTION-001#binding.proof-facet-projection-declaration-default
- REQ-FACET-PROJECTION-001#binding.proof-facet-projection-opaque-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: governed-by
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
- **relation**: verifies
  - **source**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-cli-default/target.owner-1
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection-cli/proof.default
- **relation**: verifies
  - **source**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-declaration-default/target.owner-1
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration/proof.default
- **relation**: verifies
  - **source**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-default/target.owner-1
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection/proof.default
- **relation**: verifies
  - **source**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-opaque-default/target.owner-1
  - **targets**:
    - REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection
            - **id**: default
      - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/facet_projection.rs
      - **selector**:
        - **kind**: test
        - **name**: facet_projection::tests::projects_multiple_facets_for_one_criterion
- **facet**: (empty)
  - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-cli-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
            - **id**: default
      - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-cli-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: report_facets_projects_proof_evidence_once_at_its_boundary
- **facet**: (empty)
  - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-declaration-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
            - **id**: default
      - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-declaration-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/facet_projection.rs
      - **selector**:
        - **kind**: test
        - **name**: facet_projection::tests::verification_projection_reports_declaration_without_execution_result
- **facet**: (empty)
  - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-opaque-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
            - **id**: default
      - **id**: REQ-FACET-PROJECTION-001#binding.proof-facet-projection-opaque-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/facet_projection.rs
      - **selector**:
        - **kind**: test
        - **name**: facet_projection::tests::keeps_opaque_facets_and_lists_non_semantic_targets

## Criteria

- **id**: REQ-FACET-PROJECTION-001#criterion.facet-projection
  - **implementation_targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **kind**: behavior
  - **statement**: Read-only inspection groups current implementation targets by their explicit Binding facets without inferring required facets.
  - **verification_targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-default/target.owner-1
- **id**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
  - **implementation_targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **kind**: behavior
  - **statement**: The CLI facet report projects the canonical explicit facet and verification relationships.
  - **verification_targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-cli-default/target.owner-1
- **id**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
  - **implementation_targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **kind**: behavior
  - **statement**: Facet projection lists shared Criterion and Contract proof evidence once at its canonical boundary without implying test execution or success.
  - **verification_targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-declaration-default/target.owner-1
- **id**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
  - **implementation_targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
  - **kind**: behavior
  - **statement**: Facet projection preserves opaque project-defined labels and lists resolved non-semantic targets.
  - **verification_targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-opaque-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection
  - **targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
- **relation**: catalog-implementation-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
  - **targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
- **relation**: catalog-implementation-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
  - **targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
- **relation**: catalog-implementation-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
  - **targets**:
    - FEAT-FACET-PROJECTION-001#binding.facet-query/target.facet-projection
- **relation**: catalog-verification-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection
  - **targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-cli
  - **targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-cli-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-declaration
  - **targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-declaration-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-FACET-PROJECTION-001#criterion.facet-projection-opaque
  - **targets**:
    - REQ-FACET-PROJECTION-001#binding.proof-facet-projection-opaque-default/target.owner-1

## Status

- implemented
