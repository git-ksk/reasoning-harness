# Engine 0.8.0 developer source-scope comparison

New synthetic 14-case cohort, fixed before first valid observation on
e11fa8d5, compared with immutable released 741b7b37 (engine-v0.7.6).
Identical existing public reference-client v2 source, separate locked
offline builds and target directories. No live provider, external
application implementation or data, or independent holdout credit.
The first attempted invocation used IDs without the client's required
L3- prefix; all 14 ended with invalid_fixture before a stage. Those are
operational invalids, not scored negatives. Only the identifier prefix
was corrected; questions, evidence, labels and scripted translations
were unchanged.

Baseline 7/14; first candidate 12/14: positive exposure 0/7 -> 5/7,
negative withholding 7/7 -> 7/7, exact citation/byte-span integrity
14/14 on both arms; initial request hashes match for all 14 pairs.
P07 (support clause with ancillary purpose followed by GA) and O05
(multiple explicit operation scopes) remain false abstentions. No
token or model-quality inference from fixed scripted advice/translation.
The scorer requires full source/binding/claim identity, exact byte
ranges, context-local authority and exact expected displayed content.
It does not establish semantic accuracy of a future live translation.

`score.py` accepts a locally built existing reference-client binary;
it only calls its offline mode and checks zero reported tokens and
scripted stage records. Use a separate fresh build for each source
root, preserve existing output files and record the runtime pin.
The `--existing` mode scores saved observations without replaying stages.
The supplied runtime is a record, not a cryptographic attestation.

The real-source diagnostic separately retrieved the public AWS Markdown
pages on 2026-12-07, selected complete named sections up to the next
heading, and passed unmodified section text to the same offline client.
The source digests, section hashes and observed decisions are recorded;
the full copyrighted source is not copied into this repository. These
are raw Markdown diagnostics, not the original broker candidate or
a production retrieval/translation E2E. Both released and candidate
return Unresolved/Ambiguous. The workflows section contains several
operations and implicit section scope; troubleshooting also includes
NULL-version and other special conditions. Do not infer sufficiency
from selected positive sentences or accept the whole page by removing
unrecognized text. Exact source-range / governing-scope work remains.

No release, CLI adoption, historical evaluation change or live
authorization. #634/#665/#666 remain open.

## Successive development candidates

The distinct-operation correction at 8fb1a597 passed 13/14. The bounded
purpose-adjunct correction at 5e112923 passed 14/14: 7/7 positive
exposure, 7/7 negative withholding, exact citation/byte-span integrity
14/14, first two request hashes equal for all pairs. All observations
are retained. New developer controls reject conditional, denial,
alternate owner/target, and unrecognized purpose tails. This is iterative
development on the same known cases, not a fresh independent sample.
The purpose grammar is intentionally finite; no generic semantic
equivalence or complete document support is claimed. Real-source
diagnostics remain a separate unresolved gate.
