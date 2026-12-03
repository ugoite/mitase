---
title: "FEAT-CLI-001"
description: "Expose workspace validation and deterministic read-only specification discovery."
---

# FEAT-CLI-001

> Feature · `docs/mitase/specification.yaml`

Expose workspace validation and deterministic read-only specification discovery.

## Anchors

- FEAT-CLI-001#binding.facet-cli

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.assessment-status
  - **targets**:
    - REQ-CLI-001#criterion.graph-assessment-status
- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.cli-run
  - **targets**:
    - REQ-CLI-001#criterion.cli-contract
- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.configured-profile-check
  - **targets**:
    - REQ-CLI-001#criterion.configured-profile-validation
- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.graph-assessment
  - **targets**:
    - REQ-CLI-001#criterion.graph-assessment-status
- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.graph-assessment
  - **targets**:
    - REQ-CLI-001#criterion.graph-native-test-audit
- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.graph-assessment
  - **targets**:
    - REQ-INVENTORY-001#criterion.checker-evidence-projection
- **relation**: satisfies
  - **source**: FEAT-CLI-001#binding.facet-cli/target.pr-regression-gate
  - **targets**:
    - REQ-CLI-001#criterion.pr-regression-gate-cli

## Bindings

- **facet**: cli
  - **id**: FEAT-CLI-001#binding.facet-cli
  - **owns**:
    - **adapter**: rust
      - **id**: scope-1
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::Cli
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-2
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::ValidationInputs
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-3
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::run_validate
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-4
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::parse_cli_baseline
      - **supports**:
        - (empty list)
    - **adapter**: rust
      - **id**: scope-5
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: module
        - **name**: lib::validation_inputs_for_cli
      - **supports**:
        - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-CLI-001#criterion.graph-assessment-status
          - **kind**: satisfies
      - **id**: FEAT-CLI-001#binding.facet-cli/target.assessment-status
      - **lifecycle**: present
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: assessment_status
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-CLI-001#criterion.cli-contract
          - **kind**: satisfies
      - **id**: FEAT-CLI-001#binding.facet-cli/target.cli-run
      - **lifecycle**: present
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-CLI-001#criterion.configured-profile-validation
          - **kind**: satisfies
      - **id**: FEAT-CLI-001#binding.facet-cli/target.configured-profile-check
      - **lifecycle**: present
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run_check
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-CLI-001#criterion.graph-assessment-status
          - **kind**: satisfies
        - **criterion**: REQ-CLI-001#criterion.graph-native-test-audit
          - **kind**: satisfies
        - **criterion**: REQ-INVENTORY-001#criterion.checker-evidence-projection
          - **kind**: satisfies
      - **id**: FEAT-CLI-001#binding.facet-cli/target.graph-assessment
      - **lifecycle**: present
      - **path**: src/query.rs
      - **selector**:
        - **kind**: symbol
        - **name**: GraphResult
    - **adapter**: rust
      - **claims**:
        - **criterion**: REQ-CLI-001#criterion.pr-regression-gate-cli
          - **kind**: satisfies
      - **id**: FEAT-CLI-001#binding.facet-cli/target.pr-regression-gate
      - **lifecycle**: present
      - **path**: src/lib.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run_report_pr

## Status

- implemented
