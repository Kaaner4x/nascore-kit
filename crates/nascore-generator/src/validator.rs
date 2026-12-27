use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use minijinja::Environment;
use nascore_catalog::{BlueprintDefinition, Catalog, FeatureDefinition};
use nascore_engine::{FeatureResolver, ResolutionError};
use serde::Serialize;

use crate::{
    GenerationRequest, InitKitsRequest, PatchEngine, ProjectGenerator, TemplateSource,
    build_template_context, render_inline, validate_relative_path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub code: &'static str,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationStats {
    pub stacks: usize,
    pub blueprints: usize,
    pub features: usize,
    pub kits: usize,
    pub templates_checked: usize,
    pub dry_run_combinations: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub valid: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub stats: ValidationStats,
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn errors(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Warning)
    }

    #[must_use]
    pub fn from_load_error(message: impl Into<String>) -> Self {
        let issues = vec![ValidationIssue {
            severity: ValidationSeverity::Error,
            code: "catalog.load",
            subject: "catalog".to_string(),
            message: message.into(),
        }];
        Self {
            valid: false,
            error_count: 1,
            warning_count: 0,
            stats: ValidationStats::default(),
            issues,
        }
    }
}

pub struct CatalogValidator;

impl CatalogValidator {
    #[must_use]
    pub fn validate(catalog: &Catalog, templates: &TemplateSource) -> ValidationReport {
        let mut issues = Vec::new();
        let mut stats = ValidationStats {
            stacks: catalog.stacks.len(),
            blueprints: catalog.blueprints.len(),
            features: catalog.features.len(),
            kits: catalog.kits.len(),
            templates_checked: 0,
            dry_run_combinations: 0,
        };

        validate_schema(catalog, &mut issues);
        stats.templates_checked = validate_templates_and_paths(catalog, templates, &mut issues);
        validate_feature_graph(catalog, &mut issues);
        validate_scopes(catalog, &mut issues);
        validate_patch_slots(catalog, templates, &mut issues);
        validate_package_versions(catalog, &mut issues);
        stats.dry_run_combinations = validate_dry_run_plans(catalog, templates, &mut issues);

        let error_count = issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Error)
            .count();
        let warning_count = issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Warning)
            .count();

        ValidationReport {
            valid: error_count == 0,
            error_count,
            warning_count,
            stats,
            issues,
        }
    }
}

fn push_error(
    issues: &mut Vec<ValidationIssue>,
    code: &'static str,
    subject: impl Into<String>,
    message: impl Into<String>,
) {
    issues.push(ValidationIssue {
        severity: ValidationSeverity::Error,
        code,
        subject: subject.into(),
        message: message.into(),
    });
}

fn push_warning(
    issues: &mut Vec<ValidationIssue>,
    code: &'static str,
    subject: impl Into<String>,
    message: impl Into<String>,
) {
    issues.push(ValidationIssue {
        severity: ValidationSeverity::Warning,
        code,
        subject: subject.into(),
        message: message.into(),
    });
}

fn validate_schema(catalog: &Catalog, issues: &mut Vec<ValidationIssue>) {
    for stack in catalog.stacks.all() {
        let subject = format!("stack:{}", stack.id);
        if stack.id.trim().is_empty() {
            push_error(issues, "schema.empty_id", &subject, "stack id is empty");
        }
        if stack.display_name.trim().is_empty() {
            push_error(
                issues,
                "schema.empty_display_name",
                &subject,
                "stack displayName is empty",
            );
        }
    }

    for bp in catalog.blueprints.all() {
        validate_blueprint_schema(catalog, bp, issues);
    }

    for feat in catalog.features.all() {
        let subject = format!("feature:{}", feat.id);
        if feat.id.trim().is_empty() {
            push_error(issues, "schema.empty_id", &subject, "feature id is empty");
        }
        if feat.display_name.trim().is_empty() {
            push_error(
                issues,
                "schema.empty_display_name",
                &subject,
                "feature displayName is empty",
            );
        }
    }

    for kit in catalog.kits.all() {
        let subject = format!("kit:{}", kit.id);
        if kit.id.trim().is_empty() {
            push_error(issues, "schema.empty_id", &subject, "kit id is empty");
        }
        if kit.display_name.trim().is_empty() {
            push_error(
                issues,
                "schema.empty_display_name",
                &subject,
                "kit displayName is empty",
            );
        }
        if kit.files.is_empty() {
            push_error(
                issues,
                "schema.empty_kit_files",
                &subject,
                "kit declares no files",
            );
        }
        validate_options(&kit.options, &subject, issues);
    }
}

