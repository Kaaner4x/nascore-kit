use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use include_dir::{Dir, include_dir};
use serde::Deserialize;
use thiserror::Error;

static EMBEDDED_CATALOG: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../catalog");

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error("no embedded catalog manifests found")]
    EmptyEmbeddedCatalog,

    #[error("catalog directory not found: {0}")]
    DirectoryNotFound(String),

    #[error("failed to read file '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse manifest ({source_name}): {message}")]
    Parse {
        source_name: String,
        message: String,
    },

    #[error("manifest '{field}' is required ({context}): {source_name}")]
    MissingField {
        field: &'static str,
        context: String,
        source_name: String,
    },

    #[error("duplicate feature id: {0}")]
    DuplicateId(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRef {
    pub id: String,
    pub versions_by_tfm: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTemplate {
    pub template: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchTemplate {
    pub file: String,
    pub slot: String,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonMergeTemplate {
    pub file: String,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureDefinition {
    pub id: String,
    pub display_name: String,
    pub category: String,
    pub tier: String,
    pub last_reviewed: Option<String>,
    pub summary: BTreeMap<String, String>,
    pub when_to_use: BTreeMap<String, Vec<String>>,
    pub pros: BTreeMap<String, Vec<String>>,
    pub cons: BTreeMap<String, Vec<String>>,
    pub requires: Vec<String>,
    pub conflicts: Vec<String>,
    pub suggests: Vec<String>,
    pub alternatives: Vec<String>,
    pub packages: Vec<PackageRef>,
    pub files: Vec<FileTemplate>,
    pub patches: Vec<PatchTemplate>,
    pub json_merges: Vec<JsonMergeTemplate>,
}

impl FeatureDefinition {
    #[must_use]
    pub fn minimal(id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            category: String::new(),
            tier: "common".to_string(),
            last_reviewed: None,
            summary: BTreeMap::new(),
            when_to_use: BTreeMap::new(),
            pros: BTreeMap::new(),
            cons: BTreeMap::new(),
            requires: Vec::new(),
            conflicts: Vec::new(),
            suggests: Vec::new(),
            alternatives: Vec::new(),
            packages: Vec::new(),
            files: Vec::new(),
            patches: Vec::new(),
            json_merges: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FeatureRegistry {
    features: BTreeMap<String, FeatureDefinition>,
}

impl FeatureRegistry {
    pub fn new(items: impl IntoIterator<Item = FeatureDefinition>) -> Result<Self, CatalogError> {
        let mut features = BTreeMap::new();
        for item in items {
            if features.contains_key(&item.id) {
                return Err(CatalogError::DuplicateId(item.id));
            }
            features.insert(item.id.clone(), item);
        }
        Ok(Self { features })
    }

    pub fn load_default() -> Result<Self, CatalogError> {
        CatalogLoader::load_embedded()
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&FeatureDefinition> {
        self.features.get(id)
    }

    #[must_use]
    pub fn all(&self) -> Vec<&FeatureDefinition> {
        self.features.values().collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.features.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.features.is_empty()
    }
}

pub struct CatalogLoader;

impl CatalogLoader {
    pub fn load_embedded() -> Result<FeatureRegistry, CatalogError> {
        let mut yaml_entries = Vec::new();
        collect_embedded_yaml(&EMBEDDED_CATALOG, &mut yaml_entries);
        yaml_entries.sort_by(|a, b| a.0.cmp(&b.0));

        if yaml_entries.is_empty() {
            return Err(CatalogError::EmptyEmbeddedCatalog);
        }

        let mut features = Vec::with_capacity(yaml_entries.len());
        for (path, content) in yaml_entries {
            features.push(Self::parse_yaml(content, &path)?);
        }

        FeatureRegistry::new(features)
    }

    pub fn load_from_directory(dir: &Path) -> Result<FeatureRegistry, CatalogError> {
        if !dir.is_dir() {
            return Err(CatalogError::DirectoryNotFound(dir.display().to_string()));
        }

        let mut paths = Vec::new();
        collect_disk_yaml(dir, &mut paths)?;
        paths.sort();

        let mut features = Vec::with_capacity(paths.len());
        for path in paths {
            let text = fs::read_to_string(&path).map_err(|source| CatalogError::Io {
                path: path.display().to_string(),
                source,
            })?;
            features.push(Self::parse_yaml(&text, &path.display().to_string())?);
        }

        FeatureRegistry::new(features)
    }

    pub fn parse_yaml(yaml: &str, source_name: &str) -> Result<FeatureDefinition, CatalogError> {
        if yaml.trim().is_empty() {
            return Err(CatalogError::Parse {
                source_name: source_name.to_string(),
                message: "empty manifest".to_string(),
            });
        }

        let dto: FeatureManifestDto =
            serde_yml::from_str(yaml).map_err(|err| CatalogError::Parse {
                source_name: source_name.to_string(),
                message: err.to_string(),
            })?;

        let id = require_non_empty(dto.id, "id", "<unknown>", source_name)?;
        let display_name = require_non_empty(dto.display_name, "displayName", &id, source_name)?;

        let tier = match dto.tier {
            Some(t) if !t.trim().is_empty() => t,
            _ => "common".to_string(),
        };

        let packages = dto
            .packages
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                let pkg_id = require_non_empty(p.id, "packages.id", &id, source_name)?;
                Ok(PackageRef {
                    id: pkg_id,
                    versions_by_tfm: p.versions_by_tfm.unwrap_or_default(),
                })
            })
            .collect::<Result<Vec<_>, CatalogError>>()?;

        let files = dto
            .files
            .unwrap_or_default()
            .into_iter()
            .map(|f| {
                Ok(FileTemplate {
                    template: require_non_empty(f.template, "files.template", &id, source_name)?,
                    target: require_non_empty(f.target, "files.target", &id, source_name)?,
                })
            })
            .collect::<Result<Vec<_>, CatalogError>>()?;

        let patches = dto
            .patches
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                Ok(PatchTemplate {
                    file: require_non_empty(p.file, "patches.file", &id, source_name)?,
                    slot: require_non_empty(p.slot, "patches.slot", &id, source_name)?,
                    template: require_non_empty(p.template, "patches.template", &id, source_name)?,
                })
            })
            .collect::<Result<Vec<_>, CatalogError>>()?;

        let json_merges = dto
            .json_merges
            .unwrap_or_default()
            .into_iter()
            .map(|j| {
                Ok(JsonMergeTemplate {
                    file: require_non_empty(j.file, "jsonMerges.file", &id, source_name)?,
                    template: require_non_empty(
                        j.template,
                        "jsonMerges.template",
                        &id,
                        source_name,
                    )?,
                })
            })
            .collect::<Result<Vec<_>, CatalogError>>()?;

        Ok(FeatureDefinition {
            id,
            display_name,
            category: dto.category.unwrap_or_default(),
            tier,
            last_reviewed: dto.last_reviewed,
            summary: dto.summary.unwrap_or_default(),
            when_to_use: dto.when_to_use.unwrap_or_default(),
            pros: dto.pros.unwrap_or_default(),
            cons: dto.cons.unwrap_or_default(),
            requires: dto.requires.unwrap_or_default(),
            conflicts: dto.conflicts.unwrap_or_default(),
            suggests: dto.suggests.unwrap_or_default(),
            alternatives: dto.alternatives.unwrap_or_default(),
            packages,
            files,
            patches,
            json_merges,
        })
    }
}

fn require_non_empty(
    value: Option<String>,
    field: &'static str,
    context: &str,
    source_name: &str,
) -> Result<String, CatalogError> {
    match value {
        Some(v) if !v.trim().is_empty() => Ok(v),
        _ => Err(CatalogError::MissingField {
            field,
            context: context.to_string(),
            source_name: source_name.to_string(),
        }),
    }
}

fn is_yaml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
}

fn collect_embedded_yaml<'a>(dir: &'a Dir<'a>, out: &mut Vec<(String, &'a str)>) {
    for file in dir.files() {
        if is_yaml_path(file.path())
            && let Some(content) = file.contents_utf8()
        {
            out.push((file.path().display().to_string(), content));
        }
    }
    for sub in dir.dirs() {
        collect_embedded_yaml(sub, out);
    }
}

fn collect_disk_yaml(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), CatalogError> {
    let entries = fs::read_dir(dir).map_err(|source| CatalogError::Io {
        path: dir.display().to_string(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| CatalogError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect_disk_yaml(&path, out)?;
        } else if is_yaml_path(&path) {
            out.push(path);
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FeatureManifestDto {
    id: Option<String>,
    category: Option<String>,
    display_name: Option<String>,
    tier: Option<String>,
    last_reviewed: Option<String>,
    summary: Option<BTreeMap<String, String>>,
    when_to_use: Option<BTreeMap<String, Vec<String>>>,
    pros: Option<BTreeMap<String, Vec<String>>>,
    cons: Option<BTreeMap<String, Vec<String>>>,
    requires: Option<Vec<String>>,
    conflicts: Option<Vec<String>>,
    suggests: Option<Vec<String>>,
    alternatives: Option<Vec<String>>,
    packages: Option<Vec<PackageRefDto>>,
    files: Option<Vec<FileTemplateDto>>,
    patches: Option<Vec<PatchTemplateDto>>,
    json_merges: Option<Vec<JsonMergeTemplateDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackageRefDto {
    id: Option<String>,
    versions_by_tfm: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileTemplateDto {
    template: Option<String>,
    target: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatchTemplateDto {
    file: Option<String>,
    slot: Option<String>,
    template: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonMergeTemplateDto {
    file: Option<String>,
    template: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_embedded_loads_all_initial_manifests() {
        let registry = CatalogLoader::load_embedded().expect("embedded catalog should load");

        let jwt = registry.get("auth.jwt").expect("auth.jwt should exist");
        assert_eq!(jwt.display_name, "JWT Bearer");
        assert_eq!(jwt.category, "auth");
        assert_eq!(jwt.tier, "core");
        assert!(jwt.conflicts.contains(&"auth.cookie".to_string()));
        assert_eq!(jwt.packages.len(), 1);
        assert_eq!(jwt.packages[0].versions_by_tfm["net8.0"], "8.0.11");
        assert_eq!(jwt.packages[0].versions_by_tfm["net10.0"], "10.0.0");
        assert!(jwt.summary.contains_key("tr"));

        assert!(registry.get("auth.cookie").is_some());
        assert!(registry.get("mod.healthchecks").is_some());
    }

    #[test]
    fn parse_yaml_missing_id_fails() {
        let err = CatalogLoader::parse_yaml("displayName: Test\n", "<test>").unwrap_err();
        assert!(matches!(
            err,
            CatalogError::MissingField { field: "id", .. }
        ));
    }

    #[test]
    fn parse_yaml_missing_patch_slot_fails() {
        let yaml = r"
id: test.feature
displayName: Test Feature
patches:
  - file: Program.cs
    template: features/test/services.sbn
";
        let err = CatalogLoader::parse_yaml(yaml, "<test>").unwrap_err();
        assert!(matches!(
            err,
            CatalogError::MissingField {
                field: "patches.slot",
                ..
            }
        ));
    }

    #[test]
    fn load_from_directory_loads_yaml_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("sample.yaml");
        fs::write(
            &file,
            "id: mod.sample\ndisplayName: Sample\ncategory: modules\nrequires: [auth.jwt]\n",
        )
        .expect("write");

        let registry = CatalogLoader::load_from_directory(dir.path()).expect("load dir");
        let sample = registry.get("mod.sample").expect("sample");
        assert_eq!(sample.requires, vec!["auth.jwt".to_string()]);
    }

    #[test]
    fn registry_duplicate_id_fails() {
        let err = FeatureRegistry::new([
            FeatureDefinition::minimal("dup", "A"),
            FeatureDefinition::minimal("dup", "B"),
        ])
        .unwrap_err();
        assert!(matches!(err, CatalogError::DuplicateId(id) if id == "dup"));
    }
}
