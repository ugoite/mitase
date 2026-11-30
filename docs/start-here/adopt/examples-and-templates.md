# Examples and templates

`mitase init` creates the minimal workspace: one `mitase.yaml` and the
spec-root marker. Use the checked-in `examples/` directories as reference
patterns for comparison and learning once the workspace exists, not as
bootstrap sources to copy.

Do not copy the repository root `mitase.yaml` as a starter. It is Mitase's
self-hosting profile: it governs a mature, multi-language repository. Start from
`mitase init`, inspect the resolved conventions with `mitase config effective .`, and consult the
closest example only when you need a concrete shape for a larger layout.

Recommended flow:

- run `mitase init .` in your repository
- run `mitase config effective .` and add explicit settings only for what the
  conventions miss
- write the first Requirement by hand, following the
  [tutorial](../first-run/tutorial.md)
- compare against the closest example when the layout grows beyond one
  capability

Example families:

- `examples/generic`: smallest authoring v3 layout
- `examples/docs-first`: markdown, shell, and YAML ownership
- `examples/rust-only`, `python-only`, `go-only`, `typescript-only`: one-language examples
- `examples/java-only`, `ruby-only`, `csharp-fallback`: file-level ownership for languages without active symbol adapters
- `examples/polyglot`, `team-scale`, `browser-ui`: broader layouts

Current proof-owner resolution is exact for native Rust and JavaScript/TypeScript tests. Repositories whose existing runner selects tests through dynamic configuration can supply exact identities with the [external test inventory](../../project/external-test-inventory.md). An exact registered `mise` check may also own a Proof when its manifest entry and source symbol are bound in that inventory. Rust-only, TypeScript-only, browser-ui, and the TypeScript edge of polyglot show native proof links. Other templates intentionally omit proof-owner declarations where Mitase cannot resolve an exact test or trusted checker identity, or the sample has no executable assertion. In standard mode those current requirements show a missing-owner warning; strict mode makes the same finding an error. A marker, source function, README, or test-file path alone is not proof.
