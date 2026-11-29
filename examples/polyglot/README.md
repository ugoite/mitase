# Polyglot example

This example is maintained against the active `mitase` v1 model.

It demonstrates one requirement and one feature connected through explicit bindings.

Current commands:

- `cargo run --quiet -- validate examples/polyglot`
- `npm install --prefix examples/polyglot`
- `npm test --prefix examples/polyglot`

Primary implementation targets:
- `frontend/feature.ts` (typescript)
- `python/app.py` (python)
- `src/trace.rs` (rust)

Primary native test proof owner:
- `frontend/traceability.test.ts::typescriptRequirementTest`

Rust and Python remain visible as implementation inventory examples. This sample links only the TypeScript native test because the current inventory has no exact native-test provider for Python. The Node test runner and its exact TypeScript test path are declared in `package.json`.

The example is written for the active v1 CLI and spec model.
