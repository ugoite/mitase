#!/usr/bin/env bash
# FEAT-QUALITY-001

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
temp_root=""
server_pid=""

cleanup() {
  if [[ -n "${server_pid:-}" ]]; then
    kill "$server_pid" 2>/dev/null || true
    wait "$server_pid" 2>/dev/null || true
  fi
  if [[ -n "${temp_root:-}" && -d "${temp_root}" ]]; then
    rm -rf "${temp_root}"
  fi
}

resolve_binary_name() {
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) printf 'mitase.exe\n' ;;
    *) printf 'mitase\n' ;;
  esac
}

resolve_package_version() {
  python3 - <<'PY'
from pathlib import Path
import tomllib

cargo_toml = Path("Cargo.toml")
with cargo_toml.open("rb") as handle:
    data = tomllib.load(handle)
package = data["package"]
if "version" in package and isinstance(package["version"], str):
    print(package["version"])
elif package.get("version", {}).get("workspace") is True:
    print(data["workspace"]["package"]["version"])
else:
    raise SystemExit("failed to resolve package version")
PY
}

setup_workspace() {
  local fixture="$1"
  local workspace="$2"

  cp -R "$fixture" "$workspace"
  git -C "$workspace" init >/dev/null
  git -C "$workspace" config user.email "ci@example.invalid"
  git -C "$workspace" config user.name "CI"
  git -C "$workspace" add -A
  git -C "$workspace" commit --quiet -m "fixture snapshot"
  git -C "$workspace" update-ref refs/remotes/origin/main HEAD
}

assert_authoring_v2_rejected() {
  local command_name="$1"
  local output_path="$2"
  local error_path="$3"
  shift 3

  if "$installed_binary" "$@" >"$output_path" 2>"$error_path"; then
    echo "$command_name unexpectedly accepted authoring v2" >&2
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
if not matching[0].get("primary", {}).get("path"):
    raise SystemExit(f"{os.environ['COMMAND_NAME']} rejection has no source path")
PY
}

main() {
  local install_root binary_name installed_binary expected_version actual_version workspace fixture
  local v2_workspace validation_report

  trap cleanup EXIT
  cd "$repo_root"

  temp_root="$(mktemp -d)"
  install_root="${temp_root}/install"
  binary_name="$(resolve_binary_name)"
  installed_binary="${install_root}/bin/${binary_name}"
  expected_version="$(resolve_package_version)"
  workspace="${temp_root}/workspace"
  case "$expected_version" in
    0.3.*)
      fixture="${repo_root}/fixtures/acceptance/ugoite-current-ops-v3"
      ;;
    *)
      echo "unsupported release line for installed-binary smoke: $expected_version" >&2
      exit 1
      ;;
  esac
  cargo install --path "$repo_root" --root "$install_root" --force --locked

  actual_version="$("${installed_binary}" --version)"
  test "${actual_version}" = "mitase ${expected_version}"
  "${installed_binary}" init --help >/dev/null
  init_workspace="${temp_root}/init-workspace"
  mkdir -p "$init_workspace"
  "${installed_binary}" init "$init_workspace" >/dev/null
  test -f "${init_workspace}/mitase.yaml"
  test -f "${init_workspace}/docs/mitase/.gitkeep"
  setup_workspace "$fixture" "$workspace"

  validation_report="${temp_root}/validation.json"
  if ! "${installed_binary}" validate workspace "$workspace" --format json >"$validation_report"; then
    cat "$validation_report" >&2
    exit 1
  fi

  if [[ "$expected_version" == 0.3.* ]]; then
    "${installed_binary}" check "$workspace" >/dev/null
    "${installed_binary}" report graph "$workspace" >/dev/null
    if [[ "$expected_version" == "0.3.6" ]]; then
      bash "${repo_root}/scripts/ci/check-native-test-audit-release-smoke.sh" \
        "$installed_binary" \
        "${repo_root}/fixtures/acceptance/native-test-audit-v036"
    fi
    if [[ "$expected_version" == "0.3.7" ]]; then
      bash "${repo_root}/scripts/ci/check-tokio-test-inventory-release-smoke.sh" \
        "$installed_binary" \
        "${repo_root}/fixtures/acceptance/native-tokio-test-v037"
    fi
    v2_workspace="${temp_root}/v2-workspace"
    setup_workspace "${repo_root}/fixtures/rejected/authoring-v2" "$v2_workspace"
    assert_authoring_v2_rejected \
      check \
      "${temp_root}/v2-check.json" \
      "${temp_root}/v2-check.stderr" \
      check "$v2_workspace" --format json
    assert_authoring_v2_rejected \
      validate \
      "${temp_root}/v2-validate.json" \
      "${temp_root}/v2-validate.stderr" \
      validate workspace "$v2_workspace" --format json
    "${installed_binary}" normalize "${repo_root}/fixtures/first-run-short/docs/mitase/requirement.yaml" --stdout --format json \
      >"${temp_root}/normalized.json"
    CONTRACT_PATH="${temp_root}/normalized.json" python3 - <<'PY'
import json
import os
from pathlib import Path

payload = json.loads(Path(os.environ["CONTRACT_PATH"]).read_text(encoding="utf-8"))
if (
    payload.get("schema_version") != "mitase/cli/v2"
    or payload.get("operation") != "normalize"
):
    raise SystemExit("installed smoke normalize output has the wrong CLI envelope")
payload = payload.get("data", {})
if payload.get("contract_version") != "mitase/normalization-result/v2":
    raise SystemExit("installed smoke normalize output lacks the authoring v3 contract")
if payload.get("provenance", {}).get("source_schema") != "mitase/authoring/v3":
    raise SystemExit("installed smoke normalize output has unexpected source provenance")
if not isinstance(payload.get("semantic"), list) or not payload["semantic"]:
    raise SystemExit("installed smoke normalize output has no derived graph")
PY
  fi
}

main "$@"
