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

#[test]
fn snapshot_dotnet_console() {
    let output = render_scenario(
        "dotnet.console",
        "example-cli",
        &[("tfm", "net10.0")],
        &[],
        false,
    );
    insta::assert_snapshot!("dotnet_console", output);
}

#[test]
fn snapshot_dotnet_desktop() {
    let output = render_scenario(
        "dotnet.desktop",
        "My Desk App",
        &[("tfm", "net10.0")],
        &[],
        false,
    );
    insta::assert_snapshot!("dotnet_desktop", output);
}

#[test]
fn snapshot_dotnet_maui() {
    let output = render_scenario(
        "dotnet.maui",
        "Field Tracker",
        &[("tfm", "net10.0")],
        &[],
        false,
    );
    insta::assert_snapshot!("dotnet_maui", output);
}

#[test]
fn snapshot_nextjs_app_router() {
    let output = render_scenario(
        "nextjs.app-router",
        "My Web App",
        &[("node_version", "22"), ("port", "3000")],
        &["mod.docker"],
        false,
    );
    insta::assert_snapshot!("nextjs_app_router", output);
}

#[test]
fn snapshot_nextjs_static_site() {
    let output = render_scenario(
        "nextjs.static-site",
        "example-docs",
        &[("node_version", "22"), ("port", "3000")],
        &[],
        false,
    );
    insta::assert_snapshot!("nextjs_static_site", output);
}

#[test]
fn snapshot_rust_cli() {
    let output = render_scenario(
        "rust.cli",
        "example-cli",
        &[("rust_edition", "2024")],
        &[],
        false,
    );
    insta::assert_snapshot!("rust_cli", output);
}

#[test]
fn snapshot_rust_axum_api() {
    let output = render_scenario(
        "rust.axum-api",
        "Order Service",
        &[("rust_edition", "2024"), ("port", "8080")],
        &["mod.docker"],
        false,
    );
    insta::assert_snapshot!("rust_axum_api", output);
}

#[test]
fn snapshot_rust_tauri_desktop() {
    let output = render_scenario(
        "rust.tauri-desktop",
        "Desk Notes",
        &[("rust_edition", "2024"), ("port", "1420")],
        &[],
        false,
    );
    insta::assert_snapshot!("rust_tauri_desktop", output);
}

#[test]
fn snapshot_rust_embedded_no_std() {
    let output = render_scenario(
        "rust.embedded-no-std",
        "Sensor Node",
        &[
            ("target_triple", "thumbv7em-none-eabihf"),
            ("rust_edition", "2024"),
        ],
        &[],
        false,
    );
    insta::assert_snapshot!("rust_embedded_no_std", output);
}

#[test]
fn snapshot_go_api() {
    let output = render_scenario(
        "go.api",
        "Inventory API",
        &[
            ("go_version", "1.24"),
            ("port", "8080"),
            ("module_prefix", "github.com/acme"),
        ],
        &["mod.docker"],
        false,
    );
    insta::assert_snapshot!("go_api", output);
}

#[test]
fn snapshot_go_cli() {
    let output = render_scenario(
        "go.cli",
        "ops-tool",
        &[("go_version", "1.24"), ("module_prefix", "github.com/acme")],
        &[],
        false,
    );
    insta::assert_snapshot!("go_cli", output);
}

#[test]
fn snapshot_embedded_c_cmake() {
    let output = render_scenario(
        "embedded.c-cmake",
        "Motor Controller",
        &[("c_standard", "11")],
        &[],
        false,
    );
    insta::assert_snapshot!("embedded_c_cmake", output);
}

#[test]
fn snapshot_python_fastapi() {
    let output = render_scenario(
        "python.fastapi",
        "Analytics API",
        &[("python_version", "3.12"), ("port", "8000")],
        &["mod.docker"],
        true,
    );
    insta::assert_snapshot!("python_fastapi", output);
}

#[test]
fn snapshot_python_cli() {
    let output = render_scenario(
        "python.cli",
        "data-tool",
        &[("python_version", "3.12")],
        &[],
        false,
    );
    insta::assert_snapshot!("python_cli", output);
}

#[test]
fn snapshot_terraform_aws_module() {
    let output = render_scenario(
        "terraform.aws-module",
        "Artifacts Store",
        &[
            ("terraform_version", "1.10"),
            ("aws_region", "eu-central-1"),
        ],
        &["mod.github-actions", "mod.pre-commit"],
        false,
    );
    insta::assert_snapshot!("terraform_aws_module", output);
}

#[test]
fn snapshot_terraform_multi_env() {
    let output = render_scenario(
        "terraform.multi-env",
        "Core Infra",
        &[
            ("terraform_version", "1.10"),
            ("aws_region", "eu-central-1"),
        ],
        &[],
        false,
    );
    insta::assert_snapshot!("terraform_multi_env", output);
}

#[test]
fn snapshot_k8s_helm_chart() {
    let output = render_scenario(
        "k8s.helm-chart",
        "Orders Service",
        &[("app_port", "8080"), ("replica_count", "2")],
        &["mod.github-actions"],
        false,
    );
    insta::assert_snapshot!("k8s_helm_chart", output);
}

#[test]
fn snapshot_microservices_compose() {
    let output = render_scenario(
        "microservices.compose",
        "Commerce Mesh",
        &[("gateway_port", "8080"), ("node_version", "22")],
        &["sec.codeql", "mod.github-actions"],
        false,
    );
    insta::assert_snapshot!("microservices_compose", output);
}

#[test]
fn snapshot_security_python_scanner() {
    let output = render_scenario(
        "security.python-scanner",
        "Audit Guard",
        &[("python_version", "3.12")],
        &["sec.codeql", "mod.github-actions", "mod.pre-commit"],
        false,
    );
    insta::assert_snapshot!("security_python_scanner", output);
}
