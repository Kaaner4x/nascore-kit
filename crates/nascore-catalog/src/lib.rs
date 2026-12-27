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

    #[error("invalid value '{value}' for manifest field '{field}': {source_name}")]
    InvalidField {
        field: &'static str,
        value: String,
        source_name: String,
    },

    #[error("duplicate feature id: {0}")]
    DuplicateId(String),

    #[error("duplicate blueprint id: {0}")]
    DuplicateBlueprintId(String),

    #[error("duplicate stack id: {0}")]
    DuplicateStackId(String),

    #[error("duplicate kit id: {0}")]
    DuplicateKitId(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageFormat {
    Csproj,
    PackageJson,
    CargoToml,
}

impl PackageFormat {
    fn parse(value: &str, source_name: &str) -> Result<Self, CatalogError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "csproj" => Ok(Self::Csproj),
            "package-json" | "package_json" | "npm" => Ok(Self::PackageJson),
            "cargo-toml" | "cargo_toml" | "cargo" => Ok(Self::CargoToml),
            other => Err(CatalogError::InvalidField {
                field: "packageTarget.format",
                value: other.to_string(),
                source_name: source_name.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageTarget {
    pub file: String,
    pub format: PackageFormat,
    pub version_option: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlueprintOption {
    pub name: String,
    pub label: String,
    pub default: Option<String>,
    pub choices: Vec<String>,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRef {
    pub id: String,
    pub version: Option<String>,
    pub versions_by_target: BTreeMap<String, String>,
    pub dev: bool,
}

impl PackageRef {
    #[must_use]
    pub fn resolve_version(&self, target_key: Option<&str>) -> Option<&str> {
        if let Some(key) = target_key
            && let Some(ver) = self.versions_by_target.get(key)
        {
            return Some(ver.as_str());
        }
        self.version.as_deref()
    }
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
pub struct BlueprintDefinition {
    pub id: String,
    pub display_name: String,
    pub stack: String,
    pub category: String,
    pub tier: String,
    pub last_reviewed: Option<String>,
    pub summary: BTreeMap<String, String>,
    pub options: Vec<BlueprintOption>,
    pub files: Vec<FileTemplate>,
    pub default_features: Vec<String>,
    pub package_target: Option<PackageTarget>,
    pub required_tools: Vec<String>,
}

impl BlueprintDefinition {
    #[must_use]
    pub fn minimal(
        id: impl Into<String>,
        display_name: impl Into<String>,
        stack: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            stack: stack.into(),
            category: String::new(),
            tier: "core".to_string(),
            last_reviewed: None,
            summary: BTreeMap::new(),
            options: Vec::new(),
            files: Vec::new(),
            default_features: Vec::new(),
            package_target: None,
            required_tools: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureDefinition {
    pub id: String,
    pub display_name: String,
    pub category: String,
    pub tier: String,
    pub last_reviewed: Option<String>,
    pub blueprints: Vec<String>,
    pub stacks: Vec<String>,
    pub exclude_blueprints: Vec<String>,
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
            blueprints: Vec::new(),
            stacks: Vec::new(),
            exclude_blueprints: Vec::new(),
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

    #[must_use]
    pub fn is_universal(&self) -> bool {
        self.blueprints.is_empty() && self.stacks.is_empty()
    }

    #[must_use]
    pub fn supports_blueprint(&self, blueprint: &BlueprintDefinition) -> bool {
        if self.exclude_blueprints.iter().any(|b| b == &blueprint.id) {
            return false;
        }
        if self.is_universal() {
            return true;
        }
        self.blueprints.iter().any(|b| b == &blueprint.id)
            || self.stacks.iter().any(|s| s == &blueprint.stack)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackDefinition {
    pub id: String,
    pub display_name: String,
    pub order: u32,
    pub summary: BTreeMap<String, String>,
}

impl StackDefinition {
    #[must_use]
    pub fn minimal(id: impl Into<String>, display_name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            order: 100,
            summary: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StackRegistry {
    stacks: BTreeMap<String, StackDefinition>,
}

impl StackRegistry {
    pub fn new(items: impl IntoIterator<Item = StackDefinition>) -> Result<Self, CatalogError> {
        let mut stacks = BTreeMap::new();
        for item in items {
            if stacks.contains_key(&item.id) {
                return Err(CatalogError::DuplicateStackId(item.id));
            }
            stacks.insert(item.id.clone(), item);
        }
        Ok(Self { stacks })
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&StackDefinition> {
        self.stacks.get(id)
    }

    #[must_use]
    pub fn all(&self) -> Vec<&StackDefinition> {
        let mut items: Vec<&StackDefinition> = self.stacks.values().collect();
        items.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
        items
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.stacks.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stacks.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct StackGroup<'a> {
    pub id: &'a str,
    pub display_name: &'a str,
    pub summary: Option<&'a str>,
    pub blueprints: Vec<&'a BlueprintDefinition>,
}

#[derive(Debug, Clone)]
pub struct BlueprintRegistry {
    blueprints: BTreeMap<String, BlueprintDefinition>,
}

impl BlueprintRegistry {
    pub fn new(items: impl IntoIterator<Item = BlueprintDefinition>) -> Result<Self, CatalogError> {
        let mut blueprints = BTreeMap::new();
        for item in items {
            if blueprints.contains_key(&item.id) {
                return Err(CatalogError::DuplicateBlueprintId(item.id));
            }
            blueprints.insert(item.id.clone(), item);
        }
        Ok(Self { blueprints })
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&BlueprintDefinition> {
        self.blueprints.get(id)
    }

    #[must_use]
    pub fn all(&self) -> Vec<&BlueprintDefinition> {
        self.blueprints.values().collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.blueprints.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blueprints.is_empty()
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KitMergeStrategy {
    #[default]
    Error,
    AppendLines,
}

impl KitMergeStrategy {
    fn parse(value: &str, source_name: &str) -> Result<Self, CatalogError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "error" | "fail" => Ok(Self::Error),
            "append-lines" | "append_lines" | "append" => Ok(Self::AppendLines),
            other => Err(CatalogError::InvalidField {
                field: "files.merge",
                value: other.to_string(),
                source_name: source_name.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitFileTemplate {
    pub template: String,
    pub target: String,
    pub merge: KitMergeStrategy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitDefinition {
    pub id: String,
    pub display_name: String,
    pub category: String,
    pub tier: String,
    pub last_reviewed: Option<String>,
    pub summary: BTreeMap<String, String>,
    pub options: Vec<BlueprintOption>,
    pub files: Vec<KitFileTemplate>,
}

#[derive(Debug, Clone, Default)]
pub struct KitRegistry {
    kits: BTreeMap<String, KitDefinition>,
}

impl KitRegistry {
    pub fn new(items: impl IntoIterator<Item = KitDefinition>) -> Result<Self, CatalogError> {
        let mut kits = BTreeMap::new();
        for item in items {
            if kits.contains_key(&item.id) {
                return Err(CatalogError::DuplicateKitId(item.id));
            }
            kits.insert(item.id.clone(), item);
        }
        Ok(Self { kits })
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&KitDefinition> {
        self.kits.get(id)
    }

    #[must_use]
    pub fn all(&self) -> Vec<&KitDefinition> {
        self.kits.values().collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.kits.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kits.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct Catalog {
    pub stacks: StackRegistry,
    pub blueprints: BlueprintRegistry,
    pub features: FeatureRegistry,
    pub kits: KitRegistry,
}

impl Catalog {
    pub fn new(
        blueprints: impl IntoIterator<Item = BlueprintDefinition>,
        features: impl IntoIterator<Item = FeatureDefinition>,
    ) -> Result<Self, CatalogError> {
        Self::with_stacks(std::iter::empty(), blueprints, features)
    }

    pub fn with_stacks(
        stacks: impl IntoIterator<Item = StackDefinition>,
        blueprints: impl IntoIterator<Item = BlueprintDefinition>,
        features: impl IntoIterator<Item = FeatureDefinition>,
    ) -> Result<Self, CatalogError> {
        Self::with_all(stacks, blueprints, features, std::iter::empty())
    }

    pub fn with_all(
        stacks: impl IntoIterator<Item = StackDefinition>,
        blueprints: impl IntoIterator<Item = BlueprintDefinition>,
        features: impl IntoIterator<Item = FeatureDefinition>,
        kits: impl IntoIterator<Item = KitDefinition>,
    ) -> Result<Self, CatalogError> {
        Ok(Self {
            stacks: StackRegistry::new(stacks)?,
            blueprints: BlueprintRegistry::new(blueprints)?,
            features: FeatureRegistry::new(features)?,
            kits: KitRegistry::new(kits)?,
        })
    }

    pub fn load_default() -> Result<Self, CatalogError> {
        CatalogLoader::load_embedded_catalog()
    }

    #[must_use]
    pub fn features_for_blueprint(
        &self,
        blueprint: &BlueprintDefinition,
    ) -> Vec<&FeatureDefinition> {
        self.features
            .all()
            .into_iter()
            .filter(|f| f.supports_blueprint(blueprint))
            .collect()
    }

    #[must_use]
    pub fn blueprints_for_stack(&self, stack_id: &str) -> Vec<&BlueprintDefinition> {
        self.blueprints
            .all()
            .into_iter()
            .filter(|bp| bp.stack == stack_id)
            .collect()
    }

    #[must_use]
    pub fn find_blueprint_by_stack_and_type(
        &self,
        stack_id: &str,
        type_id: &str,
    ) -> Option<&BlueprintDefinition> {
        let qualified = format!("{stack_id}.{type_id}");
        self.blueprints
            .all()
            .into_iter()
            .find(|bp| bp.stack == stack_id && (bp.id == type_id || bp.id == qualified))
    }

    #[must_use]
    pub fn stack_groups(&self) -> Vec<StackGroup<'_>> {
        let mut by_stack: BTreeMap<&str, Vec<&BlueprintDefinition>> = BTreeMap::new();
        for bp in self.blueprints.all() {
            by_stack.entry(bp.stack.as_str()).or_default().push(bp);
        }

        let mut groups = Vec::new();
        for stack in self.stacks.all() {
            if let Some(bps) = by_stack.remove(stack.id.as_str()) {
                groups.push(StackGroup {
                    id: stack.id.as_str(),
                    display_name: stack.display_name.as_str(),
                    summary: stack
                        .summary
                        .get("en")
                        .or_else(|| stack.summary.get("tr"))
                        .map(String::as_str),
                    blueprints: bps,
                });
            }
        }

        for (stack_id, bps) in by_stack {
            groups.push(StackGroup {
                id: stack_id,
                display_name: stack_id,
                summary: None,
                blueprints: bps,
            });
        }

        groups
    }
}

enum ManifestKind {
    Stack,
    Blueprint,
    Feature,
    Kit,
}

pub struct CatalogLoader;

impl CatalogLoader {
    pub fn load_embedded_catalog() -> Result<Catalog, CatalogError> {
        let mut yaml_entries = Vec::new();
        collect_embedded_yaml(&EMBEDDED_CATALOG, &mut yaml_entries);
        yaml_entries.sort_by(|a, b| a.0.cmp(&b.0));

        if yaml_entries.is_empty() {
            return Err(CatalogError::EmptyEmbeddedCatalog);
        }

        let mut stacks = Vec::new();
        let mut blueprints = Vec::new();
        let mut features = Vec::new();
        let mut kits = Vec::new();
        for (path, content) in yaml_entries {
            match detect_manifest_kind(content, Path::new(&path), &path)? {
                ManifestKind::Stack => {
                    stacks.push(Self::parse_stack_yaml(content, &path)?);
                }
                ManifestKind::Blueprint => {
                    blueprints.push(Self::parse_blueprint_yaml(content, &path)?);
                }
                ManifestKind::Feature => {
                    features.push(Self::parse_yaml(content, &path)?);
                }
                ManifestKind::Kit => {
                    kits.push(Self::parse_kit_yaml(content, &path)?);
                }
            }
        }

        Catalog::with_all(stacks, blueprints, features, kits)
    }

    pub fn load_catalog_from_directory(dir: &Path) -> Result<Catalog, CatalogError> {
        if !dir.is_dir() {
            return Err(CatalogError::DirectoryNotFound(dir.display().to_string()));
        }

        let mut paths = Vec::new();
        collect_disk_yaml(dir, &mut paths)?;
        paths.sort();

        let mut stacks = Vec::new();
        let mut blueprints = Vec::new();
        let mut features = Vec::new();
        let mut kits = Vec::new();
        for path in paths {
            let source_name = path.display().to_string();
            let text = fs::read_to_string(&path).map_err(|source| CatalogError::Io {
                path: source_name.clone(),
                source,
            })?;
            let rel_path = path.strip_prefix(dir).unwrap_or(&path);
            match detect_manifest_kind(&text, rel_path, &source_name)? {
                ManifestKind::Stack => {
                    stacks.push(Self::parse_stack_yaml(&text, &source_name)?);
                }
                ManifestKind::Blueprint => {
                    blueprints.push(Self::parse_blueprint_yaml(&text, &source_name)?);
                }
                ManifestKind::Feature => {
                    features.push(Self::parse_yaml(&text, &source_name)?);
                }
                ManifestKind::Kit => {
                    kits.push(Self::parse_kit_yaml(&text, &source_name)?);
                }
            }
        }

        Catalog::with_all(stacks, blueprints, features, kits)
    }

    pub fn load_embedded() -> Result<FeatureRegistry, CatalogError> {
        Ok(Self::load_embedded_catalog()?.features)
    }

    pub fn load_from_directory(dir: &Path) -> Result<FeatureRegistry, CatalogError> {
        Ok(Self::load_catalog_from_directory(dir)?.features)
    }

    pub fn parse_stack_yaml(
        yaml: &str,
        source_name: &str,
    ) -> Result<StackDefinition, CatalogError> {
        if yaml.trim().is_empty() {
            return Err(CatalogError::Parse {
                source_name: source_name.to_string(),
                message: "empty manifest".to_string(),
            });
        }

        let dto: StackManifestDto =
            serde_yml::from_str(yaml).map_err(|err| CatalogError::Parse {
                source_name: source_name.to_string(),
                message: err.to_string(),
            })?;

        let id = require_non_empty(dto.id, "id", "<unknown>", source_name)?;
        let display_name = require_non_empty(dto.display_name, "displayName", &id, source_name)?;

        Ok(StackDefinition {
            id,
            display_name,
            order: dto.order.unwrap_or(100),
            summary: dto.summary.unwrap_or_default(),
        })
    }

    pub fn parse_blueprint_yaml(
        yaml: &str,
        source_name: &str,
    ) -> Result<BlueprintDefinition, CatalogError> {
        if yaml.trim().is_empty() {
            return Err(CatalogError::Parse {
                source_name: source_name.to_string(),
                message: "empty manifest".to_string(),
            });
        }

        let dto: BlueprintManifestDto =
            serde_yml::from_str(yaml).map_err(|err| CatalogError::Parse {
                source_name: source_name.to_string(),
                message: err.to_string(),
            })?;

        let id = require_non_empty(dto.id, "id", "<unknown>", source_name)?;
        let display_name = require_non_empty(dto.display_name, "displayName", &id, source_name)?;
        let stack = require_non_empty(dto.stack, "stack", &id, source_name)?;

        let tier = match dto.tier {
            Some(t) if !t.trim().is_empty() => t,
            _ => "core".to_string(),
        };

        let mut seen_options = std::collections::BTreeSet::new();
        let options = dto
            .options
            .unwrap_or_default()
            .into_iter()
            .map(|o| {
                let name = require_non_empty(o.name, "options.name", &id, source_name)?;
                if !seen_options.insert(name.clone()) {
                    return Err(CatalogError::InvalidField {
                        field: "options.name",
                        value: name,
                        source_name: source_name.to_string(),
                    });
                }
                let label = match o.label {
                    Some(l) if !l.trim().is_empty() => l,
                    _ => name.clone(),
                };
                let choices = o.choices.unwrap_or_default();
                if let Some(ref def) = o.default
                    && !choices.is_empty()
                    && !choices.iter().any(|c| c == def)
                {
                    return Err(CatalogError::InvalidField {
                        field: "options.default",
                        value: def.clone(),
                        source_name: source_name.to_string(),
                    });
                }
                Ok(BlueprintOption {
                    name,
                    label,
                    default: o.default,
                    choices,
                    required: o.required.unwrap_or(false),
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

        let package_target = match dto.package_target {
            Some(pt) => {
                let file = require_non_empty(pt.file, "packageTarget.file", &id, source_name)?;
                let format_str =
                    require_non_empty(pt.format, "packageTarget.format", &id, source_name)?;
                let format = PackageFormat::parse(&format_str, source_name)?;
                Some(PackageTarget {
                    file,
                    format,
                    version_option: pt.version_option,
                })
            }
            None => None,
        };

        Ok(BlueprintDefinition {
            id,
            display_name,
            stack,
            category: dto.category.unwrap_or_default(),
            tier,
            last_reviewed: dto.last_reviewed,
            summary: dto.summary.unwrap_or_default(),
            options,
            files,
            default_features: dto.default_features.unwrap_or_default(),
            package_target,
            required_tools: dto.required_tools.unwrap_or_default(),
        })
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
                    version: p.version,
                    versions_by_target: p.versions_by_target.unwrap_or_default(),
                    dev: p.dev.unwrap_or(false),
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
            blueprints: dto.blueprints.unwrap_or_default(),
            stacks: dto.stacks.unwrap_or_default(),
            exclude_blueprints: dto.exclude_blueprints.unwrap_or_default(),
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

    pub fn parse_kit_yaml(yaml: &str, source_name: &str) -> Result<KitDefinition, CatalogError> {
        if yaml.trim().is_empty() {
            return Err(CatalogError::Parse {
                source_name: source_name.to_string(),
                message: "empty manifest".to_string(),
            });
        }

        let dto: KitManifestDto = serde_yml::from_str(yaml).map_err(|err| CatalogError::Parse {
            source_name: source_name.to_string(),
            message: err.to_string(),
        })?;

        let id = require_non_empty(dto.id, "id", "<unknown>", source_name)?;
        let display_name = require_non_empty(dto.display_name, "displayName", &id, source_name)?;
        let tier = match dto.tier {
            Some(t) if !t.trim().is_empty() => t,
            _ => "core".to_string(),
        };

        let mut seen_options = std::collections::BTreeSet::new();
        let options = dto
            .options
            .unwrap_or_default()
            .into_iter()
            .map(|o| {
                let name = require_non_empty(o.name, "options.name", &id, source_name)?;
                if !seen_options.insert(name.clone()) {
                    return Err(CatalogError::InvalidField {
                        field: "options.name",
                        value: name,
                        source_name: source_name.to_string(),
                    });
                }
                let label = match o.label {
                    Some(l) if !l.trim().is_empty() => l,
                    _ => name.clone(),
                };
                let choices = o.choices.unwrap_or_default();
                if let Some(ref def) = o.default
                    && !choices.is_empty()
                    && !choices.iter().any(|c| c == def)
                {
                    return Err(CatalogError::InvalidField {
                        field: "options.default",
                        value: def.clone(),
                        source_name: source_name.to_string(),
                    });
                }
                Ok(BlueprintOption {
                    name,
                    label,
                    default: o.default,
                    choices,
                    required: o.required.unwrap_or(false),
                })
            })
            .collect::<Result<Vec<_>, CatalogError>>()?;

        let files = dto
            .files
            .unwrap_or_default()
            .into_iter()
            .map(|f| {
                let merge = match f.merge {
                    Some(m) if !m.trim().is_empty() => KitMergeStrategy::parse(&m, source_name)?,
                    _ => KitMergeStrategy::Error,
                };
                Ok(KitFileTemplate {
                    template: require_non_empty(f.template, "files.template", &id, source_name)?,
                    target: require_non_empty(f.target, "files.target", &id, source_name)?,
                    merge,
                })
            })
            .collect::<Result<Vec<_>, CatalogError>>()?;

        Ok(KitDefinition {
            id,
            display_name,
            category: dto.category.unwrap_or_default(),
            tier,
            last_reviewed: dto.last_reviewed,
            summary: dto.summary.unwrap_or_default(),
            options,
            files,
        })
    }
}

fn detect_manifest_kind(
    yaml: &str,
    path: &Path,
    source_name: &str,
) -> Result<ManifestKind, CatalogError> {
    if yaml.trim().is_empty() {
        return Err(CatalogError::Parse {
            source_name: source_name.to_string(),
            message: "empty manifest".to_string(),
        });
    }

    let header: ManifestHeaderDto =
        serde_yml::from_str(yaml).map_err(|err| CatalogError::Parse {
            source_name: source_name.to_string(),
            message: err.to_string(),
        })?;

    match header.kind.as_deref().map(str::trim) {
        Some("stack") => Ok(ManifestKind::Stack),
        Some("blueprint") => Ok(ManifestKind::Blueprint),
        Some("feature") => Ok(ManifestKind::Feature),
        Some("kit") => Ok(ManifestKind::Kit),
        Some(other) => Err(CatalogError::InvalidField {
            field: "kind",
            value: other.to_string(),
            source_name: source_name.to_string(),
        }),
        None => {
            if path
                .components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("stacks"))
            {
                Ok(ManifestKind::Stack)
            } else if path
                .components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("blueprints"))
            {
                Ok(ManifestKind::Blueprint)
            } else if path
                .components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("kits"))
            {
                Ok(ManifestKind::Kit)
            } else {
                Ok(ManifestKind::Feature)
            }
        }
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
struct ManifestHeaderDto {
    kind: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StackManifestDto {
    id: Option<String>,
    display_name: Option<String>,
    order: Option<u32>,
    summary: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlueprintManifestDto {
    id: Option<String>,
    display_name: Option<String>,
    stack: Option<String>,
    category: Option<String>,
    tier: Option<String>,
    last_reviewed: Option<String>,
    summary: Option<BTreeMap<String, String>>,
    options: Option<Vec<BlueprintOptionDto>>,
    files: Option<Vec<FileTemplateDto>>,
    default_features: Option<Vec<String>>,
    package_target: Option<PackageTargetDto>,
    required_tools: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlueprintOptionDto {
    name: Option<String>,
    label: Option<String>,
    default: Option<String>,
    choices: Option<Vec<String>>,
    required: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KitManifestDto {
    id: Option<String>,
    display_name: Option<String>,
    category: Option<String>,
    tier: Option<String>,
    last_reviewed: Option<String>,
    summary: Option<BTreeMap<String, String>>,
    options: Option<Vec<BlueprintOptionDto>>,
    files: Option<Vec<KitFileTemplateDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KitFileTemplateDto {
    template: Option<String>,
    target: Option<String>,
    merge: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackageTargetDto {
    file: Option<String>,
    format: Option<String>,
    version_option: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FeatureManifestDto {
    id: Option<String>,
    category: Option<String>,
    display_name: Option<String>,
    tier: Option<String>,
    last_reviewed: Option<String>,
    blueprints: Option<Vec<String>>,
    stacks: Option<Vec<String>>,
    exclude_blueprints: Option<Vec<String>>,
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
    version: Option<String>,
    #[serde(alias = "versionsByTfm")]
    versions_by_target: Option<BTreeMap<String, String>>,
    dev: Option<bool>,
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
    fn load_embedded_catalog_loads_blueprints_and_features() {
        let catalog = Catalog::load_default().expect("embedded catalog should load");

        let dotnet = catalog
            .blueprints
            .get("dotnet.webapi")
            .expect("dotnet.webapi blueprint should exist");
        assert_eq!(dotnet.stack, "dotnet");
        assert_eq!(dotnet.options.len(), 1);
        assert_eq!(dotnet.options[0].name, "tfm");
        assert_eq!(
            dotnet.package_target.as_ref().map(|p| p.format),
            Some(PackageFormat::Csproj)
        );

        let node = catalog
            .blueprints
            .get("node.api")
            .expect("node.api blueprint should exist");
        assert_eq!(node.stack, "node");
        assert_eq!(
            node.package_target.as_ref().map(|p| p.format),
            Some(PackageFormat::PackageJson)
        );

        let jwt = catalog
            .features
            .get("auth.jwt")
            .expect("auth.jwt should exist");
        assert_eq!(jwt.display_name, "JWT Bearer");
        assert_eq!(jwt.category, "auth");
        assert_eq!(jwt.tier, "core");
        assert!(jwt.conflicts.contains(&"auth.cookie".to_string()));
        assert_eq!(jwt.packages.len(), 1);
        assert_eq!(jwt.packages[0].versions_by_target["net8.0"], "8.0.11");
        assert_eq!(jwt.packages[0].versions_by_target["net10.0"], "10.0.0");
        assert!(jwt.supports_blueprint(dotnet));
        assert!(!jwt.supports_blueprint(node));

        let docker = catalog
            .features
            .get("mod.docker")
            .expect("mod.docker should exist");
        assert!(docker.is_universal());
        assert!(docker.supports_blueprint(dotnet));
        assert!(docker.supports_blueprint(node));

        assert!(catalog.features.get("auth.cookie").is_some());
        assert!(catalog.features.get("mod.healthchecks").is_some());
        assert!(catalog.features.get("sec.codeql").is_some());
        assert!(catalog.features.get("mod.github-actions").is_some());
        assert!(catalog.features.get("mod.pre-commit").is_some());

        let expected_stacks = [
            ("dotnet", 4),
            ("nextjs", 2),
            ("node", 1),
            ("rust", 4),
            ("go", 2),
            ("embedded", 1),
            ("python", 2),
            ("terraform", 2),
            ("k8s", 1),
            ("microservices", 1),
            ("security", 1),
        ];
        assert_eq!(catalog.stacks.len(), expected_stacks.len());
        let stack_ids: Vec<&str> = catalog.stack_groups().into_iter().map(|g| g.id).collect();
        let expected_ids: Vec<&str> = expected_stacks.iter().map(|(id, _)| *id).collect();
        assert_eq!(stack_ids, expected_ids);
        for (stack_id, expected_count) in expected_stacks {
            assert_eq!(catalog.blueprints_for_stack(stack_id).len(), expected_count);
        }

        let lookups = [
            ("dotnet", "webapi", "dotnet.webapi"),
            ("dotnet", "dotnet.console", "dotnet.console"),
            ("nextjs", "app-router", "nextjs.app-router"),
            ("rust", "axum-api", "rust.axum-api"),
            ("go", "api", "go.api"),
            ("embedded", "c-cmake", "embedded.c-cmake"),
            ("python", "fastapi", "python.fastapi"),
            ("terraform", "aws-module", "terraform.aws-module"),
            ("k8s", "helm-chart", "k8s.helm-chart"),
            ("microservices", "compose", "microservices.compose"),
            ("security", "python-scanner", "security.python-scanner"),
        ];
        for (stack, kind, expected_id) in lookups {
            assert_eq!(
                catalog
                    .find_blueprint_by_stack_and_type(stack, kind)
                    .map(|b| b.id.as_str()),
                Some(expected_id)
            );
        }
    }

    #[test]
    fn stack_registry_orders_by_order_then_id_and_rejects_duplicates() {
        let mut s1 = StackDefinition::minimal("zeta", "Zeta");
        s1.order = 20;
        let mut s2 = StackDefinition::minimal("alpha", "Alpha");
        s2.order = 10;
        let mut s3 = StackDefinition::minimal("beta", "Beta");
        s3.order = 20;

        let reg = StackRegistry::new([s1, s2, s3]).expect("stack registry");
        let ids: Vec<&str> = reg.all().into_iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["alpha", "beta", "zeta"]);

        let dup = StackRegistry::new([
            StackDefinition::minimal("dup", "One"),
            StackDefinition::minimal("dup", "Two"),
        ])
        .unwrap_err();
        assert!(matches!(dup, CatalogError::DuplicateStackId(id) if id == "dup"));
    }

    #[test]
    fn parse_stack_yaml_validates_required_fields() {
        let parsed = CatalogLoader::parse_stack_yaml(
            "kind: stack\nid: rust\ndisplayName: Rust\norder: 15\n",
            "<test>",
        )
        .expect("parse stack");
        assert_eq!(parsed.id, "rust");
        assert_eq!(parsed.display_name, "Rust");
        assert_eq!(parsed.order, 15);

        let err = CatalogLoader::parse_stack_yaml("kind: stack\nid: rust\n", "<test>").unwrap_err();
        assert!(matches!(
            err,
            CatalogError::MissingField {
                field: "displayName",
                ..
            }
        ));
    }

    #[test]
    fn feature_supports_blueprint_matches_stack_and_universal() {
        let dotnet = BlueprintDefinition::minimal("dotnet.webapi", "Web API", "dotnet");
        let rust_bp = BlueprintDefinition::minimal("rust.axum", "Axum API", "rust");

        let mut stack_feature = FeatureDefinition::minimal("obs.otel", "OpenTelemetry");
        stack_feature.stacks.push("dotnet".to_string());
        assert!(stack_feature.supports_blueprint(&dotnet));
        assert!(!stack_feature.supports_blueprint(&rust_bp));

        let universal = FeatureDefinition::minimal("mod.docker", "Docker");
        assert!(universal.supports_blueprint(&dotnet));
        assert!(universal.supports_blueprint(&rust_bp));
    }

    #[test]
    fn package_ref_supports_legacy_versions_by_tfm_alias_and_default_version() {
        let yaml = r#"
id: test.pkg
displayName: Test Pkg
packages:
  - id: Legacy.Pkg
    versionsByTfm:
      net8.0: "8.0.0"
  - id: Fixed.Pkg
    version: "^1.2.3"
    dev: true
"#;
        let feature = CatalogLoader::parse_yaml(yaml, "<test>").expect("parse");
        assert_eq!(
            feature.packages[0].resolve_version(Some("net8.0")),
            Some("8.0.0")
        );
        assert_eq!(feature.packages[0].resolve_version(Some("net10.0")), None);
        assert_eq!(feature.packages[1].resolve_version(None), Some("^1.2.3"));
        assert!(feature.packages[1].dev);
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
    fn parse_blueprint_missing_stack_fails() {
        let yaml = "kind: blueprint\nid: test.bp\ndisplayName: Test BP\n";
        let err = CatalogLoader::parse_blueprint_yaml(yaml, "<test>").unwrap_err();
        assert!(matches!(
            err,
            CatalogError::MissingField { field: "stack", .. }
        ));
    }

    #[test]
    fn parse_blueprint_invalid_package_format_fails() {
        let yaml = r"
kind: blueprint
id: test.bp
displayName: Test BP
stack: python
packageTarget:
  file: pyproject.toml
  format: unknown-fmt
";
        let err = CatalogLoader::parse_blueprint_yaml(yaml, "<test>").unwrap_err();
        assert!(matches!(
            err,
            CatalogError::InvalidField {
                field: "packageTarget.format",
                ..
            }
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
    fn load_catalog_from_directory_loads_blueprints_and_features() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("bp.yaml"),
            "kind: blueprint\nid: rust.cli\ndisplayName: Rust CLI\nstack: rust\n",
        )
        .expect("write bp");
        fs::write(
            dir.path().join("sample.yaml"),
            "id: mod.sample\ndisplayName: Sample\ncategory: modules\nrequires: [auth.jwt]\n",
        )
        .expect("write feature");

        let catalog = CatalogLoader::load_catalog_from_directory(dir.path()).expect("load dir");
        assert!(catalog.blueprints.get("rust.cli").is_some());
        let sample = catalog.features.get("mod.sample").expect("sample");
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

        let bp_err = BlueprintRegistry::new([
            BlueprintDefinition::minimal("dup.bp", "A", "rust"),
            BlueprintDefinition::minimal("dup.bp", "B", "rust"),
        ])
        .unwrap_err();
        assert!(matches!(bp_err, CatalogError::DuplicateBlueprintId(id) if id == "dup.bp"));
    }

    #[test]
    fn load_catalog_ignores_ancestor_blueprints_folder_name() {
        let root = tempfile::tempdir().expect("tempdir");
        let catalog_dir = root.path().join("blueprints").join("custom-catalog");
        fs::create_dir_all(&catalog_dir).expect("mkdir");
        fs::write(
            catalog_dir.join("feat.yaml"),
            "id: mod.inside\ndisplayName: Inside\n",
        )
        .expect("write");

        let catalog = CatalogLoader::load_catalog_from_directory(&catalog_dir).expect("load");
        assert!(catalog.features.get("mod.inside").is_some());
        assert!(catalog.blueprints.is_empty());
    }

    #[test]
    fn parse_blueprint_rejects_duplicate_options_and_invalid_default() {
        let dup_yaml = r"
kind: blueprint
id: test.dup
displayName: Dup
stack: rust
options:
  - name: port
  - name: port
";
        assert!(matches!(
            CatalogLoader::parse_blueprint_yaml(dup_yaml, "<test>"),
            Err(CatalogError::InvalidField {
                field: "options.name",
                ..
            })
        ));

        let bad_default_yaml = r"
kind: blueprint
id: test.baddef
displayName: Bad Default
stack: dotnet
options:
  - name: tfm
    default: net9.0
    choices: [net10.0, net8.0]
";
        assert!(matches!(
            CatalogLoader::parse_blueprint_yaml(bad_default_yaml, "<test>"),
            Err(CatalogError::InvalidField {
                field: "options.default",
                ..
            })
        ));
    }
}