fn validate_blueprint_schema(
    catalog: &Catalog,
    bp: &BlueprintDefinition,
    issues: &mut Vec<ValidationIssue>,
) {
    let subject = format!("blueprint:{}", bp.id);

    if bp.id.trim().is_empty() {
        push_error(issues, "schema.empty_id", &subject, "blueprint id is empty");
    }
    if bp.display_name.trim().is_empty() {
        push_error(
            issues,
            "schema.empty_display_name",
            &subject,
            "blueprint displayName is empty",
        );
    }
    if bp.stack.trim().is_empty() {
        push_error(
            issues,
            "schema.empty_stack",
            &subject,
            "blueprint stack is empty",
        );
    } else if !catalog.stacks.is_empty() && catalog.stacks.get(&bp.stack).is_none() {
        push_warning(
            issues,
            "schema.undeclared_stack",
            &subject,
            format!(
                "blueprint stack '{}' is not declared in catalog stacks",
                bp.stack
            ),
        );
    }

    validate_blueprint_options(bp, &subject, issues);

    if let Some(ref pt) = bp.package_target {
        if let Err(err) = validate_relative_path(&pt.file) {
            push_error(
                issues,
                "path.unsafe",
                &subject,
                format!("unsafe packageTarget.file '{}': {err}", pt.file),
            );
        }
        if let Err(message) = check_template_syntax("packageTarget.file", &pt.file) {
            push_error(
                issues,
                "template.syntax",
                &subject,
                format!("invalid MiniJinja syntax in packageTarget.file: {message}"),
            );
        }
        if let Some(ref version_opt) = pt.version_option
            && !bp.options.iter().any(|o| &o.name == version_opt)
        {
            push_error(
                issues,
                "schema.invalid_version_option",
                &subject,
                format!(
                    "packageTarget.versionOption '{version_opt}' is not defined in blueprint options"
                ),
            );
        }

        let sample_opts = sample_options_for_blueprint(bp);
        let ctx = build_template_context("SampleApp", &bp.id, &bp.stack, &sample_opts, &[]);
        if let Ok(rendered_pkg_file) = render_inline(&pt.file, &ctx, "packageTarget.file") {
            let bp_targets: BTreeSet<String> = bp
                .files
                .iter()
                .filter_map(|f| render_inline(&f.target, &ctx, "blueprint.files.target").ok())
                .collect();
            if !bp_targets.contains(&rendered_pkg_file) {
                push_error(
                    issues,
                    "schema.missing_package_target_file",
                    &subject,
                    format!(
                        "packageTarget.file '{rendered_pkg_file}' is not produced by blueprint files"
                    ),
                );
            }
        }
    }

    for feat_id in &bp.default_features {
        match catalog.features.get(feat_id) {
            None => push_error(
                issues,
                "schema.unknown_default_feature",
                &subject,
                format!("default feature '{feat_id}' does not exist in catalog"),
            ),
            Some(feat) if !feat.supports_blueprint(bp) => push_error(
                issues,
                "schema.incompatible_default_feature",
                &subject,
                format!("default feature '{feat_id}' is not compatible with blueprint"),
            ),
            Some(_) => {}
        }
    }
}

fn validate_blueprint_options(
    bp: &BlueprintDefinition,
    subject: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    validate_options(&bp.options, subject, issues);
}

fn validate_options(
    options: &[nascore_catalog::BlueprintOption],
    subject: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut seen_options = BTreeSet::new();
    for opt in options {
        if opt.name.trim().is_empty() {
            push_error(
                issues,
                "schema.empty_option_name",
                subject,
                "blueprint option name is empty",
            );
            continue;
        }
        if !seen_options.insert(opt.name.as_str()) {
            push_error(
                issues,
                "schema.duplicate_option",
                subject,
                format!("duplicate option '{}'", opt.name),
            );
        }
        if let Some(ref def) = opt.default
            && !opt.choices.is_empty()
            && !opt.choices.iter().any(|c| c == def)
        {
            push_error(
                issues,
                "schema.invalid_option_default",
                subject,
                format!(
                    "default '{}' for option '{}' is not in choices [{}]",
                    def,
                    opt.name,
                    opt.choices.join(", ")
                ),
            );
        }
    }
}

