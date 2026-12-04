# CI, frozen evaluation and release governance (#636)

## Inventory and guard

The immutable Engine 0.7.4 commit
`40491cf7c0d24bd64cabf2748d3efee09c7a1c6c` is the baseline.
The machine-readable [inventory](ci-workflow-inventory.json) records each of
138 workflow files, its purpose/name, actual YAML event filters, job IDs,
secret **reference names only**, and SHA-256 of the original bytes.

| Lane | Count | Execution policy |
| --- | ---: | --- |
| Active provider-free CI | 6 | Existing automatic/manual triggers; retain all baseline gates |
| Frozen mixed offline PR / live tag | 6 | Offline PR preflight; credentials only under exact tag and first-attempt guard |
| Explicit live evaluation or readiness | 116 | Existing explicit tag, label or manual triggers; no unapproved dispatch/rerun |
| Legacy explicit branch | 2 | Historical dedicated branch; do not push/recreate it for current work |
| Historical offline or packaging | 7 | Preserve exact definitions; trigger filters still apply |
| CLI release | 1 | Existing tag/manual packaging; not an Engine acceptance gate |

The counts classify source definitions, not current GitHub enablement or
whether every historic workflow can still run. Explicit/manual lanes may also
contain offline preparation or metadata readiness. Never treat a workflow name
or the absence of a secret reference as sufficient proof of provider-free
execution. The two legacy branch exceptions are retained, not activated.

Run locally with Ruby/Psych/JSON from the standard library:

```sh
ruby scripts/workflow_governance.rb
ruby scripts/test_workflow_governance.rb
```

