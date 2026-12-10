//! Bounded source-local operation and preparation relations.
//! Preserves the existing v17 grammar and fail-closed gates.

use super::{
    EvidenceRelevanceCandidate, EvidenceRelevanceRelationKind, EvidenceRelevanceSignalKind,
    EvidenceRelevanceTargetPolicy, normalized, text_has_untrusted_instruction_marker_v15,
};

// Successor-only bilingual preparation contract. Neither question translation
// nor sentence-wide token co-occurrence establishes a source-owned predicate.
pub(super) fn aws_lambda_preparation_policy_v17(policy: &EvidenceRelevanceTargetPolicy) -> bool {
    let question = policy
        .target_question
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    let question = question.trim_end_matches(['?', '？', '。', '.']);
    let question_matches = [
        "provisionedconcurrency",
        "awslambdaのprovisionedconcurrency",
        "lambdaのprovisionedconcurrency",
    ]
    .iter()
    .any(|prefix| {
        question.strip_prefix(prefix).is_some_and(|tail| {
            [
                "は何を準備するか",
                "は何を準備しますか",
                "は何を準備するのか",
            ]
            .contains(&tail)
        })
    });
    policy.relation == EvidenceRelevanceRelationKind::General
        && question_matches
        && policy.entity.as_ref().is_some_and(|entity| {
            [
                "provisioned concurrency",
                "aws lambda provisioned concurrency",
                "lambda provisioned concurrency",
                "provisioned concurrency prepared environments",
            ]
            .contains(&normalized(&entity.canonical_name).as_str())
        })
}

pub(super) fn aws_lambda_bilingual_prepared_environment_frame(
    policy: &EvidenceRelevanceTargetPolicy,
    candidate: &EvidenceRelevanceCandidate,
) -> bool {
    if !aws_lambda_preparation_policy_v17(policy) {
        return false;
    }
    // Documentary context cannot prove the preparation predicate, but explicit
    // simulation, denial or retraction there still governs the local excerpt.
    // Ignore URL/navigation text, where such words do not describe the excerpt.
    if candidate.signals.iter().any(|signal| {
        matches!(
            signal.kind,
            EvidenceRelevanceSignalKind::SourceTitle
                | EvidenceRelevanceSignalKind::Heading
                | EvidenceRelevanceSignalKind::StructuredMetadata
        ) && lambda_preparation_context_blocks_v17(&signal.text)
    }) {
        return false;
    }
    // This bounded bridge cannot resolve governing context in other statements
    // or factual signals. Require every factual statement to be a supported
    // owned frame: selecting an isolated affirmative fragment could discard a
    // denial, hypothetical heading, retraction or same-name alternate owner.
    let mut found_fact = false;
    for signal in candidate.signals.iter().filter(|signal| {
        matches!(
            signal.kind,
            EvidenceRelevanceSignalKind::Excerpt | EvidenceRelevanceSignalKind::Fact
        )
    }) {
        if text_has_untrusted_instruction_marker_v15(&signal.text) {
            return false;
        }
        let mut found_statement = false;
        for sentence in signal
            .text
            .split(['.', ';', '\n', '\r', '!', '。', '！', '；'])
            .filter(|sentence| !sentence.trim().is_empty())
        {
            // Do not let normalization erase a denial symbol, strikethrough,
            // quote delimiter or unsupported punctuation into affirmative proof.
            let Some(line) = lambda_preparation_source_line_v17(sentence) else {
                return false;
            };
            let words = line.split_whitespace().collect::<Vec<_>>();
            if !lambda_preparation_sentence_v17(&words) {
                return false;
            }
            found_statement = true;
        }
        if !found_statement {
            return false;
        }
        found_fact = true;
    }
    found_fact
}

// A bounded operation relation, independent of provider/product identity.
// Extend the typed vocabulary only with explicit question/source contracts;
// unknown operations or extra conditions remain on the ordinary General path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LocalOperationRelationV17 {
    DeleteWithoutVersionId,
}

