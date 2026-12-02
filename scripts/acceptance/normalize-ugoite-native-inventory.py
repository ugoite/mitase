#!/usr/bin/env python3
"""Normalize pinned native runner captures into Mitase's external inventory.

This acceptance adapter consumes runner output only. It never starts a runner,
parses test source, infers applicability from test bodies, or participates in
Mitase's runtime implementation.
"""

from __future__ import annotations

import argparse
import copy
import gzip
import hashlib
import json
import struct
import subprocess
import sys
from pathlib import Path, PurePosixPath
from typing import Any

CAPTURES = Path(__file__).with_name("ugoite-native-captures")
EXPECTED_COUNTS = {
    "frontend-vitest": 1407,
    "docsite-vitest": 8,
    "playwright-e2e": 173,
    "nextest-ugoite-core": 55,
    "deno-tools": 174,
}


class AcceptanceError(ValueError):
    pass


def sha256(data: bytes) -> str:
    return "sha256:" + hashlib.sha256(data).hexdigest()


def safe_repo_path(value: str) -> str:
    path = PurePosixPath(value)
    if not value or path.is_absolute() or "\\" in value or ".." in path.parts:
        raise AcceptanceError(f"invalid repository-relative path: {value!r}")
    return path.as_posix()


def load_json_capture(capture: dict[str, Any]) -> dict[str, Any]:
    path = CAPTURES / capture["capture"]
    data = path.read_bytes()
    if sha256(data) != capture["capture_sha256"]:
        raise AcceptanceError(f"capture digest changed: {capture['id']}")
    try:
        value = json.loads(gzip.decompress(data))
    except (OSError, json.JSONDecodeError) as error:
        raise AcceptanceError(f"invalid native capture {capture['id']}: {error}") from error
    if not isinstance(value, dict):
        raise AcceptanceError(f"native capture {capture['id']} must be an object")
    return value


def identity_key(record: dict[str, Any]) -> tuple[Any, ...]:
    location = record["location"]
    return (
        record["path"],
        record["name"],
        tuple(record.get("suite", [])),
        record.get("project"),
        record.get("harness"),
        location["start_line"],
        location["end_line"],
        record["applicability"],
    )


def assert_exact_records(
    collection_id: str,
    expected: list[dict[str, Any]],
    actual: list[dict[str, Any]],
) -> None:
    for record in actual:
        start = record["location"]["start_line"]
        end = record["location"]["end_line"]
        if (
            not isinstance(start, int)
            or isinstance(start, bool)
            or not isinstance(end, int)
            or isinstance(end, bool)
            or start < 1
            or end < start
        ):
            raise AcceptanceError(f"{collection_id} has an invalid native source span")
        safe_repo_path(record["path"])
    expected_keys = [identity_key(record) for record in expected]
    actual_keys = [identity_key(record) for record in actual]
    if len(set(expected_keys)) != len(expected_keys):
        raise AcceptanceError(f"{collection_id} has a non-unique normalized native identity")
    if sorted(expected_keys) != sorted(actual_keys):
        raise AcceptanceError(f"{collection_id} normalized identities, spans, or applicability differ")


