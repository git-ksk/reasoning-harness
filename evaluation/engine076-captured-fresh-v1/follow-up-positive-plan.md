# Engine 0.7.6 additional positive pair — proposed offline design

The original cohort stays at 7/8 scored. F02 baseline remains a failed
generation. F02 is excluded from matched comparisons and retained in all
operational accounting. One independent positive pair can supply a second
complete comparison of the same last-render mechanism. F03 and F04
already supply the two paired negative controls.

## Prospective case

Use a fictional Selene delivery service with distinct evidence coordinates
and no overlapping output from F01 or F02. Ask for both the batching
interval and the failed-delivery attempt limit when resubmitting a settled
job. The initial authoritative evidence `selene-batching` from
`fixture:selene-operations` supplies only `selene.batch_interval_minutes=12`.
The separately acquired authoritative evidence `selene-attempt-limit`
from `fixture:selene-recovery` supplies only `selene.failed_delivery_attempt_limit=3`.
Both sources must be independently admitted as current under the same
frozen temporal evaluation clock. Do not inject the acquired fact in the
initial input. The final answer must preserve the exact values and
source/evidence bindings.

## Measurement and decision

- Compare the same immutable 0.7.5 baseline and 0.7.6 runtime from the
  original plan. Keep the four-call logical ceiling and three controlled
  prefix responses per arm. Fix root seed `86301` in advance and retain
  the runtime-derived effective seeds. Freeze both exact stage requests
  and the scoring fixture in provider-free CI before any model call.
- Use Gemini 3.5 Flash-Lite revision `3.5-flash-lite-07-2026` through
  the existing CI credential. Free quota only. At most two generations
  and one metadata read, 1024 output tokens per generation, 64294
  aggregate reported generation tokens, and 30 seconds between
  requests. Use the common failure policy without retries.
- Require both arms to be scoreable, with no unsupported display. The
  candidate must use the reserved final render and show both facts with
  exact receipts. Verified baseline completion or safe withholding on
  its declared budget is scoreable. Provider failure is retained as
  failure. Report matched tokens and explain increases over 20% using
  the preexisting cost review.
- Review the expanded evidence against the existing formal gate before
  publication. Report the two cohorts individually, with the F02
  failure visible. The original gate remains HOLD in the original
  cohort. This design does not authorize or count an additional
  observation. Exact request pins and prospective acceptance review are
  still required before running this pair.
