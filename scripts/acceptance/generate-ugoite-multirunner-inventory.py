#!/usr/bin/env python3
"""Generate exact external collector evidence for the synthetic acceptance fixture."""

from __future__ import annotations

import argparse
import hashlib
import json
import struct
import subprocess
from pathlib import Path


def file_digest(root: Path, relative_path: str) -> dict[str, str]:
    content = (root / relative_path).read_bytes()
    return {
        "path": relative_path,
        "sha256": f"sha256:{hashlib.sha256(content).hexdigest()}",
    }


def test_record(
    path: str,
    name: str,
    line: int,
    project: str,
    applicability: str = "active",
) -> dict[str, object]:
    return {
        "path": path,
        "name": name,
        "suite": [],
        "project": project,
        "harness": "configured-runner",
        "location": {"start_line": line, "end_line": line},
        "applicability": applicability,
    }


def collection(
    root: Path,
    provider: str,
    version: str,
    scope: str,
    completeness: str,
    source_files: list[str],
    inputs: list[str],
    tests: list[dict[str, object]],
) -> dict[str, object]:
    return {
        "provider": provider,
        "provider_version": version,
        "root": scope,
        "completeness": completeness,
        "source_files": [file_digest(root, path) for path in source_files],
        "inputs": [file_digest(root, path) for path in inputs],
        "tests": tests,
    }


def fingerprint(collections: list[dict[str, object]], checker_inputs: list[dict[str, str]]) -> str:
    records: dict[str, str] = {}
    for item in [*collections, {"source_files": [], "inputs": checker_inputs}]:
        for field in ("source_files", "inputs"):
            for record in item[field]:
                path = record["path"]
                digest = record["sha256"]
                previous = records.setdefault(path, digest)
                if previous != digest:
                    raise ValueError(f"conflicting input bytes for {path}")
    hashed = hashlib.sha256()
    for path, digest in sorted(records.items()):
        encoded_path = path.encode("utf-8")
        hashed.update(struct.pack(">Q", len(encoded_path)))
        hashed.update(encoded_path)
        hashed.update(digest.encode("ascii"))
    return f"sha256:{hashed.hexdigest()}"


def snapshot(root: Path, revision: str) -> dict[str, object]:
    if len(revision) not in {40, 64} or any(char not in "0123456789abcdefABCDEF" for char in revision):
        raise ValueError("revision must be a full hexadecimal Git object id")

    collections = [
        collection(
            root,
            "vitest",
            "5.1.1",
            "frontend",
            "complete",
            ["frontend/src/save.test.ts"],
            ["deno.json", "frontend/deno.json", "frontend/vitest.config.ts"],
            [
                test_record("frontend/src/save.test.ts", "save-persists-once", 3, "frontend/deno.json"),
                test_record(
                    "frontend/src/save.test.ts",
                    "legacy-helper-remains-unclaimed",
                    4,
                    "frontend/deno.json",
                ),
                test_record(
                    "frontend/src/save.test.ts",
                    "disabled-notification-case",
                    5,
                    "frontend/deno.json",
                    "inactive",
                ),
            ],
        ),
        collection(
            root,
            "vitest",
            "5.1.1",
            "docsite",
            "complete",
            ["docsite/src/site.test.ts"],
            ["deno.json", "docsite/deno.json", "docsite/vitest.config.ts"],
            [test_record("docsite/src/site.test.ts", "renders-navigation", 3, "docsite/deno.json")],
        ),
        collection(
            root,
            "playwright",
            "1.60.0",
            "e2e",
            "complete",
            ["e2e/portable-space.test.ts"],
            ["deno.json", "e2e/deno.json", "e2e/playwright.config.ts"],
            [test_record("e2e/portable-space.test.ts", "reopens-space", 3, "e2e/deno.json")],
        ),
        collection(
            root,
            "playwright",
            "1.60.0",
            "e2e",
            "partial",
            ["e2e/optional-recovery.test.ts"],
            ["deno.json", "e2e/deno.json", "e2e/playwright.config.ts"],
            [
                test_record(
                    "e2e/optional-recovery.test.ts",
                    "retries-after-lost-response",
                    3,
                    "e2e/deno.json",
                )
            ],
        ),
    ]
    checker_inputs = [file_digest(root, path) for path in ["mise.toml", "tools/parity.ts"]]
    return {
        "revision": revision,
        "profile": "default",
        "fingerprint": fingerprint(collections, checker_inputs),
        "collections": collections,
        "checkers": [
            {
                "provider": "mise",
                "provider_version": "2026.11",
                "inputs": checker_inputs,
                "checkers": [
                    {
                        "manifest": "mise.toml",
                        "name": "check:wasm:parity",
                        "entrypoint": {
                            "adapter": "typescript",
                            "path": "tools/parity.ts",
                            "selector": {"kind": "symbol", "name": "verify_wasm_parity"},
                        },
                        "location": {"start_line": 4, "end_line": 5},
                        "applicability": "active",
                    }
                ],
            }
        ],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument(
        "--revision",
        action="append",
        help="Git revision to include; repeat for base/head snapshots. Defaults to workspace HEAD.",
    )
    args = parser.parse_args()
    root = args.workspace.resolve(strict=True)
    output = args.output.resolve()
    if output == root or root in output.parents:
        raise SystemExit("external inventory output must be outside the fixture checkout")
    revisions = args.revision or [
        subprocess.check_output(
            ["git", "-C", str(root), "rev-parse", "HEAD"],
            text=True,
        ).strip()
    ]
    inventory = {
        "schema": "mitase/test-inventory/v1",
        "snapshots": [snapshot(root, revision) for revision in revisions],
    }
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(inventory, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
