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
