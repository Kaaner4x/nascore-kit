pub mod validator;

pub use validator::{
    CatalogValidator, ValidationIssue, ValidationReport, ValidationSeverity, ValidationStats,
};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};

use include_dir::{Dir, include_dir};
use minijinja::{Environment, Value as JinjaValue};
use nascore_catalog::{Catalog, KitMergeStrategy, PackageFormat, PackageRef};
use nascore_engine::{BlueprintResolver, ResolutionError};
use serde::{Deserialize, Serialize};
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

    #[error("nascore.json not found in '{0}' (is this a Nascore-generated project?)")]
    ManifestNotFound(String),

    #[error("invalid nascore.json at '{path}': {message}")]
    InvalidManifest { path: String, message: String },

    #[error("no features specified to add")]
    NoFeaturesRequested,

    #[error("no kits specified to initialize")]
    NoKitsRequested,

    #[error("unknown kit: {0}")]
    UnknownKit(String),

    #[error("invalid option '{option}' for kit '{kit}': {message}")]
    InvalidKitOption {
        kit: String,
        option: String,
        message: String,
    },

    #[error("target file already exists: '{0}' (re-run with --force to overwrite)")]
    FileAlreadyExists(String),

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
pub struct InitKitsRequest {
    pub project_dir: PathBuf,
    pub project_name: Option<String>,
    pub stacks: Vec<String>,
    pub kits: Vec<String>,
    pub options: BTreeMap<String, String>,
    pub force: bool,
}

#[derive(Debug, Clone)]
pub struct InitKitsPlan {
    pub project_name: String,
    pub stacks: Vec<String>,
    pub kits: Vec<String>,
    pub options: BTreeMap<String, String>,
    pub file_changes: BTreeMap<String, (FileChangeKind, String)>,
    pub skipped_files: Vec<String>,
}

impl InitKitsPlan {
    #[must_use]
    pub fn is_noop(&self) -> bool {
        self.file_changes.is_empty()
    }
}

/// Detects technology stacks present in `dir` by inspecting top-level (and `src/`) marker files.
#[must_use]
pub fn detect_project_stacks(dir: &Path) -> Vec<String> {
    let mut found = BTreeSet::new();
    let entries = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect::<Vec<_>>();

    let has_ext = |ext: &str| {
        entries.iter().any(|name| {
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        })
    };
    let has_file = |target: &str| entries.iter().any(|name| name.eq_ignore_ascii_case(target));

    if has_ext("sln") || has_ext("csproj") || has_file("Directory.Build.props") {
        found.insert("dotnet".to_string());
    }
    if has_file("next.config.ts") || has_file("next.config.mjs") || has_file("next.config.js") {
        found.insert("nextjs".to_string());
        found.insert("node".to_string());
    } else if has_file("package.json") {
        found.insert("node".to_string());
    }
    if has_file("Cargo.toml") || dir.join("src-tauri/Cargo.toml").is_file() {
        found.insert("rust".to_string());
    }
    if has_file("go.mod") {
        found.insert("go".to_string());
    }
    if has_file("pyproject.toml") || has_file("requirements.txt") {
        found.insert("python".to_string());
    }
    if has_file("CMakeLists.txt") {
        found.insert("embedded".to_string());
    }
    if has_ext("tf") {
        found.insert("terraform".to_string());
    }
    if has_file("Chart.yaml") {
        found.insert("k8s".to_string());
    }
    if has_file("docker-compose.yml")
        || has_file("docker-compose.yaml")
        || has_file("compose.yml")
        || has_file("Dockerfile")
    {
        found.insert("docker".to_string());
    }

    found.into_iter().collect()
}

/// Infers a sensible project name from the directory's folder name (falling back to `"MyProject"`).
#[must_use]
pub fn infer_project_name(dir: &Path) -> String {
    let canonical = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    canonical
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .map_or_else(|| "MyProject".to_string(), String::from)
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    pub nascore_version: String,
    pub blueprint: String,
    pub project_name: String,
    #[serde(default)]
    pub options: BTreeMap<String, String>,
    #[serde(default)]
    pub features: Vec<String>,
}

impl ProjectManifest {
    pub fn load(project_dir: &Path) -> Result<Self, GenerationError> {
        let manifest_path = project_dir.join("nascore.json");
        if !manifest_path.is_file() {
            return Err(GenerationError::ManifestNotFound(
                project_dir.display().to_string(),
            ));
        }

        let raw = fs::read_to_string(&manifest_path).map_err(|source| GenerationError::Io {
            path: manifest_path.display().to_string(),
            source,
        })?;

        let manifest: Self =
            serde_json::from_str(&raw).map_err(|err| GenerationError::InvalidManifest {
                path: manifest_path.display().to_string(),
                message: err.to_string(),
            })?;

        if manifest.blueprint.trim().is_empty() {
            return Err(GenerationError::InvalidManifest {
                path: manifest_path.display().to_string(),
                message: "'blueprint' cannot be empty".to_string(),
            });
        }
        if manifest.project_name.trim().is_empty() {
            return Err(GenerationError::InvalidManifest {
                path: manifest_path.display().to_string(),
                message: "'projectName' cannot be empty".to_string(),
            });
        }

        Ok(manifest)
    }

    pub fn to_pretty_json(&self) -> Result<String, GenerationError> {
        let mut out =
            serde_json::to_string_pretty(self).map_err(|err| GenerationError::JsonMerge {
                file: "nascore.json".to_string(),
                message: err.to_string(),
            })?;
        out.push('\n');
        Ok(out)
    }
}

#[derive(Debug, Clone)]
pub struct AddFeaturesRequest {
    pub project_dir: PathBuf,
    pub features: Vec<String>,
    pub clean_markers: bool,
    pub force: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileChangeKind {
    Created,
    Modified,
}

#[derive(Debug, Clone)]
pub struct AddFeaturesPlan {
    pub blueprint_id: String,
    pub stack: String,
    pub project_name: String,
    pub already_installed: Vec<String>,
    pub added_features: Vec<String>,
    pub final_features: Vec<String>,
    pub file_changes: BTreeMap<String, (FileChangeKind, String)>,
}

impl AddFeaturesPlan {
    #[must_use]
    pub fn is_noop(&self) -> bool {
        self.added_features.is_empty()
    }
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

        let final_features: Vec<String> = feature_ids.into_iter().map(String::from).collect();
        let manifest = ProjectManifest {
            nascore_version: env!("CARGO_PKG_VERSION").to_string(),
            blueprint: resolved.blueprint.id.clone(),
            project_name: request.project_name.clone(),
            options: resolved.options.clone(),
            features: final_features.clone(),
        };
        files.insert("nascore.json".to_string(), manifest.to_pretty_json()?);

