# Focused #642 transport preparation

The pinned typed-request and observed adapter-wire archives are the only
allowed input set for this narrow offline coordinator. Ten request slots
and two deterministic candidate blocks, one attempt each, shared 30-second
start-to-start pacing, exclusive durable journal, no retry or fallback.
The supplied exchange is an offline fixture. A real exchange must not
reuse the scripted journal label or infer provider usage from a fixture.

The local HTTP bridge sends exactly the observed wire bytes to a literal
127.0.0.1 endpoint using a dummy key. It observes actual headers/status
and response bytes, never follows redirects, limits body sizes, and
retains HTTP evidence on invalid status or usage. The tests exercise
ten successful loopback requests and four terminal failure sessions
(429, 503, 302 and missing usage). Time is simulated in these tests,
so they establish pacing policy, not wall-clock production timing.

Proposed admission: billing disabled, no linked billing account,
complete quota inventory and 25-hour monitoring coverage; limits
500 RPD, 15 RPM, 250000 input TPM; observed requests + 10 generations
+ 1 metadata + 100 unobserved-use reserve <= 500. The proposed local
attestation lifetime is at most 15 minutes at admission. These are
shape/freshness and budget checks, not proof of current provider limits,
billing configuration or credential/project binding. Real dispatch
requires fresh independently sourced evidence and the user's separate
authorization, and an exact reviewed one-shot CI path with key
fingerprint binding, metadata validation, admission receipt, actual
attempt telemetry and real-response Core application. No secret-bearing
workflow trigger is added in this change. No production adapter change,
new workflows, historical archive changes or model calls.

Do not classify local HTTP or the previous synthetic response application
as L3 semantic acceptance. The candidate remains HOLD for live admission,
L3, the version bump and final publication approval.

## Exact one-shot CI route (candidate-only)

Reuse the existing google-quota-single-probe workflow with the new
signed-numeric-075 target. The ordinary probe job is excluded for this
target. The legacy default and all three previous target choices remain
unchanged. No new workflow definition. The selected job is restricted to
the signed-numeric candidate branch, first attempt and manual dispatch.
The runner independently requires exact head, repository, workflow,
branch, event, run history, source equivalence, fresh quota attestation,
and the existing CI key fingerprint. The separately approved admission
secret binds the exact head, plan identity, wire digest and model; it is
not installed merely by preparing the candidate. No key or project ID
is printed or embedded in the repository. No provider metadata or
generation request is allowed before admission. Fixed TLS endpoint,
single attempts, no redirects or automatic retries. Metadata version
must be present; missing/unknown/invalid evidence is HOLD. Only first
observations are preserved, with dispatch and HTTP events durably recorded
before proceeding. A first-run failure never authorizes another run.

After verified GitHub run/artifact identity, the read-only
evaluation_signed_numeric_review.py command applies actual responses
to the exact baseline/candidate Core sources via the existing application
probe. Full paired coverage, response/usage and call identities, blocked
slots, no citation leak and all four faithful candidate outputs are
required. A passing structural report still needs separate L3 review
and does not authorize publication or CLI adoption. The candidate
remains draft until exact-head CI and the explicitly approved evaluation
are reviewed. The existing 18 workflow definitions are retained.
