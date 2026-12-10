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
  CARGO_TARGET_DIR="$repo_root/target/rust" \
    cargo run --manifest-path "$repo_root/Cargo.toml" --locked --quiet -- "$@"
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
if data.get("contract_version") != "mitase/graph-report/v3":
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
for profile, expected_count in [(browser, 4), (default, 3)]:
    if profile.get("completeness") != "complete" or len(profile.get("scopes", [])) != expected_count:
        raise SystemExit(f"{profile.get('profile')} did not assess all configured runner scopes")
    if any(scope.get("status") != "complete" for scope in profile["scopes"]):
        raise SystemExit(f"{profile.get('profile')} did not retain complete runner evidence")
if not any(
    scope.get("provider") == "deno"
    and scope.get("scope") == "deno.json"
    and scope.get("root") == "tools"
    and scope.get("status") == "complete"
    for scope in default["scopes"]
):
    raise SystemExit("normal CLI check did not derive the root Deno task scope")
if check.get("status") != "complete":
    raise SystemExit("complete inventory did not pass Strict through the normal CLI")

graph = json.loads(Path(os.environ["GRAPH_PATH"]).read_text(encoding="utf-8"))
if graph.get("schema_version") != "mitase/cli/v2" or graph.get("operation") != "report graph":
    raise SystemExit("multi-runner graph emitted an unexpected machine contract")
data = graph.get("data", {})
if graph.get("status") != "complete" or data.get("active_profile") != "default":
    raise SystemExit("graph did not aggregate complete configured profile evidence")
if data.get("contract_version") != "mitase/graph-report/v3":
    raise SystemExit("graph omitted the all-profile report contract version")
profiles = {profile.get("profile"): profile for profile in data.get("profiles", [])}
if set(profiles) != {"browser", "default"}:
    raise SystemExit("graph did not include every configured inventory profile")
if profiles["default"].get("inventory", {}).get("completeness") != "complete":
    raise SystemExit("graph reported an incomplete default collection profile")
if profiles["browser"].get("inventory", {}).get("completeness") != "complete":
    raise SystemExit("graph failed to expose complete browser collection evidence")
if not any(
    scope.get("provider") == "deno" and scope.get("status") == "complete"
    for scope in profiles["default"].get("inventory", {}).get("scopes", [])
):
    raise SystemExit("graph omitted the derived Deno inventory scope")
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
if len(tests) != 13:
    raise SystemExit("graph did not preserve the exact multi-runner test inventory")
ugoite_vitest_owner = next(
    (
        test
        for test in tests
        if test.get("native_test", {}).get("provider") == "vitest"
        and test.get("native_test", {}).get("name")
        == "documentation single source of truth > GitHub Markdown links become Starlight routes at build time"
    ),
    None,
)
if ugoite_vitest_owner is None or ugoite_vitest_owner.get("status") != "owned":
    raise SystemExit("normal CLI graph omitted the exact Ugoite Vitest Proof owner")
if ugoite_vitest_owner.get("applicability") != "active":
    raise SystemExit("Ugoite Vitest Proof owner did not retain native applicability")
PY
}

assert_deno_inventory_failure() {
  local inventory_path="$1"
  local expected_status="$2"
  local output_path="$3"
  local workspace_path="$4"

  if MITASE_TEST_INVENTORY="$inventory_path" \
    run_mitase check "$workspace_path" --format json >"$output_path"; then
    echo "strict check accepted Deno inventory state $expected_status" >&2
    return 1
  else
    local check_status=$?
    if [[ "$check_status" -ne 1 ]]; then
      echo "Deno inventory negative control failed unexpectedly with exit $check_status" >&2
      return "$check_status"
    fi
  fi

  OUTPUT_PATH="$output_path" EXPECTED_STATUS="$expected_status" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
profiles = payload.get("data", {}).get("profiles", [])
default = next((profile for profile in profiles if profile.get("profile") == "default"), None)
if default is None:
    codes = [item.get("code") for item in payload.get("diagnostics", [])]
    reasons = [item.get("reason") for item in payload.get("diagnostics", [])]
    raise SystemExit(
        f"Deno negative control omitted the default profile: "
        f"status={payload.get('status')}, data_keys={sorted(payload.get('data', {}).keys())}, "
        f"diagnostics={codes}, reasons={reasons}"
    )
scope = next(
    (scope for scope in default.get("scopes", []) if scope.get("provider") == "deno"),
    None,
)
if scope is None or scope.get("status") != os.environ["EXPECTED_STATUS"]:
    raise SystemExit("Deno negative control did not report the expected derived scope state")
diagnostics = [
    diagnostic
    for diagnostic in payload.get("diagnostics", [])
    if diagnostic.get("code") == "MITASE-INVENTORY-002"
    and diagnostic.get("severity") == "error"
]
if not any(diagnostic.get("primary", {}).get("path") == "deno.json" for diagnostic in diagnostics):
    raise SystemExit("Deno scope failure did not produce a Strict completeness diagnostic")
PY
}

