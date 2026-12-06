---
title: "REQ-LSP-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-LSP-001

> Requirement · `docs/mitase/specification.yaml`

## Anchors

- REQ-LSP-001#criterion.lsp-diagnostics
- REQ-LSP-001#criterion.lsp-navigation
- REQ-LSP-001#criterion.lsp-profile-diagnostics
- REQ-LSP-001#binding.proof-lsp-diagnostics-default
- REQ-LSP-001#binding.proof-lsp-navigation-default
- REQ-LSP-001#binding.proof-lsp-profile-diagnostics-default

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - POL-GRAPH-001#rule.default
- **relation**: governed-by
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - POL-GRAPH-001#rule.default
- **relation**: governed-by
  - **source**: REQ-LSP-001#criterion.lsp-profile-diagnostics
  - **targets**:
    - POL-GRAPH-001#rule.default
- **relation**: verifies
  - **source**: REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
  - **targets**:
    - REQ-LSP-001#criterion.lsp-diagnostics/proof.default
- **relation**: verifies
  - **source**: REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
  - **targets**:
    - REQ-LSP-001#criterion.lsp-navigation/proof.default
- **relation**: verifies
  - **source**: REQ-LSP-001#binding.proof-lsp-profile-diagnostics-default/target.owner-1
  - **targets**:
    - REQ-LSP-001#criterion.lsp-profile-diagnostics/proof.default

## Bindings

- **facet**: (empty)
  - **id**: REQ-LSP-001#binding.proof-lsp-diagnostics-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-LSP-001#criterion.lsp-diagnostics
            - **id**: default
      - **id**: REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/lsp/handlers.rs
      - **selector**:
        - **kind**: test
        - **name**: lsp::handlers::tests::handle_initialized_publishes_deterministic_notifications_for_known_documents
- **facet**: (empty)
  - **id**: REQ-LSP-001#binding.proof-lsp-navigation-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-LSP-001#criterion.lsp-navigation
            - **id**: default
      - **id**: REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/lsp/handlers.rs
      - **selector**:
        - **kind**: test
        - **name**: lsp::handlers::tests::handle_hover_renders_each_spec_layer
- **facet**: (empty)
  - **id**: REQ-LSP-001#binding.proof-lsp-profile-diagnostics-default
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: verification
  - **targets**:
    - **adapter**: rust
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-LSP-001#criterion.lsp-profile-diagnostics
            - **id**: default
      - **id**: REQ-LSP-001#binding.proof-lsp-profile-diagnostics-default/target.owner-1
      - **lifecycle**: present
      - **path**: src/lsp/handlers.rs
      - **selector**:
        - **kind**: test
        - **name**: lsp::handlers::tests::handle_initialized_reports_proof_gaps_from_non_active_profiles

## Criteria

- **id**: REQ-LSP-001#criterion.lsp-diagnostics
  - **implementation_targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
  - **kind**: behavior
  - **statement**: Language-server notifications publish deterministic diagnostics for known canonical workspace documents.
  - **verification_targets**:
    - REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
- **id**: REQ-LSP-001#criterion.lsp-navigation
  - **implementation_targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
  - **kind**: behavior
  - **statement**: Language-server hover resolves and renders each canonical specification layer.
  - **verification_targets**:
    - REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
- **id**: REQ-LSP-001#criterion.lsp-profile-diagnostics
  - **implementation_targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.profile-validation
  - **kind**: behavior
  - **statement**: Language-server diagnostics include Proof gaps from non-active configured profiles with profile evidence.
  - **verification_targets**:
    - REQ-LSP-001#binding.proof-lsp-profile-diagnostics-default/target.owner-1

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
- **relation**: catalog-implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
- **relation**: catalog-implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-profile-diagnostics
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.profile-validation
- **relation**: catalog-verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-profile-diagnostics
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-profile-diagnostics-default/target.owner-1

## Status

- implemented
