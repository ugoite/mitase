use mitase_validation::pr_context::{
    ChangeKind, DisplayReason, PrContextReport, PrGateFinding, ProfileProofChange,
    ProfileProofState,
};
use std::collections::BTreeSet;

pub(crate) fn changed_paths(
    repo: &std::path::Path,
    base: &str,
    head: &str,
) -> anyhow::Result<Vec<mitase_validation::pr_context::ChangedPath>> {
    let output = std::process::Command::new("git")
        .args(["diff", "--name-status", "-M", "-z", base, head, "--"])
        .current_dir(repo)
        .output()?;
    if !output.status.success() {
        anyhow::bail!(
            "git diff failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let fields = output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    let mut changes = Vec::new();
    let mut index = 0;
    while index < fields.len() {
        let status = String::from_utf8_lossy(fields[index]).to_string();
        index += 1;
        let status_char = status.chars().next().unwrap_or('?');
        let path = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace('\\', "/");
        if matches!(status_char, 'R' | 'C') && index + 1 < fields.len() {
            let old_path = path(fields[index]);
            let new_path = path(fields[index + 1]);
            index += 2;
            changes.push(mitase_validation::pr_context::ChangedPath {
                path: new_path,
                old_path: Some(old_path),
                status: ChangeKind::Renamed,
            });
        } else if index < fields.len() {
            let path = path(fields[index]);
            index += 1;
            let status = match status_char {
                'A' => ChangeKind::Added,
                'D' => ChangeKind::Deleted,
                'M' | 'T' => ChangeKind::Modified,
                _ => ChangeKind::Unknown,
            };
            changes.push(mitase_validation::pr_context::ChangedPath {
                path,
                old_path: None,
                status,
            });
        }
    }
    Ok(changes)
}

pub(crate) fn render_markdown(report: &PrContextReport) -> String {
    let mut out = String::new();
    out.push_str("# PR Context Report\n\n");
    out.push_str(&format!(
        "Base: `{}`  \nHead: `{}`  \nInventory profile: `{}`\n\n",
        report.revision.base_sha, report.revision.head_sha, report.revision.inventory_profile
    ));
    if let Some(gate) = &report.gate {
        out.push_str("## PR Gate\n\n");
        out.push_str(&format!("Outcome: **{}**\n\n", gate.outcome.as_str()));
        gate_section(&mut out, "Regressions", &gate.regressions, &[]);
        gate_section(
            &mut out,
            "Review Required",
            &gate.review_required,
            &report.profile_proof_changes,
        );
        gate_section(&mut out, "Incomplete Comparison", &gate.incomplete, &[]);
    }
    out.push_str("## Change Summary\n\n");
    if report.changed_artifacts.is_empty() {
        out.push_str("No changed artifacts.\n\n");
    }
    for item in &report.changed_artifacts {
        let label = item
            .symbol
            .as_deref()
            .map(|s| format!(" `{s}`"))
            .unwrap_or_default();
        out.push_str(&format!("- `{}`{} — {:?}\n", item.path, label, item.status));
        if let Some(old) = &item.old_path {
            out.push_str(&format!("  - Previous path or identity: `{old}`\n"));
        }
        if let Some(identity) = &item.base_identity {
            out.push_str(&format!("  - Base identity: `{identity}`\n"));
        }
        if let Some(identity) = &item.head_identity {
            out.push_str(&format!("  - Head identity: `{identity}`\n"));
        }
        out.push_str(&format!("  - Binding: {}\n", item.binding_state));
    }
    section(&mut out, "Direct Impact", report, DisplayReason::Direct);
    section(
        &mut out,
        "Upstream Specifications",
        report,
        DisplayReason::Upstream,
    );
    section(&mut out, "Always Review", report, DisplayReason::Always);
    out.push_str("## Verification Evidence\n\n");
    if report.verification_evidence.is_empty() {
        out.push_str("No verification claims were found for affected criteria.\n\n");
    }
    for item in &report.verification_evidence {
        let assessment_label = |assessment: &Option<mitase_validation::VerificationAssessment>| {
            assessment.as_ref().map_or_else(
                || "missing".to_owned(),
                |assessment| format!("{:?} ({:?})", assessment.status, assessment.reason),
            )
        };
        out.push_str(&format!(
            "- Profile `{}` — Criterion `{}` — claim `{}`: base `{}`, head `{}`{}\n",
            item.profile,
            item.criterion,
            serde_json::to_string(&item.claim).unwrap_or_default(),
            assessment_label(&item.base_assessment),
            assessment_label(&item.head_assessment),
            if item.evidence_lost {
                " (**evidence lost**)"
            } else {
                ""
            }
        ));
    }
    out.push_str("\n> A valid declaration describes resolvable evidence; it does not mean a test ran or passed.\n\n");
    out.push_str("## Inventory Profiles\n\n");
    if report.inventory_profiles.is_empty() {
        out.push_str("No configured inventory profiles were available for comparison.\n\n");
    }
    for comparison in &report.inventory_profiles {
        let summary = |assessment: &Option<mitase_validation::InventoryProfileAssessment>,
                       side: &str| {
            assessment.as_ref().map_or_else(
                || {
                    if side == "base" && report.semantic_base.status != "complete" {
                        "unavailable".to_owned()
                    } else {
                        "not configured".to_owned()
                    }
                },
                |assessment| format!("{:?}", assessment.completeness),
            )
        };
        out.push_str(&format!(
            "- `{}` — base `{}`, head `{}`\n",
            comparison.profile,
            summary(&comparison.base, "base"),
            summary(&comparison.head, "head")
        ));
        for (side, assessment) in [("base", &comparison.base), ("head", &comparison.head)] {
            if let Some(assessment) = assessment {
                for scope in &assessment.scopes {
                    out.push_str(&format!(
                        "  - {side} `{}` scope `{}`: `{:?}`\n",
                        scope.provider,
                        scope.scope.as_path().display(),
                        scope.status
                    ));
                }
                if let Some(error) = &assessment.error {
                    out.push_str(&format!("  - {side} inventory error: {error}\n"));
                }
            }
        }
    }
    out.push('\n');
    out.push_str("## Profile Proof Changes\n\n");
    if report.profile_proof_changes.is_empty() {
        out.push_str("No configured-profile Proof state changed.\n\n");
    }
    for change in &report.profile_proof_changes {
        out.push_str(&format!(
            "- Profile `{}` — Criterion `{}`: `{:?}` → `{:?}`{}{}\n",
            change.profile,
            change.criterion,
            change.before,
            change.after,
            if change.proof_identities_changed {
                " (canonical Proof boundary or owner identities changed)"
            } else {
                ""
            },
            if change.regression {
                " (**Proof regression**)"
            } else {
                ""
            }
        ));
    }
    out.push_str("## Native Test Audit Changes\n\n");
    if report.native_test_audit_changes.is_empty() {
        out.push_str("No active native-test audit assignments changed.\n\n");
    }
    for change in &report.native_test_audit_changes {
        let identity = serde_json::to_string(&change.identity).unwrap_or_default();
        let before = serde_json::to_string(&change.before).unwrap_or_default();
        let after = serde_json::to_string(&change.after).unwrap_or_default();
        out.push_str(&format!(
            "- Profile `{}` — native test {identity}: {before} → {after}\n",
            change.profile
        ));
    }
    out.push('\n');
    if report.profile_proof_changes.iter().any(|change| {
        matches!(
            change.after,
            ProfileProofState::IncompleteInventory | ProfileProofState::Unknown
        )
    }) {
        out.push_str("\n> Incomplete inventory is unknown evidence; it does not prove that an artifact or test is absent.\n\n");
    } else {
        out.push('\n');
    }
    out.push_str("## Effective Scope Changes\n\n");
    if report.scope_changes.is_empty() {
        out.push_str("No effective validation scope or gate changes were identified.\n\n");
    }
    for change in &report.scope_changes {
        let profile = change
            .profile
            .as_deref()
            .map(|profile| format!(" in profile `{profile}`"))
            .unwrap_or_default();
        out.push_str(&format!(
            "- `{}`{} `{}`: `{}` → `{}` ({:?})\n",
            change.kind,
            profile,
            change.subject,
            change.before.as_deref().unwrap_or("∅"),
            change.after.as_deref().unwrap_or("∅"),
            change.impact
        ));
    }
    out.push('\n');
    out.push_str("## Evidence Gaps\n\n");
    if report.evidence_gaps.is_empty() {
        out.push_str("No evidence gaps were identified.\n");
    }
    for gap in &report.evidence_gaps {
        let target = gap
            .path
            .as_deref()
            .or(gap.id.as_deref())
            .unwrap_or("repository");
        out.push_str(&format!(
            "- **{}** `{}` — {}\n",
            gap.kind, target, gap.message
        ));
    }
    out
}

fn gate_section(
    out: &mut String,
    title: &str,
    findings: &[PrGateFinding],
    proof_changes: &[ProfileProofChange],
) {
    out.push_str(&format!("### {title}\n\n"));
    if findings.is_empty() {
        out.push_str("None.\n\n");
        return;
    }
    for finding in findings {
        let profile = finding
            .profile
            .as_deref()
            .map(|profile| format!(" in profile `{profile}`"))
            .unwrap_or_default();
        out.push_str(&format!(
            "- `{}`{} `{}` — {}\n",
            finding.code, profile, finding.subject, finding.message
        ));
        if finding.code == "implementation-identities-changed"
            && let Some(change) = proof_changes.iter().find(|change| {
                finding.profile.as_ref() == Some(&change.profile)
                    && finding.subject == change.criterion
            })
            && let (Some(before), Some(after)) = (
                &change.before_implementations,
                &change.after_implementations,
            )
        {
            let before = before.iter().collect::<BTreeSet<_>>();
            let after = after.iter().collect::<BTreeSet<_>>();
            for (label, identities) in [
                ("Removed", before.difference(&after)),
                ("Added", after.difference(&before)),
            ] {
                for identity in identities {
                    let ticks = identity
                        .split(|ch| ch != '`')
                        .map(str::len)
                        .max()
                        .unwrap_or(0);
                    let fence = "`".repeat(ticks + 1);
                    let identity = identity.replace(['\r', '\n'], " ");
                    out.push_str(&format!("  - {label} {fence} {identity} {fence}\n"));
                }
            }
        }
    }
    out.push('\n');
}

fn section(out: &mut String, title: &str, report: &PrContextReport, reason: DisplayReason) {
    out.push_str(&format!("## {title}\n\n"));
    let selected = report
        .related_specifications
        .iter()
        .filter(|item| item.reasons.contains(&reason))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        out.push_str("None.\n\n");
        return;
    }
    for item in selected {
        out.push_str(&format!(
            "- **{}** `{}` — {}\n",
            item.title, item.id, item.kind
        ));
        for evidence in &item.evidence {
            if evidence
                .relation
                .first()
                .is_some_and(|first| first.starts_with("review:"))
                && reason != DisplayReason::Always
            {
                continue;
            }
            if reason == DisplayReason::Always && evidence.rule_id.is_none() {
                continue;
            }
            out.push_str(&format!("  - via `{}`", evidence.changed_path));
            if !evidence.relation.is_empty() {
                out.push_str(&format!(" → {}", evidence.relation.join(" → ")));
            }
            if let Some(rule) = &evidence.rule_id {
                out.push_str(&format!(" (rule `{rule}`)"));
            }
            out.push('\n');
        }
    }
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use mitase_validation::pr_context::{PrContextReport, RevisionContext};

    #[test]
    fn gate_markdown_lists_only_changed_implementation_identities() {
        let finding = PrGateFinding {
            code: "implementation-identities-changed".into(),
            profile: Some("default".into()),
            subject: "REQ-TEST-001#criterion.default".into(),
            message: "resolved implementation identities changed".into(),
        };
        let change = ProfileProofChange {
            profile: "default".into(),
            criterion: finding.subject.clone(),
            before: ProfileProofState::Owned,
            after: ProfileProofState::Owned,
            regression: false,
            proof_identities_changed: false,
            before_implementations: Some(vec!["shared".into(), "old`identity".into()]),
            after_implementations: Some(vec!["shared".into(), "replacement".into()]),
            before_proofs: None,
            after_proofs: None,
        };
        let mut output = String::new();
        gate_section(&mut output, "Review Required", &[finding], &[change]);
        assert!(output.contains("  - Removed `` old`identity ``\n"));
        assert!(output.contains("  - Added ` replacement `\n"));
        assert!(!output.contains("shared"));
    }

    #[test]
    fn markdown_sections_are_rendered_from_typed_report() {
        let mut report = PrContextReport {
            contract_version: "mitase/pr-context-report/v7".into(),
            semantic_base: mitase_validation::pr_context::SemanticBase {
                status: "complete".into(),
                reason: None,
            },
            revision: RevisionContext {
                base_sha: "base".into(),
                head_sha: "head".into(),
                inventory_profile: "default".into(),
            },
            changed_artifacts: vec![],
            related_specifications: vec![],
            verification_evidence: vec![],
            inventory_profiles: vec![],
            profile_proof_changes: vec![],
            native_test_audit_changes: vec![mitase_validation::pr_context::NativeTestAuditChange {
                profile: "default".into(),
                identity: "rust:tests/proof.rs::test::proof`name".into(),
                before: None,
                after: Some(mitase_validation::NativeTestAuditAssignment {
                    group: "regressions".into(),
                    role: "regression".into(),
                    proof: None,
                    rationale: "Protects the parser boundary.".into(),
                }),
            }],
            scope_changes: vec![],
            evidence_gaps: vec![],
            gate: None,
        };
        assert!(report.head_inventory_is_partial());
        report
            .inventory_profiles
            .push(mitase_validation::pr_context::ProfileInventoryComparison {
                profile: "default".into(),
                base: None,
                head: Some(mitase_validation::InventoryProfileAssessment {
                    profile: "default".into(),
                    completeness: mitase_validation::InventoryCompleteness::Complete,
                    error: None,
                    scopes: vec![],
                }),
            });
        assert!(!report.head_inventory_is_partial());
        report.inventory_profiles[0]
            .head
            .as_mut()
            .unwrap()
            .completeness = mitase_validation::InventoryCompleteness::Partial;
        assert!(report.head_inventory_is_partial());
        let markdown = render_markdown(&report);
        for heading in [
            "Change Summary",
            "Direct Impact",
            "Upstream Specifications",
            "Always Review",
            "Verification Evidence",
            "Inventory Profiles",
            "Profile Proof Changes",
            "Native Test Audit Changes",
            "Effective Scope Changes",
            "Evidence Gaps",
        ] {
            assert!(markdown.contains(&format!("## {heading}")));
        }
        assert!(markdown.contains("\"rust:tests/proof.rs::test::proof`name\""));
        assert!(markdown.contains("\"role\":\"regression\""));
    }
}
