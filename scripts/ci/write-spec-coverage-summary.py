#!/usr/bin/env python3
# FEAT-QUALITY-001

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any


def load_lcov(path: Path) -> dict[str, tuple[int, int]]:
    coverage: dict[str, tuple[int, int]] = {}
    current_path: str | None = None
    covered = 0
    total = 0

    for raw_line in path.read_text(encoding="utf-8").splitlines():
        if raw_line.startswith("SF:"):
            current_path = raw_line[3:]
            covered = 0
            total = 0
        elif raw_line.startswith("DA:"):
            _, payload = raw_line.split(":", 1)
            _, count = payload.split(",", 1)
            total += 1
            covered += int(int(count) > 0)
        elif raw_line == "end_of_record" and current_path is not None:
            coverage[current_path] = (covered, total)
            current_path = None

    return coverage


def percent_string(covered: int, total: int) -> str:
    if total == 0:
        return "0.0% (0/0)"
    return f"{covered * 100.0 / total:.1f}% ({covered}/{total})"


def summarize_paths(
    lcov: dict[str, tuple[int, int]], paths: list[str]
) -> tuple[int, int, int]:
    covered = 0
    total = 0
    instrumented_paths = 0
    for raw_path in sorted(set(paths)):
        path = Path(raw_path)
        stats = lcov.get(str(path))
        if stats is None and not path.is_absolute():
            stats = lcov.get(str(Path.cwd() / path))
        if stats is None:
            continue
        instrumented_paths += 1
        covered += stats[0]
        total += stats[1]
    return covered, total, instrumented_paths


def coverage_label(
    *,
    total_refs: int,
    rust_file_count: int,
    instrumented_paths: int,
    covered: int,
    total: int,
    empty_label: str,
) -> str:
    if total_refs == 0:
        return empty_label
    if rust_file_count == 0:
        return "no Rust files"
    if instrumented_paths == 0:
        return "not instrumented"
    return percent_string(covered, total)


def graph_targets(item: dict[str, Any]) -> list[dict[str, Any]]:
    return [
        target
        for binding in item.get("bindings", [])
        for target in binding.get("targets", [])
    ]


def criterion_target_refs(item: dict[str, Any], field: str) -> set[str]:
    return {
        reference
        for criterion in item.get("criteria", [])
        for reference in criterion.get(field, [])
    }


