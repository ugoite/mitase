#!/usr/bin/env bash

set -euo pipefail

if [[ "$#" -ne 4 ]]; then
  echo "usage: $0 <version> <target> <archive> <fixture>" >&2
  exit 2
fi

version="$1"
target="$2"
archive="$3"
fixture="$4"
repo_root="$(cd "$(dirname "$0")/../.." && pwd)"

case "$target" in
  x86_64-unknown-linux-gnu | aarch64-unknown-linux-gnu | \
    x86_64-apple-darwin | aarch64-apple-darwin)
    ;;
  *)
    echo "unsupported release target: $target" >&2
    exit 1
    ;;
esac

expected_archive="mitase-${version}-${target}.tar.gz"

if [[ "$(basename "$archive")" != "$expected_archive" ]]; then
  echo "unexpected release archive name: $(basename "$archive")" >&2
  exit 1
fi

if [[ ! -f "$archive" ]]; then
  echo "release archive does not exist: $archive" >&2
  exit 1
fi

checksum_file="${archive}.sha256"
if [[ ! -f "$checksum_file" ]]; then
  echo "release archive checksum is missing: $checksum_file" >&2
  exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$(dirname "$archive")" && sha256sum -c "$(basename "$checksum_file")")
elif command -v shasum >/dev/null 2>&1; then
  (cd "$(dirname "$archive")" && shasum -a 256 -c "$(basename "$checksum_file")")
else
  echo "release archive smoke test requires sha256sum or shasum" >&2
  exit 1
fi

entry_count=0
entry_name=""
while IFS= read -r entry; do
  entry_count=$((entry_count + 1))
  entry_name="$entry"
done < <(tar -tzf "$archive")
if [[ "$entry_count" -ne 1 || "$entry_name" != "mitase" ]]; then
  echo "release archive must contain exactly the mitase executable" >&2
  printf 'entries: %s\n' "${entry_name:-<empty>}" >&2
  exit 1
fi

temp_dir="$(mktemp -d "${TMPDIR:-/tmp}/mitase-package-smoke.XXXXXX")"
trap 'rm -rf "$temp_dir"' EXIT

tar -xzf "$archive" -C "$temp_dir"
binary="$temp_dir/mitase"
if [[ ! -x "$binary" ]]; then
  echo "packaged Mitase binary is not executable" >&2
  exit 1
fi

expected_version="mitase ${version#v}"
actual_version="$($binary --version)"
if [[ "$actual_version" != "$expected_version" ]]; then
  echo "packaged Mitase version mismatch" >&2
  printf 'expected: %s\nactual:   %s\n' "$expected_version" "$actual_version" >&2
  exit 1
fi

assert_authoring_v2_rejected() {
  local command_name="$1"
  local output_path="$2"
  local error_path="$3"
  shift 3

  if "$binary" "$@" >"$output_path" 2>"$error_path"; then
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
if not matching[0].get("primary", {}).get("path"):
    raise SystemExit(f"{os.environ['COMMAND_NAME']} rejection has no source path")
PY
}

release_line="${version#v}"
case "$release_line" in
  0.3.*)
    "$binary" check "$fixture" >/dev/null
    v2_fixture="${repo_root}/fixtures/rejected/authoring-v2"
    assert_authoring_v2_rejected \
      check \
      "$temp_dir/v2-check.json" \
      "$temp_dir/v2-check.stderr" \
      check "$v2_fixture" --format json
    assert_authoring_v2_rejected \
      validate \
      "$temp_dir/v2-validate.json" \
      "$temp_dir/v2-validate.stderr" \
      validate workspace "$v2_fixture" --format json

    "$binary" report graph "$fixture" >"$temp_dir/graph.json"
    CONTRACT_PATH="$temp_dir/graph.json" python3 - <<'PY'
import json
import os
import re
from pathlib import Path

graph = json.loads(Path(os.environ["CONTRACT_PATH"]).read_text(encoding="utf-8"))
data = graph.get("data", {})
if (
    graph.get("schema_version") != "mitase/cli/v2"
    or graph.get("operation") != "report graph"
    or data.get("contract_version") != "mitase/graph-report/v3"
    or not data.get("items")
    or not data.get("profiles")
):
    raise SystemExit("package smoke graph report is invalid")
