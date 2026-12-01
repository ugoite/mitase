#!/usr/bin/env python3
"""Generate exact external collector evidence for the synthetic acceptance fixture."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shlex
import struct
import subprocess
import tomllib
from pathlib import Path


def file_digest(root: Path, relative_path: str) -> dict[str, str]:
    content = (root / relative_path).read_bytes()
    return {
        "path": relative_path,
        "sha256": f"sha256:{hashlib.sha256(content).hexdigest()}",
    }


def runner_version(root: Path, project: str, package: str, task_command: str) -> str:
    manifest = json.loads((root / project).read_text(encoding="utf-8"))
    command = manifest.get("tasks", {}).get("test", "")
    if task_command not in command:
        raise ValueError(f"{project} test task does not invoke {task_command}")
    import_spec = manifest.get("imports", {}).get(package, "")
    version = import_spec.rsplit("@", 1)[-1]
    if not version or version == import_spec:
        raise ValueError(f"{project} does not pin {package} in its imports")
    return version


def validate_deno_workspace_tasks(root: Path) -> None:
    tasks = json.loads((root / "deno.json").read_text(encoding="utf-8")).get("tasks", {})
    steps = tasks.get("test", "").split(" && ")
    if steps != [
        "deno test -A tools/*_test.ts",
        "deno task frontend:test",
        "deno task docsite:test",
    ]:
        raise ValueError("root Deno test task must invoke the frontend and docsite workspace tasks")

    for name, cwd in [
        ("frontend:test", "frontend"),
        ("docsite:test", "docsite"),
        ("e2e:portable", "e2e"),
    ]:
        command = shlex.split(tasks.get(name, ""))
        if command[:4] != ["deno", "task", "--cwd", cwd] or len(command) < 5:
            raise ValueError(f"root Deno task {name} must select its cwd and a task name")


def discovered_test_records(
    root: Path,
    path: str,
    project: str,
    framework: str,
) -> list[dict[str, object]]:
    if framework == "vitest":
        expression = re.compile(r"^\s*it(?P<skip>\.skip)?\s*\(\s*(['\"])(?P<name>.*?)\2")
    elif framework == "playwright":
        expression = re.compile(r"^\s*test\s*\(\s*(['\"])(?P<name>.*?)\1")
    else:
        raise ValueError(f"unsupported fixture framework: {framework}")

    records = []
    for line_number, line in enumerate((root / path).read_text(encoding="utf-8").splitlines(), 1):
        match = expression.search(line)
        if match is None:
            continue
        records.append(
            {
                "path": path,
                "name": match.group("name"),
                "suite": [],
                "project": project,
                "harness": "configured-runner",
                "location": {"start_line": line_number, "end_line": line_number},
                "applicability": "inactive" if match.groupdict().get("skip") else "active",
            }
        )
    if not records:
        raise ValueError(f"no {framework} tests found in {path}")
    return records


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
        "scope": inputs[-1],
        "root": scope,
        "selection": "full",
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


def snapshot(root: Path, revision: str, profile: str) -> dict[str, object]:
    if len(revision) not in {40, 64} or any(char not in "0123456789abcdefABCDEF" for char in revision):
        raise ValueError("revision must be a full hexadecimal Git object id")

    validate_deno_workspace_tasks(root)
    vitest_version = runner_version(root, "frontend/deno.json", "vitest", "vitest run")
    docsite_vitest_version = runner_version(root, "docsite/deno.json", "vitest", "vitest run")
    playwright_version = runner_version(
        root,
        "e2e/deno.json",
        "@playwright/test",
        "@playwright/test test",
    )
    collections = [
        collection(
            root,
            "vitest",
            vitest_version,
            "frontend",
            "complete",
            ["frontend/src/save.test.ts"],
            ["deno.json", "frontend/deno.json", "frontend/vitest.config.ts"],
            discovered_test_records(
                root, "frontend/src/save.test.ts", "frontend/deno.json", "vitest"
            ),
        ),
        collection(
            root,
            "vitest",
            docsite_vitest_version,
            "docsite",
            "complete",
            ["docsite/src/site.test.ts"],
            ["deno.json", "docsite/deno.json", "docsite/vitest.config.ts"],
            discovered_test_records(
                root, "docsite/src/site.test.ts", "docsite/deno.json", "vitest"
            ),
        ),
    ]
    if profile == "browser":
        collections.extend(
            [
                collection(
                    root,
                    "playwright",
                    playwright_version,
                    "e2e",
                    "complete",
                    ["e2e/portable-space.test.ts"],
                    ["deno.json", "e2e/deno.json", "e2e/playwright.config.ts"],
                    discovered_test_records(
                        root, "e2e/portable-space.test.ts", "e2e/deno.json", "playwright"
                    ),
                ),
                collection(
                    root,
                    "playwright",
                    playwright_version,
                    "e2e",
                    "partial",
                    ["e2e/optional-recovery.test.ts"],
                    ["deno.json", "e2e/deno.json", "e2e/playwright.config.ts"],
                    discovered_test_records(
                        root, "e2e/optional-recovery.test.ts", "e2e/deno.json", "playwright"
                    ),
                ),
            ]
        )
    mise_source = (root / "mise.toml").read_text(encoding="utf-8")
    mise_config = tomllib.loads(mise_source)
    checker_specs = [
        (
            "check:wasm:parity",
            "tools/parity_check.ts",
            "check_wasm_parity",
        ),
        (
            "check:cli:surface",
            "tools/cli_surface_check.ts",
            "check_cli_surface",
        ),
        (
            "check:compatibility:surface",
            "tools/compatibility_check.ts",
            "check_compatibility_surface",
        ),
    ]
    checker_lines = {}
    for name, path, _ in checker_specs:
        task = mise_config.get("tasks", {}).get(name, {})
        if path not in task.get("run", ""):
            raise ValueError(f"Mise task {name} does not invoke its checker entrypoint")
        section = f'[tasks."{name}"]'
        checker_lines[name] = next(
            (
                line_number
                for line_number, line in enumerate(mise_source.splitlines(), 1)
                if line == section
            ),
            None,
        )
        if checker_lines[name] is None:
            raise ValueError(f"Mise checker task {name} has no exact manifest section")

    # The evidence collector is intentionally scoped to this acceptance fixture.
    # Keep its profile snapshots aligned with the actual configured profile IDs.
    profile_ids = re.findall(
        r"(?m)^\s+- id: ([A-Za-z0-9_-]+)\s*$",
        (root / "mitase.yaml").read_text(encoding="utf-8"),
    )
    if profile_ids != ["default", "browser"]:
        raise ValueError(f"unexpected acceptance fixture inventory profiles: {profile_ids}")
    checker_inputs = [
        file_digest(root, path)
        for path in [
            "mise.toml",
            "tools/parity_check.ts",
            "tools/parity.ts",
            "tools/cli_surface_check.ts",
            "tools/compatibility_check.ts",
        ]
    ]
    checkers = [
        {
            "manifest": "mise.toml",
            "name": name,
            "entrypoint": {
                "adapter": "typescript",
                "path": path,
                "selector": {"kind": "symbol", "name": symbol},
            },
            "location": {
                "start_line": checker_lines[name],
                "end_line": checker_lines[name] + 1,
            },
            "applicability": "active",
        }
        for name, path, symbol in checker_specs
    ]
    return {
        "revision": revision,
        "profile": profile,
        "fingerprint": fingerprint(collections, checker_inputs),
        "collections": collections,
        "checkers": [
            {
                "provider": "mise",
                "provider_version": "acceptance-fixture",
                "inputs": checker_inputs,
                "checkers": checkers,
            }
        ],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workspace", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument(
        "--revision",
        help="Full Git revision for this clean fixture snapshot. Defaults to workspace HEAD.",
    )
    args = parser.parse_args()
    root = args.workspace.resolve(strict=True)
    output = args.output.resolve()
    if output == root or root in output.parents:
        raise SystemExit("external inventory output must be outside the fixture checkout")
    head = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    revision = args.revision or head
    if revision.lower() != head.lower():
        raise SystemExit("fixture revision must match the checked out workspace HEAD")
    dirty = subprocess.check_output(
        ["git", "-C", str(root), "status", "--porcelain", "--untracked-files=all", "--", "."],
        text=True,
    )
    if dirty:
        raise SystemExit("fixture source must be clean before generating exact inventory evidence")
    inventory = {
        "schema": "mitase/test-inventory/v2",
        "snapshots": [
            snapshot(root, revision, profile)
            for profile in ["default", "browser"]
        ],
    }
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(inventory, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
