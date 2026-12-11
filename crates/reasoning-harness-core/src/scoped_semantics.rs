//! Internal typed comparison. Advisory only: never admits or verifies evidence.

use crate::{ApplicabilityScope, ScopeCoverage};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The deliberately small, independently testable availability relation set.
/// This is not an inference over arbitrary predicates or a source authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityRelation {
    GenerallyAvailable,
    Available,
    Supported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TemporalRole {
    State,
    Event,
    Nominal,
    Unknown,
}

/// Compare only temporal roles, not absolute time/freshness. The caller must
/// independently bind the same applicable time and complete governing scope.
pub(crate) fn availability_entails(
    observed: AvailabilityRelation,
    observed_role: TemporalRole,
    requested: AvailabilityRelation,
    requested_role: TemporalRole,
) -> bool {
    use AvailabilityRelation::*;
    if !matches!(observed_role, TemporalRole::State | TemporalRole::Event)
        || observed_role != requested_role
    {
        return false;
    }
    observed == requested
        || (observed_role == TemporalRole::State
            && observed == GenerallyAvailable
            && matches!(requested, Available | Supported))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScopeComparison {
    Covers,
    NotCovered,
    Unknown,
}

/// Compare already validated, complete, conjunctive scope descriptions.
/// An absent dimension is unknown, never implicitly unrestricted. Explicit
/// Any means a proven unrestricted dimension. Empty/empty compares equal only
/// under the caller's completeness precondition. This function never certifies
/// that a source or a question was completely interpreted.
pub(crate) fn compare_closed_scopes(
    observed: &ApplicabilityScope,
    requested: &ApplicabilityScope,
) -> ScopeComparison {
    let valid = |scope: &ApplicabilityScope| {
        scope.iter().all(|(key, coverage)| {
            !key.trim().is_empty()
                && match coverage {
                    ScopeCoverage::Any => true,
                    ScopeCoverage::Values { values } => {
                        !values.is_empty() && values.iter().all(|value| !value.trim().is_empty())
                    }
                }
        })
    };
    if !valid(observed) || !valid(requested) {
        return ScopeComparison::Unknown;
    }
    if !observed.keys().eq(requested.keys()) {
        return ScopeComparison::Unknown;
    }
    for (dimension, required) in requested {
        match (&observed[dimension], required) {
            (ScopeCoverage::Any, _) => {}
            (ScopeCoverage::Values { .. }, ScopeCoverage::Any) => {
                return ScopeComparison::NotCovered;
            }
            (ScopeCoverage::Values { values }, ScopeCoverage::Values { values: needed }) => {
                if !needed.is_subset(values) {
                    return ScopeComparison::NotCovered;
                }
            }
        }
    }
    ScopeComparison::Covers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScopeCoverage;
    use std::collections::BTreeSet;

    fn values(items: &[&str]) -> ScopeCoverage {
        ScopeCoverage::Values {
            values: items
                .iter()
                .map(|s| (*s).to_string())
                .collect::<BTreeSet<_>>(),
        }
    }

    #[test]
    fn present_availability_implication_is_directional() {
        use AvailabilityRelation::*;
        use TemporalRole::*;
        assert!(availability_entails(
            GenerallyAvailable,
            State,
            Supported,
            State
        ));
        assert!(availability_entails(
            GenerallyAvailable,
            State,
            Available,
            State
        ));
        assert!(!availability_entails(
            Supported,
            State,
            GenerallyAvailable,
            State
        ));
        assert!(!availability_entails(Supported, State, Available, State));
        assert!(!availability_entails(
            GenerallyAvailable,
            Event,
            Supported,
            State
        ));
        assert!(!availability_entails(
            GenerallyAvailable,
            State,
            GenerallyAvailable,
            Event
        ));
        assert!(!availability_entails(
            GenerallyAvailable,
            Unknown,
            GenerallyAvailable,
            Unknown
        ));
        assert!(availability_entails(Supported, State, Supported, State));
    }

    #[test]
    fn scope_coverage_is_not_symmetric_or_implicit() {
        let broad = ApplicabilityScope::from([("region".into(), ScopeCoverage::Any)]);
        let narrow = ApplicabilityScope::from([("region".into(), values(&["jp"]))]);
        let other = ApplicabilityScope::from([("region".into(), values(&["us"]))]);
        let empty = ApplicabilityScope::new();
        assert_eq!(
            compare_closed_scopes(&broad, &narrow),
            ScopeComparison::Covers
        );
        assert_eq!(
            compare_closed_scopes(&narrow, &broad),
            ScopeComparison::NotCovered
        );
        assert_eq!(
            compare_closed_scopes(&narrow, &other),
            ScopeComparison::NotCovered
        );
        assert_eq!(
            compare_closed_scopes(&narrow, &empty),
            ScopeComparison::Unknown
        );
        assert_eq!(
            compare_closed_scopes(&empty, &narrow),
            ScopeComparison::Unknown
        );
        assert_eq!(
            compare_closed_scopes(&empty, &empty),
            ScopeComparison::Covers
        );
    }

    #[test]
    fn empty_or_malformed_dimensions_do_not_grant_coverage() {
        let bad = ApplicabilityScope::from([("region".into(), values(&[]))]);
        let broad = ApplicabilityScope::from([("region".into(), ScopeCoverage::Any)]);
        assert_eq!(
            compare_closed_scopes(&broad, &bad),
            ScopeComparison::Unknown
        );
        assert_eq!(compare_closed_scopes(&bad, &bad), ScopeComparison::Unknown);
        let blank = ApplicabilityScope::from([("".into(), ScopeCoverage::Any)]);
        assert_eq!(
            compare_closed_scopes(&blank, &blank),
            ScopeComparison::Unknown
        );
    }
}
