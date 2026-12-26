pub mod validator;

pub use validator::{
    CatalogValidator, ValidationIssue, ValidationReport, ValidationSeverity, ValidationStats,
};

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use include_dir::{Dir, include_dir};
use minijinja::{Environment, Value as JinjaValue};
use nascore_catalog::{Catalog, PackageFormat, PackageRef};
use nascore_engine::{BlueprintResolver, ResolutionError};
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

    #[error("blueprint '{blueprint}' does not define a packageTarget for feature packages")]
    PackageTargetMissing { blueprint: String },

    #[error("package '{package}' does not define a version for target '{target}'")]
    MissingPackageVersion { package: String, target: String },

    #[error("failed to inject packages into '{file}': {message}")]
    PackageInjection { file: String, message: String },

    #[error("unsafe target path: {0}")]
    UnsafeTargetPath(String),

    #[error("failed to write '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone)]
pub enum TemplateSource {
    Embedded,
    Directory(PathBuf),
}

impl TemplateSource {
    fn read(&self, template_path: &str) -> Result<String, GenerationError> {
        validate_relative_path(template_path)?;
        match self {
            Self::Embedded => {
                let file = EMBEDDED_TEMPLATES
                    .get_file(template_path)
                    .ok_or_else(|| GenerationError::TemplateNotFound(template_path.to_string()))?;
                file.contents_utf8().map(String::from).ok_or_else(|| {
                    GenerationError::TemplateRender {
                        template: template_path.to_string(),
                        message: "template is not valid UTF-8".to_string(),
                    }
                })
            }
            Self::Directory(root) => {
                let full_path = root.join(template_path);
                if !full_path.is_file() {
                    return Err(GenerationError::TemplateNotFound(template_path.to_string()));
                }
                fs::read_to_string(&full_path).map_err(|source| GenerationError::Io {
                    path: full_path.display().to_string(),
                    source,
                })
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct GenerationRequest {
    pub blueprint: String,
    pub project_name: String,
    pub output_dir: PathBuf,
    pub options: BTreeMap<String, String>,
    pub features: Vec<String>,
    pub clean_markers: bool,
}

#[derive(Debug, Clone)]
pub struct GenerationPlan {
    pub blueprint_id: String,
    pub stack: String,
    pub project_name: String,
    pub options: BTreeMap<String, String>,
    pub features: Vec<String>,
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NascoreManifest<'a> {
    nascore_version: &'static str,
    blueprint: &'a str,
    project_name: &'a str,
    options: &'a BTreeMap<String, String>,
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

pub struct PackageInjector;

impl PackageInjector {
    pub fn inject(
        format: PackageFormat,
        content: &str,
        packages: &[&PackageRef],
        target_key: Option<&str>,
        file: &str,
    ) -> Result<String, GenerationError> {
        if packages.is_empty() {
            return Ok(content.to_string());
        }

        let mut resolved = Vec::with_capacity(packages.len());
        for package in packages {
            let version = package.resolve_version(target_key).ok_or_else(|| {
                GenerationError::MissingPackageVersion {
                    package: package.id.clone(),
                    target: target_key.unwrap_or("<default>").to_string(),
                }
            })?;
            resolved.push((package.id.as_str(), version, package.dev));
        }

        match format {
            PackageFormat::Csproj => Ok(inject_csproj(content, &resolved)),
            PackageFormat::PackageJson => inject_package_json(content, &resolved, file),
            PackageFormat::CargoToml => Ok(inject_cargo_toml(content, &resolved)),
        }
    }
}

fn inject_csproj(csproj: &str, packages: &[(&str, &str, bool)]) -> String {
    let normalized = csproj.replace("\r\n", "\n");
    let mut deduped: Vec<(&str, &str)> = Vec::new();
    for &(id, version, _) in packages {
        if let Some(existing) = deduped
            .iter_mut()
            .find(|(existing_id, _)| existing_id.eq_ignore_ascii_case(id))
        {
            existing.1 = version;
        } else {
            deduped.push((id, version));
        }
    }

    let normalized_lower = normalized.to_ascii_lowercase();
    let to_add: Vec<(&str, &str)> = deduped
        .into_iter()
        .filter(|(id, _)| {
            let needle = format!("include=\"{}\"", id.to_ascii_lowercase());
            !normalized_lower.contains(&needle)
        })
        .collect();

    if to_add.is_empty() {
        return normalized;
    }

    let mut item_group = String::from("  <ItemGroup>\n");
    for (id, version) in to_add {
        let _ = writeln!(
            item_group,
            "    <PackageReference Include=\"{id}\" Version=\"{version}\" />"
        );
    }
    item_group.push_str("  </ItemGroup>\n");

    if let Some(pos) = normalized.rfind("</Project>") {
        let mut updated = String::with_capacity(normalized.len() + item_group.len());
        updated.push_str(&normalized[..pos]);
        updated.push_str(&item_group);
        updated.push_str(&normalized[pos..]);
        if !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated
    } else {
        format!("{normalized}\n{item_group}")
    }
}

fn inject_package_json(
    package_json: &str,
    packages: &[(&str, &str, bool)],
    file: &str,
) -> Result<String, GenerationError> {
    let mut doc: Value =
        serde_json::from_str(package_json).map_err(|err| GenerationError::PackageInjection {
            file: file.to_string(),
            message: err.to_string(),
        })?;

    let root = doc
        .as_object_mut()
        .ok_or_else(|| GenerationError::PackageInjection {
            file: file.to_string(),
            message: "root JSON value must be an object".to_string(),
        })?;

    for (id, version, is_dev) in packages {
        let section = if *is_dev {
            "devDependencies"
        } else {
            "dependencies"
        };
        let deps = root
            .entry(section)
            .or_insert_with(|| Value::Object(Map::new()));
        let deps_map = deps
            .as_object_mut()
            .ok_or_else(|| GenerationError::PackageInjection {
                file: file.to_string(),
                message: format!("'{section}' must be a JSON object"),
            })?;
        deps_map.insert((*id).to_string(), Value::String((*version).to_string()));
    }

    let mut formatted =
        serde_json::to_string_pretty(&doc).map_err(|err| GenerationError::PackageInjection {
            file: file.to_string(),
            message: err.to_string(),
        })?;
    formatted.push('\n');
    Ok(formatted)
}

fn inject_cargo_toml(cargo_toml: &str, packages: &[(&str, &str, bool)]) -> String {
    let mut normal: Vec<(&str, String)> = Vec::new();
    let mut dev: Vec<(&str, String)> = Vec::new();
    for &(id, version, is_dev) in packages {
        let target_list = if is_dev { &mut dev } else { &mut normal };
        let entry = format!("{id} = \"{version}\"");
        if let Some(existing) = target_list.iter_mut().find(|(k, _)| *k == id) {
            existing.1 = entry;
        } else {
            target_list.push((id, entry));
        }
    }

    let mut content = cargo_toml.replace("\r\n", "\n");
    if !normal.is_empty() {
        content = insert_toml_section_entries(&content, "[dependencies]", &normal);
    }
    if !dev.is_empty() {
        content = insert_toml_section_entries(&content, "[dev-dependencies]", &dev);
    }
    if !content.ends_with('\n') {
        content.push('\n');
    }
    content
}

fn insert_toml_section_entries(
    text: &str,
    section_header: &str,
    entries: &[(&str, String)],
) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    if let Some(section_idx) = lines.iter().position(|l| l.trim() == section_header) {
        let mut section_end = lines.len();
        for (offset, line) in lines.iter().enumerate().skip(section_idx + 1) {
            if line.trim_start().starts_with('[') {
                section_end = offset;
                break;
            }
        }

        let mut to_append = Vec::new();
        for (key, entry) in entries {
            let existing_pos = lines[section_idx + 1..section_end].iter().position(|line| {
                line.split_once('=')
                    .is_some_and(|(lhs, _)| lhs.trim() == *key)
            });
            if let Some(rel_idx) = existing_pos {
                lines[section_idx + 1 + rel_idx].clone_from(entry);
            } else {
                to_append.push(entry.clone());
            }
        }

        if !to_append.is_empty() {
            let mut insert_idx = section_end;
            while insert_idx > section_idx + 1 && lines[insert_idx - 1].trim().is_empty() {
                insert_idx -= 1;
            }
            lines.splice(insert_idx..insert_idx, to_append);
        }
        lines.join("\n")
    } else {
        let mut out = text.trim_end_matches('\n').to_string();
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(section_header);
        out.push('\n');
        for (_, entry) in entries {
            out.push_str(entry);
            out.push('\n');
        }
        out
    }
}

pub struct ProjectGenerator<'a> {
    catalog: &'a Catalog,
    templates: TemplateSource,
}

impl<'a> ProjectGenerator<'a> {
    #[must_use]
    pub fn new(catalog: &'a Catalog) -> Self {
        Self {
            catalog,
            templates: TemplateSource::Embedded,
        }
    }

    #[must_use]
    pub fn with_templates(catalog: &'a Catalog, templates: TemplateSource) -> Self {
        Self { catalog, templates }
    }

    pub fn plan(
        &self,
        request: &GenerationRequest,
    ) -> Result<BTreeMap<String, String>, GenerationError> {
        Ok(self.plan_resolved(request)?.files)
    }

    pub fn plan_resolved(
        &self,
        request: &GenerationRequest,
    ) -> Result<GenerationPlan, GenerationError> {
        let resolved = BlueprintResolver::resolve(
            &request.blueprint,
            &request.options,
            &request.features,
            self.catalog,
        )?;

        let feature_ids: Vec<&str> = resolved.features.iter().map(|f| f.id.as_str()).collect();
        let ctx = build_template_context(
            &request.project_name,
            &resolved.blueprint.id,
            &resolved.blueprint.stack,
            &resolved.options,
            &feature_ids,
        );

        let mut files = BTreeMap::new();

        for file in &resolved.blueprint.files {
            let target = render_inline(&file.target, &ctx, "blueprint.files.target")?;
            validate_relative_path(&target)?;
            let rendered = self.render_template(&file.template, &ctx)?;
            files.insert(target, rendered);
        }

        for feature in &resolved.features {
            self.apply_feature(feature, &ctx, &mut files)?;
        }

        let all_packages: Vec<&PackageRef> = resolved
            .features
            .iter()
            .flat_map(|f| f.packages.iter())
            .collect();

        if !all_packages.is_empty() {
            let pkg_target = resolved.blueprint.package_target.as_ref().ok_or_else(|| {
                GenerationError::PackageTargetMissing {
                    blueprint: resolved.blueprint.id.clone(),
                }
            })?;
            let target_file =
                render_inline(&pkg_target.file, &ctx, "blueprint.packageTarget.file")?;
            validate_relative_path(&target_file)?;

            let current = files
                .get(&target_file)
                .ok_or_else(|| GenerationError::PatchTargetMissing(target_file.clone()))?;

            let target_key = pkg_target
                .version_option
                .as_deref()
                .and_then(|opt| resolved.options.get(opt))
                .map(String::as_str);

            let updated = PackageInjector::inject(
                pkg_target.format,
                current,
                &all_packages,
                target_key,
                &target_file,
            )?;
            files.insert(target_file, updated);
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
            blueprint: &resolved.blueprint.id,
            project_name: &request.project_name,
            options: &resolved.options,
            features: feature_ids.clone(),
        };
        let mut manifest_json =
            serde_json::to_string_pretty(&manifest).map_err(|err| GenerationError::JsonMerge {
                file: "nascore.json".to_string(),
                message: err.to_string(),
            })?;
        manifest_json.push('\n');
        files.insert("nascore.json".to_string(), manifest_json);

        Ok(GenerationPlan {
            blueprint_id: resolved.blueprint.id.clone(),
            stack: resolved.blueprint.stack.clone(),
            project_name: request.project_name.clone(),
            options: resolved.options,
            features: feature_ids.into_iter().map(String::from).collect(),
            files,
        })
    }

    pub fn write_plan(
        &self,
        output_dir: &Path,
        plan: &GenerationPlan,
    ) -> Result<(), GenerationError> {
        write_files_with_rollback(output_dir, &plan.files)
    }

    fn apply_feature(
        &self,
        feature: &nascore_catalog::FeatureDefinition,
        ctx: &JinjaValue,
        files: &mut BTreeMap<String, String>,
    ) -> Result<(), GenerationError> {
        for file in &feature.files {
            let target = render_inline(&file.target, ctx, "feature.files.target")?;
            validate_relative_path(&target)?;
            let rendered = self.render_template(&file.template, ctx)?;
            files.insert(target, rendered);
        }

        for patch in &feature.patches {
            let target_file = render_inline(&patch.file, ctx, "feature.patches.file")?;
            validate_relative_path(&target_file)?;
            let current = files
                .get(&target_file)
                .ok_or_else(|| GenerationError::PatchTargetMissing(target_file.clone()))?;
            let snippet = self.render_template(&patch.template, ctx)?;
            let updated = PatchEngine::apply(current, &patch.slot, &snippet)?;
            files.insert(target_file, updated);
        }

        for merge in &feature.json_merges {
            let target_file = render_inline(&merge.file, ctx, "feature.jsonMerges.file")?;
            validate_relative_path(&target_file)?;
            let current = files
                .get(&target_file)
                .ok_or_else(|| GenerationError::PatchTargetMissing(target_file.clone()))?;
            let overlay = self.render_template(&merge.template, ctx)?;
            let updated = JsonMerge::merge(current, &overlay, &target_file)?;
            files.insert(target_file, updated);
        }

        Ok(())
    }

    pub fn generate(
        &self,
        request: &GenerationRequest,
    ) -> Result<BTreeMap<String, String>, GenerationError> {
        let files = self.plan(request)?;
        write_files_with_rollback(&request.output_dir, &files)?;
        Ok(files)
    }

    fn render_template(
        &self,
        template_path: &str,
        ctx: &JinjaValue,
    ) -> Result<String, GenerationError> {
        let source = self.templates.read(template_path)?;
        render_inline(&source, ctx, template_path)
    }
}

fn build_template_context(
    project_name: &str,
    blueprint: &str,
    stack: &str,
    options: &BTreeMap<String, String>,
    features: &[&str],
) -> JinjaValue {
    let mut map = BTreeMap::new();
    for (k, v) in options {
        map.insert(k.clone(), JinjaValue::from(v.as_str()));
    }
    map.insert("options".to_string(), JinjaValue::from_serialize(options));
    map.insert("project_name".to_string(), JinjaValue::from(project_name));
    map.insert("blueprint".to_string(), JinjaValue::from(blueprint));
    map.insert("stack".to_string(), JinjaValue::from(stack));
    map.insert("features".to_string(), JinjaValue::from_serialize(features));
    JinjaValue::from_serialize(&map)
}

fn render_inline(
    source: &str,
    ctx: &JinjaValue,
    template_name: &str,
) -> Result<String, GenerationError> {
    let mut env = Environment::new();
    env.add_template(template_name, source)
        .map_err(|err| GenerationError::TemplateRender {
            template: template_name.to_string(),
            message: err.to_string(),
        })?;

    let tmpl = env
        .get_template(template_name)
        .map_err(|err| GenerationError::TemplateRender {
            template: template_name.to_string(),
            message: err.to_string(),
        })?;

    tmpl.render(ctx)
        .map_err(|err| GenerationError::TemplateRender {
            template: template_name.to_string(),
            message: err.to_string(),
        })
}

fn validate_relative_path(path_str: &str) -> Result<(), GenerationError> {
    if path_str.trim().is_empty() {
        return Err(GenerationError::UnsafeTargetPath(path_str.to_string()));
    }
    if path_str
        .split(['/', '\\'])
        .any(|seg| seg == "." || seg == "..")
    {
        return Err(GenerationError::UnsafeTargetPath(path_str.to_string()));
    }
    let path = Path::new(path_str);
    if path.is_absolute() {
        return Err(GenerationError::UnsafeTargetPath(path_str.to_string()));
    }
    let mut has_normal = false;
    for component in path.components() {
        match component {
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => {
                return Err(GenerationError::UnsafeTargetPath(path_str.to_string()));
            }
            Component::Normal(_) => has_normal = true,
        }
    }
    if !has_normal {
        return Err(GenerationError::UnsafeTargetPath(path_str.to_string()));
    }
    Ok(())
}

fn write_files_with_rollback(
    output_dir: &Path,
    files: &BTreeMap<String, String>,
) -> Result<(), GenerationError> {
    let mut created_files = Vec::new();
    let dir_existed = output_dir.exists();

    for (relative, content) in files {
        validate_relative_path(relative)?;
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

#[cfg(test)]
mod tests {
    use nascore_catalog::{
        BlueprintDefinition, FeatureDefinition, FileTemplate, PackageTarget, PatchTemplate,
    };

    use super::*;

    fn dotnet_request(tfm: &str, features: &[&str], clean_markers: bool) -> GenerationRequest {
        let mut options = BTreeMap::new();
        options.insert("tfm".to_string(), tfm.to_string());
        GenerationRequest {
            blueprint: "dotnet.webapi".to_string(),
            project_name: "Shop".to_string(),
            output_dir: PathBuf::from("out"),
            options,
            features: features.iter().map(|s| (*s).to_string()).collect(),
            clean_markers,
        }
    }

    #[test]
    fn plan_dotnet_jwt_and_healthchecks_composes_program_cs() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let files = generator
            .plan(&dotnet_request(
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
        assert!(files["nascore.json"].contains("\"blueprint\": \"dotnet.webapi\""));
    }

    #[test]
    fn plan_clean_markers_removes_marker_lines() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let files = generator
            .plan(&dotnet_request("net10.0", &["auth.jwt"], true))
            .expect("plan");

        assert!(!files["Program.cs"].contains("<nascore:"));
    }

    #[test]
    fn plan_dotnet_jwt_adds_package_and_settings() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let files = generator
            .plan(&dotnet_request("net8.0", &["auth.jwt"], false))
            .expect("plan");

        assert!(files["Shop.csproj"].contains("Microsoft.AspNetCore.Authentication.JwtBearer"));
        assert!(files["Shop.csproj"].contains("Version=\"8.0.11\""));
        assert!(files["appsettings.json"].contains("\"Jwt\""));
        assert!(files["appsettings.json"].contains("\"Logging\""));
        assert!(files.contains_key("Auth/JwtOptions.cs"));
    }

    #[test]
    fn plan_node_blueprint_with_universal_docker_feature() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let mut options = BTreeMap::new();
        options.insert("port".to_string(), "8080".to_string());

        let req = GenerationRequest {
            blueprint: "node.api".to_string(),
            project_name: "BillingApi".to_string(),
            output_dir: PathBuf::from("out"),
            options,
            features: vec!["mod.docker".to_string()],
            clean_markers: false,
        };

        let files = generator.plan(&req).expect("plan");
        assert!(files.contains_key("package.json"));
        assert!(files["package.json"].contains("\"name\": \"billingapi\""));
        assert!(files["package.json"].contains("\">=\"") || files["package.json"].contains(">=22"));
        assert!(files["src/index.mjs"].contains("8080"));
        assert!(files[".env.example"].contains("PORT=8080"));
        assert!(files["docker-compose.yml"].contains("container_name: billingapi"));
        assert!(files["nascore.json"].contains("\"blueprint\": \"node.api\""));
    }

    #[test]
    fn plan_incompatible_feature_for_blueprint_fails() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let req = GenerationRequest {
            blueprint: "node.api".to_string(),
            project_name: "BillingApi".to_string(),
            output_dir: PathBuf::from("out"),
            options: BTreeMap::new(),
            features: vec!["auth.jwt".to_string()],
            clean_markers: false,
        };

        let err = generator.plan(&req).unwrap_err();
        assert!(matches!(
            err,
            GenerationError::Resolution(ResolutionError::IncompatibleFeature { .. })
        ));
    }

    #[test]
    fn plan_conflicting_auth_fails() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let err = generator
            .plan(&dotnet_request(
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
    fn custom_rust_blueprint_with_external_templates_and_cargo_packages() {
        let tpl_dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            tpl_dir.path().join("Cargo.toml.sbn"),
            "[package]\nname = \"{{ project_name | lower }}\"\nversion = \"0.1.0\"\n\n[dependencies]\n",
        )
        .expect("write cargo");
        fs::write(
            tpl_dir.path().join("main.rs.sbn"),
            "fn main() {\n    // <nascore:body>\n}\n",
        )
        .expect("write main");
        fs::write(
            tpl_dir.path().join("log.sbn"),
            "println!(\"logging enabled\");",
        )
        .expect("write log");

        let mut bp = BlueprintDefinition::minimal("rust.cli", "Rust CLI", "rust");
        bp.files.push(FileTemplate {
            template: "Cargo.toml.sbn".to_string(),
            target: "Cargo.toml".to_string(),
        });
        bp.files.push(FileTemplate {
            template: "main.rs.sbn".to_string(),
            target: "src/main.rs".to_string(),
        });
        bp.package_target = Some(PackageTarget {
            file: "Cargo.toml".to_string(),
            format: PackageFormat::CargoToml,
            version_option: None,
        });

        let mut feat = FeatureDefinition::minimal("rust.tracing", "Tracing");
        feat.stacks.push("rust".to_string());
        feat.packages.push(PackageRef {
            id: "tracing".to_string(),
            version: Some("0.1".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        });
        feat.packages.push(PackageRef {
            id: "insta".to_string(),
            version: Some("1.40".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: true,
        });
        feat.patches.push(PatchTemplate {
            file: "src/main.rs".to_string(),
            slot: "body".to_string(),
            template: "log.sbn".to_string(),
        });

        let catalog = Catalog::new([bp], [feat]).expect("catalog");
        let generator = ProjectGenerator::with_templates(
            &catalog,
            TemplateSource::Directory(tpl_dir.path().to_path_buf()),
        );

        let req = GenerationRequest {
            blueprint: "rust.cli".to_string(),
            project_name: "DemoTool".to_string(),
            output_dir: PathBuf::from("out"),
            options: BTreeMap::new(),
            features: vec!["rust.tracing".to_string()],
            clean_markers: false,
        };

        let files = generator.plan(&req).expect("plan");
        assert!(files["Cargo.toml"].contains("tracing = \"0.1\""));
        assert!(files["Cargo.toml"].contains("[dev-dependencies]\ninsta = \"1.40\""));
        assert!(files["src/main.rs"].contains("    println!(\"logging enabled\");"));
    }

    #[test]
    fn package_injector_supports_package_json_deps_and_dev_deps() {
        let base = r#"{"name":"demo","dependencies":{}}"#;
        let p1 = PackageRef {
            id: "express".to_string(),
            version: Some("^5.0.0".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        };
        let p2 = PackageRef {
            id: "vitest".to_string(),
            version: Some("^3.0.0".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: true,
        };

        let out = PackageInjector::inject(
            PackageFormat::PackageJson,
            base,
            &[&p1, &p2],
            None,
            "package.json",
        )
        .expect("inject");
        let parsed: Value = serde_json::from_str(&out).expect("parse");
        assert_eq!(parsed["dependencies"]["express"], "^5.0.0");
        assert_eq!(parsed["devDependencies"]["vitest"], "^3.0.0");
    }

    #[test]
    fn unsafe_target_path_is_rejected() {
        assert!(validate_relative_path("../escape.txt").is_err());
        assert!(validate_relative_path("/etc/passwd").is_err());
        assert!(validate_relative_path("").is_err());
        assert!(validate_relative_path(".").is_err());
        assert!(validate_relative_path("./").is_err());
        assert!(validate_relative_path("./Program.cs").is_err());
        assert!(validate_relative_path("src/./index.mjs").is_err());
        assert!(validate_relative_path("src/index.mjs").is_ok());
    }

    #[test]
    fn external_template_source_rejects_path_traversal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let source = TemplateSource::Directory(dir.path().to_path_buf());
        let err = source.read("../secret.txt").unwrap_err();
        assert!(matches!(err, GenerationError::UnsafeTargetPath(_)));
    }

    #[test]
    fn package_injector_deduplicates_cargo_toml_and_csproj() {
        let base_cargo = "[package]\nname = \"demo\"\n\n[dependencies]\nserde = \"1.0.0\"\n";
        let p1 = PackageRef {
            id: "serde".to_string(),
            version: Some("1.0.210".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        };
        let p2 = PackageRef {
            id: "serde".to_string(),
            version: Some("1.0.215".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        };
        let out_cargo = PackageInjector::inject(
            PackageFormat::CargoToml,
            base_cargo,
            &[&p1, &p2],
            None,
            "Cargo.toml",
        )
        .expect("cargo inject");
        assert_eq!(out_cargo.matches("serde =").count(), 1);
        assert!(out_cargo.contains("serde = \"1.0.215\""));

        let base_csproj = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n  <ItemGroup>\n    <PackageReference Include=\"Existing.Pkg\" Version=\"1.0.0\" />\n  </ItemGroup>\n</Project>\n";
        let c1 = PackageRef {
            id: "Existing.Pkg".to_string(),
            version: Some("2.0.0".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        };
        let c2 = PackageRef {
            id: "New.Pkg".to_string(),
            version: Some("1.0.0".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        };
        let c3 = PackageRef {
            id: "new.pkg".to_string(),
            version: Some("1.2.0".to_string()),
            versions_by_target: BTreeMap::new(),
            dev: false,
        };
        let out_csproj = PackageInjector::inject(
            PackageFormat::Csproj,
            base_csproj,
            &[&c1, &c2, &c3],
            None,
            "Demo.csproj",
        )
        .expect("csproj inject");
        assert_eq!(out_csproj.matches("Existing.Pkg").count(), 1);
        assert_eq!(out_csproj.matches("Version=\"1.2.0\"").count(), 1);
        assert!(!out_csproj.contains("Version=\"1.0.0\" />\n    <PackageReference Include=\"New"));
    }

    #[test]
    fn generate_writes_files_to_disk() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);
        let dir = tempfile::tempdir().expect("tempdir");

        let mut options = BTreeMap::new();
        options.insert("tfm".to_string(), "net10.0".to_string());

        let req = GenerationRequest {
            blueprint: "dotnet.webapi".to_string(),
            project_name: "Shop".to_string(),
            output_dir: dir.path().join("Shop"),
            options,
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
