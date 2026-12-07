//! Internal typed comparison. Advisory only: never admits or verifies evidence.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScopeCoverage;
    use std::collections::BTreeSet;

    fn values(items: &[&str]) -> ScopeCoverage {
        ScopeCoverage::Values {
            values: items.iter().map(|s| (*s).to_string()).collect::<BTreeSet<_>>(),
        }
    }

    #[test]
    fn present_availability_implication_is_directional() {
        use AvailabilityRelation::*;
        use TemporalRole::*;
        assert!(availability_entails(GenerallyAvailable, State, Supported, State));
        assert!(availability_entails(GenerallyAvailable, State, Available, State));
        assert!(!availability_entails(Supported, State, GenerallyAvailable, State));
        assert!(!availability_entails(Supported, State, Available, State));
        assert!(!availability_entails(GenerallyAvailable, Event, Supported, State));
        assert!(!availability_entails(GenerallyAvailable, State, GenerallyAvailable, Event));
        assert!(!availability_entails(GenerallyAvailable, Unknown, GenerallyAvailable, Unknown));
        assert!(availability_entails(Supported, State, Supported, State));
    }

    #[test]
    fn scope_coverage_is_not_symmetric_or_implicit() {
        let broad = ApplicabilityScope::from([("region".into(), ScopeCoverage::Any)]);
        let narrow = ApplicabilityScope::from([("region".into(), values(&["jp"]))]);
        let other = ApplicabilityScope::from([("region".into(), values(&["us"]))]);
        let empty = ApplicabilityScope::new();
        assert_eq!(compare_closed_scopes(&broad,&narrow), ScopeComparison::Covers);
        assert_eq!(compare_closed_scopes(&narrow,&broad), ScopeComparison::NotCovered);
        assert_eq!(compare_closed_scopes(&narrow,&other), ScopeComparison::NotCovered);
        assert_eq!(compare_closed_scopes(&narrow,&empty), ScopeComparison::Unknown);
        assert_eq!(compare_closed_scopes(&empty,&narrow), ScopeComparison::Unknown);
        assert_eq!(compare_closed_scopes(&empty,&empty), ScopeComparison::Covers);
    }

    #[test]
    fn empty_or_malformed_dimensions_do_not_grant_coverage() {
        let bad = ApplicabilityScope::from([("region".into(),values(&[]))]);
        let broad = ApplicabilityScope::from([("region".into(),ScopeCoverage::Any)]);
        assert_eq!(compare_closed_scopes(&broad,&bad),ScopeComparison::Unknown);
        assert_eq!(compare_closed_scopes(&bad,&bad),ScopeComparison::Unknown);
        let blank = ApplicabilityScope::from([("".into(),ScopeCoverage::Any)]);
        assert_eq!(compare_closed_scopes(&blank,&blank),ScopeComparison::Unknown);
    }
}
