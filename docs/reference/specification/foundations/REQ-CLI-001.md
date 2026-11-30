---
title: "REQ-CLI-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-CLI-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-CLI-001#criterion.cli-contract
- REQ-CLI-001#criterion.graph-assessment-status
- REQ-CLI-001#criterion.graph-native-test-audit
- REQ-CLI-001#binding.proof-cli-contract-default
- REQ-CLI-001#binding.proof-graph-assessment-status-default
- REQ-CLI-001#binding.proof-graph-native-test-audit-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-CLI-001#criterion.cli-contract
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.default
- **relation**: governed-by
  - **source**: REQ-CLI-001#criterion.graph-assessment-status
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.default
- **relation**: governed-by
  - **source**: REQ-CLI-001#criterion.graph-native-test-audit
  - **targets**:
    - POL-AUTHORITY-001#rule.repository-meaning
    - POL-EVIDENCE-001#rule.default
- **relation**: verifies
  - **source**: REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
  - **targets**:
    - REQ-CLI-001#criterion.cli-contract/proof.default
- **relation**: verifies
  - **source**: REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
  - **targets**:
    - REQ-CLI-001#criterion.graph-assessment-status/proof.default
- **relation**: verifies
  - **source**: REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1
  - **targets**:
    - REQ-CLI-001#criterion.graph-native-test-audit/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-CLI-001#binding.proof-cli-contract-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:tests/cli.rs::test::&#123;"provider":"rust","name":"current_workspace_check_uses_the_cli_v2_envelope","harness":"Cargo.toml::cli"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CLI-001#criterion.cli-contract
            - **id**: default
      - **current**: True
      - **id**: REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: current_workspace_check_uses_the_cli_v2_envelope
- **facet**: (empty)
  - **id**: REQ-CLI-001#binding.proof-graph-assessment-status-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:tests/cli.rs::test::&#123;"provider":"rust","name":"report_graph_reports_partial_ownership_status","harness":"Cargo.toml::cli"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CLI-001#criterion.graph-assessment-status
            - **id**: default
      - **current**: True
      - **id**: REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: report_graph_reports_partial_ownership_status
- **facet**: (empty)
  - **id**: REQ-CLI-001#binding.proof-graph-native-test-audit-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:tests/cli.rs::test::&#123;"provider":"rust","name":"cli_loads_an_exact_external_runner_inventory_from_outside_the_checkout","harness":"Cargo.toml::cli"&#125;
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-CLI-001#criterion.graph-native-test-audit
            - **id**: default
      - **current**: True
      - **id**: REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1
      - **lifecycle**: present
      - **path**: tests/cli.rs
      - **selector**:
        - **kind**: test
        - **name**: cli_loads_an_exact_external_runner_inventory_from_outside_the_checkout

## Criteria

- **id**: REQ-CLI-001#criterion.cli-contract
  - **implementation_targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
  - **kind**: behavior
  - **statement**: The CLI exposes canonical workspace validation and deterministic read-only specification discovery through stable commands.
  - **verification**: declared
  - **verification_targets**:
    - REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
- **id**: REQ-CLI-001#criterion.graph-assessment-status
  - **implementation_targets**:
    - FEAT-CLI-001#binding.facet-cli/target.assessment-status
    - FEAT-CLI-001#binding.facet-cli/target.graph-assessment
  - **kind**: behavior
  - **statement**: The graph report separates complete inventory discovery from partial ownership assessment and reports the same aggregate status in its CLI envelope.
  - **verification**: declared
  - **verification_targets**:
    - REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
- **id**: REQ-CLI-001#criterion.graph-native-test-audit
  - **implementation_targets**:
    - FEAT-CLI-001#binding.facet-cli/target.graph-assessment
  - **kind**: behavior
  - **statement**: The graph report shows exact discovered native test ownership and source provenance while preserving partial inventory scopes.
  - **verification**: declared
  - **verification_targets**:
    - REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-CLI-001#criterion.cli-contract
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
- **relation**: catalog-implementation-targets
  - **source**: REQ-CLI-001#criterion.graph-assessment-status
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.assessment-status
    - FEAT-CLI-001#binding.facet-cli/target.graph-assessment
- **relation**: catalog-implementation-targets
  - **source**: REQ-CLI-001#criterion.graph-native-test-audit
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.graph-assessment
- **relation**: catalog-verification-targets
  - **source**: REQ-CLI-001#criterion.cli-contract
  - **targets**:
    - REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-CLI-001#criterion.graph-assessment-status
  - **targets**:
    - REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-CLI-001#criterion.graph-native-test-audit
  - **targets**:
    - REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-CLI-001#criterion.cli-contract
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.cli-run
- **relation**: implementation-targets
  - **source**: REQ-CLI-001#criterion.graph-assessment-status
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.assessment-status
    - FEAT-CLI-001#binding.facet-cli/target.graph-assessment
- **relation**: implementation-targets
  - **source**: REQ-CLI-001#criterion.graph-native-test-audit
  - **targets**:
    - FEAT-CLI-001#binding.facet-cli/target.graph-assessment
- **relation**: verification-targets
  - **source**: REQ-CLI-001#criterion.cli-contract
  - **targets**:
    - REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-CLI-001#criterion.graph-assessment-status
  - **targets**:
    - REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-CLI-001#criterion.graph-native-test-audit
  - **targets**:
    - REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1

## Status

- implemented

## Verification Claims

- **assessment**:
    - **proof**:
      - **criterion**: REQ-CLI-001#criterion.cli-contract
      - **id**: default
    - **status**: valid
    - **verification**: REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CLI-001#criterion.cli-contract
    - **id**: default
  - **verification**: REQ-CLI-001#binding.proof-cli-contract-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-CLI-001#criterion.graph-assessment-status
      - **id**: default
    - **status**: valid
    - **verification**: REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CLI-001#criterion.graph-assessment-status
    - **id**: default
  - **verification**: REQ-CLI-001#binding.proof-graph-assessment-status-default/target.owner-1
- **assessment**:
    - **proof**:
      - **criterion**: REQ-CLI-001#criterion.graph-native-test-audit
      - **id**: default
    - **status**: valid
    - **verification**: REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-CLI-001#criterion.graph-native-test-audit
    - **id**: default
  - **verification**: REQ-CLI-001#binding.proof-graph-native-test-audit-default/target.owner-1