def native_records(collection: dict[str, Any], capture: dict[str, Any], rust_index: list[dict[str, Any]]) -> list[dict[str, Any]]:
    provider = collection["provider"]
    records: list[dict[str, Any]] = []
    if provider == "vitest":
        for native in capture.get("records", []):
            # Vitest's list JSON emits the full display path in `name`, joining
            # nested suite titles with " > ". Keep that opaque native value
            # intact; splitting it would guess whether a test title contains
            # the same delimiter.
            records.append(
                {
                    "path": safe_repo_path(native["path"]),
                    "name": native["name"],
                    "suite": [],
                    "location": {"start_line": native["line"], "end_line": native["line"]},
                    "applicability": "unknown",
                }
            )
        if len(records) != EXPECTED_COUNTS[collection["id"]]:
            raise AcceptanceError(f"{collection['id']} native declaration count changed")
        assert_exact_records(collection["id"], records, records)
        return records

    if provider == "playwright":
        native_keys: list[tuple[Any, ...]] = []

        def walk(suites: list[dict[str, Any]], parents: list[str]) -> None:
            for suite in suites:
                suite_line = suite.get("line") or 0
                current = parents if suite_line == 0 else [*parents, suite["title"]]
                for spec in suite.get("specs", []):
                    tests = spec.get("tests", [])
                    if len(tests) != 1:
                        raise AcceptanceError(
                            "Playwright project expansion cannot be represented without a native project path"
                        )
                    test = tests[0]
                    project_name = test.get("projectName") or ""
                    if project_name:
                        raise AcceptanceError(
                            f"Playwright project {project_name!r} has no exact workspace path identity"
                        )
                    expected_status = test.get("expectedStatus")
                    applicability = {
                        "passed": "active",
                        "skipped": "inactive",
                    }.get(expected_status, "unknown")
                    record = {
                        "path": safe_repo_path(spec["path"]),
                        "name": spec["title"],
                        "suite": current,
                        "location": {
                            "start_line": spec["line"],
                            "end_line": spec["line"],
                        },
                        "applicability": applicability,
                    }
                    records.append(record)
                    native_keys.append(
                        (
                            record["path"],
                            record["name"],
                            tuple(record["suite"]),
                            spec["line"],
                            expected_status,
                            spec.get("id"),
                        )
                    )
                walk(suite.get("suites", []), current)

        walk(capture.get("suites", []), [])
        ids = [key[-1] for key in native_keys]
        if len(set(ids)) != len(ids):
            raise AcceptanceError("Playwright native test IDs are not unique")
        if len(records) != EXPECTED_COUNTS[collection["id"]]:
            raise AcceptanceError(f"{collection['id']} native declaration count changed")
        assert_exact_records(collection["id"], records, records)
        return records

    if provider == "nextest":
        static_by_target_name: dict[tuple[str, str], list[dict[str, Any]]] = {}
        for source in rust_index:
            native = source["identity"]
            if native.get("provider") != "rust":
                continue
            harness = native.get("harness") or ""
            target = harness.rsplit("::", 1)[-1]
            static_by_target_name.setdefault((target, native["name"]), []).append(source)
        expected_native: list[tuple[Any, ...]] = []
        resolved_sources: set[tuple[str, str, int, int]] = set()
        total = 0
        for suite_name, suite in capture.get("rust-suites", {}).items():
            target_name = suite["binary-name"]
            for native_name, status in suite.get("testcases", {}).items():
                candidates = [
                    source
                    for (target, static_name), sources in static_by_target_name.items()
                    if target == target_name
                    and (native_name == static_name or native_name.endswith("::" + static_name))
                    for source in sources
                ]
                if len(candidates) != 1:
                    raise AcceptanceError(
                        f"Nextest identity {target_name}::{native_name} resolved to {len(candidates)} Rust declarations"
                    )
                source = candidates[0]
                source_key = (
                    target_name,
                    source["path"],
                    source["start_line"],
                    source["end_line"],
                )
                if source_key in resolved_sources:
                    raise AcceptanceError(
                        f"multiple Nextest names resolve to the same source declaration {source_key}"
                    )
                resolved_sources.add(source_key)
                ignored = status.get("ignored")
                filter_match = status.get("filter-match", {}).get("status")
                applicability = (
                    "inactive"
                    if ignored is True or filter_match == "does-not-match"
                    else "active"
                    if ignored is False and filter_match == "matches"
                    else "unknown"
                )
                native = source["identity"]
                record = {
                    "path": safe_repo_path(source["path"]),
                    "name": native["name"],
                    "suite": native.get("suite", []),
                    "harness": native["harness"],
                    "location": {
                        "start_line": source["start_line"],
                        "end_line": source["end_line"],
                    },
                    "applicability": applicability,
                }
                records.append(record)
                expected_native.append(
                    (
                        suite_name,
                        target_name,
                        native_name,
                        source["path"],
                        source["start_line"],
                        source["end_line"],
                        applicability,
                    )
                )
                total += 1
        if total != capture.get("test-count") or total != EXPECTED_COUNTS[collection["id"]]:
            raise AcceptanceError("Nextest listed count differs from its exact per-target identities")
        if len(set(expected_native)) != len(expected_native):
            raise AcceptanceError("Nextest native identities do not map one-to-one to source declarations")
        assert_exact_records(collection["id"], records, records)
        return records

    if provider == "deno":
        native_records_flat: list[dict[str, Any]] = []
        for suite in capture.get("testsuites", []):
            path = safe_repo_path(suite["name"].removeprefix("./"))
            for native in suite.get("testcases", []):
                applicability = "inactive" if native.get("disabled") else "active"
                native_records_flat.append(
                    {
                        "path": path,
                        "name": native["name"],
                        "suite": [],
                        "location": {
                            "start_line": native["line"],
                            "end_line": native["line"],
                        },
                        "applicability": applicability,
                    }
                )
        if len(native_records_flat) != EXPECTED_COUNTS[collection["id"]]:
            raise AcceptanceError(f"{collection['id']} JUnit declarations changed")
        assert_exact_records(collection["id"], native_records_flat, native_records_flat)
        return native_records_flat

    raise AcceptanceError(f"unsupported native provider {provider!r}")


