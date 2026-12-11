//! Target-owned launch attribution; maker names do not grant authority.
//! Preserves the v17 raw-name and predicate contracts.

use super::{
    EvidenceRelevanceCandidate, EvidenceRelevanceSignalKind, EvidenceRelevanceTargetPolicy,
    launch_factual_segments_v17, launch_named_subject_v17, launch_subject_prefix_v17,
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

// Explicit platform-qualified questions require both the product and platform
// in the same bounded source-owned proposition. A product alias can identify
// the requested platform but never supplies the missing source proposition.
use crate::scoped_semantics::{
    AvailabilityRelation as PlatformPredicate, ScopeComparison, TemporalRole, availability_entails,
    compare_closed_scopes,
};
use crate::{ApplicabilityScope, ScopeCoverage};

fn requested_platform_predicate(
    policy: &EvidenceRelevanceTargetPolicy,
) -> Option<(String, String, PlatformPredicate)> {
    let entity = policy.entity.as_ref()?;
    let target = entity.canonical_name.to_ascii_lowercase();
    let question = policy
        .target_question
        .trim()
        .trim_end_matches(['?', '？', '。'])
        .to_ascii_lowercase();
    let question = question.split_whitespace().collect::<Vec<_>>().join(" ");
    let target = target.split_whitespace().collect::<Vec<_>>().join(" ");
    if target.is_empty() {
        return None;
    }
    let suffix = format!(" {target}");
    let mut matches = entity.aliases.iter().filter_map(|alias| {
        let alias = alias.to_ascii_lowercase();
        let alias = alias.split_whitespace().collect::<Vec<_>>().join(" ");
        let platform = alias.strip_suffix(&suffix)?;
        if platform.is_empty() {
            return None;
        }
        let ga = [
            format!("is {target} generally available on {platform}"),
            format!("is {target} now generally available on {platform}"),
            format!("is {target} generally available in {platform}"),
            format!("is {target} now generally available in {platform}"),
            format!("{platform}で{target}は一般提供されていますか"),
            format!("{platform}で{target}は一般提供されている"),
        ];
        let support = [
            format!("does {platform} support {target}"),
            format!("does {platform} now support {target}"),
            format!("{platform}は{target}に対応していますか"),
        ];
        let available = [
            format!("is {target} available on {platform}"),
            format!("is {target} available in {platform}"),
            format!("{platform}で{target}は利用可能ですか"),
        ];
        let predicate = if ga.contains(&question) {
            PlatformPredicate::GenerallyAvailable
        } else if available.contains(&question) {
            PlatformPredicate::Available
        } else if support.contains(&question) {
            PlatformPredicate::Supported
        } else {
            return None;
        };
        Some((target.clone(), platform.to_owned(), predicate))
    });
    let matched = matches.next()?;
    matches.all(|other| other == matched).then_some(matched)
}

// Recognize explicit scope-bearing question shapes separately from the
// affirmative proof grammar. An unhandled platform, extra condition, or
// date request must not fall through to the unscoped launch matcher.
// Restrict this guard to platform-attributed entities (an existing
// platform + canonical-name alias); it does not reinterpret generic dates.
fn explicit_platform_question(policy: &EvidenceRelevanceTargetPolicy) -> bool {
    let Some(entity) = &policy.entity else {
        return false;
    };
    let fold = |text: &str| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    };
    let target = fold(&entity.canonical_name);
    if target.is_empty()
        || !entity.aliases.iter().any(|alias| {
            fold(alias)
                .strip_suffix(&format!(" {target}"))
                .is_some_and(|prefix| !prefix.is_empty())
        })
    {
        return false;
    }
    let q = fold(&policy.target_question);
    let scoped_availability = q
        .strip_prefix(&format!("is {target} "))
        .is_some_and(|tail| {
            [
                "generally available",
                "now generally available",
                "available",
                "now available",
            ]
            .iter()
            .any(|predicate| {
                tail.strip_prefix(predicate)
                    .is_some_and(|scope| !scope.trim_matches([' ', '?', '？', '。']).is_empty())
            })
        });
    let scoped_date = q
        .strip_prefix(&format!("when was {target} launched "))
        .is_some_and(|tail| tail.starts_with("on ") || tail.starts_with("in "));
    let scoped_support = q.starts_with("does ")
        && (q.contains(&format!(" support {target}"))
            || q.contains(&format!(" now support {target}")));
    let scoped_japanese = q
        .split_once(&format!("で{target}は"))
        .is_some_and(|(platform, tail)| {
            !platform.is_empty() && (tail.contains("一般提供") || tail.contains("利用可能"))
        })
        || q.split_once(&format!("は{target}に対応"))
            .is_some_and(|(platform, _)| !platform.is_empty());
    scoped_availability || scoped_date || scoped_support || scoped_japanese
}

