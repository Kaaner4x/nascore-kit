use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use nascore_catalog::Catalog;
use nascore_generator::{GenerationPlan, GenerationRequest, ProjectGenerator};

fn format_plan_for_snapshot(plan: &GenerationPlan) -> String {
    let version_needle = format!("\"nascoreVersion\": \"{}\"", env!("CARGO_PKG_VERSION"));
    let mut out = String::new();
    for (idx, (path, content)) in plan.files.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let _ = writeln!(out, "=== FILE: {path} ===");
        let normalized = content.replace("\r\n", "\n");
        let redacted = if path == "nascore.json" {
            normalized.replace(&version_needle, "\"nascoreVersion\": \"<VERSION>\"")
        } else {
            normalized
        };
        out.push_str(&redacted);
        if !redacted.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

fn render_scenario(
    blueprint: &str,
    project_name: &str,
    options: &[(&str, &str)],
    features: &[&str],
    clean_markers: bool,
) -> String {
    let catalog = Catalog::load_default().expect("embedded catalog");
    let generator = ProjectGenerator::new(&catalog);
    let request = GenerationRequest {
        blueprint: blueprint.to_string(),
        project_name: project_name.to_string(),
        output_dir: PathBuf::from("snapshot-out"),
        options: options
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<BTreeMap<_, _>>(),
        features: features.iter().map(|s| (*s).to_string()).collect(),
        clean_markers,
    };

    let plan = generator.plan_resolved(&request).expect("plan_resolved");
    format_plan_for_snapshot(&plan)
}

#[test]
fn snapshot_dotnet_webapi_jwt_and_healthchecks() {
    let output = render_scenario(
        "dotnet.webapi",
        "Shop",
        &[("tfm", "net10.0")],
        &["auth.jwt", "mod.healthchecks"],
        false,
    );
    insta::assert_snapshot!("dotnet_webapi_jwt_and_healthchecks", output);
}

#[test]
fn snapshot_dotnet_webapi_cookie_clean_markers() {
    let output = render_scenario(
        "dotnet.webapi",
        "Portal",
        &[("tfm", "net8.0")],
        &["auth.cookie"],
        true,
    );
    insta::assert_snapshot!("dotnet_webapi_cookie_clean_markers", output);
}

#[test]
fn snapshot_node_api_with_docker() {
    let output = render_scenario(
        "node.api",
        "Billing",
        &[("node_version", "22"), ("port", "4000")],
        &["mod.docker"],
        false,
    );
    insta::assert_snapshot!("node_api_with_docker", output);
}

#[test]
fn snapshot_dotnet_webapi_with_docker() {
    let output = render_scenario(
        "dotnet.webapi",
        "Shop",
        &[("tfm", "net10.0")],
        &["mod.docker"],
        false,
    );
    insta::assert_snapshot!("dotnet_webapi_with_docker", output);
}