        Ok(GenerationPlan {
            blueprint_id: resolved.blueprint.id.clone(),
            stack: resolved.blueprint.stack.clone(),
            project_name: request.project_name.clone(),
            options: resolved.options,
            features: final_features,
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

    pub fn plan_add(
        &self,
        request: &AddFeaturesRequest,
    ) -> Result<AddFeaturesPlan, GenerationError> {
        let requested = dedup_requested_features(&request.features)?;

        let manifest = ProjectManifest::load(&request.project_dir)?;

        let mut combined = manifest.features.clone();
        combined.extend(requested.iter().cloned());

        let resolved = BlueprintResolver::resolve(
            &manifest.blueprint,
            &manifest.options,
            &combined,
            self.catalog,
        )?;

        let existing_set: BTreeSet<&str> = manifest.features.iter().map(String::as_str).collect();
        let already_installed: Vec<String> = requested
            .iter()
            .filter(|id| existing_set.contains(id.as_str()))
            .cloned()
            .collect();

        let new_features: Vec<&nascore_catalog::FeatureDefinition> = resolved
            .features
            .iter()
            .copied()
            .filter(|f| !existing_set.contains(f.id.as_str()))
            .collect();

        let final_features: Vec<String> = resolved.features.iter().map(|f| f.id.clone()).collect();

        if new_features.is_empty() {
            return Ok(AddFeaturesPlan {
                blueprint_id: resolved.blueprint.id.clone(),
                stack: resolved.blueprint.stack.clone(),
                project_name: manifest.project_name,
                already_installed,
                added_features: Vec::new(),
                final_features: manifest.features,
                file_changes: BTreeMap::new(),
            });
        }

        let final_feature_refs: Vec<&str> = final_features.iter().map(String::as_str).collect();
        let ctx = build_template_context(
            &manifest.project_name,
            &resolved.blueprint.id,
            &resolved.blueprint.stack,
            &resolved.options,
            &final_feature_refs,
        );

        let mut staged: BTreeMap<String, (FileChangeKind, String)> = BTreeMap::new();

        for feature in &new_features {
            self.apply_feature_for_add(
                feature,
                &ctx,
                &request.project_dir,
                request.force,
                &mut staged,
            )?;
        }

        let new_packages: Vec<&PackageRef> = new_features
            .iter()
            .flat_map(|f| f.packages.iter())
            .collect();
        inject_packages_for_add(
            resolved.blueprint,
            &resolved.options,
            &new_packages,
            &ctx,
            &request.project_dir,
            &mut staged,
        )?;

        if request.clean_markers {
            for (_, content) in staged.values_mut() {
                if content.contains("<nascore:") {
                    *content = PatchEngine::clean_markers(content);
                }
            }
        }

        let updated_manifest = ProjectManifest {
            nascore_version: env!("CARGO_PKG_VERSION").to_string(),
            blueprint: resolved.blueprint.id.clone(),
            project_name: manifest.project_name.clone(),
            options: resolved.options,
            features: final_features.clone(),
        };
        staged.insert(
            "nascore.json".to_string(),
            (FileChangeKind::Modified, updated_manifest.to_pretty_json()?),
        );

        let added_features = new_features.iter().map(|f| f.id.clone()).collect();

        Ok(AddFeaturesPlan {
            blueprint_id: resolved.blueprint.id.clone(),
            stack: resolved.blueprint.stack.clone(),
            project_name: manifest.project_name,
            already_installed,
            added_features,
            final_features,
            file_changes: staged,
        })
    }

    pub fn apply_add_plan(
        &self,
        project_dir: &Path,
        plan: &AddFeaturesPlan,
    ) -> Result<(), GenerationError> {
        if plan.is_noop() {
            return Ok(());
        }
        write_add_changes_with_rollback(project_dir, &plan.file_changes)
    }

    pub fn add_features(
        &self,
        request: &AddFeaturesRequest,
    ) -> Result<AddFeaturesPlan, GenerationError> {
        let plan = self.plan_add(request)?;
        self.apply_add_plan(&request.project_dir, &plan)?;
        Ok(plan)
    }

    pub fn plan_init(&self, request: &InitKitsRequest) -> Result<InitKitsPlan, GenerationError> {
        let mut seen = BTreeSet::new();
        let mut kit_ids = Vec::new();
        for raw in &request.kits {
            let trimmed = raw.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
                kit_ids.push(trimmed.to_string());
            }
        }
        if kit_ids.is_empty() {
            return Err(GenerationError::NoKitsRequested);
        }

        let mut selected_kits = Vec::with_capacity(kit_ids.len());
        for id in &kit_ids {
            let kit = self
                .catalog
                .kits
                .get(id)
                .ok_or_else(|| GenerationError::UnknownKit(id.clone()))?;
            selected_kits.push(kit);
        }

        let resolved_options = resolve_kit_options(&kit_ids, &selected_kits, &request.options)?;

        let project_name = request
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(|| infer_project_name(&request.project_dir), String::from);

        let stacks = if request.stacks.is_empty() {
            detect_project_stacks(&request.project_dir)
        } else {
            let mut s = BTreeSet::new();
            for st in &request.stacks {
                let t = st.trim().to_ascii_lowercase();
                if !t.is_empty() {
                    s.insert(t);
                }
            }
            s.into_iter().collect()
        };

        let ctx = build_kit_template_context(&project_name, &stacks, &resolved_options);
        let mut staged: BTreeMap<String, (FileChangeKind, String)> = BTreeMap::new();
        let mut skipped_files = Vec::new();

        for kit in &selected_kits {
            for file in &kit.files {
                let target = render_inline(&file.target, &ctx, "kit.files.target")?;
                validate_relative_path(&target)?;
                let rendered = self.render_template(&file.template, &ctx)?;

                let existing_content = if let Some((_, content)) = staged.get(&target) {
                    Some(content.clone())
                } else {
                    let full = request.project_dir.join(&target);
                    if full.is_file() {
                        Some(
                            fs::read_to_string(&full).map_err(|source| GenerationError::Io {
                                path: full.display().to_string(),
                                source,
                            })?,
                        )
                    } else {
                        None
                    }
                };

                match (existing_content, file.merge, request.force) {
                    (None, _, _) => {
                        staged.insert(target, (FileChangeKind::Created, rendered));
                    }
                    (Some(_), _, true) => {
                        let kind = determine_change_kind(&staged, &request.project_dir, &target);
                        staged.insert(target, (kind, rendered));
                    }
                    (Some(existing), KitMergeStrategy::AppendLines, false) => {
                        if let Some(merged) = merge_append_lines(&existing, &rendered) {
                            let kind =
                                determine_change_kind(&staged, &request.project_dir, &target);
                            staged.insert(target, (kind, merged));
                        } else {
                            skipped_files.push(target);
                        }
                    }
                    (Some(_), KitMergeStrategy::Error, false) => {
                        return Err(GenerationError::FileAlreadyExists(target));
                    }
                }
            }
        }

        Ok(InitKitsPlan {
            project_name,
            stacks,
            kits: kit_ids,
            options: resolved_options,
            file_changes: staged,
            skipped_files,
        })
    }

    pub fn apply_init_plan(
        &self,
        project_dir: &Path,
        plan: &InitKitsPlan,
    ) -> Result<(), GenerationError> {
        if plan.is_noop() {
            return Ok(());
        }
        write_add_changes_with_rollback(project_dir, &plan.file_changes)
    }

    pub fn init_kits(&self, request: &InitKitsRequest) -> Result<InitKitsPlan, GenerationError> {
        let plan = self.plan_init(request)?;
        self.apply_init_plan(&request.project_dir, &plan)?;
        Ok(plan)
    }

    fn apply_feature_for_add(
        &self,
        feature: &nascore_catalog::FeatureDefinition,
        ctx: &JinjaValue,
        project_dir: &Path,
        force: bool,
        staged: &mut BTreeMap<String, (FileChangeKind, String)>,
    ) -> Result<(), GenerationError> {
        for file in &feature.files {
            let target = render_inline(&file.target, ctx, "feature.files.target")?;
            validate_relative_path(&target)?;
            if !force && !staged.contains_key(&target) && project_dir.join(&target).is_file() {
                return Err(GenerationError::FileAlreadyExists(target));
            }
            let rendered = self.render_template(&file.template, ctx)?;
            let kind = determine_change_kind(staged, project_dir, &target);
            staged.insert(target, (kind, rendered));
        }

        for patch in &feature.patches {
            let target_file = render_inline(&patch.file, ctx, "feature.patches.file")?;
            validate_relative_path(&target_file)?;
            let current = load_staged_or_disk(staged, project_dir, &target_file)?;
            let snippet = self.render_template(&patch.template, ctx)?;
            let updated = PatchEngine::apply(&current, &patch.slot, &snippet)?;
            let kind = determine_change_kind(staged, project_dir, &target_file);
            staged.insert(target_file, (kind, updated));
        }

        for merge in &feature.json_merges {
            let target_file = render_inline(&merge.file, ctx, "feature.jsonMerges.file")?;
            validate_relative_path(&target_file)?;
            let current = load_staged_or_disk(staged, project_dir, &target_file)?;
            let overlay = self.render_template(&merge.template, ctx)?;
            let updated = JsonMerge::merge(&current, &overlay, &target_file)?;
            let kind = determine_change_kind(staged, project_dir, &target_file);
            staged.insert(target_file, (kind, updated));
        }

        Ok(())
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

/// Maps common Latin/Turkish/European diacritics to ASCII equivalents while
/// preserving case so camelCase and acronym boundaries remain intact.
fn transliterate_to_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii() {
            out.push(ch);
            continue;
        }
        let mapped = match ch {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => "A",
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
            'Æ' => "Ae",
            'æ' => "ae",
            'Ç' | 'Ć' | 'Č' => "C",
            'ç' | 'ć' | 'č' => "c",
            'Ď' | 'Đ' => "D",
            'ď' | 'đ' => "d",
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ę' | 'Ě' => "E",
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ę' | 'ě' => "e",
            'Ğ' | 'Ĝ' | 'Ġ' => "G",
            'ğ' | 'ĝ' | 'ġ' => "g",
            'Ì' | 'Í' | 'Î' | 'Ï' | 'İ' | 'Ī' | 'Į' => "I",
            'ì' | 'í' | 'î' | 'ï' | 'ı' | 'ī' | 'į' => "i",
            'Ł' => "L",
            'ł' => "l",
            'Ñ' | 'Ń' | 'Ň' => "N",
            'ñ' | 'ń' | 'ň' => "n",
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ő' => "O",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
            'Œ' => "Oe",
            'œ' => "oe",
            'Ř' | 'Ŕ' => "R",
            'ř' | 'ŕ' => "r",
            'Ş' | 'Ś' | 'Š' => "S",
            'ş' | 'ś' | 'š' => "s",
            'ß' => "ss",
            'Ť' | 'Ţ' => "T",
            'ť' | 'ţ' => "t",
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ů' | 'Ű' | 'Ų' => "U",
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' | 'ų' => "u",
            'Ý' | 'Ÿ' => "Y",
            'ý' | 'ÿ' => "y",
            'Ź' | 'Ż' | 'Ž' => "Z",
            'ź' | 'ż' | 'ž' => "z",
            _ => " ",
        };
        out.push_str(mapped);
    }
    out
}

/// Splits an arbitrary project name into ASCII alphanumeric word tokens, respecting
/// separators (`-`, `_`, whitespace, symbols) as well as camelCase and acronym boundaries.
fn split_identifier_words(input: &str) -> Vec<String> {
    let ascii = transliterate_to_ascii(input);
    let mut words = Vec::new();
    let chars: Vec<char> = ascii.chars().collect();
    let mut current = String::new();

    for (idx, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }

        if !current.is_empty() && ch.is_ascii_uppercase() {
            let prev = chars[idx - 1];
            let next_is_lower = chars.get(idx + 1).is_some_and(char::is_ascii_lowercase);
            if prev.is_ascii_lowercase()
                || prev.is_ascii_digit()
                || (prev.is_ascii_uppercase() && next_is_lower)
            {
                words.push(std::mem::take(&mut current));
            }
        }

        current.push(ch);
    }

