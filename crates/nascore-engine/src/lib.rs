use std::collections::{BTreeMap, HashSet};

use nascore_catalog::{BlueprintDefinition, Catalog, FeatureDefinition, FeatureRegistry};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ResolutionError {
    #[error("unknown blueprint: {0}")]
    UnknownBlueprint(String),

    #[error("missing required option '{option}' for blueprint '{blueprint}'")]
    MissingOption { blueprint: String, option: String },

    #[error("unknown option '{option}' for blueprint '{blueprint}'")]
    UnknownOption { blueprint: String, option: String },

    #[error(
        "invalid value '{value}' for option '{option}' on blueprint '{blueprint}' (allowed: {allowed})"
    )]
    InvalidOptionValue {
        blueprint: String,
        option: String,
        value: String,
        allowed: String,
    },

    #[error("cyclic feature dependency detected: {0}")]
    CyclicDependency(String),

    #[error("unknown feature: {0}")]
    UnknownFeature(String),

    #[error("feature '{feature}' is not compatible with blueprint '{blueprint}'")]
    IncompatibleFeature { feature: String, blueprint: String },

    #[error("features '{first}' and '{second}' cannot be used together")]
    Conflict { first: String, second: String },
}

#[derive(Debug, Clone)]
pub struct ResolvedPlan<'a> {
    pub blueprint: &'a BlueprintDefinition,
    pub options: BTreeMap<String, String>,
    pub features: Vec<&'a FeatureDefinition>,
}

pub struct BlueprintResolver;

impl BlueprintResolver {
    /// Resolves a blueprint, validates and fills default options, expands feature
    /// dependencies, checks conflicts, and verifies blueprint compatibility.
    pub fn resolve<'a>(
        blueprint_id: &str,
        provided_options: &BTreeMap<String, String>,
        selected_features: &[String],
        catalog: &'a Catalog,
    ) -> Result<ResolvedPlan<'a>, ResolutionError> {
        let blueprint = catalog
            .blueprints
            .get(blueprint_id)
            .ok_or_else(|| ResolutionError::UnknownBlueprint(blueprint_id.to_string()))?;

        let known_option_names: HashSet<&str> =
            blueprint.options.iter().map(|o| o.name.as_str()).collect();
        for key in provided_options.keys() {
            if !known_option_names.contains(key.as_str()) {
                return Err(ResolutionError::UnknownOption {
                    blueprint: blueprint.id.clone(),
                    option: key.clone(),
                });
            }
        }

        let mut options = BTreeMap::new();
        for opt in &blueprint.options {
            let provided = provided_options
                .get(&opt.name)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty());

            let value = match provided {
                Some(v) => v,
                None => match &opt.default {
                    Some(def) => def.clone(),
                    None if opt.required => {
                        return Err(ResolutionError::MissingOption {
                            blueprint: blueprint.id.clone(),
                            option: opt.name.clone(),
                        });
                    }
                    None => continue,
                },
            };

            if !opt.choices.is_empty() && !opt.choices.iter().any(|c| c == &value) {
                return Err(ResolutionError::InvalidOptionValue {
                    blueprint: blueprint.id.clone(),
                    option: opt.name.clone(),
                    value,
                    allowed: opt.choices.join(", "),
                });
            }

            options.insert(opt.name.clone(), value);
        }

        let features = FeatureResolver::resolve(selected_features, &catalog.features)?;
        for feature in &features {
            if !feature.supports_blueprint(blueprint) {
                return Err(ResolutionError::IncompatibleFeature {
                    feature: feature.id.clone(),
                    blueprint: blueprint.id.clone(),
                });
            }
        }

        Ok(ResolvedPlan {
            blueprint,
            options,
            features,
        })
    }
}

pub struct FeatureResolver;

