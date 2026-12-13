require_relative 'workflow_governance'
require 'tmpdir'
require 'fileutils'

W = WorkflowGovernance
def assert(condition)
  raise 'assertion failed' unless condition
end
def rejects
  yield
  raise 'expected rejection'
rescue W::Invalid
  true
end
def test(name)
  yield
  puts "PASS #{name}"
end
source = <<~YAML
  name: test
  on:
    pull_request:
    push:
      tags: [test-tag]
  jobs:
    test:
      runs-on: ubuntu-latest
      steps:
        - run: echo ok
YAML
test('invalid runner context rejected; step context accepted') do
  valid = source.sub('echo ok', 'echo ${{ runner.temp }}')
  assert(W.entry('fixture.yml', valid)['lane'] == 'historical-offline-or-packaging')
  invalid = source.sub('    runs-on: ubuntu-latest', "    runs-on: ubuntu-latest\n    env:\n      TMP: ${{ runner.temp }}")
  rejects { W.entry('fixture.yml', invalid) }
  rejects { W.entry('fixture.yml', source.sub('    runs-on: ubuntu-latest', "    runs-on: ubuntu-latest\n    if: runner.os == 'Linux'")) }
end
test('duplicate YAML key rejected') do
  rejects { W.entry('fixture.yml', source.sub('    runs-on: ubuntu-latest', "    runs-on: ubuntu-latest\n    runs-on: windows-latest")) }
end
test('mixed PR secret requires exact first-tag guard') do
  live = source.sub('      - run: echo ok', <<~YAML.chomp.lines.map { |l| '      ' + l }.join)
    - if: github.event_name == 'push' && github.ref == 'refs/tags/test-tag' && github.run_attempt == 1
      env:
        KEY: ${{ secrets.MODEL_KEY }}
      run: echo ok
  YAML
  assert(W.entry('fixture.yml', live)['lane'] == 'frozen-mixed-offline-pr-live-tag')
  rejects { W.entry('fixture.yml', live.sub(' && github.run_attempt == 1', '')) }
  rejects { W.entry('fixture.yml', live.sub("github.event_name == 'push'", "github.event_name == 'pull_request'")) }
  rejects { W.entry('fixture.yml', live.sub('tags: [test-tag]', 'branches: [main]')) }