fn validate_templates_and_paths(
    catalog: &Catalog,
    templates: &TemplateSource,
    issues: &mut Vec<ValidationIssue>,
) -> usize {
    let mut template_refs: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for bp in catalog.blueprints.all() {
        let subject = format!("blueprint:{}", bp.id);
        for file in &bp.files {
            check_target_path(&subject, "files.target", &file.target, issues);
            template_refs
                .entry(file.template.clone())
                .or_default()
                .push(subject.clone());
        }
    }

    for feat in catalog.features.all() {
        let subject = format!("feature:{}", feat.id);
        for file in &feat.files {
            check_target_path(&subject, "files.target", &file.target, issues);
            template_refs
                .entry(file.template.clone())
                .or_default()
                .push(subject.clone());
        }
        for patch in &feat.patches {
            check_target_path(&subject, "patches.file", &patch.file, issues);
            template_refs
                .entry(patch.template.clone())
                .or_default()
                .push(subject.clone());
        }
        for merge in &feat.json_merges {
            check_target_path(&subject, "jsonMerges.file", &merge.file, issues);
            template_refs
                .entry(merge.template.clone())
                .or_default()
                .push(subject.clone());
        }
    }

    for kit in catalog.kits.all() {
        let subject = format!("kit:{}", kit.id);
        for file in &kit.files {
            check_target_path(&subject, "files.target", &file.target, issues);
            template_refs
                .entry(file.template.clone())
                .or_default()
                .push(subject.clone());
        }
    }

    for (template_path, subjects) in &template_refs {
        let subject = subjects.join(", ");
        if let Err(err) = validate_relative_path(template_path) {
            push_error(
                issues,
                "path.unsafe",
                &subject,
                format!("unsafe template path '{template_path}': {err}"),
            );
            continue;
        }

        match templates.read(template_path) {
            Ok(content) => {
                if let Err(message) = check_template_syntax(template_path, &content) {
                    push_error(
                        issues,
                        "template.syntax",
                        &subject,
                        format!("invalid MiniJinja syntax in '{template_path}': {message}"),
                    );
                }
            }
            Err(err) => {
                push_error(
                    issues,
                    "template.missing",
                    &subject,
                    format!("template '{template_path}' could not be loaded: {err}"),
                );
            }
        }
    }

    template_refs.len()
}

fn check_target_path(subject: &str, field: &str, path: &str, issues: &mut Vec<ValidationIssue>) {
    if let Err(err) = validate_relative_path(path) {
        push_error(
            issues,
            "path.unsafe",
            subject,
            format!("unsafe {field} path '{path}': {err}"),
        );
    }
    if let Err(message) = check_template_syntax(field, path) {
        push_error(
            issues,
            "template.syntax",
            subject,
            format!("invalid MiniJinja syntax in {field} '{path}': {message}"),
        );
    }
}

fn check_template_syntax(name: &str, source: &str) -> Result<(), String> {
    let mut env = Environment::new();
    env.add_template(name, source).map_err(|e| e.to_string())
}

fn validate_feature_graph(catalog: &Catalog, issues: &mut Vec<ValidationIssue>) {
    for feat in catalog.features.all() {
        let subject = format!("feature:{}", feat.id);

        check_feature_refs(catalog, feat, "requires", &feat.requires, issues);
        check_feature_refs(catalog, feat, "conflicts", &feat.conflicts, issues);
        check_feature_refs(catalog, feat, "suggests", &feat.suggests, issues);
        check_feature_refs(catalog, feat, "alternatives", &feat.alternatives, issues);

        for conflict_id in &feat.conflicts {
            if let Some(other) = catalog.features.get(conflict_id)
                && other.id != feat.id
                && !other.conflicts.iter().any(|c| c == &feat.id)
            {
                push_warning(
                    issues,
                    "graph.asymmetric_conflict",
                    &subject,
                    format!(
                        "feature '{}' declares conflict with '{}', but '{}' does not declare reverse conflict",
                        feat.id, other.id, other.id
                    ),
                );
            }
        }

        match FeatureResolver::resolve(std::slice::from_ref(&feat.id), &catalog.features) {
            Ok(_) | Err(ResolutionError::UnknownFeature(_)) => {
                // UnknownFeature is already reported by check_feature_refs above.
            }
            Err(ResolutionError::CyclicDependency(cycle_id)) => {
                push_error(
                    issues,
                    "graph.cycle",
                    &subject,
                    format!("cyclic dependency detected involving '{cycle_id}'"),
                );
            }
            Err(ResolutionError::Conflict { first, second }) => {
                push_error(
                    issues,
                    "graph.self_conflict",
                    &subject,
                    format!(
                        "resolving '{}' introduces conflicting features '{first}' and '{second}'",
                        feat.id
                    ),
                );
            }
            Err(other) => {
                push_error(
                    issues,
                    "graph.resolution_error",
                    &subject,
                    other.to_string(),
                );
            }
        }
    }
}

