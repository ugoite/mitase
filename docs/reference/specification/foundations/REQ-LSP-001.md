---
title: "REQ-LSP-001"
description: "Requirement from the canonical semantic graph."
---

# REQ-LSP-001

> Requirement · `docs/mitase/specification.yaml`

## Status

- implemented

## Anchors

- REQ-LSP-001#criterion.lsp-diagnostics
- REQ-LSP-001#criterion.lsp-navigation
- REQ-LSP-001#binding.proof-lsp-diagnostics-default
- REQ-LSP-001#binding.proof-lsp-navigation-default

## Criteria

- **id**: REQ-LSP-001#criterion.lsp-diagnostics
  - **kind**: behavior
  - **statement**: Language-server notifications publish deterministic diagnostics for known canonical workspace documents.
  - **implementation_targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
  - **verification_targets**:
    - REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
  - **verification**: declared
- **id**: REQ-LSP-001#criterion.lsp-navigation
  - **kind**: behavior
  - **statement**: Language-server hover resolves and renders each canonical specification layer.
  - **implementation_targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
  - **verification_targets**:
    - REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
  - **verification**: declared

## Authored Relations

- **relation**: governed-by
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - POL-GRAPH-001#rule.canonical-graph
- **relation**: governed-by
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - POL-GRAPH-001#rule.canonical-graph
- **relation**: verifies
  - **source**: REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
  - **targets**:
    - REQ-LSP-001#criterion.lsp-diagnostics/proof.default
- **relation**: verifies
  - **source**: REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
  - **targets**:
    - REQ-LSP-001#criterion.lsp-navigation/proof.default

## Derived Relations

- **relation**: catalog-implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
- **relation**: catalog-implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
- **relation**: catalog-verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
- **relation**: catalog-verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
- **relation**: implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
- **relation**: implementation-targets
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - FEAT-LSP-001#binding.facet-lsp/target.lsp-server
- **relation**: verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-diagnostics
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
- **relation**: verification-targets
  - **source**: REQ-LSP-001#criterion.lsp-navigation
  - **targets**:
    - REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1

## Bindings

- **id**: REQ-LSP-001#binding.proof-lsp-diagnostics-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
      - **adapter**: rust
      - **path**: src/lsp/handlers.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::handle_initialized_publishes_deterministic_notifications_for_known_documents
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/lsp/handlers.rs::test::tests::handle_initialized_publishes_deterministic_notifications_for_known_documents@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-LSP-001#criterion.lsp-diagnostics
            - **id**: default
- **id**: REQ-LSP-001#binding.proof-lsp-navigation-default
  - **role**: verification
  - **facet**: (empty)
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
      - **adapter**: rust
      - **path**: src/lsp/handlers.rs
      - **selector**:
        - **kind**: test
        - **name**: tests::handle_hover_renders_each_spec_layer
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/lsp/handlers.rs::test::tests::handle_hover_renders_each_spec_layer@0
      - **claims**:
        - **kind**: verifies
          - **proof**:
            - **criterion**: REQ-LSP-001#criterion.lsp-navigation
            - **id**: default

## Verification Claims

- **verification**: REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-LSP-001#criterion.lsp-diagnostics
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-LSP-001#binding.proof-lsp-diagnostics-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-LSP-001#criterion.lsp-diagnostics
      - **id**: default
- **verification**: REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
  - **proof**:
    - **criterion**: REQ-LSP-001#criterion.lsp-navigation
    - **id**: default
  - **assessment**:
    - **status**: valid
    - **verification**: REQ-LSP-001#binding.proof-lsp-navigation-default/target.owner-1
    - **proof**:
      - **criterion**: REQ-LSP-001#criterion.lsp-navigation
      - **id**: default
