---
title: "FEAT-LSP-001"
description: "Serve canonical specification diagnostics, navigation, and hover information."
---

# FEAT-LSP-001

> Feature · `docs/mitase/specification.yaml`

Serve canonical specification diagnostics, navigation, and hover information.

## Anchors

- FEAT-LSP-001#binding.facet-lsp

## Authored Relations

- **relation**: satisfies
  - **source**: FEAT-LSP-001#binding.facet-lsp/target.lsp-server
  - **targets**:
    - REQ-LSP-001#criterion.lsp-diagnostics
- **relation**: satisfies
  - **source**: FEAT-LSP-001#binding.facet-lsp/target.lsp-server
  - **targets**:
    - REQ-LSP-001#criterion.lsp-navigation

## Bindings

- **facet**: lsp
  - **id**: FEAT-LSP-001#binding.facet-lsp
  - **owns**:
    - (empty list)
  - **responsibility**: (empty)
  - **role**: implementation
  - **targets**:
    - **adapter**: rust
      - **artifact**: rust:src/lsp/mod.rs::mod::run_lsp_server
      - **claims**:
        - **criterion**: REQ-LSP-001#criterion.lsp-diagnostics
          - **kind**: satisfies
        - **criterion**: REQ-LSP-001#criterion.lsp-navigation
          - **kind**: satisfies
      - **current**: True
      - **id**: FEAT-LSP-001#binding.facet-lsp/target.lsp-server
      - **lifecycle**: present
      - **path**: src/lsp/mod.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run_lsp_server

## Status

- implemented