fn check_feature_refs(
    catalog: &Catalog,
    feat: &FeatureDefinition,
    relation: &str,
    refs: &[String],
    issues: &mut Vec<ValidationIssue>,
) {
    let subject = format!("feature:{}", feat.id);
    for target in refs {
        if target == &feat.id {
            push_error(
                issues,
                "graph.self_reference",
                &subject,
                format!("feature '{}' references itself in '{relation}'", feat.id),
            );
        } else if catalog.features.get(target).is_none() {
            push_error(
                issues,
                "graph.unknown_reference",
                &subject,
                format!("'{relation}' references unknown feature '{target}'"),
            );
        }
    }
}

fn validate_scopes(catalog: &Catalog, issues: &mut Vec<ValidationIssue>) {
    let known_stacks: BTreeSet<&str> = catalog
        .blueprints
        .all()
        .into_iter()
        .map(|bp| bp.stack.as_str())
        .collect();

    for feat in catalog.features.all() {
        let subject = format!("feature:{}", feat.id);
        for bp_id in &feat.blueprints {
            if catalog.blueprints.get(bp_id).is_none() {
                push_error(
                    issues,
                    "scope.unknown_blueprint",
                    &subject,
                    format!("blueprints scope references unknown blueprint '{bp_id}'"),
                );
            }
        }
        for bp_id in &feat.exclude_blueprints {
            if catalog.blueprints.get(bp_id).is_none() {
                push_error(
                    issues,
                    "scope.unknown_blueprint",
                    &subject,
                    format!("excludeBlueprints scope references unknown blueprint '{bp_id}'"),
                );
            }
        }
        for stack in &feat.stacks {
            if !known_stacks.contains(stack.as_str()) {
                push_warning(
                    issues,
                    "scope.unknown_stack",
                    &subject,
                    format!("stacks scope '{stack}' does not match any blueprint stack in catalog"),
                );
            }
        }
    }
}

fn check_feature_file_collisions(
    bp: &BlueprintDefinition,
    feat: &FeatureDefinition,
    base_ctx: &minijinja::Value,
    base_files: &BTreeMap<String, String>,
    subject: &str,
    issues: &mut Vec<ValidationIssue>,
) {
    for file in &feat.files {
        if let Ok(target) = render_inline(&file.target, base_ctx, "feature.files.target")
            && base_files.contains_key(&target)
        {
            push_error(
                issues,
                "file.collision",
                subject,
                format!(
                    "feature '{}' file target '{}' collides with blueprint '{}' file",
                    feat.id, target, bp.id
                ),
            );
        }
    }
}

