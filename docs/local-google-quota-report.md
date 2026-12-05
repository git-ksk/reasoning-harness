# Local Google quota observation (#660)

The owner selected the existing Mac gcloud management access for billing and free-quota checks. Do not provision Workload Identity Federation or new credentials for this observation. This is the first, read-only deliverable, separate from migration of evaluation admission.

```sh
PYTHONDONTWRITEBYTECODE=1 python3 scripts/local_google_quota_report.py --planned-requests 3
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_local_google_quota_report.py -v
```

The report checks the dedicated project, explicit billing-disabled/unlinked state, effective model-specific quotas, and a paginated 25-hour aggregate request count. The current diagnostic example budgets two generations and one metadata request and keeps 100 requests of headroom. Billing is checked again after the monitoring read, and an observation taking longer than 120 seconds is rejected. A changed quota, missing or incomplete observation, invalid counter, or insufficient headroom returns HOLD. No provider API calls, secret writes, workflow dispatch, IAM changes, or live authorization occur. Existing gcloud management credentials are used only for their intended read-only management queries; no credential value is written or printed.

The owner decision prohibits further manual registration, update or deletion of temporary per-run admission Secrets for routine development. See the [validation policy](engine-validation-policy.md#simplified-evaluation-operations--660-owner-decision-2026-12-05). Existing Secret-dependent evaluation routes remain on HOLD pending accepted migration; this report does not change those routes.

This observation is not a reservation or proof of future billing state. Monitoring can lag and concurrent users can consume quota; the local report cannot establish CI identity or prevent a direct manual dispatch. It is not a replacement for the current evaluation admission contract. Preserve all frozen evaluation observations and existing workflow gates while reviewing a separate prospective operating model and its residual risks. Do not use the report to launch the currently blocked evaluation. New model scopes and changed effective limits require review, not silent acceptance.

Initial verification (2026-12-05): seven offline tests passed; real management observation returned billing disabled/unlinked, 500 RPD, 15 RPM, 250000 input TPM, 74 observed requests in 25 hours, one complete page, zero provider calls. No claim of release acceptance.

The existing CI runs the dedicated offline tests. It receives no cloud management credentials and performs no management or model requests for this test.
