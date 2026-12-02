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
if data.get("contract_version") != "mitase/graph-report/v1":
    raise SystemExit("canonical graph projection omitted its graph contract version")
if not data.get("snapshot_id") or not data.get("items") or not data.get("profiles"):
    raise SystemExit("canonical graph projection is missing or has the wrong contract")
if not data.get("active_profile"):
    raise SystemExit("graph projection omitted the local active-profile selection")
if not any(profile.get("profile") == data["active_profile"] for profile in data["profiles"]):
    raise SystemExit("active profile is not present in the all-profile graph")
for profile in data["profiles"]:
    if profile.get("artifacts") is None or profile.get("proofs") is None:
        if profile.get("inventory", {}).get("completeness") != "unavailable":
            raise SystemExit("a resolved profile omitted its artifacts or Proof projection")
        continue
    proofs = profile["proofs"]
    obligations = proofs.get("obligations")
    if not isinstance(obligations, list):
        raise SystemExit("profile Proof projection omitted obligations")
    for obligation in obligations:
        assessment = obligation.get("assessment", {})
        if not isinstance(assessment.get("criterion"), str) or not isinstance(assessment.get("proofs"), list):
            raise SystemExit("profile Proof projection omitted a criterion or assessment")
    native_tests = proofs.get("native_tests")
    if not isinstance(native_tests, list):
        raise SystemExit("profile Proof projection omitted the discovered native-test audit")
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

assert_multirunner_acceptance() {
  local check_path="$1"
  local graph_path="$2"

  CHECK_PATH="$check_path" GRAPH_PATH="$graph_path" python3 - <<'PY'
import json
import os
from pathlib import Path

check = json.loads(Path(os.environ["CHECK_PATH"]).read_text(encoding="utf-8"))
if check.get("schema_version") != "mitase/cli/v2" or check.get("operation") != "check":
    raise SystemExit("multi-profile acceptance emitted an unexpected check envelope")
profiles = check.get("data", {}).get("profiles", [])
if [profile.get("profile") for profile in profiles] != ["browser", "default"]:
    raise SystemExit("check did not evaluate both configured inventory profiles")
browser, default = profiles
if browser.get("completeness") != "partial" or len(browser.get("scopes", [])) != 3:
    raise SystemExit("browser profile did not assess all Vitest and Playwright scopes")
if not any(
    scope.get("provider") == "playwright" and scope.get("status") == "partial"
    for scope in browser["scopes"]
):
    raise SystemExit("browser profile lost the partial Playwright scope")
if default.get("completeness") != "complete" or len(default.get("scopes", [])) != 2:
    raise SystemExit("default profile should be complete over its two Vitest scopes")
if any(
    scope.get("provider") != "vitest" or scope.get("status") != "complete"
    for scope in default["scopes"]
):
    raise SystemExit("default profile did not preserve its exact Vitest collection state")
inventory_errors = [
    diagnostic
    for diagnostic in check.get("diagnostics", [])
    if diagnostic.get("code") == "MITASE-INVENTORY-002"
    and diagnostic.get("severity") == "error"
]
if not inventory_errors:
    raise SystemExit("strict acceptance did not fail the partial browser inventory scope")

graph = json.loads(Path(os.environ["GRAPH_PATH"]).read_text(encoding="utf-8"))
if graph.get("schema_version") != "mitase/cli/v2" or graph.get("operation") != "report graph":
    raise SystemExit("multi-runner graph emitted an unexpected machine contract")
data = graph.get("data", {})
if graph.get("status") != "partial" or data.get("active_profile") != "default":
    raise SystemExit("graph did not aggregate the configured profiles' collection states")
if data.get("contract_version") != "mitase/graph-report/v1":
    raise SystemExit("graph omitted the all-profile report contract version")
profiles = {profile.get("profile"): profile for profile in data.get("profiles", [])}
if set(profiles) != {"browser", "default"}:
    raise SystemExit("graph did not include every configured inventory profile")
if profiles["default"].get("inventory", {}).get("completeness") != "complete":
    raise SystemExit("graph reported an incomplete default collection profile")
if profiles["browser"].get("inventory", {}).get("completeness") != "partial":
    raise SystemExit("graph failed to expose the browser profile's partial collection")
default_profile = profiles["default"]
checkers = [
    artifact
    for artifact in default_profile.get("artifacts", [])
    if artifact.get("kind") == "checker"
]
if len(checkers) != 3 or len({checker.get("identity") for checker in checkers}) != 3:
    raise SystemExit("graph did not preserve three exact checker identities from one manifest")
if any(checker.get("path") != "mise.toml" for checker in checkers):
    raise SystemExit("checker projection lost the common manifest identity")
checker_evidence = default_profile.get("checker_evidence", [])
if len(checker_evidence) != 3:
    raise SystemExit("graph did not preserve each checker task and entrypoint relation")
if len({item.get("identity") for item in checker_evidence}) != 3:
    raise SystemExit("checker evidence collapsed distinct task identities")
if any(
    item.get("entrypoint_relation") != "manifest-direct-script"
    or item.get("task_registration") != "mise-manifest"
    or not item.get("entrypoint", {}).get("path")
    for item in checker_evidence
):
    raise SystemExit("checker projection lost the collector trust basis or exact entrypoint")
tests = default_profile.get("proofs", {}).get("native_tests", [])
if len(tests) != 6:
    raise SystemExit("graph did not preserve the exact multi-runner test inventory")
PY
}

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

case "$version" in
  0.3.*)
    echo "checking 0.3.x semantic acceptance for $version"
    python3 scripts/ci/check-v3-cutover-debt.py
    python3 scripts/acceptance/normalize-ugoite-native-inventory.py \
      --negative-controls \
      --output "$tmp_dir/ugoite-native-inventory.json"
    run_mitase check .
    run_mitase check fixtures/acceptance/ugoite-current-ops-v3
    multirunner_fixture="fixtures/acceptance/ugoite-multirunner-v3"
    python3 scripts/acceptance/generate-ugoite-multirunner-inventory.py \
      --workspace "$multirunner_fixture" \
      --output "$tmp_dir/ugoite-multirunner-inventory.json"
    if MITASE_TEST_INVENTORY="$tmp_dir/ugoite-multirunner-inventory.json" \
      run_mitase check "$multirunner_fixture" --format json >"$tmp_dir/multirunner-check.json"; then
      echo "strict check unexpectedly accepted a partial runner inventory" >&2
      exit 1
    else
      check_status=$?
      if [[ "$check_status" -ne 1 ]]; then
        echo "strict check failed unexpectedly with exit $check_status" >&2
        exit "$check_status"
      fi
    fi
    MITASE_TEST_INVENTORY="$tmp_dir/ugoite-multirunner-inventory.json" \
      run_mitase report graph "$multirunner_fixture" >"$tmp_dir/multirunner-graph.json"
    assert_multirunner_acceptance \
      "$tmp_dir/multirunner-check.json" \
      "$tmp_dir/multirunner-graph.json"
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
if report.get("contract_version") != "mitase/facet-projection-report/v5":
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