def file_records(paths: dict[str, str]) -> list[dict[str, str]]:
    return [{"path": path, "sha256": paths[path]} for path in sorted(paths)]


def fingerprint(collections: list[dict[str, Any]]) -> str:
    paths: dict[str, str] = {}
    for collection in collections:
        for field in ("source_files", "inputs"):
            for record in collection[field]:
                previous = paths.setdefault(record["path"], record["sha256"])
                if previous != record["sha256"]:
                    raise AcceptanceError(f"conflicting captured file digests for {record['path']}")
    digest = hashlib.sha256()
    # RepoPath derives ordering from PathBuf components. Sorting the component
    # tuple preserves the same order when a file and a nested directory share
    # a prefix (for example `recover.test.tsx` and `recover/account.test.tsx`).
    for path, file_digest in sorted(paths.items(), key=lambda item: PurePosixPath(item[0]).parts):
        encoded_path = path.encode("utf-8")
        digest.update(struct.pack(">Q", len(encoded_path)))
        digest.update(encoded_path)
        digest.update(file_digest.encode("ascii"))
    return "sha256:" + digest.hexdigest()


def normalize(manifest: dict[str, Any], rust_index: list[dict[str, Any]]) -> dict[str, Any]:
    normalized_collections: list[dict[str, Any]] = []
    collection_ids = [collection.get("id") for collection in manifest.get("collections", [])]
    if len(collection_ids) != len(EXPECTED_COUNTS) or set(collection_ids) != set(EXPECTED_COUNTS):
        raise AcceptanceError("native capture manifest is missing or duplicates a required runner scope")
    for collection in manifest["collections"]:
        if collection["id"] not in EXPECTED_COUNTS:
            raise AcceptanceError(f"unexpected native collection {collection['id']}")
        safe_repo_path(collection["root"])
        safe_repo_path(collection["scope"])
        if collection["completeness"] != "complete":
            raise AcceptanceError(f"{collection['id']} capture is not complete for its declared scope")
        native_digest = collection.get("native_output_sha256")
        if not isinstance(native_digest, str) or not native_digest.startswith("sha256:") or len(native_digest) != 71:
            raise AcceptanceError(f"{collection['id']} lacks the recorded native-output digest")
        expected_selection = "full" if collection["provider"] in {"vitest", "playwright"} else "selected"
        if collection["selection"] != expected_selection:
            raise AcceptanceError(f"{collection['id']} does not have the declared native scope selection")
        capture = load_json_capture(collection)
        records = native_records(collection, capture, rust_index)
        source_paths = sorted({record["path"] for record in records})
        captured_sources = collection["source_digests"]
        captured_inputs = collection["input_digests"]
        for path, digest in {**captured_sources, **captured_inputs}.items():
            safe_repo_path(path)
            if not isinstance(digest, str) or not digest.startswith("sha256:") or len(digest) != 71:
                raise AcceptanceError(f"{collection['id']} contains an invalid digest for {path}")
        if source_paths != sorted(captured_sources):
            raise AcceptanceError(f"{collection['id']} source file set differs from its pinned manifest")
        if sorted(collection["inputs"]) != sorted(captured_inputs):
            raise AcceptanceError(f"{collection['id']} input file set differs from its pinned manifest")
        native_collection = {
            "provider": collection["provider"],
            "provider_version": collection["provider_version"],
            "scope": collection["scope"],
            "root": collection["root"],
            "selection": collection["selection"],
            "completeness": collection["completeness"],
            "source_files": file_records(captured_sources),
            "inputs": file_records(captured_inputs),
            "tests": records,
        }
        # Cargo tests are discovered directly by Mitase's Rust Inventory.
        # Nextest's native list is retained as an independent completeness and
        # identity check above, never duplicated as an external Rust inventory.
        if collection["provider"] != "nextest":
            normalized_collections.append(native_collection)

    snapshot = {
        "revision": manifest["revision"],
        "profile": "native-acceptance",
        "collections": normalized_collections,
        "checkers": [],
    }
    snapshot["fingerprint"] = fingerprint(normalized_collections)
    inventory = {"schema": "mitase/test-inventory/v2", "snapshots": [snapshot]}
    return inventory


