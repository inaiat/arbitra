use std::env;
use std::fs;
use std::io::{IsTerminal, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use tokio::task::JoinHandle;
use tracing_subscriber::EnvFilter;

use arbitra::cache::EvalCache;
use arbitra::config::{
    CONFIG_FILE_NAME, CONFIG_FILE_NAMES, DEFAULT_CONFIG_JSON_TEMPLATE,
    DEFAULT_CONFIG_JSONC_TEMPLATE, DEFAULT_CONFIG_TEMPLATE, LoadedConfig, STATE_DIR_NAME,
    STATE_GITIGNORE, config_json_schema_pretty,
};
use arbitra::engine::evaluate::{
    BatchProgress, CheckContext, CheckParams, CheckProgress, CheckReport, FastReportModel,
    ProgressEvent, ReportContext, check_traits_with_progress, report_cached,
};
use arbitra::error::Result;
use arbitra::mcp::{McpState, serve_stdio};
use arbitra::model::{
    build_decision_model, build_fast_decision_model, decision_model_cache_id,
    fast_decision_model_cache_id,
};
use arbitra::store::TraitStore;

const BUNDLED_SKILL: &str = include_str!("../skills/arbitra/SKILL.md");
const BUNDLED_PRUNE_SKILL: &str = include_str!("../skills/arbitra-prune/SKILL.md");

#[derive(Parser)]
#[command(
    name = "arbitra",
    version,
    about = "Calibrate your coding agent to your standards (CLI + MCP server)."
)]
struct Cli {
    /// Explicit path to arbitra.{toml,jsonc,json} (auto-discovered from cwd/git root when omitted).
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize arbitra config, .agents/traits/, and bundled agent skills.
    Init {
        /// Configuration file format to generate.
        #[arg(long, value_enum, default_value_t = InitFormat::Toml)]
        format: InitFormat,
        /// Overwrite existing files if present.
        #[arg(long)]
        force: bool,
    },
    /// Run the MCP server over stdio exposing `derive_trait` and `check_traits`.
    Mcp,
    /// Evaluate files or globs against stored traits.
    Check {
        /// Files or glob patterns to evaluate.
        #[arg(required_unless_present_any = ["diff", "staged"])]
        include: Vec<String>,
        /// Review working-tree changes and untracked files against HEAD or --diff=BASE.
        #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="HEAD", value_name="BASE", conflicts_with="staged")]
        diff: Option<String>,
        /// Review staged file contents, excluding unstaged edits.
        #[arg(long)]
        staged: bool,
        /// Comma-separated subset of trait names to check.
        #[arg(long, value_delimiter = ',')]
        traits: Option<Vec<String>>,
        /// Optional assessment context passed to the decision model.
        #[arg(long)]
        circumstances: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
        format: OutputFormat,
        /// Write the formatted report to a file instead of stdout.
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
        /// Exit non-zero when findings meet this threshold.
        #[arg(long, value_enum, default_value_t = FailOn::Violation)]
        fail_on: FailOn,
        /// Disable reading/writing the persistent SQLite cache for this run.
        #[arg(long)]
        no_cache: bool,
        /// Suppress live progress output on stderr.
        #[arg(short, long)]
        quiet: bool,
        /// Log every completed model batch on stderr.
        #[arg(short, long, conflicts_with = "quiet")]
        verbose: bool,
    },
    /// Show the current report from cached assessments in SQLite without calling any model.
    Report {
        /// Files or glob patterns to include (defaults to the entire project root).
        include: Vec<String>,
        /// Inspect cached results for working-tree changes and untracked files against HEAD or --diff=BASE.
        #[arg(long, num_args=0..=1, require_equals=true, default_missing_value="HEAD", value_name="BASE", conflicts_with="staged")]
        diff: Option<String>,
        /// Inspect cached results for staged file contents, excluding unstaged edits.
        #[arg(long)]
        staged: bool,
        /// Comma-separated subset of trait names to include.
        #[arg(long, value_delimiter = ',')]
        traits: Option<Vec<String>>,
        /// Optional assessment context matching the cached check run.
        #[arg(long)]
        circumstances: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Human)]
        format: OutputFormat,
        /// Write the formatted report to a file instead of stdout.
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
        /// Exit non-zero when cached findings meet this threshold.
        #[arg(long, value_enum, default_value_t = FailOn::Never)]
        fail_on: FailOn,
    },
    /// List stored traits across all configured trait directories.
    List {
        /// Output as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Validate arbitra config, endpoint allowlists, and every stored trait file.
    Validate,
    /// Print the JSON Schema for arbitra.toml, arbitra.jsonc, and arbitra.json.
    Schema,
    /// Inspect recent local review summaries and decisions.
    History {
        /// Return the latest N completed reviews.
        #[arg(long, default_value_t = 10)]
        limit: u32,
        /// Include per-file decisions and revisions.
        #[arg(long, conflicts_with = "clear")]
        json: bool,
        /// Delete review history without invalidating cached assessments.
        #[arg(long, conflicts_with = "limit")]
        clear: bool,
    },
    /// Manage the persistent SQLite evaluation cache.
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
}

