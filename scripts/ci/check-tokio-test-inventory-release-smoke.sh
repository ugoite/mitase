#!/usr/bin/env bash

set -euo pipefail

if [[ "$#" -ne 2 ]]; then
  echo "usage: $0 <mitase-executable> <tokio-test-fixture>" >&2
  exit 2
fi

binary="$1"
fixture="$2"
temp_dir="$(mktemp -d "${TMPDIR:-/tmp}/mitase-tokio-test-smoke.XXXXXX")"
trap 'rm -rf "$temp_dir"' EXIT

if [[ ! -x "$binary" ]]; then
  echo "Mitase executable is missing or not executable: $binary" >&2
  exit 1
fi

"$binary" check "$fixture" --format json >"$temp_dir/check.json"
"$binary" report graph "$fixture" >"$temp_dir/graph.json"

CONTRACT_PATH="$temp_dir/graph.json" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["CONTRACT_PATH"]).read_text(encoding="utf-8"))
if (
    payload.get("schema_version") != "mitase/cli/v2"
    or payload.get("operation") != "report graph"
    or payload.get("status") != "complete"
):
    raise SystemExit("Tokio native-test fixture did not produce a complete graph")

profiles = payload.get("data", {}).get("profiles", [])
if len(profiles) != 1 or profiles[0].get("inventory", {}).get("completeness") != "complete":
    raise SystemExit("Tokio native-test fixture lacks one complete inventory profile")

tests = profiles[0].get("proofs", {}).get("native_tests", [])
if not isinstance(tests, list):
    raise SystemExit("Tokio native-test fixture has no native-test audit")
tests = [test for test in tests if isinstance(test.get("native_test"), dict)]
if len(tests) != 1:
    raise SystemExit("Tokio native-test fixture did not discover exactly one native test")

test = tests[0]
expected_identity = (
    'rust:src/lib.rs::test::{"provider":"rust","name":"tests::tokio_add",'
    '"harness":"Cargo.toml::tokio_test_inventory"}'
)
if (
    test.get("identity") != expected_identity
    or test.get("status") != "owned"
    or test.get("native_test")
    != {
        "provider": "rust",
        "name": "tests::tokio_add",
        "harness": "Cargo.toml::tokio_test_inventory",
    }
):
    raise SystemExit("Tokio test identity or exact Proof ownership is incorrect")
PY