fn validate_patch_slots(
    catalog: &Catalog,
    templates: &TemplateSource,
    issues: &mut Vec<ValidationIssue>,
) {
    for bp in catalog.blueprints.all() {
        let sample_opts = sample_options_for_blueprint(bp);
        let base_ctx = build_template_context("SampleApp", &bp.id, &bp.stack, &sample_opts, &[]);

        let mut base_files = BTreeMap::new();
        for file in &bp.files {
            if let Ok(target) = render_inline(&file.target, &base_ctx, "blueprint.files.target")
                && let Ok(src) = templates.read(&file.template)
                && let Ok(rendered) = render_inline(&src, &base_ctx, &file.template)
            {
                base_files.insert(target, rendered);
            }
        }

        for feat in catalog.features_for_blueprint(bp) {
            let subject = format!("combo:{}+{}", bp.id, feat.id);
            check_feature_file_collisions(bp, feat, &base_ctx, &base_files, &subject, issues);

            if feat.patches.is_empty() {
                continue;
            }

            let mut available_files = base_files.clone();
            let mut feature_ctx = base_ctx.clone();

            // Include files (and dependency patches) contributed by required features and the feature itself.
            if let Ok(resolved_feats) =
                FeatureResolver::resolve(std::slice::from_ref(&feat.id), &catalog.features)
            {
                let feat_ids: Vec<&str> = resolved_feats.iter().map(|f| f.id.as_str()).collect();
                feature_ctx =
                    build_template_context("SampleApp", &bp.id, &bp.stack, &sample_opts, &feat_ids);
                for rf in resolved_feats {
                    for file in &rf.files {
                        if let Ok(target) =
                            render_inline(&file.target, &feature_ctx, "feature.files.target")
                            && let Ok(src) = templates.read(&file.template)
                            && let Ok(rendered) = render_inline(&src, &feature_ctx, &file.template)
                        {
                            available_files.insert(target, rendered);
                        }
                    }
                    if rf.id != feat.id {
                        for dep_patch in &rf.patches {
                            if let Ok(target_file) =
                                render_inline(&dep_patch.file, &feature_ctx, "feature.patches.file")
                                && let Some(current) = available_files.get(&target_file)
                                && let Ok(src) = templates.read(&dep_patch.template)
                                && let Ok(snippet) =
                                    render_inline(&src, &feature_ctx, &dep_patch.template)
                                && let Ok(updated) =
                                    PatchEngine::apply(current, &dep_patch.slot, &snippet)
                            {
                                available_files.insert(target_file, updated);
                            }
                        }
                    }
                }
            }

            for patch in &feat.patches {
                let Ok(target_file) =
                    render_inline(&patch.file, &feature_ctx, "feature.patches.file")
                else {
                    continue;
                };
                match available_files.get(&target_file) {
                    None => push_error(
                        issues,
                        "slot.missing_target_file",
                        &subject,
                        format!(
                            "patch target file '{target_file}' is not produced by blueprint '{}' or its required features",
                            bp.id
                        ),
                    ),
                    Some(content) => {
                        let marker = format!("<nascore:{}>", patch.slot);
                        if !content.contains(&marker) {
                            push_error(
                                issues,
                                "slot.missing_marker",
                                &subject,
                                format!(
                                    "marker '{marker}' not found in '{target_file}' for blueprint '{}'",
                                    bp.id
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
}

fn validate_package_versions(catalog: &Catalog, issues: &mut Vec<ValidationIssue>) {
    for bp in catalog.blueprints.all() {
        for feat in catalog.features_for_blueprint(bp) {
            if feat.packages.is_empty() {
                continue;
            }
            let subject = format!("combo:{}+{}", bp.id, feat.id);

            let Some(ref pkg_target) = bp.package_target else {
                push_error(
                    issues,
                    "package.missing_target",
                    &subject,
                    format!(
                        "feature '{}' declares packages, but blueprint '{}' has no packageTarget",
                        feat.id, bp.id
                    ),
                );
                continue;
            };

            if let Some(ref version_opt_name) = pkg_target.version_option {
                let Some(opt) = bp.options.iter().find(|o| &o.name == version_opt_name) else {
                    // Already reported by validate_schema.
                    continue;
                };

                if opt.choices.is_empty() {
                    for pkg in &feat.packages {
                        if pkg.resolve_version(opt.default.as_deref()).is_none() {
                            push_error(
                                issues,
                                "package.missing_version",
                                &subject,
                                format!(
                                    "package '{}' has no version for option '{}'",
                                    pkg.id, version_opt_name
                                ),
                            );
                        }
                    }
                } else {
                    for choice in &opt.choices {
                        for pkg in &feat.packages {
                            if pkg.resolve_version(Some(choice)).is_none() {
                                push_error(
                                    issues,
                                    "package.missing_version",
                                    &subject,
                                    format!(
                                        "package '{}' has no version for {}='{}'",
                                        pkg.id, version_opt_name, choice
                                    ),
                                );
                            }
                        }
                    }
                }
            } else {
                for pkg in &feat.packages {
                    if pkg.resolve_version(None).is_none() {
                        push_error(
                            issues,
                            "package.missing_version",
                            &subject,
                            format!("package '{}' has no default version", pkg.id),
                        );
                    }
                }
            }
        }
    }
}

fn validate_dry_run_plans(
    catalog: &Catalog,
    templates: &TemplateSource,
    issues: &mut Vec<ValidationIssue>,
) -> usize {
    let generator = ProjectGenerator::with_templates(catalog, templates.clone());
    let mut combinations = 0usize;

    for bp in catalog.blueprints.all() {
        let sample_opts = sample_options_for_blueprint(bp);

        // 1. Base blueprint without features
        combinations += 1;
        run_dry_plan(
            &generator,
            bp,
            &sample_opts,
            &[],
            format!("blueprint:{}", bp.id),
            issues,
        );

        // 2. Blueprint with its default_features (if non-empty)
        if !bp.default_features.is_empty() {
            combinations += 1;
            run_dry_plan(
                &generator,
                bp,
                &sample_opts,
                &bp.default_features,
                format!("blueprint:{}+defaults", bp.id),
                issues,
            );
        }

        // 3. Blueprint with each compatible feature individually
        for feat in catalog.features_for_blueprint(bp) {
            combinations += 1;
            run_dry_plan(
                &generator,
                bp,
                &sample_opts,
                std::slice::from_ref(&feat.id),
                format!("combo:{}+{}", bp.id, feat.id),
                issues,
            );
        }
    }

    for kit in catalog.kits.all() {
        combinations += 1;
        let mut kit_opts = BTreeMap::new();
        for opt in &kit.options {
            if let Some(def) = &opt.default {
                kit_opts.insert(opt.name.clone(), def.clone());
            } else if let Some(first) = opt.choices.first() {
                kit_opts.insert(opt.name.clone(), first.clone());
            } else if opt.required {
                kit_opts.insert(opt.name.clone(), "sample".to_string());
            }
        }
        let req = InitKitsRequest {
            project_dir: PathBuf::from("nonexistent-validation-dir"),
            project_name: Some("SampleApp".to_string()),
            stacks: vec!["dotnet".to_string()],
            kits: vec![kit.id.clone()],
            options: kit_opts,
            force: false,
        };
        if let Err(err) = generator.plan_init(&req) {
            push_error(
                issues,
                "dry_run.failed",
                format!("kit:{}", kit.id),
                format!("dry-run kit init failed: {err}"),
            );
        }
    }

    combinations
}

fn run_dry_plan(
    generator: &ProjectGenerator<'_>,
    bp: &BlueprintDefinition,
    options: &BTreeMap<String, String>,
    features: &[String],
    subject: String,
    issues: &mut Vec<ValidationIssue>,
) {
    let request = GenerationRequest {
        blueprint: bp.id.clone(),
        project_name: "SampleApp".to_string(),
        output_dir: PathBuf::from("sample-out"),
        options: options.clone(),
        features: features.to_vec(),
        clean_markers: false,
    };

    if let Err(err) = generator.plan_resolved(&request) {
        push_error(
            issues,
            "dry_run.failed",
            subject,
            format!("dry-run plan failed: {err}"),
        );
    }
}

fn sample_options_for_blueprint(bp: &BlueprintDefinition) -> BTreeMap<String, String> {
    let mut options = BTreeMap::new();
    for opt in &bp.options {
        if let Some(ref def) = opt.default {
            options.insert(opt.name.clone(), def.clone());
        } else if let Some(first) = opt.choices.first() {
            options.insert(opt.name.clone(), first.clone());
        } else if opt.required {
            options.insert(opt.name.clone(), "sample".to_string());
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use nascore_catalog::{
        BlueprintOption, FileTemplate, JsonMergeTemplate, PackageFormat, PackageRef, PackageTarget,
        PatchTemplate,
    };

    use super::*;

    fn valid_custom_catalog(temp: &tempfile::TempDir) -> (Catalog, TemplateSource) {
        let tmpl_dir = temp.path().join("templates");
        std::fs::create_dir_all(tmpl_dir.join("bp")).expect("create bp dir");
        std::fs::create_dir_all(tmpl_dir.join("feat")).expect("create feat dir");

        std::fs::write(
            tmpl_dir.join("bp/main.txt.sbn"),
            "app={{ project_name }}\n// <nascore:body>\n",
        )
        .expect("write main");
        std::fs::write(
            tmpl_dir.join("bp/pkg.json.sbn"),
            "{\n  \"name\": \"{{ project_name }}\",\n  \"dependencies\": {}\n}\n",
        )
        .expect("write pkg");
        std::fs::write(tmpl_dir.join("feat/body.sbn"), "init();\n").expect("write body");

        let mut bp = BlueprintDefinition::minimal("demo.app", "Demo App", "demo");
        bp.options.push(BlueprintOption {
            name: "runtime".to_string(),
            label: "Runtime".to_string(),
            default: Some("v1".to_string()),
            choices: vec!["v1".to_string(), "v2".to_string()],
            required: false,
        });
        bp.files.push(FileTemplate {
            template: "bp/main.txt.sbn".to_string(),
            target: "main.txt".to_string(),
        });
        bp.files.push(FileTemplate {
            template: "bp/pkg.json.sbn".to_string(),
            target: "package.json".to_string(),
        });
        bp.package_target = Some(PackageTarget {
            file: "package.json".to_string(),
            format: PackageFormat::PackageJson,
            version_option: Some("runtime".to_string()),
        });

        let mut feat = FeatureDefinition::minimal("demo.feat", "Demo Feature");
        feat.blueprints.push("demo.app".to_string());
        feat.patches.push(PatchTemplate {
            file: "main.txt".to_string(),
            slot: "body".to_string(),
            template: "feat/body.sbn".to_string(),
        });
        feat.packages.push(PackageRef {
            id: "demo-lib".to_string(),
            version: None,
            versions_by_target: BTreeMap::from([
                ("v1".to_string(), "1.0.0".to_string()),
                ("v2".to_string(), "2.0.0".to_string()),
            ]),
            dev: false,
        });

        let catalog = Catalog::new([bp], [feat]).expect("catalog");
        (catalog, TemplateSource::Directory(tmpl_dir))
    }

    #[test]
    fn embedded_catalog_is_valid_with_zero_errors_and_warnings() {
        let catalog = Catalog::load_default().expect("embedded catalog");
        let report = CatalogValidator::validate(&catalog, &TemplateSource::Embedded);

        assert!(
            report.is_valid(),
            "expected valid embedded catalog, got issues: {:#?}",
            report.issues
        );
        assert_eq!(report.error_count, 0);
        assert_eq!(report.warning_count, 0);
        assert_eq!(report.stats.stacks, 11);
        assert_eq!(report.stats.blueprints, 21);
        assert!(report.stats.features >= 7);
        assert!(report.stats.templates_checked >= 249);
        assert!(report.stats.dry_run_combinations >= 107);
    }

    #[test]
    fn valid_custom_catalog_passes_validation() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(
            report.is_valid(),
            "expected valid custom catalog, got issues: {:#?}",
            report.issues
        );
        assert_eq!(report.error_count, 0);
        assert_eq!(report.warning_count, 0);
    }

    #[test]
    fn detects_missing_template_file() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (mut catalog, templates) = valid_custom_catalog(&temp);
        let mut feat = catalog.features.get("demo.feat").expect("feat").clone();
        feat.files.push(FileTemplate {
            template: "feat/does-not-exist.sbn".to_string(),
            target: "extra.txt".to_string(),
        });
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        catalog = Catalog::new([bp], [feat]).expect("catalog");

        let report = CatalogValidator::validate(&catalog, &templates);
        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "template.missing"));
    }

    #[test]
    fn detects_invalid_minijinja_syntax() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        std::fs::write(
            temp.path().join("templates/feat/body.sbn"),
            "broken {{ project_name }",
        )
        .expect("write broken template");

        let report = CatalogValidator::validate(&catalog, &templates);
        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "template.syntax"));
    }

    #[test]
    fn detects_unsafe_target_path() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        let mut feat = catalog.features.get("demo.feat").expect("feat").clone();
        feat.files.push(FileTemplate {
            template: "feat/body.sbn".to_string(),
            target: "../escape.txt".to_string(),
        });
        let catalog = Catalog::new([bp], [feat]).expect("catalog");

        let report = CatalogValidator::validate(&catalog, &templates);
        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "path.unsafe"));
    }

    #[test]
    fn detects_missing_patch_slot_marker() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        let mut feat = catalog.features.get("demo.feat").expect("feat").clone();
        feat.patches[0].slot = "nonexistent_slot".to_string();
        let catalog = Catalog::new([bp], [feat]).expect("catalog");

        let report = CatalogValidator::validate(&catalog, &templates);
        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "slot.missing_marker"));
    }

    #[test]
    fn detects_missing_package_version_for_option_choice() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        let mut feat = catalog.features.get("demo.feat").expect("feat").clone();
        feat.packages[0].versions_by_target.remove("v2");
        let catalog = Catalog::new([bp], [feat]).expect("catalog");

        let report = CatalogValidator::validate(&catalog, &templates);
        assert!(!report.is_valid());
        assert!(
            report
                .errors()
                .any(|i| i.code == "package.missing_version" && i.message.contains("v2"))
        );
    }

    #[test]
    fn detects_cyclic_feature_dependency_and_unknown_refs() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();

        let mut a = FeatureDefinition::minimal("feat.a", "Feature A");
        a.blueprints.push("demo.app".to_string());
        a.requires.push("feat.b".to_string());
        a.suggests.push("feat.ghost".to_string());

        let mut b = FeatureDefinition::minimal("feat.b", "Feature B");
        b.blueprints.push("demo.app".to_string());
        b.requires.push("feat.a".to_string());

        let catalog = Catalog::new([bp], [a, b]).expect("catalog");
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "graph.cycle"));
        assert!(report.errors().any(|i| i.code == "graph.unknown_reference"));
    }

    #[test]
    fn detects_unknown_blueprint_scope_and_invalid_json_merge_in_dry_run() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();

        std::fs::write(
            temp.path().join("templates/feat/bad.json.sbn"),
            "{ not valid json",
        )
        .expect("write bad json");

        let mut feat = FeatureDefinition::minimal("demo.bad", "Bad Feature");
        feat.blueprints.push("demo.app".to_string());
        feat.blueprints.push("typo.blueprint".to_string());
        feat.json_merges.push(JsonMergeTemplate {
            file: "package.json".to_string(),
            template: "feat/bad.json.sbn".to_string(),
        });

        let catalog = Catalog::new([bp], [feat]).expect("catalog");
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "scope.unknown_blueprint"));
        assert!(report.errors().any(|i| i.code == "dry_run.failed"));
    }

    #[test]
    fn warns_on_asymmetric_conflict_and_unknown_stack() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();

        let mut a = FeatureDefinition::minimal("feat.a", "Feature A");
        a.stacks.push("demo".to_string());
        a.stacks.push("unknown_stack".to_string());
        a.conflicts.push("feat.b".to_string());

        let mut b = FeatureDefinition::minimal("feat.b", "Feature B");
        b.stacks.push("demo".to_string());

        let catalog = Catalog::new([bp], [a, b]).expect("catalog");
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(report.is_valid());
        assert_eq!(report.error_count, 0);
        assert!(
            report
                .warnings()
                .any(|i| i.code == "graph.asymmetric_conflict")
        );
        assert!(report.warnings().any(|i| i.code == "scope.unknown_stack"));
    }

    #[test]
    fn detects_curdir_in_target_path_and_missing_package_target_file() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let mut bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        bp.package_target = Some(PackageTarget {
            file: "nonexistent.json".to_string(),
            format: PackageFormat::PackageJson,
            version_option: Some("runtime".to_string()),
        });
        let mut feat = catalog.features.get("demo.feat").expect("feat").clone();
        feat.packages.clear();
        feat.files.push(FileTemplate {
            template: "feat/body.sbn".to_string(),
            target: "./relative.txt".to_string(),
        });

        let catalog = Catalog::new([bp], [feat]).expect("catalog");
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "path.unsafe"));
        assert!(
            report
                .errors()
                .any(|i| i.code == "schema.missing_package_target_file")
        );
    }

    #[test]
    fn validates_required_freeform_option_and_transitive_patch_target() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let mut bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        bp.options.push(BlueprintOption {
            name: "tenant".to_string(),
            label: "Tenant".to_string(),
            default: None,
            choices: Vec::new(),
            required: true,
        });

        let tmpl_dir = temp.path().join("templates");
        std::fs::write(
            tmpl_dir.join("feat/base.txt.sbn"),
            "tenant={{ tenant }}\n// <nascore:ext>\n",
        )
        .expect("write base");
        std::fs::write(tmpl_dir.join("feat/ext.sbn"), "extended();\n").expect("write ext");

        let mut base_feat = FeatureDefinition::minimal("demo.base", "Base");
        base_feat.blueprints.push("demo.app".to_string());
        base_feat.files.push(FileTemplate {
            template: "feat/base.txt.sbn".to_string(),
            target: "generated/base.txt".to_string(),
        });

        let mut child_feat = FeatureDefinition::minimal("demo.child", "Child");
        child_feat.blueprints.push("demo.app".to_string());
        child_feat.requires.push("demo.base".to_string());
        child_feat.patches.push(PatchTemplate {
            file:
                "{% if 'demo.base' in features %}generated/base.txt{% else %}missing.txt{% endif %}"
                    .to_string(),
            slot: "ext".to_string(),
            template: "feat/ext.sbn".to_string(),
        });

        let catalog = Catalog::new([bp], [base_feat, child_feat]).expect("catalog");
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(
            report.is_valid(),
            "expected valid catalog, got issues: {:#?}",
            report.issues
        );
    }

    #[test]
    fn warns_on_undeclared_blueprint_stack() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        let feat = catalog.features.get("demo.feat").expect("feat").clone();

        let declared_other_stack = nascore_catalog::StackDefinition::minimal("other", "Other");
        let catalog = Catalog::with_stacks([declared_other_stack], [bp], [feat]).expect("catalog");
        let report = CatalogValidator::validate(&catalog, &templates);

        assert!(report.is_valid());
        assert!(
            report
                .warnings()
                .any(|i| i.code == "schema.undeclared_stack" && i.subject == "blueprint:demo.app")
        );
    }

    #[test]
    fn detects_blueprint_feature_file_collision_and_unknown_exclude_blueprint() {
        let temp = tempfile::tempdir().expect("tempdir");
        let (catalog, templates) = valid_custom_catalog(&temp);
        let bp = catalog.blueprints.get("demo.app").expect("bp").clone();
        let mut feat = catalog.features.get("demo.feat").expect("feat").clone();
        feat.files.push(FileTemplate {
            template: "feat/extra.txt.sbn".to_string(),
            target: "main.txt".to_string(),
        });
        feat.exclude_blueprints.push("missing.bp".to_string());

        let broken = Catalog::new([bp], [feat]).expect("catalog");
        let report = CatalogValidator::validate(&broken, &templates);

        assert!(!report.is_valid());
        assert!(report.errors().any(|i| i.code == "file.collision"));
        assert!(
            report
                .errors()
                .any(|i| i.code == "scope.unknown_blueprint" && i.message.contains("missing.bp"))
        );
    }
}