#[derive(Subcommand)]
enum CacheAction {
    /// Clear all cached evaluation entries.
    Clear,
}

#[derive(Clone, Copy, ValueEnum)]
enum InitFormat {
    Toml,
    Jsonc,
    Json,
}

#[derive(Clone, Copy, ValueEnum)]
enum OutputFormat {
    Human,
    Json,
    Sarif,
    Html,
}

#[derive(Clone, Copy, ValueEnum)]
enum FailOn {
    Violation,
    Any,
    Never,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .init();

    let cli = Cli::parse();
    let checking = matches!(cli.command, Commands::Check { .. });
    match run(cli).await {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            if checking {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

async fn run(cli: Cli) -> Result<ExitCode> {
    let cwd = env::current_dir()?;

    match cli.command {
        Commands::Init { format, force } => {
            cmd_init(&cwd, format, force)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Mcp => {
            let state = McpState::new(cwd, cli.config);
            serve_stdio(state).await?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Check {
            include,
            diff,
            staged,
            traits,
            circumstances,
            format,
            output,
            fail_on,
            no_cache,
            quiet,
            verbose,
        } => {
            let loaded = LoadedConfig::load(&cwd, cli.config.as_deref())?;
            let store = TraitStore::with_lock_path(
                loaded.resolved_trait_dirs(),
                loaded.resolved_store_lock_path(),
            )?;
            let cache = if no_cache {
                EvalCache::in_memory()?
            } else {
                EvalCache::open(&loaded.resolved_cache_path())?
            };
            let decision_model = build_decision_model(&loaded)?;
            let fast_decision_model = build_fast_decision_model(&loaded)?;

            let ctx = CheckContext {
                project_root: &loaded.project_root,
                cwd: &cwd,
                excludes: &loaded.config.excludes,
                exclude_gitignored: loaded.config.exclude_gitignored,
                execution: &loaded.config.execution,
                store: &store,
                cache: &cache,
                decision_model,
                fast_decision_model,
            };
            let params = CheckParams {
                include,
                diff_base: diff,
                staged,
                circumstances,
                trait_names: traits,
                project_root: None,
            };

            let show_progress =
                !quiet && (verbose || output.is_some() || matches!(format, OutputFormat::Human));
            let progress_guard = show_progress.then(|| CliProgress::start(verbose));
            let observer = progress_guard.as_ref().map(CliProgressGuard::observer);
            let report = check_traits_with_progress(&ctx, &params, observer).await;
            drop(progress_guard);
            let report = report?;

            write_report_output(&report, &loaded.project_root, format, output.as_deref())?;

            if report.summary.assessments == 0 {
                return Ok(ExitCode::from(2));
            }
            let failed = match fail_on {
                FailOn::Violation => report.violation_count() > 0,
                FailOn::Any => report.total_findings() > 0,
                FailOn::Never => false,
            };

            Ok(if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            })
        }
        Commands::Report {
            mut include,
            diff,
            staged,
            traits,
            circumstances,
            format,
            output,
            fail_on,
        } => {
            let loaded = LoadedConfig::load(&cwd, cli.config.as_deref())?;
            let store = TraitStore::with_lock_path(
                loaded.resolved_trait_dirs(),
                loaded.resolved_store_lock_path(),
            )?;
            let cache_path = loaded.resolved_cache_path();
            let cache = if cache_path.exists() {
                EvalCache::open(&cache_path)?
            } else {
                EvalCache::in_memory()?
            };
            let model_id = decision_model_cache_id(&loaded);
            let fast_cache = fast_decision_model_cache_id(&loaded);
            if include.is_empty() && diff.is_none() && !staged {
                include.push(loaded.project_root.to_string_lossy().into_owned());
            }

            let ctx = ReportContext {
                project_root: &loaded.project_root,
                cwd: &cwd,
                excludes: &loaded.config.excludes,
                exclude_gitignored: loaded.config.exclude_gitignored,
                execution: &loaded.config.execution,
                store: &store,
                cache: &cache,
                model_id: &model_id,
                fast_model: fast_cache.as_ref().map(|(id, verify)| FastReportModel {
                    model_id: id,
                    verify_findings: *verify,
                }),
            };
            let params = CheckParams {
                include,
                diff_base: diff,
                staged,
                circumstances,
                trait_names: traits,
                project_root: None,
            };

            let report = report_cached(&ctx, &params)?;
            write_report_output(&report, &loaded.project_root, format, output.as_deref())?;

            if !matches!(fail_on, FailOn::Never) && report.summary.assessments == 0 {
                return Ok(ExitCode::from(2));
            }
            let failed = match fail_on {
                FailOn::Violation => report.violation_count() > 0,
                FailOn::Any => report.total_findings() > 0,
                FailOn::Never => false,
            };
            Ok(if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            })
        }
        Commands::List { json } => {
            let loaded = LoadedConfig::load(&cwd, cli.config.as_deref())?;
            let store = TraitStore::with_lock_path(
                loaded.resolved_trait_dirs(),
                loaded.resolved_store_lock_path(),
            )?;
            let snapshot = store.snapshot()?;
            if json {
                let docs: Vec<_> = snapshot.traits.iter().map(|s| &s.trait_doc).collect();
                println!("{}", serde_json::to_string_pretty(&docs)?);
            } else if snapshot.traits.is_empty() {
                println!("No traits found.");
            } else {
                for stored in &snapshot.traits {
                    let rel = stored
                        .path
                        .strip_prefix(&loaded.project_root)
                        .unwrap_or(&stored.path);
                    let layer = match (stored.writable, stored.trait_doc.is_fast()) {
                        (true, true) => "repo, fast",
                        (true, false) => "repo",
                        (false, true) => "shared, fast",
                        (false, false) => "shared",
                    };
                    println!(
                        "{:<36} [{layer}]  {}  ({})",
                        stored.trait_doc.name,
                        stored.trait_doc.subject,
                        rel.display()
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Validate => {
            let loaded = LoadedConfig::load(&cwd, cli.config.as_deref())?;
            if loaded.config.decision_model.provider.is_http() {
                loaded.validate_endpoint(loaded.config.decision_model.resolved_base_url())?;
            }
            if loaded.config.language_model.provider.is_http() {
                loaded.validate_endpoint(loaded.config.language_model.resolved_base_url())?;
            }
            let fast_status = if let Some(fast) = &loaded.config.fast_decision_model {
                if fast.enabled {
                    if fast.model.provider.is_http() {
                        loaded.validate_endpoint(fast.model.resolved_base_url())?;
                    }
                    let missing_key = fast
                        .model
                        .provider
                        .is_http()
                        .then(|| fast.model.resolved_api_key_env())
                        .flatten()
                        .filter(|var| loaded.env_var(var).is_none_or(|v| v.trim().is_empty()));
                    if let Some(var) = missing_key {
                        Some(format!(
                            "Fast tier ({:?}) will fall back to decision_model because '{var}' is not set.",
                            fast.model.provider
                        ))
                    } else {
                        Some(format!(
                            "Fast tier active: {:?} (verify_findings = {}, concurrency = {}).",
                            fast.model.provider,
                            fast.verify_findings,
                            fast.concurrency
                                .unwrap_or(loaded.config.execution.decision_concurrency)
                        ))
                    }
                } else {
                    Some("Fast tier configured but disabled (`enabled = false`).".to_owned())
                }
            } else {
                None
            };
            let store = TraitStore::with_lock_path(
                loaded.resolved_trait_dirs(),
                loaded.resolved_store_lock_path(),
            )?;
            let snapshot = store.snapshot()?;
            println!(
                "Using {} with {:?} for decisions and {:?} for generation.",
                loaded.config_path.as_ref().map_or_else(
                    || "built-in defaults".to_owned(),
                    |p| p.display().to_string()
                ),
                loaded.config.decision_model.provider,
                loaded.config.language_model.provider,
            );
            if let Some(status) = fast_status {
                println!("{status}");
            }
            println!(
                "OK: config valid, {} trait(s) validated (store version {}).",
                snapshot.traits.len(),
                &snapshot.version[..19]
            );
            Ok(ExitCode::SUCCESS)
        }
        Commands::Schema => {
            print!("{}", config_json_schema_pretty()?);
            Ok(ExitCode::SUCCESS)
        }
        Commands::History { limit, json, clear } => {
            let loaded = LoadedConfig::load(&cwd, cli.config.as_deref())?;
            let cache = EvalCache::open(&loaded.resolved_cache_path())?;
            if clear {
                println!("Cleared {} review(s).", cache.clear_history()?);
                return Ok(ExitCode::SUCCESS);
            }
            let runs = cache.history(limit)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&runs)?);
            } else if runs.is_empty() {
                println!("No recorded reviews.");
            } else {
                for run in runs {
                    let summary = &run["summary"];
                    println!(
                        "{} UTC  {} file(s)  {} violation(s)  {} inconclusive  {}/{} cached  {} model call(s)  {} ms",
                        run["createdAt"].as_str().unwrap_or_default(),
                        summary["checkedFiles"],
                        summary["violations"],
                        summary["inconclusive"],
                        summary["cacheHits"],
                        summary["assessments"],
                        summary["modelCalls"],
                        summary["elapsedMs"]
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Cache { action } => {
            let loaded = LoadedConfig::load(&cwd, cli.config.as_deref())?;
            let cache = EvalCache::open(&loaded.resolved_cache_path())?;
            match action {
                CacheAction::Clear => {
                    let deleted = cache.clear()?;
                    println!("Cleared {deleted} cached evaluation(s).");
                }
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn write_report_output(
    report: &CheckReport,
    project_root: &Path,
    format: OutputFormat,
    output: Option<&Path>,
) -> Result<()> {
    let rendered = match format {
        OutputFormat::Human => report.format_human(project_root),
        OutputFormat::Json => format!("{}\n", serde_json::to_string_pretty(report)?),
        OutputFormat::Sarif => {
            let sarif = report.to_sarif(project_root);
            format!("{}\n", serde_json::to_string_pretty(&sarif)?)
        }
        OutputFormat::Html => report.format_html(project_root),
    };
    if let Some(path) = output {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, rendered)?;
        eprintln!("Wrote report to {}.", path.display());
    } else {
        print!("{rendered}");
    }
    Ok(())
}

fn cmd_init(root: &Path, format: InitFormat, force: bool) -> Result<()> {
    let (file_name, template) = match format {
        InitFormat::Toml => (CONFIG_FILE_NAME, DEFAULT_CONFIG_TEMPLATE),
        InitFormat::Jsonc => ("arbitra.jsonc", DEFAULT_CONFIG_JSONC_TEMPLATE),
        InitFormat::Json => ("arbitra.json", DEFAULT_CONFIG_JSON_TEMPLATE),
    };
    let config_path = root.join(file_name);
    let existing_other = CONFIG_FILE_NAMES
        .iter()
        .copied()
        .filter(|name| *name != file_name)
        .map(|name| root.join(name))
        .find(|p| p.is_file());
    if let Some(other) = existing_other {
        println!(
            "Skipped {} (existing {} found; keep only one Arbitra config file).",
            config_path.display(),
            other.display()
        );
    } else {
        write_if_allowed(&config_path, template, force)?;
    }

    let traits_dir = root.join(".agents/traits");
    fs::create_dir_all(&traits_dir)?;

    let state_dir = root.join(STATE_DIR_NAME);
    fs::create_dir_all(&state_dir)?;
    write_if_allowed(&state_dir.join(".gitignore"), STATE_GITIGNORE, force)?;

    let skill_dir = root.join(".agents/skills/arbitra");
    fs::create_dir_all(&skill_dir)?;
    write_if_allowed(&skill_dir.join("SKILL.md"), BUNDLED_SKILL, force)?;

    let prune_skill_dir = root.join(".agents/skills/arbitra-prune");
    fs::create_dir_all(&prune_skill_dir)?;
    write_if_allowed(
        &prune_skill_dir.join("SKILL.md"),
        BUNDLED_PRUNE_SKILL,
        force,
    )?;

    println!("Initialized arbitra in {}.", root.display());
    println!("Next steps:");
    println!("  1. Review {file_name} and configure your provider/model.");
    println!("  2. Sign in to your CLI provider or configure the selected API credentials.");
    println!("  3. Register `arbitra mcp` in your coding agent's MCP settings.");
    Ok(())
}

fn write_if_allowed(path: &Path, content: &str, force: bool) -> Result<()> {
    if path.exists() && !force {
        println!("Skipped existing {}", path.display());
        return Ok(());
    }
    fs::write(path, content)?;
    println!("Wrote {}", path.display());
    Ok(())
}

const SPINNER_FRAMES: &[char] = &['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
const NON_TTY_LOG_INTERVAL: Duration = Duration::from_secs(3);
const MAX_LABEL_CHARS: usize = 48;

struct ProgressState {
    is_tty: bool,
    verbose: bool,
    started: Instant,
    last_log_at: Option<Instant>,
    spinner_tick: usize,
    total_batches: usize,
    completed_batches: usize,
    active_batches: usize,
    completed_assessments: usize,
    total_assessments: usize,
    total_findings: usize,
    in_flight: Vec<String>,
    current_label: String,
    has_live_line: bool,
    finished: bool,
}

impl ProgressState {
    fn clear_live_line(&mut self, err: &mut impl std::io::Write) {
        if self.has_live_line {
            let _ = write!(err, "\r\x1b[2K");
            let _ = err.flush();
            self.has_live_line = false;
        }
    }

    fn render_live_line(&mut self, err: &mut impl std::io::Write) {
        if !self.is_tty || self.finished || self.total_batches == 0 {
            return;
        }
        let spinner = SPINNER_FRAMES[self.spinner_tick % SPINNER_FRAMES.len()];
        let elapsed_ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let elapsed = format_duration_ms(elapsed_ms);
        let findings_part = if self.total_findings > 0 {
            format!(" | {} finding(s)", self.total_findings)
        } else {
            String::new()
        };
        let label = truncate_left(&self.current_label, MAX_LABEL_CHARS);
        let _ = write!(
            err,
            "\r\x1b[2K{spinner} [{}/{} calls | {} active | {}/{} checks{findings_part} | {elapsed}] {label}",
            self.completed_batches,
            self.total_batches,
            self.active_batches,
            self.completed_assessments,
            self.total_assessments,
        );
        let _ = err.flush();
        self.has_live_line = true;
    }
}

struct CliProgress {
    state: Mutex<ProgressState>,
}

struct CliProgressGuard {
    progress: Arc<CliProgress>,
    ticker: Option<JoinHandle<()>>,
}

impl CliProgressGuard {
    fn observer(&self) -> Arc<dyn CheckProgress> {
        let observer: Arc<CliProgress> = Arc::clone(&self.progress);
        observer
    }
}

impl Drop for CliProgressGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.ticker.take() {
            handle.abort();
        }
        if let Ok(mut state) = self.progress.state.lock() {
            state.finished = true;
            let mut err = std::io::stderr().lock();
            state.clear_live_line(&mut err);
        }
    }
}

impl CliProgress {
    fn start(verbose: bool) -> CliProgressGuard {
        let is_tty = std::io::stderr().is_terminal();
        let progress = Arc::new(Self {
            state: Mutex::new(ProgressState {
                is_tty,
                verbose,
                started: Instant::now(),
                last_log_at: None,
                spinner_tick: 0,
                total_batches: 0,
                completed_batches: 0,
                active_batches: 0,
                completed_assessments: 0,
                total_assessments: 0,
                total_findings: 0,
                in_flight: Vec::new(),
                current_label: String::new(),
                has_live_line: false,
                finished: false,
            }),
        });
        let ticker = is_tty.then(|| {
            let progress = Arc::clone(&progress);
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(250));
                interval.tick().await;
                loop {
                    interval.tick().await;
                    let Ok(mut state) = progress.state.lock() else {
                        break;
                    };
                    if state.finished {
                        break;
                    }
                    if state.total_batches > 0 && state.completed_batches < state.total_batches {
                        state.spinner_tick = state.spinner_tick.wrapping_add(1);
                        let mut err = std::io::stderr().lock();
                        state.render_live_line(&mut err);
                    }
                }
            })
        });
        CliProgressGuard { progress, ticker }
    }
}

impl CheckProgress for CliProgress {
    fn on_event(&self, event: ProgressEvent) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if state.finished {
            return;
        }
        let mut err = std::io::stderr().lock();
        match event {
            ProgressEvent::Planned(plan) => {
                state.total_batches = plan.total_batches;
                state.total_assessments = plan.total_assessments;
                state.completed_assessments = plan.cached_assessments;
                if plan.total_batches == 0 && !state.verbose {
                    return;
                }
                state.clear_live_line(&mut err);
                let fast_part = match &plan.fast_model_id {
                    Some(fast_id) if plan.fast_batches > 0 => format!(
                        ", fast {} ({} call(s))",
                        display_model_id(fast_id),
                        plan.fast_batches
                    ),
                    _ => String::new(),
                };
                let _ = writeln!(
                    err,
                    "Checking {} of {} file(s) with {} trait(s): {} assessment(s) ({} cached, {} pending in {} model call(s), concurrency {}, model {}{fast_part}).",
                    plan.eligible_files,
                    plan.selected_files,
                    plan.selected_traits,
                    plan.total_assessments,
                    plan.cached_assessments,
                    plan.pending_assessments,
                    plan.total_batches,
                    plan.concurrency,
                    display_model_id(&plan.model_id),
                );
                let _ = err.flush();
            }
            ProgressEvent::BatchStarted {
                file,
                review_start,
                review_end,
                active_batches,
                completed_batches,
                total_batches,
                completed_assessments,
                total_assessments,
                total_findings,
                ..
            } => {
                let label = format_location(&file, review_start, review_end);
                state.active_batches = active_batches;
                state.completed_batches = completed_batches;
                state.total_batches = total_batches;
                state.completed_assessments = completed_assessments;
                state.total_assessments = total_assessments;
                state.total_findings = total_findings;
                state.in_flight.push(label.clone());
                state.current_label = label;
                if state.is_tty {
                    state.render_live_line(&mut err);
                }
            }
            ProgressEvent::BatchCompleted(batch) => {
                let completed_label =
                    format_location(&batch.file, batch.review_start, batch.review_end);
                if let Some(pos) = state.in_flight.iter().position(|l| l == &completed_label) {
                    state.in_flight.remove(pos);
                }
                state.active_batches = batch.active_batches;
                state.completed_batches = batch.batch_index;
                state.total_batches = batch.total_batches;
                state.completed_assessments = batch.completed_assessments;
                state.total_assessments = batch.total_assessments;
                state.total_findings = batch.total_findings;
                state.current_label = state
                    .in_flight
                    .last()
                    .cloned()
                    .unwrap_or_else(|| completed_label.clone());

                if state.verbose {
                    state.clear_live_line(&mut err);
                    let _ = writeln!(
                        err,
                        "[{}/{}] {} ({} trait(s), {}) {}",
                        batch.batch_index,
                        batch.total_batches,
                        completed_label,
                        batch.trait_names.len(),
                        format_duration_ms(batch.batch_elapsed_ms),
                        format_batch_outcome(&batch),
                    );
                    let _ = err.flush();
                    if state.is_tty && batch.batch_index < batch.total_batches {
                        state.render_live_line(&mut err);
                    }
                } else if state.is_tty {
                    state.render_live_line(&mut err);
                } else {
                    let should_log = batch.batch_index == 1
                        || batch.batch_index == batch.total_batches
                        || batch.findings_in_batch > 0
                        || state
                            .last_log_at
                            .is_none_or(|t| t.elapsed() >= NON_TTY_LOG_INTERVAL);
                    if should_log {
                        let findings_part = if batch.total_findings > 0 {
                            format!(" | {} finding(s)", batch.total_findings)
                        } else {
                            String::new()
                        };
                        let _ = writeln!(
                            err,
                            "[{}/{} calls | {}/{} checks{findings_part} | {}] {} ({})",
                            batch.batch_index,
                            batch.total_batches,
                            batch.completed_assessments,
                            batch.total_assessments,
                            format_duration_ms(batch.total_elapsed_ms),
                            completed_label,
                            format_batch_outcome(&batch),
                        );
                        let _ = err.flush();
                        state.last_log_at = Some(Instant::now());
                    }
                }
            }
        }
    }
}

fn display_model_id(model_id: &str) -> &str {
    match model_id.rsplit_once(':') {
        Some((prefix, suffix))
            if suffix.len() == 64 && suffix.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            prefix
        }
        _ => model_id,
    }
}

fn format_location(file: &str, start: usize, end: usize) -> String {
    if start == end {
        format!("{file}:{start}")
    } else {
        format!("{file}:{start}-{end}")
    }
}

fn format_batch_outcome(batch: &BatchProgress) -> String {
    if batch.findings_in_batch == 0 {
        return "ok".to_owned();
    }
    let inconclusive = batch
        .findings_in_batch
        .saturating_sub(batch.violations_in_batch);
    match (batch.violations_in_batch, inconclusive) {
        (v, 0) => format!("{v} violation(s)"),
        (0, i) => format!("{i} inconclusive"),
        (v, i) => format!("{v} violation(s), {i} inconclusive"),
    }
}

fn format_duration_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let tenths = (ms % 1000) / 100;
    if total_secs >= 60 {
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        format!("{mins}m{secs:02}s")
    } else {
        format!("{total_secs}.{tenths}s")
    }
}

fn truncate_left(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_owned();
    }
    let keep = max_chars.saturating_sub(3);
    let tail: String = text.chars().skip(count - keep).collect();
    format!("...{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_model_id_strips_internal_hash_suffix() {
        let hashed = format!("codex:default:{}", "a".repeat(64));
        assert_eq!(display_model_id(&hashed), "codex:default");
        assert_eq!(display_model_id("codex:gpt-5.4-mini"), "codex:gpt-5.4-mini");
    }

    #[test]
    fn format_duration_handles_subminute_and_minutes() {
        assert_eq!(format_duration_ms(0), "0.0s");
        assert_eq!(format_duration_ms(4_250), "4.2s");
        assert_eq!(format_duration_ms(65_000), "1m05s");
    }

    #[test]
    fn truncate_left_preserves_short_and_clips_long_paths() {
        assert_eq!(truncate_left("src/app.ts:1-10", 48), "src/app.ts:1-10");
        let clipped = truncate_left("apps/copilot-agent/src/infra/mlflow.ts:1-200", 20);
        assert_eq!(clipped.chars().count(), 20);
        assert_eq!(clipped, "...a/mlflow.ts:1-200");
    }

    #[test]
    fn format_batch_outcome_summarizes_findings() {
        let mut batch = BatchProgress {
            file: "src/app.ts".into(),
            review_start: 1,
            review_end: 20,
            trait_names: vec!["a".into()],
            batch_index: 1,
            total_batches: 2,
            active_batches: 0,
            completed_assessments: 1,
            total_assessments: 2,
            findings_in_batch: 0,
            violations_in_batch: 0,
            total_findings: 0,
            total_violations: 0,
            batch_elapsed_ms: 100,
            total_elapsed_ms: 100,
        };
        assert_eq!(format_batch_outcome(&batch), "ok");
        batch.findings_in_batch = 2;
        batch.violations_in_batch = 2;
        assert_eq!(format_batch_outcome(&batch), "2 violation(s)");
        batch.violations_in_batch = 1;
        assert_eq!(
            format_batch_outcome(&batch),
            "1 violation(s), 1 inconclusive"
        );
        batch.violations_in_batch = 0;
        assert_eq!(format_batch_outcome(&batch), "2 inconclusive");
    }

    #[test]
    fn init_writes_config_state_gitignore_and_both_bundled_skills() {
        let dir = tempfile::TempDir::new().unwrap();
        cmd_init(dir.path(), InitFormat::Toml, false).unwrap();

        assert!(dir.path().join(CONFIG_FILE_NAME).is_file());
        assert!(dir.path().join(".agents/traits").is_dir());
        assert!(dir.path().join(STATE_DIR_NAME).join(".gitignore").is_file());
        let main_skill =
            fs::read_to_string(dir.path().join(".agents/skills/arbitra/SKILL.md")).unwrap();
        let prune_skill =
            fs::read_to_string(dir.path().join(".agents/skills/arbitra-prune/SKILL.md")).unwrap();
        assert_eq!(main_skill, BUNDLED_SKILL);
        assert_eq!(prune_skill, BUNDLED_PRUNE_SKILL);
        assert!(main_skill.contains("arbitra-prune"));
        assert!(prune_skill.contains("name: arbitra-prune"));

        // Preserves user edits unless --force is passed, and never writes a second conflicting format.
        cmd_init(dir.path(), InitFormat::Jsonc, false).unwrap();
        assert!(!dir.path().join("arbitra.jsonc").exists());

        fs::write(
            dir.path().join(".agents/skills/arbitra-prune/SKILL.md"),
            "custom",
        )
        .unwrap();
        cmd_init(dir.path(), InitFormat::Toml, false).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(".agents/skills/arbitra-prune/SKILL.md")).unwrap(),
            "custom"
        );
        cmd_init(dir.path(), InitFormat::Toml, true).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(".agents/skills/arbitra-prune/SKILL.md")).unwrap(),
            BUNDLED_PRUNE_SKILL
        );

        // Fresh directory initialized with --format jsonc / json loads cleanly via LoadedConfig.
        for (fmt, name) in [
            (InitFormat::Jsonc, "arbitra.jsonc"),
            (InitFormat::Json, "arbitra.json"),
        ] {
            let fresh = tempfile::TempDir::new().unwrap();
            cmd_init(fresh.path(), fmt, false).unwrap();
            assert!(fresh.path().join(name).is_file());
            let loaded = LoadedConfig::load(fresh.path(), None).unwrap();
            assert_eq!(
                loaded.config_path.as_deref(),
                Some(fresh.path().join(name).as_path())
            );
        }
    }
}