has_owned_native_test = False
for profile in data["profiles"]:
    proofs = profile.get("proofs")
    if not isinstance(proofs, dict) or not isinstance(proofs.get("obligations"), list):
        raise SystemExit("package smoke profile Proof report is invalid")
    native_tests = proofs.get("native_tests")
    if not isinstance(native_tests, list):
        raise SystemExit("package smoke native-test audit is missing")
    for test in native_tests:
        if (
            not isinstance(test, dict)
            or not isinstance(test.get("identity"), str)
            or not test["identity"]
            or test.get("status") not in {"owned", "unclaimed", "unknown", "inactive"}
            or not isinstance(test.get("proofs"), list)
            or not isinstance(test.get("sources"), list)
            or not test["sources"]
        ):
            raise SystemExit("package smoke native-test audit row is invalid")
        if (test["status"] == "owned") != bool(test["proofs"]):
            raise SystemExit("package smoke native-test ownership contradicts its Proof references")
        for proof in test["proofs"]:
            if (
                not isinstance(proof, dict)
                or not isinstance(proof.get("criterion"), str)
                or not proof["criterion"]
                or not isinstance(proof.get("id"), str)
                or not proof["id"]
            ):
                raise SystemExit("package smoke native-test Proof reference is invalid")
        for source in test["sources"]:
            span = source.get("span") if isinstance(source, dict) else None
            if (
                not isinstance(source, dict)
                or not isinstance(source.get("path"), str)
                or not source["path"]
                or not isinstance(span, dict)
                or any(
                    type(span.get(field)) is not int
                    for field in ("byte_start", "byte_end", "line_start", "line_end")
                )
                or not 0 <= span["byte_start"] <= span["byte_end"]
                or not 1 <= span["line_start"] <= span["line_end"]
            ):
                raise SystemExit("package smoke native-test source provenance is invalid")
        native = test.get("native_test")
        source_paths = [source["path"] for source in test["sources"]]
        if native is None:
            if test["status"] in {"owned", "unclaimed", "inactive"}:
                raise SystemExit("package smoke native-test row lacks exact identity")
        elif (
            not isinstance(native, dict)
            or not isinstance(native.get("provider"), str)
            or not native["provider"]
            or not isinstance(native.get("name"), str)
            or not native["name"]
            or ("suite" in native and (
                not isinstance(native["suite"], list)
                or any(not isinstance(part, str) or not part for part in native["suite"])
            ))
            or any(
                field in native and native[field] is not None and not isinstance(native[field], str)
                for field in ("project", "harness")
            )
        ):
            raise SystemExit("package smoke native-test identity is invalid")
        else:
            adapter, separator, identity_path = test["identity"].partition(":")
            if not separator or not adapter:
                raise SystemExit("package smoke native-test row has a noncanonical identity")
            identity_matches_native = False
            for path in source_paths:
                marker = f"{path}::test::"
                if not identity_path.startswith(marker):
                    continue
                encoded_identity = identity_path[len(marker) :]
                try:
                    encoded_native, end = json.JSONDecoder().raw_decode(encoded_identity)
                except json.JSONDecodeError:
                    continue
                declaration_suffix = encoded_identity[end:]
                if declaration_suffix and not re.fullmatch(
                    r"\[native-declaration:[1-9][0-9]*\]", declaration_suffix
                ):
                    continue
                if encoded_native == native:
                    identity_matches_native = True
                    break
            if not identity_matches_native:
                raise SystemExit("package smoke native-test identity does not match its exact identity")
            if test["status"] == "owned":
                has_owned_native_test = True
if not has_owned_native_test:
    raise SystemExit("package smoke fixture omitted its owned native test")
PY

    "$binary" normalize "${repo_root}/fixtures/first-run-short/docs/mitase/requirement.yaml" --stdout --format json >"$temp_dir/normalized.json"
    CONTRACT_PATH="$temp_dir/normalized.json" python3 - <<'PY'
import json
import os
from pathlib import Path

response = json.loads(Path(os.environ["CONTRACT_PATH"]).read_text(encoding="utf-8"))
if (
    response.get("schema_version") != "mitase/cli/v2"
    or response.get("operation") != "normalize"
):
    raise SystemExit("package smoke normalize output has the wrong CLI envelope")
payload = response.get("data", {})
if payload.get("contract_version") != "mitase/normalization-result/v2":
    raise SystemExit("package smoke normalize output lacks the authoring v3 contract")
if payload.get("provenance", {}).get("source_schema") != "mitase/authoring/v3":
    raise SystemExit("package smoke normalize output has unexpected source provenance")
if not isinstance(payload.get("semantic"), list) or not payload["semantic"]:
    raise SystemExit("package smoke normalize output has no derived graph")
PY
    if [[ "$version" == "v0.3.6" ]]; then
      bash "${repo_root}/scripts/ci/check-native-test-audit-release-smoke.sh" \
        "$binary" \
        "${repo_root}/fixtures/acceptance/native-test-audit-v036"
    fi
    if [[ "$version" == "v0.3.7" ]]; then
      bash "${repo_root}/scripts/ci/check-tokio-test-inventory-release-smoke.sh" \
        "$binary" \
        "${repo_root}/fixtures/acceptance/native-tokio-test-v037"
    fi
    ;;
  *)
    echo "unsupported release line for package smoke: $version" >&2
    exit 1
    ;;
esac
