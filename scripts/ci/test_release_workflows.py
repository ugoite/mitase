from __future__ import annotations

import os
import re
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path


ROOT = Path(__file__).parents[2]
CANDIDATE = ROOT / ".github/workflows/release-candidate.yml"
PUBLISH = ROOT / ".github/workflows/release-publish.yml"
ACCEPTANCE = ROOT / "scripts/ci/check-release-acceptance.sh"
DEBT_AUDIT = ROOT / "scripts/ci/check-v3-cutover-debt.py"
PACKAGE = ROOT / "scripts/ci/package-release.sh"
PACKAGE_SMOKE = ROOT / "scripts/ci/verify-packaged-release.sh"
RELEASE_MANIFEST = ROOT / "scripts/ci/release_manifest.py"
INSTALLER = ROOT / "scripts/install-mitase.sh"
PINNED_ACTION = re.compile(r"^\s*(?:-\s*)?uses:\s+[^\s@]+@[0-9a-f]{40}(?:\s+#.*)?$")


class ReleaseWorkflowTests(unittest.TestCase):
    def test_release_delivery_is_split_into_candidate_and_promotion(self) -> None:
        self.assertFalse((ROOT / ".github/workflows/release-artifacts.yml").exists())
        self.assertTrue(CANDIDATE.is_file())
        self.assertTrue(PUBLISH.is_file())

    def test_old_release_authorities_are_removed(self) -> None:
        self.assertFalse((ROOT / ".github/workflows/release-please.yml").exists())
        self.assertFalse((ROOT / ".release-please-manifest.json").exists())
        self.assertFalse((ROOT / "release-please-config.json").exists())
        installer = (ROOT / "scripts/install-mitase.sh").read_text(encoding="utf-8")
        self.assertIn('DEFAULT_VERSION_SELECTOR="v0.3.7"', installer)
        self.assertNotIn("__MITASE_RELEASE_TAG__", installer)
        candidate = CANDIDATE.read_text(encoding="utf-8")
        self.assertIn('Path("Cargo.toml")', candidate)
        self.assertIn(r"\[workspace\.package\]", candidate)

    def test_v037_is_the_authoritative_stable_release(self) -> None:
        cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
        installer = (ROOT / "scripts/install-mitase.sh").read_text(encoding="utf-8")
        acceptance = (ROOT / "docs/project/release-acceptance.md").read_text(
            encoding="utf-8"
        )
        release_notes = (ROOT / "docs/project/release-notes-0.2.0.md").read_text(
            encoding="utf-8"
        )
        current_release_notes = (ROOT / "docs/project/release-notes-0.3.7.md").read_text(
            encoding="utf-8"
        )

        self.assertIn('version = "0.3.7"', cargo)
        workspace_versions = re.findall(
            r'(?m)^name = "mitase(?:-[^"]+)?"\nversion = "0.3.7"$', lock
        )
        # The migration crate was removed by the v0.3 breaking authoring cutover.
        self.assertEqual(len(workspace_versions), 9)
        self.assertIn('DEFAULT_VERSION_SELECTOR="v0.3.7"', installer)
        self.assertIn("# Mitase 0.3.7 release notes", current_release_notes)
        self.assertIn("`v0.3.7`", current_release_notes)
        self.assertIn("## v0.3.7 candidate gates", acceptance)
        release_acceptance = ACCEPTANCE.read_text(encoding="utf-8")
        package_smoke = PACKAGE_SMOKE.read_text(encoding="utf-8")
        installed_smoke = (ROOT / "scripts/ci/installed-binary-smoke.sh").read_text(
            encoding="utf-8"
        )
        tokio_smoke = (ROOT / "scripts/ci/check-tokio-test-inventory-release-smoke.sh").read_text(
            encoding="utf-8"
        )
        tokio_fixture = (
            ROOT / "fixtures/acceptance/native-tokio-test-v037/src/lib.rs"
        ).read_text(encoding="utf-8")
        self.assertIn("check-tokio-test-inventory-release-smoke.sh", release_acceptance)
        self.assertIn("native-tokio-test-v037", release_acceptance)
        self.assertIn('if [[ "$version" == "v0.3.7" ]]', package_smoke)
        self.assertIn('if [[ "$expected_version" == "0.3.7" ]]', installed_smoke)
        self.assertIn("#[tokio::test]", tokio_fixture)
        self.assertIn('"status") != "owned"', tokio_smoke)
        candidate_contract = (
            ROOT / "docs/project/release-candidate-contract.md"
        ).read_text(encoding="utf-8")
        self.assertIn("release line is v0.3.7", candidate_contract)
        self.assertIn(
            "Earlier release tags remain immutable historical artifacts",
            " ".join(acceptance.split()),
        )
        self.assertIn("first stable release", release_notes)
        self.assertIn("not supported release channels", release_notes)

    def test_candidate_summary_renders_literal_markdown_code_spans(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        marker = "          {\n            printf '%s\\n' '### Mitase release candidate'"
        start = workflow.index(marker)
        closing = '          } >>"$GITHUB_STEP_SUMMARY"'
        end = workflow.index(closing, start) + len(closing)
        script = "set -euo pipefail\n" + textwrap.dedent(workflow[start:end])

        with tempfile.TemporaryDirectory() as directory:
            summary_path = Path(directory) / "summary.md"
            environment = dict(os.environ)
            environment.update(
                {
                    "VERSION": "v0.3.7",
                    "SOURCE_SHA": "a" * 40,
                    "candidate_id": "sha256:" + "b" * 64,
                    "GITHUB_STEP_SUMMARY": str(summary_path),
                }
            )
            result = subprocess.run(
                ["bash", "-c", script],
                check=False,
                capture_output=True,
                text=True,
                env=environment,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stderr, "")
            self.assertEqual(
                summary_path.read_text(encoding="utf-8"),
                "### Mitase release candidate\n"
                "- version: `v0.3.7`\n"
                f"- source SHA: `{environment['SOURCE_SHA']}`\n"
                f"- candidate ID: `{environment['candidate_id']}`\n",
            )

    def test_candidate_requires_source_sha_and_builds_manifest_after_packaging(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        for required in (
            "workflow_dispatch:",
            "source_sha:",
            "ref: ${{ inputs.source_sha }}",
            "ref: ${{ needs.preflight.outputs.source_sha }}",
            "rustup component add rustfmt clippy",
            "npm ci --prefix website --no-audit --no-fund",
            "npm ci --prefix editors/vscode --no-audit --no-fund",
            "release_candidate.py build",
            "release_candidate.py validate",
            "name: mitase-release-candidate",
            "name: Run release-line acceptance gate",
            "bash scripts/ci/check-release-acceptance.sh",
            "scripts/ci/release_manifest.py build",
            "scripts/ci/release_manifest.py validate",
            "SHA256SUMS",
            "release-manifest.json",
        ):
            self.assertIn(required, workflow)
        self.assertNotIn("gh release create", workflow)
        self.assertNotIn("oras push", workflow)
        self.assertNotIn("__MITASE_RELEASE_TAG__", workflow)

    def test_release_selection_is_stable_only(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        installer = (ROOT / "scripts/install-mitase.sh").read_text(encoding="utf-8")
        release_manifest = (ROOT / "scripts/ci/release_manifest.py").read_text(encoding="utf-8")

        self.assertIn(r're.fullmatch(r"\d+\.\d+\.\d+", version)', workflow)
        self.assertNotIn("alpha|beta", workflow)
        self.assertNotIn("alpha", installer)
        self.assertNotIn("beta", installer)
        self.assertNotIn("alpha", release_manifest)
        self.assertNotIn("beta", release_manifest)

    def test_candidate_checksum_artifacts_are_unique_per_target(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        self.assertIn('checksum_file="checksums-${{ matrix.target }}.sha256"', workflow)
        self.assertNotIn("> checksums.sha256", workflow)

    def test_candidate_builds_four_versioned_unix_archives_and_smoke_tests_them(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        for target in (
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
        ):
            self.assertIn(f"target: {target}", workflow)
        self.assertEqual(
            workflow.count("runner: macos-15\n            target: aarch64-apple-darwin"),
            2,
        )
        self.assertNotIn("runner: macos-14", workflow)
        self.assertNotIn("x86_64-pc-windows-msvc", workflow)
        self.assertIn('"${{ needs.preflight.outputs.version }}"', workflow)
        self.assertIn("package-smoke:", workflow)
        self.assertIn("ubuntu-24.04-arm", workflow)
        self.assertIn("scripts/ci/verify-packaged-release.sh", workflow)
        self.assertIn("- package-smoke", workflow)
        self.assertNotIn(".zip", workflow)

    def test_v3_smoke_paths_use_the_v3_fixture_and_reject_authoring_v2(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        package_smoke = PACKAGE_SMOKE.read_text(encoding="utf-8")
        release_acceptance = ACCEPTANCE.read_text(encoding="utf-8")
        installed_smoke = (ROOT / "scripts/ci/installed-binary-smoke.sh").read_text(
            encoding="utf-8"
        )

        self.assertIn("ugoite-current-ops-v3", workflow)
        self.assertIn("v0.3.*", workflow)
        self.assertIn("fixtures/rejected/authoring-v2", package_smoke)
        self.assertIn("MITASE-AUTHORING-001", package_smoke)
        self.assertNotIn("mitase migrate", package_smoke)
        for source in (installed_smoke,):
            self.assertIn("ugoite-current-ops-v3", source)
            self.assertIn("fixtures/rejected/authoring-v2", source)
            self.assertIn("MITASE-AUTHORING-001", source)
            self.assertNotIn("mitase migrate", source)
            self.assertIn('payload.get("schema_version") != "mitase/cli/v2"', source)
            self.assertIn('payload = payload.get("data", {})', source)
        self.assertIn("0.3.*", package_smoke)
        self.assertIn("0.3.*", installed_smoke)
        self.assertIn("check-native-test-audit-release-smoke.sh", package_smoke)
        self.assertIn("check-native-test-audit-release-smoke.sh", installed_smoke)
        self.assertTrue(
            (ROOT / "scripts/ci/check-native-test-audit-release-smoke.sh").is_file()
        )
        self.assertIn("native-test-audit-v036", release_acceptance)

    def test_v3_release_acceptance_requires_the_cutover_debt_audit(self) -> None:
        acceptance = ACCEPTANCE.read_text(encoding="utf-8")
        acceptance_docs = (ROOT / "docs/project/release-acceptance.md").read_text(
            encoding="utf-8"
        )
        self.assertIn("python3 scripts/ci/check-v3-cutover-debt.py", acceptance)
        self.assertIn("cutover-debt audit", acceptance_docs)
        self.assertTrue(DEBT_AUDIT.is_file())
        result = subprocess.run(
            ["python3", str(DEBT_AUDIT)], capture_output=True, text=True
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("v0.3 cutover debt audit passed", result.stdout)

    def test_package_tools_are_present(self) -> None:
        self.assertTrue(PACKAGE.is_file())
        self.assertTrue(PACKAGE_SMOKE.is_file())
        self.assertTrue(RELEASE_MANIFEST.is_file())
        self.assertTrue(PACKAGE.stat().st_mode & 0o111)
        self.assertTrue(PACKAGE_SMOKE.stat().st_mode & 0o111)
        self.assertTrue(
            (ROOT / "scripts/ci/check-native-test-audit-release-smoke.sh").stat().st_mode
            & 0o111
        )
        self.assertTrue(RELEASE_MANIFEST.stat().st_mode & 0o111)
        self.assertNotIn("windows", PACKAGE.read_text(encoding="utf-8"))
        self.assertNotIn("zip", PACKAGE.read_text(encoding="utf-8"))

    def test_release_fallback_uses_the_selected_release_tag(self) -> None:
        installer = INSTALLER.read_text(encoding="utf-8")
        self.assertIn("tag = filtered[0][3]", installer)
        self.assertIn('archive_name = f\"mitase-{tag}-{target}.tar.gz\"', installer)
        self.assertNotIn("windows", installer)

    def test_promotion_downloads_by_run_id_and_never_builds(self) -> None:
        workflow = PUBLISH.read_text(encoding="utf-8")
        for required in (
            "candidate_run_id:",
            "candidate_id:",
            "run-id: ${{ inputs.candidate_run_id }}",
            "--candidate-id \"$INPUT_CANDIDATE_ID\"",
            "--artifact-root \"$artifact_root\"",
            "release_manifest.py validate",
            "sha256sum -c SHA256SUMS",
            "gh release create",
            "publish-package.sh",
        ):
            self.assertIn(required, workflow)
        for forbidden in ("cargo build", "cargo install", "docker build", "release-artifacts.yml"):
            self.assertNotIn(forbidden, workflow)
        self.assertLess(
            workflow.index("name: Verify candidate identity and exact artifact bytes"),
            workflow.index("name: Publish exact release assets"),
        )
        self.assertLess(
            workflow.index("name: Publish exact release assets"),
            workflow.index("name: Publish exact package archives"),
        )

    def test_candidate_manifest_checksum_is_relative_to_bundle_root(self) -> None:
        workflow = CANDIDATE.read_text(encoding="utf-8")
        self.assertIn(
            "sha256sum candidate-manifest.json > candidate-manifest.json.sha256",
            workflow,
        )
        self.assertNotIn(
            "sha256sum target/candidate-bundle/candidate-manifest.json",
            workflow,
        )

    def test_new_workflow_actions_are_commit_pinned(self) -> None:
        for workflow_path in (CANDIDATE, PUBLISH):
            for line in workflow_path.read_text(encoding="utf-8").splitlines():
                if "uses:" in line and "./" not in line:
                    self.assertRegex(line, PINNED_ACTION)

    def test_release_acceptance_gate_covers_the_semantic_release_line(self) -> None:
        self.assertTrue(ACCEPTANCE.is_file())
        self.assertTrue(ACCEPTANCE.stat().st_mode & 0o111)
        script = ACCEPTANCE.read_text(encoding="utf-8")
        for required in (
            '0.3.*)',
            "MITASE-AUTHORING-001",
            "mitase/normalization-result/v2",
            "mitase/authoring/v3",
            "report graph",
            'graph.get("operation") != "report graph"',
            'data.get("contract_version") != "mitase/graph-report/v3"',
            'data.get("profiles")',
            'proofs = profile["proofs"]',
            'obligations = proofs.get("obligations")',
            'assessment = obligation.get("assessment", {})',
            'assessment.get("criterion")',
            "check-architecture.py",
        ):
            self.assertIn(required, script)
        for retired in (
            "mitase migrate",
            "MITASE-SOURCE-001",
            "fixtures/v1/valid-web-app",
            "0.2.*)",
        ):
            self.assertNotIn(retired, script)


if __name__ == "__main__":
    unittest.main()
