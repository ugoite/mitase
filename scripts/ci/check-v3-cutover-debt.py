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
    "docs/workflows/repository/readiness.md",
    "tests/v1_cli.rs",
    "tests/v2_cli.rs",
    "tests/support/mod.rs",
    "tests/fixtures/mitase-artifact-resolution-baseline.txt",
    "fixtures/v1",
    "fixtures/acceptance/facet-oriented-v2",
    "fixtures/acceptance/ugoite-current-ops-v2",
    "fixtures/acceptance/ugoite-foundation-policy-v1",
)
ARCHIVED_PROJECT_PLANS = (
    "docs/project/mitase-v0.2.5-spec-quality-plan.md",
)
RETIRED_SOURCE_SYMBOLS = re.compile(
    r"\b(?:ShortRequirement|ShortVerificationClaim|VerificationRunnerRef|"
    r"discovered_runner_presets|resolve_verification_claim|"
    r"assess_verification_claim|current_verification_covers|"
    r"Readiness(?:Config|Target|Report|Assessment)|MITASE-READINESS-[0-9]{3}|"
    r"resolve_target_with_adapters|resolve_target_in_workspace)\b"
)
RETIRED_SCHEMA_MARKERS = re.compile(
    r"mitase/(?:authoring/v[12]|cli/v1)"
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

    legacy_config_detector = root / "crates/mitase-project-model/src/lib.rs"
    if '"mitase/config/v1"' not in legacy_config_detector.read_text(encoding="utf-8"):
        failures.append("read-only legacy-base discriminator was removed from the known-v1 marker")
    for path in production_sources:
        if path == legacy_config_detector:
            continue
        source = path.read_text(encoding="utf-8").split("#[cfg(test)]", maxsplit=1)[0]
        if '"mitase/config/v1"' in source:
            failures.append(
                f"legacy config v1 marker escaped its read-only baseline discriminator: {path.relative_to(root)}"
            )

    validation_source = (root / "crates/mitase-validation/src/lib.rs").read_text(
        encoding="utf-8"
    )
    proof_assessments = re.findall(r"(?m)^pub struct ProofAssessment\b", validation_source)
    if len(proof_assessments) != 1:
        failures.append(
            "proof ownership must have exactly one canonical ProofAssessment definition"
        )
    native_test_assessments = re.findall(
        r"(?m)^pub struct NativeTestAssessment\b", validation_source
    )
    native_test_evaluators = re.findall(
        r"(?m)^fn derive_native_test_assessments\b", validation_source
    )
    if len(native_test_assessments) != 1 or len(native_test_evaluators) != 1:
        failures.append(
            "native-test ownership must have one derived assessment type and evaluator"
        )
    if (root / "crates/mitase-validation/src/readiness.rs").exists():
        failures.append("retired readiness evaluation module remains active")

    active_docs = (
        root / "README.md",
        *sorted((root / "docs/start-here").glob("**/*.md")),
        *sorted((root / "docs/understand").glob("**/*.md")),
        *sorted((root / "docs/workflows").glob("**/*.md")),
        *sorted((root / "docs/reference").glob("**/*.md")),
    )
    retired_doc_name = re.compile(r"(?:authoring[-_ ]v[12]|migration|readiness[-_ ]ladder)", re.I)
    for path in active_docs:
        if retired_doc_name.search(path.name):
            failures.append(f"retired migration or readiness guide remains: {path.relative_to(root)}")

    for relative in ARCHIVED_PROJECT_PLANS:
        path = root / relative
        if not path.exists():
            continue
        source = path.read_text(encoding="utf-8")
        status = re.search(r"(?mi)^\*\*Status:\*\*\s*(.+)$", source)
        if status is None or not status.group(1).lower().startswith(
            "archived historical plan"
        ):
            failures.append(f"completed project plan is not marked historical: {relative}")

    test_files = sorted((root / "tests").glob("**/*.rs"))
    for path in test_files:
        if re.search(r"(?:v[12]_(?:cli|authoring)|migration_compat)", path.stem, re.I):
            failures.append(f"retired compatibility test remains: {path.relative_to(root)}")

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
