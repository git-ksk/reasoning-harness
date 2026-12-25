# Public copies of archival evaluation evidence

The [public-copy manifest](public-evidence-redaction.json) lists archival files
whose machine-specific home-directory prefix was replaced with `~/`. Python
helpers expand that prefix on the running machine. The remaining path segments
describe the original directory layout; historical input artifacts are still
required to replay those helpers.

The original review decisions, measurements, historical digests, and signature
references have not been regenerated. In historical manifests, receipts, and
plans, an original digest may therefore differ from the bytes served on the
current branch. For a file listed in the public-copy manifest, use
`public_copy_sha256` to verify the published copy. `original_sha256`
identifies the corresponding pre-redaction bytes. Do not treat a public copy
as the original input to a byte-for-byte or signature verification. This
redaction is not a new evaluation run.

The workflow governance check also pins the exact public copies of the
archived non-route references that contained these paths. The original
reference digests and the retired workflow policies remain unchanged.

For future evidence, use repository-relative paths or a home-directory
placeholder in the public output; keep necessary machine-local originals
outside the public copy.
