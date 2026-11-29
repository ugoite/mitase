# Rust example

This example uses sparse authoring v3 and the current Mitase compiler.

It demonstrates one requirement and one feature connected through explicit bindings.

Current commands:

- `cargo run --quiet -- validate examples/rust-only`

Primary implementation targets:
- `src/trace.rs` (rust)

Primary native test proof owner:
- `src/trace.rs::tests::rust_requirement_test`

The example uses authoring v3 and the current CLI projections.
