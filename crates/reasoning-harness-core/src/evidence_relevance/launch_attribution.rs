//! Target-owned launch attribution; maker names do not grant authority.
//! Preserves the v17 raw-name and predicate contracts.

use super::{
    EvidenceRelevanceTargetPolicy, launch_named_subject_v17, launch_subject_prefix_v17,
    launch_temporal_prefix_len_v17, made_available_tail_v17, normalized,
};

// A maker is a bounded proper-name phrase, not a new event subject. Retain
// the raw token boundary: punctuation, another clause or an artifact type
// must not become part of a maker through normalization.
fn launch_attribution_name_v17(words: &[&str]) -> bool {
    const ORGANIZATION_END: &[&str] = &[
        "labs",
        "works",
        "systems",
        "technologies",
        "software",
        "inc",
        "corp",
        "ltd",
        "llc",
        "limited",
        "corporation",
        "company",
    ];
    const LEGAL_SUFFIX: &[&str] = &["inc", "corp", "ltd", "llc", "limited", "corporation"];
    if !(1..=4).contains(&words.len()) {
        return false;
    }
    // A recognizable organization ending is a boundary, not permission to
    // absorb the next product/component noun. Optional legal suffixes are
    // allowed. Opaque brands without an ending still need bounded name shape.
    if words.iter().enumerate().any(|(i, word)| {
        ORGANIZATION_END.contains(&word.to_ascii_lowercase().as_str())
            && !words[i + 1..]
                .iter()
                .all(|tail| LEGAL_SUFFIX.contains(&tail.to_ascii_lowercase().as_str()))
    }) {
        return false;
    }
    let lower_organization = words.len() >= 2
        && words
            .last()
            .is_some_and(|word| ORGANIZATION_END.contains(word))
        && words
            .iter()
            .all(|word| word.chars().all(|c| c.is_ascii_lowercase()));
    words.iter().all(|word| {
        (lower_organization || word.chars().next().is_some_and(char::is_uppercase))
            && word.split(['.', '-']).all(|part| {
                !part.is_empty()
                    && part.chars().all(char::is_alphanumeric)
                    && ![
                        "documentation",
                        "docs",
                        "manual",
                        "guide",
                        "tutorial",
                        "preview",
                        "pricing",
                        "sdk",
                        "api",
                        "demo",
                        "beta",
                        "alpha",
                        "plugin",
                        "extension",
                        "integration",
                        "connector",
                        "client",
                        "library",
                        "package",
                        "sample",
                        "example",
                        "edition",
                        "prototype",
                        "simulator",
                        "benchmark",
                        "adapter",
                        "toolkit",
                        "dashboard",
                        "console",
                        "rival",
                        "equipment",
                        "announcement",
                        "report",
                        "website",
                        "portal",
                        "claim",
                        "rumor",
                        "not",
                        "never",
                        "the",
                        "a",
                        "an",
                        "if",
                        "unless",
                        "when",
                        "without",
                        "for",
                        "of",
                        "in",
                        "on",
                        "and",
                        "or",
                        "is",
                        "was",
                        "has",
                        "available",
                        "offer",
                        "offers",
                        "stay",
                        "stays",
                        "are",
                        "release",
                        "unknown",
                        "unidentified",
                        "unnamed",
                        "someone",
                    ]
                    .contains(&part.to_ascii_lowercase().as_str())
            })
    }) && (lower_organization || launch_named_subject_v17(&words.join(" ")))
}

// Match an entire target-owned attributed launch clause in original text.
// Do not strip attribution from the source, widen the historical matcher,
// or infer authority from a maker name mentioned in another statement.
pub(super) fn target_owned_attributed_launch_v17(
    policy: &EvidenceRelevanceTargetPolicy,
    raw: &str,
) -> bool {
    let words = raw.split_whitespace().collect::<Vec<_>>();
    let Some(entity) = &policy.entity else {
        return false;
    };
    for target in std::iter::once(&entity.canonical_name).chain(entity.aliases.iter()) {
        let name = target.split_whitespace().collect::<Vec<_>>();
        if name.is_empty() {
            continue;
        }
        for (start, matched) in words.windows(name.len()).enumerate() {
            if !matched
                .iter()
                .zip(&name)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
            {
                continue;
            }
            let prefix = &words[..start];
            if prefix.iter().any(|word| {
                !word
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '.' || c == '-')
            }) {
                continue;
            }
            let active_launch = ["launched", "introduced"].iter().any(|verb| {
                prefix
                    .strip_suffix(&[*verb])
                    .is_some_and(launch_attribution_name_v17)
            });
            let active = prefix.strip_suffix(&["has", "made"]).is_some_and(|actor| {
                matches!(
                    actor,
                    [
                        "The" | "the",
                        "vendor" | "provider" | "publisher" | "manufacturer"
                    ]
                ) || launch_attribution_name_v17(actor)
            });
            let prefix_normalized = normalized(&prefix.join(" "));
            if !active
                && !active_launch
                && !launch_subject_prefix_v17(
                    &prefix_normalized.split_whitespace().collect::<Vec<_>>(),
                )
            {
                continue;
            }
            let rest = &words[start + name.len()..];
            if !matches!(rest.first(), Some(&"by" | &"from")) {
                continue;
            }
            for count in 1..=4 {
                let Some(maker) = rest.get(1..count + 1) else {
                    break;
                };
                if !launch_attribution_name_v17(maker) {
                    continue;
                }
                let tail = &rest[count + 1..];
                let predicates: &[&[&str]] = if active_launch {
                    &[&[]]
                } else if active {
                    &[&["generally", "available"]]
                } else {
                    &[
                        &["is", "now", "generally", "available"],
                        &["is", "generally", "available"],
                        &["became", "generally", "available"],
                        &["was", "launched"],
                        &["has", "been", "launched"],
                        &["launched"],
                        &["went", "live"],
                    ]
                };
                if predicates.iter().any(|predicate| {
                    let plain = tail.strip_prefix(*predicate);
                    let punctuated = (!predicate.is_empty() && plain.is_none())
                        .then(|| {
                            let (last, head) = predicate.split_last()?;
                            let rest = tail.strip_prefix(head)?;
                            let (word, adjunct) = rest.split_first()?;
                            (word.strip_suffix(',') == Some(*last)).then_some(adjunct)
                        })
                        .flatten();
                    plain.or(punctuated).is_some_and(|adjunct| {
                        let folded = normalized(&adjunct.join(" "));
                        let words = folded.split_whitespace().collect::<Vec<_>>();
                        adjunct
                            .iter()
                            .all(|word| word.chars().all(char::is_alphanumeric))
                            && if punctuated.is_some() {
                                !words.is_empty()
                                    && launch_temporal_prefix_len_v17(&words) == words.len()
                            } else {
                                made_available_tail_v17(&words)
                            }
                    })
                }) {
                    return true;
                }
            }
        }
    }
    false
}
