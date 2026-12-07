use assert_cmd::Command;
use mitase_authoring::AuthoringDocument;
use mitase_inventory::{
    ExternalTestCollection, ExternalTestInventory, ExternalTestRecord, InventoryCompleteness,
    InventorySelection, InventorySnapshot, InventoryTestApplicability, InventoryTestLocation,
    inventory_file_digest, inventory_snapshot_fingerprint,
};
use mitase_spec_model::{BoundTargetRef, RepoPath};
use mitase_workspace::SpecWorkspace;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command as ProcessCommand,
};
use tempfile::tempdir;

#[test]
fn current_workspace_check_uses_the_cli_v2_envelope() {
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", "."])
        .assert()
        .success();
    let check = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(0));
    assert!(check.stderr.is_empty());
    let check_result: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(check_result["schema_version"], "mitase/cli/v2");
    assert_eq!(check_result["operation"], "check");
    assert_eq!(check_result["status"], "complete");
    assert!(check_result["diagnostics"].is_array());
}

#[test]
fn dynamic_deno_test_selection_requires_inventory_through_the_cli() {
    let workspace = tempdir().expect("workspace");
    fs::create_dir_all(workspace.path().join("spec")).unwrap();
    fs::write(
        workspace.path().join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\n",
            "workspace: { spec_roots: [spec], excludes: [] }\n",
            "validation: { preset: strict }\n",
        ),
    )
    .unwrap();
    fs::write(
        workspace.path().join("spec/specification.yaml"),
        "philosophies:\n  PHIL-DENO-001:\n    statement: Test inventory covers statically configured runner tasks.\n",
    )
    .unwrap();
    fs::write(
        workspace.path().join("deno.json"),
        r#"{"tasks":{"test":"deno test -A $TEST_FILES"}}"#,
    )
    .unwrap();
    initialize_fixture_git(workspace.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .current_dir(workspace.path())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "Strict accepted a Deno test task whose selected files are dynamic: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let profiles = report["data"]["profiles"]
        .as_array()
        .unwrap_or_else(|| panic!("CLI report omitted profile assessment: {report:#}"));
    let profile = profiles
        .iter()
        .find(|profile| profile["profile"] == "default")
        .expect("default profile is evaluated");
    let deno_scope = profile["scopes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|scope| scope["provider"] == "deno")
        .expect("dynamic Deno task derives a required scope");
    assert_eq!(deno_scope["scope"], "deno.json");
    assert_eq!(deno_scope["root"], serde_json::Value::Null);
    assert_eq!(deno_scope["status"], "missing");
    assert!(
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|diagnostic| {
                diagnostic["code"] == "MITASE-INVENTORY-002"
                    && diagnostic["severity"] == "error"
                    && diagnostic["primary"]["path"] == "deno.json"
            })
    );
}

#[test]
fn check_json_includes_validation_from_non_active_profiles() {
    let workspace = tempdir().expect("workspace");
    fs::create_dir_all(workspace.path().join("docs/mitase")).unwrap();
    fs::create_dir_all(workspace.path().join("src")).unwrap();
    fs::write(
        workspace.path().join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\n",
            "workspace: { spec_roots: [docs/mitase], excludes: [] }\n",
            "inventory:\n",
            "  active_profile: default\n",
            "  profiles:\n",
            "    - id: default\n",
            "      providers: { declared: { roots: [] } }\n",
            "    - id: alternate\n",
            "      providers: { rust: { roots: [src/alternate.rs] } }\n",
            "validation: { preset: strict }\n",
        ),
    )
    .unwrap();
    fs::write(
        workspace.path().join("src/alternate.rs"),
        "pub fn alternate_behavior() {}\n",
    )
    .unwrap();
    fs::write(
        workspace.path().join("docs/mitase/profile.yaml"),
        concat!(
            "requirements:\n",
            "  REQ-PROFILE-001:\n",
            "    statement: Alternate deployments preserve this behavior.\n",
            "    when: [alternate]\n",
            "    implements: src/alternate.rs#symbol=alternate_behavior\n",
        ),
    )
    .unwrap();
    initialize_fixture_git(workspace.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .current_dir(workspace.path())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "complete");
    assert!(
        report["data"]["profiles"]
            .as_array()
            .is_some_and(|profiles| {
                profiles
                    .iter()
                    .any(|profile| profile["profile"] == "alternate")
            })
    );
    assert!(
        report["diagnostics"].as_array().is_some_and(|diagnostics| {
            diagnostics.iter().any(|diagnostic| {
                diagnostic["code"] == "MITASE-PROOF-002"
                    && diagnostic["reason"]
                        .as_str()
                        .unwrap_or("")
                        .contains("alternate")
                    && diagnostic["evidence"].as_array().is_some_and(|evidence| {
                        evidence.iter().any(|entry| {
                            entry["kind"] == "inventory-profile" && entry["value"] == "alternate"
                        })
                    })
            })
        }),
        "profile diagnostic missing from report: {report:#}"
    );
}

