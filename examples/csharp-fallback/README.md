# C# fallback example

This example is maintained against the active `mitase` v1 model.

It demonstrates one requirement and one feature connected through explicit bindings.

Current commands:

- `cargo run --quiet -- validate examples/csharp-fallback`

Primary implementation targets:
- `src/OrderSummary.cs` (csharp)
- `scripts/check-workspace.sh` (shell)

This template demonstrates inventory and authoring shape. It declares no proof owner because its current test framework or sample assertions do not resolve to an exact native test identity. Standard validation reports the missing owner as a warning; strict validation promotes it to an error.