fn strip_exact_words<'a>(words: &'a [&'a str], phrase: &str) -> Option<&'a [&'a str]> {
    let expected = phrase.split_whitespace().collect::<Vec<_>>();
    let head = words.get(..expected.len())?;
    head.iter()
        .zip(&expected)
        .all(|(a, b)| a.eq_ignore_ascii_case(b))
        .then_some(&words[expected.len()..])
}

// A purpose adjunct is not an availability assertion. Consume its entire
// nominal structure, including any conjunction, before treating the preceding
// platform proposition as complete. A condition, another owner, a finite
// clause, or an unknown use-case expression remains unresolved. This is a
// deliberately bounded grammar, not open-ended marketing-text normalization.
fn platform_purpose_adjunct(raw: &str) -> bool {
    let tokens = raw.split_whitespace().collect::<Vec<_>>();
    let ["giving", recipient, article, tail @ ..] = tokens.as_slice() else {
        return false;
    };
    if !["you", "users", "developers", "teams", "customers"].contains(recipient)
        || !["a", "an"].contains(article)
    {
        return false;
    }
    let Some(option) = tail.iter().position(|word| *word == "option") else {
        return false;
    };
    if option > 3
        || !tail[..option]
            .iter()
            .all(|word| ["new", "additional", "powerful", "flexible", "another"].contains(word))
    {
        return false;
    }
    let Some(purpose) = tail[option + 1..].strip_prefix(&["for"]) else {
        return false;
    };
    // Each conjunct is a complete, recognized nominal activity. The set is
    // independent of product/provider identity. No arbitrary token wildcard
    // or trailing material can be absorbed into a use case.
    let mut count = 0;
    for phrase in purpose.split(|word| *word == "and") {
        count += 1;
        if count > 4
            || !matches!(
                phrase,
                ["coding" | "testing" | "development" | "research"]
                    | ["agentic", "coding"]
                    | ["data", "analysis"]
                    | ["software", "engineering"]
                    | ["software", "engineering", "work"]
                    | ["long-horizon", "software", "engineering", "work"]
            )
        {
            return false;
        }
    }
    true
}

// The scope comes from the matched source words, not the requested scope.
struct PlatformFact {
    predicate: PlatformPredicate,
    role: TemporalRole,
    platform: String,
}

fn exact_platform_scope(platform: &str) -> ApplicabilityScope {
    ApplicabilityScope::from([(
        "platform".into(),
        ScopeCoverage::Values {
            values: [platform.to_owned()].into_iter().collect(),
        },
    )])
}

fn complete_platform_fact(raw: &str, target: &str, platform: &str) -> Option<PlatformFact> {
    let (main, has_purpose) = match raw.split_once(',') {
        Some((main, adjunct)) if platform_purpose_adjunct(adjunct.trim()) => (main, true),
        Some(_) => return None,
        None => (raw, false),
    };
    let words = main.split_whitespace().collect::<Vec<_>>();
    if !has_purpose && let Some(rest) = strip_exact_words(&words, target) {
        let rest = if matches!(rest.first(), Some(&"by" | &"from")) {
            // Select a maker boundary only when the complete remainder is a
            // recognized platform predicate, not another subject or object.
            (1..=4).find_map(|count| {
                let maker = rest.get(1..count + 1)?;
                let tail = rest.get(count + 1..)?;
                (launch_attribution_name_v17(maker)
                    && ["is", "became"]
                        .iter()
                        .any(|verb| tail.first() == Some(verb)))
                .then_some(tail)
            })?
        } else {
            rest
        };
        for prefix in [
            "is now generally available on",
            "is generally available on",
            "became generally available on",
        ] {
            if let Some(source_platform) = strip_exact_words(rest, prefix)
                && strip_exact_words(source_platform, platform) == Some(&[])
            {
                return Some(PlatformFact {
                    predicate: PlatformPredicate::GenerallyAvailable,
                    role: if prefix.starts_with("became") {
                        TemporalRole::Event
                    } else {
                        TemporalRole::State
                    },
                    platform: source_platform.join(" ").to_ascii_lowercase(),
                });
            }
        }
    }
    if let Some(rest) = strip_exact_words(&words, platform) {
        for prefix in ["now supports", "supports"] {
            if let Some(tail) =
                strip_exact_words(rest, prefix).and_then(|tail| strip_exact_words(tail, target))
            {
                if tail.is_empty()
                    || (matches!(tail.first(), Some(&"from" | &"by"))
                        && launch_attribution_name_v17(&tail[1..]))
                {
                    return Some(PlatformFact {
                        predicate: PlatformPredicate::Supported,
                        role: TemporalRole::State,
                        platform: words[..words.len() - rest.len()]
                            .join(" ")
                            .to_ascii_lowercase(),
                    });
                }
            }
        }
    }
    None
}

// A publication date is documentary metadata, never an event date or a
// freshness proof. Accept only this complete calendar-date syntax.
fn publication_date_line(raw: &str) -> bool {
    let Some(date) = raw.strip_prefix("Posted on: ") else {
        return false;
    };
    let words = date.split_whitespace().collect::<Vec<_>>();
    let [month, day, year] = words.as_slice() else {
        return false;
    };
    let Some(day) = day.strip_suffix(',') else {
        return false;
    };
    if day.is_empty()
        || day.len() > 2
        || !day.bytes().all(|b| b.is_ascii_digit())
        || year.len() != 4
        || !year.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    let (Ok(day), Ok(year)) = (day.parse::<u32>(), year.parse::<u32>()) else {
        return false;
    };
    let max = match *month {
        "Jan" | "Mar" | "May" | "Jul" | "Aug" | "Oct" | "Dec" => 31,
        "Apr" | "Jun" | "Sep" | "Nov" => 30,
        "Feb" if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        "Feb" => 28,
        _ => return false,
    };
    year > 0 && (1..=max).contains(&day)
}

fn context_clause(raw: &str) -> &str {
    let raw = raw.trim();
    raw.strip_suffix('.').unwrap_or(raw)
}

// A factual label is context only: require the complete same proposition in
// a factual body segment, with its original wording and punctuation guards.
// Do not let a title supply a missing relation, platform or maker.
fn corroborated_platform_label(
    label: &str,
    policy: &EvidenceRelevanceTargetPolicy,
    target: &str,
    platform: &str,
    body: &str,
) -> bool {
    let label = context_clause(label);
    if label.lines().count() != 1 || complete_platform_fact(label, target, platform).is_none() {
        return false;
    }
    launch_factual_segments_v17(policy, body)
        .iter()
        .any(|segment| {
            !segment.denied
                && !segment.question
                && context_clause(&segment.raw).eq_ignore_ascii_case(label)
        })
}

// A single, complete dated announcement has a heading, publication metadata
// and an intact body. Interpret the roles without rewriting the candidate;
// the caller's governing-context guards still see every original byte.
fn dated_platform_document<'a>(
    raw: &'a str,
    policy: &EvidenceRelevanceTargetPolicy,
    target: &str,
    platform: &str,
) -> Option<&'a str> {
    let mut parts = raw.trim().splitn(3, "\n\n");
    let heading = parts.next()?.strip_prefix("# ")?;
    let date = parts.next()?;
    let body = parts.next()?;
    if heading.lines().count() != 1
        || date.lines().count() != 1
        || !publication_date_line(date)
        || body.trim().is_empty()
        || body.lines().any(|line| line.trim_start().starts_with('#'))
        || !corroborated_platform_label(heading, policy, target, platform, body)
    {
        return None;
    }
    Some(body)
}

