//! Grouped scope comparison prototype. All proposed interpretations remain
//! unverified. This is a typed offline contract, not a model wire format,
//! citation constructor, evidence admission or finalization path.

use super::*;
use crate::SourceTextSpan;

/// A single existing advice representation, with explicitly identified
/// global scope. Local groups are derived from each assertion's complete
/// effective scope and governing links, not separately editable group IDs.
/// The global scope must be explicit (including empty when unconstrained).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedGroupedAdviceV1 {
    pub advice: ScopedAdviceV1,
    pub global_scope: Option<ApplicabilityScope>,
    pub global_parts: Vec<u16>,
}

/// Diagnostic indices refer to the binding-stage advice. Spans retain
/// original source order and exact bytes; they are NOT a citation or a
/// license to concatenate text. The original complete source must survive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedGroupedMatchV1 {
    pub requirement_index: usize,
    pub assertion_index: usize,
    pub source_spans: Vec<SourceTextSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopedGroupedComparisonV1 {
    Unresolved,
    AgreedUnverified { matches: Vec<ScopedGroupedMatchV1> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overlap {
    Disjoint,
    Possible,
    Unknown,
}

// Scope is a closed conjunction of finite named dimensions. Do not infer
// disjointness from missing dimensions, different names or free-text
// equivalence. Equal dimension sets are required in this conservative slice.
fn overlap(a: &ApplicabilityScope, b: &ApplicabilityScope) -> Overlap {
    if !valid_scope(a) || !valid_scope(b) || !a.keys().eq(b.keys()) {
        return Overlap::Unknown;
    }
    if a.iter().any(|(key, coverage)| {
        matches!((coverage,&b[key]),
            (ScopeCoverage::Values{values:a},ScopeCoverage::Values{values:b}) if a.is_disjoint(b))
    }) {
        Overlap::Disjoint
    } else {
        Overlap::Possible
    }
}

fn same_relation_family(a: &ScopedFacetV1, b: &ScopedFacetV1) -> bool {
    match (&a.relation, &b.relation) {
        (ScopedRelationV1::Availability { .. }, ScopedRelationV1::Availability { .. }) => true,
        (ScopedRelationV1::Atomic { key: a }, ScopedRelationV1::Atomic { key: b }) => a == b,
        _ => false,
    }
}

impl ScopedInputV1<'_> {
    pub fn grouped_input_sha256(&self) -> String {
        digest(format!("reason-scoped-grouped-advice-v1:{}", self.input_sha256()).as_bytes())
    }

    pub(super) fn validate_grouped(
        &self,
        stage: ScopedAdviceStageV1,
        grouped: &ScopedGroupedAdviceV1,
    ) -> Result<(), ScopedContractError> {
        self.validate_bound(stage, &grouped.advice, &self.grouped_input_sha256())?;
        let roles = &grouped.advice.part_roles;
        if grouped
            .global_scope
            .as_ref()
            .is_some_and(|s| !valid_scope(s))
            || !valid_indices(&grouped.global_parts, roles.len())
            || grouped
                .global_parts
                .iter()
                .any(|i| roles[usize::from(*i)] != SourceScopeRoleV1::GoverningContext)
        {
            return Err(ScopedContractError::InvalidAdvice);
        }
        Ok(())
    }

    /// Evaluate complete interpretations under finite conjunctive scopes.
    /// Only demonstrated disjointness can exclude an alternative. Unknown
    /// condition precedence or overlapping incompatible assertions is not
    /// resolvable here. No change to the flat prototype or legacy admission.
    pub fn compare_grouped(
        &self,
        binding: &ScopedGroupedAdviceV1,
        qualification: &ScopedGroupedAdviceV1,
    ) -> Result<ScopedGroupedComparisonV1, ScopedContractError> {
        use ScopedGroupedComparisonV1::{AgreedUnverified, Unresolved};
        self.validate_grouped(ScopedAdviceStageV1::Binding, binding)?;
        self.validate_grouped(ScopedAdviceStageV1::Qualification, qualification)?;
        if !self.agreement_and_owned_constraints(&binding.advice, &qualification.advice)?
            || binding.global_scope != qualification.global_scope
            || binding.global_parts != qualification.global_parts
        {
            return Ok(Unresolved);
        }
        let Some(global) = &binding.global_scope else {
            return Ok(Unresolved);
        };
        // Neutral headings/complex context are not asserted to be empty
        // restrictions. Keep them unresolved in this first bounded slice.
        if global.is_empty() != binding.global_parts.is_empty() {
            return Ok(Unresolved);
        }
        let a = &binding.advice;
        let entity = &self
            .policy
            .entity
            .as_ref()
            .ok_or(ScopedContractError::InvalidInput)?
            .canonical_id;
        let view = self.layout.validate(self.evidence)?;
        let parts = view.parts().collect::<Vec<_>>();
        let global_indices = binding
            .global_parts
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        let mut all_nonblank = BTreeSet::new();
        for (i, ((_, text), role)) in parts.iter().zip(&a.part_roles).enumerate() {
            if text.trim().is_empty() {
                if *role != SourceScopeRoleV1::Unclassified {
                    return Ok(Unresolved);
                }
            } else {
                // Contrast must be represented as a real scoped assertion,
                // never a label granting permission to drop content.
                if !matches!(
                    role,
                    SourceScopeRoleV1::GoverningContext | SourceScopeRoleV1::Assertion
                ) {
                    return Ok(Unresolved);
                }
                all_nonblank.insert(i as u16);
            }
        }
        let mut accounted = BTreeSet::new();
        let mut local_scopes: BTreeMap<u16, &ApplicabilityScope> = BTreeMap::new();
        for req in &a.requirements {
            if req.subject_id != *entity || !within_owned_scope(req, global) {
                return Ok(Unresolved);
            }
        }
        for assertion in &a.assertions {
            let f = &assertion.facet;
            let Some(scope) = &f.scope else {
                return Ok(Unresolved);
            };
            if f.subject_id != *entity
                || !within_owned_scope(f, global)
                || f.temporal_role == TemporalRole::Unknown
                || f.polarity == ScopedPolarityV1::Unknown
                || f.modality == ScopedModalityV1::Unknown
                || !global_indices
                    .iter()
                    .all(|i| assertion.governing_parts.contains(i))
            {
                return Ok(Unresolved);
            }
            for index in assertion
                .assertion_parts
                .iter()
                .chain(&assertion.governing_parts)
            {
                accounted.insert(*index);
                if !global_indices.contains(index) {
                    // A local part cannot change applicability across
                    // interpretations. Shared broader conditions must be
                    // represented globally or remain unresolved.
                    if local_scopes
                        .insert(*index, scope)
                        .is_some_and(|prior| prior != scope)
                    {
                        return Ok(Unresolved);
                    }
                }
            }
        }
        if accounted != all_nonblank {
            return Ok(Unresolved);
        }
        // Conflicting values or polarity in potentially overlapping
        // groups cannot be resolved by selecting the convenient group.
        for (i, left) in a.assertions.iter().enumerate() {
            for right in &a.assertions[..i] {
                let (l, r) = (&left.facet, &right.facet);
                let (Some(ls), Some(rs)) = (&l.scope, &r.scope) else {
                    return Ok(Unresolved);
                };
                match overlap(ls, rs) {
                    Overlap::Unknown => return Ok(Unresolved),
                    Overlap::Disjoint => continue,
                    Overlap::Possible => {}
                }
                if same_relation_family(l, r)
                    && l.temporal_role == r.temporal_role
                    && (l.polarity != r.polarity
                        || (matches!(l.relation, ScopedRelationV1::Atomic { .. })
                            && l.value != r.value))
                {
                    return Ok(Unresolved);
                }
            }
        }
        let mut matches = Vec::new();
        let mut used = BTreeSet::new();
        let mut relevant = BTreeSet::new();
        for (ri, req) in a.requirements.iter().enumerate() {
            let Some(rs) = &req.scope else {
                return Ok(Unresolved);
            };
            let mut found = false;
            for (ai, assertion) in a.assertions.iter().enumerate() {
                let f = &assertion.facet;
                let Some(fs) = &f.scope else {
                    return Ok(Unresolved);
                };
                match overlap(fs, rs) {
                    Overlap::Disjoint => continue,
                    Overlap::Unknown => return Ok(Unresolved),
                    Overlap::Possible => {
                        relevant.insert(ai);
                    }
                }
                if !supports(f, req) {
                    // Distinct requested facets can coexist, but an
                    // overlapping competing interpretation of this facet
                    // must not be ignored.
                    // A weaker affirmative availability statement in
                    // the exact same scope is not a contradiction. The
                    // reverse implication must already be defined by the
                    // shared comparator. It still has to support another
                    // requested facet, and cannot satisfy this one.
                    let weaker_availability = matches!(
                        (&f.relation, &req.relation),
                        (
                            ScopedRelationV1::Availability { .. },
                            ScopedRelationV1::Availability { .. }
                        )
                    ) && f.scope == req.scope
                        && supports(req, f);
                    if same_relation_family(f, req) && !weaker_availability {
                        return Ok(Unresolved);
                    }
                    continue;
                }
                found = true;
                used.insert(ai);
                let indices = assertion
                    .assertion_parts
                    .iter()
                    .chain(&assertion.governing_parts)
                    .copied()
                    .collect::<BTreeSet<_>>();
                matches.push(ScopedGroupedMatchV1 {
                    requirement_index: ri,
                    assertion_index: ai,
                    source_spans: indices
                        .into_iter()
                        .map(|i| parts[usize::from(i)].0.span.clone())
                        .collect(),
                });
            }
            if !found {
                return Ok(Unresolved);
            }
        }
        // Non-supporting facts may be excluded only when disjoint from
        // EVERY requested scope, never merely by labeling them contrast.
        if relevant != used {
            return Ok(Unresolved);
        }
        Ok(AgreedUnverified { matches })
    }
}
