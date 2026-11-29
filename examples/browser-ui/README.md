# Browser UI example

This example uses sparse authoring v3 and the current Mitase compiler.

It demonstrates one requirement and one feature connected through explicit bindings.

Current commands:

- `cargo run --quiet -- validate examples/browser-ui`

Primary implementation targets:
- `src/components/Counter.tsx` (typescript)

Primary native test proof owner:
- `src/components/Counter.test.tsx::should increment count when button is clicked`

The example uses authoring v3 and the current CLI projections.
