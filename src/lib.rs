#![forbid(unsafe_code)]
pub mod facet_projection;
pub mod init;
mod lsp;
pub mod output;
mod pr_context;
pub mod query;
mod render;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use mitase_authoring::{AuthoringDocument, NormalizationContract};
use mitase_diagnostics::{Diagnostic, ValidationPhase, ValidationResult};
use mitase_inventory::{ExternalTestInventory, MAX_EXTERNAL_TEST_INVENTORY_BYTES};
use mitase_project_model::{
    ChangeBaseline, EffectiveProjectConfig, GitRef, is_legacy_config_source,
};
use mitase_spec_model::RepoPath;
use mitase_validation::{
    ChangeStatus, ChangedFile, ChangedRange, ValidationContext, WorkspaceProfileEvaluation,
    WorkspaceValidationResult, validate,
};
use mitase_workspace::{
    FrontendDiagnostic, FrontendDiagnosticError, FrontendSeverity, SpecWorkspace,
};
use output::OutputFormat as Format;
use render::{CompactRenderer, HumanRenderer};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};

struct ValidationInputs {
    changed_files: Option<Vec<ChangedFile>>,
    reported_changed_files: Option<Vec<ChangedFile>>,
    change_base_revision: Option<String>,
    change_scope: Option<String>,
}

const JSON_SCHEMA_VERSION: &str = "mitase/cli/v2";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum AssessmentStatus {
    Complete,
    Partial,
    Unavailable,
}

#[derive(Serialize)]
struct JsonResponse {
    schema_version: &'static str,
    operation: String,
    status: AssessmentStatus,
    data: Value,
    diagnostics: Value,
}

fn print_json<T: Serialize>(operation: &str, status: AssessmentStatus, value: &T) -> Result<()> {
    let mut data = serde_json::to_value(value)?;
    let diagnostics = data
        .as_object_mut()
        .and_then(|object| object.remove("diagnostics"))
        .unwrap_or_else(|| json!([]));
    println!(
        "{}",
        serde_json::to_string_pretty(&JsonResponse {
            schema_version: JSON_SCHEMA_VERSION,
            operation: operation.to_owned(),
            status,
            data,
            diagnostics,
        })?
    );
    Ok(())
}

fn print_cli_diagnostic(operation: &str, code: &str, message: &str) -> Result<()> {
    #[derive(Serialize)]
    struct Failure {
        diagnostics: Vec<Diagnostic>,
    }
    print_json(
        operation,
        AssessmentStatus::Unavailable,
        &Failure {
            diagnostics: vec![Diagnostic::error(code, message, "workspace")],
        },
    )
}

fn assessment_status(index: &mitase_workspace::SpecIndex) -> AssessmentStatus {
    if index.assessment_is_partial() {
        AssessmentStatus::Partial
    } else {
        AssessmentStatus::Complete
    }
}

fn profile_assessment_status(result: &WorkspaceValidationResult) -> AssessmentStatus {
    if result.is_partial() {
        AssessmentStatus::Partial
    } else {
        AssessmentStatus::Complete
    }
}

fn evaluation_assessment_status(evaluation: &WorkspaceProfileEvaluation) -> AssessmentStatus {
    if evaluation.profiles.is_empty()
        || evaluation
            .profiles
            .iter()
            .all(|profile| profile.index.is_none())
    {
        AssessmentStatus::Unavailable
    } else if evaluation.profiles.iter().any(|profile| {
        profile.inventory.completeness != mitase_validation::InventoryCompleteness::Complete
    }) {
        AssessmentStatus::Partial
    } else {
        AssessmentStatus::Complete
    }
}

#[derive(Debug, Parser)]
#[command(name="mitase", version=env!("MITASE_GIT_VERSION"), about="Exact specification validation")]
struct Cli {
    #[command(subcommand)]
    command: CommandKind,
}
#[derive(Debug, Subcommand)]
enum CommandKind {
    Check(CheckArgs),
    Validate(ValidateArgs),
    Config(ConfigArgs),
    Init(InitArgs),
    Normalize(NormalizeArgs),
    Query(QueryArgs),
    Show(ShowArgs),
    List(ListArgs),
    Report(ReportArgs),
    Lsp,
}
#[derive(Debug, Args)]
struct CheckArgs {
    #[arg(default_value = ".")]
    workspace: PathBuf,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Debug, Args)]
struct ConfigArgs {
    #[command(subcommand)]
    command: ConfigCommand,
}
#[derive(Debug, Subcommand)]
enum ConfigCommand {
    Effective(ConfigEffectiveArgs),
}
#[derive(Debug, Args)]
struct ConfigEffectiveArgs {
    #[arg(default_value = ".")]
    workspace: PathBuf,
    #[arg(long, value_enum, default_value = "yaml")]
    format: ConfigFormat,
}
#[derive(Debug, Args)]
struct InitArgs {
    /// Workspace directory to initialize.
    #[arg(default_value = ".")]
    workspace: PathBuf,
    /// Specification root directory, relative to the workspace.
    #[arg(long)]
    spec_root: Option<PathBuf>,
    /// Show the planned files without writing anything.
    #[arg(long)]
    dry_run: bool,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Debug, Args)]
struct NormalizeArgs {
    /// An authoring v3 document to inspect without writing it.
    source: PathBuf,
    /// Normalization is deliberately read-only; output is written only to stdout.
    #[arg(long)]
    stdout: bool,
    #[arg(long, value_enum, default_value = "yaml")]
    format: NormalizeFormat,
}
#[derive(Debug, Args)]
struct QueryArgs {
    /// A specification ID, anchor, or exact bound target reference.
    source: String,
    #[arg(long)]
    relation: Option<String>,
    #[arg(default_value = ".")]
    workspace: PathBuf,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Debug, Args)]
