//! Lossless, byte-bound source layout v1.
//!
//! This is a structural boundary, not semantic qualification. Roles are
//! proposed annotations; none grants relevance, support or citation authority.
//! A consumer must retain all context and apply independent semantic gates.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::{Evidence, SourceTextSpan};

pub const SOURCE_SCOPE_LAYOUT_V1_CONTRACT_ID: &str = "reason-source-scope-layout-v1";
const MAX_SCOPE_PARTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceScopeRoleV1 {
    Assertion,
    GoverningContext,
    Contrast,
    Unclassified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceScopePartV1 {
    pub span: SourceTextSpan,
    pub role: SourceScopeRoleV1,
}

/// Serializable layout of the entire observation, not a selection of claims.
/// Always revalidate against the current evidence before reading spans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceScopeLayoutV1 {
    contract_id: String,
    evidence_id: String,
    source_id: String,
    observation_sha256: String,
    parts: Vec<SourceScopePartV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SourceScopeError {
    #[error("unsupported source scope layout contract")]
    UnsupportedContract,
    #[error("empty evidence identity or observation")]
    EmptyEvidence,
    #[error("source or evidence identity mismatch")]
    IdentityMismatch,
    #[error("original observation bytes changed")]
    ObservationChanged,
    #[error("source scope exceeds bounded part count")]
    TooManyParts,
    #[error("source scope does not partition the entire observation in order")]
    InvalidPartition,
    #[error("invalid source byte range or UTF-8 boundary")]
    InvalidSpan,
}

/// Borrowed, validated layout over immutable original bytes. It cannot
/// manufacture an evidence candidate, qualification, or attribution binding.
#[derive(Debug)]
pub struct ValidatedSourceScopeV1<'a> {
    evidence: &'a Evidence,
    parts: &'a [SourceScopePartV1],
}

// Same primitive for the pre-existing source-attribution excerpt contract.
// Whitespace is structurally valid in a partition; the attribution caller
// retains its own nonblank-excerpt rule.
pub(crate) fn checked_source_text_span<'a>(
    text: &'a str,
    span: &SourceTextSpan,
) -> Option<&'a str> {
    if span.start_byte >= span.end_byte {
        return None;
    }
    text.get(span.start_byte..span.end_byte)
}

fn observation_digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn validate_partition(
    evidence: &Evidence,
    parts: &[SourceScopePartV1],
) -> Result<(), SourceScopeError> {
    if evidence.id.trim().is_empty()
        || evidence.source.trim().is_empty()
        || evidence.observation.trim().is_empty()
    {
        return Err(SourceScopeError::EmptyEvidence);
    }
    if parts.len() > MAX_SCOPE_PARTS {
        return Err(SourceScopeError::TooManyParts);
    }
    let mut next = 0;
    for part in parts {
        if part.span.start_byte != next {
            return Err(SourceScopeError::InvalidPartition);
        }
        checked_source_text_span(&evidence.observation, &part.span)
            .ok_or(SourceScopeError::InvalidSpan)?;
        next = part.span.end_byte;
    }
    if next != evidence.observation.len() {
        return Err(SourceScopeError::InvalidPartition);
    }
    Ok(())
}

impl SourceScopeLayoutV1 {
    pub fn capture(
        evidence: &Evidence,
        parts: Vec<SourceScopePartV1>,
    ) -> Result<Self, SourceScopeError> {
        validate_partition(evidence, &parts)?;
        Ok(Self {
            contract_id: SOURCE_SCOPE_LAYOUT_V1_CONTRACT_ID.into(),
            evidence_id: evidence.id.clone(),
            source_id: evidence.source.clone(),
            observation_sha256: observation_digest(&evidence.observation),
            parts,
        })
    }

    /// Safe default: no semantic interpretation and no omitted bytes.
    pub fn unclassified(evidence: &Evidence) -> Result<Self, SourceScopeError> {
        Self::capture(
            evidence,
            vec![SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: 0,
                    end_byte: evidence.observation.len(),
                },
                role: SourceScopeRoleV1::Unclassified,
            }],
        )
    }

    pub fn validate<'a>(
        &'a self,
        evidence: &'a Evidence,
    ) -> Result<ValidatedSourceScopeV1<'a>, SourceScopeError> {
        if self.contract_id != SOURCE_SCOPE_LAYOUT_V1_CONTRACT_ID {
            return Err(SourceScopeError::UnsupportedContract);
        }
        if self.evidence_id != evidence.id || self.source_id != evidence.source {
            return Err(SourceScopeError::IdentityMismatch);
        }
        validate_partition(evidence, &self.parts)?;
        if self.observation_sha256 != observation_digest(&evidence.observation) {
            return Err(SourceScopeError::ObservationChanged);
        }
        Ok(ValidatedSourceScopeV1 {
            evidence,
            parts: &self.parts,
        })
    }
}

impl<'a> ValidatedSourceScopeV1<'a> {
    pub fn full_text(&self) -> &'a str {
        &self.evidence.observation
    }

    pub fn parts(&self) -> impl Iterator<Item = (&'a SourceScopePartV1, &'a str)> {
        self.parts.iter().map(move |part| {
            // Validation and immutable borrows establish both boundaries.
            (
                part,
                &self.evidence.observation[part.span.start_byte..part.span.end_byte],
            )
        })
    }
}