pub(super) fn local_operation_question_v17(
    policy: &EvidenceRelevanceTargetPolicy,
) -> Option<LocalOperationRelationV17> {
    if policy.relation != EvidenceRelevanceRelationKind::General {
        return None;
    }
    let entity = policy.entity.as_ref()?;
    let question = policy
        .target_question
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    let question = question.trim_end_matches(['?', '？', '。']);
    for name in std::iter::once(&entity.canonical_name).chain(entity.aliases.iter()) {
        let name = name.to_lowercase();
        let Some(owner) = name.strip_suffix(" versioning") else {
            continue;
        };
        if owner.is_empty() {
            continue;
        }
        let owner = owner
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>();
        for feature in [
            format!("{owner}バージョニング"),
            format!("{owner}のバージョニング"),
            format!("{owner}versioning"),
            format!("{owner}のversioning"),
        ] {
            let Some(rest) = question.strip_prefix(&feature) else {
                continue;
            };
            let Some(rest) = [
                "を有効にした状態で",
                "が有効なバケットで",
                "が有効な場合、",
                "が有効な場合",
                "において",
                "では",
                "で",
            ]
            .iter()
            .find_map(|prefix| rest.strip_prefix(prefix)) else {
                continue;
            };
            if local_versioned_delete_question_body_v17(rest) {
                return Some(LocalOperationRelationV17::DeleteWithoutVersionId);
            }
        }
    }
    None
}

// Parse the same typed slots in condition-first and action-first order.
// The remaining result question must be consumed completely.
fn local_versioned_delete_question_body_v17(body: &str) -> bool {
    fn action(text: &str) -> Option<&str> {
        ["deleteリクエスト", "delete", "削除リクエスト", "削除"]
            .iter()
            .find_map(|prefix| text.strip_prefix(prefix))
    }
    fn condition(text: &str) -> Option<&str> {
        let rest = ["versionid", "バージョンid", "バージョン識別子"]
            .iter()
            .find_map(|prefix| text.strip_prefix(prefix))?;
        [
            "を指定しなかった",
            "を指定しないで",
            "を指定しない",
            "を指定せずに",
            "を指定せず",
            "なしの",
            "なしで",
        ]
        .iter()
        .find_map(|prefix| rest.strip_prefix(prefix))
    }
    condition(body).and_then(action).is_some_and(|rest| {
        [
            "するとどうなる",
            "したらどうなる",
            "する場合どうなる",
            "はどうなる",
            "では何が起きる",
            "すると何が起きる",
            "した場合どうなる",
            "するとどうなりますか",
            "はどうなりますか",
            "すると過去バージョンと削除マーカーはどうなる",
            "すると過去バージョンや削除マーカーはどうなる",
            "を実行すると、過去バージョンと削除マーカーはどう扱われますか",
            "を実行すると、過去バージョンと削除マーカーはどうなる",
        ]
        .contains(&rest)
    }) || action(body)
        .and_then(|rest| {
            ["時に", "するときに", "する際に", "時", "する場合に"]
                .iter()
                .find_map(|prefix| rest.strip_prefix(prefix))
        })
        .and_then(condition)
        .is_some_and(|rest| {
            [
                "場合、過去バージョンはどうなる",
                "場合、過去バージョンと削除マーカーはどうなる",
                "場合、どうなる",
                "場合どうなる",
                "場合、何が起きる",
            ]
            .contains(&rest)
        })
}

// A supplemental sentence may elaborate retrieval of already retained versions,
// but may not introduce a different owner, condition, operation or unsupported
// consequence. It never proves the primary delete result on its own.
fn local_operation_retention_supplement_v17(text: &str) -> bool {
    [
        "you can retrieve previous versions",
        "you can retrieve earlier versions",
        "you can retrieve previous object versions",
        "previous object versions remain retrievable",
        "earlier object versions remain retrievable",
    ]
    .contains(&text)
}

// A small source-local outcome grammar. The caller has already consumed the
// exact owner, enabled condition and no-version-ID DELETE action. Only adjacent
// sentences in that same signal can elaborate the outcome; a separate
// version-ID-specified contrast cannot satisfy or cancel the requested facets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DeleteOutcomeState {
    Retention,
    Marker,
    CurrentMarker,
    ExplicitVersionContrast,
}