def main() -> int:
    if len(sys.argv) != 4:
        print(
            "usage: write-spec-coverage-summary.py <lcov-path> <output-path> <graph-json-path>",
            file=sys.stderr,
        )
        return 1

    lcov_path = Path(sys.argv[1]).resolve()
    output_path = Path(sys.argv[2]).resolve()
    graph_path = Path(sys.argv[3]).resolve()
    lcov = load_lcov(lcov_path)
    envelope = json.loads(graph_path.read_text(encoding="utf-8"))
    if envelope.get("schema_version") != "mitase/cli/v2" or envelope.get("operation") != "report graph":
        raise SystemExit("coverage summary requires the canonical v2 graph envelope")
    graph = envelope.get("data", {})
    if (
        graph.get("contract_version") != "mitase/graph-report/v1"
        or not isinstance(graph.get("profiles"), list)
    ):
        raise SystemExit("coverage summary requires the canonical all-profile graph projection")

    items = graph.get("items", [])
    profiles = {
        profile.get("profile"): profile
        for profile in graph["profiles"]
        if isinstance(profile, dict) and isinstance(profile.get("profile"), str)
    }
    active_profile = graph.get("active_profile")
    active_evaluation = profiles.get(active_profile)
    if active_evaluation is None:
        raise SystemExit("coverage summary active profile is absent from the graph projection")
    active_inventory = active_evaluation.get("inventory")
    if not isinstance(active_inventory, dict) or not isinstance(
        active_inventory.get("completeness"), str
    ):
        raise SystemExit("coverage summary active profile inventory status is unavailable")
    active_target_assessments = active_evaluation.get("target_assessments")
    if not isinstance(active_target_assessments, list):
        raise SystemExit("coverage summary active profile target assessment is unavailable")

    requirements = {
        item["id"]: item for item in items if item.get("kind") == "requirement"
    }
    features = {item["id"]: item for item in items if item.get("kind") == "feature"}
    targets_by_id = {
        target["id"]: target
        for item in items
        for target in graph_targets(item)
        if target.get("id")
    }

    current_targets = {
        target.get("target")
        for target in active_target_assessments
        if target.get("status") == "current"
    }

    feature_details: dict[str, dict[str, Any]] = {}
    for feature_id, item in sorted(features.items()):
        implementation_targets = [
            target
            for target in graph_targets(item)
            if target.get("id") in current_targets and target.get("lifecycle") == "present"
        ]
        target_ids = {target["id"] for target in implementation_targets}
        linked_requirements = sorted(
            requirement_id
            for requirement_id, requirement in requirements.items()
            if criterion_target_refs(requirement, "implementation_targets") & target_ids
        )
        rust_paths = [
            target["path"]
            for target in implementation_targets
            if target.get("adapter") == "rust"
        ]
        covered, total, instrumented_paths = summarize_paths(lcov, rust_paths)
        feature_details[feature_id] = {
            "linked_requirements": linked_requirements,
            "implementation_refs": len(implementation_targets),
            "rust_files": len(set(rust_paths)),
            "rust_coverage": coverage_label(
                total_refs=len(implementation_targets),
                rust_file_count=len(set(rust_paths)),
                instrumented_paths=instrumented_paths,
                covered=covered,
                total=total,
                empty_label="no implementation refs",
            ),
            "rust_paths": rust_paths,
        }

    requirement_rows: list[str] = []
    for requirement_id, item in sorted(requirements.items()):
        implementation_refs = criterion_target_refs(item, "implementation_targets")
        verification_refs = criterion_target_refs(item, "verification_targets")
        linked_feature_ids = sorted(
            feature_id
            for feature_id, feature in features.items()
            if implementation_refs
            & {target["id"] for target in graph_targets(feature)}
        )

        rust_test_paths = [
            target["path"]
            for target_id in verification_refs
            if (target := targets_by_id.get(target_id))
            and target.get("adapter") == "rust"
            and target_id in current_targets
            and target.get("lifecycle") == "present"
        ]
        test_covered, test_total, test_instrumented_paths = summarize_paths(
            lcov, rust_test_paths
        )

        linked_feature_paths = [
            path
            for feature_id in linked_feature_ids
            for path in feature_details[feature_id]["rust_paths"]
        ]
        feature_covered, feature_total, feature_instrumented_paths = summarize_paths(
            lcov, linked_feature_paths
        )
        linked_feature_rust_files = len(set(linked_feature_paths))

        requirement_rows.append(
            "| {id} | {features} | {test_refs} | {test_coverage} | {feature_coverage} |".format(
                id=requirement_id,
                features=", ".join(linked_feature_ids) if linked_feature_ids else "—",
                test_refs=len(verification_refs),
                test_coverage=coverage_label(
                    total_refs=len(verification_refs),
                    rust_file_count=len(set(rust_test_paths)),
                    instrumented_paths=test_instrumented_paths,
                    covered=test_covered,
                    total=test_total,
                    empty_label="no test refs",
                ),
                feature_coverage=(
                    "—"
                    if not linked_feature_ids
                    else coverage_label(
                        total_refs=len(linked_feature_ids),
                        rust_file_count=linked_feature_rust_files,
                        instrumented_paths=feature_instrumented_paths,
                        covered=feature_covered,
                        total=feature_total,
                        empty_label="no linked features",
                    )
                ),
            )
        )

    feature_rows = [
        "| {id} | {requirements} | {refs} | {files} | {coverage} |".format(
            id=feature_id,
            requirements=(
                ", ".join(detail["linked_requirements"])
                if detail["linked_requirements"]
                else "—"
            ),
            refs=detail["implementation_refs"],
            files=detail["rust_files"],
            coverage=detail["rust_coverage"],
        )
        for feature_id, detail in sorted(feature_details.items())
    ]

    output = "\n".join(
        [
            "# Coverage by requirement and feature",
            "",
            "This report combines Rust line coverage from `cargo llvm-cov` with the current",
            "`mitase report graph` projection. It uses the graph's active inventory profile",
            f"(`{active_profile}`; completeness: `{active_inventory['completeness']}`) and does not parse or reinterpret authoring YAML.",
            "",
            "## Requirements",
            "",
            "| Requirement | Linked features | Traced test refs | Rust test file coverage | Linked Rust implementation coverage |",
            "| --- | --- | ---: | ---: | ---: |",
            *requirement_rows,
            "",
            "## Features",
            "",
            "| Feature | Linked requirements | Implementation refs | Rust implementation files | Rust implementation coverage |",
            "| --- | --- | ---: | ---: | ---: |",
            *feature_rows,
            "",
        ]
    )

    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(output, encoding="utf-8")
    print(output)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