The existing CI job fetches the exact baseline and active gate floor
`ea8644d52b5f3430ba5e8288b6a1ce5b840ecd94` (accepted #632/#633)
and runs this check.
No new workflow, provider credential, paid runner, scheduler or dispatch is
introduced. Frozen workflows are compared with original Git object bytes, not
with an evolving candidate HEAD. All six active workflows retain baseline job
configuration, event and permission configuration, and original steps in
order, including #632/#633; additive offline steps are allowed. Changing or retiring an existing
gate, adding workflows or altering the immutable inventory requires a separate
reviewed policy successor. The inventory cannot be regenerated against HEAD
to legitimize changed historical evidence.

The preflight is **not a full GitHub Actions compiler or security sandbox**:
it rejects duplicate YAML keys, unsupported event structures, the observed
invalid early runner context, changed baseline gates, and unguarded secret
references in mixed PR/tag workflows. The exact one-shot tag condition is
deliberately narrow. Shell commands, transitive scripts, third-party action
behavior, and provider access without a secret reference require normal
code review; the check does not prove their absence. It neither alters
historical definitions nor grants authorization for live execution.

## Reviewed historical retirement (#641, first slice)

The immutable inventory remains 138 entries. The separately reviewed
[retirement manifest](ci-workflow-retirements.json) authorizes five tag-only
historical definitions to be absent from main. Each original SHA-256 and
trigger tag/commit was checked against the exact original workflow bytes
and the remote released Engine 0.7.4 tag. The local trigger-tag bytes match
the release-baseline bytes for these five definitions. No tag, run,
observation, fixture or score is changed.

The active set is now 133 definitions on this candidate branch (138 minus
5). All six normal CI definitions, the release workflow, and all mixed
offline/live gates remain. The 74 initially identified retirement candidates
include 69 with literal non-self references in current workflows, scripts,
crates, evaluation or fixtures. These remain pending dependency disposition;
a historical hash manifest is not automatically proof of a current runtime
dependency. The five retired files had no such literal references. This is
a bounded source audit, not a proof against every possible dynamic reference
or guarantee of continued historical execution availability.

The guard validates the unchanged 138-entry baseline against Git object
bytes, the exact approved retirement set and hashes, and the exact remaining
workflow set. It rejects restoration of retired definitions, unauthorized
removals, changed retirement hashes and altered retained frozen workflows.
The original trigger commits are reviewed provenance pins; the standard
offline CI check validates the released baseline bytes and does not fetch
or execute the historical triggers. A future expansion requires review of
the manifest and policy together. GitHub Actions registration/history
may still list retired workflows: source retirement is not deletion of
historical runs or a claim of reduced billed runner minutes.

## Acceptance and targeted retry

Record the PR head SHA, workflow run ID, run attempt, job IDs, conclusions,
and step evidence. Check exact-head and post-merge required CI separately.
A cancelled job with no steps is an allocation/pre-step cancellation, not
an assertion failure or proof of platform compatibility. Skipped jobs are
not passes. A failed executed step requires investigation before rerun.

Only for an explicitly authorized, completed **provider-free
cli-platform-smoke PR** run at the intended exact SHA, the pure
`retry_candidates` helper selects cancelled jobs with zero steps.
Successful jobs, failures after steps started, skipped jobs, incomplete
runs, mismatched SHAs, tag, label, release, and other workflows are not
selected. The helper performs no API call and does not issue retries.

After verifying the workflow/run identity and reviewing the actual job:

```sh
gh run view RUN_ID --json headSha,event,workflowName,status,jobs
gh run rerun RUN_ID --job JOB_ID
```

Never blanket-rerun a frozen or model-backed evaluation. No historical
tag movement, new provider call, or changed acceptance score is authorized
by this checklist. Keep #465 independent.

## Measured baseline, not a savings claim

At #633 exact head b0bc314b6d0a2e38a6cae61c5b89a39c9070f3ca,
CI run 46871686558 completed in approximately 15m51s.
Platform smoke run 46871686421 attempt 1: Linux 3m02s, Windows 4m23s,
macOS Intel 8m41s (job start to completion); macOS ARM was cancelled
before any recorded steps. Only that job was requested for retry on
attempt 2, which passed in 11m52s. These are observed job wall times, not billed runner minutes.
No reduction in coverage, runner allocation or wall time is claimed;
the original #636 workflow count was 138 and the offline guard adds work; the #641 first-slice source count is 133. As with any in-repository check, deleting or
modifying the guard itself must be prevented by review of the required CI
configuration and verifier source; this is not an external enforcement service.

## Release closeout (Engine and CLI are separate)

1. Verify exact source SHA, intended runtime/version delta, frozen fixture
   hashes, independent provider/quality gates where required (#531/#620),
   scoped offline evidence, and remaining HOLD/FAIL items.
2. Verify required checks on exact release PR head and post-merge main.
   A prior SHA or cancelled platform is not a substitute.
3. Verify the immutable published tag resolves to the intended commit
   and GitHub release status/assets/checksums match the product being released.
   Do not infer Engine acceptance from a CLI package or vice versa.
4. Record release outcome in a subsequent reviewed main-branch closeout
   document/issue; do not rewrite historical pre-release evidence or tags.
5. Synchronize Issue, milestone, roadmap (both languages), release notes,
   and remaining acceptance obligations. Remove only merged work branches.
6. Record actual runner durations, retries, and model calls; leave unmeasured
   savings and independent quality claims explicitly unestablished.

This maintenance change does not publish Engine 0.7.5 or CLI 0.6.0.

## Reviewed historical retirement (#641, second slice)

Six additional exact-tag-only workflows are retired (133 to 127 definitions).
Each has one historical checksum ledger and no other literal references
outside the immutable inventory and the ledger; the ledger itself is
referenced only by its corresponding historical workflow. The original
workflow and ledger bytes match the released baseline and the exact
remote trigger commit. The six ledgers remain unchanged on main.
The provider-free CI fetches the pinned trigger commits and checks their
workflow hashes, ledger bytes and exact entries, as well as current ledger
immutability. Run `ruby scripts/workflow_governance.rb --verify-frozen-ledgers`
after fetching the six commits recorded in the manifest.
For historical inspection, use `git show COMMIT:PATH`; for full historical
checksum verification use an isolated checkout of that exact commit, not
current main. This is source retirement, not permission to dispatch or
restore live triggers. No measured runner-time improvement is claimed.

## Reviewed historical retirement (#641, dependency-group slice)

The candidate retires a further 55 exact-tag-only definitions, reducing
127 to 72. All trigger commits were checked against the remote tags and
original released workflow SHA-256 values. The dependency audit records
per-workflow direct checksum references and all 54 transitive historical
ledgers, with their immutable SHA-256 and literal consumers. All runtime
consumers were inside the retired group; remaining references were other
checksum ledgers or historical prose. No existing ledger, fixture, evaluation
observation or historical document was edited.

For six older definitions the matching ledgers were written by later
historical successors; verify those ledgers at the released baseline, not
by assuming they existed at the original trigger commit. CI verifies the
54 exact ledger bytes, direct workflow hash entries, transitive ledger
entries and absence of new literal runtime consumers. The reviewed audit
file is hash-pinned. The current-tree literal scan is not a guarantee against
computed paths; retained checksum commands and current CI were reviewed.
A full local checkout can additionally run
`ruby scripts/workflow_governance.rb --verify-group-trigger-objects`.
This does not fetch 55 historical commits on every CI run. The original
trigger commits and recovery paths remain in the retirement manifest.
GitHub may retain workflow registrations/run history; no historical runs
are deleted or replayed. No new live execution is authorized.

### Additional exact-tag retirement

The calibration-v1 and holdout-v1 evidence-relevance definitions are retired
only after verifying their exact remote trigger commits, original workflow
bytes, and the transitive checksum graph. Historical documentation, fixtures,
evaluation records, tags, and execution history are unchanged. The shared
group now contains 57 workflows and 55 ledgers. This brings the candidate
source count from 72 to 70; CI and post-merge verification are still required.

## CI efficiency measurement and narrowly reviewed equivalence

GitHub Actions completed Rust job durations on main (wall time from job
start to completion, not billing minutes; runner/cache conditions vary):

| Run | Source | Rust job | Non-provider workspace | Provider tests | Practical evaluation controls |
| --- | --- | ---: | ---: | ---: | ---: |
| 46919037514 | 9929e08 | 1062 s | 425 s | 79 s | 423 s |
| 46929046375 | 43fca42 | 1019 s | 410 s | 81 s | 395 s |
| 46929854306 | 6a9da44 | 1016 s | 411 s | 78 s | 398 s |

These observations do not establish causal time or billing savings from
retiring inactive definitions. The two largest blocks are the Rust workspace
suite and practical evaluation controls; preserve their current gates.

One identical adjacent invocation of the pure deterministic
engine073-source-gate-v1 unittest suite is removed, leaving the original
10 tests once per CI run. The immutable active gate floor is unchanged;
governance recognizes only this exact reviewed duplicate-line equivalence
in the named Rust job and step. Tests reject deletion of the remaining
invocation or another command in the same step. On the Mac, five runs
per variant yielded median elapsed 0.1425 s (two invocations) versus
0.0717 s (one); 10 tests passed in every invocation. This is a local
command-level measurement, not a claim about whole-CI improvement.
Exact-head and post-merge CI measurements are still required.

## Historical manual and label-only research routes (#641)

A separate reviewed manifest, `ci-historical-explicit-route-retirements.json`,
pins 18 obsolete explicit-only definitions to their exact bytes in the
remote release tag engine-v0.7.4. Unlike the one-shot tag retirement ledger,
these routes have no single immutable execution tag. Their latest observed
run identities and latest observed successful run (if any) are recorded
separately; a skipped, cancelled or absent successful run does not become
passing evidence. All prior run histories, fixtures and tags remain unchanged.

The slice contains nine old natural-language label routes (v1 through v9)
and nine manual calibration/probe/replication routes. References between
retired routes are recorded, and the executable trees, config and GitHub
configuration contain no remaining literal filename or workflow-name
consumer after removal. Current CLI/runtime smoke, independent #531/#620
gates, current product controls and historic dependent definitions are retained.
The dependency scan does not establish absence of all dynamically computed
references; the affected workflows and existing CI paths were reviewed.
The released baseline is the source recovery anchor, not authorization
to dispatch a historical run. GitHub registration can remain active even
after a file is absent from main; no disable/delete API or historical replay
is used here.

Following #653, this candidate reduces 70 definitions to 52. Exact-head CI and
post-merge verification are required; the 10–15 target remains conditional
on preserving existing gates.

### Additional explicit routes and archive gate consolidation

The evidence-sufficiency replication and v36 raw-safety supplement label
routes are retired with their release-baseline bytes and run identities
pinned. The existing offline v36 surface validation remains unchanged.
The provider-free engine07-realworld-results workflow is consolidated:
its exact public first-observation archive verifier now runs in normal
CI on PRs and main; its operations tests are already in the immutable CI
gate floor. Both original archive versions verified locally (144 normal
and 72 helper rows each), and 26 operations tests passed. Governance
requires the exact unconditional replacement step and refuses its removal
or alteration. The original dedicated workflow's historical bytes and run
records remain accessible; this does not execute a historical live run.
The combined candidate has 49 definitions. No historical archive or
independent acceptance threshold changed.

### Historical semantic/sufficiency route retirement

Three more old manual research routes (sufficiency holdout v1, semantic
decidability D2, and semantic decidability holdout v5) are retired. The
workflow names also identify corpus paths and CLI surfaces; reviewed
non-route matching lines are pinned individually in the retirement audit.
No workflow-file consumer remains. Retain those corpus references and
the underlying code. The original holdout checksum commands now run
unconditionally in ordinary provider-free CI (24 + 48 files, all verified
locally). Governance rejects removal or alteration of either replacement
gate and unexpected new name references. Original live runs remain
historical; no fresh research or independent acceptance is implied.
Combined candidate: 46 definitions.

### Legacy Engine development and branch routes

Retire the three historical successor development definitions and the
two dedicated legacy branch routes. Both dedicated remote branches were
absent at review time. The release baseline definitions and observed
run identities are recorded separately, including the failed latest v5
run. Direct workflow checksum entries are validated against the exact
historical object they identify; two entries refer to earlier revisions
rather than the release baseline (c09725116b6b771ed085cb63331709c1c2a1a4ac
and c0778d452a027b20ea8db2841b3fa9dfa892f2fc). Both are ancestors of the
released baseline, fetched explicitly for provider-free verification.
No ledger bytes or evaluation evidence are rewritten. Retain the current
independent source holdout and the CLI adoption gates (#531/#620/#637).
Combined candidate: 41 definitions.

### Natural-language v10/v11 historical label routes

Retire the final three old natural-language v10/v11 label-only routes as
a dependency group. Their released workflow bytes match the original
frozen checksum entries. The historical mixed-provider exception remains
unchanged in the concurrency policy; it is an audit reference, not an
active dispatch dependency. Current provider-aware policy validation
passes. Preserve all historical run records, including skipped runs,
and all frozen inputs and evaluator source. Combined candidate: 38
definitions. Independent and product-adoption gates are unchanged.

### Product external-information archive consolidation

Retire the four historical v1/v2/v3/v4 first-observation label routes
and their four separate offline freeze workflows. The released bytes
and latest run/success identities are pinned separately; failed or
skipped historical runs are not reclassified. The four offline freeze
contracts are consolidated into the hash-pinned
`scripts/verify_product_external_archive.sh` in ordinary CI, keeping
corpus/checksum checks, original JSON predicates for validate-only
evaluator wiring, deterministic external-resolution acceptance, and
distinct safety/compile tests. Identical filtered safety commands are
deduplicated and provider tests use the existing serialized policy.
The old v3 freeze check had a known v2 workflow difference: only the
reviewed serial MCP test flag differs. Compare the historical Git
objects directly and verify that exact one-line change, rather than
requiring retired workflow paths in the current tree. Current corpus
and evaluator integrity comparisons are retained.

Local execution completed successfully after the initial cold-build
timeout: all four corpus validators and all four validate-only
evaluators covered 21 cases each, deterministic external-resolution
acceptance passed, and safety/compile commands completed without live
credentials or provider calls. The four comparison commits were
fetched successfully from the remote. Current v4 cross-model
replication and its acquisition/pacing controls remain available;
they are not replaced by the archive gate. Documentation-only changes
now follow ordinary CI's existing path-ignore policy, rather than
starting the old v3/v4 freeze jobs; code/corpus/CI changes run the
consolidated gate, and the script is available for explicit offline
verification. No historical source or result bytes are rewritten.

Combined candidate: 30 definitions. Exact-head and post-merge CI
remain required; do not infer savings in runner minutes from file count.

### Fixed historical reference-client replay consolidation

Retire reference-v1, reference-v2 and reference-resume-v1. Each PR
workflow checked out a fixed historical commit rather than the current
candidate. Its release baseline bytes differ from the original exact-tag
definition only by that historical checkout selector. Both identities
are preserved in the retirement manifest; the original live execution
is not replayed. The three historical runner unit suites (4 + 5 + 6
tests) now run in mandatory ordinary CI. The historical evaluation
directories and example clients are compared to their released
baseline bytes, and the earlier tagged workflow bytes are independently
verified. Release readiness also checks the three remote tag pins.
Archived builds and full offline replays remain reproducible by
checking out the recorded historical commit and using the original
offline-only build and run commands; they are not automatically rebuilt
on every candidate change. The transform-v1 path remains an explicit
release-readiness gate; ordinary CLI adoption and independent
acceptance routes are unchanged.

Combined candidate: 27 definitions. No provider calls, release actions,
or modifications to historical inputs/results.

### Historical MCP identity adoption gate consolidation

The old v12 adoption branch no longer exists remotely. Its standalone
provider-free workflow is replaced by a hash-pinned script in ordinary
CI; the canonical source and historical lock checksum comparisons,
absence of observed holdout inputs, Python compilation/unit contracts,
benchmark unit tests and compile, and post-test frozen-source checks
are retained. The pinned adoption commit was fetched remotely and the
replacement completed locally (12 Python and 22 Rust tests, compile and
checksums PASS). Documentation-only changes follow ordinary CI's
existing path-ignore rules. Combined candidate: 26 definitions.

### Frozen practical evaluation v2/v3

Retire two old mixed offline-PR/exact-tag live definitions, whose
cohorts compare Engine 0.6.1 and 0.7.2 in the fixed CLI 0.5.5 host.
The first-observation archives retain NO_GO; no new adoption claim
or fresh observation is made. The annotated freeze tags are bound
to their peeled commits, and original workflow bytes and complete
suite manifests are verified without requiring retired paths in
the current checkout. The common verifier extracts only the
immutable suite and workflow into an isolated temporary directory,
checks every manifest entry and runs the two validate-only and
scoring test suites (24 cases per track; 18 + 19 tests). The public
result verifier also uses this isolated frozen suite, because the
historical verifier indirectly requires the old workflow path.
Both public archives (144 normal and 72 helper rows each) still
validate exactly. Historical code and results remain unchanged.
The old paired binary build and full helper preflight are available
from the original freeze commit for explicit offline reproduction,
not rebuilt on each current PR. Release readiness checks the two
additional peeled tag pins, with a regression test. No live calls.

Combined candidate: 24 definitions. CLI adoption routes, current
independent holdout, transform readiness, reusable benchmark and
quota diagnosis remain until equivalent replacements are verified.

### Legacy CLI v1/v2 and paired-repair chain

Retire the six older development and runtime-readiness definitions as
one dependency group. All six match the original immutable tagged
workflow bytes exactly. The two annotated normal tags are resolved to
their peeled commits; the paired-repair tag is a direct commit. The
original runtime preparation and provenance tests require these files
at their historical relative paths, so they are verified in a temporary
archive with the original workflow files and evaluator sources. The
temporary Git object lookup uses an alternate, not the current index or
a credential-bearing checkout. No Docker, model invocation, metadata
request or new admission is executed. All 26 offline historical
admission, derivation and host archive tests passed after removal.
Exact filename references are individually pinned to avoid confusing
historical workflow names with retained v3/v5/v6 names and profile IDs.
The historical definitions, previous observations and frozen source
remain reproducible at their original tags. Current v3/v5/v6 signed
admission and independent evaluation gates are retained without
changes; no fresh adoption or quality PASS is implied.

Combined candidate: 18 definitions. Full exact-head CI is still required.

The first exact-head CI of the 18-definition candidate failed in the
historical CLI preparation contract (four platform jobs passed).
The old v2 derivation recursively archives an additional fixed upstream
commit, 6165de77c1544a7fe58fc1e675e7cb3a8ec7cc98. A full local repository
had masked the shallow-checkout dependency. Explicitly fetch and check
that object before executing the frozen chain. Reproduced missing-object
failure in a new depth-one local Git repository and verified all 26
contracts after fetching the missing object. No historical code changed.

## Reviewed operation-076 manual-route successor (#658)

The first operation comparison (run 47338634551) used the existing
google-quota-single-probe workflow with an additive manual-only,
branch-specific first-attempt job. Pin that exact successor definition.
Removing its exact additions reconstructs the byte-identical signed-numeric
predecessor, which must still pass its original verifier. No new workflow
file, relaxed trigger, credential change, historical edit, or rerun.

The [separate reference review](ci-operation-076-non-route-references.json)
pins 28 immutable observation files carrying the inherited source-attribution
policy ID and two new runner/test files reusing existing reference helpers.
Both full file bytes and matching reference lines are checked. These are
not executable consumers of the retired workflow. The historical retirement
manifest is unchanged; unreviewed references remain prohibited. New tests
reject changed route conditions, secret names, reviewed observation bytes
and manifest bytes. This review grants no new live execution authority.
