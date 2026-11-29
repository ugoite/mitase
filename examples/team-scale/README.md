# Team-scale example

This example uses sparse authoring v3 and the current Mitase compiler.

It demonstrates one requirement and one feature connected through explicit bindings.

Current commands:

- `cargo run --quiet -- validate examples/team-scale`

Primary implementation targets:
- `src/auth/login.rs` (rust)
- `src/auth/session.rs` (rust)
- `src/operations/audit.rs` (rust)
- `src/operations/reporting.rs` (rust)

This template demonstrates inventory and authoring shape. It declares no proof owner because its current test framework or sample assertions do not resolve to an exact native test identity. Standard validation reports the missing owner as a warning; strict validation promotes it to an error.