// A recognized question is a restrictive typed boundary, not an additive
// shortcut around the generic launch matcher. Unrecognized clauses and
// contradictory/mixed source signals remain unresolved. The caller retains
// governing-context, identity, independent-binding and materialization gates.
pub(super) fn platform_launch_relation_v17(
    policy: &EvidenceRelevanceTargetPolicy,
    candidate: &EvidenceRelevanceCandidate,
) -> Option<bool> {
    let Some((target, platform, requested)) = requested_platform_predicate(policy) else {
        return explicit_platform_question(policy).then_some(false);
    };
    // Closed structural roles, not an allowlist of absence-of-risk words.
    // Unknown governing context and structured metadata still fail closed.
    let mut bodies = Vec::new();
    let mut has_documentary_context = false;
    for signal in candidate.signals.iter().filter(|signal| {
        matches!(
            signal.kind,
            EvidenceRelevanceSignalKind::Excerpt | EvidenceRelevanceSignalKind::Fact
        )
    }) {
        let raw = signal.text.as_str();
        let body = if raw.trim_start().starts_with('#') {
            has_documentary_context = true;
            let Some(body) = dated_platform_document(raw, policy, &target, &platform) else {
                return Some(false);
            };
            body
        } else {
            raw
        };
        bodies.push(body);
    }
    for signal in candidate.signals.iter().filter(|signal| {
        matches!(
            signal.kind,
            EvidenceRelevanceSignalKind::SourceTitle
                | EvidenceRelevanceSignalKind::Heading
                | EvidenceRelevanceSignalKind::StructuredMetadata
        )
    }) {
        if signal.kind == EvidenceRelevanceSignalKind::StructuredMetadata {
            return Some(false);
        }
        let label = signal.text.trim();
        let folded = label.to_ascii_lowercase();
        let neutral = ["release notes", "availability"].contains(&folded.as_str())
            || folded.strip_suffix(" launch reference") == Some(target.as_str());
        let corroborated = bodies
            .iter()
            .any(|body| corroborated_platform_label(label, policy, &target, &platform, body));
        if !neutral && !corroborated {
            return Some(false);
        }
    }
    // The new directional implication is restricted to a bare local fact.
    // Existing governing-context guards still apply. Do not infer complete
    // governing scope from a heading/title merely because it lacks known
    // blocking words. Full contextual interpretation is a successor task.
    let bare_fact = !has_documentary_context
        && candidate.signals.iter().all(|signal| {
            matches!(
                signal.kind,
                EvidenceRelevanceSignalKind::Excerpt | EvidenceRelevanceSignalKind::Fact
            )
        });
    let requested_scope = exact_platform_scope(&platform);
    let mut proven = false;
    for body in bodies {
        let segments = launch_factual_segments_v17(policy, body);
        if segments.is_empty() {
            return Some(false);
        }
        for segment in segments {
            if segment.denied || segment.question {
                return Some(false);
            }
            let Some(fact) = complete_platform_fact(&segment.raw, &target, &platform) else {
                return Some(false);
            };
            // Preserve the old GA/event handling for exact GA and availability
            // questions until the versioned time-role contract is introduced.
            // Only the new GA->support implication requires a present state.
            let legacy_exact = fact.predicate == requested
                || (fact.predicate == PlatformPredicate::GenerallyAvailable
                    && requested == PlatformPredicate::Available);
            let scoped_implication = bare_fact
                && compare_closed_scopes(&exact_platform_scope(&fact.platform), &requested_scope)
                    == ScopeComparison::Covers
                && availability_entails(fact.predicate, fact.role, requested, TemporalRole::State);
            if legacy_exact || scoped_implication {
                proven = true;
            }
        }
    }
    Some(proven)
}
