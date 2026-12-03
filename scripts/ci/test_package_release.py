from __future__ import annotations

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
import sys

if sys.argv[1:] == ["--version"]:
    print("mitase 0.3.4")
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
    raise SystemExit(0)
if sys.argv[1:3] == ["report", "graph"]:
    print(json.dumps({
        "schema_version": "mitase/cli/v2", "operation": "report graph",
        "status": "complete", "diagnostics": [],
        "data": {
            "contract_version": "mitase/graph-report/v2",
            "items": [{"id": "REQ-TEST-001"}],
            "profiles": [
                {
                    "profile": "default",
                    "proofs": {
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
                    "v0.3.4",
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(result.returncode, 0, result.stderr)

            archive = output / "mitase-v0.3.4-x86_64-unknown-linux-gnu.tar.gz"
            smoke = subprocess.run(
                [
                    str(ROOT / "scripts/ci/verify-packaged-release.sh"),
                    "v0.3.4",
                    "x86_64-unknown-linux-gnu",
                    str(archive),
                    str(ROOT / "fixtures/acceptance/ugoite-current-ops-v3"),
                ],
                capture_output=True,
                text=True,
            )
            self.assertEqual(smoke.returncode, 0, smoke.stderr)


if __name__ == "__main__":
    unittest.main()
