#!/usr/bin/env python3
"""Fail the v0.3 release gate if retired authoring paths remain active."""

from __future__ import annotations

import re
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RETIRED_PATHS = (
    "crates/mitase-migration",
    "docs/workflows/repository/authoring-v2.md",
    "docs/workflows/repository/migration.md",
    "tests/v1_cli.rs",
    "tests/support/mod.rs",
    "tests/fixtures/mitase-artifact-resolution-baseline.txt",
    "fixtures/v1",
    "fixtures/acceptance/facet-oriented-v2",
    "fixtures/acceptance/ugoite-current-ops-v2",
    "fixtures/acceptance/ugoite-foundation-policy-v1",
)
RETIRED_SOURCE_SYMBOLS = re.compile(
    r"\b(?:ShortRequirement|ShortVerificationClaim|VerificationRunnerRef|"
    r"discovered_runner_presets|resolve_verification_claim|"
    r"assess_verification_claim|current_verification_covers)\b"
)
RETIRED_SCHEMA_MARKERS = re.compile(
    r"mitase/(?:authoring/v[12]|config/v1|cli/v1)"
)


def audit(root: Path = ROOT) -> list[str]:
    failures: list[str] = []

    for relative in RETIRED_PATHS:
        if (root / relative).exists():
            failures.append(f"retired cutover artifact remains: {relative}")

    cargo_files = (root / "Cargo.toml", root / "Cargo.lock")
    for path in cargo_files:
        if "mitase-migration" in path.read_text(encoding="utf-8"):
            failures.append(f"retired migration crate remains in {path.relative_to(root)}")

    production_sources = [
        *sorted((root / "crates").glob("**/*.rs")),
        *sorted((root / "src").glob("**/*.rs")),
    ]
    for path in production_sources:
        source = path.read_text(encoding="utf-8")
        production = source.split("#[cfg(test)]", maxsplit=1)[0]
        relative = path.relative_to(root)
        if RETIRED_SOURCE_SYMBOLS.search(production):
            failures.append(f"retired authoring or validation implementation remains: {relative}")
        if RETIRED_SCHEMA_MARKERS.search(production):
            failures.append(f"obsolete source or machine schema is active: {relative}")

    editor_manifest = root / "editors/vscode/package.json"
    if editor_manifest.exists():
        source = editor_manifest.read_text(encoding="utf-8").lower()
        if re.search(r'"(?:js-yaml|yaml|yamljs)"\s*:', source):
            failures.append("VS Code extension still declares an authoring YAML parser")

    generated_docs = root / "scripts/generate-site-docs.py"
    if generated_docs.exists():
        source = generated_docs.read_text(encoding="utf-8")
        if re.search(r"(?:import|from)\s+yaml\b|safe_load\s*\(", source):
            failures.append("site documentation generator still parses authoring YAML")

    coverage = root / "scripts/ci/write-spec-coverage-summary.py"
    if coverage.exists():
        source = coverage.read_text(encoding="utf-8")
        if re.search(r"(?:import|from)\s+yaml\b|safe_load\s*\(", source):
            failures.append("coverage summary still parses authoring YAML")

    return failures


def main() -> int:
    failures = audit()
    if failures:
        print("v0.3 cutover debt audit failed:", file=sys.stderr)
        for failure in failures:
            print(f"- {failure}", file=sys.stderr)
        return 1
    print("v0.3 cutover debt audit passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
