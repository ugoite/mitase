# Trace adapter support

Adapters turn exact repository references into inventory identities and source
spans. Authoring refers to those identities; it does not copy the adapter's
inventory or execution configuration.

## Native symbol and test discovery

- Rust: file, symbol, and native test selectors.
- JavaScript and TypeScript: file, symbol, and supported native test
  selectors.
- Python, Go, and shell: file and supported text-symbol selectors.

Native test support is limited to identities and active harness membership the
inventory can establish. Existing repository tooling can supply dynamic
runner identities through the [external test inventory](../../project/external-test-inventory.md).
Test execution and assertion meaning remain external.

## Documents and structured artifacts

- Markdown: file and heading selectors.
- OpenAPI: file and operation selectors.
- JSON and JSON Schema: file and JSON Pointer selectors.
- YAML: file selectors.
- HTML: file selectors and exact `data-*` attribute markers.
- `declared`: explicitly referenced files without a language-specific
  inventory adapter, plus exact trusted checker identities collected from
  `mise.toml` (`mise.toml#check=<task-name>`).

An exact `#marker=` reference may select one literal text occurrence in any
active inventory file. Duplicate occurrences are ambiguous. The marker creates
an inventory entry only because the specification explicitly refers to it;
Mitase does not scan every line or ask authors to catalog the file contents.

Java, Ruby, and C# examples use `declared` file inventory and exact markers
because no native symbol adapter currently parses those languages. Use a
whole-file reference when the responsibility belongs to the file as a whole;
use a marker when one exact source span is the intended boundary.
