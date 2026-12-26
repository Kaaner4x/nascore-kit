use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use inquire::{Confirm, MultiSelect, Select, Text};
use nascore_catalog::{BlueprintDefinition, Catalog, CatalogLoader, FeatureDefinition};
use nascore_generator::{
    CatalogValidator, GenerationRequest, ProjectGenerator, TemplateSource, ValidationReport,
    ValidationSeverity,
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

        /// Blueprint ID (e.g. dotnet.webapi, node.api)
        #[arg(short, long)]
        blueprint: Option<String>,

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

    /// List available blueprints and features in the catalog
    List {
        /// Show only blueprints
        #[arg(long, conflicts_with = "features")]
        blueprints: bool,

        /// Show only features
        #[arg(long, conflicts_with = "blueprints")]
        features: bool,

        /// Filter features compatible with the given blueprint ID
        #[arg(short, long)]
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
                output,
                &options,
                features,
                dry_run,
                clean_markers,
                yes,
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::List {
            blueprints,
            features,
            blueprint,
        } => {
            handle_list(&catalog, blueprints, features, blueprint.as_deref())?;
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
    output: Option<PathBuf>,
    raw_options: &[String],
    features: Option<Vec<String>>,
    dry_run: bool,
    clean_markers: bool,
    yes: bool,
) -> Result<(), String> {
    let selected_blueprint = resolve_blueprint_choice(catalog, blueprint, yes)?;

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

fn resolve_blueprint_choice(
    catalog: &Catalog,
    blueprint: Option<String>,
    yes: bool,
) -> Result<&BlueprintDefinition, String> {
    if let Some(id) = blueprint {
        return catalog
            .blueprints
            .get(&id)
            .ok_or_else(|| format!("unknown blueprint: {id}"));
    }

    let all = catalog.blueprints.all();
    if all.is_empty() {
        return Err("no blueprints available in catalog".to_string());
    }

    if yes {
        return Ok(all[0]);
    }

    let labels: Vec<String> = all
        .iter()
        .map(|bp| format!("{} — {} [{}]", bp.id, bp.display_name, bp.stack))
        .collect();

    let picked = Select::new("Blueprint:", labels)
        .prompt()
        .map_err(|e| e.to_string())?;

    let picked_id = picked.split(" — ").next().unwrap_or("");
    catalog
        .blueprints
        .get(picked_id)
        .ok_or_else(|| format!("unknown blueprint: {picked_id}"))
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
    filter_blueprint: Option<&str>,
) -> Result<(), String> {
    let show_blueprints = !only_features && filter_blueprint.is_none();
    let show_features = !only_blueprints;

    if show_blueprints {
        println!("BLUEPRINTS");
        println!("{:<22} {:<12} {:<12} NAME", "ID", "STACK", "CATEGORY");
        println!("{}", "-".repeat(70));
        for bp in catalog.blueprints.all() {
            println!(
                "{:<22} {:<12} {:<12} {}",
                bp.id, bp.stack, bp.category, bp.display_name
            );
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

    Err(format!("unknown blueprint or feature: {id}"))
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
        match Command::new(&name).arg("--version").output() {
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
        "Validating catalog ({} blueprints, {} features)...",
        report.stats.blueprints, report.stats.features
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
        ("Patch marker slot checks", &["slot."]),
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
    fn cli_explain_handles_blueprints_and_features() {
        let bp_cli = Cli::try_parse_from(["nascore", "explain", "node.api"]).expect("parse");
        assert_eq!(run(bp_cli).expect("explain blueprint"), ExitCode::SUCCESS);

        let feat_cli = Cli::try_parse_from(["nascore", "explain", "auth.jwt"]).expect("parse");
        assert_eq!(run(feat_cli).expect("explain feature"), ExitCode::SUCCESS);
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
}