    if !current.is_empty() {
        words.push(current);
    }

    words
}

/// Converts a project name to a valid ASCII `PascalCase` identifier (e.g. `example-project` -> `ExampleProject`).
/// Ensures the result is non-empty and does not start with a digit so it is valid in C# namespaces/filenames.
#[must_use]
pub fn to_pascal_case(input: &str) -> String {
    let words = split_identifier_words(input);
    if words.is_empty() {
        return "App".to_string();
    }

    let mut out = String::new();
    for word in words {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            for rest in chars {
                out.push(rest.to_ascii_lowercase());
            }
        }
    }

    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("App{out}")
    } else {
        out
    }
}

/// Converts a project name to a lowercase ASCII kebab-case slug (e.g. `My App` -> `my-app`).
#[must_use]
pub fn to_slug(input: &str) -> String {
    let words = split_identifier_words(input);
    if words.is_empty() {
        return "app".to_string();
    }

    words
        .into_iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("-")
}

/// Converts a project name to a valid lowercase ASCII `snake_case` identifier (e.g. `My App` -> `my_app`).
/// Ensures the result does not start with a digit so it is valid in Android/Java package IDs and identifiers.
#[must_use]
pub fn to_snake_case(input: &str) -> String {
    let words = split_identifier_words(input);
    if words.is_empty() {
        return "app".to_string();
    }

    let out = words
        .into_iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("_");

    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("app_{out}")
    } else {
        out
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
    let project_pascal = to_pascal_case(project_name);
    let project_slug = to_slug(project_name);
    let project_snake = to_snake_case(project_name);
    map.insert("options".to_string(), JinjaValue::from_serialize(options));
    map.insert("project_name".to_string(), JinjaValue::from(project_name));
    map.insert(
        "project_pascal".to_string(),
        JinjaValue::from(project_pascal),
    );
    map.insert("project_slug".to_string(), JinjaValue::from(project_slug));
    map.insert("project_snake".to_string(), JinjaValue::from(project_snake));
    map.insert("blueprint".to_string(), JinjaValue::from(blueprint));
    map.insert("stack".to_string(), JinjaValue::from(stack));
    map.insert("features".to_string(), JinjaValue::from_serialize(features));
    JinjaValue::from_serialize(&map)
}

fn resolve_kit_options(
    kit_ids: &[String],
    selected_kits: &[&nascore_catalog::KitDefinition],
    provided: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, GenerationError> {
    let mut allowed = BTreeSet::new();
    for kit in selected_kits {
        for opt in &kit.options {
            allowed.insert(opt.name.as_str());
        }
    }

    for key in provided.keys() {
        if !allowed.contains(key.as_str()) {
            return Err(GenerationError::InvalidKitOption {
                kit: kit_ids.join(", "),
                option: key.clone(),
                message: "unknown option for selected kit(s)".to_string(),
            });
        }
    }

    let mut resolved = BTreeMap::new();
    for kit in selected_kits {
        for opt in &kit.options {
            let value = provided
                .get(&opt.name)
                .cloned()
                .or_else(|| opt.default.clone());

            match value {
                Some(v) => {
                    if !opt.choices.is_empty() && !opt.choices.iter().any(|c| c == &v) {
                        return Err(GenerationError::InvalidKitOption {
                            kit: kit.id.clone(),
                            option: opt.name.clone(),
                            message: format!(
                                "invalid value '{v}'; expected one of: {}",
                                opt.choices.join(", ")
                            ),
                        });
                    }
                    resolved.insert(opt.name.clone(), v);
                }
                None if opt.required => {
                    return Err(GenerationError::InvalidKitOption {
                        kit: kit.id.clone(),
                        option: opt.name.clone(),
                        message: "required option is missing".to_string(),
                    });
                }
                None => {}
            }
        }
    }
    Ok(resolved)
}

pub(crate) fn build_kit_template_context(
    project_name: &str,
    stacks: &[String],
    options: &BTreeMap<String, String>,
) -> JinjaValue {
    let mut map = BTreeMap::new();
    for (k, v) in options {
        map.insert(k.clone(), JinjaValue::from(v.as_str()));
    }
    let project_pascal = to_pascal_case(project_name);
    let project_slug = to_slug(project_name);
    let project_snake = to_snake_case(project_name);
    let primary_stack = stacks.first().map_or("generic", String::as_str);

    let has = |needle: &str| stacks.iter().any(|s| s == needle);
    map.insert("options".to_string(), JinjaValue::from_serialize(options));
    map.insert("project_name".to_string(), JinjaValue::from(project_name));
    map.insert(
        "project_pascal".to_string(),
        JinjaValue::from(project_pascal),
    );
    map.insert("project_slug".to_string(), JinjaValue::from(project_slug));
    map.insert("project_snake".to_string(), JinjaValue::from(project_snake));
    map.insert("stacks".to_string(), JinjaValue::from_serialize(stacks));
    map.insert("primary_stack".to_string(), JinjaValue::from(primary_stack));
    map.insert("has_dotnet".to_string(), JinjaValue::from(has("dotnet")));
    map.insert("has_nextjs".to_string(), JinjaValue::from(has("nextjs")));
    map.insert(
        "has_node".to_string(),
        JinjaValue::from(has("node") || has("nextjs")),
    );
    map.insert("has_rust".to_string(), JinjaValue::from(has("rust")));
    map.insert("has_go".to_string(), JinjaValue::from(has("go")));
    map.insert("has_python".to_string(), JinjaValue::from(has("python")));
    map.insert(
        "has_embedded".to_string(),
        JinjaValue::from(has("embedded")),
    );
    map.insert(
        "has_terraform".to_string(),
        JinjaValue::from(has("terraform")),
    );
    map.insert("has_k8s".to_string(), JinjaValue::from(has("k8s")));
    map.insert("has_docker".to_string(), JinjaValue::from(has("docker")));
    JinjaValue::from_serialize(&map)
}

/// Appends only lines from `rendered` that are not already present in `existing`.
/// Returns `None` when every non-empty rule line is already present (idempotent).
fn merge_append_lines(existing: &str, rendered: &str) -> Option<String> {
    let norm_existing = existing.replace("\r\n", "\n");
    let existing_lines: BTreeSet<&str> = norm_existing
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let norm_rendered = rendered.replace("\r\n", "\n");
    let mut additions = Vec::new();
    let mut added_rule = false;

    for line in norm_rendered.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !additions.is_empty() && additions.last().is_some_and(|l: &&str| !l.is_empty()) {
                additions.push("");
            }
            continue;
        }
        if !existing_lines.contains(trimmed) {
            if !trimmed.starts_with('#') {
                added_rule = true;
            }
            additions.push(line);
        }
    }

    if !added_rule {
        return None;
    }

    while additions.last().is_some_and(|l| l.is_empty()) {
        additions.pop();
    }

    let mut out = norm_existing.trim_end_matches('\n').to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(&additions.join("\n"));
    out.push('\n');
    Some(out)
}

