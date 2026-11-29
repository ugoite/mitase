---
title: "FEAT-LSP-001"
description: "Serve canonical specification diagnostics, navigation, and hover information."
---

# FEAT-LSP-001

> Feature · `docs/mitase/specification.yaml`

Serve canonical specification diagnostics, navigation, and hover information.

## Status

- implemented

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

- **id**: FEAT-LSP-001#binding.facet-lsp
  - **role**: implementation
  - **facet**: lsp
  - **responsibility**: (empty)
  - **owns**:
    - (empty list)
  - **targets**:
    - **id**: FEAT-LSP-001#binding.facet-lsp/target.lsp-server
      - **adapter**: rust
      - **path**: src/lsp/mod.rs
      - **selector**:
        - **kind**: symbol
        - **name**: run_lsp_server
      - **lifecycle**: present
      - **current**: True
      - **artifact**: rust:src/lsp/mod.rs::mod::run_lsp_server
      - **claims**:
        - **kind**: satisfies
          - **criterion**: REQ-LSP-001#criterion.lsp-diagnostics
        - **kind**: satisfies
          - **criterion**: REQ-LSP-001#criterion.lsp-navigation
