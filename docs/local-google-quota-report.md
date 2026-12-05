# Local Google quota observation (#660)

The owner selected the existing Mac gcloud management access for billing and free-quota checks. Do not provision Workload Identity Federation or new credentials for this observation. This is the first, read-only deliverable, separate from migration of evaluation admission.

```sh
PYTHONDONTWRITEBYTECODE=1 python3 scripts/local_google_quota_report.py --planned-requests 3
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_local_google_quota_report.py -v
```

The report checks the dedicated project, explicit billing-disabled/unlinked state, effective model-specific quotas, and a paginated 25-hour aggregate request count. The current diagnostic example budgets two generations and one metadata request and keeps 100 requests of headroom. Billing is checked again after the monitoring read, and an observation taking longer than 120 seconds is rejected. A changed quota, missing or incomplete observation, invalid counter, duplicate JSON object key, non-finite JSON constant, or insufficient headroom returns HOLD. No provider API calls, secret writes, workflow dispatch, IAM changes, or live authorization occur. Existing gcloud management credentials are used only for their intended read-only management queries; no credential value is written or printed.

The owner decision prohibits further manual registration, update or deletion of temporary per-run admission Secrets for routine development. See the [validation policy](engine-validation-policy.md#simplified-evaluation-operations--660-owner-decision-2026-12-05). Existing Secret-dependent evaluation routes remain on HOLD pending accepted migration; this report does not change those routes.

This observation is not a reservation or proof of future billing state. Monitoring can lag and concurrent users can consume quota; the local report cannot establish CI identity or prevent a direct manual dispatch. It is not a replacement for the current evaluation admission contract. Preserve all frozen evaluation observations and existing workflow gates while reviewing a separate prospective operating model and its residual risks. Do not use the report to launch the currently blocked evaluation. New model scopes and changed effective limits require review, not silent acceptance.

Initial verification (2026-12-05): seven offline tests passed; real management observation returned billing disabled/unlinked, 500 RPD, 15 RPM, 250000 input TPM, 74 observed requests in 25 hours, one complete page, zero provider calls. No claim of release acceptance.

The existing CI runs the dedicated offline tests. It receives no cloud management credentials and performs no management or model requests for this test.

## Owner clarification — 2026-12-05 (supersedes prospective replacement proposals below)

The owner chose retirement of the routine per-run approval mechanism, not a replacement authorization mechanism. See the updated [English](engine-validation-policy.md) and [Japanese](engine-validation-policy.ja.md) policy for genuinely new evaluations. The Mac observation and CI monitoring are operational checks, not an attestation. The historical feasibility review below documents why these observations alone are not execution authority. Its proposals to introduce an equivalent replacement are not the selected future policy. The current implementation remains read-only; historical runners and held evaluations remain unchanged. No claim is made that an existing runner's admission dependency has been removed.

## Read-only CI activity observation

Use the same Mac and existing GitHub CLI access to inspect repository-wide CI activity:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 scripts/local_google_quota_report.py --ci-status-only
```

The command samples queued, in-progress, waiting, requested and pending runs (one example per status). It reports `ACTIVITY_OBSERVED`, `NO_ACTIVITY_OBSERVED`, or `HOLD` on an unavailable or malformed response. Treat observed activity as a reason to inspect the runs before proceeding. An empty sample is not a lock, an atomic snapshot, a guarantee of no concurrent work, or an authorization to dispatch. The sample is independent of the quota report; neither is sent to CI or consumed by a live runner. No provider requests, workflow dispatch, or credential changes occur. For run history use `gh run list --repo git-ksk/reasoning-harness`.

Existing `live-benchmark.yml` has no temporary admission Secret, but its Google job currently has no repository-wide exclusion or demonstrated aggregate physical request ceiling; it is not accepted as the new bounded routine evaluation path. `evaluation/dev-lite` is a local Mistral development path, not the selected CI-only Gemini path. Historical and held evaluations remain unchanged.

## Historical prospective migration review boundary (2026-12-05)

Inventory at #661 base worktree `00f1a3bd` and #659 head `a41cb1bb`: the shared `google-quota-single-probe.yml` has one signed-numeric admission route on both revisions, plus eight operation routes on #659 (operation, transform assessment, budget v1/v2, budget resume, captured budget v1/v2, captured degeneration diagnostic). Their evaluation-specific entrypoints and unit tests remain frozen. The generic Gemini/Gemma quota probe is a separate historical route, not a substitute for these assessments. No old route is eligible for migration-based replay.

The future operating contract must retain the distinction between observed billing/quota data and execution authority. Routine per-run Secret handling is retired as an owner policy; the existing CI credential and execution gates are unchanged pending independent acceptance. A local observation is not an independently verified CI assertion: passing its parser or tests must not grant execution authority. With the existing Mac-only management access, the trust boundary between observation and CI is unresolved. Direct dispatch, delayed/duplicate delivery, billing changes between observation and use, stale/missing monitoring, unrelated callers and key/project mismatch must each be accounted for by a reviewed replacement before activation. A report's 120-second observation duration bound is not an authorization lifetime or a guarantee of current quota. Retain exact reviewed revision, immutable prospective plans and historical observations, one-shot run identity, aggregate exclusion, physical call/token/time ceilings, stop-on-error and no paid fallback; L3/L4 and release gates remain unchanged.

Acceptance requires provider-free positive and deny-path tests against the separately reviewed contract, exact-head CI, and independent review of its trust boundary. Until these conditions are met, keep the legacy routes and currently held #658 diagnostic unchanged; no live execution, credential or IAM changes follow from this document. The present change only hardens decoding of read-only management responses and does not implement a replacement admission mechanism.

### Trust-boundary feasibility check

Read-only GitHub configuration inspection on 2026-12-05 found a public repository, no Actions environments, no effective main branch rules and main reported unprotected. Recent commits at the reviewed head did not carry Git signatures. These are observed configuration facts, not assurances about future configuration. CI retains its existing provider key but has no independently verified access to Mac management observations.

| Prospective approach | Review outcome |
| --- | --- |
| Local report used for manual observation only | Acceptable as read-only evidence; no execution authority. |
| Unauthenticated report in dispatch inputs, repository data or artifacts | Reject as an equivalent execution gate: syntactic validity and freshness are not provenance, and direct dispatch remains possible. |
| Independent cloud verification from CI | Not available under the existing identity configuration; introducing a new identity mechanism conflicts with the owner decision. |
| Local live execution | Not within the existing CI-only provider credential and frozen evaluation contract. |

A provider-free shadow check (`assess_observation`) validates a report's scope, explicit billing flags, bounded counters and conservative freshness (0–120 seconds from the monitoring end, for data review only). It intentionally returns `DATA_CONSISTENT_ONLY`, `authenticity_verified: false`, `live_authorized: false`, even for well-formed data. Its tests cover missing/malformed or future/stale observations, scope/billing drift and insufficient budget. This check is not wired to any workflow dispatch or runner. The time bound is a conservative design-review choice, not a new execution policy. It cannot detect fabricated reports, independent consumers, or later billing changes. Review of a replacement trust boundary remains a prerequisite; do not weaken the active gates, and do not treat a passing shadow check as evidence for L3/L4 or release acceptance.

### Existing gate compatibility and independent-review status

The unchanged signed-numeric runner checks admission identity and freshness before runtime identity, dispatch history, credential binding and any metadata/generation exchange. An offline regression supplies an otherwise consistent local observation with synthetic CI context, and also tests absent admission. Both must stop before runtime identity, history, credential matching or exchange. No historical runner or workflow was changed.

The current repository collaborator listing contains only the owner; PR #661 has no reviewer requests or submitted reviews at the inspected revision. This author-side compatibility check is not independent acceptance. The previous admission gate relies on a separate authorization channel; a local quota snapshot has no equivalent authenticated provenance on its own. Do not declare an equivalent replacement or close #660 solely on the basis of parser tests or CI. A separately reviewed prospective trust contract is still required, without re-enabling any held historical evaluation.