#[test]
fn graph_report_contains_the_canonical_proof_assessment() {
    let graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph", "."])
        .output()
        .unwrap();
    assert!(
        graph.status.success(),
        "{}",
        String::from_utf8_lossy(&graph.stderr)
    );
    let graph: serde_json::Value = serde_json::from_slice(&graph.stdout).unwrap();
    assert_eq!(graph["schema_version"], "mitase/cli/v2");
    assert_eq!(graph["operation"], "report graph");
    assert_eq!(graph["status"], "complete");
    assert_eq!(graph["data"]["contract_version"], "mitase/graph-report/v3");
    assert_eq!(graph["data"]["active_profile"], "default");
    assert_eq!(graph["data"]["profiles"].as_array().unwrap().len(), 1);
    let profile = &graph["data"]["profiles"][0];
    assert_eq!(profile["profile"], "default");
    assert_eq!(profile["inventory"]["completeness"], "complete");
    assert!(
        profile["inventory"]["scopes"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(graph["data"]["snapshot_id"].is_string());
    assert!(profile["artifacts"].is_array());
    assert!(
        graph["data"]["items"]
            .as_array()
            .is_some_and(|items| !items.is_empty())
    );
    assert!(
        graph["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == "REQ-SPEC-MODEL-001")
    );

    let obligations = profile["proofs"]["obligations"].as_array().unwrap();
    assert!(!obligations.is_empty());
    assert!(obligations.iter().all(|entry| entry["source"].is_string()));
    assert!(
        obligations
            .iter()
            .all(|entry| entry["assessment"]["proofs"].is_array())
    );
    let proof = obligations
        .iter()
        .find(|entry| entry["assessment"]["criterion"] == "REQ-SPEC-MODEL-001#criterion.spec-model")
        .and_then(|entry| entry["assessment"]["proofs"].as_array())
        .and_then(|proofs| proofs.first())
        .expect("canonical proof boundary is in the graph projection");
    assert_eq!(proof["boundary"]["kind"], "criterion");
    assert_eq!(
        proof["boundary"]["criterion"],
        "REQ-SPEC-MODEL-001#criterion.spec-model"
    );
}

#[test]
fn cli_loads_an_exact_external_runner_inventory_from_outside_the_checkout() {
    let repository = tempdir().unwrap();
    let evidence = tempdir().unwrap();
    fs::create_dir_all(repository.path().join("spec")).unwrap();
    fs::create_dir_all(repository.path().join("src")).unwrap();
    fs::write(
        repository.path().join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\n",
            "workspace: { spec_roots: [spec], excludes: [] }\n",
            "inventory:\n  active_profile: default\n  profiles:\n",
            "    - id: default\n      providers:\n",
            "        typescript: { roots: [src] }\n",
            "validation: { preset: strict }\n",
        ),
    )
    .unwrap();
    fs::write(
        repository.path().join("spec/requirements.yaml"),
        concat!(
            "requirements:\n",
            "  REQ-EXTERNAL-001:\n",
            "    statement: A Vitest owner is resolved from exact collected identity.\n",
            "    implements: src/save.ts#symbol=saveOnce\n",
            "    verifies: src/save.test.ts#test=returns once\n",
        ),
    )
    .unwrap();
    let implementation = "export function saveOnce() { return true; }\n";
    let test_source = concat!(
        "import { it } from 'vitest';\n",
        "it('returns once', () => {});\n",
        "it('unused registered test', () => {});\n",
    );
    let vitest_config = "export default { test: { globals: true } };\n";
    let partial_source = "test('partial collection entry', () => {});\n";
    let partial_config = "export default { testMatch: ['partial.test.ts'] };\n";
    fs::write(repository.path().join("src/save.ts"), implementation).unwrap();
    fs::write(repository.path().join("src/save.test.ts"), test_source).unwrap();
    fs::write(
        repository.path().join("src/vitest.config.ts"),
        vitest_config,
    )
    .unwrap();
    fs::write(
        repository.path().join("src/partial.test.ts"),
        partial_source,
    )
    .unwrap();
    fs::write(
        repository.path().join("src/playwright.config.ts"),
        partial_config,
    )
    .unwrap();
    initialize_fixture_git(repository.path());
    let revision = String::from_utf8(
        ProcessCommand::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(repository.path())
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_owned();

    let source_file = inventory_file_digest(
        RepoPath::new("src/save.test.ts").unwrap(),
        test_source.as_bytes(),
    );
    let config_file = inventory_file_digest(
        RepoPath::new("src/vitest.config.ts").unwrap(),
        vitest_config.as_bytes(),
    );
    let partial_test_file = inventory_file_digest(
        RepoPath::new("src/partial.test.ts").unwrap(),
        partial_source.as_bytes(),
    );
    let partial_config_file = inventory_file_digest(
        RepoPath::new("src/playwright.config.ts").unwrap(),
        partial_config.as_bytes(),
    );
    let fingerprint = inventory_snapshot_fingerprint(&[
        source_file.clone(),
        config_file.clone(),
        partial_test_file.clone(),
        partial_config_file.clone(),
    ])
    .unwrap();
    let external = ExternalTestInventory {
        schema: mitase_inventory::INVENTORY_SNAPSHOT_SCHEMA.into(),
        snapshots: vec![InventorySnapshot {
            revision,
            profile: "default".into(),
            fingerprint,
            collections: vec![
                ExternalTestCollection {
                    provider: "vitest".into(),
                    provider_version: "5.1.1".into(),
                    scope: config_file.path.clone(),
                    root: Some(RepoPath::new("src").unwrap()),
                    selection: InventorySelection::Full,
                    completeness: InventoryCompleteness::Complete,
                    source_files: vec![source_file],
                    inputs: vec![config_file],
                    tests: vec![
                        ExternalTestRecord {
                            path: RepoPath::new("src/save.test.ts").unwrap(),
                            name: "returns once".into(),
                            suite: Vec::new(),
                            project: None,
                            harness: None,
                            location: InventoryTestLocation {
                                start_line: 2,
                                end_line: 2,
                            },
                            applicability: InventoryTestApplicability::Active,
                        },
                        ExternalTestRecord {
                            path: RepoPath::new("src/save.test.ts").unwrap(),
                            name: "unused registered test".into(),
                            suite: Vec::new(),
                            project: None,
                            harness: None,
                            location: InventoryTestLocation {
                                start_line: 3,
                                end_line: 3,
                            },
                            applicability: InventoryTestApplicability::Active,
                        },
                    ],
                },
                ExternalTestCollection {
                    provider: "playwright".into(),
                    provider_version: "1.56.0".into(),
                    scope: partial_config_file.path.clone(),
                    root: Some(RepoPath::new("src").unwrap()),
                    selection: InventorySelection::Full,
                    completeness: InventoryCompleteness::Partial,
                    source_files: vec![partial_test_file],
                    inputs: vec![partial_config_file],
                    tests: vec![ExternalTestRecord {
                        path: RepoPath::new("src/partial.test.ts").unwrap(),
                        name: "partial collection entry".into(),
                        suite: Vec::new(),
                        project: None,
                        harness: None,
                        location: InventoryTestLocation {
                            start_line: 1,
                            end_line: 1,
                        },
                        applicability: InventoryTestApplicability::Active,
                    }],
                },
            ],
            checkers: Vec::new(),
        }],
    };
    let evidence_path = evidence.path().join("test-inventory.json");
    fs::write(&evidence_path, serde_json::to_vec(&external).unwrap()).unwrap();

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .arg("--format")
        .arg("json")
        .env("MITASE_TEST_INVENTORY", &evidence_path)
        .output()
        .unwrap();

    assert_eq!(
        output.status.code(),
        Some(1),
        "strict validation must fail when a configured test scope is partial; stdout: {} stderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let incomplete = result["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "MITASE-INVENTORY-002")
        .collect::<Vec<_>>();
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["severity"], "error");
    assert_eq!(incomplete[0]["evidence"][3]["value"], "partial");
    let unclaimed = result["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "MITASE-TEST-001")
        .collect::<Vec<_>>();
    assert_eq!(unclaimed.len(), 1);
    assert_eq!(unclaimed[0]["severity"], "warning");
    assert_eq!(unclaimed[0]["primary"]["path"], "src/save.test.ts");

    let config_path = repository.path().join("mitase.yaml");
    let standard_config = fs::read_to_string(&config_path)
        .unwrap()
        .replace("preset: strict", "preset: standard");
    fs::write(&config_path, standard_config).unwrap();
    let standard = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .arg("--format")
        .arg("json")
        .env("MITASE_TEST_INVENTORY", &evidence_path)
        .output()
        .unwrap();
    assert_eq!(standard.status.code(), Some(0));
    let standard: serde_json::Value = serde_json::from_slice(&standard.stdout).unwrap();
    let standard_inventory = standard["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"] == "MITASE-INVENTORY-002")
        .unwrap();
    assert_eq!(standard_inventory["severity"], "warning");

    let graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph"])
        .arg(repository.path())
        .env("MITASE_TEST_INVENTORY", &evidence_path)
        .output()
        .unwrap();
    assert!(
        graph.status.success(),
        "{}",
        String::from_utf8_lossy(&graph.stderr)
    );
    let graph: serde_json::Value = serde_json::from_slice(&graph.stdout).unwrap();
    assert_eq!(graph["status"], "partial");
    let profile = graph["data"]["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|profile| profile["profile"] == "default")
        .unwrap();
    assert_eq!(
        profile["inventory"]["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|scope| scope["provider"] == "playwright")
            .unwrap()["status"],
        "partial"
    );
    let native_tests = profile["proofs"]["native_tests"].as_array().unwrap();
    let status_for = |provider: &str, name: &str| {
        native_tests
            .iter()
            .find(|test| {
                test["native_test"]["provider"] == provider && test["native_test"]["name"] == name
            })
            .map(|test| test["status"].as_str().unwrap())
            .expect("inventory identity appears in proof projection")
    };
    assert_eq!(status_for("vitest", "returns once"), "owned");
    assert_eq!(status_for("vitest", "unused registered test"), "unclaimed");
    assert_eq!(
        status_for("playwright", "partial collection entry"),
        "unknown"
    );
    assert!(
        native_tests
            .iter()
            .filter(|test| test["native_test"]["provider"] == "vitest")
            .all(|test| test["sources"][0]["path"] == "src/save.test.ts")
    );
    assert!(
        profile["artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|artifact| {
                artifact["native_test"]["provider"] == "vitest"
                    && artifact["native_test"]["name"] == "returns once"
            })
    );
}

#[test]
fn ugoite_multirunner_fixture_uses_exact_inventory_without_per_test_requirements() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-multirunner-v3");
    let repository = tempdir().unwrap();
    let evidence = tempdir().unwrap();
    copy_fixture_tree(&fixture, repository.path());
    initialize_fixture_git(repository.path());
    let inventory_path = evidence.path().join("test-inventory.json");
    let generator = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts/acceptance/generate-ugoite-multirunner-inventory.py");
    let generated = ProcessCommand::new("python3")
        .arg(&generator)
        .arg("--workspace")
        .arg(repository.path())
        .arg("--output")
        .arg(&inventory_path)
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}{}",
        String::from_utf8_lossy(&generated.stdout),
        String::from_utf8_lossy(&generated.stderr)
    );

    let check = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .args(["--format", "json"])
        .env("MITASE_TEST_INVENTORY", &inventory_path)
        .output()
        .unwrap();
    assert!(
        check.status.success(),
        "complete native collections should pass strict through the normal CLI: {}",
        String::from_utf8_lossy(&check.stdout)
    );
    let check: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    let incomplete_scopes = check["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "MITASE-INVENTORY-002")
        .collect::<Vec<_>>();
    assert!(incomplete_scopes.is_empty(), "{check:#}");
    let unclaimed = check["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "MITASE-TEST-001")
        .collect::<Vec<_>>();
    assert_eq!(
        unclaimed.len(),
        9,
        "shared unclaimed identities are deduplicated across profiles"
    );
    for (profile, expected_count) in [("browser", 9), ("default", 8)] {
        assert_eq!(
            unclaimed
                .iter()
                .filter(|diagnostic| {
                    diagnostic["evidence"].as_array().is_some_and(|evidence| {
                        evidence.iter().any(|entry| {
                            entry["kind"] == "inventory-profile" && entry["value"] == profile
                        })
                    })
                })
                .count(),
            expected_count,
            "unclaimed native-test findings identify the profile they describe"
        );
    }
    let profiles = check["data"]["profiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 2, "every configured profile is evaluated");
    assert_eq!(profiles[0]["profile"], "browser");
    assert_eq!(profiles[1]["profile"], "default");
    assert_eq!(profiles[0]["completeness"], "complete");
    assert_eq!(profiles[0]["scopes"].as_array().unwrap().len(), 4);
    assert!(
        profiles[0]["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|scope| scope["status"] == "complete")
    );
    assert_eq!(profiles[1]["completeness"], "complete");
    assert_eq!(profiles[1]["scopes"].as_array().unwrap().len(), 3);
    assert!(
        profiles[1]["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|scope| scope["status"] == "complete")
    );
    assert!(
        profiles[1]["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|scope| {
                scope["provider"] == "deno"
                    && scope["scope"] == "deno.json"
                    && scope["root"] == "tools"
            })
    );

    let graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph"])
        .arg(repository.path())
        .env("MITASE_TEST_INVENTORY", &inventory_path)
        .output()
        .unwrap();
    assert!(
        graph.status.success(),
        "{}",
        String::from_utf8_lossy(&graph.stderr)
    );
    let graph: serde_json::Value = serde_json::from_slice(&graph.stdout).unwrap();
    assert_eq!(graph["status"], "complete");
    assert_eq!(graph["data"]["contract_version"], "mitase/graph-report/v3");
    assert_eq!(graph["data"]["active_profile"], "default");
    let profiles = graph["data"]["profiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 2, "graph includes every configured profile");
    assert_eq!(profiles[0]["profile"], "browser");
    assert_eq!(profiles[1]["profile"], "default");
    assert_eq!(profiles[0]["inventory"]["completeness"], "complete");
    assert_eq!(profiles[1]["inventory"]["completeness"], "complete");
    assert!(
        profiles[1]["inventory"]["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|scope| scope["status"] == "complete")
    );
    assert!(
        profiles[1]["inventory"]["scopes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|scope| scope["provider"] == "deno" && scope["status"] == "complete")
    );
    let default_profile = profiles
        .iter()
        .find(|profile| profile["profile"] == "default")
        .unwrap();
    let checkers = default_profile["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|artifact| artifact["kind"] == "checker")
        .collect::<Vec<_>>();
    assert_eq!(checkers.len(), 3, "all Mise tasks resolve independently");
    assert!(
        checkers
            .iter()
            .all(|checker| checker["path"] == "mise.toml")
    );
    let checker_identities = checkers
        .iter()
        .map(|checker| checker["identity"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        checker_identities.len(),
        3,
        "task identity is the merge key"
    );
    let checker_evidence = default_profile["checker_evidence"].as_array().unwrap();
    assert_eq!(checker_evidence.len(), 3);
    assert_eq!(
        checker_evidence
            .iter()
            .map(|checker| checker["identity"].as_str().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        3
    );
    assert!(checker_evidence.iter().all(|checker| {
        checker["entrypoint_relation"] == "manifest-direct-script"
            && checker["task_registration"] == "mise-manifest"
            && checker["manifest"] == "mise.toml"
            && checker["entrypoint"]["path"].is_string()
            && checker["task"].is_string()
    }));
    let native_tests = default_profile["proofs"]["native_tests"]
        .as_array()
        .unwrap();
    assert_eq!(
        native_tests.len(),
        13,
        "an exact Rust native identity replaces its source-level alias row"
    );
    assert!(
        native_tests
            .iter()
            .all(|test| test["native_test"].is_object() && test["applicability"].is_string())
    );
    let status_for = |provider: &str, name: &str| {
        native_tests
            .iter()
            .find(|test| {
                test["native_test"]["provider"] == provider && test["native_test"]["name"] == name
            })
            .map(|test| test["status"].as_str().unwrap())
            .expect("exact fixture identity appears in native-test projection")
    };
    assert_eq!(status_for("rust", "save_is_idempotent"), "owned");
    assert_eq!(status_for("deno", "stable-state"), "owned");
    assert_eq!(status_for("vitest", "save-persists-once"), "owned");
    assert_eq!(
        native_tests
            .iter()
            .find(|test| test["native_test"]["provider"] == "vitest"
                && test["native_test"]["name"] == "save-persists-once")
            .unwrap()["applicability"],
        "active"
    );
    assert_eq!(
        status_for("vitest", "legacy-helper-remains-unclaimed"),
        "unclaimed"
    );
    assert_eq!(
        status_for("vitest", "disabled-notification-case"),
        "inactive"
    );
    assert_eq!(
        status_for(
            "vitest",
            "documentation single source of truth > GitHub Markdown links become Starlight routes at build time"
        ),
        "owned"
    );
    for test in native_tests.iter().filter(|test| {
        test["native_test"]["provider"] == "vitest"
            || test["native_test"]["provider"] == "playwright"
    }) {
        let source = &test["sources"][0];
        let source_path = repository.path().join(source["path"].as_str().unwrap());
        let line = source["span"]["line_start"].as_u64().unwrap() as usize;
        let name = test["native_test"]["name"].as_str().unwrap();
        let source_title = name.rsplit(" > ").next().unwrap_or(name);
        let source_line = fs::read_to_string(source_path)
            .unwrap()
            .lines()
            .nth(line - 1)
            .unwrap_or_default()
            .to_owned();
        assert!(
            source_line.contains(source_title),
            "native test {name:?} must point at its leaf source declaration"
        );
    }
    assert!(native_tests.iter().all(|test| {
        test["native_test"]["provider"] != "mise"
            && test["sources"]
                .as_array()
                .is_some_and(|sources| !sources.is_empty())
    }));
    let wasm_obligation = default_profile["proofs"]["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| {
            entry["assessment"]["criterion"] == "REQ-MULTIRUNNER-WASM-001#criterion.default"
        })
        .expect("external checker Proof is in canonical assessment");
    assert!(
        wasm_obligation["assessment"]["proofs"][0]["owners"][0]["identity"]
            .as_str()
            .unwrap()
            .starts_with("declared:mise.toml::check::")
    );

    let config_path = repository.path().join("mitase.yaml");
    let original_config = fs::read_to_string(&config_path).unwrap();
    let browser_config =
        original_config.replace("active_profile: default", "active_profile: browser");
    fs::write(&config_path, browser_config).unwrap();
    let browser_active_graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph"])
        .arg(repository.path())
        .env("MITASE_TEST_INVENTORY", &inventory_path)
        .output()
        .unwrap();
    assert!(
        browser_active_graph.status.success(),
        "{}",
        String::from_utf8_lossy(&browser_active_graph.stderr)
    );
    let browser_active_graph: serde_json::Value =
        serde_json::from_slice(&browser_active_graph.stdout).unwrap();
    assert_eq!(browser_active_graph["status"], "complete");
    assert_eq!(browser_active_graph["data"]["active_profile"], "browser");
    assert_eq!(
        browser_active_graph["data"]["profiles"], graph["data"]["profiles"],
        "profile evaluation is independent of which profile the local view selects"
    );
    let browser_active_check = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .args(["--format", "json"])
        .env("MITASE_TEST_INVENTORY", &inventory_path)
        .output()
        .unwrap();
    assert!(browser_active_check.status.success());
    let browser_active_check: serde_json::Value =
        serde_json::from_slice(&browser_active_check.stdout).unwrap();
    assert_eq!(
        browser_active_check["diagnostics"], check["diagnostics"],
        "active profile selection does not change whole-workspace validation conclusions"
    );
    assert_eq!(
        browser_active_check["data"]["profiles"], check["data"]["profiles"],
        "active profile selection does not narrow the validated inventory set"
    );
    fs::write(&config_path, original_config).unwrap();

    let inventory: serde_json::Value =
        serde_json::from_slice(&fs::read(inventory_path).unwrap()).unwrap();
    let snapshots = inventory["snapshots"].as_array().unwrap();
    assert_eq!(snapshots.len(), 2);
    assert_eq!(snapshots[0]["profile"], "default");
    assert_eq!(snapshots[1]["profile"], "browser");
    for snapshot in snapshots {
        assert_eq!(
            snapshot["checkers"][0]["checkers"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
    }
    let checker_records = &snapshots[0]["checkers"][0]["checkers"];
    let checker_names = checker_records
        .as_array()
        .unwrap()
        .iter()
        .map(|checker| checker["name"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        checker_names,
        BTreeSet::from([
            "check:wasm:parity",
            "check:cli:surface",
            "check:compatibility:surface",
        ])
    );
    let checker = &checker_records[0];
    assert_eq!(checker["entrypoint"]["path"], "tools/parity_check.ts");
    assert_eq!(
        checker["entrypoint"]["selector"]["name"],
        "check_wasm_parity"
    );

    let mut unresolved_inventory = inventory.clone();
    for snapshot in unresolved_inventory["snapshots"].as_array_mut().unwrap() {
        let collections = snapshot["collections"].as_array_mut().unwrap();
        for collection in collections {
            if collection["provider"] != "vitest" {
                continue;
            }
            for test in collection["tests"].as_array_mut().unwrap() {
                if test["name"] == "legacy-helper-remains-unclaimed" {
                    test["applicability"] = serde_json::json!("unknown");
                }
            }
        }
    }
    let unresolved_inventory_path = evidence.path().join("unknown-applicability.json");
    fs::write(
        &unresolved_inventory_path,
        serde_json::to_vec_pretty(&unresolved_inventory).unwrap(),
    )
    .unwrap();
    let unresolved = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .args(["--format", "json"])
        .env("MITASE_TEST_INVENTORY", &unresolved_inventory_path)
        .output()
        .unwrap();
    assert_eq!(unresolved.status.code(), Some(1));
    let unresolved: serde_json::Value = serde_json::from_slice(&unresolved.stdout).unwrap();
    assert_eq!(unresolved["status"], "partial");
    let applicability_failures = unresolved["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "MITASE-TEST-002")
        .collect::<Vec<_>>();
    assert_eq!(
        applicability_failures.len(),
        1,
        "shared identities are diagnosed once"
    );
    assert!(applicability_failures.iter().all(|diagnostic| {
        diagnostic["severity"] == "error"
            && diagnostic["reason"]
                .as_str()
                .unwrap()
                .contains("legacy-helper-remains-unclaimed")
    }));
    assert_eq!(
        applicability_failures[0]["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|evidence| evidence["kind"] == "inventory-profile")
            .map(|evidence| evidence["value"].as_str().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["browser", "default"])
    );
    let unresolved_graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph"])
        .arg(repository.path())
        .env("MITASE_TEST_INVENTORY", &unresolved_inventory_path)
        .output()
        .unwrap();
    assert!(unresolved_graph.status.success());
    let unresolved_graph: serde_json::Value =
        serde_json::from_slice(&unresolved_graph.stdout).unwrap();
    assert_eq!(unresolved_graph["status"], "partial");
    for profile in unresolved_graph["data"]["profiles"].as_array().unwrap() {
        assert_eq!(profile["inventory"]["completeness"], "partial");
        let unresolved_test = profile["proofs"]["native_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|test| test["native_test"]["name"] == "legacy-helper-remains-unclaimed")
            .expect("unknown native test is present in the all-profile graph");
        assert_eq!(unresolved_test["applicability"], "unknown");
        assert_eq!(unresolved_test["status"], "unknown");
    }
    assert!(
        unresolved["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|diagnostic| {
                diagnostic["code"] != "MITASE-TEST-001"
                    || !diagnostic["reason"]
                        .as_str()
                        .is_some_and(|reason| reason.contains("legacy-helper-remains-unclaimed"))
            }),
        "unknown applicability is not mislabeled as a proven unclaimed test"
    );

    let mut linked_unknown_inventory = inventory.clone();
    for snapshot in linked_unknown_inventory["snapshots"]
        .as_array_mut()
        .unwrap()
    {
        for collection in snapshot["collections"].as_array_mut().unwrap() {
            if collection["provider"] != "vitest" {
                continue;
            }
            for test in collection["tests"].as_array_mut().unwrap() {
                if test["name"] == "save-persists-once" {
                    test["applicability"] = serde_json::json!("unknown");
                }
            }
        }
    }
    let linked_unknown_inventory_path = evidence.path().join("linked-unknown-applicability.json");
    fs::write(
        &linked_unknown_inventory_path,
        serde_json::to_vec_pretty(&linked_unknown_inventory).unwrap(),
    )
    .unwrap();
    let linked_unknown = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .args(["--format", "json"])
        .env("MITASE_TEST_INVENTORY", &linked_unknown_inventory_path)
        .output()
        .unwrap();
    assert_eq!(linked_unknown.status.code(), Some(1));
    let linked_unknown: serde_json::Value = serde_json::from_slice(&linked_unknown.stdout).unwrap();
    assert_eq!(linked_unknown["status"], "partial");
    let diagnostics = linked_unknown["diagnostics"].as_array().unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic["code"] == "MITASE-PROOF-005")
    );
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic["code"] != "MITASE-TEST-002"),
        "linked unknown applicability should use its existing Proof diagnostic: {linked_unknown:#}"
    );

    let mut partial_inventory = inventory.clone();
    for snapshot in partial_inventory["snapshots"].as_array_mut().unwrap() {
        for collection in snapshot["collections"].as_array_mut().unwrap() {
            if collection["provider"] == "vitest" {
                collection["completeness"] = serde_json::json!("partial");
            }
        }
    }
    let partial_inventory_path = evidence.path().join("partial-collection.json");
    fs::write(
        &partial_inventory_path,
        serde_json::to_vec_pretty(&partial_inventory).unwrap(),
    )
    .unwrap();
    let partial = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check"])
        .arg(repository.path())
        .args(["--format", "json"])
        .env("MITASE_TEST_INVENTORY", &partial_inventory_path)
        .output()
        .unwrap();
    assert_eq!(partial.status.code(), Some(1));
    let partial: serde_json::Value = serde_json::from_slice(&partial.stdout).unwrap();
    assert_eq!(partial["status"], "partial");
    assert!(
        partial["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|diagnostic| diagnostic["code"] == "MITASE-INVENTORY-002")
    );
    assert!(
        partial["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|diagnostic| diagnostic["code"] != "MITASE-TEST-002"),
        "a known-active native test in a partial collection uses the collection finding only"
    );

    let deno_config_path = repository.path().join("deno.json");
    let deno_config = fs::read_to_string(&deno_config_path).unwrap();
    let invalid_deno_config =
        deno_config.replace("deno task frontend:test", "deno task --cwd frontend:test");
    assert_ne!(invalid_deno_config, deno_config);
    fs::write(&deno_config_path, invalid_deno_config).unwrap();
    for args in [
        vec!["add", "deno.json"],
        vec!["commit", "-qm", "invalid Deno task fixture"],
    ] {
        assert!(
            ProcessCommand::new("git")
                .args(args)
                .current_dir(repository.path())
                .status()
                .unwrap()
                .success()
        );
    }
    let invalid = ProcessCommand::new("python3")
        .arg(&generator)
        .arg("--workspace")
        .arg(repository.path())
        .arg("--output")
        .arg(evidence.path().join("invalid-test-inventory.json"))
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(
        String::from_utf8_lossy(&invalid.stderr)
            .contains("root Deno test task must invoke the frontend and docsite workspace tasks"),
        "unexpected inventory collector rejection: {}",
        String::from_utf8_lossy(&invalid.stderr)
    );
}

#[test]
fn rust_module_inventory_matches_cargo_and_fails_closed_on_missing_modules() {
    let workspace = tempdir().unwrap();
    let root = workspace.path();
    for (path, contents) in [
        (
            "Cargo.toml",
            concat!(
                "[package]\nname = \"inventory-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[features]\ndefault = [\"default-tests\"]\ndefault-tests = [\"nested-tests\"]\n",
                "nested-tests = []\n",
            ),
        ),
        (
            "mitase.yaml",
            concat!(
                "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { mode: test, features: [] }\n",
            ),
        ),
        (
            "docs/mitase/specification.yaml",
            concat!(
                "philosophies:\n",
                "  PHIL-RUST-001:\n",
                "    statement: Native names follow declarations from the crate root.\n",
            ),
        ),
        (
            "src/lib.rs",
            concat!(
                "mod nested;\n",
                "#[cfg(feature = \"nested-tests\")] mod feature_nested;\n",
                "mod directory;\n",
                "mod inline { mod external; }\n",
                "#[path = \"shared.rs\"] mod alias;\n",
                "#[cfg(test)] #[cfg_attr(test, path = \"shared.rs\")] mod conditional;\n",
                "#[cfg(any())] mod intentionally_absent;\n",
                "#[test] fn root_test() {}\n",
            ),
        ),
        (
            "src/feature_nested.rs",
            "#[test] fn default_feature_test() {}\n",
        ),
        ("src/nested.rs", "pub mod inner;\n"),
        (
            "src/nested/inner.rs",
            "#[cfg(test)] mod tests { #[test] fn nested_test() {} }\n",
        ),
        ("src/directory/mod.rs", "mod child;\n"),
        ("src/directory/child.rs", "#[test] fn directory_test() {}\n"),
        ("src/inline/external.rs", "#[test] fn inline_test() {}\n"),
        ("src/shared.rs", "#[test] fn shared_test() {}\n"),
        (
            "tests/integration.rs",
            "#[path = \"../src/shared.rs\"] mod integration_alias;\n",
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    initialize_fixture_git(root);

    let mut cargo_identities = BTreeSet::new();
    for (selection, harness) in [
        (&["--lib"][..], "inventory_fixture"),
        (&["--test", "integration"][..], "integration"),
    ] {
        let cargo = ProcessCommand::new("cargo")
            .args(["test", "--offline", "--quiet"])
            .args(selection)
            .args(["--", "--list"])
            .current_dir(root)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
            .unwrap();
        assert!(
            cargo.status.success(),
            "{}",
            String::from_utf8_lossy(&cargo.stderr)
        );
        for line in String::from_utf8_lossy(&cargo.stdout).lines() {
            if let Some(name) = line.strip_suffix(": test") {
                cargo_identities.insert((format!("Cargo.toml::{harness}"), name.to_owned()));
            }
        }
    }
    assert_eq!(cargo_identities.len(), 8);

    let graph = || -> serde_json::Value {
        let output = Command::cargo_bin("mitase")
            .unwrap()
            .args(["report", "graph"])
            .arg(root)
            .output()
            .unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let report = graph();
    assert_eq!(report["status"], "complete", "{report:#}");
    let tests = report["data"]["profiles"][0]["proofs"]["native_tests"]
        .as_array()
        .unwrap();
    let mitase_identities = tests
        .iter()
        .filter(|row| row["native_test"].is_object())
        .map(|row| {
            let test = &row["native_test"];
            assert!(row["sources"][0]["path"].as_str().is_some());
            (
                test["harness"].as_str().unwrap().to_owned(),
                test["name"].as_str().unwrap().to_owned(),
            )
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(mitase_identities, cargo_identities);

    fs::write(
        root.join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
            "inventory:\n  profiles:\n    - id: default\n      providers:\n",
            "        rust: { mode: test, features: [], no_default_features: true }\n",
        ),
    )
    .unwrap();
    let cargo = ProcessCommand::new("cargo")
        .args([
            "test",
            "--offline",
            "--quiet",
            "--lib",
            "--no-default-features",
            "--",
            "--list",
        ])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .unwrap();
    assert!(
        cargo.status.success(),
        "{}",
        String::from_utf8_lossy(&cargo.stderr)
    );
    let cargo_without_default = String::from_utf8_lossy(&cargo.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .map(|name| ("Cargo.toml::inventory_fixture".to_owned(), name.to_owned()))
        .collect::<BTreeSet<_>>();
    let without_default = graph();
    let mitase_without_default = without_default["data"]["profiles"][0]["proofs"]["native_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["applicability"] == "active")
        .filter(|row| row["native_test"].is_object())
        .map(|row| {
            let test = &row["native_test"];
            (
                test["harness"].as_str().unwrap().to_owned(),
                test["name"].as_str().unwrap().to_owned(),
            )
        })
        .filter(|(harness, _)| harness.ends_with("::inventory_fixture"))
        .collect::<BTreeSet<_>>();
    assert_eq!(mitase_without_default, cargo_without_default);
    assert!(
        !mitase_without_default
            .iter()
            .any(|(_, name)| name == "feature_nested::default_feature_test")
    );
    assert!(
        without_default["data"]["profiles"][0]["proofs"]["native_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |row| row["native_test"]["name"] == "feature_nested::default_feature_test"
                    && row["applicability"] == "inactive"
            )
    );
    fs::write(
        root.join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
            "inventory:\n  profiles:\n    - id: default\n      providers:\n",
            "        rust: { mode: test, features: [] }\n",
        ),
    )
    .unwrap();

    // Both valid Rust paths cannot define the same external module.
    fs::create_dir(root.join("src/nested/inner")).unwrap();
    fs::write(root.join("src/nested/inner/mod.rs"), "").unwrap();
    let ambiguous = graph();
    assert_eq!(ambiguous["status"], "partial", "{ambiguous:#}");
    assert_eq!(
        ambiguous["data"]["profiles"][0]["inventory"]["completeness"],
        "unavailable"
    );
    assert!(
        ambiguous
            .to_string()
            .contains("ambiguous Rust module nested::inner")
    );

    fs::remove_file(root.join("src/nested/inner/mod.rs")).unwrap();
    fs::remove_file(root.join("src/nested/inner.rs")).unwrap();
    let missing = graph();
    assert_eq!(missing["status"], "partial", "{missing:#}");
    assert_eq!(
        missing["data"]["profiles"][0]["inventory"]["completeness"],
        "unavailable"
    );
    assert!(
        missing
            .to_string()
            .contains("missing Rust module nested::inner")
    );
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .current_dir(root)
        .assert()
        .failure();
}

#[test]
fn rust_workspace_inventory_resolves_qualified_and_dependency_features() {
    let workspace = tempdir().unwrap();
    let root = workspace.path();
    for (path, contents) in [
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/a\", \"crates/b\"]\nresolver = \"3\"\n",
        ),
        (
            "crates/a/Cargo.toml",
            concat!(
                "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[features]\nenabled = []\n",
            ),
        ),
        (
            "crates/b/Cargo.toml",
            concat!(
                "[package]\nname = \"b\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[dependencies]\na = { path = \"../a\", default-features = false }\n",
            ),
        ),
        (
            "crates/a/src/lib.rs",
            concat!(
                "#[cfg(feature = \"enabled\")] mod nested;\n",
                "#[cfg(not(feature = \"default\"))] mod no_default;\n",
            ),
        ),
        ("crates/a/src/nested.rs", "mod inner;\n"),
        (
            "crates/a/src/nested/inner.rs",
            "#[test] fn dependency_feature_test() {}\n",
        ),
        (
            "crates/a/src/no_default.rs",
            "#[test] fn default_absence_test() {}\n",
        ),
        ("crates/b/src/lib.rs", "pub fn b() {}\n"),
        (
            "mitase.yaml",
            concat!(
                "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { roots: [crates/a], mode: test, features: [a/enabled], no_default_features: true }\n",
            ),
        ),
        (
            "docs/mitase/specification.yaml",
            "philosophies:\n  PHIL-RUST-001:\n    statement: Cargo features define Rust module applicability.\n",
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    initialize_fixture_git(root);

    let cargo_list = |features: &[&str]| {
        let mut command = ProcessCommand::new("cargo");
        command
            .args([
                "test",
                "--offline",
                "--quiet",
                "--workspace",
                "--lib",
                "--no-default-features",
            ])
            .args(features.iter().flat_map(|feature| ["--features", feature]))
            .args(["--", "--list"]);
        let output = command
            .current_dir(root)
            .env("CARGO_TARGET_DIR", root.join("target"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.strip_suffix(": test"))
            .map(|name| ("crates/a/Cargo.toml::a".to_owned(), name.to_owned()))
            .collect::<BTreeSet<_>>()
    };
    let graph = || -> serde_json::Value {
        let output = Command::cargo_bin("mitase")
            .unwrap()
            .args(["report", "graph"])
            .arg(root)
            .output()
            .unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let cargo_qualified = cargo_list(&["a/enabled"]);
    let qualified = graph();
    assert_eq!(qualified["status"], "complete", "{qualified:#}");
    let qualified_identities = qualified["data"]["profiles"][0]["proofs"]["native_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["applicability"] == "active")
        .filter_map(|row| {
            let test = &row["native_test"];
            (test["harness"] == "crates/a/Cargo.toml::a").then(|| {
                (
                    test["harness"].as_str().unwrap().to_owned(),
                    test["name"].as_str().unwrap().to_owned(),
                )
            })
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(qualified_identities, cargo_qualified);
    assert!(
        qualified_identities
            .iter()
            .any(|(_, name)| { name == "nested::inner::dependency_feature_test" })
    );
    assert!(
        qualified_identities
            .iter()
            .any(|(_, name)| { name == "no_default::default_absence_test" })
    );

    fs::write(
        root.join("crates/b/Cargo.toml"),
        concat!(
            "[package]\nname = \"b\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            "[dependencies]\na = { path = \"../a\", features = [\"enabled\"], default-features = false }\n",
        ),
    )
    .unwrap();
    fs::write(
        root.join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
            "inventory:\n  profiles:\n    - id: default\n      providers:\n",
            "        rust: { roots: [crates/a], mode: test, features: [], no_default_features: true }\n",
        ),
    )
    .unwrap();
    let cargo_dependency = cargo_list(&[]);
    let dependency = graph();
    let dependency_identities = dependency["data"]["profiles"][0]["proofs"]["native_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["applicability"] == "active")
        .filter_map(|row| {
            let test = &row["native_test"];
            (test["harness"] == "crates/a/Cargo.toml::a").then(|| {
                (
                    test["harness"].as_str().unwrap().to_owned(),
                    test["name"].as_str().unwrap().to_owned(),
                )
            })
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(dependency_identities, cargo_dependency);

    fs::remove_file(root.join("crates/a/src/nested/inner.rs")).unwrap();
    let missing = graph();
    assert_eq!(missing["status"], "partial", "{missing:#}");
    assert_eq!(
        missing["data"]["profiles"][0]["inventory"]["completeness"],
        "unavailable"
    );
    assert!(
        missing
            .to_string()
            .contains("missing Rust module nested::inner")
    );
}

#[test]
fn rust_inventory_resolves_selected_features_of_renamed_optional_dependencies() {
    let workspace = tempdir().unwrap();
    let root = workspace.path();
    for (path, contents) in [
        (
            "Cargo.toml",
            concat!(
                "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[dependencies]\nalias = { package = \"dependency\", path = \"dependency\", optional = true }\n",
                "[features]\nalias = [\"extra\"]\nextra = []\nload = [\"dep:alias\"]\n",
            ),
        ),
        (
            "dependency/Cargo.toml",
            concat!(
                "[package]\nname = \"dependency\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
                "[features]\nenabled = []\n",
            ),
        ),
        ("dependency/src/lib.rs", "pub fn dependency() {}\n"),
        (
            "src/lib.rs",
            "#[cfg(feature = \"alias\")] mod nested;\n#[cfg(feature = \"extra\")] mod extra;\n",
        ),
        ("src/nested.rs", "mod inner;\n"),
        (
            "src/nested/inner.rs",
            "#[test] fn aliased_dependency_feature_test() {}\n",
        ),
        (
            "src/extra.rs",
            "#[test] fn aliased_dependency_local_feature_test() {}\n",
        ),
        (
            "mitase.yaml",
            concat!(
                "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { mode: test, features: [alias/enabled], no_default_features: true }\n",
            ),
        ),
        (
            "docs/mitase/specification.yaml",
            "philosophies:\n  PHIL-RUST-001:\n    statement: Cargo dependency aliases have exact feature applicability.\n",
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    initialize_fixture_git(root);

    let cargo = ProcessCommand::new("cargo")
        .args([
            "test",
            "--offline",
            "--quiet",
            "--lib",
            "--no-default-features",
            "--features",
            "alias/enabled",
            "--",
            "--list",
        ])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .unwrap();
    assert!(
        cargo.status.success(),
        "{}",
        String::from_utf8_lossy(&cargo.stderr)
    );
    let cargo_identities = String::from_utf8_lossy(&cargo.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .map(|name| ("Cargo.toml::fixture".to_owned(), name.to_owned()))
        .collect::<BTreeSet<_>>();
    let graph = || -> serde_json::Value {
        let output = Command::cargo_bin("mitase")
            .unwrap()
            .args(["report", "graph"])
            .arg(root)
            .output()
            .unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let report = graph();
    assert_eq!(report["status"], "complete", "{report:#}");
    let mitase_identities = report["data"]["profiles"][0]["proofs"]["native_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["applicability"] == "active")
        .filter_map(|row| {
            let test = &row["native_test"];
            (test["harness"] == "Cargo.toml::fixture").then(|| {
                (
                    test["harness"].as_str().unwrap().to_owned(),
                    test["name"].as_str().unwrap().to_owned(),
                )
            })
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(mitase_identities, cargo_identities);

    fs::remove_file(root.join("src/nested/inner.rs")).unwrap();
    let missing = graph();
    assert_eq!(missing["status"], "partial", "{missing:#}");
    assert_eq!(
        missing["data"]["profiles"][0]["inventory"]["completeness"],
        "unavailable"
    );
    assert!(
        missing
            .to_string()
            .contains("missing Rust module nested::inner")
    );
}

#[test]
fn rust_directory_roots_without_cargo_fail_closed_instead_of_guessing_crate_roots() {
    let workspace = tempdir().unwrap();
    let root = workspace.path();
    for (path, contents) in [
        (
            "mitase.yaml",
            concat!(
                "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
                "workspace: { spec_roots: [docs/mitase] }\n",
                "inventory:\n  profiles:\n    - id: default\n      providers:\n",
                "        rust: { roots: [src], mode: test }\n",
            ),
        ),
        (
            "docs/mitase/specification.yaml",
            "philosophies:\n  PHIL-RUST-001:\n    statement: Rust roots identify crate module paths.\n",
        ),
        ("src/lib.rs", "mod nested;\n"),
        ("src/nested.rs", "mod inner;\n"),
        (
            "src/nested/inner.rs",
            "#[test] fn nested_directory_test() {}\n",
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    initialize_fixture_git(root);

    let graph = || -> serde_json::Value {
        let output = Command::cargo_bin("mitase")
            .unwrap()
            .args(["report", "graph"])
            .arg(root)
            .output()
            .unwrap();
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let directory_root = graph();
    assert_eq!(directory_root["status"], "partial", "{directory_root:#}");
    assert_eq!(
        directory_root["data"]["profiles"][0]["inventory"]["completeness"],
        "unavailable"
    );
    assert!(
        directory_root
            .to_string()
            .contains("no Cargo manifest to identify crate roots")
    );

    fs::write(
        root.join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\nvalidation: { preset: strict }\n",
            "workspace: { spec_roots: [docs/mitase] }\n",
            "inventory:\n  profiles:\n    - id: default\n      providers:\n",
            "        rust: { roots: [src/lib.rs], mode: test }\n",
        ),
    )
    .unwrap();
    let file_root = graph();
    assert_eq!(file_root["status"], "complete", "{file_root:#}");
    assert!(
        file_root["data"]["profiles"][0]["proofs"]["native_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["native_test"]["name"] == "nested::inner::nested_directory_test")
    );
}

#[test]
fn report_graph_reports_partial_ownership_status() {
    let temp = tempdir().unwrap();
    fs::create_dir_all(temp.path().join("docs/mitase")).unwrap();
    fs::create_dir_all(temp.path().join("src")).unwrap();
    fs::write(
        temp.path().join("mitase.yaml"),
        concat!(
            "schema: mitase/config/v2\n",
            "validation:\n  preset: strict\n  limits:\n    max_ownership_scope_units: 1\n",
        ),
    )
    .unwrap();
    fs::write(
        temp.path().join("src/lib.rs"),
        "pub fn api() {}\npub fn helper() {}\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("docs/mitase/specification.yaml"),
        concat!(
            "features:\n",
            "  FEAT-STATUS-001:\n",
            "    targets: { api: src/lib.rs#symbol=api }\n",
            "    owns: [src/lib.rs#module=*]\n",
        ),
    )
    .unwrap();
    initialize_fixture_git(temp.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "partial");
    assert_eq!(
        report["data"]["profiles"][0]["inventory"]["completeness"],
        "partial"
    );
    assert_eq!(
        report["data"]["profiles"][0]["inventory"]["scopes"],
        serde_json::json!([])
    );
}

#[test]
fn effective_config_displays_derived_authoring_resource_limit() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["config", "effective", ".", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let effective: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        effective["data"]["validation"]["authoring"]["limits"]["max_nonblank_lines"],
        1000
    );
    let conventions = effective["data"]["applied_conventions"].as_array().unwrap();
    assert!(
        conventions
            .iter()
            .any(|value| { value == "validation.authoring.limits.max_nonblank_lines=1000" })
    );
}

#[test]
fn check_rejects_an_oversized_nested_authoring_document() {
    let temp = tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/first-run-short");
    copy_fixture_tree(&fixture, temp.path());
    let nested = temp.path().join("docs/mitase/nested");
    fs::create_dir_all(&nested).unwrap();
    fs::rename(
        temp.path().join("docs/mitase/requirement.yaml"),
        nested.join("requirement.yaml"),
    )
    .unwrap();
    let config_path = temp.path().join("mitase.yaml");
    let mut config = fs::read_to_string(&config_path).unwrap();
    config.push_str("\nvalidation:\n  authoring:\n    limits: { max_nonblank_lines: 1 }\n");
    fs::write(config_path, config).unwrap();
    initialize_fixture_git(temp.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostic = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"] == "MITASE-AUTHORING-005")
        .unwrap_or_else(|| {
            panic!(
                "authoring line-limit diagnostic missing: {}",
                serde_json::to_string_pretty(&report).unwrap()
            )
        });
    assert_eq!(diagnostic["phase"], "graph");
    assert_eq!(
        diagnostic["primary"]["path"],
        "docs/mitase/nested/requirement.yaml"
    );
    assert!(
        diagnostic["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|evidence| {
                evidence["kind"] == "actual"
                    && evidence["value"]
                        .as_str()
                        .unwrap()
                        .parse::<usize>()
                        .unwrap()
                        > 1
            })
    );
    assert!(
        diagnostic["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|evidence| { evidence["kind"] == "configured-limit" && evidence["value"] == "1" })
    );
}

#[test]
fn compact_format_is_available_for_ci_and_has_no_ansi() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "compact"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.starts_with("check passed | errors="));
    assert!(!stdout.contains('\x1b'));
    assert!(stdout.lines().all(|line| !line.is_empty()));

    let list = Command::cargo_bin("mitase")
        .unwrap()
        .args(["list", ".", "--format", "compact"])
        .output()
        .unwrap();
    assert!(list.status.success());
    assert!(
        String::from_utf8_lossy(&list.stdout)
            .lines()
            .all(|line| { line.starts_with("item | ") || line.starts_with("unverified | ") })
    );
}

#[test]
fn first_run_short_authoring_fixture_passes_check() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/first-run-short");
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", fixture.to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn pr_context_report_uses_explicit_commits_and_emits_json_and_markdown() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-current-ops-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    let config_path = temp.path().join("mitase.yaml");
    let mut config = fs::read_to_string(&config_path)
        .unwrap()
        .replace("executable: cargo", "executable: report-must-not-run");
    config.push_str(
        "\nreview:\n  always:\n    - id: operations\n      paths: [\"crates/ugoite-cli/**\"]\n      items: [POL-002, PHIL-000]\n",
    );
    fs::write(&config_path, config).unwrap();
    let requirement_path = temp.path().join("spec/requirements.yaml");
    initialize_fixture_git(temp.path());
    let git = |args: &[&str]| {
        let output = ProcessCommand::new("git")
            .args(args)
            .current_dir(temp.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    let base = git(&["rev-parse", "HEAD"]);
    let changed_path = "crates/ugoite-cli/src/config.rs";
    let source_path = temp.path().join(changed_path);
    let source = fs::read_to_string(&source_path)
        .unwrap()
        .replace("config_path", "config_path_renamed");
    fs::write(&source_path, source).unwrap();
    git(&["add", changed_path]);
    fs::write(temp.path().join("new-unbound.md"), "unbound artifact\n").unwrap();
    git(&["add", "new-unbound.md"]);
    let requirement = fs::read_to_string(&requirement_path).unwrap();
    let marker = "    verifies: crates/ugoite-cli/tests/test_cli_req_ops_006_config_helpers.rs#test=test_cli_req_ops_006_config_path_precedence_and_home_fallback\n";
    assert!(
        requirement.contains(marker),
        "verification claim fixture must exist"
    );
    fs::write(&requirement_path, requirement.replace(marker, "")).unwrap();
    git(&["add", "spec/requirements.yaml"]);
    git(&["commit", "-qm", "change implementation fixture"]);
    let head = git(&["rev-parse", "HEAD"]);
    let before = fs::read(&source_path).unwrap();
    let before_requirement = fs::read(&requirement_path).unwrap();
    let before_config = fs::read(&config_path).unwrap();
    fs::write(temp.path().join("README.md"), "working tree only\n").unwrap();

    let json = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report", "pr", "--base", &base, "--head", &head, "--format", "json",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let repeated = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report", "pr", "--base", &base, "--head", &head, "--format", "json",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(repeated.status.success());
    assert_eq!(
        json.stdout, repeated.stdout,
        "identical commit pairs must render deterministically"
    );
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(report["schema_version"], "mitase/cli/v2");
    assert_eq!(report["operation"], "report pr");
    assert_eq!(report["data"]["semantic_base"]["status"], "complete");
    assert_eq!(report["data"]["revision"]["base_sha"], base);
    assert_eq!(report["data"]["revision"]["head_sha"], head);
    assert!(
        report["data"]["changed_artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["path"] == changed_path)
    );
    assert!(
        report["data"]["changed_artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| {
                item["symbol"] == "config_path_renamed"
                    && item["base_identity"]
                        .as_str()
                        .is_some_and(|identity| identity.ends_with("::config_path"))
                    && item["head_identity"]
                        .as_str()
                        .is_some_and(|identity| identity.ends_with("::config_path_renamed"))
            })
    );
    assert!(
        report["data"]["evidence_gaps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|gap| { gap["kind"] == "unbound-artifact" && gap["path"] == "new-unbound.md" })
    );
    assert!(
        report["data"]["verification_evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["evidence_lost"] == true),
        "report: {}",
        serde_json::to_string_pretty(&report).unwrap()
    );
    assert_eq!(
        report["data"]["verification_evidence"][0]["claim"]["kind"],
        "verifies"
    );
    assert!(
        report["data"]["verification_evidence"][0]
            .get("runner")
            .is_none()
    );
    assert_eq!(
        report["data"]["verification_evidence"][0]["base_assessment"]["status"],
        "valid"
    );
    assert_eq!(
        report["data"]["verification_evidence"][0]["base_assessment"]["proof"]["id"],
        "default"
    );
    let policy = report["data"]["related_specifications"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "POL-002")
        .unwrap();
    assert!(
        policy["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason == "upstream")
    );
    assert!(
        policy["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason == "always")
    );
    let requirement = report["data"]["related_specifications"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "REQ-OPS-006")
        .unwrap();
    assert!(
        requirement["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason == "direct"),
        "report: {}",
        serde_json::to_string_pretty(&report).unwrap()
    );
    assert!(
        !report["data"]["changed_artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["path"] == "README.md")
    );

    let markdown = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report", "pr", "--base", &base, "--head", &head, "--format", "markdown",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        markdown.status.success(),
        "{}",
        String::from_utf8_lossy(&markdown.stderr)
    );
    let markdown = String::from_utf8_lossy(&markdown.stdout);
    assert!(markdown.contains("## Direct Impact"));
    assert!(markdown.contains("## Evidence Gaps"));
    assert!(markdown.contains(changed_path));

    let gated_json = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report", "pr", "--base", &base, "--head", &head, "--gate", "--format", "json",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert_eq!(gated_json.status.code(), Some(1));
    let gated_report: serde_json::Value = serde_json::from_slice(&gated_json.stdout).unwrap();
    assert_eq!(
        gated_report["data"]["contract_version"],
        "mitase/pr-context-report/v7"
    );
    assert_eq!(gated_report["data"]["gate"]["outcome"], "incomplete");
    assert!(
        !gated_report["data"]["gate"]["regressions"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let gated_markdown = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report", "pr", "--base", &base, "--head", &head, "--gate", "--format", "markdown",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert_eq!(gated_markdown.status.code(), Some(1));
    let gated_markdown = String::from_utf8_lossy(&gated_markdown.stdout);
    assert!(gated_markdown.contains("## PR Gate"));
    assert!(gated_markdown.contains("Outcome: **incomplete**"));
    let first_regression = &gated_report["data"]["gate"]["regressions"][0];
    assert!(gated_markdown.contains(first_regression["code"].as_str().unwrap()));
    assert!(gated_markdown.contains(first_regression["subject"].as_str().unwrap()));

    let legacy_temp = tempdir().unwrap();
    let legacy_fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rejected/obsolete-pre-release-v1");
    let current_fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/first-run-short");
    copy_fixture_tree(&legacy_fixture, legacy_temp.path());
    initialize_fixture_git(legacy_temp.path());
    let legacy_git = |args: &[&str]| {
        let output = ProcessCommand::new("git")
            .args(args)
            .current_dir(legacy_temp.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    let legacy_base = legacy_git(&["rev-parse", "HEAD"]);
    copy_fixture_tree(&current_fixture, legacy_temp.path());
    legacy_git(&["add", "."]);
    legacy_git(&["commit", "-qm", "upgrade to current fixture schema"]);
    let legacy_head = legacy_git(&["rev-parse", "HEAD"]);
    let legacy_gate = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report",
            "pr",
            "--base",
            &legacy_base,
            "--head",
            &legacy_head,
            "--gate",
            "--format",
            "json",
        ])
        .current_dir(legacy_temp.path())
        .output()
        .unwrap();
    assert_eq!(legacy_gate.status.code(), Some(1));
    let legacy_report: serde_json::Value = serde_json::from_slice(&legacy_gate.stdout).unwrap();
    assert_eq!(legacy_report["status"], "partial");
    assert_eq!(
        legacy_report["data"]["semantic_base"]["status"],
        "unavailable"
    );
    assert_eq!(legacy_report["data"]["gate"]["outcome"], "incomplete");
    assert!(
        legacy_report["data"]["gate"]["incomplete"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["code"] == "base-unavailable")
    );
    assert_eq!(fs::read(source_path).unwrap(), before);
    assert_eq!(fs::read(requirement_path).unwrap(), before_requirement);
    assert_eq!(fs::read(config_path).unwrap(), before_config);
}

#[test]
fn report_facets_projects_proof_evidence_once_at_its_boundary() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/facet-oriented-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    initialize_fixture_git(temp.path());

    let json = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "facets", "FEAT-FACET-001", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let repeated = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "facets", "FEAT-FACET-001", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(repeated.status.success());
    assert_eq!(
        json.stdout, repeated.stdout,
        "identical workspaces must render deterministically"
    );
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(report["schema_version"], "mitase/cli/v2");
    assert_eq!(report["operation"], "report facets");
    assert_eq!(report["status"], "complete");
    assert_eq!(
        report["data"]["contract_version"],
        "mitase/facet-projection-report/v5"
    );
    assert_eq!(report["data"]["source"], "FEAT-FACET-001");
    assert_eq!(report["data"]["source_kind"], "feature");
    assert_eq!(report["data"]["feature_status"], "implemented");
    assert_eq!(
        report
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(
            [
                "data",
                "diagnostics",
                "operation",
                "schema_version",
                "status"
            ]
            .map(str::to_string),
        )
    );
    assert_eq!(
        report["data"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(
            [
                "bindings",
                "contract_version",
                "criteria",
                "feature_status",
                "non_semantic_targets",
                "source",
                "source_kind",
            ]
            .map(str::to_string),
        )
    );
    let creation = report["data"]["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["criterion"] == "REQ-FACET-001#criterion.creation")
        .expect("creation criterion entry");
    let facets = creation["facets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["facet"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        facets,
        vec!["core", "frontend", "mcp", "weird-project-specific-name"]
    );
    for row in creation["facets"].as_array().unwrap() {
        assert_eq!(row["feature"], "FEAT-FACET-001");
        assert!(row.get("declared_verification").is_none());
    }
    let verification = creation["verification"].as_array().unwrap();
    assert_eq!(verification.len(), 1, "one contract proof is listed once");
    assert_eq!(verification[0]["status"], "declared");
    assert_eq!(verification[0]["boundary"]["kind"], "contract");
    assert!(
        verification[0]["boundary"]["identity"]["source_identity"]
            .as_str()
            .is_some_and(|identity| identity.contains("api-contract.md"))
    );
    assert_eq!(
        verification[0]["boundary"]["identity"]["participant_identities"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        verification[0]["boundary"]["contracts"][0],
        "FEAT-FACET-001#contract.facet-coherence"
    );
    let graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph", "."])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        graph.status.success(),
        "{}",
        String::from_utf8_lossy(&graph.stderr)
    );
    let graph: serde_json::Value = serde_json::from_slice(&graph.stdout).unwrap();
    let default_profile = graph["data"]["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|profile| profile["profile"] == "default")
        .unwrap();
    let graph_proof = default_profile["proofs"]["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["assessment"]["criterion"] == "REQ-FACET-001#criterion.creation")
        .and_then(|entry| entry["assessment"]["proofs"].as_array())
        .and_then(|proofs| proofs.first())
        .expect("graph projection shares the canonical Proof assessment");
    assert_eq!(
        graph_proof["boundary"]["identity"],
        verification[0]["boundary"]["identity"]
    );
    assert_eq!(
        graph_proof["boundary"]["contracts"],
        verification[0]["boundary"]["contracts"]
    );
    assert!(
        verification[0]["owners"][0]["verification_targets"]
            .as_array()
            .is_some_and(|targets| !targets.is_empty())
    );
    let non_semantic = report["data"]["non_semantic_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| target["id"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        non_semantic,
        vec![
            "FEAT-FACET-001#binding.facet-core/target.exposure-exposes-crates-facet-legacy-src-lib-rs-symbol-legacy-entry",
            "FEAT-FACET-001#binding.source-contract-facet-coherence/target.source",
        ]
    );
    let legacy = report["data"]["non_semantic_targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|target| target["id"] == "FEAT-FACET-001#binding.facet-core/target.exposure-exposes-crates-facet-legacy-src-lib-rs-symbol-legacy-entry")
        .unwrap();
    assert_eq!(
        legacy["exposes"],
        serde_json::json!(["FEAT-FACET-001#binding.facet-core/target.create-entry"])
    );

    let criterion = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "report",
            "facets",
            "REQ-FACET-001#criterion.creation",
            "--format",
            "json",
        ])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        criterion.status.success(),
        "{}",
        String::from_utf8_lossy(&criterion.stderr)
    );
    let criterion: serde_json::Value = serde_json::from_slice(&criterion.stdout).unwrap();
    assert_eq!(criterion["data"]["source_kind"], "criterion");
    assert_eq!(criterion["data"]["criteria"].as_array().unwrap().len(), 1);
    assert_eq!(
        criterion["data"]["criteria"][0]["facets"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    for row in criterion["data"]["criteria"][0]["facets"]
        .as_array()
        .unwrap()
    {
        assert_eq!(row["feature"], "FEAT-FACET-001");
        assert!(
            row["binding"]
                .as_str()
                .is_some_and(|binding| binding.starts_with("FEAT-FACET-001#binding."))
        );
    }

    let markdown = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "facets", "FEAT-FACET-001", "--format", "markdown"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        markdown.status.success(),
        "{}",
        String::from_utf8_lossy(&markdown.stderr)
    );
    let repeated_markdown = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "facets", "FEAT-FACET-001", "--format", "markdown"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert_eq!(markdown.stdout, repeated_markdown.stdout);
    let markdown = String::from_utf8_lossy(&markdown.stdout);
    assert!(markdown.starts_with("# Facet projection: FEAT-FACET-001\n"));
    assert!(markdown.contains("Missing facets are not validation failures."));
    assert!(markdown.contains("weird-project-specific-name"));
    assert!(markdown.contains("## Non-semantic targets"));
    assert!(!markdown.contains("passed"));
}

#[test]
fn report_facets_rejects_unsupported_sources_in_the_json_envelope() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/facet-oriented-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    initialize_fixture_git(temp.path());

    for source in [
        "REQ-FACET-001",
        "POL-FACET-001",
        "FEAT-FACET-001#binding.core",
        "FEAT-DOES-NOT-EXIST",
        "REQ-DOES-NOT-EXIST#criterion.missing",
        "crates/facet-core/src/lib.rs",
    ] {
        let output = Command::cargo_bin("mitase")
            .unwrap()
            .args(["report", "facets", source, "--format", "json"])
            .arg(temp.path())
            .output()
            .unwrap();
        assert!(!output.status.success(), "{source} must be rejected");
        assert_eq!(
            output.status.code(),
            Some(1),
            "{source} is an assessed CLI error"
        );
        assert!(output.stderr.is_empty());
        let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(envelope["schema_version"], "mitase/cli/v2");
        assert_eq!(envelope["operation"], "report facets");
        assert_eq!(envelope["status"], "unavailable");
        assert_eq!(envelope["diagnostics"][0]["code"], "MITASE-CLI-001");
        assert!(
            envelope["diagnostics"][0]["reason"]
                .as_str()
                .unwrap()
                .contains("facet projection source")
        );
    }
}

#[test]
fn report_facets_keeps_operation_style_features_valid() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-current-ops-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    initialize_fixture_git(temp.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "facets", "FEAT-OPS-001", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["data"]["contract_version"],
        "mitase/facet-projection-report/v5"
    );
    assert_eq!(report["data"]["criteria"].as_array().unwrap().len(), 1);
    let criterion = &report["data"]["criteria"][0];
    let row = &criterion["facets"][0];
    assert_eq!(row["facet"], "cli");
    assert_eq!(criterion["verification"][0]["status"], "declared");

    let show = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-OPS-006", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(show.status.success());
    let show: serde_json::Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(
        show["data"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(
            [
                "anchors",
                "authored_relations",
                "bindings",
                "criteria",
                "description",
                "derived_relations",
                "id",
                "kind",
                "source",
                "status",
                "summary",
                "title",
                "verification_claims",
            ]
            .map(str::to_string),
        )
    );
}

#[derive(Debug, Deserialize)]
struct CurrentUgoiteCorpus {
    source: CurrentUgoiteSource,
    expected: CurrentUgoiteExpected,
}

#[derive(Debug, Deserialize)]
struct CurrentUgoiteSource {
    repository: String,
    revision: String,
    files: BTreeMap<String, String>,
    selected: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct CurrentUgoiteExpected {
    implementation_path: String,
    implementation_symbol: String,
    implementation_identity: String,
    verification_path: String,
    verification_symbol: String,
    verification_identity: String,
}

#[test]
fn authoring_v2_source_is_rejected() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rejected/authoring-v2");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["diagnostics"][0]["code"], "MITASE-AUTHORING-001");
}

#[test]
fn ugoite_current_v3_corpus_normalizes_resolves_and_exposes_the_graph() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-current-ops-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    initialize_fixture_git(temp.path());

    let corpus: CurrentUgoiteCorpus =
        serde_yaml::from_str(&fs::read_to_string(temp.path().join("corpus.yaml")).unwrap())
            .expect("current Ugoite corpus manifest");
    assert_eq!(corpus.source.repository, "ugoite/ugoite");
    assert_eq!(
        corpus.source.revision,
        "7b036f3e23fed7ed3ae68f1f0ef3ad904602fb4a"
    );
    assert_eq!(corpus.source.files["requirement"], "spec/requirements.yaml");
    assert_eq!(corpus.source.files["feature"], "spec/features.yaml");
    assert_eq!(
        corpus.source.selected["criterion"],
        "REQ-OPS-006#criterion.default"
    );

    let workspace = SpecWorkspace::load(temp.path()).expect("current Ugoite workspace");
    assert!(
        workspace.documents.iter().all(|loaded| {
            let value = serde_yaml::to_value(&loaded.document).expect("semantic value");
            match value {
                serde_yaml::Value::Mapping(mapping) => !mapping.contains_key("schema"),
                _ => false,
            }
        }),
        "workspace documents must be schema-less semantic representations"
    );
    let index = workspace.index().expect("current Ugoite index");
    let implementation: BoundTargetRef = corpus.source.selected["implementation_target"]
        .parse()
        .unwrap();
    let criterion: mitase_spec_model::SpecAnchor =
        corpus.source.selected["criterion"].parse().unwrap();
    let verification = index
        .criteria_to_verification_targets
        .get(&criterion)
        .and_then(|targets| targets.first())
        .expect("the default proof has one derived owner")
        .clone();

    assert_eq!(
        index
            .target_to_artifact
            .get(&implementation)
            .map(String::as_str),
        Some(corpus.expected.implementation_identity.as_str())
    );
    assert_eq!(
        index
            .target_to_artifact
            .get(&verification)
            .map(String::as_str),
        Some(corpus.expected.verification_identity.as_str())
    );
    assert!(
        index
            .path_to_targets
            .get(&corpus.expected.implementation_path)
            .is_some_and(|targets| targets.contains(&implementation))
    );
    assert!(
        index
            .path_to_targets
            .get(&corpus.expected.verification_path)
            .is_some_and(|targets| targets.contains(&verification))
    );
    assert_eq!(
        index
            .criteria_to_implementation_targets
            .get(&criterion)
            .map(Vec::len),
        Some(1)
    );
    assert_eq!(
        index
            .criteria_to_verification_targets
            .get(&criterion)
            .map(Vec::len),
        Some(1)
    );

    Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", "."])
        .current_dir(temp.path())
        .assert()
        .success();

    let show = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-OPS-006", ".", "--format", "json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        show.status.success(),
        "{}",
        String::from_utf8_lossy(&show.stderr)
    );
    let show: serde_json::Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(show["schema_version"], "mitase/cli/v2");
    assert_eq!(show["data"]["kind"], "requirement");
    assert_eq!(show["data"]["criteria"][0]["verification"], "declared");
    assert_eq!(
        show["data"]["criteria"][0]["implementation_targets"][0],
        corpus.source.selected["implementation_target"]
    );
    assert_eq!(
        show["data"]["criteria"][0]["verification_targets"][0],
        verification.to_string()
    );
    assert_eq!(
        show["data"]["bindings"][0]["targets"][0]["path"],
        corpus.expected.verification_path
    );
    assert_eq!(
        show["data"]["verification_claims"][0]["assessment"]["status"],
        "valid"
    );

    let feature_show = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "FEAT-OPS-001", ".", "--format", "json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(feature_show.status.success());
    let feature_show: serde_json::Value = serde_json::from_slice(&feature_show.stdout).unwrap();
    assert_eq!(feature_show["schema_version"], "mitase/cli/v2");
    assert_eq!(
        feature_show["data"]["bindings"][0]["targets"][0]["path"],
        corpus.expected.implementation_path
    );

    let query = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "query",
            "REQ-OPS-006#criterion.default",
            ".",
            "--relation",
            "implementation-targets",
            "--format",
            "json",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(query.status.success());
    let query: serde_json::Value = serde_json::from_slice(&query.stdout).unwrap();
    assert_eq!(query["schema_version"], "mitase/cli/v2");
    assert_eq!(
        query["data"]["relations"][0]["targets"][0],
        corpus.source.selected["implementation_target"]
    );
    assert_eq!(corpus.expected.implementation_symbol, "config_path");
    assert_eq!(
        corpus.expected.verification_symbol,
        "test_cli_req_ops_006_config_path_precedence_and_home_fallback"
    );
}

#[test]
fn ugoite_current_v3_corpus_covers_all_output_contracts() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-current-ops-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    initialize_fixture_git(temp.path());

    let text = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "text"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(text.status.success());
    assert!(String::from_utf8_lossy(&text.stdout).contains("check passed"));

    let compact = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "compact"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(compact.status.success());
    let compact = String::from_utf8_lossy(&compact.stdout);
    assert!(compact.starts_with("check passed | errors="));
    assert!(!compact.contains('\x1b'));
    assert!(compact.lines().all(|line| !line.is_empty()));

    let list = Command::cargo_bin("mitase")
        .unwrap()
        .args(["list", ".", "--format", "compact"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(list.status.success());
    let list = String::from_utf8_lossy(&list.stdout);
    assert!(list.contains("item | kind=requirement | id=REQ-OPS-006"));
    assert!(
        list.lines()
            .all(|line| line.starts_with("item | ") || line.starts_with("unverified | "))
    );

    let show = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-OPS-006", ".", "--format", "compact"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(show.status.success());
    let show = String::from_utf8_lossy(&show.stdout);
    assert!(show.starts_with("show | id=REQ-OPS-006 | kind=requirement |"));
    assert!(show.contains("criterion | id=REQ-OPS-006#criterion.default | status=declared"));
    assert!(
        show.lines()
            .all(|line| !line.is_empty() && !line.contains('\x1b'))
    );

    let query = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "query",
            "REQ-OPS-006#criterion.default",
            ".",
            "--relation",
            "implementation-targets",
            "--format",
            "compact",
        ])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(query.status.success());
    let query = String::from_utf8_lossy(&query.stdout);
    assert!(query.contains(
        "query | source=REQ-OPS-006#criterion.default | relation=implementation-targets"
    ));
    assert!(
        query
            .lines()
            .all(|line| !line.is_empty() && !line.contains('\x1b'))
    );
}

#[test]
fn cli_help_contract_fixture_matches_the_current_read_only_surface() {
    let fixture = fs::read_to_string("tests/fixtures/cli-help-contract.txt")
        .expect("CLI help contract fixture");
    for line in fixture.lines().filter(|line| !line.trim().is_empty()) {
        if line.starts_with('#') {
            continue;
        }
        let (command, expected) = line
            .split_once("|")
            .expect("help fixture line must contain command and expected text");
        let args = match command {
            "root" => vec!["--help"],
            "check" => vec!["check", "--help"],
            "init" => vec!["init", "--help"],
            "validate-change" => vec!["validate", "change", "--help"],
            "report-pr" => vec!["report", "pr", "--help"],
            "report-facets" => vec!["report", "facets", "--help"],
            "list" => vec!["list", "--help"],
            other => panic!("unsupported help fixture command: {other}"),
        };
        let output = Command::cargo_bin("mitase")
            .unwrap()
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "help failed for {command}");
        let help = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            help.contains(expected),
            "{command} help is missing {expected:?}"
        );
    }
}

#[test]
fn public_cli_does_not_expose_work_or_task_commands() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(
        !help
            .lines()
            .any(|line| line.trim_start().starts_with("work "))
    );
    assert!(
        !help
            .lines()
            .any(|line| line.trim_start().starts_with("task "))
    );
}

#[test]
fn public_cli_does_not_expose_transitional_validation_commands() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "--help"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(
        !help
            .lines()
            .any(|line| line.trim_start().starts_with("plan "))
    );
    assert!(
        !help
            .lines()
            .any(|line| line.trim_start().starts_with("result "))
    );
}

#[test]
fn show_and_list_expose_deterministic_semantic_read_models() {
    let first = Command::cargo_bin("mitase")
        .unwrap()
        .args(["list", ".", "--format", "json"])
        .output()
        .unwrap();
    assert!(first.status.success());
    let second = Command::cargo_bin("mitase")
        .unwrap()
        .args(["list", ".", "--format", "json"])
        .output()
        .unwrap();
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);

    let list: serde_json::Value = serde_json::from_slice(&first.stdout).unwrap();
    assert_eq!(list["schema_version"], "mitase/cli/v2");
    assert_eq!(
        list["data"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["items".to_string(), "unverified_criteria".to_string()])
    );
    let change_validation = list["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "FEAT-CHANGE-VALIDATION-001")
        .expect("change validation feature");
    assert_eq!(change_validation["kind"], "feature");
    assert_eq!(change_validation["namespace"], "specification");
    assert_eq!(change_validation["category"], "Features");

    let filtered = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "list",
            ".",
            "--kind",
            "requirement",
            "--status",
            "implemented",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(filtered.status.success());
    let filtered: serde_json::Value = serde_json::from_slice(&filtered.stdout).unwrap();
    assert!(
        filtered["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| { item["kind"] == "requirement" && item["status"] == "implemented" })
    );

    let show = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-SPEC-MODEL-001", ".", "--format", "json"])
        .output()
        .unwrap();
    assert!(show.status.success());
    let show: serde_json::Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(show["schema_version"], "mitase/cli/v2");
    assert_eq!(show["data"]["id"], "REQ-SPEC-MODEL-001");
    assert_eq!(show["data"]["kind"], "requirement");
    assert!(
        show["data"]["authored_relations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|relation| { relation["relation"] == "governed-by" })
    );
    assert!(
        show["data"]["derived_relations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|relation| { relation["relation"] == "implementation-targets" })
    );
    assert!(
        show["data"]["criteria"]
            .as_array()
            .unwrap()
            .iter()
            .any(|criterion| {
                criterion["id"] == "REQ-SPEC-MODEL-001#criterion.spec-model"
                    && criterion["implementation_targets"]
                        .as_array()
                        .is_some_and(|targets| !targets.is_empty())
                    && criterion["verification_targets"]
                        .as_array()
                        .is_some_and(|targets| !targets.is_empty())
                    && criterion["verification"] == "declared"
            })
    );
    assert!(
        show["data"]["verification_claims"]
            .as_array()
            .unwrap()
            .iter()
            .any(|claim| { claim["assessment"]["status"] == "valid" })
    );
    assert_eq!(
        show["data"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(
            [
                "anchors",
                "authored_relations",
                "bindings",
                "criteria",
                "description",
                "derived_relations",
                "id",
                "kind",
                "source",
                "status",
                "summary",
                "title",
                "verification_claims",
            ]
            .map(str::to_string),
        )
    );
}

#[test]
fn list_filters_canonical_metadata_and_reports_unverified_criteria() {
    let temp = tempdir().unwrap();
    fs::create_dir_all(temp.path().join("docs/mitase")).unwrap();
    fs::write(
        temp.path().join("mitase.yaml"),
        "schema: mitase/config/v2\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("docs/mitase/requirements.yaml"),
        r#"requirements:
  REQ-DEMO-001:
    statement: The requirement is visible through the read model.
"#,
    )
    .unwrap();

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["list", "--unverified-criteria", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["data"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        result["data"]["unverified_criteria"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        result["data"]["unverified_criteria"][0]["id"],
        "REQ-DEMO-001#criterion.default"
    );
    assert_eq!(
        result["data"]["unverified_criteria"][0]["verification"],
        "unverified"
    );

    let show = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-DEMO-001", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        show.status.success(),
        "{}",
        String::from_utf8_lossy(&show.stderr)
    );
    let show: serde_json::Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(show["data"]["criteria"][0]["verification"], "unverified");
}

#[test]
fn validate_change_text_reports_scope_without_changing_json() {
    let temp = staged_validation_fixture();
    let text = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "validate",
            "change",
            "--range",
            "HEAD..HEAD",
            "--format",
            "text",
        ])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        text.status.success(),
        "{}",
        String::from_utf8_lossy(&text.stderr)
    );
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("validate change passed"));
    assert!(text.contains("Scope: range HEAD..HEAD · baseline: HEAD"));

    let temp = staged_validation_fixture();
    let json = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "validate",
            "change",
            "--range",
            "HEAD..HEAD",
            "--format",
            "json",
        ])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        json.status.success(),
        "{}",
        String::from_utf8_lossy(&json.stderr)
    );
    let json_result: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert!(json_result["diagnostics"].is_array());
    assert!(!String::from_utf8_lossy(&json.stdout).contains("Scope:"));
}

#[test]
fn validate_workspace_text_keeps_workspace_label_without_change_scope() {
    let temp = staged_validation_fixture();
    assert!(
        ProcessCommand::new("git")
            .args(["commit", "--allow-empty", "-qm", "workspace validation"])
            .current_dir(temp.path())
            .status()
            .unwrap()
            .success()
    );

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "workspace", "--format", "text"])
        .arg(temp.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("validate "));
    assert!(!stdout.contains("validate change"));
    assert!(!stdout.contains("Scope:"));
}

#[test]
fn show_reports_declared_verification_without_runner_configuration() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-current-ops-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-OPS-006", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let show: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(show["data"]["criteria"][0]["verification"], "declared");
}

#[test]
fn query_exposes_explicit_canonical_relations() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args([
            "query",
            "REQ-SPEC-MODEL-001#criterion.spec-model",
            ".",
            "--relation",
            "implementation-targets",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["schema_version"], "mitase/cli/v2");
    assert_eq!(
        result["data"]["source"],
        "REQ-SPEC-MODEL-001#criterion.spec-model"
    );
    assert_eq!(
        result["data"]["relations"][0]["relation"],
        "implementation-targets"
    );
    assert_eq!(
        result["data"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["relations".to_string(), "source".to_string()])
    );
}

#[test]
fn query_reports_unknown_sources_with_nonzero_exit() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["query", "REQ-DOES-NOT-EXIST", "--format", "json"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["schema_version"], "mitase/cli/v2");
    assert_eq!(envelope["operation"], "query");
    assert_eq!(envelope["status"], "unavailable");
    assert_eq!(envelope["diagnostics"][0]["code"], "MITASE-CLI-001");
    assert!(
        envelope["diagnostics"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("query source")
    );
}

#[test]
fn normalize_is_explicit_read_only_and_exposes_graph_and_provenance() {
    let temp = tempdir().unwrap();
    let source_path = temp.path().join("requirement.yaml");
    let source = r#"
requirements:
  REQ-DEMO-001:
    statement: The behavior is inspectable.
    implements: src/example.rs#symbol=example
    verifies: tests/example.rs#test=behavior_is_inspectable
"#;
    fs::write(&source_path, source).unwrap();

    let without_stdout = Command::cargo_bin("mitase")
        .unwrap()
        .args(["normalize"])
        .arg(&source_path)
        .output()
        .unwrap();
    assert!(!without_stdout.status.success());
    assert!(String::from_utf8_lossy(&without_stdout.stderr).contains("--stdout"));
    assert_eq!(fs::read_to_string(&source_path).unwrap(), source);

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["normalize"])
        .arg(&source_path)
        .args(["--stdout", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(fs::read_to_string(&source_path).unwrap(), source);
    let normalized: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        normalized["data"]["contract_version"],
        "mitase/normalization-result/v2"
    );
    assert!(normalized.get("document").is_none());
    assert!(normalized["data"]["semantic"].get("schema").is_none());
    assert_eq!(normalized["data"]["semantic"][0]["kind"], "requirements");
    assert_eq!(
        normalized["data"]["semantic"][0]["requirements"][0]["id"],
        "REQ-DEMO-001"
    );
    assert_eq!(
        normalized["data"]["provenance"]["source_schema"],
        "mitase/authoring/v3"
    );
    assert!(
        normalized["data"]["provenance"]
            .get("target_schema")
            .is_none()
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("mitase/authoring/v3"),
        "normalize output must identify its source grammar"
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("mitase/authoring/v2"));
    assert!(
        normalized["data"]["provenance"]["applied_defaults"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "requirements.REQ-DEMO-001.criterion=default")
    );
    assert!(
        normalized["data"]["provenance"]["inferred"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let yaml_output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["normalize"])
        .arg(&source_path)
        .args(["--stdout", "--format", "yaml"])
        .output()
        .unwrap();
    assert!(yaml_output.status.success());
    assert_eq!(fs::read_to_string(&source_path).unwrap(), source);
    let stdout = String::from_utf8(yaml_output.stdout).unwrap();
    assert!(
        stdout.contains("contract_version: mitase/normalization-result/v2"),
        "yaml output must carry the contract version"
    );
    assert!(
        stdout.contains("mitase/authoring/v3"),
        "yaml output must identify the source grammar"
    );
    assert!(!stdout.contains("mitase/authoring/v2"));
    let contract: serde_yaml::Value = serde_yaml::from_str(&stdout).unwrap();
    assert!(contract.get("document").is_none());
    assert!(contract["semantic"].get("schema").is_none());
    assert_eq!(
        contract["provenance"]["source_schema"].as_str().unwrap(),
        "mitase/authoring/v3"
    );
}

#[test]
fn config_effective_reports_resolved_conventions_without_loading_or_mutating_specs() {
    let temp = tempdir().unwrap();
    fs::write(
        temp.path().join("mitase.yaml"),
        "schema: mitase/config/v2\n",
    )
    .unwrap();

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["config", "effective"])
        .arg(temp.path())
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["operation"], "config effective");
    assert_eq!(report["data"]["schema"], "mitase/config/v2");
    assert_eq!(report["data"]["workspace"]["spec_roots"][0], "docs/mitase");
    assert_eq!(report["data"]["inventory"]["active_profile"], "default");
    assert!(
        report["data"]["applied_conventions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|convention| convention == "workspace.spec_roots=docs/mitase")
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("mitase.yaml")).unwrap(),
        "schema: mitase/config/v2\n"
    );
}

#[test]
fn frontend_load_diagnostics_use_the_validation_shape_for_cli_json_and_text() {
    let temp = tempdir().unwrap();
    fs::create_dir_all(temp.path().join("docs/mitase")).unwrap();
    fs::write(
        temp.path().join("mitase.yaml"),
        "schema: mitase/config/v2\n",
    )
    .unwrap();
    fs::write(
        temp.path().join("docs/mitase/invalid.yaml"),
        concat!(
            "requirements:\n",
            "  REQ-CLI-INVALID-001:\n",
            "    statement: Runner commands belong to repository tooling.\n",
            "    runner: cargo test\n",
        ),
    )
    .unwrap();
    initialize_fixture_git(temp.path());

    let json = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(!json.status.success());
    assert_eq!(json.status.code(), Some(1));
    assert!(json.stderr.is_empty());
    let report: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(report["schema_version"], "mitase/cli/v2");
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["code"], "MITASE-AUTHORING-001");
    assert!(diagnostic["primary"]["line"].is_number());
    assert!(diagnostic["reason"].is_string());
    assert!(diagnostic["suggested_action"].is_string());

    let text = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", "--format", "text"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stdout.is_empty());
    let rendered = String::from_utf8_lossy(&text.stderr);
    assert!(rendered.contains("MITASE-AUTHORING-001"));
    assert!(
        rendered
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains("suggested action")
    );
}

#[test]
fn tutorial_yaml_examples_parse_and_normalize_as_v3_authoring_documents() {
    let tutorial = fs::read_to_string("docs/start-here/first-run/tutorial.md").expect("tutorial");
    let mut blocks = Vec::new();
    let mut in_yaml = false;
    let mut current = String::new();
    for line in tutorial.lines() {
        if line.trim() == "```yaml" {
            assert!(!in_yaml, "nested YAML code block");
            in_yaml = true;
            current.clear();
        } else if in_yaml && line.trim() == "```" {
            blocks.push(current.clone());
            in_yaml = false;
        } else if in_yaml {
            current.push_str(line);
            current.push('\n');
        }
    }
    assert!(!in_yaml, "unterminated YAML code block");
    assert_eq!(blocks.len(), 1);
    for block in blocks {
        let authoring = AuthoringDocument::parse(&block).expect("tutorial YAML must be v3");
        authoring
            .normalize()
            .expect("tutorial v3 YAML must normalize");
    }
}

#[test]
fn show_reports_missing_specifications_with_nonzero_exit() {
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["show", "REQ-DOES-NOT-EXIST"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("was not found"));
}

#[test]
fn generated_spec_reference_projects_every_canonical_graph_item() {
    let graph = Command::cargo_bin("mitase")
        .unwrap()
        .args(["report", "graph", "."])
        .output()
        .unwrap();
    assert!(graph.status.success());
    let graph: serde_json::Value = serde_json::from_slice(&graph.stdout).unwrap();
    assert_eq!(graph["schema_version"], "mitase/cli/v2");

    let index =
        fs::read_to_string("docs/reference/specification/index.md").expect("generated index");
    for item in graph["data"]["items"].as_array().unwrap() {
        let category = match item["kind"].as_str().unwrap() {
            "philosophy" | "policy" | "requirement" => "foundations",
            "feature" => "capabilities",
            "contract" | "operation" => "contracts",
            kind => panic!("unmapped graph item kind {kind}"),
        };
        let item_id = item["id"].as_str().unwrap();
        let generated = Path::new("docs/reference/specification")
            .join(category)
            .join(format!("{item_id}.md"));
        let page = fs::read_to_string(&generated)
            .unwrap_or_else(|error| panic!("read {}: {error}", generated.display()));
        assert!(
            page.contains(&format!("# {item_id}")),
            "{} does not project its graph item",
            generated.display()
        );
        assert!(page.contains(item["source"].as_str().unwrap()));
        assert!(
            index.contains(&format!("{category}/index.md")),
            "generated index omits the {category} category"
        );
    }
}

fn collect_spec_yaml_files(directory: &Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).expect("spec directory") {
        let entry = entry.expect("spec entry");
        let path = entry.path();
        if path.is_dir() {
            collect_spec_yaml_files(&path, files);
        } else if path.extension().and_then(|value| value.to_str()) == Some("yaml") {
            files.push(path);
        }
    }
}

#[test]
fn obsolete_config_shape_is_rejected() {
    let temp = tempdir().unwrap();
    fs::create_dir_all(temp.path().join("docs/mitase")).unwrap();
    fs::write(
        temp.path().join("mitase.yaml"),
        "schema: mitase/config/v2\nversion: 1\nspec: { root: docs/mitase }\n",
    )
    .unwrap();
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "workspace"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("obsolete pre-release"));
}

#[test]
fn obsolete_pre_release_fixture_is_rejected_under_canonical_mitase_identity() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rejected/obsolete-pre-release-v1");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());

    let config = fs::read_to_string(temp.path().join("mitase.yaml")).unwrap();
    assert!(config.contains("schema: mitase/config/v1"));

    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "workspace"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("obsolete pre-release"));
}

fn copy_fixture_tree(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if source_path.is_dir() {
            copy_fixture_tree(&source_path, &destination_path);
        } else {
            fs::copy(source_path, destination_path).unwrap();
        }
    }
}

fn initialize_fixture_git(root: &Path) {
    for args in [
        vec!["init", "-q"],
        vec!["config", "user.email", "mitase-tests@example.invalid"],
        vec!["config", "user.name", "Mitase Tests"],
        vec!["add", "."],
        vec!["commit", "-qm", "fixture baseline"],
    ] {
        assert!(
            ProcessCommand::new("git")
                .args(args)
                .current_dir(root)
                .status()
                .unwrap()
                .success()
        );
    }
}

fn staged_validation_fixture() -> tempfile::TempDir {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/acceptance/ugoite-current-ops-v3");
    let temp = tempdir().unwrap();
    copy_fixture_tree(&fixture, temp.path());
    let config_path = temp.path().join("mitase.yaml");
    let config = fs::read_to_string(&config_path)
        .unwrap()
        .replace(
            "require_owned_changes: true",
            "require_owned_changes: false",
        )
        .replace("require_plan: true", "require_plan: false");
    fs::write(config_path, config).unwrap();
    initialize_fixture_git(temp.path());
    temp
}

#[test]
fn staged_change_validation_uses_the_index_snapshot() {
    let temp = staged_validation_fixture();
    let feature = temp.path().join("spec/features.yaml");
    fs::write(
        &feature,
        format!("{}\n", fs::read_to_string(&feature).unwrap()),
    )
    .unwrap();
    assert!(
        ProcessCommand::new("git")
            .args(["add", "spec/features.yaml"])
            .current_dir(temp.path())
            .status()
            .unwrap()
            .success()
    );

    fs::write(temp.path().join("mitase.yaml"), "not: [valid\n").unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "change"])
        .arg(temp.path())
        .arg("--staged")
        .assert()
        .success();
}

#[test]
fn staged_change_validation_rejects_invalid_index_content_and_invalid_options() {
    let temp = staged_validation_fixture();
    let config_path = temp.path().join("mitase.yaml");
    let original = fs::read_to_string(&config_path).unwrap();
    fs::write(&config_path, "not: [valid\n").unwrap();
    assert!(
        ProcessCommand::new("git")
            .args(["add", "mitase.yaml"])
            .current_dir(temp.path())
            .status()
            .unwrap()
            .success()
    );
    fs::write(&config_path, original).unwrap();

    Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "change"])
        .arg(temp.path())
        .arg("--staged")
        .assert()
        .failure();
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "workspace"])
        .arg(temp.path())
        .arg("--staged")
        .assert()
        .failure();
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["validate", "change"])
        .arg(temp.path())
        .args(["--staged", "--baseline", "parent"])
        .assert()
        .failure();
}

#[test]
fn init_bootstraps_minimal_workspace() {
    let temp = tempdir().unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .arg("init")
        .arg(temp.path())
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(temp.path().join("mitase.yaml")).unwrap(),
        "schema: mitase/config/v2\n"
    );
    assert!(temp.path().join("docs/mitase/.gitkeep").is_file());
}

#[test]
fn init_is_idempotent() {
    let temp = tempdir().unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .arg("init")
        .arg(temp.path())
        .assert()
        .success();
    let config_before = fs::read(temp.path().join("mitase.yaml")).unwrap();
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .arg("init")
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("already initialized"));
    assert_eq!(
        fs::read(temp.path().join("mitase.yaml")).unwrap(),
        config_before
    );
}

#[test]
fn init_supports_custom_spec_root() {
    let temp = tempdir().unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["init", "--spec-root", "spec/contracts"])
        .arg(temp.path())
        .assert()
        .success();
    let config = fs::read_to_string(temp.path().join("mitase.yaml")).unwrap();
    assert!(config.contains("spec_roots: [spec/contracts]"));
    assert!(temp.path().join("spec/contracts/.gitkeep").is_file());
    assert!(!temp.path().join("docs/mitase").exists());
}

#[test]
fn init_dry_run_writes_nothing() {
    let temp = tempdir().unwrap();
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["init", "--dry-run", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["data"]["status"], "planned");
    assert!(!temp.path().join("mitase.yaml").exists());
    assert!(!temp.path().join("docs/mitase").exists());
}

#[test]
fn init_json_uses_cli_v2_schema() {
    let temp = tempdir().unwrap();
    let output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["init", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["schema_version"], "mitase/cli/v2");
    assert_eq!(report["data"]["status"], "initialized");
    assert_eq!(report["data"]["spec_root"], "docs/mitase");
    assert_eq!(report["data"]["created"].as_array().unwrap().len(), 2);

    let again = Command::cargo_bin("mitase")
        .unwrap()
        .args(["init", "--format", "json"])
        .arg(temp.path())
        .output()
        .unwrap();
    assert!(again.status.success());
    let again: serde_json::Value = serde_json::from_slice(&again.stdout).unwrap();
    assert_eq!(again["schema_version"], "mitase/cli/v2");
    assert_eq!(again["data"]["status"], "already_initialized");
    assert!(again["data"]["created"].as_array().unwrap().is_empty());
}

#[test]
fn init_rejects_workspace_escape() {
    let temp = tempdir().unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .args(["init", "--spec-root", "../escape"])
        .arg(temp.path())
        .assert()
        .code(2);
    assert!(!temp.path().join("mitase.yaml").exists());
    assert!(!temp.path().parent().unwrap().join("escape").exists());
}

#[test]
fn init_does_not_generate_semantic_spec_documents() {
    let temp = tempdir().unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .arg("init")
        .arg(temp.path())
        .assert()
        .success();
    let mut files = Vec::new();
    collect_spec_yaml_files(&temp.path().join("docs/mitase"), &mut files);
    assert!(
        files.is_empty(),
        "init must not author specification documents"
    );
    assert!(!temp.path().join("src").exists());
    assert!(!temp.path().join("tests").exists());
}

#[test]
fn initialized_workspace_passes_check_after_commit() {
    let temp = tempdir().unwrap();
    Command::cargo_bin("mitase")
        .unwrap()
        .arg("init")
        .arg(temp.path())
        .assert()
        .success();
    initialize_fixture_git(temp.path());
    Command::cargo_bin("mitase")
        .unwrap()
        .arg("check")
        .arg(temp.path())
        .assert()
        .success();
}

#[test]
fn check_reports_quality_warnings_without_failing() {
    let temp = tempdir().unwrap();
    fs::write(
        temp.path().join("mitase.yaml"),
        "schema: mitase/config/v2\n",
    )
    .unwrap();
    let spec_dir = temp.path().join("docs/mitase");
    fs::create_dir_all(&spec_dir).unwrap();
    fs::write(
        spec_dir.join("philosophy.yaml"),
        "philosophies:\n  PHIL-DEMO-001:\n    statement: Each layer preserves meaning its neighbors do not express.\n    applies_to: [product]\n",
    )
    .unwrap();
    fs::write(
        spec_dir.join("policy.yaml"),
        "policies:\n  POL-DEMO-001:\n    description: Demo failures expose one generic response to every caller in every region.\n    statement: Demo failures expose one generic response to every caller in every region.\n    governed_by: [PHIL-DEMO-001#principle.default]\n    applies_to: [implementation]\n",
    )
    .unwrap();
    fs::write(
        spec_dir.join("requirement.yaml"),
        "requirements:\n  REQ-DEMO-001:\n    statement: Demo failures expose one generic response to every caller in every region.\n    governed_by: [POL-DEMO-001#rule.default]\n",
    )
    .unwrap();
    initialize_fixture_git(temp.path());

    let json_output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", ".", "--format", "json"])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert_eq!(
        json_output.status.code(),
        Some(0),
        "quality warnings must not fail check: {}",
        String::from_utf8_lossy(&json_output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&json_output.stdout).unwrap();
    let quality: Vec<&serde_json::Value> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| {
            diagnostic["code"]
                .as_str()
                .unwrap_or("")
                .starts_with("MITASE-QUALITY-")
        })
        .collect();
    assert_eq!(quality.len(), 2, "Q001 and Q005 fire: {quality:?}");
    let echo = quality
        .iter()
        .find(|diagnostic| diagnostic["code"] == "MITASE-QUALITY-001")
        .expect("layer echo fires");
    assert_eq!(echo["phase"], "graph");
    assert_eq!(echo["severity"], "warning");
    assert_eq!(echo["subject"]["value"], "REQ-DEMO-001#criterion.default");
    assert_eq!(echo["reference"]["value"], "POL-DEMO-001#rule.default");
    assert!(echo["related_spans"].as_array().unwrap().len() == 1);
    assert!(echo["evidence"].as_array().unwrap().len() == 3);
    assert!(
        echo["suggested_action"]
            .as_str()
            .unwrap_or("")
            .contains("Keep the local acceptance condition")
    );
    let redundant = quality
        .iter()
        .find(|diagnostic| diagnostic["code"] == "MITASE-QUALITY-005")
        .expect("redundant description fires");
    assert_eq!(redundant["severity"], "info");

    let text_output = Command::cargo_bin("mitase")
        .unwrap()
        .args(["check", "."])
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert_eq!(text_output.status.code(), Some(0));
    let text = String::from_utf8_lossy(&text_output.stdout);
    assert!(
        text.contains("MITASE-QUALITY-001"),
        "text shows Q001: {text}"
    );
    assert!(
        text.contains("MITASE-QUALITY-005"),
        "text shows Q005: {text}"
    );
}
