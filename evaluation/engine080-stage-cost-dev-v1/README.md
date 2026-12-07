# #635 stage cost audit (offline; 2026-12-07)

Run `python3 evaluation/engine080-stage-cost-dev-v1/aggregate.py` from
the repository. It reads pinned archived observations only; result.json
includes source-file SHA-256 and stage totals. Replayed prefixes are
counted once per logical arm and cross-checked with the replay journal.
No provider/credential access or historical observation edits.

| Selected prior comparison | Baseline calls/tokens | Candidate calls/tokens | Attribution |
| --- | ---: | ---: | --- |
| 0.7.3 -> 0.7.4 reference | 16 / 14100 | 20 / 16268 | Translation +2 / 1030; independent assessment +2 / 1138 |
| 0.7.5 -> 0.7.6 operation | 11 / 8657 | 12 / 9182 | One additional assessment +540; translation -15 |
| 0.7.5 -> 0.7.6 budget | 9 / 5661 | 9 / 5333 | Render -1 / -777; assessment +1 / +449 |
| 0.7.5 -> 0.7.6 captured, 3 matched scored pairs | 3 physical / 2428 | 3 physical / 2080 | One regeneration replaced by render; synthetic prefixes excluded |

The 0.7.4 first two stages each have identical observed aggregate token
usage in both arms. Their distinct semantic axes and independent
qualification must not be merged merely because source context repeats.
All four additional calls support newly answerable cases. The operation
comparison's extra assessment is necessary, not redundant. The budget
comparison already implements the evidenced render/reserve improvement.
F02 captured baseline failed with 1684 known physical tokens; it is not a
correct abstention and is outside the matched comparison. Research
HOLD_UNPAIRED remains unchanged. Earlier failed experiments and unknown
physical consumption remain in the original logs. See physical-accounting
fields in result.json; totals are not general latency or quality estimates.
Recorded elapsed values include pacing/replay; missing stage timings are
not interpreted as zero latency. No additional redundant model call has
been established in these selected archives. No runtime/prompt
optimization or cost-superiority claim is warranted from this audit alone.

Next: use a prospectively frozen 0.8.0 paired affected-path evaluation to
check equal-outcome efficiency and newly recovered answers separately.
Before any live call, bind exact runtime/input/transport, free-only
admission and quality/authority/citation criteria. No paid fallback.
Do not skip qualification, translation review, verification or integrity
checks to achieve a token target. #635 remains open until review.
