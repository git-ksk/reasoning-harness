# Known source-scope review diagnostics

Developer-authored 17 known counterexamples and controls, frozen before this
paired offline rerun, not a prospective independent holdout. The fixture
questions include Japanese, while output is deliberately the original
English source quote to isolate relevance/scope from translation.
The same old reference-client path, initial request hashes and fixed
advice are used for both released 0.7.6 and the d25bdad6 candidate.
The strict legacy scorer checks actual displayed output and citation
identity. Results: baseline 3/17, candidate 7/17; 10 remaining false
admissions (R-01..04, R-06..11), including inherited defects.
Candidate fixes exact platform, English preview, present GA->support
versus event-only/foreign platform negatives relative to baseline.
The GA->support positive already passed baseline and had regressed
at e62a67ee; the separate review established that regression.
These are known, targeted controls, not population accuracy or
a claim about live model performance. Zero provider calls.

run.py accepts independently built binaries and recorded runtime pins.
It checks request digest integrity and paired initial request parity.
The runtime label is not a cryptographic attestation. result.json
retains the scored projection and raw observation digests; full raw
records were not archived, and elapsed-dependent raw digests may differ
on rerun. All stable projected fields reproduced. This is a diagnostic
checkpoint, not release acceptance.

## 2026-12-10 — limited platform scope correction

Runtime `783c5e76f04c65a88e41869e5bf995b314373a2a`: candidate-only
replay of the already frozen known controls, using the unchanged legacy
reference client and scorer. All 17/17 rows pass (prior baseline 3/17,
prior candidate 7/17); exact initial request hashes match the archived
baseline, citation integrity 17/17. All 14/14 older source-scope rows
remain byte-equivalent as scored JSON values to candidate-third.json.
No fresh baseline discovery, changed gold or provider call.

The correction distinguishes unrecognized explicit scoped questions
from ordinary generic launch questions; unknown platform, extra
constraints or an unsupported scoped date request cannot borrow an
unqualified launch fact. Known English preposition and Japanese
question variants share the existing platform proof path. Documentary
context must be established, not assumed unrestricted; only exact
neutral section labels are supported in this narrow path. This may
withhold valid sources with other headings or metadata, and the guard
is bounded to existing platform-attributed alias/question shapes. It
does not solve arbitrary multilingual/paraphrased scope, real-document
operation interpretation, or establish a population accuracy result.

Local Core library 393/393, platform controls 8/8, operation controls
3/3, launch frame controls 84/84, strict Core Clippy/fmt passed. The
full local Core suite was interrupted by the 120-second tool deadline
after the above groups passed; full exact-head CI and prospective
real-model acceptance remain required. #665/#666 stay open.