fn new_template_env<'a>() -> Environment<'a> {
    let mut env = Environment::new();
    env.add_filter("tojson", |value: JinjaValue| {
        serde_json::to_string(&value).unwrap_or_else(|_| "null".to_string())
    });
    env
}

fn render_inline(
    source: &str,
    ctx: &JinjaValue,
    template_name: &str,
) -> Result<String, GenerationError> {
    let mut env = new_template_env();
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

fn dedup_requested_features(raw_features: &[String]) -> Result<Vec<String>, GenerationError> {
    let mut requested = Vec::new();
    let mut seen_req = BTreeSet::new();
    for raw in raw_features {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen_req.insert(trimmed.to_string()) {
            requested.push(trimmed.to_string());
        }
    }
    if requested.is_empty() {
        return Err(GenerationError::NoFeaturesRequested);
    }
    Ok(requested)
}

fn inject_packages_for_add(
    blueprint: &nascore_catalog::BlueprintDefinition,
    options: &BTreeMap<String, String>,
    packages: &[&PackageRef],
    ctx: &JinjaValue,
    project_dir: &Path,
    staged: &mut BTreeMap<String, (FileChangeKind, String)>,
) -> Result<(), GenerationError> {
    if packages.is_empty() {
        return Ok(());
    }
    let pkg_target =
        blueprint
            .package_target
            .as_ref()
            .ok_or_else(|| GenerationError::PackageTargetMissing {
                blueprint: blueprint.id.clone(),
            })?;
    let target_file = render_inline(&pkg_target.file, ctx, "blueprint.packageTarget.file")?;
    validate_relative_path(&target_file)?;

    let current = load_staged_or_disk(staged, project_dir, &target_file)?;
    let target_key = pkg_target
        .version_option
        .as_deref()
        .and_then(|opt| options.get(opt))
        .map(String::as_str);

    let updated = PackageInjector::inject(
        pkg_target.format,
        &current,
        packages,
        target_key,
        &target_file,
    )?;
    let kind = determine_change_kind(staged, project_dir, &target_file);
    staged.insert(target_file, (kind, updated));
    Ok(())
}

fn determine_change_kind(
    staged: &BTreeMap<String, (FileChangeKind, String)>,
    project_dir: &Path,
    relative: &str,
) -> FileChangeKind {
    if let Some((kind, _)) = staged.get(relative) {
        return *kind;
    }
    if project_dir.join(relative).exists() {
        FileChangeKind::Modified
    } else {
        FileChangeKind::Created
    }
}

fn load_staged_or_disk(
    staged: &BTreeMap<String, (FileChangeKind, String)>,
    project_dir: &Path,
    relative: &str,
) -> Result<String, GenerationError> {
    if let Some((_, content)) = staged.get(relative) {
        return Ok(content.clone());
    }
    let full_path = project_dir.join(relative);
    if !full_path.is_file() {
        return Err(GenerationError::PatchTargetMissing(relative.to_string()));
    }
    fs::read_to_string(&full_path).map_err(|source| GenerationError::Io {
        path: full_path.display().to_string(),
        source,
    })
}

fn collect_missing_dirs(dir: &Path, root: &Path) -> Vec<PathBuf> {
    let mut missing = Vec::new();
    let mut current = dir;
    while current != root && !current.exists() {
        missing.push(current.to_path_buf());
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    missing.reverse();
    missing
}

fn write_add_changes_with_rollback(
    project_dir: &Path,
    changes: &BTreeMap<String, (FileChangeKind, String)>,
) -> Result<(), GenerationError> {
    let mut backups: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut created_files: Vec<PathBuf> = Vec::new();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut created_dir_set: BTreeSet<PathBuf> = BTreeSet::new();

    for (relative, (_, content)) in changes {
        validate_relative_path(relative)?;
        let full_path = project_dir.join(relative);

        if full_path.exists() {
            match fs::read(&full_path) {
                Ok(original) => backups.push((full_path.clone(), original)),
                Err(source) => {
                    rollback_add(&backups, &created_files, &created_dirs);
                    return Err(GenerationError::Io {
                        path: full_path.display().to_string(),
                        source,
                    });
                }
            }
        } else {
            if let Some(parent) = full_path.parent() {
                let missing = collect_missing_dirs(parent, project_dir);
                if let Err(source) = fs::create_dir_all(parent) {
                    for dir in missing {
                        if created_dir_set.insert(dir.clone()) {
                            created_dirs.push(dir);
                        }
                    }
                    rollback_add(&backups, &created_files, &created_dirs);
                    return Err(GenerationError::Io {
                        path: parent.display().to_string(),
                        source,
                    });
                }
                for dir in missing {
                    if created_dir_set.insert(dir.clone()) {
                        created_dirs.push(dir);
                    }
                }
            }
            created_files.push(full_path.clone());
        }

        if let Err(source) = fs::write(&full_path, content) {
            rollback_add(&backups, &created_files, &created_dirs);
            return Err(GenerationError::Io {
                path: full_path.display().to_string(),
                source,
            });
        }
    }

    Ok(())
}

fn rollback_add(
    backups: &[(PathBuf, Vec<u8>)],
    created_files: &[PathBuf],
    created_dirs: &[PathBuf],
) {
    for (path, original) in backups.iter().rev() {
        let _ = fs::write(path, original);
    }
    for path in created_files.iter().rev() {
        let _ = fs::remove_file(path);
    }
    for dir in created_dirs.iter().rev() {
        let _ = fs::remove_dir(dir);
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
    fn naming_helpers_handle_separators_camel_case_acronyms_and_edge_cases() {
        assert_eq!(to_pascal_case("example-project"), "ExampleProject");
        assert_eq!(to_slug("example-project"), "example-project");
        assert_eq!(to_snake_case("example-project"), "example_project");

        assert_eq!(to_pascal_case("My App"), "MyApp");
        assert_eq!(to_slug("My App"), "my-app");
        assert_eq!(to_snake_case("My App"), "my_app");

        assert_eq!(to_pascal_case("BillingApi"), "BillingApi");
        assert_eq!(to_slug("BillingApi"), "billing-api");
        assert_eq!(to_snake_case("BillingApi"), "billing_api");

        assert_eq!(to_pascal_case("HTTPServer"), "HttpServer");
        assert_eq!(to_slug("HTTPServer"), "http-server");
        assert_eq!(to_snake_case("HTTPServer"), "http_server");

        assert_eq!(to_pascal_case("123-app"), "App123App");
        assert_eq!(to_slug("123-app"), "123-app");
        assert_eq!(to_snake_case("123-app"), "app_123_app");

        // Turkish & European diacritics fold cleanly to ASCII
        assert_eq!(to_pascal_case("Örnek Proje"), "OrnekProje");
        assert_eq!(to_slug("Örnek Proje"), "ornek-proje");
        assert_eq!(to_snake_case("Örnek Proje"), "ornek_proje");

        assert_eq!(to_pascal_case("İstanbul API"), "IstanbulApi");
        assert_eq!(to_slug("İstanbul API"), "istanbul-api");
        assert_eq!(to_snake_case("İstanbul API"), "istanbul_api");

        assert_eq!(to_pascal_case("İSTANBUL"), "Istanbul");
        assert_eq!(to_slug("Çalışma Şeması"), "calisma-semasi");
        assert_eq!(to_snake_case("Über-Café"), "uber_cafe");

        // Pure punctuation or non-Latin symbols fall back safely
        assert_eq!(to_pascal_case("---"), "App");
        assert_eq!(to_slug("---"), "app");
        assert_eq!(to_snake_case(""), "app");
        assert_eq!(to_pascal_case("日本語"), "App");
        assert_eq!(to_slug("日本語"), "app");
        assert_eq!(to_snake_case("日本語"), "app");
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

        let program = &files["src/Shop.Api/Program.cs"];
        assert!(program.contains("using Shop.Api.Auth;"));
        assert!(program.contains("AddJwtBearer"));
        assert!(program.contains("AddHealthChecks"));
        assert!(program.contains("MapHealthChecks"));
        assert!(program.contains("app.UseAuthentication();"));
        assert!(program.contains("<nascore:services>"));
        assert!(program.contains("service = \"Shop\""));
        assert!(files.contains_key("Shop.sln"));
        assert!(files.contains_key("tests/Shop.Api.Tests/Shop.Api.Tests.csproj"));
        assert!(files["nascore.json"].contains("\"blueprint\": \"dotnet.webapi\""));
    }

    #[test]
    fn plan_clean_markers_removes_marker_lines() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let files = generator
            .plan(&dotnet_request("net10.0", &["auth.jwt"], true))
            .expect("plan");

        assert!(!files["src/Shop.Api/Program.cs"].contains("<nascore:"));
    }

    #[test]
    fn plan_dotnet_jwt_adds_package_and_settings() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let files = generator
            .plan(&dotnet_request("net8.0", &["auth.jwt"], false))
            .expect("plan");

        assert!(
            files["src/Shop.Api/Shop.Api.csproj"]
                .contains("Microsoft.AspNetCore.Authentication.JwtBearer")
        );
        assert!(files["src/Shop.Api/Shop.Api.csproj"].contains("Version=\"8.0.11\""));
        assert!(files["src/Shop.Api/appsettings.json"].contains("\"Jwt\""));
        assert!(files["src/Shop.Api/appsettings.json"].contains("\"Logging\""));
        assert!(files.contains_key("src/Shop.Api/Auth/JwtOptions.cs"));
    }

    #[test]
    fn plan_hyphenated_project_name_produces_valid_dotnet_and_nextjs_identifiers() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        let dotnet_files = generator
            .plan(&GenerationRequest {
                blueprint: "dotnet.webapi".to_string(),
                project_name: "example-project".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::from([("tfm".to_string(), "net10.0".to_string())]),
                features: vec!["auth.jwt".to_string(), "mod.docker".to_string()],
                clean_markers: false,
            })
            .expect("dotnet plan");
        assert!(dotnet_files.contains_key("ExampleProject.sln"));
        assert!(dotnet_files.contains_key("src/ExampleProject.Api/ExampleProject.Api.csproj"));
        assert!(
            dotnet_files["src/ExampleProject.Api/Auth/JwtOptions.cs"]
                .contains("namespace ExampleProject.Api.Auth;")
        );
        assert!(dotnet_files["docker-compose.yml"].contains("container_name: example-project"));

        let next_files = generator
            .plan(&GenerationRequest {
                blueprint: "nextjs.app-router".to_string(),
                project_name: "My App".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.docker".to_string()],
                clean_markers: false,
            })
            .expect("nextjs plan");
        assert!(next_files["package.json"].contains("\"name\": \"my-app\""));
        assert!(next_files["src/app/api/health/route.ts"].contains("\"my-app\""));
        assert!(next_files["docker-compose.yml"].contains("container_name: my-app"));
    }

    #[test]
    fn plan_wave1_regressions_non_ascii_maui_desktop_and_node_slug() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        // 1. dotnet.desktop must reference Avalonia.Fonts.Inter when Program.cs calls WithInterFont()
        let desktop_files = generator
            .plan(&GenerationRequest {
                blueprint: "dotnet.desktop".to_string(),
                project_name: "My Desktop".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("desktop plan");
        assert!(desktop_files["src/MyDesktop.Desktop/Program.cs"].contains(".WithInterFont()"));
        assert!(
            desktop_files["src/MyDesktop.Desktop/MyDesktop.Desktop.csproj"]
                .contains("Include=\"Avalonia.Fonts.Inter\"")
        );

        // 2. dotnet.maui with Turkish name: ASCII identifiers, valid Windows MSIX Identity (no underscores), and MacCatalyst files
        let maui_files = generator
            .plan(&GenerationRequest {
                blueprint: "dotnet.maui".to_string(),
                project_name: "Örnek Proje".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("maui plan");
        assert!(maui_files.contains_key("OrnekProje.sln"));
        assert!(
            maui_files["src/OrnekProje/OrnekProje.csproj"]
                .contains("<ApplicationId>com.nascore.ornek_proje</ApplicationId>")
        );
        assert!(
            maui_files["src/OrnekProje/Platforms/Windows/Package.appxmanifest"]
                .contains("Identity Name=\"com.nascore.ornek-proje\"")
        );
        assert!(maui_files.contains_key("src/OrnekProje/Platforms/MacCatalyst/AppDelegate.cs"));
        assert!(maui_files.contains_key("src/OrnekProje/Platforms/MacCatalyst/Program.cs"));
        assert!(maui_files.contains_key("src/OrnekProje/Platforms/MacCatalyst/Info.plist"));

        // 3. node.api with spaced/non-ASCII name produces valid npm slug
        let node_files = generator
            .plan(&GenerationRequest {
                blueprint: "node.api".to_string(),
                project_name: "Örnek Node App".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.docker".to_string()],
                clean_markers: false,
            })
            .expect("node plan");
        assert!(node_files["package.json"].contains("\"name\": \"ornek-node-app\""));
        assert!(node_files["docker-compose.yml"].contains("container_name: ornek-node-app"));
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
        assert!(files["package.json"].contains("\"name\": \"billing-api\""));
        assert!(files["package.json"].contains("\">=\"") || files["package.json"].contains(">=22"));
        assert!(files["src/index.mjs"].contains("8080"));
        assert!(files[".env.example"].contains("PORT=8080"));
        assert!(files["docker-compose.yml"].contains("container_name: billing-api"));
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
        assert!(dir.path().join("Shop/Shop.sln").is_file());
        assert!(dir.path().join("Shop/src/Shop.Api/Program.cs").is_file());
        assert!(
            dir.path()
                .join("Shop/src/Shop.Api/Auth/JwtOptions.cs")
                .is_file()
        );
        assert!(
            dir.path()
                .join("Shop/tests/Shop.Api.Tests/Shop.Api.Tests.csproj")
                .is_file()
        );
        assert!(dir.path().join("Shop/nascore.json").is_file());
        assert_eq!(files.len(), 16);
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

    #[test]
    fn plan_wave2_regressions_digit_leading_quotes_percent_and_trailing_slash() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);
        let tricky = r#"100% "Cool" App"#;

        // 1. All Rust blueprints produce non-digit-leading Cargo package names
        for (bp, cargo_path) in [
            ("rust.cli", "Cargo.toml"),
            ("rust.axum-api", "Cargo.toml"),
            ("rust.tauri-desktop", "src-tauri/Cargo.toml"),
            ("rust.embedded-no-std", "Cargo.toml"),
        ] {
            let files = generator
                .plan(&GenerationRequest {
                    blueprint: bp.to_string(),
                    project_name: "2026-app".to_string(),
                    output_dir: PathBuf::from("out"),
                    options: BTreeMap::new(),
                    features: vec![],
                    clean_markers: false,
                })
                .expect("plan rust digit-leading");
            assert!(
                files[cargo_path].contains("name = \"app-2026-app\""),
                "{bp} should avoid digit-leading Cargo package name"
            );
        }

        // 2. Tauri JSON files remain valid JSON with quotes & have underscore-free identifier
        let tauri_files = generator
            .plan(&GenerationRequest {
                blueprint: "rust.tauri-desktop".to_string(),
                project_name: tricky.to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("plan tauri tricky");
        let conf: Value =
            serde_json::from_str(&tauri_files["src-tauri/tauri.conf.json"]).expect("valid json");
        assert_eq!(conf["productName"], tricky);
        assert_eq!(conf["identifier"], "com.app100coolapp.app");
        let cap: Value = serde_json::from_str(&tauri_files["src-tauri/capabilities/default.json"])
            .expect("valid capabilities json");
        assert!(cap["description"].as_str().expect("desc").contains(tricky));
        assert!(tauri_files["index.html"].contains("&quot;Cool&quot;"));

        // 3. Go blueprints strip trailing slashes from module_prefix
        for bp in ["go.api", "go.cli"] {
            let mut options = BTreeMap::new();
            options.insert("module_prefix".to_string(), "github.com/acme/".to_string());
            let files = generator
                .plan(&GenerationRequest {
                    blueprint: bp.to_string(),
                    project_name: "Inventory API".to_string(),
                    output_dir: PathBuf::from("out"),
                    options,
                    features: vec![],
                    clean_markers: false,
                })
                .expect("plan go trailing slash");
            assert!(
                files["go.mod"].contains("module github.com/acme/inventory-api\n"),
                "{bp} go.mod should not contain double slashes: {}",
                files["go.mod"]
            );
            assert!(!files["go.mod"].contains("//"));
        }

        // 4. Embedded C escapes project_name safely and uses PRIu32
        let c_files = generator
            .plan(&GenerationRequest {
                blueprint: "embedded.c-cmake".to_string(),
                project_name: tricky.to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("plan embedded tricky");
        assert!(c_files["src/main.c"].contains(
            r#"fprintf(stderr, "failed to initialize %s controller\n", "100% \"Cool\" App");"#
        ));
        assert!(c_files["src/hal_host.c"].contains("#include <inttypes.h>"));
        assert!(c_files["src/hal_host.c"].contains("PRIu32"));

        // 5. Rust embedded gates ARM crates behind target cfg so host cargo test --lib works offline
        let no_std_files = generator
            .plan(&GenerationRequest {
                blueprint: "rust.embedded-no-std".to_string(),
                project_name: "Sensor Node".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("plan no_std");
        assert!(no_std_files["Cargo.toml"].contains(
            r#"[target.'cfg(all(target_arch = "arm", target_os = "none"))'.dependencies]"#
        ));
    }

    #[test]
    fn add_features_applies_files_patches_json_merges_packages_and_stays_idempotent() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);
        let dir = tempfile::tempdir().expect("tempdir");
        let project_dir = dir.path().join("Shop");

        let mut options = BTreeMap::new();
        options.insert("tfm".to_string(), "net10.0".to_string());
        generator
            .generate(&GenerationRequest {
                blueprint: "dotnet.webapi".to_string(),
                project_name: "Shop".to_string(),
                output_dir: project_dir.clone(),
                options,
                features: vec![],
                clean_markers: false,
            })
            .expect("generate base");

        // 1. Add auth.jwt + mod.healthchecks
        let add_plan = generator
            .add_features(&AddFeaturesRequest {
                project_dir: project_dir.clone(),
                features: vec!["auth.jwt".to_string(), "mod.healthchecks".to_string()],
                clean_markers: false,
                force: false,
            })
            .expect("add jwt + healthchecks");

        assert!(!add_plan.is_noop());
        assert_eq!(add_plan.already_installed, Vec::<String>::new());
        assert_eq!(
            add_plan.added_features,
            vec!["auth.jwt", "mod.healthchecks"]
        );
        assert!(
            project_dir
                .join("src/Shop.Api/Auth/JwtOptions.cs")
                .is_file()
        );

        let program = fs::read_to_string(project_dir.join("src/Shop.Api/Program.cs"))
            .expect("read Program.cs");
        assert!(program.contains("using Shop.Api.Auth;"));
        assert!(program.contains("AddJwtBearer"));
        assert!(program.contains("AddHealthChecks"));
        assert!(program.contains("MapHealthChecks"));

        let csproj = fs::read_to_string(project_dir.join("src/Shop.Api/Shop.Api.csproj"))
            .expect("read csproj");
        assert!(csproj.contains("Microsoft.AspNetCore.Authentication.JwtBearer"));
        assert!(csproj.contains("Version=\"10.0.0\""));

        let appsettings = fs::read_to_string(project_dir.join("src/Shop.Api/appsettings.json"))
            .expect("read appsettings");
        assert!(appsettings.contains("\"Jwt\""));
        assert!(appsettings.contains("\"Logging\""));

        let manifest = ProjectManifest::load(&project_dir).expect("load manifest");
        assert_eq!(manifest.features, vec!["auth.jwt", "mod.healthchecks"]);

        // 2. Re-adding auth.jwt is completely idempotent
        let noop_plan = generator
            .add_features(&AddFeaturesRequest {
                project_dir: project_dir.clone(),
                features: vec!["auth.jwt".to_string()],
                clean_markers: false,
                force: false,
            })
            .expect("idempotent add");
        assert!(noop_plan.is_noop());
        assert_eq!(noop_plan.already_installed, vec!["auth.jwt"]);
        assert!(noop_plan.file_changes.is_empty());

        let program_after = fs::read_to_string(project_dir.join("src/Shop.Api/Program.cs"))
            .expect("read Program.cs after noop");
        assert_eq!(program_after, program);

        // 3. Mixed already-installed + new universal features
        let mixed_plan = generator
            .add_features(&AddFeaturesRequest {
                project_dir: project_dir.clone(),
                features: vec![
                    "auth.jwt".to_string(),
                    "sec.codeql".to_string(),
                    "mod.github-actions".to_string(),
                    "mod.pre-commit".to_string(),
                ],
                clean_markers: false,
                force: false,
            })
            .expect("mixed add");
        assert_eq!(mixed_plan.already_installed, vec!["auth.jwt"]);
        assert_eq!(
            mixed_plan.added_features,
            vec!["sec.codeql", "mod.github-actions", "mod.pre-commit"]
        );
        assert!(project_dir.join(".github/workflows/codeql.yml").is_file());
        assert!(project_dir.join(".github/workflows/ci.yml").is_file());
        assert!(project_dir.join(".pre-commit-config.yaml").is_file());

        let manifest_after = ProjectManifest::load(&project_dir).expect("load updated manifest");
        assert_eq!(
            manifest_after.features,
            vec![
                "auth.jwt",
                "mod.healthchecks",
                "sec.codeql",
                "mod.github-actions",
                "mod.pre-commit"
            ]
        );
    }

    #[test]
    fn add_features_validates_conflicts_compatibility_missing_manifest_and_markers() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);
        let dir = tempfile::tempdir().expect("tempdir");

        // Missing nascore.json
        let missing_err = generator
            .plan_add(&AddFeaturesRequest {
                project_dir: dir.path().to_path_buf(),
                features: vec!["mod.docker".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(missing_err, GenerationError::ManifestNotFound(_)));

        // Empty feature list
        let empty_err = generator
            .plan_add(&AddFeaturesRequest {
                project_dir: dir.path().to_path_buf(),
                features: vec!["   ".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(empty_err, GenerationError::NoFeaturesRequested));

        // Conflict with already-installed feature
        let dotnet_dir = dir.path().join("Shop");
        generator
            .generate(&GenerationRequest {
                blueprint: "dotnet.webapi".to_string(),
                project_name: "Shop".to_string(),
                output_dir: dotnet_dir.clone(),
                options: BTreeMap::from([("tfm".to_string(), "net10.0".to_string())]),
                features: vec!["auth.jwt".to_string()],
                clean_markers: false,
            })
            .expect("generate dotnet");

        let conflict_err = generator
            .add_features(&AddFeaturesRequest {
                project_dir: dotnet_dir.clone(),
                features: vec!["auth.cookie".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(
            conflict_err,
            GenerationError::Resolution(ResolutionError::Conflict { .. })
        ));
        assert_eq!(
            ProjectManifest::load(&dotnet_dir)
                .expect("manifest")
                .features,
            vec!["auth.jwt"]
        );

        // Incompatible feature for blueprint
        let node_dir = dir.path().join("Billing");
        generator
            .generate(&GenerationRequest {
                blueprint: "node.api".to_string(),
                project_name: "Billing".to_string(),
                output_dir: node_dir.clone(),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("generate node");

        let incompat_err = generator
            .add_features(&AddFeaturesRequest {
                project_dir: node_dir,
                features: vec!["auth.jwt".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(
            incompat_err,
            GenerationError::Resolution(ResolutionError::IncompatibleFeature { .. })
        ));

        // Missing marker when generated with clean_markers = true
        let clean_dir = dir.path().join("CleanShop");
        generator
            .generate(&GenerationRequest {
                blueprint: "dotnet.webapi".to_string(),
                project_name: "CleanShop".to_string(),
                output_dir: clean_dir.clone(),
                options: BTreeMap::from([("tfm".to_string(), "net10.0".to_string())]),
                features: vec![],
                clean_markers: true,
            })
            .expect("generate clean");

        let marker_err = generator
            .add_features(&AddFeaturesRequest {
                project_dir: clean_dir,
                features: vec!["auth.jwt".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(marker_err, GenerationError::MarkerNotFound(_)));
    }

    #[test]
    fn add_features_expands_transitive_dependencies_and_rolls_back_on_write_error() {
        let tpl_dir = tempfile::tempdir().expect("tpl dir");
        fs::write(
            tpl_dir.path().join("base.txt.sbn"),
            "base\n# <nascore:slot>\n",
        )
        .expect("write base");
        fs::write(tpl_dir.path().join("dep.txt.sbn"), "from dep\n").expect("write dep");
        fs::write(tpl_dir.path().join("main.txt.sbn"), "from main\n").expect("write main");

        let mut bp = BlueprintDefinition::minimal("custom.app", "Custom", "custom");
        bp.files.push(FileTemplate {
            template: "base.txt.sbn".to_string(),
            target: "base.txt".to_string(),
        });

        let mut dep = FeatureDefinition::minimal("feat.dep", "Dep");
        dep.files.push(FileTemplate {
            template: "dep.txt.sbn".to_string(),
            target: "extra/dep.txt".to_string(),
        });

        let mut main_feat = FeatureDefinition::minimal("feat.main", "Main");
        main_feat.requires.push("feat.dep".to_string());
        main_feat.files.push(FileTemplate {
            template: "main.txt.sbn".to_string(),
            target: "z_collision/out.txt".to_string(),
        });
        main_feat.patches.push(PatchTemplate {
            file: "base.txt".to_string(),
            slot: "slot".to_string(),
            template: "main.txt.sbn".to_string(),
        });

        let catalog = Catalog::new([bp], [dep, main_feat]).expect("catalog");
        let generator = ProjectGenerator::with_templates(
            &catalog,
            TemplateSource::Directory(tpl_dir.path().to_path_buf()),
        );

        let proj_root = tempfile::tempdir().expect("proj root");
        let project_dir = proj_root.path().join("Demo");
        generator
            .generate(&GenerationRequest {
                blueprint: "custom.app".to_string(),
                project_name: "Demo".to_string(),
                output_dir: project_dir.clone(),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("generate custom");

        let original_base =
            fs::read_to_string(project_dir.join("base.txt")).expect("read original base");
        let original_manifest =
            fs::read_to_string(project_dir.join("nascore.json")).expect("read original manifest");

        // Create a directory at z_collision/out.txt so fs::write fails on the last file
        // AFTER base.txt (Modified) and extra/dep.txt (Created) have already been written!
        fs::create_dir_all(project_dir.join("z_collision/out.txt")).expect("create colliding dir");

        let err = generator
            .add_features(&AddFeaturesRequest {
                project_dir: project_dir.clone(),
                features: vec!["feat.main".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(err, GenerationError::Io { .. }));

        // Verify full rollback: base.txt and nascore.json restored, extra/dep.txt & extra/ removed
        assert_eq!(
            fs::read_to_string(project_dir.join("base.txt")).expect("restored base"),
            original_base
        );
        assert_eq!(
            fs::read_to_string(project_dir.join("nascore.json")).expect("restored manifest"),
            original_manifest
        );
        assert!(!project_dir.join("extra/dep.txt").exists());
        assert!(!project_dir.join("extra").exists());

        // Remove the collision and verify transitive add now succeeds
        fs::remove_dir_all(project_dir.join("z_collision")).expect("remove collision");
        let plan = generator
            .add_features(&AddFeaturesRequest {
                project_dir: project_dir.clone(),
                features: vec!["feat.main".to_string()],
                clean_markers: false,
                force: false,
            })
            .expect("transitive add");
        assert_eq!(plan.added_features, vec!["feat.dep", "feat.main"]);
        assert!(project_dir.join("extra/dep.txt").is_file());
        assert!(project_dir.join("z_collision/out.txt").is_file());
        assert_eq!(
            ProjectManifest::load(&project_dir)
                .expect("manifest")
                .features,
            vec!["feat.dep", "feat.main"]
        );
    }

    #[test]
    fn plan_wave3_blueprints_and_universal_features_render_valid_outputs() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);

        // 1. Helm chart preserves Go template syntax while interpolating chart slug
        let helm_files = generator
            .plan(&GenerationRequest {
                blueprint: "k8s.helm-chart".to_string(),
                project_name: "Orders Service".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.github-actions".to_string()],
                clean_markers: false,
            })
            .expect("helm plan");
        assert!(helm_files["Chart.yaml"].contains("name: orders-service"));
        assert!(
            helm_files["templates/_helpers.tpl"].contains("{{- define \"orders-service.name\" -}}")
        );
        assert!(helm_files["templates/deployment.yaml"].contains("{{ .Values.replicaCount }}"));
        assert!(helm_files[".github/workflows/ci.yml"].contains("helm lint ."));

        // 2. CodeQL & GitHub Actions preserve ${{ ... }} GitHub expressions
        let sec_files = generator
            .plan(&GenerationRequest {
                blueprint: "security.python-scanner".to_string(),
                project_name: "Audit Guard".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![
                    "sec.codeql".to_string(),
                    "mod.github-actions".to_string(),
                    "mod.pre-commit".to_string(),
                ],
                clean_markers: false,
            })
            .expect("security plan");
        assert!(sec_files[".github/workflows/codeql.yml"].contains("${{ matrix.language }}"));
        assert!(sec_files[".github/workflows/codeql.yml"].contains("language: python"));
        assert!(sec_files[".github/workflows/ci.yml"].contains("bandit -c pyproject.toml -r src"));
        assert!(sec_files[".pre-commit-config.yaml"].contains("bandit"));
        assert!(sec_files[".pre-commit-config.yaml"].contains("pass_filenames: false"));
        assert!(sec_files[".pre-commit-config.yaml"].contains("bandit[toml]"));

        // 3. k8s pre-commit excludes Helm templates from raw YAML parser
        let k8s_precommit = generator
            .plan(&GenerationRequest {
                blueprint: "k8s.helm-chart".to_string(),
                project_name: "Orders Service".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.pre-commit".to_string()],
                clean_markers: false,
            })
            .expect("k8s pre-commit");
        assert!(k8s_precommit[".pre-commit-config.yaml"].contains("exclude: ^templates/"));

        // 4. Rust blueprint-specific CI & pre-commit commands
        let tauri_files = generator
            .plan(&GenerationRequest {
                blueprint: "rust.tauri-desktop".to_string(),
                project_name: "DeskApp".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec![
                    "mod.github-actions".to_string(),
                    "mod.pre-commit".to_string(),
                ],
                clean_markers: false,
            })
            .expect("tauri ci");
        assert!(
            tauri_files[".github/workflows/ci.yml"]
                .contains("--manifest-path src-tauri/Cargo.toml")
        );
        assert!(
            tauri_files[".pre-commit-config.yaml"].contains("--manifest-path src-tauri/Cargo.toml")
        );

        let embedded_files = generator
            .plan(&GenerationRequest {
                blueprint: "rust.embedded-no-std".to_string(),
                project_name: "SensorNode".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.github-actions".to_string()],
                clean_markers: false,
            })
            .expect("embedded ci");
        assert!(
            embedded_files[".github/workflows/ci.yml"]
                .contains("cargo clippy --lib -- -D warnings")
        );
        assert!(embedded_files[".github/workflows/ci.yml"].contains("cargo test --lib"));

        let rust_cli_files = generator
            .plan(&GenerationRequest {
                blueprint: "rust.cli".to_string(),
                project_name: "MyTool".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.github-actions".to_string()],
                clean_markers: false,
            })
            .expect("rust cli ci");
        assert!(
            rust_cli_files[".github/workflows/ci.yml"].contains("run: cargo test\n")
                || rust_cli_files[".github/workflows/ci.yml"].ends_with("run: cargo test")
        );
        assert!(!rust_cli_files[".github/workflows/ci.yml"].contains("cargo test --lib"));
    }

    #[test]
    fn add_features_protects_existing_files_and_excludes_mod_docker_on_microservices() {
        let catalog = Catalog::load_default().expect("catalog");
        let generator = ProjectGenerator::new(&catalog);
        let dir = tempfile::tempdir().expect("tempdir");

        // 1. mod.docker is incompatible with microservices.compose (prevents clobbering docker-compose.yml)
        let new_err = generator
            .plan(&GenerationRequest {
                blueprint: "microservices.compose".to_string(),
                project_name: "Mesh".to_string(),
                output_dir: PathBuf::from("out"),
                options: BTreeMap::new(),
                features: vec!["mod.docker".to_string()],
                clean_markers: false,
            })
            .unwrap_err();
        assert!(matches!(
            new_err,
            GenerationError::Resolution(ResolutionError::IncompatibleFeature { .. })
        ));

        let mesh_dir = dir.path().join("Mesh");
        generator
            .generate(&GenerationRequest {
                blueprint: "microservices.compose".to_string(),
                project_name: "Mesh".to_string(),
                output_dir: mesh_dir.clone(),
                options: BTreeMap::new(),
                features: vec![],
                clean_markers: false,
            })
            .expect("generate microservices");

        let add_err = generator
            .add_features(&AddFeaturesRequest {
                project_dir: mesh_dir.clone(),
                features: vec!["mod.docker".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(
            add_err,
            GenerationError::Resolution(ResolutionError::IncompatibleFeature { .. })
        ));

        // 2. Existing user file on disk is protected unless force = true
        let custom_ci = mesh_dir.join(".github/workflows/ci.yml");
        fs::create_dir_all(custom_ci.parent().expect("parent")).expect("mkdir");
        fs::write(&custom_ci, "# custom user workflow\n").expect("write custom ci");

        let exists_err = generator
            .add_features(&AddFeaturesRequest {
                project_dir: mesh_dir.clone(),
                features: vec!["mod.github-actions".to_string()],
                clean_markers: false,
                force: false,
            })
            .unwrap_err();
        assert!(matches!(exists_err, GenerationError::FileAlreadyExists(_)));
        assert_eq!(
            fs::read_to_string(&custom_ci).expect("read preserved ci"),
            "# custom user workflow\n"
        );

        let forced_plan = generator
            .add_features(&AddFeaturesRequest {
                project_dir: mesh_dir.clone(),
                features: vec!["mod.github-actions".to_string()],
                clean_markers: false,
                force: true,
            })
            .expect("forced add");
        assert_eq!(forced_plan.added_features, vec!["mod.github-actions"]);
        assert!(
            fs::read_to_string(&custom_ci)
                .expect("read overwritten ci")
                .contains("docker compose config --quiet")
        );
    }

    #[test]
    fn init_kits_detects_stacks_merges_gitignore_idempotently_and_protects_existing_files() {
        let catalog = Catalog::load_default().expect("default catalog");
        let generator = ProjectGenerator::new(&catalog);
        let temp = tempfile::tempdir().expect("tempdir");
        let project_dir = temp.path().join("MyService");
        fs::create_dir_all(&project_dir).expect("mkdir");
        fs::write(
            project_dir.join("Cargo.toml"),
            "[package]\nname = \"demo\"\n",
        )
        .expect("cargo");
        fs::write(project_dir.join(".gitignore"), "# custom\nmy-secret.txt\n").expect("gitignore");

        let detected = detect_project_stacks(&project_dir);
        assert_eq!(detected, vec!["rust".to_string()]);

        let plan1 = generator
            .init_kits(&InitKitsRequest {
                project_dir: project_dir.clone(),
                project_name: None,
                stacks: Vec::new(),
                kits: vec![
                    "gitignore".to_string(),
                    "docker".to_string(),
                    "docker-compose".to_string(),
                    "dockerignore".to_string(),
                    "readme".to_string(),
                    "license".to_string(),
                ],
                options: BTreeMap::from([
                    ("port".to_string(), "9090".to_string()),
                    ("license".to_string(), "Apache-2.0".to_string()),
                ]),
                force: false,
            })
            .expect("init kits");

        assert_eq!(plan1.project_name, "MyService");
        assert_eq!(plan1.stacks, vec!["rust".to_string()]);

        let gi = fs::read_to_string(project_dir.join(".gitignore")).expect("read gitignore");
        assert!(gi.contains("my-secret.txt"));
        assert!(gi.contains("/target/"));
        assert!(
            fs::read_to_string(project_dir.join("Dockerfile"))
                .expect("read dockerfile")
                .contains("FROM rust:1-bookworm")
        );
        assert!(
            fs::read_to_string(project_dir.join("docker-compose.yml"))
                .expect("read compose")
                .contains("9090:9090")
        );
        assert!(
            fs::read_to_string(project_dir.join("LICENSE"))
                .expect("read license")
                .contains("Apache License")
        );

        // Second gitignore run is idempotent (no-op)
        let plan2 = generator
            .plan_init(&InitKitsRequest {
                project_dir: project_dir.clone(),
                project_name: None,
                stacks: Vec::new(),
                kits: vec!["gitignore".to_string()],
                options: BTreeMap::new(),
                force: false,
            })
            .expect("second gitignore plan");
        assert!(plan2.is_noop());
        assert_eq!(plan2.skipped_files, vec![".gitignore".to_string()]);

        // Overwriting existing README without --force fails
        let err = generator
            .plan_init(&InitKitsRequest {
                project_dir: project_dir.clone(),
                project_name: None,
                stacks: Vec::new(),
                kits: vec!["readme".to_string()],
                options: BTreeMap::new(),
                force: false,
            })
            .unwrap_err();
        assert!(matches!(err, GenerationError::FileAlreadyExists(p) if p == "README.md"));
    }
}
