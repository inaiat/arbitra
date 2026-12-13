use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use tracing_subscriber::EnvFilter;

use arbitra::cache::EvalCache;
use arbitra::config::{
    CONFIG_FILE_NAME, DEFAULT_CONFIG_TEMPLATE, LoadedConfig, STATE_DIR_NAME, STATE_GITIGNORE,
};
use arbitra::engine::evaluate::{CheckContext, CheckParams, check_traits};
use arbitra::error::Result;
use arbitra::mcp::{McpState, serve_stdio};
use arbitra::model::build_decision_model;
use arbitra::store::TraitStore;

const BUNDLED_SKILL: &str = include_str!("../skills/arbitra/SKILL.md");

#[derive(Parser)]
#[command(
    name = "arbitra",
    version,
    about = "Calibrate your coding agent to your standards (CLI + MCP server)."
)]
struct Cli {
    /// Explicit path to arbitra.toml (auto-discovered from cwd/git root when omitted).
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize arbitra.toml, .agents/traits/, and the bundled agent skill.
    Init {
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
        /// Exit non-zero when findings meet this threshold.
        #[arg(long, value_enum, default_value_t = FailOn::Violation)]
        fail_on: FailOn,
        /// Disable reading/writing the persistent SQLite cache for this run.
        #[arg(long)]
        no_cache: bool,
    },
    /// List stored traits across all configured trait directories.
    List {
        /// Output as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Validate arbitra.toml, endpoint allowlists, and every stored trait file.
    Validate,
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
enum OutputFormat {
    Human,
    Json,
    Sarif,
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
        Commands::Init { force } => {
            cmd_init(&cwd, force)?;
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
            fail_on,
            no_cache,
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

            let ctx = CheckContext {
                project_root: &loaded.project_root,
                cwd: &cwd,
                excludes: &loaded.config.excludes,
                exclude_gitignored: loaded.config.exclude_gitignored,
                execution: &loaded.config.execution,
                store: &store,
                cache: &cache,
                decision_model,
            };
            let params = CheckParams {
                include,
                diff_base: diff,
                staged,
                circumstances,
                trait_names: traits,
                project_root: None,
            };

            let report = check_traits(&ctx, &params).await?;

            match format {
                OutputFormat::Human => print!("{}", report.format_human(&loaded.project_root)),
                OutputFormat::Json => println!("{}", serde_json::to_string_pretty(&report)?),
                OutputFormat::Sarif => {
                    let sarif = report.to_sarif(&loaded.project_root);
                    println!("{}", serde_json::to_string_pretty(&sarif)?);
                }
            }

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
                    let layer = if stored.writable { "repo" } else { "shared" };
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
            println!(
                "OK: config valid, {} trait(s) validated (store version {}).",
                snapshot.traits.len(),
                &snapshot.version[..19]
            );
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

fn cmd_init(root: &Path, force: bool) -> Result<()> {
    let config_path = root.join(CONFIG_FILE_NAME);
    write_if_allowed(&config_path, DEFAULT_CONFIG_TEMPLATE, force)?;

    let traits_dir = root.join(".agents/traits");
    fs::create_dir_all(&traits_dir)?;

    let state_dir = root.join(STATE_DIR_NAME);
    fs::create_dir_all(&state_dir)?;
    write_if_allowed(&state_dir.join(".gitignore"), STATE_GITIGNORE, force)?;

    let skill_dir = root.join(".agents/skills/arbitra");
    fs::create_dir_all(&skill_dir)?;
    write_if_allowed(&skill_dir.join("SKILL.md"), BUNDLED_SKILL, force)?;

    println!("Initialized arbitra in {}.", root.display());
    println!("Next steps:");
    println!("  1. Review arbitra.toml and configure your provider/model.");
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
