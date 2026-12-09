from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).parents[2]
SCRIPT = ROOT / "scripts/ci/package-release.sh"


class PackageReleaseTests(unittest.TestCase):
    def test_unix_archive_is_versioned_and_contains_only_mitase(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "mitase"
            output = root / "artifacts"
            binary.write_text(
                "#!/usr/bin/env sh\nprintf 'mitase 0.1.8\\n'\n", encoding="utf-8"
            )
            binary.chmod(0o755)

            result = subprocess.run(
                [
                    str(SCRIPT),
                    "x86_64-unknown-linux-gnu",
                    str(binary),
                    str(output),
                    "v0.1.8",
                ],
                capture_output=True,
                text=True,
            )

            self.assertEqual(result.returncode, 0, result.stderr)
            archive = output / "mitase-v0.1.8-x86_64-unknown-linux-gnu.tar.gz"
            self.assertTrue(archive.is_file())
            self.assertTrue((output / f"{archive.name}.sha256").is_file())
            entries = subprocess.check_output(
                ["tar", "-tzf", str(archive)], text=True
            ).splitlines()
            self.assertEqual(entries, ["mitase"])

    def test_v3_package_smoke_checks_v2_rejection_and_machine_projections(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "mitase"
            output = root / "artifacts"
            binary.write_text(
                """#!/usr/bin/env python3
import json
import os
import sys

audit_failure = os.environ.get("MITASE_AUDIT_SMOKE_FAILURE")

if sys.argv[1:] == ["--version"]:
    print("mitase 0.3.6")
    raise SystemExit(0)
if sys.argv[1] in {"check", "validate"}:
    if "authoring-v2" in " ".join(sys.argv):
        print(json.dumps({
            "diagnostics": [{
                "code": "MITASE-AUTHORING-001",
                "suggested_action": "rewrite as sparse authoring v3",
                "primary": {"path": "spec/specification.yaml"},
            }]
        }))
        raise SystemExit(1)
    if sys.argv[1] == "check" and "unregistered-c" in " ".join(sys.argv):
        diagnostic = {
            "code": "MITASE-TEST-001",
            "severity": "error",
            "primary": {"path": "tests/audit.rs"},
            "subject": {
                "kind": "native-test-identity",
                "value": 'rust:tests/audit.rs::test::{"provider":"rust","name":"unregistered_c","harness":"Cargo.toml::audit"}',
            },
        }
        if audit_failure == "wrong-c-identity":
            diagnostic["subject"]["value"] = "not_an_exact_unregistered_c_identity"
        elif audit_failure == "wrong-c-subject-kind":
            diagnostic["subject"]["kind"] = "other"
        elif audit_failure == "wrong-c-path":
            diagnostic["primary"]["path"] = "unrelated/tests/audit.rs"
        print(json.dumps({
            "status": "complete",
            "diagnostics": [diagnostic],
        }))
        raise SystemExit(1)
    raise SystemExit(0)
if sys.argv[1:3] == ["report", "graph"]:
    if "native-test-audit-v036" in sys.argv[3]:
        graph = {
            "schema_version": "mitase/cli/v2",
            "operation": "report graph",
            "status": "complete",
            "data": {
                "profiles": [{
                    "inventory": {"completeness": "complete"},
                "proofs": {
                    "native_tests": [
                        {
                            "native_test": {"provider": "rust", "name": "primary_a"},
                            "identity": 'rust:tests/audit.rs::test::{"provider":"rust","name":"primary_a","harness":"Cargo.toml::audit"}',
                            "status": "owned",
                            "proofs": [{"criterion": "REQ-TEST-001#criterion.acceptance", "id": "default"}],
                            "audit": None,
                            },
                        {
                            "native_test": {"provider": "rust", "name": "supporting_b"},
                            "identity": 'rust:tests/audit.rs::test::{"provider":"rust","name":"supporting_b","harness":"Cargo.toml::audit"}',
                            "status": "unclaimed",
                            "proofs": [],
                            "audit": {
                                "group": "supporting-evidence",
                                "role": "supports-proof",
                                "proof": "REQ-TEST-001#criterion.acceptance/proof.default",
                            },
                        },
                    ],
                    "obligations": [{
                        "assessment": {
                            "proofs": [{
                                "proof": {
                                    "criterion": "REQ-TEST-001#criterion.acceptance",
                                    "id": "default",
                                },
                                "owners": [{
                                    "identity": 'rust:tests/audit.rs::test::{"provider":"rust","name":"primary_a","harness":"Cargo.toml::audit"}',
                                    "proof": {
                                        "criterion": "REQ-TEST-001#criterion.acceptance",
                                        "id": "default",
                                    },
                                }],
                            }],
                        },
                    }],
                },
                }],
            },
            "diagnostics": [],
        }
        tests = graph["data"]["profiles"][0]["proofs"]["native_tests"]
        if audit_failure == "wrong-primary-identity":
            tests[0]["identity"] = "different-primary-identity"
        elif audit_failure == "wrong-supporting-identity":
            tests[1]["identity"] = "different-supporting-identity"
        elif audit_failure == "missing-acceptance-owner":
            tests[0]["proofs"] = [{
                "criterion": "REQ-TEST-001#criterion.regression",
                "id": "default",
            }]
            graph["data"]["profiles"][0]["proofs"]["obligations"][0]["assessment"]["proofs"][0]["owners"] = []
        print(json.dumps(graph))
        raise SystemExit(0)
    projection = {
        "native_tests": [
            {
                "identity": 'rust:tests/proof.rs::test::{"provider":"rust","name":"suite::test::title","harness":"test-suite"}[native-declaration:1]',
                "native_test": {"provider": "rust", "name": "suite::test::title", "harness": "test-suite"},
                "status": "owned",
                "proofs": [{"criterion": "REQ-TEST-001#criterion.default", "id": "default"}],
                "sources": [{
                    "path": "tests/proof.rs",
                    "span": {"byte_start": 0, "byte_end": 24, "line_start": 1, "line_end": 2},
                }],
            },
            {
                "identity": 'rust:tests/unclaimed.rs::test::{"provider":"rust","name":"unclaimed"}',
                "native_test": {"provider": "rust", "name": "unclaimed"},
                "status": "unclaimed",
                "proofs": [],
                "sources": [{
                    "path": "tests/unclaimed.rs",
                    "span": {"byte_start": 0, "byte_end": 12, "line_start": 1, "line_end": 1},
                }],
            },
            {
                "identity": "rust:src/lib.rs::lib::tests[cfg(test)]",
                "status": "unknown",
                "proofs": [],
                "sources": [{
                    "path": "src/lib.rs",
                    "span": {"byte_start": 0, "byte_end": 12, "line_start": 1, "line_end": 1},
                }],
            },
        ]
    }
    failure = os.environ.get("MITASE_SMOKE_TEST_FAILURE")
    if failure == "missing":
        projection.clear()
    elif failure == "ownership":
        projection["native_tests"][0]["proofs"] = []
    elif failure == "identity":
        projection["native_tests"][0]["identity"] = "rust:tests/proof.rs::test::not-json"
    elif failure == "identity-mismatch":
        projection["native_tests"][0]["identity"] = 'rust:tests/proof.rs::test::{"provider":"rust","name":"different","harness":"test-suite"}'
    elif failure == "declaration-suffix":
        projection["native_tests"][0]["identity"] = 'rust:tests/proof.rs::test::{"provider":"rust","name":"suite::test::title","harness":"test-suite"}[native-declaration:0]'
    elif failure == "status":
        projection["native_tests"][0]["status"] = "complete"
    elif failure == "provenance":
        del projection["native_tests"][0]["sources"][0]["span"]
    elif failure == "proof-reference":
        projection["native_tests"][0]["proofs"][0]["id"] = ""
    print(json.dumps({
        "schema_version": "mitase/cli/v2", "operation": "report graph",
        "status": "complete", "diagnostics": [],
        "data": {
            "contract_version": "mitase/graph-report/v3",
            "items": [{"id": "REQ-TEST-001"}],
            "profiles": [
                {
                    "profile": "default",
                    "proofs": {
                        **projection,
                        "obligations": [
                            {
                                "assessment": {
                                    "criterion": "REQ-TEST-001#criterion.default",
                                    "proofs": [],
                                }
                            }
                        ]
                    },
                }
            ],
        },
    }))
    raise SystemExit(0)
if sys.argv[1] == "normalize":
    print(json.dumps({
        "schema_version": "mitase/cli/v2",
        "operation": "normalize",
        "status": "complete",
        "diagnostics": [],
        "data": {
            "contract_version": "mitase/normalization-result/v2",
            "provenance": {"source_schema": "mitase/authoring/v3"},
            "semantic": [{"kind": "requirements"}],
        },
    }))
    raise SystemExit(0)
raise SystemExit(2)
""",
                encoding="utf-8",
            )
            binary.chmod(0o755)

            result = subprocess.run(
                [
                    str(SCRIPT),
                    "x86_64-unknown-linux-gnu",
                    str(binary),
                    str(output),
                    "v0.3.6",
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(result.returncode, 0, result.stderr)

            archive = output / "mitase-v0.3.6-x86_64-unknown-linux-gnu.tar.gz"
            smoke_command = [
                str(ROOT / "scripts/ci/verify-packaged-release.sh"),
                "v0.3.6",
                "x86_64-unknown-linux-gnu",
                str(archive),
                str(ROOT / "fixtures/acceptance/ugoite-current-ops-v3"),
            ]
            smoke = subprocess.run(smoke_command, capture_output=True, text=True)
            self.assertEqual(smoke.returncode, 0, smoke.stderr)
            for failure, diagnostic in [
                ("missing", "native-test audit is missing"),
                ("ownership", "ownership contradicts its Proof references"),
                ("identity", "native-test identity does not match its exact identity"),
                ("identity-mismatch", "native-test identity does not match its exact identity"),
                ("declaration-suffix", "native-test identity does not match its exact identity"),
                ("status", "native-test audit row is invalid"),
                ("provenance", "source provenance is invalid"),
                ("proof-reference", "native-test Proof reference is invalid"),
            ]:
                with self.subTest(failure=failure):
                    smoke = subprocess.run(
                        smoke_command,
                        env={**os.environ, "MITASE_SMOKE_TEST_FAILURE": failure},
                        capture_output=True,
                        text=True,
                    )
                    self.assertNotEqual(smoke.returncode, 0)
                    self.assertIn(diagnostic, smoke.stderr)
            for failure, diagnostic in [
                ("wrong-primary-identity", "native test A does not have the expected exact identity"),
                ("wrong-supporting-identity", "native test B does not have the expected exact identity"),
                ("missing-acceptance-owner", "acceptance Proof must have native test A as its only exact owner"),
                ("wrong-c-identity", "unregistered native-test C finding has the wrong exact identity"),
                ("wrong-c-subject-kind", "unregistered native-test C finding has the wrong exact identity"),
                ("wrong-c-path", "unregistered native-test C finding has the wrong exact source path"),
            ]:
                with self.subTest(audit_failure=failure):
                    smoke = subprocess.run(
                        smoke_command,
                        env={**os.environ, "MITASE_AUDIT_SMOKE_FAILURE": failure},
                        capture_output=True,
                        text=True,
                    )
                    self.assertNotEqual(smoke.returncode, 0)
                    self.assertIn(diagnostic, smoke.stderr)


if __name__ == "__main__":
    unittest.main()