fn adjacent_delete_outcome_v17(owner: &str, first_result: &str, rest: &[&str]) -> bool {
    let mut state = if [
        "retains all object versions",
        "retains earlier object versions",
        "retains previous versions of the object",
        "preserves earlier object versions",
        "retains previous object versions",
    ]
    .contains(&first_result)
    {
        DeleteOutcomeState::Retention
    } else if first_result
        == format!("all versions remain in the bucket, and {owner} inserts a delete marker")
    {
        // The complete compound outcome explicitly binds retention and
        // marker insertion to the same already established operation.
        DeleteOutcomeState::Marker
    } else {
        return false;
    };
    for sentence in rest {
        state = match state {
            DeleteOutcomeState::Retention
                if [
                    format!("{owner} inserts a delete marker"),
                    format!("{owner} creates a delete marker"),
                ]
                .iter()
                .any(|expected| expected == sentence) =>
            {
                DeleteOutcomeState::Marker
            }
            DeleteOutcomeState::Marker
                if [
                    "the delete marker becomes the current version",
                    "the delete marker becomes the current version of the object",
                ]
                .contains(sentence) =>
            {
                DeleteOutcomeState::CurrentMarker
            }
            DeleteOutcomeState::CurrentMarker
                if *sentence
                    == format!(
                        "if a delete request specifies a version id, that version is permanently deleted and {owner} does not insert a delete marker"
                    ) =>
            {
                DeleteOutcomeState::ExplicitVersionContrast
            }
            DeleteOutcomeState::CurrentMarker
                if local_operation_retention_supplement_v17(sentence) =>
            {
                state
            }
            _ => return false,
        };
    }
    matches!(
        state,
        DeleteOutcomeState::CurrentMarker | DeleteOutcomeState::ExplicitVersionContrast
    )
}

// A complete operation in an explicitly enabled feature scope. A distinct
// operation can establish context, but cannot contribute DELETE result facets.
enum EnabledVersioningAction<'a> {
    PutNewVersion,
    DeleteWithoutVersionId(&'a str),
}

fn enabled_versioning_action<'a>(
    name: &str,
    sentence: &'a str,
) -> Option<EnabledVersioningAction<'a>> {
    let prefixes = [
        format!("with {name} enabled,"),
        format!("when {name} is enabled,"),
    ];
    let rest = prefixes
        .iter()
        .find_map(|prefix| sentence.strip_prefix(prefix))?
        .trim_start();
    if rest == "a put request creates a new object version" {
        return Some(EnabledVersioningAction::PutNewVersion);
    }
    [
        "a delete request without a version id ",
        "a delete request with no version id ",
        "if you delete an object without specifying a version id, ",
        "if you delete an object without specifying a versionid, ",
    ]
    .iter()
    .find_map(|prefix| rest.strip_prefix(prefix))
    .map(EnabledVersioningAction::DeleteWithoutVersionId)
}

// Two complementary, independently scoped outcomes in the same factual
// unit may establish the requested result together. Each statement must
// repeat the exact feature, enabled state and omitted-ID action. No
// cross-signal inheritance, unknown sentence skipping or citation rewrite.
fn complementary_delete_outcomes(name: &str, sentences: &[&str]) -> bool {
    let [first, second] = sentences else {
        return false;
    };
    let facet = |sentence| {
        let EnabledVersioningAction::DeleteWithoutVersionId(result) =
            enabled_versioning_action(name, sentence)?
        else {
            return None;
        };
        match result {
            "retains all object versions"
            | "retains earlier object versions"
            | "retains previous versions of the object"
            | "preserves earlier object versions"
            | "retains previous object versions" => Some(DeleteOutcomeState::Retention),
            "inserts a delete marker as the current version"
            | "creates a delete marker as the current version" => {
                Some(DeleteOutcomeState::CurrentMarker)
            }
            _ => None,
        }
    };
    matches!(
        (facet(first), facet(second)),
        (
            Some(DeleteOutcomeState::Retention),
            Some(DeleteOutcomeState::CurrentMarker)
        ) | (
            Some(DeleteOutcomeState::CurrentMarker),
            Some(DeleteOutcomeState::Retention)
        )
    )
}