assert_unknown_applicability_failure() {
  local inventory_path="$1"
  local output_path="$2"
  local workspace_path="$3"

  if MITASE_TEST_INVENTORY="$inventory_path" \
    run_mitase check "$workspace_path" --format json >"$output_path"; then
    echo "strict check accepted an unowned native test with unknown applicability" >&2
    return 1
  else
    local check_status=$?
    if [[ "$check_status" -ne 1 ]]; then
      echo "unknown-applicability control failed unexpectedly with exit $check_status" >&2
      return "$check_status"
    fi
  fi

  OUTPUT_PATH="$output_path" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
if payload.get("status") != "partial":
    raise SystemExit("unknown test applicability did not make the assessment partial")
matching = [
    item
    for item in payload.get("diagnostics", [])
    if item.get("code") == "MITASE-TEST-002"
    and item.get("severity") == "error"
    and "legacy-helper-remains-unclaimed" in item.get("reason", "")
]
if len(matching) != 1:
    raise SystemExit("Strict did not diagnose the exact unowned unknown Vitest identity")
if any(
    item.get("code") == "MITASE-TEST-001"
    and "legacy-helper-remains-unclaimed" in item.get("reason", "")
    for item in payload.get("diagnostics", [])
):
    raise SystemExit("unknown applicability was incorrectly reported as a proven unclaimed test")
PY
}

assert_pr_gate_regression() {
  local fixture="$1"
  local output_path="$2"
  local base_sha head_sha

  git -C "$fixture" init --quiet
  git -C "$fixture" config user.name "tohboeh5"
  git -C "$fixture" config user.email "47549972+tohboeh5@users.noreply.github.com"
  git -C "$fixture" add .
  git -C "$fixture" commit --quiet -m "complete Proof baseline"
  base_sha="$(git -C "$fixture" rev-parse HEAD)"

  SPEC_PATH="$fixture/docs/mitase/requirement.yaml" python3 - <<'PY'
import os
from pathlib import Path

path = Path(os.environ["SPEC_PATH"])
contents = path.read_text(encoding="utf-8")
owner = "    verifies: tests/example.rs#test=example_is_available\n"
if contents.count(owner) != 1:
    raise SystemExit("PR gate fixture no longer has exactly one current Proof owner")
path.write_text(contents.replace(owner, ""), encoding="utf-8")
PY
  git -C "$fixture" add docs/mitase/requirement.yaml
  git -C "$fixture" commit --quiet -m "remove a declared native Proof owner"
  head_sha="$(git -C "$fixture" rev-parse HEAD)"

  if (
    cd "$fixture"
    run_mitase report pr --base "$base_sha" --head "$head_sha" --gate --format json >"$output_path"
  ); then
    echo "PR gate accepted removal of a current native Proof owner" >&2
    return 1
  else
    local gate_status=$?
    if [[ "$gate_status" -ne 1 ]]; then
      echo "complete PR gate control failed unexpectedly with exit $gate_status" >&2
      return "$gate_status"
    fi
  fi

  OUTPUT_PATH="$output_path" python3 - <<'PY'
import json
import os
from pathlib import Path

report = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
gate = report.get("data", {}).get("gate", {})
if report.get("status") != "complete" or gate.get("outcome") != "fail":
    raise SystemExit("complete PR gate evidence did not fail on the lost Proof owner")
if not any(item.get("code") == "proof-regressed" for item in gate.get("regressions", [])):
    raise SystemExit("complete PR gate omitted the proven Proof regression")
if gate.get("incomplete"):
    raise SystemExit("complete PR gate evidence was incorrectly marked incomplete")
PY
}

