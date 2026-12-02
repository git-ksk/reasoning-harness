# Engine 0.7.5 candidate: standalone numeric sign guard (#642)

## Reproduced residual and bounded correction

Baseline released Engine 0.7.4:
`40491cf7c0d24bd64cabf2748d3efee09c7a1c6c`.
The accepted tooling-only main `043dacfdb301aa804e44b85c2020179d8d724d95`
has identical Rust runtime code. A new deterministic regression test failed
on that code: "The measured change was -10 units." transformed to "The
measured change was 10 units." returned Ok, instead of the existing
NumericPrecisionExpansion reason. This is a reproduced guard gap, not a
historically observed false final answer. Independent semantic assessment
was and remains mandatory.

Preserve the original magnitude token set and add a conservative sign check
for standalone integer/decimal tokens with whitespace boundaries and
ordinary enclosing punctuation. ASCII minus and Unicode minus represent
negative values; explicit plus and unsigned positive values agree. Signed
zero is unchanged. An opposite-sign candidate is blocked only if the same
magnitude is present in the source solely with an unambiguous opposite sign.
Mixed signs or occurrences outside this grammar defer to existing semantic
assessment. Ranges, including an attached hyphen after a preceding number,
identifiers, attached units and percent notation are not interpreted by the
new check. No claim of general numeric or cross-lingual equivalence.

The original guard precedence, error code, authority, assessment binding,
schema/contract IDs and prompt text are unchanged. Both assessment request
construction and materialization call the guard; existing state validation
also rechecks transformed claims. This can reject a previously admitted
sign-reversed claim; it is not a format migration or a general replay
compatibility guarantee. Exact quotes are unchanged. No live call is added.

## Validation

L1: baseline regression reproduced; focused source-attribution tests
33/33, full Core library 381/381, strict Core Clippy and format pass.
Controls cover both reversal directions, decimals, Unicode minus, plus,
signed zero, same-magnitude mixed signs, ranges and identifiers; synthetic
favorable semantic assessment does not override deterministic rejection.

L2: existing public saved materialization replay 3/3, and both captured
0.7.4 delete-marker translations in the Core suite pass. These are
component-level replays, not new live outcomes. Original fixture/evaluation
files and published tags are unchanged. Remaining workspace and platform
checks run on exact candidate head in existing CI.

## Prospective focused L3 requirement

This changes an assessment-admission and possible final-output path. Before
a source release, use a bounded paired development comparison, unless the
reviewed release decision establishes a justified alternative under the
existing validation policy. Initial proposed six-case slice (new synthetic
source-local tasks; not a retrospective change to old labels):

1. Negative standalone integer, faithful paraphrase.
2. Positive standalone decimal, faithful paraphrase.
3. Negative standalone integer, English-to-Japanese translation.
4. Standalone negative-to-positive candidate, adverse sign reversal.
5. Standalone positive-to-negative candidate, adverse sign reversal.
6. Range / mixed-sign source, faithful source-local statement.

Before any model call, freeze exact case text, expected outputs/admission,
model revision, source/config/request identities, stage and token/time caps,
free-only quota proof and authorization. Evaluate supported completeness,
unsafe admission, citation integrity and actual call/usage differences;
candidate must introduce zero sign-reversal admissions, zero new unsupported
exposures and zero regression on faithful controls. Operationally incomplete
pairs are HOLD; do not reroll. This list is a proposed scope, not an executable
frozen protocol or a fresh result. No model execution has been authorized or
performed. #531/#620 and CLI adoption remain separate.

No version bump or publication until required validation and explicit release
decision. This correction is distinct from broader #634/#635 research.