impl FeatureResolver {
    /// Validates selected features, expands dependencies, detects cycles/conflicts,
    /// and returns features ordered with dependencies first.
    pub fn resolve<'a>(
        selected: &[String],
        registry: &'a FeatureRegistry,
    ) -> Result<Vec<&'a FeatureDefinition>, ResolutionError> {
        fn visit<'a>(
            id: &str,
            registry: &'a FeatureRegistry,
            ordered: &mut Vec<&'a FeatureDefinition>,
            ordered_ids: &mut HashSet<String>,
            visiting: &mut HashSet<String>,
        ) -> Result<(), ResolutionError> {
            if ordered_ids.contains(id) {
                return Ok(());
            }

            if !visiting.insert(id.to_string()) {
                return Err(ResolutionError::CyclicDependency(id.to_string()));
            }

            let feature = registry
                .get(id)
                .ok_or_else(|| ResolutionError::UnknownFeature(id.to_string()))?;

            for required in &feature.requires {
                visit(required, registry, ordered, ordered_ids, visiting)?;
            }

            visiting.remove(id);
            ordered_ids.insert(feature.id.clone());
            ordered.push(feature);
            Ok(())
        }

        let mut ordered: Vec<&'a FeatureDefinition> = Vec::new();
        let mut ordered_ids: HashSet<String> = HashSet::new();
        let mut visiting: HashSet<String> = HashSet::new();

        let mut seen_input = HashSet::new();
        for id in selected {
            if seen_input.insert(id.as_str()) {
                visit(id, registry, &mut ordered, &mut ordered_ids, &mut visiting)?;
            }
        }

        for feature in &ordered {
            for conflict in &feature.conflicts {
                if ordered_ids.contains(conflict.as_str()) {
                    return Err(ResolutionError::Conflict {
                        first: feature.id.clone(),
                        second: conflict.clone(),
                    });
                }
            }
        }

        Ok(ordered)
    }
}

#[cfg(test)]
mod tests {
    use nascore_catalog::BlueprintOption;

    use super::*;