def verify_workspace(
    root: Path, manifest: dict[str, Any], inventory: dict[str, Any]
) -> None:
    root = root.resolve(strict=True)
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    if revision != manifest["revision"]:
        raise AcceptanceError(f"workspace revision {revision} differs from captured revision")
    dirty = subprocess.check_output(
        ["git", "status", "--porcelain", "--untracked-files=all", "--", "."],
        cwd=root,
        text=True,
    )
    if dirty:
        raise AcceptanceError("pinned native collection workspace must be clean")
    for collection in manifest["collections"]:
        for field in ("source_digests", "input_digests"):
            for path, expected in collection[field].items():
                source = (root / safe_repo_path(path)).resolve(strict=True)
                if not source.is_relative_to(root):
                    raise AcceptanceError(f"captured path escapes the pinned workspace: {path}")
                actual = sha256(source.read_bytes())
                if actual != expected:
                    raise AcceptanceError(f"pinned source digest changed for {path}")
    for collection in inventory["snapshots"][0]["collections"]:
        for record in collection["tests"]:
            path = safe_repo_path(record["path"])
            source = (root / path).resolve(strict=True)
            if not source.is_relative_to(root):
                raise AcceptanceError(f"native source path escapes the pinned workspace: {path}")
            lines = source.read_text(encoding="utf-8").splitlines()
            start = record["location"]["start_line"]
            end = record["location"]["end_line"]
            if start < 1 or end < start or end > len(lines):
                raise AcceptanceError(f"captured source span is invalid for {path}:{start}-{end}")


def load_static_rust_index(path: Path) -> list[dict[str, Any]]:
    value = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(value, list):
        raise AcceptanceError("Rust source index must be a JSON array")
    return value


