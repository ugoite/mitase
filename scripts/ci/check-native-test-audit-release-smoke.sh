#!/usr/bin/env bash

set -euo pipefail

if [[ "$#" -ne 2 ]]; then
  echo "usage: $0 <mitase-executable> <registered-audit-fixture>" >&2
  exit 2
fi

binary="$1"
fixture="$2"
temp_dir="$(mktemp -d "${TMPDIR:-/tmp}/mitase-native-test-audit-smoke.XXXXXX")"
trap 'rm -rf "$temp_dir"' EXIT

if [[ ! -x "$binary" ]]; then
  echo "Mitase executable is missing or not executable: $binary" >&2
  exit 1
fi

"$binary" check "$fixture" --format json >"$temp_dir/registered-check.json"
"$binary" report graph "$fixture" >"$temp_dir/registered-graph.json"

CONTRACT_PATH="$temp_dir/registered-graph.json" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["CONTRACT_PATH"]).read_text(encoding="utf-8"))
if (
    payload.get("schema_version") != "mitase/cli/v2"
    or payload.get("operation") != "report graph"
    or payload.get("status") != "complete"
):
    raise SystemExit("registered native-test audit fixture did not produce a complete graph")

profiles = payload.get("data", {}).get("profiles", [])
if len(profiles) != 1 or profiles[0].get("inventory", {}).get("completeness") != "complete":
    raise SystemExit("registered native-test audit fixture lacks one complete profile")
tests = profiles[0].get("proofs", {}).get("native_tests", [])
by_name = {
    test.get("native_test", {}).get("name"): test
    for test in tests
    if isinstance(test, dict) and isinstance(test.get("native_test"), dict)
}
primary = by_name.get("primary_a")
supporting = by_name.get("supporting_b")
if primary is None or supporting is None or len(tests) != 2:
    raise SystemExit("registered native-test audit fixture did not discover exact A/B identities")
primary_identity = (
    'rust:tests/audit.rs::test::{"provider":"rust","name":"primary_a","harness":"Cargo.toml::audit"}'
)
supporting_identity = (
    'rust:tests/audit.rs::test::{"provider":"rust","name":"supporting_b","harness":"Cargo.toml::audit"}'
)
if primary.get("identity") != primary_identity:
    raise SystemExit("native test A does not have the expected exact identity")
if supporting.get("identity") != supporting_identity:
    raise SystemExit("native test B does not have the expected exact identity")
if primary.get("status") != "owned" or primary.get("audit") is not None:
    raise SystemExit("native test A is not the sole primary Proof owner")
if (
    supporting.get("status") != "unclaimed"
    or supporting.get("proofs") != []
    or supporting.get("audit", {}).get("group") != "supporting-evidence"
    or supporting.get("audit", {}).get("role") != "supports-proof"
    or supporting.get("audit", {}).get("proof") != "REQ-TEST-001#criterion.acceptance/proof.default"
):
    raise SystemExit("native test B is not registered as non-owning supporting evidence")

obligations = profiles[0].get("proofs", {}).get("obligations", [])
acceptance = [
    proof
    for obligation in obligations
    for proof in obligation.get("assessment", {}).get("proofs", [])
    if proof.get("proof") == {
        "criterion": "REQ-TEST-001#criterion.acceptance",
        "id": "default",
    }
]
if len(acceptance) != 1:
    raise SystemExit("acceptance Proof is missing or ambiguous in the graph")
owners = acceptance[0].get("owners", [])
if (
    len(owners) != 1
    or owners[0].get("identity") != primary_identity
    or owners[0].get("proof") != acceptance[0].get("proof")
):
    raise SystemExit("acceptance Proof must have native test A as its only exact owner")
PY

negative_fixture="$temp_dir/unregistered-c"
cp -R "$fixture" "$negative_fixture"
python3 - "$negative_fixture/tests/audit.rs" <<'PY'
from pathlib import Path
import sys

source_path = Path(sys.argv[1])
source = source_path.read_text(encoding="utf-8")
source_path.write_text(
    source + '\n#[test]\nfn unregistered_c() {\n    assert!(true);\n}\n',
    encoding="utf-8",
)
PY

git -C "$negative_fixture" init --quiet
git -C "$negative_fixture" config user.name "tohboeh5"
git -C "$negative_fixture" config user.email "47549972+tohboeh5@users.noreply.github.com"
git -C "$negative_fixture" add -A
git -C "$negative_fixture" commit --quiet -m "native test audit smoke fixture"
git -C "$negative_fixture" update-ref refs/remotes/origin/main HEAD

if "$binary" check "$negative_fixture" --format json >"$temp_dir/unregistered-check.json"; then
  echo "Strict unexpectedly accepted unregistered native test C" >&2
  exit 1
fi

CONTRACT_PATH="$temp_dir/unregistered-check.json" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["CONTRACT_PATH"]).read_text(encoding="utf-8"))
matches = [
    diagnostic
    for diagnostic in payload.get("diagnostics", [])
    if diagnostic.get("code") == "MITASE-TEST-001"
    and diagnostic.get("severity") == "error"
]
if len(matches) != 1:
    raise SystemExit("unregistered native-test C did not produce one MITASE-TEST-001 error")
diagnostic = matches[0]
expected_identity = (
    'rust:tests/audit.rs::test::{"provider":"rust","name":"unregistered_c","harness":"Cargo.toml::audit"}'
)
if diagnostic.get("subject") != {
    "kind": "native-test-identity",
    "value": expected_identity,
}:
    raise SystemExit("unregistered native-test C finding has the wrong exact identity")
if diagnostic.get("primary", {}).get("path") != "tests/audit.rs":
    raise SystemExit("unregistered native-test C finding has the wrong exact source path")
PY
