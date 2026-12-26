use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use inquire::{Confirm, MultiSelect, Select, Text};
use nascore_catalog::FeatureRegistry;
use nascore_generator::{GenerationRequest, ProjectGenerator};

#[derive(Debug, Parser)]
#[command(
    name = "nascore",
    version,
    about = "Composable, deterministic project scaffolding CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Create a new project interactively or via flags
    New {
        /// Project name (prompted interactively if omitted)
        name: Option<String>,

        /// Output directory (defaults to ./<name>)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Target framework (e.g. net10.0, net8.0)
        #[arg(long)]
        tfm: Option<String>,

        /// Comma-separated feature IDs (e.g. auth.jwt,mod.healthchecks)
        #[arg(short, long, value_delimiter = ',')]
        features: Option<Vec<String>>,

        /// Preview generated files without writing to disk
        #[arg(long)]
        dry_run: bool,

        /// Remove <nascore:...> marker comments from generated files
        #[arg(long)]
        clean_markers: bool,

        /// Skip interactive prompts and use defaults/flags
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// List all available features in the catalog
    List,

    /// Explain a feature's purpose, pros, cons, and dependencies
    Explain {
        /// Feature ID (e.g. auth.jwt)
        feature: String,
    },

    /// Check local toolchain availability (git, dotnet, docker, rustc)
    Doctor,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let registry = FeatureRegistry::load_default().map_err(|e| e.to_string())?;

    match cli.command {
        Commands::New {
            name,
            output,
            tfm,
            features,
            dry_run,
            clean_markers,
            yes,
        } => handle_new(
            &registry,
            name,
            output,
            tfm,
            features,
            dry_run,
            clean_markers,
            yes,
        ),
        Commands::List => {
            handle_list(&registry);
            Ok(())
        }
        Commands::Explain { feature } => handle_explain(&registry, &feature),
        Commands::Doctor => {
            handle_doctor();
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_new(
    registry: &FeatureRegistry,
    name: Option<String>,
    output: Option<PathBuf>,
    tfm: Option<String>,
    features: Option<Vec<String>>,
    dry_run: bool,
    clean_markers: bool,
    yes: bool,
) -> Result<(), String> {
    let project_name = match name {
        Some(n) if !n.trim().is_empty() => n,
        _ if yes => "MyProject".to_string(),
        _ => Text::new("Project name:")
            .with_default("MyProject")
            .prompt()
            .map_err(|e| e.to_string())?,
    };

    let selected_tfm = match tfm {
        Some(t) => t,
        None if yes => "net10.0".to_string(),
        None => Select::new("Target framework:", vec!["net10.0", "net8.0"])
            .prompt()
            .map_err(|e| e.to_string())?
            .to_string(),
    };

    let selected_features = match features {
        Some(list) => list
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        None if yes => Vec::new(),
        None => {
            let options: Vec<String> = registry
                .all()
                .into_iter()
                .map(|f| format!("{} — {}", f.id, f.display_name))
                .collect();

            let picked = MultiSelect::new("Select features:", options)
                .prompt()
                .map_err(|e| e.to_string())?;

            picked
                .into_iter()
                .filter_map(|label| label.split(" — ").next().map(String::from))
                .collect()
        }
    };

    let output_dir = output.unwrap_or_else(|| PathBuf::from(&project_name));

    let request = GenerationRequest {
        project_name: project_name.clone(),
        output_dir: output_dir.clone(),
        tfm: selected_tfm.clone(),
        features: selected_features.clone(),
        clean_markers,
    };

    let generator = ProjectGenerator::new(registry);
    let planned = generator.plan(&request).map_err(|e| e.to_string())?;

    println!("Project:  {project_name}");
    println!("Target:   {selected_tfm}");
    println!(
        "Features: {}",
        if selected_features.is_empty() {
            "(none)".to_string()
        } else {
            selected_features.join(", ")
        }
    );
    println!("Output:   {}", output_dir.display());
    println!("Files ({}):", planned.len());
    for path in planned.keys() {
        println!("  + {path}");
    }

    if dry_run {
        println!("\nDry run complete. No files were written.");
        return Ok(());
    }

    if !yes {
        let confirmed = Confirm::new("Generate project?")
            .with_default(true)
            .prompt()
            .map_err(|e| e.to_string())?;
        if !confirmed {
            println!("Cancelled.");
            return Ok(());
        }
    }

    generator.generate(&request).map_err(|e| e.to_string())?;
    println!("\nDone! Project created at {}", output_dir.display());
    Ok(())
}

fn handle_list(registry: &FeatureRegistry) {
    println!("{:<22} {:<12} {:<10} NAME", "ID", "CATEGORY", "TIER");
    println!("{}", "-".repeat(66));
    for feature in registry.all() {
        println!(
            "{:<22} {:<12} {:<10} {}",
            feature.id, feature.category, feature.tier, feature.display_name
        );
    }
}

fn handle_explain(registry: &FeatureRegistry, feature_id: &str) -> Result<(), String> {
    let feature = registry
        .get(feature_id)
        .ok_or_else(|| format!("unknown feature: {feature_id}"))?;

    println!("{} ({})", feature.display_name, feature.id);
    println!("Category: {} | Tier: {}", feature.category, feature.tier);

    if let Some(summary) = feature
        .summary
        .get("en")
        .or_else(|| feature.summary.get("tr"))
    {
        println!("\nSummary:\n  {summary}");
    }

    if !feature.requires.is_empty() {
        println!("\nRequires:  {}", feature.requires.join(", "));
    }
    if !feature.conflicts.is_empty() {
        println!("Conflicts: {}", feature.conflicts.join(", "));
    }
    if !feature.suggests.is_empty() {
        println!("Suggests:  {}", feature.suggests.join(", "));
    }

    Ok(())
}

fn handle_doctor() {
    let tools = [
        ("git", vec!["--version"]),
        ("dotnet", vec!["--version"]),
        ("docker", vec!["--version"]),
        ("rustc", vec!["--version"]),
    ];

    for (name, args) in tools {
        match Command::new(name).args(&args).output() {
            Ok(out) if out.status.success() => {
                let version = String::from_utf8_lossy(&out.stdout);
                let first_line = version.lines().next().unwrap_or("ok").trim();
                println!("[OK]   {name:<8} {first_line}");
            }
            _ => {
                println!("[MISS] {name:<8} not found in PATH");
            }
        }
    }
}