def check_negative_controls(manifest: dict[str, Any], inventory: dict[str, Any]) -> None:
    missing_scope = copy.deepcopy(manifest)
    missing_scope["collections"].pop()
    try:
        normalize(missing_scope, load_static_rust_index(CAPTURES / "ugoite-core-rust-tests.json"))
    except AcceptanceError:
        pass
    else:
        raise AcceptanceError("omitting a configured runner scope passed the completeness control")

    partial_scope = copy.deepcopy(manifest)
    partial_scope["collections"][0]["completeness"] = "partial"
    try:
        normalize(partial_scope, load_static_rust_index(CAPTURES / "ugoite-core-rust-tests.json"))
    except AcceptanceError:
        pass
    else:
        raise AcceptanceError("a partial native runner collection passed the completeness control")

    snapshot = inventory["snapshots"][0]
    collections = {c["provider"] + ":" + c["scope"]: c for c in snapshot["collections"]}
    expected = next(c for c in manifest["collections"] if c["id"] == "frontend-vitest")
    frontend = collections["vitest:frontend/vitest.config.ts"]
    damaged = copy.deepcopy(frontend["tests"])

    def rejected(candidate: list[dict[str, Any]]) -> bool:
        try:
            assert_exact_records("negative-control", expected_records, candidate)
            return False
        except AcceptanceError:
            return True

    capture = load_json_capture(expected)
    expected_records = native_records(expected, capture, [])
    if not rejected(damaged[:-1]):
        raise AcceptanceError("omitting one test passed the exact identity negative control")
    same_count = copy.deepcopy(damaged)
    same_count[0]["name"] += " altered"
    if not rejected(same_count):
        raise AcceptanceError("same-count test substitution passed the exact identity negative control")

    playwright_manifest = next(c for c in manifest["collections"] if c["provider"] == "playwright")
    playwright_capture = load_json_capture(playwright_manifest)
    first = playwright_capture["suites"][0]["suites"]
    while first and not first[0].get("specs"):
        first = first[0].get("suites", [])
    if not first:
        raise AcceptanceError("Playwright negative-control fixture has no native test")
    first[0]["specs"][0]["tests"].append(
        {"expectedStatus": "passed", "projectName": "omitted-project-control"}
    )
    try:
        native_records(playwright_manifest, playwright_capture, [])
    except AcceptanceError:
        pass
    else:
        raise AcceptanceError("unmapped Playwright project was silently accepted")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--workspace", type=Path, help="verify files at the pinned Ugoite revision")
    parser.add_argument("--rust-index", type=Path, help="live Mitase Rust inventory output")
    parser.add_argument("--negative-controls", action="store_true")
    args = parser.parse_args()
    try:
        manifest = json.loads((CAPTURES / "manifest.json").read_text(encoding="utf-8"))
        if manifest.get("schema") != "mitase/ugoite-native-capture/v1":
            raise AcceptanceError("unexpected native capture manifest schema")
        if manifest.get("revision") != "478eb991be5c191aa343829943896a292a14f835":
            raise AcceptanceError("native capture manifest is not pinned to the reviewed Ugoite revision")
        rust_index = load_static_rust_index(args.rust_index or (CAPTURES / "ugoite-core-rust-tests.json"))
        if args.rust_index:
            captured = load_static_rust_index(CAPTURES / "ugoite-core-rust-tests.json")
            if json.dumps(rust_index, sort_keys=True) != json.dumps(captured, sort_keys=True):
                raise AcceptanceError("live Mitase Rust identities or source spans differ from the capture")
        inventory = normalize(manifest, rust_index)
        if args.workspace:
            verify_workspace(args.workspace, manifest, inventory)
        if args.negative_controls:
            check_negative_controls(manifest, inventory)
        encoded = json.dumps(inventory, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
        if args.output:
            args.output.write_text(encoded, encoding="utf-8")
        else:
            sys.stdout.write(encoded)
        external_count = sum(
            len(collection["tests"])
            for collection in inventory["snapshots"][0]["collections"]
        )
        print(
            "verified native declarations: "
            + ", ".join(
                f"{collection['id']}={EXPECTED_COUNTS[collection['id']]}"
                for collection in manifest["collections"]
            )
            + f"; external inventory={external_count} (Rust/Nextest identities cross-checked against native Rust Inventory)",
            file=sys.stderr,
        )
        return 0
    except (AcceptanceError, OSError, KeyError, TypeError, json.JSONDecodeError) as error:
        print(f"native inventory acceptance failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
