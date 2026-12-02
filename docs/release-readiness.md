# Engine 0.7.5 read-only readiness evidence (#645)

From a checkout with the candidate and frozen Git objects available and
read-only access through the authenticated GitHub CLI:

```sh
python3 scripts/release_readiness.py --pr 643 --sha 638be804c8780cd7a93f1bcbac18432152495c8f
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_release_readiness.py -v
```

This first slice is intentionally scoped to Engine 0.7.5, not a general
release authority. The required exact PR checks are pinned to the 19 job
names in the observed #642 candidate. Runtime scope is limited to that
candidate's exact source-attribution correction and the expected version
only Cargo delta; changes to the correction, required job set or scope
need reviewed policy updates. No pre-existing evaluation/fixture changes
are allowed. The tool checks candidate Git objects rather than the working
tree. It does not claim all historical remote tags or published assets have
been audited by this command.

The tool queries GitHub read-only: exact PR, repository, base, head,
workflow path, event and branch, latest matching run, required job identities
and completion, milestone issues and independent issue states. Incomplete
inventories fail closed. Cancelled, skipped, missing or wrong-SHA evidence
is HOLD. Executed workflow failure is FAIL. An earlier successful run does
not override a newer failure. If the PR is merged, verify the merge tree
equals the tested head, main ancestry and exact post-merge normal CI.
An integrated changed tree needs new acceptance rather than using old
green checks.

The result never grants publication authorization. It deliberately retains
HOLD for independently reviewed L3 evidence and explicit publication
authority; issue closure alone is not proof of either. #531/#620 are
reported separately; independent/CLI adoption is not promoted by an
Engine source release. Release decision, frozen tag/asset verification,
and CLI package-specific checks remain separately reviewed under the
existing policy. No live provider calls, credentials printed, GitHub
mutations, retries, version edits, tag creation or automatic publication.

Actual read-only rehearsal on PR #643, exact head 638be804: five workflow
runs and all 19 required jobs PASS; exact runtime scope and existing archive
path preservation PASS. Version remains 0.7.4; milestone, L3, merged source
and publication decision HOLD. Overall HOLD. The eleven unit tests
exercise exact identity, stale success, missing/duplicate/skipped jobs,
cancellation, incomplete results, unexpected runtime/fixture modifications
and aggregation precedence. Offline CI runs tests only, not authenticated
GitHub queries. No new workflow.

### Exact remote release source and reviewed tag checks

The read-only successor also verifies the released baseline and the pinned
CI freeze tags, plus trigger tags in the candidate retirement manifest,
against remote tag commit identities (peeled annotated tags). This is a
bounded reviewed set, not a full historical tag inventory. Missing evidence
is HOLD; changed pinned commits are FAIL. Post-merge source must now be
the exact current remote main head in addition to matching the tested tree
and local ancestry. An exact required job failure is FAIL even under an
inconsistent success envelope. The reviewed 19-job PR floor stays fixed
until the final #641 configuration is accepted; this cannot automatically
reduce required coverage. Explicit L3 review and publication remain separate.
