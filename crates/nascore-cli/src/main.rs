use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use inquire::{Confirm, MultiSelect, Select, Text};
use nascore_catalog::{
    BlueprintDefinition, Catalog, CatalogLoader, FeatureDefinition, KitDefinition,
};
use nascore_generator::{
    AddFeaturesRequest, CatalogValidator, FileChangeKind, GenerationRequest, InitKitsRequest,
    ProjectGenerator, TemplateSource, ValidationReport, ValidationSeverity, detect_project_stacks,
    infer_project_name,
};

#[derive(Debug, Parser)]
#[command(
    name = "nascore",
    version,
    about = "Technology-agnostic, composable, deterministic project scaffolding CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Create a new project from a blueprint interactively or via flags
    New {
        /// Project name (prompted interactively if omitted)
        name: Option<String>,

        /// Blueprint ID (e.g. dotnet.webapi, nextjs.app-router, node.api)
        #[arg(short, long, conflicts_with_all = ["stack", "project_type"])]
        blueprint: Option<String>,

        /// Technology stack ID (e.g. dotnet, nextjs, node)
        #[arg(short, long, conflicts_with = "blueprint")]
        stack: Option<String>,

        /// Project type within the selected stack (e.g. webapi, console, app-router)
        #[arg(
            short = 't',
            long = "type",
            value_name = "TYPE",
            conflicts_with = "blueprint",
            requires = "stack"
        )]
        project_type: Option<String>,

        /// Output directory (defaults to ./<name>)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Blueprint option in key=value format (repeatable, e.g. --opt tfm=net10.0)
        #[arg(long = "opt", value_name = "KEY=VALUE")]
        options: Vec<String>,

        /// Comma-separated feature IDs (e.g. auth.jwt,mod.healthchecks,mod.docker)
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

    /// Add one or more features to an existing Nascore-generated project
    Add {
        /// Feature ID(s) to add (e.g. mod.docker, sec.codeql, auth.jwt)
        #[arg(required = true, value_delimiter = ',')]
        features: Vec<String>,

        /// Path to the existing project directory (defaults to current directory)
        #[arg(short, long, default_value = ".")]
        dir: PathBuf,

        /// Preview planned file changes without writing to disk
        #[arg(long)]
        dry_run: bool,

        /// Remove <nascore:...> marker comments from newly created or modified files
        #[arg(long)]
        clean_markers: bool,

        /// Overwrite existing files on disk if a feature creates a file that already exists
        #[arg(long)]
        force: bool,
    },

    /// Dynamically add standalone project files & kits (.gitignore, Dockerfile, README, LICENSE, etc.) to any repo
    Init {
        /// Kit ID(s) to generate (prompted interactively if omitted; e.g. gitignore, docker, readme)
        #[arg(value_delimiter = ',')]
        kits: Vec<String>,

        /// Target directory (defaults to current directory)
        #[arg(short, long, default_value = ".")]
        dir: PathBuf,

        /// Project name override (defaults to target folder name)
        #[arg(short, long)]
        name: Option<String>,

        /// Stack(s) to tailor files for (auto-detected from directory if omitted; e.g. dotnet,node)
        #[arg(short, long, value_delimiter = ',')]
        stack: Vec<String>,

        /// Kit option in key=value format (repeatable, e.g. --opt license=MIT --opt port=8080)
        #[arg(long = "opt", value_name = "KEY=VALUE")]
        options: Vec<String>,

        /// Preview planned file changes without writing to disk
        #[arg(long)]
        dry_run: bool,

        /// Overwrite existing files on disk instead of failing or merging
        #[arg(long)]
        force: bool,

        /// Skip interactive prompts and use defaults/flags
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// List available stacks, blueprints, features, and kits in the catalog
    List {
        /// Show only blueprints
        #[arg(long, conflicts_with_all = ["features", "kits"])]
        blueprints: bool,

        /// Show only features
        #[arg(long, conflicts_with_all = ["blueprints", "kits"])]
        features: bool,

        /// Show only dynamic init kits
        #[arg(long, conflicts_with_all = ["blueprints", "features", "stack", "blueprint"])]
        kits: bool,

        /// Filter blueprints by stack ID (e.g. dotnet, nextjs, node)
        #[arg(short, long, conflicts_with = "blueprint")]
        stack: Option<String>,

        /// Filter features compatible with the given blueprint ID
        #[arg(short, long, conflicts_with = "stack")]
        blueprint: Option<String>,
    },

    /// Explain a blueprint or feature's purpose, options, pros, cons, and dependencies
    Explain {
        /// Blueprint or feature ID (e.g. dotnet.webapi, node.api, auth.jwt)
        id: String,
    },

    /// Check local toolchain availability for installed blueprints
    Doctor,

    /// Validate catalog manifests, templates, feature graph, slots, and dry-run plans
    Validate {
        /// Path to an external catalog directory (defaults to embedded catalog)
        #[arg(long)]
        catalog: Option<PathBuf>,

        /// Path to an external templates directory (defaults to embedded templates)
        #[arg(long)]
        templates: Option<PathBuf>,

        /// Output validation report as JSON (for CI integration)
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, String> {
    if let Commands::Validate {
        catalog,
        templates,
        json,
    } = cli.command
    {
        return handle_validate(catalog, templates, json);
    }

    let catalog = Catalog::load_default().map_err(|e| e.to_string())?;

    match cli.command {
        Commands::New {
            name,
            blueprint,
            stack,
            project_type,
            output,
            options,
            features,
            dry_run,
            clean_markers,
            yes,
        } => {
            handle_new(
                &catalog,
                name,
                blueprint,
                stack,
                project_type,
                output,
                &options,
                features,
                dry_run,
                clean_markers,
                yes,
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Add {
            features,
            dir,
            dry_run,
            clean_markers,
            force,
        } => {
            handle_add(&catalog, features, &dir, dry_run, clean_markers, force)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Init {
            kits,
            dir,
            name,
            stack,
            options,
            dry_run,
            force,
            yes,
        } => {
            handle_init(
                &catalog, kits, &dir, name, stack, &options, dry_run, force, yes,
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::List {
            blueprints,
            features,
            kits,
            stack,
            blueprint,
        } => {
            handle_list(
                &catalog,
                blueprints,
                features,
                kits,
                stack.as_deref(),
                blueprint.as_deref(),
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Explain { id } => {
            handle_explain(&catalog, &id)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Doctor => {
            handle_doctor(&catalog);
            Ok(ExitCode::SUCCESS)
        }
        Commands::Validate { .. } => unreachable!(),
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_new(
    catalog: &Catalog,
    name: Option<String>,
    blueprint: Option<String>,
    stack: Option<String>,
    project_type: Option<String>,
    output: Option<PathBuf>,
    raw_options: &[String],
    features: Option<Vec<String>>,
    dry_run: bool,
    clean_markers: bool,
    yes: bool,
) -> Result<(), String> {
    let selected_blueprint =
        resolve_blueprint_choice(catalog, blueprint, stack, project_type, yes)?;

    let project_name = match name {
        Some(n) if !n.trim().is_empty() => n,
        _ if yes => "MyProject".to_string(),
        _ => Text::new("Project name:")
            .with_default("MyProject")
            .prompt()
            .map_err(|e| e.to_string())?,
    };

    let mut option_map = parse_option_pairs(raw_options)?;
    if !yes {
        prompt_missing_options(selected_blueprint, &mut option_map)?;
    }

    let selected_features = match features {
        Some(list) => list
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        None if yes => selected_blueprint.default_features.clone(),
        None => {
            let compatible = catalog.features_for_blueprint(selected_blueprint);
            if compatible.is_empty() {
                Vec::new()
            } else {
                let options: Vec<String> = compatible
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
        }
    };

    let output_dir = output.unwrap_or_else(|| PathBuf::from(&project_name));

    let request = GenerationRequest {
        blueprint: selected_blueprint.id.clone(),
        project_name: project_name.clone(),
        output_dir: output_dir.clone(),
        options: option_map.clone(),
        features: selected_features.clone(),
        clean_markers,
    };

    let generator = ProjectGenerator::new(catalog);
    let plan = generator
        .plan_resolved(&request)
        .map_err(|e| e.to_string())?;

    println!("Blueprint: {} ({})", plan.blueprint_id, plan.stack);
    println!("Project:   {}", plan.project_name);
    if !plan.options.is_empty() {
        let formatted_opts: Vec<String> = plan
            .options
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        println!("Options:   {}", formatted_opts.join(", "));
    }
    println!(
        "Features:  {}",
        if plan.features.is_empty() {
            "(none)".to_string()
        } else {
            plan.features.join(", ")
        }
    );
    println!("Output:    {}", output_dir.display());
    println!("Files ({}):", plan.files.len());
    for path in plan.files.keys() {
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

    generator
        .write_plan(&output_dir, &plan)
        .map_err(|e| e.to_string())?;
    println!("\nDone! Project created at {}", output_dir.display());
    Ok(())
}

fn handle_add(
    catalog: &Catalog,
    features: Vec<String>,
    project_dir: &std::path::Path,
    dry_run: bool,
    clean_markers: bool,
    force: bool,
) -> Result<(), String> {
    let request = AddFeaturesRequest {
        project_dir: project_dir.to_path_buf(),
        features,
        clean_markers,
        force,
    };

    let generator = ProjectGenerator::new(catalog);
    let plan = generator.plan_add(&request).map_err(|e| e.to_string())?;

    println!("Blueprint: {} ({})", plan.blueprint_id, plan.stack);
    println!("Project:   {}", plan.project_name);
    println!("Directory: {}", project_dir.display());

    if !plan.already_installed.is_empty() {
        println!("Already installed: {}", plan.already_installed.join(", "));
    }

    if plan.is_noop() {
        println!("\nNothing to add. All requested features are already installed.");
        return Ok(());
    }

    println!("Adding:    {}", plan.added_features.join(", "));
    println!("Changes ({}):", plan.file_changes.len());
    for (path, (kind, _)) in &plan.file_changes {
        let symbol = match kind {
            FileChangeKind::Created => "+",
            FileChangeKind::Modified => "~",
        };
        println!("  {symbol} {path}");
    }

    if dry_run {
        println!("\nDry run complete. No files were written.");
        return Ok(());
    }

    generator
        .apply_add_plan(project_dir, &plan)
        .map_err(|e| e.to_string())?;
    println!("\nDone! Updated project at {}", project_dir.display());
    Ok(())
}

fn resolve_blueprint_choice(
    catalog: &Catalog,
    blueprint: Option<String>,
    stack: Option<String>,
    project_type: Option<String>,
    yes: bool,
) -> Result<&BlueprintDefinition, String> {
    if let Some(id) = blueprint {
        return catalog
            .blueprints
            .get(&id)
            .ok_or_else(|| format!("unknown blueprint: {id}"));
    }

    if let Some(stack_id) = stack {
        let stack_bps = catalog.blueprints_for_stack(&stack_id);
        if stack_bps.is_empty() {
            return Err(format!("unknown stack: {stack_id}"));
        }

        if let Some(type_id) = project_type {
            return catalog
                .find_blueprint_by_stack_and_type(&stack_id, &type_id)
                .ok_or_else(|| {
                    let available: Vec<&str> = stack_bps.iter().map(|b| b.id.as_str()).collect();
                    format!(
                        "unknown project type '{type_id}' for stack '{stack_id}' (available: {})",
                        available.join(", ")
                    )
                });
        }

        if yes {
            return Ok(stack_bps[0]);
        }

        return prompt_project_type_for_stack(&stack_bps);
    }

    let groups = catalog.stack_groups();
    if groups.is_empty() {
        return Err("no blueprints available in catalog".to_string());
    }

    if yes {
        return Ok(groups[0].blueprints[0]);
    }

    let stack_labels: Vec<String> = groups
        .iter()
        .map(|g| {
            let count = g.blueprints.len();
            let noun = if count == 1 { "type" } else { "types" };
            format!("{} ({}) — {} project {}", g.display_name, g.id, count, noun)
        })
        .collect();

    let picked_stack = Select::new("Select stack:", stack_labels.clone())
        .prompt()
        .map_err(|e| e.to_string())?;

    let selected_idx = stack_labels
        .iter()
        .position(|label| label == &picked_stack)
        .ok_or_else(|| format!("unknown stack selection: {picked_stack}"))?;

    prompt_project_type_for_stack(&groups[selected_idx].blueprints)
}

fn prompt_project_type_for_stack<'a>(
    blueprints: &[&'a BlueprintDefinition],
) -> Result<&'a BlueprintDefinition, String> {
    let labels: Vec<String> = blueprints
        .iter()
        .map(|bp| format!("{} — {}", bp.id, bp.display_name))
        .collect();

    let picked = Select::new("Select project type:", labels)
        .prompt()
        .map_err(|e| e.to_string())?;

    let picked_id = picked.split(" — ").next().unwrap_or("");
    blueprints
        .iter()
        .copied()
        .find(|bp| bp.id == picked_id)
        .ok_or_else(|| format!("unknown project type: {picked_id}"))
}

fn prompt_missing_options(
    blueprint: &BlueprintDefinition,
    option_map: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    for opt in &blueprint.options {
        if option_map.contains_key(&opt.name) {
            continue;
        }
        let prompt_label = format!("{}:", opt.label);
        let value = if opt.choices.is_empty() {
            let mut text = Text::new(&prompt_label);
            if let Some(def) = &opt.default {
                text = text.with_default(def);
            }
            text.prompt().map_err(|e| e.to_string())?
        } else {
            Select::new(&prompt_label, opt.choices.clone())
                .prompt()
                .map_err(|e| e.to_string())?
        };
        if !value.trim().is_empty() {
            option_map.insert(opt.name.clone(), value);
        }
    }
    Ok(())
}

fn parse_option_pairs(raw: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for item in raw {
        let Some((key, value)) = item.split_once('=') else {
            return Err(format!(
                "invalid option '{item}': expected KEY=VALUE format"
            ));
        };
        let key = key.trim();
        if key.is_empty() {
            return Err(format!("invalid option '{item}': key cannot be empty"));
        }
        map.insert(key.to_string(), value.trim().to_string());
    }
    Ok(map)
}

fn handle_list(
    catalog: &Catalog,
    only_blueprints: bool,
    only_features: bool,
    only_kits: bool,
    filter_stack: Option<&str>,
    filter_blueprint: Option<&str>,
) -> Result<(), String> {
    let show_blueprints = !only_features && !only_kits && filter_blueprint.is_none();
    let show_features = !only_blueprints && !only_kits;
    let show_kits =
        !only_blueprints && !only_features && filter_stack.is_none() && filter_blueprint.is_none();

    if show_blueprints {
        let groups = catalog.stack_groups();
        let filtered: Vec<_> = match filter_stack {
            Some(stack_id) => {
                let matching: Vec<_> = groups.into_iter().filter(|g| g.id == stack_id).collect();
                if matching.is_empty() {
                    return Err(format!("unknown stack: {stack_id}"));
                }
                matching
            }
            None => groups,
        };

        println!("BLUEPRINTS");
        for group in &filtered {
            println!("\n{} ({})", group.display_name, group.id);
            println!("  {:<22} {:<12} NAME", "ID", "CATEGORY");
            println!("  {}", "-".repeat(62));
            for bp in &group.blueprints {
                println!("  {:<22} {:<12} {}", bp.id, bp.category, bp.display_name);
            }
        }
    }

    if show_features {
        if show_blueprints {
            println!();
        }
        let features: Vec<&FeatureDefinition> = if let Some(bp_id) = filter_blueprint {
            let bp = catalog
                .blueprints
                .get(bp_id)
                .ok_or_else(|| format!("unknown blueprint: {bp_id}"))?;
            println!("FEATURES (compatible with {bp_id})");
            catalog.features_for_blueprint(bp)
        } else if let Some(stack_id) = filter_stack {
            let bps = catalog.blueprints_for_stack(stack_id);
            if bps.is_empty() {
                return Err(format!("unknown stack: {stack_id}"));
            }
            println!("FEATURES (compatible with stack {stack_id})");
            catalog
                .features
                .all()
                .into_iter()
                .filter(|f| bps.iter().any(|bp| f.supports_blueprint(bp)))
                .collect()
        } else {
            println!("FEATURES");
            catalog.features.all()
        };

        println!("{:<22} {:<12} {:<18} NAME", "ID", "CATEGORY", "SCOPE");
        println!("{}", "-".repeat(76));
        for feature in features {
            println!(
                "{:<22} {:<12} {:<18} {}",
                feature.id,
                feature.category,
                format_feature_scope(feature),
                feature.display_name
            );
        }
    }

    if show_kits {
        if show_blueprints || show_features {
            println!();
        }
        println!("KITS (for `nascore init` in any repo)");
        println!("{:<22} {:<14} NAME", "ID", "CATEGORY");
        println!("{}", "-".repeat(66));
        for kit in catalog.kits.all() {
            println!("{:<22} {:<14} {}", kit.id, kit.category, kit.display_name);
        }
    }

    Ok(())
}

fn format_feature_scope(feature: &FeatureDefinition) -> String {
    if feature.is_universal() {
        return "universal".to_string();
    }
    let mut parts = Vec::new();
    parts.extend(feature.blueprints.iter().cloned());
    parts.extend(feature.stacks.iter().map(|s| format!("stack:{s}")));
    parts.join(",")
}

fn handle_explain(catalog: &Catalog, id: &str) -> Result<(), String> {
    if let Some(bp) = catalog.blueprints.get(id) {
        println!("{} ({}) [blueprint]", bp.display_name, bp.id);
        println!(
            "Stack: {} | Category: {} | Tier: {}",
            bp.stack, bp.category, bp.tier
        );

        if let Some(summary) = bp.summary.get("en").or_else(|| bp.summary.get("tr")) {
            println!("\nSummary:\n  {summary}");
        }

        if !bp.options.is_empty() {
            println!("\nOptions:");
            for opt in &bp.options {
                let default_part = opt
                    .default
                    .as_deref()
                    .map_or_else(String::new, |d| format!(" (default: {d})"));
                let choices_part = if opt.choices.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", opt.choices.join(" | "))
                };
                println!(
                    "  - {}: {}{default_part}{choices_part}",
                    opt.name, opt.label
                );
            }
        }

        if !bp.required_tools.is_empty() {
            println!("\nRequired tools: {}", bp.required_tools.join(", "));
        }

        let compatible = catalog.features_for_blueprint(bp);
        if !compatible.is_empty() {
            let ids: Vec<&str> = compatible.iter().map(|f| f.id.as_str()).collect();
            println!("Compatible features: {}", ids.join(", "));
        }

        return Ok(());
    }

    if let Some(feature) = catalog.features.get(id) {
        println!("{} ({}) [feature]", feature.display_name, feature.id);
        println!(
            "Category: {} | Tier: {} | Scope: {}",
            feature.category,
            feature.tier,
            format_feature_scope(feature)
        );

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

        return Ok(());
    }

    if let Some(stack) = catalog.stacks.get(id) {
        println!("{} ({}) [stack]", stack.display_name, stack.id);
        if let Some(summary) = stack.summary.get("en").or_else(|| stack.summary.get("tr")) {
            println!("\nSummary:\n  {summary}");
        }
        let bps = catalog.blueprints_for_stack(&stack.id);
        if !bps.is_empty() {
            println!("\nProject types:");
            for bp in bps {
                println!("  - {}: {}", bp.id, bp.display_name);
            }
        }
        return Ok(());
    }

    if let Some(kit) = catalog.kits.get(id) {
        explain_kit(kit);
        return Ok(());
    }

    Err(format!("unknown stack, blueprint, feature, or kit: {id}"))
}

fn explain_kit(kit: &KitDefinition) {
    println!("{} ({}) [kit]", kit.display_name, kit.id);
    println!("Category: {} | Tier: {}", kit.category, kit.tier);
    if let Some(summary) = kit.summary.get("en").or_else(|| kit.summary.get("tr")) {
        println!("\nSummary:\n  {summary}");
    }
    if !kit.options.is_empty() {
        println!("\nOptions:");
        for opt in &kit.options {
            let default_part = opt
                .default
                .as_deref()
                .map_or_else(String::new, |d| format!(" (default: {d})"));
            let choices_part = if opt.choices.is_empty() {
                String::new()
            } else {
                format!(" [{}]", opt.choices.join(" | "))
            };
            println!(
                "  - {}: {}{default_part}{choices_part}",
                opt.name, opt.label
            );
        }
    }
    let targets: Vec<&str> = kit.files.iter().map(|f| f.target.as_str()).collect();
    println!("\nFiles: {}", targets.join(", "));
}

#[allow(clippy::too_many_arguments)]
fn handle_init(
    catalog: &Catalog,
    kits: Vec<String>,
    dir: &std::path::Path,
    name: Option<String>,
    stacks: Vec<String>,
    raw_options: &[String],
    dry_run: bool,
    force: bool,
    yes: bool,
) -> Result<(), String> {
    let selected_kit_ids = if kits.is_empty() {
        if yes {
            return Err(
                "no kits specified (pass kit IDs or omit --yes for interactive selection)"
                    .to_string(),
            );
        }
        let all_kits = catalog.kits.all();
        if all_kits.is_empty() {
            return Err("no kits available in catalog".to_string());
        }
        let labels: Vec<String> = all_kits
            .iter()
            .map(|k| format!("{:<16} [{}] {}", k.id, k.category, k.display_name))
            .collect();
        let picked = MultiSelect::new("Select files/kits to add to this project:", labels)
            .prompt()
            .map_err(|e| e.to_string())?;
        picked
            .into_iter()
            .filter_map(|label| label.split_whitespace().next().map(String::from))
            .collect()
    } else {
        kits
    };

    if selected_kit_ids.is_empty() {
        println!("No kits selected.");
        return Ok(());
    }

    let mut option_map = parse_option_pairs(raw_options)?;
    if !yes {
        let mut selected_defs: Vec<&KitDefinition> = Vec::new();
        for id in &selected_kit_ids {
            if let Some(kit) = catalog.kits.get(id) {
                selected_defs.push(kit);
            }
        }
        prompt_missing_kit_options(&selected_defs, &mut option_map)?;
    }

    let resolved_name = name.or_else(|| Some(infer_project_name(dir)));
    let resolved_stacks = if stacks.is_empty() {
        detect_project_stacks(dir)
    } else {
        stacks
    };

    let request = InitKitsRequest {
        project_dir: dir.to_path_buf(),
        project_name: resolved_name,
        stacks: resolved_stacks,
        kits: selected_kit_ids,
        options: option_map,
        force,
    };

    let generator = ProjectGenerator::new(catalog);
    let plan = generator.plan_init(&request).map_err(|e| e.to_string())?;
    print_init_plan(dir, &plan);

    if plan.is_noop() {
        println!("\nEverything is already up to date. No file changes needed.");
        return Ok(());
    }

    if dry_run {
        println!("\nDry run complete. No files were written.");
        return Ok(());
    }

    if !yes {
        let confirmed = Confirm::new("Apply these file changes?")
            .with_default(true)
            .prompt()
            .map_err(|e| e.to_string())?;
        if !confirmed {
            println!("Cancelled.");
            return Ok(());
        }
    }

    generator
        .apply_init_plan(dir, &plan)
        .map_err(|e| e.to_string())?;
    println!(
        "\nDone! Added {} kit(s) to {}.",
        plan.kits.len(),
        dir.display()
    );
    Ok(())
}

fn print_init_plan(dir: &std::path::Path, plan: &nascore_generator::InitKitsPlan) {
    println!("Project:   {}", plan.project_name);
    println!("Directory: {}", dir.display());
    println!(
        "Stacks:    {}",
        if plan.stacks.is_empty() {
            "(generic / auto)".to_string()
        } else {
            plan.stacks.join(", ")
        }
    );
    println!("Kits:      {}", plan.kits.join(", "));
    if !plan.options.is_empty() {
        let formatted: Vec<String> = plan
            .options
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        println!("Options:   {}", formatted.join(", "));
    }
    if !plan.file_changes.is_empty() || !plan.skipped_files.is_empty() {
        println!("File changes ({}):", plan.file_changes.len());
        for (path, (kind, _)) in &plan.file_changes {
            let prefix = match kind {
                FileChangeKind::Created => "+",
                FileChangeKind::Modified => "~",
            };
            println!("  {prefix} {path}");
        }
        for skipped in &plan.skipped_files {
            println!("  = {skipped} (already up to date)");
        }
    }
}

fn prompt_missing_kit_options(
    kits: &[&KitDefinition],
    option_map: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    for kit in kits {
        for opt in &kit.options {
            if option_map.contains_key(&opt.name) {
                continue;
            }
            let prompt_label = format!("[{}] {}:", kit.id, opt.label);
            let value = if opt.choices.is_empty() {
                let mut text = Text::new(&prompt_label);
                if let Some(def) = &opt.default {
                    text = text.with_default(def);
                }
                text.prompt().map_err(|e| e.to_string())?
            } else {
                Select::new(&prompt_label, opt.choices.clone())
                    .prompt()
                    .map_err(|e| e.to_string())?
            };
            if !value.trim().is_empty() {
                option_map.insert(opt.name.clone(), value);
            }
        }
    }
    Ok(())
}

fn handle_doctor(catalog: &Catalog) {
    let mut tool_names: BTreeSet<String> = ["git", "docker", "rustc"]
        .into_iter()
        .map(String::from)
        .collect();
    for bp in catalog.blueprints.all() {
        for tool in &bp.required_tools {
            tool_names.insert(tool.clone());
        }
    }

    for name in tool_names {
        let version_args: &[&str] = match name.as_str() {
            "go" => &["version"],
            "helm" => &["version", "--short"],
            "kubectl" => &["version", "--client"],
            _ => &["--version"],
        };
        match Command::new(&name).args(version_args).output() {
            Ok(out) if out.status.success() => {
                let version = String::from_utf8_lossy(&out.stdout);
                let first_line = version.lines().next().unwrap_or("ok").trim();
                println!("[OK]   {name:<10} {first_line}");
            }
            _ => {
                println!("[MISS] {name:<10} not found in PATH");
            }
        }
    }
}

fn build_validation_report(
    catalog_dir: Option<PathBuf>,
    templates_dir: Option<PathBuf>,
) -> ValidationReport {
    if let Some(ref dir) = templates_dir
        && !dir.is_dir()
    {
        return ValidationReport::from_load_error(format!(
            "templates directory not found: {}",
            dir.display()
        ));
    }

    let loaded_catalog = match catalog_dir {
        Some(dir) => CatalogLoader::load_catalog_from_directory(&dir),
        None => Catalog::load_default(),
    };

    match loaded_catalog {
        Ok(catalog) => {
            let templates = match templates_dir {
                Some(dir) => TemplateSource::Directory(dir),
                None => TemplateSource::Embedded,
            };
            CatalogValidator::validate(&catalog, &templates)
        }
        Err(err) => ValidationReport::from_load_error(err.to_string()),
    }
}

fn handle_validate(
    catalog_dir: Option<PathBuf>,
    templates_dir: Option<PathBuf>,
    json: bool,
) -> Result<ExitCode, String> {
    let report = build_validation_report(catalog_dir, templates_dir);

    if json {
        let serialized = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        println!("{serialized}");
    } else {
        print_validation_report(&report);
    }

    if report.is_valid() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

fn print_validation_report(report: &ValidationReport) {
    println!(
        "Validating catalog ({} stacks, {} blueprints, {} features, {} kits)...",
        report.stats.stacks, report.stats.blueprints, report.stats.features, report.stats.kits
    );

    let has_load_error = report.issues.iter().any(|i| i.code == "catalog.load");

    let sections: &[(&str, &[&str])] = &[
        ("Schema & manifest integrity", &["catalog.", "schema."]),
        (
            "Template existence, paths & MiniJinja syntax",
            &["template.", "path."],
        ),
        (
            "Feature graph references & cycle checks",
            &["graph.", "scope."],
        ),
        (
            "Patch marker slot & file collision checks",
            &["slot.", "file."],
        ),
        ("Package version coverage", &["package."]),
        ("Blueprint + feature dry-run plans", &["dry_run."]),
    ];

    for (label, prefixes) in sections {
        let err_count = report
            .errors()
            .filter(|i| prefixes.iter().any(|p| i.code.starts_with(p)))
            .count();
        let warn_count = report
            .warnings()
            .filter(|i| prefixes.iter().any(|p| i.code.starts_with(p)))
            .count();

        let status = if err_count > 0 {
            "FAIL"
        } else if has_load_error {
            "SKIP"
        } else if warn_count > 0 {
            "WARN"
        } else {
            "OK"
        };

        let detail = if has_load_error {
            String::new()
        } else {
            match *label {
                "Template existence, paths & MiniJinja syntax" => {
                    format!(" ({} templates)", report.stats.templates_checked)
                }
                "Blueprint + feature dry-run plans" => {
                    format!(" ({} combinations)", report.stats.dry_run_combinations)
                }
                _ => String::new(),
            }
        };

        println!("  [{status:<4}] {label}{detail}");
    }

    if !report.issues.is_empty() {
        println!();
        for issue in &report.issues {
            let tag = match issue.severity {
                ValidationSeverity::Error => "ERROR",
                ValidationSeverity::Warning => "WARN ",
            };
            println!(
                "  [{tag}] [{}] {}: {}",
                issue.code, issue.subject, issue.message
            );
        }
    }

    println!();
    if report.is_valid() {
        println!(
            "Catalog is valid ({} errors, {} warnings).",
            report.error_count, report.warning_count
        );
    } else {
        println!(
            "Catalog validation failed ({} errors, {} warnings).",
            report.error_count, report.warning_count
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_option_pairs_parses_valid_entries() {
        let opts = parse_option_pairs(&["tfm=net10.0".to_string(), "port=8080".to_string()])
            .expect("parse");
        assert_eq!(opts.get("tfm").map(String::as_str), Some("net10.0"));
        assert_eq!(opts.get("port").map(String::as_str), Some("8080"));
    }

    #[test]
    fn parse_option_pairs_rejects_missing_equals() {
        assert!(parse_option_pairs(&["invalid".to_string()]).is_err());
        assert!(parse_option_pairs(&["=value".to_string()]).is_err());
    }

    #[test]
    fn cli_new_dry_run_works_for_dotnet_and_node_blueprints() {
        let cli_dotnet = Cli::try_parse_from([
            "nascore",
            "new",
            "Shop",
            "--blueprint",
            "dotnet.webapi",
            "--opt",
            "tfm=net10.0",
            "--features",
            "auth.jwt,mod.healthchecks,mod.docker",
            "--dry-run",
            "--yes",
        ])
        .expect("parse dotnet cli");
        assert_eq!(
            run(cli_dotnet).expect("run dotnet dry-run"),
            ExitCode::SUCCESS
        );

        let cli_node = Cli::try_parse_from([
            "nascore",
            "new",
            "Billing",
            "--blueprint",
            "node.api",
            "--opt",
            "port=4000",
            "--features",
            "mod.docker",
            "--dry-run",
            "--yes",
        ])
        .expect("parse node cli");
        assert_eq!(run(cli_node).expect("run node dry-run"), ExitCode::SUCCESS);
    }

    #[test]
    fn cli_explain_handles_stacks_blueprints_and_features() {
        let stack_cli = Cli::try_parse_from(["nascore", "explain", "dotnet"]).expect("parse");
        assert_eq!(run(stack_cli).expect("explain stack"), ExitCode::SUCCESS);

        let bp_cli = Cli::try_parse_from(["nascore", "explain", "node.api"]).expect("parse");
        assert_eq!(run(bp_cli).expect("explain blueprint"), ExitCode::SUCCESS);

        let feat_cli = Cli::try_parse_from(["nascore", "explain", "auth.jwt"]).expect("parse");
        assert_eq!(run(feat_cli).expect("explain feature"), ExitCode::SUCCESS);
    }

    #[test]
    fn cli_new_supports_stack_and_type_flags_for_all_wave1_blueprints() {
        for (stack, project_type, name) in [
            ("dotnet", "webapi", "example-api"),
            ("dotnet", "console", "My Console"),
            ("dotnet", "desktop", "My Desktop"),
            ("dotnet", "maui", "My Mobile"),
            ("nextjs", "app-router", "My Web App"),
            ("nextjs", "static-site", "My Docs"),
            ("node", "api", "Billing"),
        ] {
            let cli = Cli::try_parse_from([
                "nascore",
                "new",
                name,
                "--stack",
                stack,
                "--type",
                project_type,
                "--dry-run",
                "--yes",
            ])
            .expect("parse stack/type cli");
            assert_eq!(run(cli).expect("run stack/type dry-run"), ExitCode::SUCCESS);
        }
    }

    #[test]
    fn cli_new_supports_stack_and_type_flags_for_all_wave2_blueprints() {
        for (stack, project_type, name) in [
            ("rust", "cli", "example-cli"),
            ("rust", "axum-api", "Order Service"),
            ("rust", "tauri-desktop", "Desk Notes"),
            ("rust", "embedded-no-std", "Sensor Node"),
            ("go", "api", "Inventory API"),
            ("go", "cli", "ops-tool"),
            ("embedded", "c-cmake", "Motor Controller"),
            ("python", "fastapi", "Analytics API"),
            ("python", "cli", "data-tool"),
        ] {
            let cli = Cli::try_parse_from([
                "nascore",
                "new",
                name,
                "--stack",
                stack,
                "--type",
                project_type,
                "--dry-run",
                "--yes",
            ])
            .expect("parse wave2 stack/type cli");
            assert_eq!(
                run(cli).expect("run wave2 stack/type dry-run"),
                ExitCode::SUCCESS
            );
        }

        for stack in ["rust", "go", "embedded", "python"] {
            let list_cli =
                Cli::try_parse_from(["nascore", "list", "--stack", stack]).expect("parse list");
            assert_eq!(run(list_cli).expect("list wave2 stack"), ExitCode::SUCCESS);

            let explain_cli =
                Cli::try_parse_from(["nascore", "explain", stack]).expect("parse explain");
            assert_eq!(
                run(explain_cli).expect("explain wave2 stack"),
                ExitCode::SUCCESS
            );
        }
    }

    #[test]
    fn cli_new_rejects_unknown_stack_or_type() {
        let bad_stack = Cli::try_parse_from([
            "nascore",
            "new",
            "App",
            "--stack",
            "unknown",
            "--type",
            "webapi",
            "--dry-run",
            "--yes",
        ])
        .expect("parse");
        assert!(run(bad_stack).unwrap_err().contains("unknown stack"));

        let bad_type = Cli::try_parse_from([
            "nascore",
            "new",
            "App",
            "--stack",
            "dotnet",
            "--type",
            "nope",
            "--dry-run",
            "--yes",
        ])
        .expect("parse");
        assert!(run(bad_type).unwrap_err().contains("unknown project type"));
    }

    #[test]
    fn cli_list_supports_stack_grouping_and_filtering() {
        let list_all = Cli::try_parse_from(["nascore", "list"]).expect("parse");
        assert_eq!(run(list_all).expect("list all"), ExitCode::SUCCESS);

        let list_dotnet =
            Cli::try_parse_from(["nascore", "list", "--stack", "dotnet"]).expect("parse");
        assert_eq!(run(list_dotnet).expect("list dotnet"), ExitCode::SUCCESS);

        let list_bad =
            Cli::try_parse_from(["nascore", "list", "--stack", "doesnotexist"]).expect("parse");
        assert!(run(list_bad).unwrap_err().contains("unknown stack"));
    }

    #[test]
    fn cli_new_rejects_unknown_blueprint_option() {
        let bad_cli = Cli::try_parse_from([
            "nascore",
            "new",
            "Shop",
            "--blueprint",
            "dotnet.webapi",
            "--opt",
            "tmf=net8.0",
            "--dry-run",
            "--yes",
        ])
        .expect("parse");
        let err = run(bad_cli).unwrap_err();
        assert!(err.contains("unknown option 'tmf'"));
    }

    #[test]
    fn cli_validate_succeeds_for_embedded_catalog_and_json_mode() {
        let cli = Cli::try_parse_from(["nascore", "validate"]).expect("parse validate");
        assert_eq!(run(cli).expect("run validate"), ExitCode::SUCCESS);

        let cli_json =
            Cli::try_parse_from(["nascore", "validate", "--json"]).expect("parse validate json");
        assert_eq!(run(cli_json).expect("run validate json"), ExitCode::SUCCESS);
    }

    #[test]
    fn cli_validate_returns_failure_for_broken_external_catalog() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cat_dir = temp.path().join("catalog");
        let tmpl_dir = temp.path().join("templates");
        std::fs::create_dir_all(cat_dir.join("blueprints")).expect("mkdir");
        std::fs::create_dir_all(&tmpl_dir).expect("mkdir");

        std::fs::write(
            cat_dir.join("blueprints/broken.yaml"),
            "kind: blueprint\nid: broken.app\ndisplayName: Broken\nstack: broken\nfiles:\n  - template: missing.sbn\n    target: out.txt\n",
        )
        .expect("write blueprint");

        let cli = Cli::try_parse_from([
            "nascore",
            "validate",
            "--catalog",
            cat_dir.to_str().expect("utf8 path"),
            "--templates",
            tmpl_dir.to_str().expect("utf8 path"),
        ])
        .expect("parse validate external");

        assert_eq!(run(cli).expect("run validate external"), ExitCode::FAILURE);
    }

    #[test]
    fn cli_validate_malformed_yaml_and_missing_templates_dir_produce_valid_json_error() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cat_dir = temp.path().join("catalog");
        std::fs::create_dir_all(cat_dir.join("blueprints")).expect("mkdir");
        std::fs::write(
            cat_dir.join("blueprints/malformed.yaml"),
            "kind: blueprint\nid: [unclosed\n",
        )
        .expect("write malformed yaml");

        let report = build_validation_report(Some(cat_dir.clone()), None);
        assert!(!report.is_valid());
        assert_eq!(report.error_count, 1);
        assert_eq!(report.issues[0].code, "catalog.load");

        let json_str = serde_json::to_string_pretty(&report).expect("serialize report");
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("parse json");
        assert_eq!(parsed["valid"], serde_json::Value::Bool(false));
        assert_eq!(parsed["issues"][0]["code"], "catalog.load");

        let cli_json = Cli::try_parse_from([
            "nascore",
            "validate",
            "--catalog",
            cat_dir.to_str().expect("utf8 path"),
            "--json",
        ])
        .expect("parse validate json");
        assert_eq!(run(cli_json).expect("run validate json"), ExitCode::FAILURE);

        let missing_templates = temp.path().join("no-such-templates");
        let cli_missing_tpl = Cli::try_parse_from([
            "nascore",
            "validate",
            "--templates",
            missing_templates.to_str().expect("utf8 path"),
        ])
        .expect("parse validate missing templates");
        assert_eq!(
            run(cli_missing_tpl).expect("run validate missing templates"),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn cli_new_supports_stack_and_type_flags_for_all_wave3_blueprints() {
        let cases = [
            ("terraform", "aws-module"),
            ("terraform", "multi-env"),
            ("k8s", "helm-chart"),
            ("microservices", "compose"),
            ("security", "python-scanner"),
        ];

        for (stack, project_type) in cases {
            let cli = Cli::try_parse_from([
                "nascore",
                "new",
                "DemoApp",
                "--stack",
                stack,
                "--type",
                project_type,
                "--features",
                "sec.codeql,mod.github-actions,mod.pre-commit",
                "--dry-run",
                "--yes",
            ])
            .expect("parse wave3 new");
            assert_eq!(run(cli).expect("run wave3 new"), ExitCode::SUCCESS);
        }
    }

    #[test]
    fn cli_add_end_to_end_dry_run_apply_idempotency_and_conflicts() {
        let temp = tempfile::tempdir().expect("tempdir");
        let project_dir = temp.path().join("Shop");
        let dir_str = project_dir.to_str().expect("utf8 path");

        // 1. Create a base dotnet.webapi project
        let new_cli = Cli::try_parse_from([
            "nascore",
            "new",
            "Shop",
            "--blueprint",
            "dotnet.webapi",
            "--output",
            dir_str,
            "--yes",
        ])
        .expect("parse new");
        assert_eq!(run(new_cli).expect("run new"), ExitCode::SUCCESS);
        assert!(project_dir.join("nascore.json").is_file());

        // 2. Dry-run add does not touch disk
        let dry_cli = Cli::try_parse_from([
            "nascore",
            "add",
            "auth.jwt,sec.codeql,mod.github-actions,mod.pre-commit",
            "--dir",
            dir_str,
            "--dry-run",
        ])
        .expect("parse add dry-run");
        assert_eq!(run(dry_cli).expect("run add dry-run"), ExitCode::SUCCESS);
        assert!(!project_dir.join(".github/workflows/codeql.yml").exists());
        assert!(!project_dir.join("src/Shop.Api/Auth/JwtOptions.cs").exists());

        // 3. Real add applies files, patches, json merges, packages, and updates nascore.json
        let add_cli = Cli::try_parse_from([
            "nascore",
            "add",
            "auth.jwt",
            "sec.codeql",
            "mod.github-actions",
            "mod.pre-commit",
            "--dir",
            dir_str,
        ])
        .expect("parse add");
        assert_eq!(run(add_cli).expect("run add"), ExitCode::SUCCESS);
        assert!(
            project_dir
                .join("src/Shop.Api/Auth/JwtOptions.cs")
                .is_file()
        );
        assert!(project_dir.join(".github/workflows/codeql.yml").is_file());
        assert!(project_dir.join(".github/workflows/ci.yml").is_file());
        assert!(project_dir.join(".pre-commit-config.yaml").is_file());

        // 4. Re-adding an already installed feature succeeds idempotently
        let repeat_cli = Cli::try_parse_from(["nascore", "add", "sec.codeql", "--dir", dir_str])
            .expect("parse repeat add");
        assert_eq!(run(repeat_cli).expect("run repeat add"), ExitCode::SUCCESS);

        // 5. Adding a conflicting feature fails cleanly
        let conflict_cli = Cli::try_parse_from(["nascore", "add", "auth.cookie", "--dir", dir_str])
            .expect("parse conflict add");
        let err = run(conflict_cli).unwrap_err();
        assert!(err.contains("cannot be used together"));
    }

    #[test]
    fn cli_add_protects_existing_files_unless_force_is_set() {
        let temp = tempfile::tempdir().expect("tempdir");
        let project_dir = temp.path().join("Billing");
        let dir_str = project_dir.to_str().expect("utf8 path");

        let new_cli = Cli::try_parse_from([
            "nascore",
            "new",
            "Billing",
            "--blueprint",
            "node.api",
            "--output",
            dir_str,
            "--yes",
        ])
        .expect("parse new");
        assert_eq!(run(new_cli).expect("run new"), ExitCode::SUCCESS);

        let ci_path = project_dir.join(".github/workflows/ci.yml");
        std::fs::create_dir_all(ci_path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&ci_path, "# hand-written ci\n").expect("write custom ci");

        let blocked_cli =
            Cli::try_parse_from(["nascore", "add", "mod.github-actions", "--dir", dir_str])
                .expect("parse add");
        let err = run(blocked_cli).unwrap_err();
        assert!(err.contains("already exists"));
        assert_eq!(
            std::fs::read_to_string(&ci_path).expect("read ci"),
            "# hand-written ci\n"
        );

        let forced_cli = Cli::try_parse_from([
            "nascore",
            "add",
            "mod.github-actions",
            "--dir",
            dir_str,
            "--force",
        ])
        .expect("parse add --force");
        assert_eq!(run(forced_cli).expect("run add --force"), ExitCode::SUCCESS);
        assert!(
            std::fs::read_to_string(&ci_path)
                .expect("read overwritten ci")
                .contains("Setup Node.js")
        );
    }

    #[test]
    fn cli_init_list_kits_and_explain_work_end_to_end() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path().join("AnyExistingRepo");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("package.json"), "{}\n").expect("pkg");
        let dir_str = dir.to_str().expect("utf8");

        let list_kits = Cli::try_parse_from(["nascore", "list", "--kits"]).expect("parse list");
        assert_eq!(run(list_kits).expect("run list --kits"), ExitCode::SUCCESS);

        let explain_kit =
            Cli::try_parse_from(["nascore", "explain", "gitignore"]).expect("parse explain");
        assert_eq!(
            run(explain_kit).expect("run explain gitignore"),
            ExitCode::SUCCESS
        );

        let init_dry = Cli::try_parse_from([
            "nascore",
            "init",
            "gitignore",
            "docker",
            "docker-compose",
            "dockerignore",
            "github-kit",
            "devcontainer",
            "--dir",
            dir_str,
            "--dry-run",
            "--yes",
        ])
        .expect("parse init dry-run");
        assert_eq!(run(init_dry).expect("run init dry-run"), ExitCode::SUCCESS);
        assert!(!dir.join("Dockerfile").exists());

        let init_apply = Cli::try_parse_from([
            "nascore",
            "init",
            "gitignore",
            "docker",
            "docker-compose",
            "dockerignore",
            "github-kit",
            "devcontainer",
            "--dir",
            dir_str,
            "--yes",
        ])
        .expect("parse init apply");
        assert_eq!(run(init_apply).expect("run init apply"), ExitCode::SUCCESS);
        assert!(dir.join(".gitignore").is_file());
        assert!(dir.join("Dockerfile").is_file());
        assert!(dir.join("docker-compose.yml").is_file());
        assert!(dir.join(".dockerignore").is_file());
        assert!(dir.join(".github/PULL_REQUEST_TEMPLATE.md").is_file());
        assert!(dir.join(".devcontainer/devcontainer.json").is_file());
    }
}
