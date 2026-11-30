#!/usr/bin/env bash
# FEAT-RELEASE-002

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

version="$(python3 - <<'PY'
import re
from pathlib import Path

contents = Path("Cargo.toml").read_text(encoding="utf-8")
section = re.search(r"(?ms)^\[workspace\.package\]\s+(.*?)(?=^\[|\Z)", contents)
if section is None:
    raise SystemExit("workspace package section is missing")
match = re.search(r'^version\s*=\s*"([^\"]+)"\s*$', section.group(1), re.MULTILINE)
if match is None:
    raise SystemExit("workspace package version is missing")
print(match.group(1))
PY
)"

run_mitase() {
  cargo run --locked --quiet -- "$@"
}

assert_authoring_v2_rejected() {
  local command_name="$1"
  local output_path="$2"
  shift 2

  if run_mitase "$@" >"$output_path" 2>"$output_path.stderr"; then
    echo "${command_name} unexpectedly accepted authoring v2" >&2
    return 1
  fi

  OUTPUT_PATH="$output_path" COMMAND_NAME="$command_name" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
diagnostics = payload.get("diagnostics", [])
matching = [item for item in diagnostics if item.get("code") == "MITASE-AUTHORING-001"]
if len(matching) != 1:
    raise SystemExit(f"{os.environ['COMMAND_NAME']} did not reject authoring v2 exactly once")
diagnostic = matching[0]
if not diagnostic.get("primary", {}).get("path"):
    raise SystemExit(f"{os.environ['COMMAND_NAME']} rejection has no source path")
PY
}

assert_normalize_contract() {
  local source="$1"
  local output_path="$2"

  run_mitase normalize "$source" --stdout --format json >"$output_path"
  SOURCE="$source" OUTPUT_PATH="$output_path" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
if payload.get("schema_version") != "mitase/cli/v2" or payload.get("operation") != "normalize":
    raise SystemExit(f"{os.environ['SOURCE']} emitted the wrong normalize envelope")
payload = payload.get("data", {})
if payload.get("contract_version") != "mitase/normalization-result/v2":
    raise SystemExit(f"{os.environ['SOURCE']} emitted an unexpected normalize contract")
if payload.get("provenance", {}).get("source_schema") != "mitase/authoring/v3":
    raise SystemExit(f"{os.environ['SOURCE']} did not identify authoring v3")
if not isinstance(payload.get("semantic"), list) or not payload["semantic"]:
    raise SystemExit(f"{os.environ['SOURCE']} has no derived semantic graph")
if any("schema" in document for document in payload["semantic"]):
    raise SystemExit("derived semantic graph repeats an authoring schema marker")
PY
}

assert_machine_projection() {
  local graph_path="$1"

  run_mitase report graph . >"$graph_path"
  GRAPH_PATH="$graph_path" python3 - <<'PY'
import json
import os
from pathlib import Path

graph = json.loads(Path(os.environ["GRAPH_PATH"]).read_text(encoding="utf-8"))
data = graph.get("data", {})
if graph.get("schema_version") != "mitase/cli/v2" or graph.get("operation") != "report graph":
    raise SystemExit("canonical graph projection is missing or has the wrong envelope")
if graph.get("status") not in {"complete", "partial", "unavailable"}:
    raise SystemExit("canonical graph projection omitted assessment completeness")
if not data.get("snapshot_id") or not data.get("items") or not data.get("artifacts"):
    raise SystemExit("canonical graph projection is missing or has the wrong contract")
if not data.get("proofs", {}).get("obligations"):
    raise SystemExit("proof projection is missing or has the wrong contract")
for obligation in data["proofs"]["obligations"]:
    assessment = obligation.get("assessment", {})
    if (
        not isinstance(assessment.get("criterion"), str)
        or not isinstance(assessment.get("proofs"), list)
    ):
        raise SystemExit("proof projection omitted a criterion or its derived proof assessment")
native_tests = data["proofs"].get("native_tests")
if not isinstance(native_tests, list):
    raise SystemExit("proof projection omitted the discovered native-test audit")
for test in native_tests:
    if (
        not isinstance(test.get("identity"), str)
        or test.get("status") not in {"owned", "unclaimed", "unknown", "inactive"}
        or not isinstance(test.get("sources"), list)
        or not test["sources"]
    ):
        raise SystemExit("native-test audit omitted identity, status, or source provenance")
    if (test["status"] == "owned") != bool(test.get("proofs")):
        raise SystemExit("native-test ownership status disagrees with its Proof references")
PY
}

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

case "$version" in
  0.3.*)
    echo "checking 0.3.x semantic acceptance for $version"
    python3 scripts/ci/check-v3-cutover-debt.py
    run_mitase check .
    run_mitase check fixtures/acceptance/ugoite-current-ops-v3
    multirunner_fixture="fixtures/acceptance/ugoite-multirunner-v3"
    python3 scripts/acceptance/generate-ugoite-multirunner-inventory.py \
      --workspace "$multirunner_fixture" \
      --output "$tmp_dir/ugoite-multirunner-inventory.json"
    MITASE_TEST_INVENTORY="$tmp_dir/ugoite-multirunner-inventory.json" \
      run_mitase check "$multirunner_fixture"
    run_mitase check fixtures/acceptance/facet-oriented-v3

    assert_authoring_v2_rejected \
      check \
      "$tmp_dir/check.json" \
      check fixtures/rejected/authoring-v2 --format json
    assert_authoring_v2_rejected \
      validate \
      "$tmp_dir/validate.json" \
      validate workspace fixtures/rejected/authoring-v2 --format json

    assert_normalize_contract \
      fixtures/first-run-short/docs/mitase/requirement.yaml \
      "$tmp_dir/normalized.json"
    assert_machine_projection "$tmp_dir/graph.json"
    run_mitase report facets FEAT-FACET-001 fixtures/acceptance/facet-oriented-v3 --format json >"$tmp_dir/facets.json"
    OUTPUT_PATH="$tmp_dir/facets.json" python3 - <<'PY'
import json
import os
from pathlib import Path

report = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
report = report.get("data", {})
if report.get("contract_version") != "mitase/facet-projection-report/v4":
    raise SystemExit("facet report has an unexpected contract")
criteria = {entry["criterion"]: entry for entry in report.get("criteria", [])}
creation = criteria.get("REQ-FACET-001#criterion.creation", {}).get("facets", [])
facets = sorted(row["facet"] for row in creation)
if facets != ["core", "frontend", "mcp", "weird-project-specific-name"]:
    raise SystemExit(f"facet report dropped an authored facet: {facets}")
PY
    python3 scripts/ci/check-architecture.py
    ;;
  *)
    echo "unsupported release line for acceptance gate: $version" >&2
    exit 1
    ;;
esac

echo "release-line acceptance passed for $version"
