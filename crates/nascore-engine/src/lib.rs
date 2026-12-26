use std::collections::HashSet;

use nascore_catalog::{FeatureDefinition, FeatureRegistry};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ResolutionError {
    #[error("cyclic feature dependency detected: {0}")]
    CyclicDependency(String),

    #[error("unknown feature: {0}")]
    UnknownFeature(String),

    #[error("features '{first}' and '{second}' cannot be used together")]
    Conflict { first: String, second: String },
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
}