assert_incomplete_pr_gate() {
  local fixture="$1"
  local inventory_path="$2"
  local output_path="$3"
  local revision

  revision="$(git -C "$fixture" rev-parse HEAD)"
  if (
    cd "$fixture"
    MITASE_TEST_INVENTORY="$inventory_path" \
      run_mitase report pr --base "$revision" --head "$revision" --gate --format json >"$output_path"
  ); then
    echo "PR gate accepted a comparison with an incomplete inventory" >&2
    return 1
  else
    local gate_status=$?
    if [[ "$gate_status" -ne 1 ]]; then
      echo "incomplete PR gate control failed unexpectedly with exit $gate_status" >&2
      return "$gate_status"
    fi
  fi

  OUTPUT_PATH="$output_path" python3 - <<'PY'
import json
import os
from pathlib import Path

report = json.loads(Path(os.environ["OUTPUT_PATH"]).read_text(encoding="utf-8"))
gate = report.get("data", {}).get("gate", {})
if report.get("status") != "partial" or gate.get("outcome") != "incomplete":
    raise SystemExit("PR gate did not classify incomplete base/head evidence as incomplete")
if not gate.get("incomplete"):
    raise SystemExit("PR gate omitted the incomplete inventory finding")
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
    if [[ "$version" == "0.3.6" ]]; then
      bash scripts/ci/check-native-test-audit-release-smoke.sh \
        "$repo_root/target/rust/debug/mitase" \
        fixtures/acceptance/native-test-audit-v036
    fi
    if [[ "$version" == "0.3.7" ]]; then
      bash scripts/ci/check-tokio-test-inventory-release-smoke.sh \
        "$repo_root/target/rust/debug/mitase" \
        fixtures/acceptance/native-tokio-test-v037
    fi
    multirunner_fixture="$tmp_dir/ugoite-multirunner-fixture"
    cp -R fixtures/acceptance/ugoite-multirunner-v3 "$multirunner_fixture"
    git -C "$multirunner_fixture" init --quiet
    git -C "$multirunner_fixture" add .
    git -C "$multirunner_fixture" \
      -c user.name="tohboeh5" \
      -c user.email="47549972+tohboeh5@users.noreply.github.com" \
      commit --quiet -m "fixture snapshot"
    python3 scripts/acceptance/generate-ugoite-multirunner-inventory.py \
      --workspace "$multirunner_fixture" \
      --output "$tmp_dir/ugoite-multirunner-inventory.json"
    MITASE_TEST_INVENTORY="$tmp_dir/ugoite-multirunner-inventory.json" \
      run_mitase check "$multirunner_fixture" --format json >"$tmp_dir/multirunner-check.json"
    MITASE_TEST_INVENTORY="$tmp_dir/ugoite-multirunner-inventory.json" \
      run_mitase report graph "$multirunner_fixture" >"$tmp_dir/multirunner-graph.json"
    assert_multirunner_acceptance \
      "$tmp_dir/multirunner-check.json" \
      "$tmp_dir/multirunner-graph.json"
    python3 - "$tmp_dir/ugoite-multirunner-inventory.json" "$tmp_dir" <<'PY'
import copy
import hashlib
import json
import struct
import sys
from pathlib import Path

source = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
output_dir = Path(sys.argv[2])
for scenario in ("missing", "partial", "selected", "unknown", "partial-browser"):
    inventory = copy.deepcopy(source)
    found_browser_scope = False
    for snapshot in inventory["snapshots"]:
        if scenario == "missing":
            snapshot["collections"] = [
                collection
                for collection in snapshot["collections"]
                if collection["provider"] != "deno"
            ]
        elif scenario == "unknown":
            found = False
            for collection in snapshot["collections"]:
                if collection["provider"] != "vitest":
                    continue
                for test in collection["tests"]:
                    if test["name"] == "legacy-helper-remains-unclaimed":
                        test["applicability"] = "unknown"
                        found = True
            if not found:
                raise SystemExit("unknown applicability fixture identity was not found")
        else:
            for collection in snapshot["collections"]:
                if (
                    scenario == "partial-browser"
                    and snapshot["profile"] == "browser"
                    and collection["provider"] == "playwright"
                ):
                    collection["completeness"] = "partial"
                    found_browser_scope = True
                elif scenario == "partial" and collection["provider"] == "deno":
                    collection["completeness"] = "partial"
                elif scenario == "selected" and collection["provider"] == "deno":
                    collection["selection"] = "selected"
        files = {}
        for collection in snapshot["collections"]:
            for field in ("source_files", "inputs"):
                for item in collection[field]:
                    files[item["path"]] = item["sha256"]
        for checker_collection in snapshot["checkers"]:
            for item in checker_collection["inputs"]:
                files[item["path"]] = item["sha256"]
        fingerprint = hashlib.sha256()
        for path, digest in sorted(files.items()):
            encoded = path.encode("utf-8")
            fingerprint.update(struct.pack(">Q", len(encoded)))
            fingerprint.update(encoded)
            fingerprint.update(digest.encode("ascii"))
        snapshot["fingerprint"] = f"sha256:{fingerprint.hexdigest()}"
    if scenario == "partial-browser" and not found_browser_scope:
        raise SystemExit("browser Playwright scope was not found for incomplete-gate control")
    (output_dir / f"ugoite-multirunner-{scenario}.json").write_text(
        json.dumps(inventory, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
PY
    assert_deno_inventory_failure \
      "$tmp_dir/ugoite-multirunner-missing.json" missing "$tmp_dir/deno-missing-check.json" \
      "$multirunner_fixture"
    assert_deno_inventory_failure \
      "$tmp_dir/ugoite-multirunner-partial.json" partial "$tmp_dir/deno-partial-check.json" \
      "$multirunner_fixture"
    assert_deno_inventory_failure \
      "$tmp_dir/ugoite-multirunner-selected.json" selected-only "$tmp_dir/deno-selected-check.json" \
      "$multirunner_fixture"
    assert_unknown_applicability_failure \
      "$tmp_dir/ugoite-multirunner-unknown.json" "$tmp_dir/unknown-applicability-check.json" \
      "$multirunner_fixture"
    pr_gate_fixture="$tmp_dir/pr-gate-fixture"
    cp -R fixtures/first-run-short "$pr_gate_fixture"
    assert_pr_gate_regression \
      "$pr_gate_fixture" \
      "$tmp_dir/pr-gate-regression.json"
    assert_incomplete_pr_gate \
      "$multirunner_fixture" \
      "$tmp_dir/ugoite-multirunner-partial-browser.json" \
      "$tmp_dir/pr-gate-incomplete.json"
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