struct ShowArgs {
    id: String,
    #[arg(default_value = ".")]
    workspace: PathBuf,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Debug, Args)]
struct ListArgs {
    #[arg(default_value = ".")]
    workspace: PathBuf,
    #[arg(long, value_enum)]
    kind: Option<query::SpecKind>,
    #[arg(long, value_enum)]
    status: Option<query::StatusFilter>,
    #[arg(long)]
    namespace: Option<String>,
    #[arg(long)]
    category: Option<String>,
    #[arg(long)]
    unverified_criteria: bool,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Debug, Args)]
struct ReportArgs {
    #[command(subcommand)]
    command: ReportCommand,
}
#[derive(Debug, Subcommand)]
enum ReportCommand {
    /// Emit the resolved semantic graph for editor and machine clients.
    Graph {
        #[arg(default_value = ".")]
        workspace: PathBuf,
    },
    Pr {
        #[arg(long)]
        base: String,
        #[arg(long)]
        head: String,
        #[arg(default_value = ".")]
        workspace: PathBuf,
        #[arg(long, value_enum, default_value = "json")]
        format: ReportFormat,
        /// Fail on proven validation-scope regressions or incomplete comparison evidence.
        #[arg(long)]
        gate: bool,
    },
    Facets {
        /// A feature ID (FEAT-*) or requirement criterion anchor (REQ-*#criterion.*).
        source: String,
        #[arg(default_value = ".")]
        workspace: PathBuf,
        #[arg(long, value_enum, default_value = "json")]
        format: ReportFormat,
    },
}
#[derive(Debug, Clone, Copy, ValueEnum)]
enum ReportFormat {
    Json,
    Markdown,
}
#[derive(Debug, Args)]
struct ValidateArgs {
    #[command(subcommand)]
    command: ValidateCommand,
}
#[derive(Debug, Subcommand)]
enum ValidateCommand {
    Workspace(ValidateOptions),
    Change(ValidateOptions),
}
#[derive(Debug, Args)]
struct ValidateOptions {
    #[arg(default_value = ".")]
    workspace: PathBuf,
    #[arg(long)]
    range: Option<String>,
    #[arg(long)]
    baseline: Option<String>,
    #[arg(long)]
    staged: bool,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
enum ConfigFormat {
    Yaml,
    Json,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
enum NormalizeFormat {
    Yaml,
    Json,
}

pub fn run() -> Result<i32> {
    match Cli::parse().command {
        CommandKind::Check(args) => run_check(args),
        CommandKind::Validate(args) => run_validate(args),
        CommandKind::Config(args) => run_config(args),
        CommandKind::Init(args) => run_init(args),
        CommandKind::Normalize(args) => run_normalize(args),
        CommandKind::Query(args) => run_query(args),
        CommandKind::Show(args) => run_show(args),
        CommandKind::List(args) => run_list(args),
        CommandKind::Report(args) => run_report(args),
        CommandKind::Lsp => {
            lsp::run_lsp_server()?;
            Ok(0)
        }
    }
}
fn run_config(args: ConfigArgs) -> Result<i32> {
    let ConfigCommand::Effective(args) = args.command;
    let root = config_root(&args.workspace)?;
    let config_path = root.join("mitase.yaml");
    let source = fs::read_to_string(&config_path)
        .with_context(|| format!("read {}", config_path.display()))?;
    let effective = EffectiveProjectConfig::from_source(&root, &source)
        .map_err(|error| anyhow::anyhow!("parse mitase/config/v2: {error}"))?;
    match args.format {
        ConfigFormat::Yaml => print!("{}", serde_yaml::to_string(&effective)?),
        ConfigFormat::Json => {
            print_json("config effective", AssessmentStatus::Complete, &effective)?
        }
    }
    Ok(0)
}

fn run_report(args: ReportArgs) -> Result<i32> {
    match args.command {
        ReportCommand::Graph { workspace } => run_report_graph(&workspace),
        ReportCommand::Pr {
            base,
            head,
            workspace,
            format,
            gate,
        } => run_report_pr(&base, &head, &workspace, format, gate),
        ReportCommand::Facets {
            source,
            workspace,
            format,
        } => run_report_facets(&source, &workspace, format),
    }
}

fn run_report_graph(workspace: &Path) -> Result<i32> {
    let Some(workspace) = load_workspace_or_report(workspace, Format::Json, "report graph")? else {
        return Ok(1);
    };
    let evaluation = WorkspaceProfileEvaluation::build(&workspace);
    let snapshot_id = revision(&workspace.root)?;
    let report = query::graph(&evaluation, &snapshot_id);
    print_json(
        "report graph",
        evaluation_assessment_status(&evaluation),
        &report,
    )?;
    Ok(0)
}

fn run_report_facets(source: &str, workspace: &Path, format: ReportFormat) -> Result<i32> {
    let loader_format = match format {
        ReportFormat::Json => Format::Json,
        ReportFormat::Markdown => Format::Text,
    };
    let Some(workspace) = load_workspace_or_report(workspace, loader_format, "report facets")?
    else {
        return Ok(1);
    };
    let index = workspace.index()?;
    let report = match facet_projection::build_facet_projection(&workspace, &index, source) {
        Ok(report) => report,
        Err(error) if matches!(format, ReportFormat::Json) => {
            let message = error.to_string();
            if message.starts_with("facet projection source ") {
                print_cli_diagnostic("report facets", "MITASE-CLI-001", &message)?;
                return Ok(1);
            }
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    match format {
        ReportFormat::Json => print_json("report facets", assessment_status(&index), &report)?,
        ReportFormat::Markdown => print!("{}", facet_projection::render_markdown(&report)),
    }
    Ok(0)
}

fn run_report_pr(
    base: &str,
    head: &str,
    workspace: &Path,
    format: ReportFormat,
    gate: bool,
) -> Result<i32> {
    let repo = git_output(workspace, &["rev-parse", "--show-toplevel"])?;
    let repo = PathBuf::from(String::from_utf8(repo)?.trim());
    let base_sha = resolve_commit(&repo, base)?;
    let head_sha = resolve_commit(&repo, head)?;
    let base_snapshot = snapshot_commit(&repo, &base_sha)?;
    let head_snapshot = snapshot_commit(&repo, &head_sha)?;
    let base_config_root = config_root(base_snapshot.path())?;
    let base_config = fs::read_to_string(base_config_root.join("mitase.yaml"))?;
    let base_legacy = is_legacy_config_source(&base_config);
    let external_test_inventory = load_external_test_inventory(&repo)?;
    let base_workspace = if base_legacy {
        None
    } else {
        Some(SpecWorkspace::load_with_test_inventory(
            base_snapshot.path(),
            external_test_inventory.clone(),
            Some(base_sha.clone()),
        )?)
    };
    let head_workspace = SpecWorkspace::load_with_test_inventory(
        head_snapshot.path(),
        external_test_inventory,
        Some(head_sha.clone()),
    )?;
    let head_index = head_workspace.index()?;
    let base_index = base_workspace
        .as_ref()
        .map(SpecWorkspace::index)
        .transpose()?;
    let changes = pr_context::changed_paths(&repo, &base_sha, &head_sha)?;
    let semantic_changes = base_index.as_ref().map_or_else(Vec::new, |base_index| {
        mitase_inventory::semantic_diff(&base_index.artifact_units, &head_index.artifact_units)
    });
    let mut report = mitase_validation::pr_context::build_pr_context_report(
        base_workspace
            .as_ref()
            .zip(base_index.as_ref())
            .map(
                |(workspace, index)| mitase_validation::pr_context::PrContextSide {
                    revision: &base_sha,
                    workspace,
                    index,
                },
            ),
        &base_sha,
        mitase_validation::pr_context::PrContextSide {
            revision: &head_sha,
            workspace: &head_workspace,
            index: &head_index,
        },
        &changes,
        &semantic_changes,
        base_legacy.then_some(
            "base uses a pre-v1 Mitase config; semantic changes from that snapshot are unavailable",
        ),
    );
    if gate {
        report.gate = Some(mitase_validation::pr_context::assess_pr_gate(&report));
    }
    match format {
        ReportFormat::Json => print_json(
            "report pr",
            if base_legacy || report.inventory_comparison_is_partial() {
                AssessmentStatus::Partial
            } else {
                AssessmentStatus::Complete
            },
            &report,
        )?,
        ReportFormat::Markdown => print!("{}", pr_context::render_markdown(&report)),
    }
    Ok(
        if report
            .gate
            .as_ref()
            .is_some_and(|gate| gate.outcome != mitase_validation::pr_context::PrGateOutcome::Pass)
        {
            1
        } else {
            0
        },
    )
}

fn resolve_commit(repo: &Path, revision: &str) -> Result<String> {
    let expression = format!("{revision}^{{commit}}");
    let output = git_output(
        repo,
        &["rev-parse", "--verify", "--end-of-options", &expression],
    )?;
    Ok(String::from_utf8(output)?.trim().to_owned())
}

fn snapshot_commit(repo: &Path, revision: &str) -> Result<tempfile::TempDir> {
    let snapshot = tempfile::tempdir().context("create commit snapshot directory")?;
    let archive_file = tempfile::NamedTempFile::new().context("create commit archive file")?;
    let archive = Command::new("git")
        .args(["archive", "--format=tar", revision])
        .current_dir(repo)
        .stdout(archive_file.reopen()?)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .context("start git archive for commit snapshot")?;
    let archive_result = archive.wait_with_output()?;
    if !archive_result.status.success() {
        bail!(
            "git archive failed: {}",
            String::from_utf8_lossy(&archive_result.stderr)
        );
    }
    let unpack_result = Command::new("tar")
        .args(["-xf"])
        .arg(archive_file.path())
        .args(["-C"])
        .arg(snapshot.path())
        .output()
        .context("unpack commit snapshot")?;
    if !unpack_result.status.success() {
        bail!(
            "tar failed to unpack commit snapshot: {}",
            String::from_utf8_lossy(&unpack_result.stderr)
        );
    }
    Ok(snapshot)
}

fn git_output(repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .context("run git")?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(output.stdout)
}
fn run_init(args: InitArgs) -> Result<i32> {
    let plan = init::plan_init(&args.workspace, args.spec_root.as_deref(), args.dry_run)?;
    if !args.dry_run {
        init::apply_init(&plan)?;
    }
    let report = plan.report();
    match args.format {
        Format::Json => print_json("init", AssessmentStatus::Complete, &report)?,
        Format::Compact => println!(
            "init | status={} | created={}",
            report.status,
            report.created.len()
        ),
        Format::Text => print!("{}", render_init_text(&report)),
    }
    Ok(0)
}

fn render_init_text(report: &init::InitReport) -> String {
    let mut out = String::new();
    match report.status {
        init::InitStatus::Planned => {
            out.push_str(&format!(
                "Planned Mitase initialization in {}\n",
                report.workspace
            ));
            if report.created.is_empty() {
                out.push_str("Nothing to create.\n");
            } else {
                out.push_str("Would create:\n");
                for path in &report.created {
                    out.push_str(&format!("  {path}\n"));
                }
            }
            out.push_str("Dry run; nothing was written.\n");
        }
        init::InitStatus::AlreadyInitialized => {
            out.push_str(&format!(
                "Mitase is already initialized in {}\n",
                report.workspace
            ));
            if !report.created.is_empty() {
                out.push_str("Created:\n");
                for path in &report.created {
                    out.push_str(&format!("  {path}\n"));
                }
            }
        }
        init::InitStatus::Initialized => {
            out.push_str(&format!("Initialized Mitase in {}\n", report.workspace));
            out.push_str("Created:\n");
            for path in &report.created {
                out.push_str(&format!("  {path}\n"));
            }
            out.push_str("Mitase did not create specification meaning or implementation files.\n");
            out.push_str("Next:\n");
            out.push_str("  1. Run `mitase check .`\n");
            out.push_str(&format!(
                "  2. Add your first Requirement under {}/\n",
                report.spec_root
            ));
            out.push_str("  3. Run `mitase check .` again\n");
        }
    }
    out
}

fn run_normalize(args: NormalizeArgs) -> Result<i32> {
    if !args.stdout {
        bail!("normalization is read-only; pass --stdout to write the result to stdout");
    }
    let source = fs::read_to_string(&args.source)
        .with_context(|| format!("read normalization source {}", args.source.display()))?;
    let authoring = AuthoringDocument::parse(&source).map_err(|error| {
        anyhow::anyhow!(
            "normalization failed for {}: {error}",
            args.source.display()
        )
    })?;
    let normalized = authoring.normalize().map_err(|error| {
        anyhow::anyhow!(
            "normalization failed for {}: {error}",
            args.source.display()
        )
    })?;
    let contract = NormalizationContract::from(normalized);
    match args.format {
        NormalizeFormat::Yaml => print!("{}", serde_yaml::to_string(&contract)?),
        NormalizeFormat::Json => print_json("normalize", AssessmentStatus::Complete, &contract)?,
    }
    Ok(0)
}

fn config_root(start: &Path) -> Result<PathBuf> {
    let mut current = if start.is_file() {
        start.parent().unwrap_or(start).to_path_buf()
    } else {
        start.to_path_buf()
    };
    if current.is_relative() {
        current = std::env::current_dir()?.join(current);
    }
    loop {
        if current.join("mitase.yaml").is_file() {
            return Ok(current);
        }
        if !current.pop() {
            bail!("could not find mitase.yaml");
        }
    }
}
fn run_query(args: QueryArgs) -> Result<i32> {
    let Some(workspace) = load_workspace_or_report(args.workspace, args.format, "query")? else {
        return Ok(1);
    };
    let index = workspace.index()?;
    let result = match query::query(&workspace, &index, &args.source, args.relation.as_deref()) {
        Ok(result) => result,
        Err(error) if matches!(args.format, Format::Json) => {
            let message = error.to_string();
            if message.starts_with("query source ") {
                print_cli_diagnostic("query", "MITASE-CLI-001", &message)?;
                return Ok(1);
            }
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    match args.format {
        Format::Json => print_json("query", assessment_status(&index), &result)?,
        Format::Compact => print!("{}", query::render_query_compact_text(&result)),
        Format::Text => print!("{}", query::render_query_text(&result)),
    }
    Ok(0)
}
fn run_show(args: ShowArgs) -> Result<i32> {
    let Some(workspace) = load_workspace_or_report(args.workspace, args.format, "show")? else {
        return Ok(1);
    };
    let index = workspace.index()?;
    let result = match query::show(&workspace, &index, &args.id) {
        Ok(result) => result,
        Err(error) if matches!(args.format, Format::Json) => {
            let message = error.to_string();
            if message.starts_with("specification ") && message.ends_with(" was not found") {
                print_cli_diagnostic("show", "MITASE-CLI-001", &message)?;
                return Ok(1);
            }
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    match args.format {
        Format::Json => print_json("show", assessment_status(&index), &result)?,
        Format::Compact => print!("{}", query::render_show_compact_text(&result)),
        Format::Text => print!("{}", query::render_show_text(&result)),
    }
    Ok(0)
}
fn run_list(args: ListArgs) -> Result<i32> {
    let Some(workspace) = load_workspace_or_report(args.workspace, args.format, "list")? else {
        return Ok(1);
    };
    let index = workspace.index()?;
    let result = query::list(
        &workspace,
        &index,
        args.kind,
        args.status,
        args.namespace.as_deref(),
        args.category.as_deref(),
        args.unverified_criteria,
    );
    match args.format {
        Format::Json => print_json("list", assessment_status(&index), &result)?,
        Format::Compact => print!("{}", query::render_list_compact_text(&result)),
        Format::Text => print!("{}", query::render_list_text(&result)),
    }
    Ok(0)
}
fn run_check(args: CheckArgs) -> Result<i32> {
    let started = std::time::Instant::now();
    let Some(workspace) = load_workspace_or_report(args.workspace, args.format, "check")? else {
        return Ok(1);
    };
    let index = workspace.index()?;
    let revision = revision(&workspace.root)?;
    let context = ValidationContext {
        config: &workspace.config,
        workspace: &workspace,
        index: &index,
        changed_files: None,
        reported_changed_files: None,
        revision: Some(&revision),
        change_base_revision: None,
        baseline: None,
    };
    let mut result = validate(&context);
    result.diagnostics.splice(
        0..0,
        workspace
            .frontend_diagnostics
            .iter()
            .map(canonical_frontend_diagnostic),
    );
    render_validation_result(
        &result,
        args.format,
        "check",
        started.elapsed(),
        None,
        profile_assessment_status(&result),
    )?;
    Ok(if result.is_valid() { 0 } else { 1 })
}
fn run_validate(args: ValidateArgs) -> Result<i32> {
    let started = std::time::Instant::now();
    let (is_change, args) = match args.command {
        ValidateCommand::Workspace(args) => (false, args),
        ValidateCommand::Change(args) => (true, args),
    };
    let operation = if is_change {
        "validate change"
    } else {
        "validate workspace"
    };
    if args.staged {
        if !is_change {
            bail!("--staged is only supported by validate change");
        }
        if args.range.is_some() || args.baseline.is_some() {
            bail!("--staged cannot be combined with --range or --baseline");
        }
    }
    let staged_snapshot = args
        .staged
        .then(|| staged_workspace_snapshot(&args.workspace))
        .transpose()?;
    let workspace_path = staged_snapshot
        .as_ref()
        .map(|(_, path)| path)
        .unwrap_or(&args.workspace);
    let Some(workspace) = load_workspace_or_report(workspace_path, args.format, operation)? else {
        return Ok(1);
    };
    let index = workspace.index()?;
    // Every validation invocation gets one explicit revision. Changed-unit
    // probes use the same resolved baseline plus staged, working-tree, and
    // untracked changes below.
    let revision = Some(revision(&workspace.root)?);
    let validation_inputs = validation_inputs_for_cli(&workspace, &args)?;
    let baseline_revision = validation_inputs
        .change_base_revision
        .as_deref()
        .or(revision.as_deref());
    let baseline = if is_change {
        baseline_revision
            .map(|revision| {
                mitase_validation::load_workspace_at_revision(&workspace.root, revision)
            })
            .transpose()?
    } else {
        None
    };
    let context = ValidationContext {
        config: &workspace.config,
        workspace: &workspace,
        index: &index,
        changed_files: validation_inputs.changed_files.as_deref(),
        reported_changed_files: validation_inputs.reported_changed_files.as_deref(),
        revision: revision.as_deref(),
        change_base_revision: validation_inputs.change_base_revision.as_deref(),
        baseline: baseline.as_ref(),
    };
    let mut result = validate(&context);
    result.diagnostics.splice(
        0..0,
        workspace
            .frontend_diagnostics
            .iter()
            .map(canonical_frontend_diagnostic),
    );
    render_validation_result(
        &result,
        args.format,
        operation,
        started.elapsed(),
        if is_change {
            validation_inputs.change_scope.as_deref()
        } else {
            None
        },
        profile_assessment_status(&result),
    )?;
    Ok(if result.is_valid() { 0 } else { 1 })
}

fn render_validation_result(
    result: &WorkspaceValidationResult,
    format: Format,
    operation: &str,
    elapsed: std::time::Duration,
    scope: Option<&str>,
    status: AssessmentStatus,
) -> Result<()> {
    match format {
        Format::Json => print_json(operation, status, result)?,
        Format::Compact => {
            let diagnostics = ValidationResult {
                diagnostics: result.diagnostics.clone(),
            };
            print!(
                "{}",
                CompactRenderer::render_validation_result(&diagnostics, operation, elapsed, scope)
            );
        }
        Format::Text => {
            let renderer = HumanRenderer::new();
            let diagnostics = ValidationResult {
                diagnostics: result.diagnostics.clone(),
            };
            let rendered = match scope {
                Some(scope) => {
                    renderer.render_change_validation_result(&diagnostics, elapsed, scope)
                }
                None => renderer.render_validation_result(&diagnostics, operation, elapsed),
            };
            print!("{rendered}");
        }
    }
    Ok(())
}

fn load_workspace_or_report(
    path: impl AsRef<Path>,
    format: Format,
    operation: &str,
) -> Result<Option<SpecWorkspace>> {
    match load_workspace_with_external_test_inventory(path, None) {
        Ok(workspace) => Ok(Some(workspace)),
        Err(error) => {
            let Some(frontend) = error.downcast_ref::<FrontendDiagnosticError>() else {
                return Err(error);
            };
            let result = ValidationResult {
                diagnostics: vec![canonical_frontend_diagnostic(&frontend.diagnostic)],
            };
            match format {
                Format::Json => print_json(operation, AssessmentStatus::Unavailable, &result)?,
                Format::Compact => eprint!(
                    "{}",
                    CompactRenderer::render_validation_result(
                        &result,
                        "workspace",
                        std::time::Duration::ZERO,
                        None,
                    )
                ),
                Format::Text => eprint!(
                    "{}",
                    HumanRenderer::new_for_stderr().render_validation_result(
                        &result,
                        "workspace",
                        std::time::Duration::ZERO,
                    )
                ),
            }
            Ok(None)
        }
    }
}

/// All repository-facing surfaces load external runner facts through the same
/// workspace entry point. The path is an explicit ephemeral input supplied by
/// repository tooling; Mitase never launches the runner that produced it.
pub(crate) fn load_workspace_with_external_test_inventory(
    path: impl AsRef<Path>,
    revision_override: Option<String>,
) -> Result<SpecWorkspace> {
    let path = path.as_ref();
    let inventory = load_external_test_inventory(path)?;
    let revision =
        revision_override.or_else(|| inventory.as_ref().and_then(|_| revision(path).ok()));
    SpecWorkspace::load_with_test_inventory(path, inventory, revision)
}

fn load_external_test_inventory(repository_path: &Path) -> Result<Option<ExternalTestInventory>> {
    let Some(path) = std::env::var_os("MITASE_TEST_INVENTORY").map(PathBuf::from) else {
        return Ok(None);
    };
    let repository = git_output(repository_path, &["rev-parse", "--show-toplevel"])
        .ok()
        .and_then(|output| String::from_utf8(output).ok())
        .map(|path| PathBuf::from(path.trim()));
    if let Some(repository) = &repository {
        let evidence_path = path.canonicalize().unwrap_or_else(|_| path.clone());
        let repository = repository
            .canonicalize()
            .unwrap_or_else(|_| repository.clone());
        if evidence_path.starts_with(repository) {
            return Err(inventory_input_error(
                "external test inventory must live outside the repository checkout",
            )
            .into());
        }
    }
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .and_then(|file| {
            file.take((MAX_EXTERNAL_TEST_INVENTORY_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
        })
        .map_err(|error| {
            inventory_input_error(format!("could not read inventory file: {error}"))
        })?;
    ExternalTestInventory::parse(&bytes)
        .map(Some)
        .map_err(|error| inventory_input_error(error.to_string()).into())
}

fn inventory_input_error(message: impl Into<String>) -> FrontendDiagnosticError {
    FrontendDiagnosticError {
        diagnostic: FrontendDiagnostic {
            code: "MITASE-INVENTORY-001".into(),
            severity: FrontendSeverity::Error,
            message: format!("external test inventory is unavailable: {}", message.into()),
            path: "MITASE_TEST_INVENTORY".into(),
            line: None,
            column: None,
            end_line: None,
            end_column: None,
            label: None,
            candidates: vec![],
            help: Some("regenerate the inventory from the current repository snapshot and native runner configuration".into()),
        },
    }
}

pub(crate) fn canonical_frontend_diagnostic(frontend: &FrontendDiagnostic) -> Diagnostic {
    let mut diagnostic = match frontend.severity {
        FrontendSeverity::Error => {
            Diagnostic::error(&frontend.code, &frontend.message, frontend.path.clone())
        }
        FrontendSeverity::Warning => {
            Diagnostic::warning(&frontend.code, &frontend.message, frontend.path.clone())
        }
        FrontendSeverity::Info => {
            Diagnostic::info(&frontend.code, &frontend.message, frontend.path.clone())
        }
    };
    diagnostic.phase = ValidationPhase::Config;
    diagnostic.primary.line = frontend.line;
    diagnostic.primary.column = frontend.column;
    diagnostic.primary.end_line = frontend.end_line;
    diagnostic.primary.end_column = frontend.end_column;
    diagnostic.primary.label = frontend.label.clone();
    diagnostic.candidates = frontend.candidates.clone();
    diagnostic.help = frontend.help.clone();
    diagnostic
}

fn revision(root: &Path) -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()?;
    if !output.status.success() {
        bail!("git rev-parse HEAD failed");
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}

fn changed_files_for_validation(
    workspace: &SpecWorkspace,
    args: &ValidateOptions,
) -> Result<Option<Vec<ChangedFile>>> {
    if let Some(range) = &args.range {
        return Ok(Some(changed_files(&workspace.root, range)?));
    }
    if let Some(baseline) = &args.baseline {
        return Ok(Some(changed_files(
            &workspace.root,
            &range_from_baseline(&workspace.root, &parse_cli_baseline(baseline)?)?,
        )?));
    }
    if let Some(baseline) = &workspace.config.validation.changed.baseline {
        return Ok(Some(changed_files(
            &workspace.root,
            &range_from_baseline(&workspace.root, baseline)?,
        )?));
    }
    let baseline = default_change_baseline(workspace)?;
    Ok(Some(changed_files(&workspace.root, &baseline)?))
}

fn default_change_baseline(workspace: &SpecWorkspace) -> Result<String> {
    if let Some(baseline) = &workspace.config.validation.changed.baseline {
        return base_revision_from_baseline(workspace, baseline);
    }
    merge_base(&workspace.root, "origin/main")
        .or_else(|_| revision_parent(&workspace.root))
        .or_else(|_| revision(&workspace.root))
}

fn validation_inputs_for_cli(
    workspace: &SpecWorkspace,
    args: &ValidateOptions,
) -> Result<ValidationInputs> {
    if args.staged {
        return Ok(ValidationInputs {
            // Pre-commit needs to validate exactly what is staged without
            // turning unrelated staged implementation changes into a change
            // ownership review. The snapshot supplies the structural inputs;
            // pre-push and CI retain the diff-aware validation paths.
            changed_files: None,
            reported_changed_files: None,
            change_base_revision: None,
            change_scope: Some("staged changes · baseline: staged index".into()),
        });
    }
    let reported_changed_files = changed_files_for_validation(workspace, args)?;
    let change_base_revision = if let Some(range) = &args.range {
        Some(change_base_revision_for_range(workspace, range)?)
    } else if let Some(baseline) = &args.baseline {
        Some(base_revision_from_baseline(
            workspace,
            &parse_cli_baseline(baseline)?,
        )?)
    } else if let Some(baseline) = &workspace.config.validation.changed.baseline {
        Some(base_revision_from_baseline(workspace, baseline)?)
    } else {
        Some(default_change_baseline(workspace)?)
    };
    let change_scope = if let Some(range) = &args.range {
        format!(
            "range {range} · baseline: {}",
            change_base_revision.as_deref().unwrap_or("unresolved")
        )
    } else if let Some(baseline) = &args.baseline {
        format!(
            "baseline {} · resolved: {}",
            describe_change_baseline(&parse_cli_baseline(baseline)?),
            change_base_revision.as_deref().unwrap_or("unresolved")
        )
    } else if let Some(baseline) = &workspace.config.validation.changed.baseline {
        format!(
            "configured baseline {} · resolved: {}",
            describe_change_baseline(baseline),
            change_base_revision.as_deref().unwrap_or("unresolved")
        )
    } else {
        format!(
            "working tree changes · baseline: {} (default fallback chain)",
            change_base_revision.as_deref().unwrap_or("unresolved")
        )
    };
    Ok(ValidationInputs {
        changed_files: reported_changed_files,
        reported_changed_files: None,
        change_base_revision,
        change_scope: Some(change_scope),
    })
}

fn describe_change_baseline(baseline: &ChangeBaseline) -> String {
    match baseline {
        ChangeBaseline::Parent => "parent".into(),
        ChangeBaseline::MergeBase { against } => format!("merge-base:{}", against.0),
        ChangeBaseline::Revision { revision } => format!("revision:{}", revision.0),
    }
}

fn parse_cli_baseline(value: &str) -> Result<ChangeBaseline> {
    if value == "parent" {
        return Ok(ChangeBaseline::Parent);
    }
    if let Some(refname) = value.strip_prefix("merge-base:") {
        return Ok(ChangeBaseline::MergeBase {
            against: GitRef(refname.into()),
        });
    }
    if let Some(refname) = value.strip_prefix("revision:") {
        return Ok(ChangeBaseline::Revision {
            revision: GitRef(refname.into()),
        });
    }
    bail!("baseline must be parent, merge-base:<ref>, or revision:<ref>");
}

fn range_from_baseline(root: &Path, baseline: &ChangeBaseline) -> Result<String> {
    match baseline {
        ChangeBaseline::MergeBase { against } => Ok(merge_base(root, &against.0)
            .or_else(|_| revision_parent(root))
            .or_else(|_| revision(root))?),
        ChangeBaseline::Revision { revision } => Ok(revision.0.clone()),
        ChangeBaseline::Parent => Ok("HEAD^".into()),
    }
}

fn base_revision_from_baseline(
    workspace: &SpecWorkspace,
    baseline: &ChangeBaseline,
) -> Result<String> {
    match baseline {
        ChangeBaseline::MergeBase { against } => merge_base(&workspace.root, &against.0)
            .or_else(|_| revision_parent(&workspace.root))
            .or_else(|_| revision(&workspace.root)),
        ChangeBaseline::Revision { revision } => Ok(revision.0.clone()),
        ChangeBaseline::Parent => revision_parent(&workspace.root),
    }
}

fn change_base_revision_for_range(workspace: &SpecWorkspace, range: &str) -> Result<String> {
    if let Some((left, right)) = range.split_once("...") {
        let right = if right.is_empty() { "HEAD" } else { right };
        return merge_base_pair(&workspace.root, left, right);
    }
    if let Some((left, _)) = range.split_once("..") {
        return Ok(left.to_string());
    }
    Ok(range.to_string())
}

fn merge_base(root: &Path, against: &str) -> Result<String> {
    merge_base_pair(root, "HEAD", against)
}

fn merge_base_pair(root: &Path, left: &str, right: &str) -> Result<String> {
    let output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args(["merge-base", left, right])
        .output()?;
    if !output.status.success() {
        bail!("git merge-base {left} {right} failed");
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}

fn revision_parent(root: &Path) -> Result<String> {
    let output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args(["rev-parse", "HEAD^"])
        .output()?;
    if !output.status.success() {
        bail!("git rev-parse HEAD^ failed");
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}

fn staged_workspace_snapshot(workspace: &Path) -> Result<(tempfile::TempDir, PathBuf)> {
    let workspace = workspace
        .canonicalize()
        .with_context(|| format!("resolve workspace path {}", workspace.display()))?;
    let repo_root_output = Command::new("git")
        .args(["-C"])
        .arg(&workspace)
        .args(["rev-parse", "--show-toplevel"])
        .output()?;
    if !repo_root_output.status.success() {
        bail!("git rev-parse --show-toplevel failed");
    }
    let repo_root = PathBuf::from(String::from_utf8(repo_root_output.stdout)?.trim());
    let relative_workspace = workspace
        .strip_prefix(&repo_root)
        .with_context(|| format!("workspace {} is outside repository", workspace.display()))?;
    let git_dir_output = Command::new("git")
        .args(["-C"])
        .arg(&repo_root)
        .args(["rev-parse", "--absolute-git-dir"])
        .output()?;
    if !git_dir_output.status.success() {
        bail!("git rev-parse --absolute-git-dir failed");
    }
    let snapshot = tempfile::tempdir()?;
    let checkout_status = Command::new("git")
        .args(["-C"])
        .arg(&repo_root)
        .args(["checkout-index", "--all", "--prefix"])
        .arg(format!("{}/", snapshot.path().display()))
        .status()?;
    if !checkout_status.success() {
        bail!("git checkout-index failed");
    }
    fs::write(
        snapshot.path().join(".git"),
        format!(
            "gitdir: {}\n",
            String::from_utf8(git_dir_output.stdout)?.trim()
        ),
    )?;
    let snapshot_workspace = snapshot.path().join(relative_workspace);
    Ok((snapshot, snapshot_workspace))
}

fn changed_files(root: &Path, range: &str) -> Result<Vec<ChangedFile>> {
    let status_output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args(["diff", "--name-status", "-z", "-M", "--relative", range])
        .output()?;
    if !status_output.status.success() {
        bail!("git diff --name-status {range} failed");
    }
    let untracked_output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args(["ls-files", "--others", "--exclude-standard", "-z"])
        .output()?;
    if !untracked_output.status.success() {
        bail!("git ls-files --others failed");
    }
    let patch_output = Command::new("git")
        .args(["-C"])
        .arg(root)
        .args([
            "diff",
            "-M",
            "--relative",
            "--unified=0",
            "--no-color",
            range,
        ])
        .output()?;
    if !patch_output.status.success() {
        bail!("git diff --unified=0 {range} failed");
    }
    let mut files = parse_changed_files(
        &status_output.stdout,
        &untracked_output.stdout,
        &String::from_utf8(patch_output.stdout)?,
    )?;
    synthesize_untracked_ranges(root, &mut files)?;
    Ok(files)
}

fn parse_changed_files(status: &[u8], untracked: &[u8], patch: &str) -> Result<Vec<ChangedFile>> {
    let mut files = Vec::new();
    let mut entries = status
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty());
    while let Some(kind) = entries.next() {
        let kind = String::from_utf8(kind.to_vec())?;
        let (status, old_path, new_path) = match kind.chars().next().unwrap_or('M') {
            'A' => (
                ChangeStatus::Added,
                None,
                Some(String::from_utf8(
                    entries.next().context("missing added path")?.to_vec(),
                )?),
            ),
            'M' => {
                let path =
                    String::from_utf8(entries.next().context("missing modified path")?.to_vec())?;
                (ChangeStatus::Modified, Some(path.clone()), Some(path))
            }
            'D' => (
                ChangeStatus::Deleted,
                Some(String::from_utf8(
                    entries.next().context("missing deleted path")?.to_vec(),
                )?),
                None,
            ),
            'R' => (
                ChangeStatus::Renamed,
                Some(String::from_utf8(
                    entries.next().context("missing rename source")?.to_vec(),
                )?),
                Some(String::from_utf8(
                    entries.next().context("missing rename target")?.to_vec(),
                )?),
            ),
            _ => {
                let path = entries
                    .next()
                    .map(|value| String::from_utf8(value.to_vec()))
                    .transpose()?;
                (ChangeStatus::Modified, path.clone(), path)
            }
        };
        files.push(ChangedFile {
            status,
            old_path: old_path
                .map(RepoPath::new)
                .transpose()
                .map_err(anyhow::Error::msg)?,
            new_path: new_path
                .map(RepoPath::new)
                .transpose()
                .map_err(anyhow::Error::msg)?,
            hunks: Vec::new(),
        });
    }
    for path in untracked
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
    {
        files.push(ChangedFile {
            status: ChangeStatus::Untracked,
            old_path: None,
            new_path: Some(
                RepoPath::new(String::from_utf8(path.to_vec())?).map_err(anyhow::Error::msg)?,
            ),
            hunks: Vec::new(),
        });
    }
    let mut current: Option<usize> = None;
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            current = None;
            continue;
        }
        if let Some(path) = line.strip_prefix("+++ b/") {
            current = files.iter().position(|file| {
                file.new_path
                    .as_ref()
                    .is_some_and(|value| value.to_string_lossy() == path)
            });
            continue;
        }
        if line == "+++ /dev/null" {
            continue;
        }
        if let Some(path) = line.strip_prefix("--- a/") {
            current = files.iter().position(|file| {
                file.old_path
                    .as_ref()
                    .is_some_and(|value| value.to_string_lossy() == path)
            });
            continue;
        }
        if let Some((old_path, new_path)) = parse_binary_patch_paths(line) {
            if let Some(index) = files.iter().position(|file| {
                file.old_path
                    .as_ref()
                    .is_some_and(|value| value.to_string_lossy() == old_path)
                    || file
                        .new_path
                        .as_ref()
                        .is_some_and(|value| value.to_string_lossy() == new_path)
            }) {
                files[index].status = ChangeStatus::Binary;
            }
            current = None;
            continue;
        }
        if let Some(hunk) = line.strip_prefix("@@ ")
            && let Some(index) = current
        {
            files[index].hunks.push(parse_hunk_header(hunk)?);
        }
    }
    Ok(files)
}

fn synthesize_untracked_ranges(root: &Path, files: &mut [ChangedFile]) -> Result<()> {
    for file in files {
        if file.status != ChangeStatus::Untracked || !file.hunks.is_empty() {
            continue;
        }
        let Some(path) = file.new_path.as_ref() else {
            continue;
        };
        let contents = match fs::read(root.join(path.as_path())) {
            Ok(contents) => contents,
            Err(_) => continue,
        };
        if std::str::from_utf8(&contents).is_err() {
            continue;
        }
        let line_count = contents.iter().filter(|byte| **byte == b'\n').count()
            + usize::from(!contents.is_empty() && *contents.last().unwrap_or(&b'\n') != b'\n');
        file.hunks.push(ChangedRange {
            old_start: 0,
            old_end: 0,
            new_start: 1,
            new_end: line_count.max(1),
        });
    }
    Ok(())
}

fn parse_binary_patch_paths(line: &str) -> Option<(&str, &str)> {
    let paths = line.strip_prefix("Binary files ")?;
    let (old_path, remainder) = paths.split_once(" and ")?;
    let new_path = remainder.strip_suffix(" differ")?;
    let old_path = old_path.strip_prefix("a/").unwrap_or(old_path);
    let new_path = new_path.strip_prefix("b/").unwrap_or(new_path);
    Some((old_path, new_path))
}

fn parse_hunk_header(header: &str) -> Result<ChangedRange> {
    let range = header
        .split(" @@")
        .next()
        .context("malformed hunk header")?;
    let mut parts = range.split_whitespace();
    let old = parts.next().context("missing old hunk range")?;
    let new = parts.next().context("missing new hunk range")?;
    let (old_start, old_end) = parse_diff_span(old.trim_start_matches('-'))?;
    let (new_start, new_end) = parse_diff_span(new.trim_start_matches('+'))?;
    Ok(ChangedRange {
        old_start,
        old_end,
        new_start,
        new_end,
    })
}

fn parse_diff_span(span: &str) -> Result<(usize, usize)> {
    let (start, len) = span
        .split_once(',')
        .map_or((span, "1"), |(start, len)| (start, len));
    let start = start.parse::<usize>()?;
    let len = len.parse::<usize>()?;
    if len == 0 {
        return Ok((0, 0));
    }
    let end = start + len - 1;
    Ok((start, end))
}