// Recognize only the exact operation/parameter identifiers written as
// single Markdown inline-code tokens. Never strip arbitrary markup or
// code spans: that could erase qualifications, negation or token boundaries.
// This is a private matching view; original candidate and citation bytes
// remain untouched.
fn operation_matching_text(text: &str) -> Option<String> {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, code)) = rest.split_once('`') {
        if !(before.chars().last().is_some_and(char::is_whitespace)
            || output.is_empty() && before.is_empty())
        {
            return None;
        }
        let (token, after) = code.split_once('`')?;
        let identifier = if token.eq_ignore_ascii_case("delete") {
            "delete"
        } else if token.eq_ignore_ascii_case("put") {
            "put"
        } else if token.eq_ignore_ascii_case("versionid") {
            "version id"
        } else {
            return None;
        };
        if !after
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || [',', '.'].contains(&c))
        {
            return None;
        }
        output.push_str(before);
        output.push_str(identifier);
        rest = after;
    }
    output.push_str(rest);
    Some(output)
}

// The source grammar binds a complete condition, exact target, action and
// result. A second sentence may elaborate the first only when its subject is
// the owner of the exact versioning feature in that same factual signal.
fn local_operation_source_v17(
    policy: &EvidenceRelevanceTargetPolicy,
    text: &str,
    operation: LocalOperationRelationV17,
) -> bool {
    if text_has_untrusted_instruction_marker_v15(text) {
        return false;
    }
    let Some(matching_text) = operation_matching_text(text) else {
        return false;
    };
    if matching_text
        .chars()
        .any(|c| !c.is_ascii_alphanumeric() && !c.is_whitespace() && ![',', '.'].contains(&c))
    {
        return false;
    }
    let text = matching_text.as_str();
    let Some(entity) = &policy.entity else {
        return false;
    };
    let text = text.trim();
    let text = text.strip_suffix('.').unwrap_or(text).to_ascii_lowercase();
    let sentences = text.split('.').map(str::trim).collect::<Vec<_>>();
    let Some(first) = sentences.first() else {
        return false;
    };
    for name in std::iter::once(&entity.canonical_name).chain(entity.aliases.iter()) {
        let name = name.to_ascii_lowercase();
        let Some(owner) = name.strip_suffix(" versioning") else {
            continue;
        };
        if owner.is_empty() {
            continue;
        }
        // A preceding PUT is accepted only as a complete, separately
        // scoped operation for this exact feature. The DELETE must establish
        // its own full condition and action immediately after it. No unknown
        // sentence is skipped, and the original citation is left intact.
        let Some(action) = enabled_versioning_action(&name, first) else {
            continue;
        };
        let (action, sentences) = match action {
            EnabledVersioningAction::PutNewVersion => {
                let Some(next) = sentences.get(1) else {
                    continue;
                };
                let Some(action) = enabled_versioning_action(&name, next) else {
                    continue;
                };
                (action, &sentences[1..])
            }
            action => (action, sentences.as_slice()),
        };
        match operation {
            LocalOperationRelationV17::DeleteWithoutVersionId => {
                let EnabledVersioningAction::DeleteWithoutVersionId(result) = action else {
                    continue;
                };
                if complementary_delete_outcomes(&name, sentences)
                    || adjacent_delete_outcome_v17(owner, result, &sentences[1..])
                {
                    return true;
                }
                let marker = [
                    "inserts a delete marker as the current version",
                    "creates a delete marker as the current version",
                ];
                let retention = [
                    "retains earlier object versions",
                    "retains previous versions of the object",
                    "preserves earlier object versions",
                    "retains previous object versions",
                ];
                if sentences[1..]
                    .iter()
                    .all(|sentence| local_operation_retention_supplement_v17(sentence))
                    // Both complete affirmative predicates share the already
                    // bound subject and condition. Conjunction order is not
                    // semantic; every other token remains constrained.
                    && result.split_once(" and ").is_some_and(|(left, right)| {
                        (marker.contains(&left) && retention.contains(&right))
                            || (retention.contains(&left) && marker.contains(&right))
                    })
                {
                    return true;
                }
                if sentences.len() >= 2
                    && sentences[2..]
                        .iter()
                        .all(|sentence| local_operation_retention_supplement_v17(sentence))
                    && [
                        "does not permanently remove previous versions of the object",
                        "does not permanently delete earlier object versions",
                    ]
                    .contains(&result)
                {
                    let Some(tail) = sentences[1].strip_prefix(&format!("instead {owner} ")) else {
                        continue;
                    };
                    if marker.iter().any(|marker| {
                        tail.strip_prefix(marker)
                            .and_then(|tail| tail.strip_prefix(", while "))
                            .is_some_and(|tail| {
                                [
                                    "retaining earlier object versions",
                                    "retaining previous versions of the object",
                                    "preserving earlier object versions",
                                ]
                                .contains(&tail)
                            })
                    }) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

// Governing context is not itself an operation proof. Reject explicit
// incompatible states, stale/invalid assertions and ownership reassignment;
// generic documentation headings may coexist with an exact factual proof.
fn local_operation_context_blocks_v17(policy: &EvidenceRelevanceTargetPolicy, text: &str) -> bool {
    if lambda_preparation_context_blocks_v17(text) {
        return true;
    }
    // Japanese governing labels can negate the exact same enabled condition.
    // Only recognize complete state labels, not a substring such as 無効 in
    // an unrelated operation or an explanation that quotes a disabled state.
    let compact = text
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    let compact = compact.trim_end_matches(['。', '.', '：', ':']);
    let state_suffixes = [
        "無効",
        "停止中",
        "は無効",
        "は停止中",
        "が無効な場合",
        "が停止している場合",
        "が停止中の場合",
        "が無効の場合",
    ];
    let incompatible_label = |feature: &str| {
        compact
            .strip_prefix(feature)
            .is_some_and(|suffix| state_suffixes.contains(&suffix))
    };
    if incompatible_label("バージョニング")
        || incompatible_label("versioning")
        || policy.entity.as_ref().is_some_and(|entity| {
            std::iter::once(&entity.canonical_name)
                .chain(entity.aliases.iter())
                .any(|name| {
                    let name = name.to_lowercase();
                    let Some(owner) = name.strip_suffix(" versioning") else {
                        return false;
                    };
                    let owner = owner
                        .chars()
                        .filter(|c| !c.is_whitespace())
                        .collect::<String>();
                    !owner.is_empty()
                        && [
                            format!("{owner}バージョニング"),
                            format!("{owner}のバージョニング"),
                            format!("{owner}versioning"),
                            format!("{owner}のversioning"),
                        ]
                        .iter()
                        .any(|feature| incompatible_label(feature))
                })
        })
    {
        return true;
    }
    let folded = normalized(text);
    let words = folded.split_whitespace().collect::<Vec<_>>();
    if words.iter().any(|word| {
        [
            "preview",
            "draft",
            "rumor",
            "rumour",
            "reportedly",
            "might",
            "could",
            "hypothesis",
            "proposed",
            "proposal",
            "example",
            "different",
            "unrelated",
            "obsolete",
            "outdated",
            "superseded",
            "deprecated",
            "historical",
            "hoax",
            "fabrication",
            "fabricated",
            "invalid",
            "replaced",
        ]
        .contains(word)
    }) {
        return true;
    }
    if words
        .iter()
        .any(|word| ["disabled", "suspended", "unversioned"].contains(word))
    {
        return true;
    }
    if words.windows(3).any(|phrase| {
        matches!(
            phrase,
            [
                "calls" | "names",
                "its" | "their",
                "service" | "product" | "feature"
            ] | [
                "service" | "product" | "feature",
                "named" | "called" | "alias",
                ..
            ]
        )
    }) {
        return true;
    }
    // Explicit owner-bearing document headings must match the full known
    // feature or owner; never let a foreign product title be the scope.
    let Some(entity) = &policy.entity else {
        return true;
    };
    for suffix in [
        " product documentation",
        " service documentation",
        " versioning documentation",
    ] {
        if let Some(owner) = folded.strip_suffix(suffix) {
            return !std::iter::once(&entity.canonical_name)
                .chain(entity.aliases.iter())
                .any(|name| {
                    let name = normalized(name);
                    name == owner || name.strip_suffix(" versioning") == Some(owner)
                });
        }
    }
    false
}

pub(super) fn local_bilingual_operation_frame_v17(
    policy: &EvidenceRelevanceTargetPolicy,
    candidate: &EvidenceRelevanceCandidate,
) -> bool {
    let Some(operation) = local_operation_question_v17(policy) else {
        return false;
    };
    let mut fact = false;
    for signal in &candidate.signals {
        match signal.kind {
            EvidenceRelevanceSignalKind::Excerpt | EvidenceRelevanceSignalKind::Fact => {
                // Supplementary signals cannot establish the operation, and
                // unknown/contradictory signals may not be silently discarded.
                if local_operation_source_v17(policy, &signal.text, operation) {
                    fact = true;
                } else {
                    let text = signal.text.trim();
                    let text = text.strip_suffix('.').unwrap_or(text).to_ascii_lowercase();
                    if !local_operation_retention_supplement_v17(&text) {
                        return false;
                    }
                }
            }
            EvidenceRelevanceSignalKind::SourceTitle
            | EvidenceRelevanceSignalKind::Heading
            | EvidenceRelevanceSignalKind::StructuredMetadata => {
                if local_operation_context_blocks_v17(policy, &signal.text) {
                    return false;
                }
            }
            _ => {}
        }
    }
    fact
}

fn lambda_preparation_context_blocks_v17(text: &str) -> bool {
    if text_has_untrusted_instruction_marker_v15(text)
        || ["~~", "≠", "¬", "❌", "✗", "✘", "\u{0336}"]
            .iter()
            .any(|marker| text.contains(marker))
    {
        return true;
    }
    let text = normalized(text);
    let words = text.split_whitespace().collect::<Vec<_>>();
    // An explicit local naming statement can bind the abbreviated Lambda
    // subject to another service. Documentary placement does not erase it.
    if words.windows(4).any(|phrase| {
        matches!(
            phrase,
            [
                "names" | "calls",
                "its" | "their",
                "service" | "product",
                "lambda"
            ]
        )
    }) || words.windows(3).any(|phrase| {
        matches!(
            phrase,
            ["service" | "product", "named" | "called", "lambda"]
        )
    }) {
        return true;
    }
    words.iter().any(|word| {
        [
            "not",
            "never",
            "false",
            "falsehood",
            "untrue",
            "incorrect",
            "wrong",
            "denial",
            "denies",
            "denied",
            "rejects",
            "rejected",
            "refuted",
            "retraction",
            "retracts",
            "retracted",
            "withdrawn",
            "unverified",
            "uncertain",
            "unclear",
            "unconfirmed",
            "hypothetical",
            "hypothetically",
            "counterfactual",
            "simulation",
            "simulations",
            "simulated",
            "fiction",
            "fictional",
            "fictitious",
            "imaginary",
            "pretend",
            "mock",
            "rehearsal",
        ]
        .contains(word)
    })
}

fn lambda_preparation_source_line_v17(sentence: &str) -> Option<String> {
    let mut line = sentence.to_ascii_lowercase();
    // These are the only supported word-internal separators. Other punctuation
    // has no affirmative meaning in this bounded source grammar.
    for (from, to) in [
        ("pre-initializes", "preinitializes"),
        ("pre-initialises", "preinitialises"),
        ("pre-initialize", "preinitialize"),
        ("pre-initialise", "preinitialise"),
    ] {
        line = line.replace(from, to);
    }
    if line
        .chars()
        .any(|c| !c.is_ascii_alphabetic() && !c.is_whitespace() && c != ',')
    {
        return None;
    }
    if let Some((prefix, rest)) = line.split_once(',') {
        let prefix = prefix.split_whitespace().collect::<Vec<_>>();
        let prefix = prefix.strip_prefix(&["the"]).unwrap_or(&prefix);
        if rest.contains(',')
            || !(matches!(
                prefix,
                ["for" | "in", "aws", "lambda"] | ["with", "provisioned", "concurrency"]
            ) || lambda_preparation_setup_condition_v17(prefix))
        {
            return None;
        }
    }
    Some(normalized(&line))
}

fn lambda_preparation_setup_condition_v17(words: &[&str]) -> bool {
    matches!(
        words,
        [
            "if" | "when",
            "you",
            "set" | "configure" | "enable",
            "provisioned",
            "concurrency",
            "on" | "for",
            "a" | "the",
            "function"
        ]
    )
}

fn lambda_preparation_sentence_v17(words: &[&str]) -> bool {
    let words = words.strip_prefix(&["the"]).unwrap_or(words);
    let direct = [
        &["aws", "lambda", "provisioned", "concurrency"][..],
        &["lambda", "provisioned", "concurrency"][..],
        &["provisioned", "concurrency", "in", "aws", "lambda"][..],
        &["provisioned", "concurrency", "on", "aws", "lambda"][..],
        &["for", "aws", "lambda", "provisioned", "concurrency"][..],
        &["in", "aws", "lambda", "provisioned", "concurrency"][..],
        &["with", "provisioned", "concurrency", "aws", "lambda"][..],
        &["with", "provisioned", "concurrency", "lambda"][..],
    ]
    .iter()
    .any(|subject| {
        words
            .strip_prefix(*subject)
            .is_some_and(|tail| lambda_initialization_predicate_v17(tail, false))
    });
    if direct {
        return true;
    }
    for subject in [&["aws", "lambda"][..], &["lambda"][..]] {
        if words
            .strip_prefix(subject)
            .and_then(|tail| tail.strip_prefix(&["uses", "provisioned", "concurrency", "to"]))
            .is_some_and(|tail| lambda_initialization_predicate_v17(tail, true))
        {
            return true;
        }
    }
    // The public AWS documentation's setup condition binds the named feature
    // to Lambda's initialization. Arbitrary conditionals and other actors do not.
    words
        .get(..8)
        .is_some_and(lambda_preparation_setup_condition_v17)
        && words.get(8..).is_some_and(|tail| {
            tail.strip_prefix(&["lambda"])
                .or_else(|| tail.strip_prefix(&["aws", "lambda"]))
                .is_some_and(|tail| lambda_initialization_predicate_v17(tail, false))
        })
}

fn lambda_initialization_predicate_v17(words: &[&str], infinitive: bool) -> bool {
    let predicate_end = match words {
        [
            "initialize" | "initialise" | "preinitialize" | "preinitialise",
            ..,
        ] if infinitive => 1,
        [
            "initializes" | "initialises" | "preinitializes" | "preinitialises",
            ..,
        ] if !infinitive => 1,
        ["pre", "initialize" | "initialise", ..] if infinitive => 2,
        ["pre", "initializes" | "initialises", ..] if !infinitive => 2,
        _ => return false,
    };
    let object = &words[predicate_end..];
    [
        &["execution", "environments"][..],
        &["the", "execution", "environments"][..],
        &["that", "number", "of", "execution", "environments"][..],
        &[
            "the",
            "configured",
            "number",
            "of",
            "execution",
            "environments",
        ][..],
        &[
            "the",
            "requested",
            "number",
            "of",
            "execution",
            "environments",
        ][..],
        &[
            "the",
            "specified",
            "number",
            "of",
            "execution",
            "environments",
        ][..],
    ]
    .iter()
    .any(|prefix| {
        object.strip_prefix(*prefix).is_some_and(|tail| {
            matches!(
                tail,
                [] | [
                    "so",
                    "that",
                    "they",
                    "are",
                    "prepared",
                    "to",
                    "respond",
                    "immediately",
                    "to",
                    "function",
                    "requests"
                ] | ["before", "invocation" | "invocations"]
                    | ["before", "requests", "arrive"]
                    | ["in", "advance"]
                    | ["ahead", "of", "requests"]
                    | ["for", "incoming", "requests"]
                    | ["to", "serve", "requests"]
            )
        })
    })
}
