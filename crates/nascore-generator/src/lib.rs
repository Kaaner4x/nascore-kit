use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use include_dir::{Dir, include_dir};
use minijinja::{Environment, context};
use nascore_catalog::{FeatureRegistry, PackageRef};
use nascore_engine::{FeatureResolver, ResolutionError};
use serde::Serialize;
use serde_json::{Map, Value};
use thiserror::Error;

static EMBEDDED_TEMPLATES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../templates");

#[derive(Debug, Error)]
pub enum GenerationError {
    #[error(transparent)]
    Resolution(#[from] ResolutionError),

    #[error("template not found: {0}")]
    TemplateNotFound(String),

    #[error("failed to render template '{template}': {message}")]
    TemplateRender { template: String, message: String },

    #[error("patch marker not found: {0}")]
    MarkerNotFound(String),

    #[error("patch target file not found in plan: {0}")]
    PatchTargetMissing(String),

    #[error("failed to merge json for '{file}': {message}")]
    JsonMerge { file: String, message: String },

    #[error("package '{package}' does not define a version for TFM '{tfm}'")]
    MissingPackageVersion { package: String, tfm: String },

    #[error("failed to write '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone)]
pub struct GenerationRequest {
    pub project_name: String,
    pub output_dir: PathBuf,
    pub tfm: String,
    pub features: Vec<String>,
    pub clean_markers: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NascoreManifest<'a> {
    nascore_version: &'static str,
    project_name: &'a str,
    tfm: &'a str,
    features: Vec<&'a str>,
}

pub struct PatchEngine;

impl PatchEngine {
    /// Inserts rendered content directly above the `<nascore:{slot}>` marker line,
    /// preserving the marker's indentation and keeping the marker intact.
    pub fn apply(text: &str, slot: &str, content: &str) -> Result<String, GenerationError> {
        let marker = format!("<nascore:{slot}>");
        let normalized = text.replace("\r\n", "\n");
        let mut lines: Vec<String> = normalized.split('\n').map(String::from).collect();

        let Some(index) = lines.iter().position(|line| line.contains(&marker)) else {
            return Err(GenerationError::MarkerNotFound(marker));
        };

        let marker_line = &lines[index];
        let indent_len = marker_line.len() - marker_line.trim_start().len();
        let indent = marker_line[..indent_len].to_string();

        let normalized_content = content.replace("\r\n", "\n");
        let trimmed = normalized_content.trim_end_matches('\n');
        let inserted: Vec<String> = trimmed
            .split('\n')
            .map(|l| {
                if l.is_empty() {
                    String::new()
                } else {
                    format!("{indent}{l}")
                }
            })
            .collect();

        lines.splice(index..index, inserted);
        Ok(lines.join("\n"))
    }

    /// Removes all `<nascore:...>` marker lines from generated text.
    #[must_use]
    pub fn clean_markers(text: &str) -> String {
        text.replace("\r\n", "\n")
            .split('\n')
            .filter(|line| !(line.contains("<nascore:") && line.contains('>')))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub struct JsonMerge;

impl JsonMerge {
    pub fn merge(
        base_json: &str,
        overlay_json: &str,
        file: &str,
    ) -> Result<String, GenerationError> {
        let mut base: Value =
            serde_json::from_str(base_json).map_err(|err| GenerationError::JsonMerge {
                file: file.to_string(),
                message: err.to_string(),
            })?;
        let overlay: Value =
            serde_json::from_str(overlay_json).map_err(|err| GenerationError::JsonMerge {
                file: file.to_string(),
                message: err.to_string(),
            })?;

        merge_values(&mut base, overlay);

        let mut formatted =
            serde_json::to_string_pretty(&base).map_err(|err| GenerationError::JsonMerge {
                file: file.to_string(),
                message: err.to_string(),
            })?;
        formatted.push('\n');
        Ok(formatted)
    }
}

fn merge_values(target: &mut Value, overlay: Value) {
    match (target, overlay) {
        (Value::Object(target_map), Value::Object(overlay_map)) => {
            merge_objects(target_map, overlay_map);
        }
        (target_slot, overlay_val) => {
            *target_slot = overlay_val;
        }
    }
}

fn merge_objects(target: &mut Map<String, Value>, overlay: Map<String, Value>) {
    for (key, value) in overlay {
        if let Some(existing) = target.get_mut(&key)
            && existing.is_object()
            && value.is_object()
        {
            merge_values(existing, value);
        } else {
            target.insert(key, value);
        }
    }
}

pub struct ProjectGenerator<'a> {
    registry: &'a FeatureRegistry,
}

impl<'a> ProjectGenerator<'a> {
    #[must_use]
    pub fn new(registry: &'a FeatureRegistry) -> Self {
        Self { registry }
    }

    pub fn plan(
        &self,
        request: &GenerationRequest,
    ) -> Result<BTreeMap<String, String>, GenerationError> {
        let features = FeatureResolver::resolve(&request.features, self.registry)?;

        let mut files = BTreeMap::new();
        let csproj_name = format!("{}.csproj", request.project_name);

        files.insert(
            csproj_name.clone(),
            render_template(
                "base/webapi/Project.csproj.sbn",
                &request.project_name,
                &request.tfm,
            )?,
        );
        files.insert(
            "Program.cs".to_string(),
            render_template(
                "base/webapi/Program.cs.sbn",
                &request.project_name,
                &request.tfm,
            )?,
        );
        files.insert(
            "appsettings.json".to_string(),
            render_template(
                "base/webapi/appsettings.json.sbn",
                &request.project_name,
                &request.tfm,
            )?,
        );

        for feature in &features {
            for file in &feature.files {
                let rendered =
                    render_template(&file.template, &request.project_name, &request.tfm)?;
                files.insert(file.target.clone(), rendered);
            }

            for patch in &feature.patches {
                let current = files
                    .get(&patch.file)
                    .ok_or_else(|| GenerationError::PatchTargetMissing(patch.file.clone()))?;
                let snippet =
                    render_template(&patch.template, &request.project_name, &request.tfm)?;
                let updated = PatchEngine::apply(current, &patch.slot, &snippet)?;
                files.insert(patch.file.clone(), updated);
            }

            for merge in &feature.json_merges {
                let current = files
                    .get(&merge.file)
                    .ok_or_else(|| GenerationError::PatchTargetMissing(merge.file.clone()))?;
                let overlay =
                    render_template(&merge.template, &request.project_name, &request.tfm)?;
                let updated = JsonMerge::merge(current, &overlay, &merge.file)?;
                files.insert(merge.file.clone(), updated);
            }
        }

        let all_packages: Vec<&PackageRef> =
            features.iter().flat_map(|f| f.packages.iter()).collect();
        if let Some(csproj) = files.get(&csproj_name) {
            let updated = add_packages_to_csproj(csproj, &all_packages, &request.tfm)?;
            files.insert(csproj_name, updated);
        }

        if request.clean_markers {
            for content in files.values_mut() {
                if content.contains("<nascore:") {
                    *content = PatchEngine::clean_markers(content);
                }
            }
        }

        let manifest = NascoreManifest {
            nascore_version: env!("CARGO_PKG_VERSION"),
            project_name: &request.project_name,
            tfm: &request.tfm,
            features: features.iter().map(|f| f.id.as_str()).collect(),
        };
        let mut manifest_json =
            serde_json::to_string_pretty(&manifest).map_err(|err| GenerationError::JsonMerge {
                file: "nascore.json".to_string(),
                message: err.to_string(),
            })?;
        manifest_json.push('\n');
        files.insert("nascore.json".to_string(), manifest_json);

        Ok(files)
    }

    pub fn generate(
        &self,
        request: &GenerationRequest,
    ) -> Result<BTreeMap<String, String>, GenerationError> {
        let files = self.plan(request)?;
        write_files_with_rollback(&request.output_dir, &files)?;
        Ok(files)
    }
}

fn write_files_with_rollback(
    output_dir: &Path,
    files: &BTreeMap<String, String>,
) -> Result<(), GenerationError> {
    let mut created_files = Vec::new();
    let dir_existed = output_dir.exists();

    for (relative, content) in files {
        let full_path = output_dir.join(relative);
        if let Some(parent) = full_path.parent()
            && let Err(source) = fs::create_dir_all(parent)
        {
            rollback(&created_files, output_dir, !dir_existed);
            return Err(GenerationError::Io {
                path: parent.display().to_string(),
                source,
            });
        }

        if let Err(source) = fs::write(&full_path, content) {
            rollback(&created_files, output_dir, !dir_existed);
            return Err(GenerationError::Io {
                path: full_path.display().to_string(),
                source,
            });
        }
        created_files.push(full_path);
    }

    Ok(())
}

fn rollback(created_files: &[PathBuf], output_dir: &Path, remove_root: bool) {
    for path in created_files.iter().rev() {
        let _ = fs::remove_file(path);
    }
    if remove_root {
        let _ = fs::remove_dir_all(output_dir);
    }
}

fn render_template(
    template_path: &str,
    project_name: &str,
    tfm: &str,
) -> Result<String, GenerationError> {
    let file = EMBEDDED_TEMPLATES
        .get_file(template_path)
        .ok_or_else(|| GenerationError::TemplateNotFound(template_path.to_string()))?;

    let source = file
        .contents_utf8()
        .ok_or_else(|| GenerationError::TemplateRender {
            template: template_path.to_string(),
            message: "template is not valid UTF-8".to_string(),
        })?;

    let mut env = Environment::new();
    env.add_template(template_path, source)
        .map_err(|err| GenerationError::TemplateRender {
            template: template_path.to_string(),
            message: err.to_string(),
        })?;

    let tmpl = env
        .get_template(template_path)
        .map_err(|err| GenerationError::TemplateRender {
            template: template_path.to_string(),
            message: err.to_string(),
        })?;

    tmpl.render(context!(project_name => project_name, tfm => tfm))
        .map_err(|err| GenerationError::TemplateRender {
            template: template_path.to_string(),
            message: err.to_string(),
        })
}

fn add_packages_to_csproj(
    csproj: &str,
    packages: &[&PackageRef],
    tfm: &str,
) -> Result<String, GenerationError> {
    if packages.is_empty() {
        return Ok(csproj.to_string());
    }

    let mut item_group = String::from("  <ItemGroup>\n");
    for package in packages {
        let version = package.versions_by_tfm.get(tfm).ok_or_else(|| {
            GenerationError::MissingPackageVersion {
                package: package.id.clone(),
                tfm: tfm.to_string(),
            }
        })?;
        let _ = writeln!(
            item_group,
            "    <PackageReference Include=\"{}\" Version=\"{version}\" />",
            package.id
        );
    }
    item_group.push_str("  </ItemGroup>\n");

    let normalized = csproj.replace("\r\n", "\n");
    if let Some(pos) = normalized.rfind("</Project>") {
        let mut updated = String::with_capacity(normalized.len() + item_group.len());
        updated.push_str(&normalized[..pos]);
        updated.push_str(&item_group);
        updated.push_str(&normalized[pos..]);
        if !updated.ends_with('\n') {
            updated.push('\n');
        }
        Ok(updated)
    } else {
        Ok(format!("{normalized}\n{item_group}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request(tfm: &str, features: &[&str], clean_markers: bool) -> GenerationRequest {
        GenerationRequest {
            project_name: "Shop".to_string(),
            output_dir: PathBuf::from("out"),
            tfm: tfm.to_string(),
            features: features.iter().map(|s| (*s).to_string()).collect(),
            clean_markers,
        }
    }

    #[test]
    fn plan_jwt_and_healthchecks_composes_program_cs() {
        let registry = FeatureRegistry::load_default().expect("registry");
        let generator = ProjectGenerator::new(&registry);

        let files = generator
            .plan(&sample_request(
                "net10.0",
                &["auth.jwt", "mod.healthchecks"],
                false,
            ))
            .expect("plan");

        let program = &files["Program.cs"];
        assert!(program.contains("using Shop.Auth;"));
        assert!(program.contains("AddJwtBearer"));
        assert!(program.contains("AddHealthChecks"));
        assert!(program.contains("MapHealthChecks"));
        assert!(program.contains("app.UseAuthentication();"));
        assert!(program.contains("<nascore:services>"));
        assert!(program.contains("Shop çalışıyor"));
        assert!(files.contains_key("nascore.json"));
    }

    #[test]
    fn plan_clean_markers_removes_marker_lines() {
        let registry = FeatureRegistry::load_default().expect("registry");
        let generator = ProjectGenerator::new(&registry);

        let files = generator
            .plan(&sample_request("net10.0", &["auth.jwt"], true))
            .expect("plan");

        assert!(!files["Program.cs"].contains("<nascore:"));
    }

    #[test]
    fn plan_jwt_adds_package_and_settings() {
        let registry = FeatureRegistry::load_default().expect("registry");
        let generator = ProjectGenerator::new(&registry);

        let files = generator
            .plan(&sample_request("net8.0", &["auth.jwt"], false))
            .expect("plan");

        assert!(files["Shop.csproj"].contains("Microsoft.AspNetCore.Authentication.JwtBearer"));
        assert!(files["Shop.csproj"].contains("Version=\"8.0.11\""));
        assert!(files["appsettings.json"].contains("\"Jwt\""));
        assert!(files["appsettings.json"].contains("\"Logging\""));
        assert!(files.contains_key("Auth/JwtOptions.cs"));
    }

    #[test]
    fn plan_conflicting_auth_fails() {
        let registry = FeatureRegistry::load_default().expect("registry");
        let generator = ProjectGenerator::new(&registry);

        let err = generator
            .plan(&sample_request(
                "net10.0",
                &["auth.jwt", "auth.cookie"],
                false,
            ))
            .unwrap_err();
        assert!(matches!(
            err,
            GenerationError::Resolution(ResolutionError::Conflict { .. })
        ));
    }

    #[test]
    fn generate_writes_files_to_disk() {
        let registry = FeatureRegistry::load_default().expect("registry");
        let generator = ProjectGenerator::new(&registry);
        let dir = tempfile::tempdir().expect("tempdir");

        let req = GenerationRequest {
            project_name: "Shop".to_string(),
            output_dir: dir.path().join("Shop"),
            tfm: "net10.0".to_string(),
            features: vec!["auth.jwt".to_string(), "mod.healthchecks".to_string()],
            clean_markers: false,
        };

        let files = generator.generate(&req).expect("generate");
        assert!(dir.path().join("Shop/Program.cs").is_file());
        assert!(dir.path().join("Shop/Auth/JwtOptions.cs").is_file());
        assert!(dir.path().join("Shop/nascore.json").is_file());
        assert_eq!(files.len(), 5);
    }

    #[test]
    fn json_merge_deep_merges_nested_objects() {
        let merged = JsonMerge::merge(
            r#"{"a":{"x":1},"b":2}"#,
            r#"{"a":{"y":3},"c":4}"#,
            "test.json",
        )
        .expect("merge");
        let parsed: Value = serde_json::from_str(&merged).expect("parse");
        assert_eq!(parsed["a"]["x"], 1);
        assert_eq!(parsed["a"]["y"], 3);
        assert_eq!(parsed["b"], 2);
        assert_eq!(parsed["c"], 4);
    }

    #[test]
    fn patch_engine_preserves_indentation_and_marker() {
        let base = "fn main() {\n    // <nascore:body>\n}\n";
        let patched = PatchEngine::apply(base, "body", "let x = 1;\nlet y = 2;").expect("patch");
        assert!(patched.contains("    let x = 1;\n    let y = 2;\n    // <nascore:body>"));
    }
}
