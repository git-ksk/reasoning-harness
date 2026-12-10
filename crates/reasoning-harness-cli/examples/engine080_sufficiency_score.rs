//! Offline scoring of the bounded sufficiency diagnostic. No provider dispatch.
#[path = "../../../evaluation/engine080-sufficiency-boundary-dev-v1/fixture.rs"]
mod fixture;
use fixture::{SELECTED, cases, eligible_for_further_review, paired_request_manifest, prepare};
use reasoning_harness_core::{
    EvidenceLocalQualificationV6, EvidenceRelevanceBindingProposal, EvidenceRelevanceDisposition,
    EvidenceSufficiencyLabel, EvidenceSufficiencyModelOutput, materialize_evidence_relevance_v30,
};
use serde_json::{Value, json};
use std::io::Read;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pins: Value = serde_json::from_str(include_str!(
        "../../../evaluation/engine080-sufficiency-boundary-dev-v1/paired-pins.json"
    ))?;
    assert_eq!(pins, paired_request_manifest());
    let mut raw = String::new();
    std::io::stdin().take(1_000_001).read_to_string(&mut raw)?;
    if raw.len() > 1_000_000 {
        return Err("input bound".into());
    }
    let replies: std::collections::BTreeMap<String, String> = serde_json::from_str(&raw)?;
    let expected_slots = pins["slots"].as_array().ok_or("slots")?;
    if replies
        .keys()
        .any(|k| !expected_slots.iter().any(|v| v["slot"] == *k))
    {
        return Err("unknown slot".into());
    }
    let mut rows = Vec::new();
    let all_cases = cases();
    for id in SELECTED {
        let c = all_cases.iter().find(|c| c.id == id).ok_or("case")?;
        let (p, candidate, _, _) = prepare(c);
        let b = replies
            .get(&format!("{id}-binding"))
            .and_then(|x| serde_json::from_str::<EvidenceRelevanceBindingProposal>(x).ok());
        let q = replies
            .get(&format!("{id}-qualification"))
            .and_then(|x| serde_json::from_str::<EvidenceLocalQualificationV6>(x).ok());
        let s = replies
            .get(&format!("{id}-sufficiency"))
            .and_then(|x| serde_json::from_str::<EvidenceSufficiencyModelOutput>(x).ok());
        let old = match (&b, &q) {
            (Some(b), Some(q)) => Some(
                materialize_evidence_relevance_v30(&p, &candidate, Some(b), Some(q))?.disposition
                    == EvidenceRelevanceDisposition::Relevant,
            ),
            _ => None,
        };
        let new = match (&q, &s) {
            (Some(q), Some(s)) => Some(eligible_for_further_review(Some(q), Some(s.decision))),
            _ => None,
        };
        let expected = c.expected == EvidenceSufficiencyLabel::Sufficient;
        rows.push(json!({"id":id,"expected":c.expected,"rationale":c.rationale,"old_relevant":old,"new_eligible":new,"expected_eligible":expected,"sufficiency":s.map(|v|v.decision),"qualification":q,"binding":b}));
    }
    println!(
        "{}",
        json!({"rows":rows,"diagnostic_only":true,"final_answer_acceptance":false})
    );
    Ok(())
}