end
test('historical verification independent of evolving HEAD and rejects tamper') do
  manifest = W.snapshot(W::ROOT)
  assert(manifest['workflows'].size == 138)
  retirements = JSON.parse(File.read(File.join(W::ROOT, W::RETIREMENTS)))
  retired = W.retired_files(manifest, retirements)
  assert(retired.size == 68)
  explicit = W.explicit_retired_files(W::ROOT, manifest)
  assert(explicit.size == 52)
  retired += explicit
  # Use a temporary checkout of the exact frozen workflow bytes and a
  # deliberately separate evolving active CI, without altering git history.
  Dir.mktmpdir do |dir|
    FileUtils.mkdir_p(File.join(dir, '.github/workflows'))
    FileUtils.mkdir_p(File.join(dir, 'docs'))
    FileUtils.cp(File.join(W::ROOT, W::EXPLICIT_RETIREMENTS), File.join(dir, W::EXPLICIT_RETIREMENTS))
    # Git object store stays read-only through an absolute git-dir reference.
    gitdir = W.git(W::ROOT, 'rev-parse', '--absolute-git-dir').strip
    File.write(File.join(dir, '.git'), "gitdir: #{gitdir}\n")
    manifest['workflows'].each do |entry|
      next if retired.include?(entry['file'])
      file = ".github/workflows/#{entry['file']}"
      ref = W::MUTABLE.include?(entry['file']) ? W::ACTIVE_FLOOR : W::BASE
      File.write(File.join(dir, file), W.git(W::ROOT, 'show', "#{ref}:#{file}"))
    end
    ci = File.join(dir, '.github/workflows/ci.yml')
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify immutable practical first-observation archives (provider-free)\n        run: python3 scripts/verify_engine07_realworld_results.py\n      - name: Validate cross-model concurrency policy"))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify historical semantic and sufficiency fixture checksums (provider-free)\n        run: |\n          sha256sum --check fixtures/evidence-sufficiency-holdout-v1.sha256\n          sha256sum --check fixtures/semantic-decidability-holdout-v5.sha256\n      - name: Validate cross-model concurrency policy"))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify consolidated historical product external information gates (provider-free)\n        run: |\n          set -euo pipefail\n          git fetch --no-tags --depth=1 origin aa0a8325ea4c3b53b38c8fe83cf3aae691a38599 a365a46d5fa948063e9ac745ad14646c23456ede 103b898cc6fe6f41b4fd30c8debdef08f9d5ec7c ddaedd491941189a4d409de9bfe149b5d79abefd\n          bash scripts/verify_product_external_archive.sh\n      - name: Validate cross-model concurrency policy"))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify historical reference runner contracts (provider-free)\n        run: |\n          set -euo pipefail\n          for suite in v1 v2 resume-v1; do\n            PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s \"evaluation/engine074-reference-$suite\" -p 'test_*.py' -v\n          done\n      - name: Validate cross-model concurrency policy"))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify historical MCP identity adoption contracts (provider-free)\n        run: |\n          set -euo pipefail\n          git fetch --no-tags --depth=1 origin 49656e83316bdfc1dfe4cc4b84b75eab264924f9\n          bash scripts/verify_mcp_identity_adoption.sh\n      - name: Validate cross-model concurrency policy"))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify frozen practical evaluation scoring (provider-free)\n        run: |\n          set -euo pipefail\n          git fetch --no-tags --depth=1 origin 107c05dc3f2ffe20ea2116db84a69e57e85a1389 7432710f61d747595cb8498aa2dea9e44d2ff7fb\n          PYTHONDONTWRITEBYTECODE=1 python3 scripts/verify_historical_realworld.py\n      - name: Validate cross-model concurrency policy"))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', "      - name: Verify frozen CLI admission chain (provider-free)\n        run: |\n          set -euo pipefail\n          git fetch --no-tags --depth=1 origin 7073471d7490c64841200ae9ddaf252317c34721 dcf95657c6d61c40ab21f921ced441085236c50c 76dde2887d5110d8606cfd449ededabe6258ed36 6165de77c1544a7fe58fc1e675e7cb3a8ec7cc98\n          PYTHONDONTWRITEBYTECODE=1 python3 scripts/verify_historical_cli_routes.py\n      - name: Validate cross-model concurrency policy"))
    provider_gate = File.read(File.join(W::ROOT, '.github/workflows/ci.yml'))[/^      - name: Verify evaluation provider failure evidence and replay \(provider-free\)\n(?:^        [^\n]*\n|^          [^\n]*\n)+/]
    assert(provider_gate && provider_gate.include?('test_evaluation_provider_evidence.py'))
    File.write(ci, File.read(ci).sub('      - name: Validate cross-model concurrency policy', provider_gate + '      - name: Validate cross-model concurrency policy'))
    original = File.read(ci)
    File.write(ci, original.sub('      - name: Format', "      - name: Extra offline check\n        run: echo ok\n      - name: Format"))
    assert(W.verify(dir, manifest, retirements: retirements).values.sum == 18)
    restored = File.join(dir, '.github/workflows', retired.first)
    File.write(restored, W.git(W::ROOT, 'show', "#{W::BASE}:.github/workflows/#{retired.first}"))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.delete(restored)
    missing = File.join(dir, '.github/workflows/cli-platform-smoke.yml')
    original_missing = File.read(missing)
    File.delete(missing)
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(missing, original_missing)
    altered_retirements = Marshal.load(Marshal.dump(retirements))
    altered_retirements['retired'][0]['sha256'] = '0' * 64
    rejects { W.verify(dir, manifest, retirements: altered_retirements) }
    altered_retirements = Marshal.load(Marshal.dump(retirements))
    altered_retirements['retired'].pop
    rejects { W.verify(dir, manifest, retirements: altered_retirements) }
    File.write(ci, original.sub('test_evaluation_provider_evidence.py', 'test_evaluation_checkpoint.py'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original.sub('cargo fmt --check', 'echo skipped'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original.lines.reject { |line| line.include?('test_evaluation_checkpoint.py') }.join)
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original.lines.reject { |line| line.include?('test_abstention_diagnostics.py') }.join)
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original.sub('      - name: Format', "      - name: Unsafe extra step\n        env:\n          ALL_KEYS: ${{ toJSON(secrets) }}\n        run: echo ok\n      - name: Format"))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original)
    duplicate = "          PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s evaluation/engine073-source-gate-v1 -p 'test_*.py' -v\n"
    assert(original.include?(duplicate + duplicate))
    dedup = original.sub(duplicate + duplicate, duplicate)
    File.write(ci, dedup)
    assert(W.verify(dir, manifest, retirements: retirements).values.sum == 18)
    File.write(ci, dedup.sub(duplicate, ''))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, dedup.sub('cargo build --locked -p reasoning-harness-cli --bin reason', 'echo skipped'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original)
    File.write(ci, original.sub('python3 scripts/verify_engine07_realworld_results.py', 'echo skipped'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original)
    File.write(ci, original.sub('sha256sum --check fixtures/semantic-decidability-holdout-v5.sha256', 'echo skipped'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original)
    File.write(ci, original.sub('bash scripts/verify_product_external_archive.sh', 'echo skipped'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original)
    File.write(ci, original.sub('bash scripts/verify_mcp_identity_adoption.sh', 'echo skipped'))
    rejects { W.verify(dir, manifest, retirements: retirements) }
    File.write(ci, original)
    historic = File.join(dir, '.github/workflows/engine074-reference-transform-v1.yml')
    File.open(historic, 'a') { |f| f.puts '# tamper' }
    rejects { W.verify(dir, manifest, retirements: retirements) }
    altered = Marshal.load(Marshal.dump(manifest))
    altered['workflows'][0]['sha256'] = '0' * 64
    rejects { W.verify(dir, altered, retirements: retirements) }
  end
end
test('frozen ledger provenance verified and altered metadata rejected') do
  manifest = W.snapshot(W::ROOT)
  retirements = JSON.parse(File.read(File.join(W::ROOT, W::RETIREMENTS)))
  assert(W.verify_frozen_ledgers(W::ROOT, manifest, retirements))
  altered = Marshal.load(Marshal.dump(retirements))
  altered['retired'].find { |r| W::FROZEN_LEDGERS.key?(r['file']) }['disposition'] = 'historical-tag-only-no-current-reference'
  rejects { W.verify_frozen_ledgers(W::ROOT, manifest, altered) }
  Dir.mktmpdir do |dir|
    gitdir = W.git(W::ROOT, 'rev-parse', '--absolute-git-dir').strip
    File.write(File.join(dir, '.git'), "gitdir: #{gitdir}\n")
    W::FROZEN_LEDGERS.each_value do |ledger|
      target = File.join(dir, ledger)
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(File.join(W::ROOT, ledger), target)
    end
    assert(W.verify_frozen_ledgers(dir, manifest, retirements))
    ledger = File.join(dir, W::FROZEN_LEDGERS.values.first)
    File.open(ledger, 'a') { |f| f.puts '# tamper' }
    rejects { W.verify_frozen_ledgers(dir, manifest, retirements) }
  end
end
test('group retirement preserves transitive ledgers and rejects unexpected references') do
  manifest = W.snapshot(W::ROOT)
  retirements = JSON.parse(File.read(File.join(W::ROOT, W::RETIREMENTS)))
  raw = File.binread(File.join(W::ROOT, W::GROUP_AUDIT))
  audit = W.group_audit(raw)
  assert(audit['workflows'].size == 57)
  assert(audit['ledgers'].size == 55)
  assert(W.verify_group_dependencies(W::ROOT, manifest, retirements))
  rejects { W.group_audit(raw + " ") }
  assert(W.unapproved_group_references(audit['ledgers'].keys, audit).empty?)
  assert(W.unapproved_group_references(['scripts/new_consumer.py'], audit) == ['scripts/new_consumer.py'])
end
test('historical explicit routes pinned and have no retained consumers') do
  manifest = W.snapshot(W::ROOT)
  assert(W.verify_explicit_dependencies(W::ROOT, manifest))
  Dir.mktmpdir do |dir|
    FileUtils.mkdir_p(File.join(dir, 'docs'))
    path = File.join(dir, W::EXPLICIT_RETIREMENTS)
    FileUtils.cp(File.join(W::ROOT, W::EXPLICIT_RETIREMENTS), path)
    assert(W.explicit_retired_files(dir, manifest).size == 52)
    File.open(path, 'a') { |f| f.puts ' ' }
    rejects { W.explicit_retired_files(dir, manifest) }
  end
end
test('engine080 reviewed archives permit exact bytes only') do
  review = W.engine080_cost_non_route_references(W::ROOT)
  assert(review.values.map(&:size).sort == [2, 7])
  Dir.mktmpdir do |dir|
    paths = [W::ENGINE080_COST_REFERENCES] + review.values.flat_map(&:keys)
    paths.each do |path|
      target = File.join(dir, path)
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(File.join(W::ROOT, path), target)
    end
    assert(W.engine080_cost_non_route_references(dir) == review)
    path = review.values.first.keys.first
    File.open(File.join(dir, path), 'a') { |f| f.puts '# tamper' }
    rejects { W.engine080_cost_non_route_references(dir) }
    FileUtils.cp(File.join(W::ROOT, path), File.join(dir, path))
    File.open(File.join(dir, W::ENGINE080_COST_REFERENCES), 'a') { |f| f.puts ' ' }
    rejects { W.engine080_cost_non_route_references(dir) }
  end
end
test('paired evaluation observations permit only pinned policy references') do
  review = W.engine080_paired_non_route_references(W::ROOT)
  assert(review.values.map(&:size) == [104])
  Dir.mktmpdir do |dir|
    paths = review.values.flat_map(&:keys)
    manifests = W::ENGINE080_PAIRED_ARCHIVES.keys.map do |id|
      "evaluation/engine080-version-paired-v1/live-observation-#{id}-groq/manifest.json"
    end
    manifests += %w[48669245155-google 48694894504-groq 48721511871-google 48721511871-groq].map { |identity| "evaluation/engine080-version-paired-v1/live-observation-#{identity}/manifest.json" }
    (paths + manifests).each do |path|
      target = File.join(dir, path)
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(File.join(W::ROOT, path), target)
    end
    assert(W.engine080_paired_non_route_references(dir) == review)
    path = paths.first
    File.open(File.join(dir, path), 'a') { |f| f.puts ' ' }
    rejects { W.engine080_paired_non_route_references(dir) }
    FileUtils.cp(File.join(W::ROOT, path), File.join(dir, path))
    File.open(File.join(dir, manifests.first), 'a') { |f| f.puts ' ' }
    rejects { W.engine080_paired_non_route_references(dir) }
  end
end
test('targeted retry only for exact provider-free pre-step cancellation') do
  sha = 'a' * 40
  run = {'headSha'=>sha, 'event'=>'pull_request', 'workflowName'=>'cli-platform-smoke',
         'status'=>'completed', 'jobs'=>[
    {'databaseId'=>1, 'status'=>'completed', 'conclusion'=>'success', 'steps'=>[]},
    {'databaseId'=>2, 'status'=>'completed', 'conclusion'=>'cancelled', 'steps'=>[]},
    {'databaseId'=>3, 'status'=>'completed', 'conclusion'=>'failure', 'steps'=>[{'conclusion'=>'failure'}]},
    {'databaseId'=>4, 'status'=>'completed', 'conclusion'=>'cancelled', 'steps'=>[{'conclusion'=>'success'}]},
    {'databaseId'=>5, 'status'=>'completed', 'conclusion'=>'skipped', 'steps'=>[]}
  ]}
  assert(W.retry_candidates(run, sha, authorized: true) == [2])
  assert(W.job_outcome(run['jobs'][2]) == 'step_failure')
  assert(W.job_outcome(run['jobs'][4]) == 'skipped')
  rejects { W.retry_candidates(run, sha, authorized: false) }
  rejects { W.retry_candidates(run, 'b'*40, authorized: true) }
  rejects { W.retry_candidates(run.merge('event'=>'push'), sha, authorized: true) }
  rejects { W.retry_candidates(run.merge('workflowName'=>'live-benchmark'), sha, authorized: true) }
  rejects { W.retry_candidates(run.merge('status'=>'in_progress'), sha, authorized: true) }
end
test('signed numeric reuses exact mutually exclusive manual route') do
  original = W.git(W::ROOT, 'show', "#{W::BASE}:.github/workflows/google-quota-single-probe.yml")
  current = File.binread(File.join(W::ROOT, '.github/workflows/google-quota-single-probe.yml'))
  successor = current.split("\n  operation-076:\n", 2).first
                     .sub("          - cli060-gemini-schema-development-v1\n", '')
                     .sub("          - cli060-product-pair-google-p04-p06-v1\n", '')
                     .sub("          - cli060-product-pair-google-next-remainder-v1\n", '')
                     .sub("          - cli060-product-pair-google-next-v1\n", '')
                     .sub("          - cli060-product-pair-google-first-remainder-v1\n", '')
                     .sub("          - cli060-product-pair-google-first-v1\n", '')
                     .sub("          - cli060-product-pair-offline-v1\n", '')
                     .sub("          - cli060-ordinary-live-groq-development-d12-v1\n", '')
                     .sub("          - cli060-ordinary-live-groq-development-remainder-v1\n", '')
                     .sub("          - cli060-ordinary-live-groq-development-v1\n", '')
                     .sub("          - cli060-ordinary-live-groq-negative-recovery\n", '')
                     .sub("          - cli060-ordinary-live-groq-free-confirmed\n", '')
                     .sub("          - cli060-ordinary-live-smoke-v1-retry\n", '')
                     .sub("          - cli060-ordinary-live-smoke-v1\n", '')
                     .sub("          - engine080-version-paired-translation-final\n", '')
                     .sub("          - engine080-version-paired-groq-recovery\n", '')
                     .sub("          - engine080-version-paired-groq-resume\n", '')
                     .sub("          - engine080-version-paired\n", '')
                     .sub("          - existing-sufficiency-080-audited-groq120b\n", '')
                     .sub("          - existing-sufficiency-080-causal-groq120b-strict\n", '')
                     .sub("          - existing-sufficiency-080-causal-groq120b\n", '')
                     .sub("          - existing-sufficiency-080-causal-flash36\n", '')
                     .sub("          - existing-sufficiency-080-causal-generate-probe\n", '')
                     .sub("          - existing-sufficiency-080-causal-flash38\n", '')
                     .sub("          - existing-sufficiency-080-causal-hydrogen\n", '')
                     .sub("          - existing-sufficiency-080-causal\n", '')
                     .sub("          - existing-sufficiency-080-audited-recovery\n", '')
                     .sub("          - existing-sufficiency-080-audited-remainder\n", '')
                     .sub("          - existing-sufficiency-080-audited\n", '')
                     .sub("          - existing-sufficiency-080-complex\n", '')
                     .sub("          - existing-sufficiency-080-expanded\n", '')
                     .sub("          - existing-sufficiency-080-v2\n", '')
                     .sub("          - existing-sufficiency-080-remainder\n", '')
                     .sub("          - existing-sufficiency-080\n", '')
                     .sub("          - scoped-feasibility-080-v3\n", '')
                     .sub("          - scoped-feasibility-080-v2\n", '')
                     .sub("          - scoped-feasibility-080\n", '')
                     .sub("          - operation-076-captured-fresh-v1-remainder\n", '')
                     .sub("          - operation-076-captured-fresh-v1-continue\n", '')
                     .sub("          - operation-076-captured-fresh-v1\n", '')
                     .sub("          - operation-076-captured-degeneration-diagnostic\n", '')
                     .sub("          - operation-076-captured-budget-v2\n", '')
                     .sub("          - operation-076-captured-budget-v1\n", '')
                     .sub("          - operation-076-budget-v2-resume\n", '')
                     .sub("          - operation-076-budget-v2\n", '')
                     .sub("          - operation-076-budget\n", '')
                     .sub("          - operation-076-assessment\n", '')
                     .sub("          - operation-076\n", '')
                     .sub("    if: inputs.target == 'both' || inputs.target == 'gemini' || inputs.target == 'gemma'",
                          "    if: inputs.target != 'signed-numeric-075'")
  assert(W.verify_signed_numeric_route(original, successor))
  rejects { W.verify_signed_numeric_route(original, successor.sub("inputs.target != 'signed-numeric-075'", 'true')) }
  rejects { W.verify_signed_numeric_route(original, successor.sub("github.run_attempt == '1'", 'true')) }
end
test('operation 076 accepts exact successor and rejects credential or route drift') do
  original = W.git(W::ROOT, 'show', "#{W::BASE}:.github/workflows/google-quota-single-probe.yml")
  active = File.binread(File.join(W::ROOT, '.github/workflows/google-quota-single-probe.yml'))
  current = File.binread(File.join(W::ROOT, 'evaluation/engine080-scoped-feasibility-v1/frozen-workflow.txt'))
  scoped_v2 = current.split("\n  scoped-feasibility-080-v3:\n", 2).first.sub("          - scoped-feasibility-080-v3\n", '')
  scoped_v1 = scoped_v2.split("\n  scoped-feasibility-080-v2:\n", 2).first.sub("          - scoped-feasibility-080-v2\n", '')
  remainder = scoped_v1.split("\n  scoped-feasibility-080:\n", 2).first.sub("          - scoped-feasibility-080\n", '')
  continuation = remainder.split("\n  operation-076-captured-fresh-v1-remainder:\n", 2).first.sub("          - operation-076-captured-fresh-v1-remainder\n", '')
  fresh = continuation.split("\n  operation-076-captured-fresh-v1-continue:\n", 2).first.sub("          - operation-076-captured-fresh-v1-continue\n", '')
  degeneration = fresh.split("\n  operation-076-captured-fresh-v1:\n", 2).first.sub("          - operation-076-captured-fresh-v1\n", '')
  captured_v2 = degeneration.split("\n  operation-076-captured-degeneration-diagnostic:\n", 2).first.sub("          - operation-076-captured-degeneration-diagnostic\n", '')
  captured_v1 = captured_v2.split("\n  operation-076-captured-budget-v2:\n", 2).first.sub("          - operation-076-captured-budget-v2\n", '')
  resume = captured_v1.split("\n  operation-076-captured-budget-v1:\n", 2).first.sub("          - operation-076-captured-budget-v1\n", '')
  budget_v2 = resume.split("\n  operation-076-budget-v2-resume:\n", 2).first.sub("          - operation-076-budget-v2-resume\n", '')
  budget = budget_v2.split("\n  operation-076-budget-v2:\n", 2).first.sub("          - operation-076-budget-v2\n", '')
  assessment = budget.split("\n  operation-076-budget:\n", 2).first.sub("          - operation-076-budget\n", '')
  predecessor = assessment.split("\n  operation-076-assessment:\n", 2).first.sub("          - operation-076-assessment\n", '')
  assert(W.verify_operation_076_route(original, predecessor))
  assert(W.verify_google_manual_route(original, predecessor))
  assert(W.verify_operation_076_assessment_route(original, assessment))
  assert(W.verify_google_manual_route(original, assessment))
  assert(W.verify_operation_076_budget_route(original, budget))
  assert(W.verify_google_manual_route(original, budget))
  assert(W.verify_operation_076_budget_v2_route(original, budget_v2))
  assert(W.verify_google_manual_route(original, budget_v2))
  assert(W.verify_operation_076_budget_v2_resume_route(original, resume))
  assert(W.verify_google_manual_route(original, resume))
  assert(W.verify_operation_076_captured_budget_route(original, captured_v1))
  assert(W.verify_google_manual_route(original, captured_v1))
  assert(W.verify_operation_076_captured_budget_v2_route(original, captured_v2))
  assert(W.verify_google_manual_route(original, captured_v2))
  assert(W.verify_operation_076_degeneration_route(original, degeneration))
  assert(W.verify_google_manual_route(original, fresh))
  assert(W.verify_google_manual_route(original, continuation))
  assert(W.verify_google_manual_route(original, remainder))
  assert(W.verify_google_manual_route(original, active))
  schema_dev_predecessor = active.split("\n\n  cli060-gemini-schema-development-v1:\n", 2).first.sub("          - cli060-gemini-schema-development-v1\n", '')
  assert(W.verify_google_manual_route(original, schema_dev_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-gemini-schema-development-v1' &&", "true &&")) }
  google_p04_p06_predecessor = schema_dev_predecessor.split("\n\n  cli060-product-pair-google-p04-p06-v1:\n", 2).first.sub("          - cli060-product-pair-google-p04-p06-v1\n", '')
  assert(W.verify_google_manual_route(original, google_p04_p06_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-product-pair-google-p04-p06-v1' &&", "true &&")) }
  google_next_remainder_predecessor = google_p04_p06_predecessor.split("\n\n  cli060-product-pair-google-next-remainder-v1:\n", 2).first.sub("          - cli060-product-pair-google-next-remainder-v1\n", '')
  assert(W.verify_google_manual_route(original, google_next_remainder_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-product-pair-google-next-remainder-v1' &&", "true &&")) }
  google_next_predecessor = google_next_remainder_predecessor.split("\n\n  cli060-product-pair-google-next-v1:\n", 2).first.sub("          - cli060-product-pair-google-next-v1\n", '')
  assert(W.verify_google_manual_route(original, google_next_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-product-pair-google-next-v1' &&", "true &&")) }
  google_remainder_predecessor = google_next_predecessor.split("\n\n  cli060-product-pair-google-first-remainder-v1:\n", 2).first.sub("          - cli060-product-pair-google-first-remainder-v1\n", '')
  assert(W.verify_google_manual_route(original, google_remainder_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-product-pair-google-first-remainder-v1' &&", "true &&")) }
  google_pair_predecessor = google_remainder_predecessor.split("\n\n  cli060-product-pair-google-first-v1:\n", 2).first.sub("          - cli060-product-pair-google-first-v1\n", '')
  assert(W.verify_google_manual_route(original, google_pair_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-product-pair-google-first-v1' &&", "true &&")) }
  pair_predecessor = google_pair_predecessor.split("\n\n  cli060-product-pair-offline-v1:\n", 2).first.sub("          - cli060-product-pair-offline-v1\n", '')
  assert(W.verify_google_manual_route(original, pair_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-product-pair-offline-v1' &&", "true &&")) }
  d12_predecessor = pair_predecessor.split("\n\n  cli060-ordinary-live-groq-development-d12-v1:\n", 2).first.sub("          - cli060-ordinary-live-groq-development-d12-v1\n", '')
  assert(W.verify_google_manual_route(original, d12_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-groq-development-d12-v1' &&", "true &&")) }
  remainder_predecessor = d12_predecessor.split("\n\n  cli060-ordinary-live-groq-development-remainder-v1:\n", 2).first.sub("          - cli060-ordinary-live-groq-development-remainder-v1\n", '')
  assert(W.verify_google_manual_route(original, remainder_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-groq-development-remainder-v1' &&", "true &&")) }
  development_predecessor = remainder_predecessor.split("\n\n  cli060-ordinary-live-groq-development-v1:\n", 2).first.sub("          - cli060-ordinary-live-groq-development-v1\n", '')
  assert(W.verify_google_manual_route(original, development_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-groq-development-v1' &&", "true &&")) }
  negative_predecessor = development_predecessor.split("\n\n  cli060-ordinary-live-groq-negative-recovery:\n", 2).first.sub("          - cli060-ordinary-live-groq-negative-recovery\n", '')
  assert(W.verify_google_manual_route(original, negative_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-groq-negative-recovery' &&", "true &&")) }
  groq_predecessor = negative_predecessor.split("\n\n  cli060-ordinary-live-groq-free-confirmed:\n", 2).first.sub("          - cli060-ordinary-live-groq-free-confirmed\n", '')
  assert(W.verify_google_manual_route(original, groq_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-groq-free-confirmed' &&", "true &&")) }
  retry_predecessor = groq_predecessor.split("\n\n  cli060-ordinary-live-smoke-v1-retry:\n", 2).first.sub("          - cli060-ordinary-live-smoke-v1-retry\n", '')
  assert(W.verify_google_manual_route(original, retry_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-smoke-v1-retry' &&", "true &&")) }
  smoke_predecessor = retry_predecessor.split("\n\n  cli060-ordinary-live-smoke-v1:\n", 2).first.sub("          - cli060-ordinary-live-smoke-v1\n", '')
  assert(W.verify_google_manual_route(original, smoke_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'cli060-ordinary-live-smoke-v1' &&", "true &&")) }
  final_predecessor = smoke_predecessor.split("\n  engine080-version-paired-translation-final:\n", 2).first.sub("          - engine080-version-paired-translation-final\n", '')
  assert(W.verify_google_manual_route(original, final_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'engine080-version-paired-translation-final' &&", "true &&")) }
  recovery_predecessor = final_predecessor.split("\n  engine080-version-paired-groq-recovery:\n", 2).first.sub("          - engine080-version-paired-groq-recovery\n", '')
  assert(W.verify_google_manual_route(original, recovery_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'engine080-version-paired-groq-recovery' &&", "true &&")) }
  resume_predecessor = recovery_predecessor.split("\n  engine080-version-paired-groq-resume:\n", 2).first.sub("          - engine080-version-paired-groq-resume\n", '')
  assert(W.verify_google_manual_route(original, resume_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'engine080-version-paired-groq-resume' &&", "true &&")) }
  paired_predecessor = resume_predecessor.split("\n  engine080-version-paired:\n", 2).first.sub("          - engine080-version-paired\n", '')
  assert(W.verify_google_manual_route(original, paired_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'engine080-version-paired' &&", "true &&")) }
  audited_groq_predecessor = paired_predecessor.split("\n  existing-sufficiency-080-audited-groq120b:\n", 2).first.sub("          - existing-sufficiency-080-audited-groq120b\n", '')
  assert(W.verify_google_manual_route(original, audited_groq_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-audited-groq120b' &&", "true &&")) }
  strict_predecessor = audited_groq_predecessor.split("\n  existing-sufficiency-080-causal-groq120b-strict:\n", 2).first.sub("          - existing-sufficiency-080-causal-groq120b-strict\n", '')
  assert(W.verify_google_manual_route(original, strict_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal-groq120b-strict' &&", "true &&")) }
  groq_predecessor = strict_predecessor.split("\n  existing-sufficiency-080-causal-groq120b:\n", 2).first.sub("          - existing-sufficiency-080-causal-groq120b\n", '')
  assert(W.verify_google_manual_route(original, groq_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal-groq120b' &&", "true &&")) }
  flash36_predecessor = groq_predecessor.split("\n  existing-sufficiency-080-causal-flash36:\n", 2).first.sub("          - existing-sufficiency-080-causal-flash36\n", '')
  assert(W.verify_google_manual_route(original, flash36_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal-flash36' &&", "true &&")) }
  probe_predecessor = flash36_predecessor.split("\n  existing-sufficiency-080-causal-generate-probe:\n", 2).first.sub("          - existing-sufficiency-080-causal-generate-probe\n", '')
  assert(W.verify_google_manual_route(original, probe_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal-generate-probe' &&", "true &&")) }
  flash38_predecessor = probe_predecessor.split("\n  existing-sufficiency-080-causal-flash38:\n", 2).first.sub("          - existing-sufficiency-080-causal-flash38\n", '')
  assert(W.verify_google_manual_route(original, flash38_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal-flash38' &&", "true &&")) }
  hydrogen_predecessor = flash38_predecessor.split("\n  existing-sufficiency-080-causal-hydrogen:\n", 2).first.sub("          - existing-sufficiency-080-causal-hydrogen\n", '')
  assert(W.verify_google_manual_route(original, hydrogen_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal-hydrogen' &&", "true &&")) }
  causal_predecessor = hydrogen_predecessor.split("\n  existing-sufficiency-080-causal:\n", 2).first.sub("          - existing-sufficiency-080-causal\n", '')
  assert(W.verify_google_manual_route(original, causal_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-causal' &&", "true &&")) }
  recovery_predecessor = causal_predecessor.split("\n  existing-sufficiency-080-audited-recovery:\n", 2).first.sub("          - existing-sufficiency-080-audited-recovery\n", '')
  assert(W.verify_google_manual_route(original, recovery_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-audited-recovery' &&", "true &&")) }
  remainder_predecessor = recovery_predecessor.split("\n  existing-sufficiency-080-audited-remainder:\n", 2).first.sub("          - existing-sufficiency-080-audited-remainder\n", '')
  assert(W.verify_google_manual_route(original, remainder_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-audited-remainder' &&", "true &&")) }
  audited_predecessor = remainder_predecessor.split("\n  existing-sufficiency-080-audited:\n", 2).first.sub("          - existing-sufficiency-080-audited\n", '')
  assert(W.verify_google_manual_route(original, audited_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-audited' &&", "true &&")) }
  complex_predecessor = audited_predecessor.split("\n  existing-sufficiency-080-complex:\n", 2).first.sub("          - existing-sufficiency-080-complex\n", '')
  assert(W.verify_google_manual_route(original, complex_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-complex' &&", "true &&")) }
  expanded_predecessor = complex_predecessor.split("\n  existing-sufficiency-080-expanded:\n", 2).first.sub("          - existing-sufficiency-080-expanded\n", '')
  assert(W.verify_google_manual_route(original, expanded_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-expanded' &&", "true &&")) }
  revised_predecessor = expanded_predecessor.split("\n  existing-sufficiency-080-v2:\n", 2).first.sub("          - existing-sufficiency-080-v2\n", '')
  assert(W.verify_google_manual_route(original, revised_predecessor))
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-v2' &&", "true &&")) }
  first = revised_predecessor.split("\n  existing-sufficiency-080-remainder:\n", 2).first.sub("          - existing-sufficiency-080-remainder\n", '')
  assert(W.verify_google_manual_route(original, first))
  assert(first.split("\n  existing-sufficiency-080:\n", 2).first.sub("          - existing-sufficiency-080\n", '') == remainder)
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080-remainder' &&", "true &&")) }
  rejects { W.verify_google_manual_route(original, active.sub("inputs.target == 'existing-sufficiency-080' &&", "true &&")) }
  assert(W.verify_google_manual_route(original, scoped_v1))
  assert(W.verify_google_manual_route(original, scoped_v2))
  assert(W.verify_google_manual_route(original, current))
  rejects { W.verify_signed_numeric_route(original, current) }
  [
    ["inputs.target == 'scoped-feasibility-080-v3' &&", "true &&"],
    ['live.py --version 3 --binary','live.py --version 2 --binary'],
    ["inputs.target == 'scoped-feasibility-080-v2' &&", "true &&"],
    ['live.py --version 2 --binary','live.py --version 1 --binary'],
    ["inputs.target == 'scoped-feasibility-080' &&", "true &&"],
    ['--offline "$RUNNER_TEMP/scoped-feasibility-offline"', '--offline "$RUNNER_TEMP/other"'],
    ["inputs.target == 'operation-076' &&", "true &&"],
    ["inputs.target == 'operation-076-assessment' &&", "true &&"],
    ["inputs.target == 'operation-076-budget' &&", "true &&"],
    ["inputs.target == 'operation-076-budget-v2' &&", "true &&"],
    ["inputs.target == 'operation-076-budget-v2-resume' &&", "true &&"],
    ["inputs.target == 'operation-076-captured-budget-v1' &&", "true &&"],
    ["inputs.target == 'operation-076-captured-budget-v2' &&", "true &&"],
    ["inputs.target == 'operation-076-captured-degeneration-diagnostic' &&", "true &&"],
    ["inputs.target == 'operation-076-captured-fresh-v1' &&", "true &&"],
    ["inputs.target == 'operation-076-captured-fresh-v1-continue' &&", "true &&"],
    ["inputs.target == 'operation-076-captured-fresh-v1-remainder' &&", "true &&"],
    ['run: python3 evaluation/engine076-captured-degeneration-diagnostic/diagnostic.py live', 'run: echo bypass'],
    ['run: python3 evaluation/engine076-captured-budget-l3-v2/captured_live_v2.py', 'run: echo bypass'],
    ['run: python3 evaluation/engine076-captured-budget-l3-v1/captured_live.py', 'run: echo bypass'],
    ['run: python3 evaluation/engine076-budget-l3-v2-resume/resume_live.py', 'run: echo bypass'],
    ['run: python3 evaluation/engine076-budget-l3-v2/live_next.py', 'run: echo bypass'],
    ['run: python3 evaluation/engine076-budget-l3-v1/live.py', 'run: echo bypass'],
    ['run: python3 evaluation/engine076-operation-transform-v1/run.py live', 'run: echo bypass'],
    ["github.run_attempt == '1'", "true"],
    ["refs/heads/fix/658-engine076-target-completeness", "refs/heads/main"],
    ["inputs.target == 'both' || inputs.target == 'gemini' || inputs.target == 'gemma'", "true"],
    ['ENGINE076_OPERATION_L3_ADMISSION_JSON', 'UNREVIEWED_KEY'],
    ['timeout-minutes: 80', 'timeout-minutes: 100'],
    ['run: python3 evaluation/engine076-operation-l3-v1/run.py live', 'run: echo bypass'],
    ['workflow_dispatch:', 'push:']
  ].each do |before, after|
    changed = current.sub(before, after)
    assert(changed != current)
    rejects { W.verify_google_manual_route(original, changed) }
  end
end
test('operation 076 non-route references pinned without broad exemptions') do
  reviewed = W.operation_076_non_route_references(W::ROOT)
  assert(reviewed.values.map(&:size).sort == [2, 33])
  Dir.mktmpdir do |dir|
    paths = [W::OPERATION_076_REFERENCES] + reviewed.values.flat_map(&:keys)
    paths.each do |path|
      target = File.join(dir, path)
      FileUtils.mkdir_p(File.dirname(target))
      FileUtils.cp(File.join(W::ROOT, path), target)
    end
    assert(W.operation_076_non_route_references(dir) == reviewed)
    path = reviewed.values.find { |files| files.size == 33 }.keys.first
    File.open(File.join(dir, path), 'a') { |f| f.puts ' ' }
    rejects { W.operation_076_non_route_references(dir) }
    FileUtils.cp(File.join(W::ROOT, path), File.join(dir, path))
    File.open(File.join(dir, W::OPERATION_076_REFERENCES), 'a') { |f| f.puts ' ' }
    rejects { W.operation_076_non_route_references(dir) }
  end
end
test('active Engine 0.8.0 coordinate retains strict package gate') do
  original, = W.parse(W.git(W::ROOT, 'show', "#{W::ACTIVE_FLOOR}:.github/workflows/fresh-install-acceptance.yml"))
  updated, = W.parse(File.binread(File.join(W::ROOT, '.github/workflows/fresh-install-acceptance.yml')))
  a = original['jobs']['package-candidate']['steps'].find { |step| step['name'] == 'Assert release coordinate boundary' }
  b = updated['jobs']['package-candidate']['steps'].find { |step| step['name'] == 'Assert release coordinate boundary' }
  reviewed = W.reviewed_gate_step('fresh-install-acceptance.yml', 'package-candidate', a)
  assert(reviewed == b)
  assert(reviewed['run'].include?('test "$ENGINE_VERSION" = "0.8.0"'))
  assert(reviewed != b.merge('run' => b['run'].sub('test "$ENGINE_VERSION" = "0.8.0"', 'true')))
  assert(W.reviewed_gate_step('fresh-install-acceptance.yml', 'other-job', a) == a)
  rejects { W.reviewed_gate_step('fresh-install-acceptance.yml', 'package-candidate', a.merge('run' => a['run'].sub('test "$ENGINE_VERSION" = "0.7.4"', 'true'))) }
end
puts '13 workflow governance tests passed'