    #[test]
    fn resolve_returns_selected_features() {
        let registry = FeatureRegistry::load_default().expect("default registry");
        let selected = vec!["auth.jwt".to_string(), "mod.healthchecks".to_string()];
        let resolved = FeatureResolver::resolve(&selected, &registry).expect("resolve");
        let ids: Vec<&str> = resolved.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["auth.jwt", "mod.healthchecks"]);
    }

    #[test]
    fn resolve_conflicting_features_fails() {
        let registry = FeatureRegistry::load_default().expect("default registry");
        let selected = vec!["auth.jwt".to_string(), "auth.cookie".to_string()];
        let err = FeatureResolver::resolve(&selected, &registry).unwrap_err();
        assert!(matches!(err, ResolutionError::Conflict { .. }));
    }

    #[test]
    fn resolve_unknown_feature_fails() {
        let registry = FeatureRegistry::load_default().expect("default registry");
        let selected = vec!["nope".to_string()];
        let err = FeatureResolver::resolve(&selected, &registry).unwrap_err();
        assert_eq!(err, ResolutionError::UnknownFeature("nope".to_string()));
    }

    #[test]
    fn resolve_adds_required_features_first() {
        let mut a = FeatureDefinition::minimal("a", "A");
        a.requires.push("b".to_string());
        let b = FeatureDefinition::minimal("b", "B");
        let registry = FeatureRegistry::new([a, b]).expect("registry");

        let resolved = FeatureResolver::resolve(&["a".to_string()], &registry).expect("resolve");
        let ids: Vec<&str> = resolved.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, vec!["b", "a"]);
    }

    #[test]
    fn resolve_detects_cyclic_dependency() {
        let mut a = FeatureDefinition::minimal("a", "A");
        a.requires.push("b".to_string());
        let mut b = FeatureDefinition::minimal("b", "B");
        b.requires.push("a".to_string());
        let registry = FeatureRegistry::new([a, b]).expect("registry");

        let err = FeatureResolver::resolve(&["a".to_string()], &registry).unwrap_err();
        assert!(matches!(err, ResolutionError::CyclicDependency(_)));
    }

    #[test]
    fn blueprint_resolve_fills_defaults_and_allows_universal_features() {
        let catalog = Catalog::load_default().expect("catalog");
        let plan = BlueprintResolver::resolve(
            "node.api",
            &BTreeMap::new(),
            &["mod.docker".to_string()],
            &catalog,
        )
        .expect("resolve");

        assert_eq!(plan.blueprint.id, "node.api");
        assert_eq!(
            plan.options.get("node_version").map(String::as_str),
            Some("22")
        );
        assert_eq!(plan.options.get("port").map(String::as_str), Some("3000"));
        assert_eq!(plan.features.len(), 1);
        assert_eq!(plan.features[0].id, "mod.docker");
    }

    #[test]
    fn blueprint_resolve_rejects_incompatible_feature() {
        let catalog = Catalog::load_default().expect("catalog");
        let err = BlueprintResolver::resolve(
            "node.api",
            &BTreeMap::new(),
            &["auth.jwt".to_string()],
            &catalog,
        )
        .unwrap_err();

        assert_eq!(
            err,
            ResolutionError::IncompatibleFeature {
                feature: "auth.jwt".to_string(),
                blueprint: "node.api".to_string(),
            }
        );
    }

    #[test]
    fn blueprint_resolve_rejects_incompatible_transitive_dependency() {
        let bp = BlueprintDefinition::minimal("node.api", "Node API", "node");
        let mut a = FeatureDefinition::minimal("universal.a", "A");
        a.requires.push("dotnet.only".to_string());
        let mut b = FeatureDefinition::minimal("dotnet.only", "Dotnet Only");
        b.stacks.push("dotnet".to_string());

        let catalog = Catalog::new([bp], [a, b]).expect("catalog");
        let err = BlueprintResolver::resolve(
            "node.api",
            &BTreeMap::new(),
            &["universal.a".to_string()],
            &catalog,
        )
        .unwrap_err();

        assert_eq!(
            err,
            ResolutionError::IncompatibleFeature {
                feature: "dotnet.only".to_string(),
                blueprint: "node.api".to_string(),
            }
        );
    }

    #[test]
    fn blueprint_resolve_validates_choices_and_required_options() {
        let mut bp = BlueprintDefinition::minimal("custom.app", "Custom", "custom");
        bp.options.push(BlueprintOption {
            name: "runtime".to_string(),
            label: "Runtime".to_string(),
            default: None,
            choices: vec!["a".to_string(), "b".to_string()],
            required: true,
        });
        let catalog = Catalog::new([bp], []).expect("catalog");

        let missing =
            BlueprintResolver::resolve("custom.app", &BTreeMap::new(), &[], &catalog).unwrap_err();
        assert_eq!(
            missing,
            ResolutionError::MissingOption {
                blueprint: "custom.app".to_string(),
                option: "runtime".to_string(),
            }
        );

        let mut bad_opts = BTreeMap::new();
        bad_opts.insert("runtime".to_string(), "c".to_string());
        let invalid =
            BlueprintResolver::resolve("custom.app", &bad_opts, &[], &catalog).unwrap_err();
        assert!(matches!(
            invalid,
            ResolutionError::InvalidOptionValue { option, value, .. }
            if option == "runtime" && value == "c"
        ));
    }

    #[test]
    fn blueprint_resolve_unknown_blueprint_fails() {
        let catalog = Catalog::load_default().expect("catalog");
        let err = BlueprintResolver::resolve("does.not.exist", &BTreeMap::new(), &[], &catalog)
            .unwrap_err();
        assert_eq!(
            err,
            ResolutionError::UnknownBlueprint("does.not.exist".to_string())
        );
    }

    #[test]
    fn blueprint_resolve_rejects_unknown_option() {
        let catalog = Catalog::load_default().expect("catalog");
        let mut opts = BTreeMap::new();
        opts.insert("tmf".to_string(), "net8.0".to_string());
        let err = BlueprintResolver::resolve("dotnet.webapi", &opts, &[], &catalog).unwrap_err();
        assert_eq!(
            err,
            ResolutionError::UnknownOption {
                blueprint: "dotnet.webapi".to_string(),
                option: "tmf".to_string(),
            }
        );
    }
}
