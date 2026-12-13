#!/usr/bin/env ruby
# Standard-library-only, offline inventory and narrowly scoped preflight.
require 'yaml'
require 'json'
require 'digest'
require 'open3'

module WorkflowGovernance
  ROOT = File.expand_path('..', __dir__)
  BASE = '40491cf7c0d24bd64cabf2748d3efee09c7a1c6c'
  # Active gate floor includes the separately accepted #632 and #633 checks.
  ACTIVE_FLOOR = 'ea8644d52b5f3430ba5e8288b6a1ce5b840ecd94'
  MANIFEST = 'docs/ci-workflow-inventory.json'
  RETIREMENTS = 'docs/ci-workflow-retirements.json'
  EXPLICIT_RETIREMENTS = 'docs/ci-historical-explicit-route-retirements.json'
  EXPLICIT_RETIREMENTS_SHA256 = '118bf702109ec92c8c464788aed1036f8abfaeb8b3d6c08571fc687253ec3de3'
  # Reviewed retirement slices only. Expanding this set requires
  # a dependency review and a separately reviewed policy change.
  GROUP_AUDIT = "docs/ci-workflow-retirement-dependencies.json"
  GROUP_AUDIT_SHA256 = "7f9dee283e249b3706c82982cb2f9dd3d7a89b0a515309ef414cd5aabb275929"
  GROUP_PINS = {
    'engine-0.6-evidence-relevance-calibration-v1-live.yml' => '6c7551ecb9abffca5e42efc852cd4222995d9cc5',
    'engine-0.6-evidence-relevance-holdout-v1-live.yml' => '5fda8675e642ee98de57e2c4d69e34a5622fa485',
    'engine-0.6-evidence-relevance-calibration-v10-live.yml' => '2acaf526823add813c07d96d0c258a39d864c20c',
    'engine-0.6-evidence-relevance-calibration-v11-live.yml' => '6eebdd4c90cbb646cb67b06b0345a3c9a51d2208',
    'engine-0.6-evidence-relevance-calibration-v12-live.yml' => '9534ae382640c154790abf1cc07c57d1065519b6',
    'engine-0.6-evidence-relevance-calibration-v13-live.yml' => 'dc8ed61031a28bc156d4fa34dac0e2a9f87115fe',
    'engine-0.6-evidence-relevance-calibration-v14-live.yml' => '1b29ad7bf752e38070a44d58fbc0300d041bbbc2',
    'engine-0.6-evidence-relevance-calibration-v15-live.yml' => '80aba233aa375fa88d4515d68c586f9f0c5f02bb',
    'engine-0.6-evidence-relevance-calibration-v16-live.yml' => '98cc85d495d7e9dba49389f5cf15505088609fa4',
    'engine-0.6-evidence-relevance-calibration-v17-live.yml' => '9647e70125b97dd77b1c4742004889c23fd10d58',
    'engine-0.6-evidence-relevance-calibration-v18-live.yml' => '8abb0f9b8d9b7e8a6859e6c791e7e600cdd54e9c',
    'engine-0.6-evidence-relevance-calibration-v19-live.yml' => '471bc11a83ba36dbaf5cb69a5fa4550b0e35b578',
    'engine-0.6-evidence-relevance-calibration-v2-live.yml' => 'e7ffdbe27572d7113410b5f5187a84570d3dd4a4',
    'engine-0.6-evidence-relevance-calibration-v20-live.yml' => 'e9ca7cce6a60c9b69129375aeea62a60cc3b127f',
    'engine-0.6-evidence-relevance-calibration-v21-live.yml' => '061aa323a2d5037511546a2eba4117292fa9cf4f',
    'engine-0.6-evidence-relevance-calibration-v22-live.yml' => '2e0268dc0fb565dab35d591e831aa5170ad75601',
    'engine-0.6-evidence-relevance-calibration-v23-live.yml' => '0871169303d20c464b0454dbe0a150d2fef0ec43',
    'engine-0.6-evidence-relevance-calibration-v3-live.yml' => '53402a19eb979b53c7ddaa80afceffcdfbee8fbe',
    'engine-0.6-evidence-relevance-calibration-v4-live.yml' => '8537220b8d9226890f35dab0f7bf63d1a280ac22',
    'engine-0.6-evidence-relevance-calibration-v5-live.yml' => 'a6cdb5f6a6c67e7f1c7a0f514e649a461b2c0030',
    'engine-0.6-evidence-relevance-calibration-v6-live.yml' => 'c4c16dd4968b9418f0105fa42bf11895ef26bb1b',
    'engine-0.6-evidence-relevance-calibration-v7-live.yml' => '965582b244630200e5a01632eab2312e5fc0214c',
    'engine-0.6-evidence-relevance-calibration-v8-live.yml' => '5929fdbaffea4ec519c87025cedd38b170eb91ca',
    'engine-0.6-evidence-relevance-calibration-v9-live.yml' => '79089d0f1981207e47055fede9b342a60cb6f9a7',
    'engine-0.6-evidence-relevance-google-model-diagnostic-v1.yml' => 'bbc97cea0046d3d392340d886618b74542228361',
    'engine-0.6-evidence-relevance-google-recovery-diagnostic-v1.yml' => '9a3e5450058260e0bf01e85c3fda33ee087290e2',
    'engine-0.6-evidence-relevance-holdout-v10-live.yml' => '4aa3aac37ea1a4110e4bf69b498661bc3599a36a',
    'engine-0.6-evidence-relevance-holdout-v11-live.yml' => '4343e7939e964e91d466a0788358733d629e92f2',
    'engine-0.6-evidence-relevance-holdout-v12-live.yml' => '78c6894e871d9aa4dd79aef0a30c95647c075c4d',
    'engine-0.6-evidence-relevance-holdout-v2-live.yml' => 'c38b5f7dbfcf8c01dcaa6f6cd7341e43d3b87325',
    'engine-0.6-evidence-relevance-holdout-v3-live.yml' => '7d8d0cb5bb665f7fd26e147f3140076e63c38409',
    'engine-0.6-evidence-relevance-holdout-v4-live.yml' => '4e60db418175be36f1e910f52be88c4cb3b34830',
    'engine-0.6-evidence-relevance-holdout-v5-live.yml' => '270c1907103c8ef85fa72875b47ff883feec9a86',
    'engine-0.6-evidence-relevance-holdout-v6-live.yml' => 'a8782eefd2609385ed7e598552aced05ddee0660',
    'engine-0.6-evidence-relevance-holdout-v7-live.yml' => '962709535a09de80246e2f9e7e626f508bf18230',
    'engine-0.6-evidence-relevance-holdout-v8-live.yml' => '867b7a90b4911c09c1397e2d15642b3dc9895022',
    'engine-0.6-evidence-relevance-holdout-v9-live.yml' => '1b50e5c54cdff4bd850bb0b1c58cfc66ce46d8bf',
    'engine-0.6-evidence-relevance-identity-ambiguity-diagnostic-v1.yml' => '18a226e5ab0b7d022c587a6c4ee7e57b1c154bb1',
    'engine-0.6-evidence-relevance-successor-v10-development-v2.yml' => '44796d470fdbb359ea1356dad121aa9417a98cb7',
    'engine-0.6-evidence-relevance-successor-v10-development-v3.yml' => 'd25d2a2d3828f85f198568e312f59fc8b55ff5e0',
    'engine-0.6-evidence-relevance-successor-v10-development-v4.yml' => 'd9a5bd49d3c6f3ee5e79f9ba6704f0dc502a00c0',
    'engine-0.6-evidence-relevance-successor-v10-development.yml' => '7c21f3e3d207da72027924114009795b7508e167',
    'engine-0.6-evidence-relevance-successor-v11-development-v2.yml' => 'db38a7eb525a07208bfeb467cfa4d9d8a8a59f51',
    'engine-0.6-evidence-relevance-successor-v11-development.yml' => 'b97bf46f5e0badf434e5fccd8e3581fc8e77450f',
    'engine-0.6-evidence-relevance-v13-groq-postmortem-v1.yml' => '69c0d7207fc2b806cceff522d8c26595ee1d1e81',
    'engine-0.6-google-attempt-telemetry-diagnostic-v1.yml' => 'a483bb09ae006b05dd1f56807f54c643c181575a',
    'engine-0.6-google-full-requalification-v1.yml' => '81f141b95de7c50cb1921209719d63aed75122a1',
    'engine-0.6-source-attribution-development-v1.yml' => 'afe0b4c0a68e43586c85ec8a1c1416a2cc5b2bba',
    'engine-0.6-source-attribution-development-v2.yml' => '5ac14bea939804b2869f1815185dd78a0ad4bad0',
    'engine-0.6-source-attribution-development-v3.yml' => '186ac629da0e0fe967895d7b9c33caad45677d3c',
    'engine-0.6-source-attribution-development-v4.yml' => 'd98c0ebb43c8193b9039474b50831565143cc2f2',
    'engine-0.6-source-attribution-development-v5.yml' => '03cc85f6f9cca45e00f07c4f71d4f1f74a8369a0',
    'engine-0.6-source-attribution-development-v6.yml' => '2287594cce8c0885e14987a4660b6bbc7f664819',
    'engine-0.6-source-attribution-holdout-v1.yml' => '96340c7677a2b33bd524cf1a3981b9a0cd3944be',
    'engine-0.6-source-attribution-holdout-v2.yml' => 'bb8d43616ee60370c099db6dda35f9a7f6d209f4',
    'issue-248-finalization-e2e-v2-live.yml' => 'd5b4d8307943a04c55ddbc65df835d345830ccf9',
    'planner-reliability-v1-live.yml' => 'ce0842dd6e6f27a2004659cc9f2a47483f8cd4b5'
  }.freeze
  RETIREMENT_PINS = {
    'engine-0.6-evidence-need-calibration-v1-live.yml' => '8b49adf731f3fe3290b3e904d56b8216954288d9',
    'engine-0.6-evidence-need-calibration-v2-live.yml' => 'e4f57c347ef8bfc9c15d6dc19dcf7f88e70337d5',
    'engine-0.6-evidence-need-calibration-v3-live.yml' => '34494f498b2be6534fe01627de64486c86604965',
    'engine-0.6-evidence-need-holdout-v1-live.yml' => '1200a4faac7170b05cc5cfbf3f7c8e3cdba63ce5',
    'engine-0.6-source-attribution-mistral-smoke.yml' => 'c5de91b337c2486c74c93c934d152d6c2a84cf1a',
    'action-materialization-v1-live.yml' => '75d61b891ebd13f7ba43b3e4351baadf38bebb40',
    'action-materialization-v2-live.yml' => '5a99912ffd6cd90afc71664cabadbe5f8727e2e2',
    'action-materialization-v3-live.yml' => '34eada58093d8e4086849a6d8c3ac08882be8448',
    'engine-0.5-final-v1-live.yml' => '7ce08128754c7d0f9f8ac783625518bf8601d7b5',
    'engine-0.5-final-v2-live.yml' => '9f816536bc948fd278fd3d2bcbb837e9649b5edb',
    'engine-0.5-final-v3-live.yml' => '063833f38c38225109586b3db92348563b3822f8'
  }.merge(GROUP_PINS).freeze

  FROZEN_LEDGERS = {
    'action-materialization-v1-live.yml' => 'fixtures/action-materialization-v1-surface.sha256',
    'action-materialization-v2-live.yml' => 'fixtures/action-materialization-v2-surface.sha256',
    'action-materialization-v3-live.yml' => 'fixtures/action-materialization-v3-surface.sha256',
    'engine-0.5-final-v1-live.yml' => 'fixtures/engine-0.5-final-v1-surface.sha256',
    'engine-0.5-final-v2-live.yml' => 'fixtures/engine-0.5-final-v2-surface.sha256',
    'engine-0.5-final-v3-live.yml' => 'fixtures/engine-0.5-final-v3-surface.sha256'
  }.freeze

  MUTABLE = %w[ci.yml cli-platform-smoke.yml credential-store-smoke.yml fresh-install-acceptance.yml installer-smoke.yml lifecycle-smoke.yml]
  LEGACY_BRANCH = {
    'engine-0.6-evidence-relevance-v14-groq-readiness.yml' => 'feat/462-evidence-target-relevance-v14',
    'engine-0.6.1-launch-live-acceptance.yml' => 'acceptance/engine-061-launch-v2'
  }.freeze
  class Invalid < StandardError; end
  def self.need(condition, reason)
    raise Invalid, reason unless condition
  end
  def self.git(root, *args)
    out, err, status = Open3.capture3('git', '-C', root, *args)
    need(status.success?, "git #{args.first}: #{err.strip}")
    out
  end
  def self.secret_names(value)
    value.to_s.scan(/secrets\.([A-Za-z_][A-Za-z_0-9]*)/i).flatten.uniq.sort
  end
  def self.credential_reference?(value)
    value.to_s.match?(/\bsecrets\s*(?:\.|\[)/i) ||
      value.to_s.scan(/\$\{\{(.*?)\}\}/m).any? { |expr| expr.first.match?(/\bsecrets\b/i) }
  end
  # Psych's YAML 1.1 implicit boolean "on" is true. Parse the AST first
  # to reject duplicate mapping keys, then normalize this single known key.
  def self.unique(node)
    if node.is_a?(Psych::Nodes::Mapping)
      keys = node.children.each_slice(2).map do |key, _|
        need(key.is_a?(Psych::Nodes::Scalar), 'non-scalar YAML mapping key')
        key.value
      end
      need(keys.uniq == keys, 'duplicate YAML mapping key')
    end
    (node.children || []).each { |child| unique(child) }
  end
  def self.parse(source)
    tree = Psych.parse_stream(source)
    need(tree.children.size == 1, 'expected one YAML document')
    unique(tree)
    y = YAML.safe_load(source, aliases: false)
    need(y.is_a?(Hash) && !(y.key?(true) && y.key?('on')), 'invalid workflow root')
    t = y['on'] || y[true]
    need(t.is_a?(Hash) && !t.empty? && t.keys.all? { |k| k.is_a?(String) }, 'unsupported triggers')
    need(y['jobs'].is_a?(Hash) && !y['jobs'].empty?, 'jobs missing')
    [y, t]
  rescue Psych::Exception => e
    raise Invalid, "YAML: #{e.message}"
  end
  def self.runner_expression?(value)
    value.to_s.scan(/\$\{\{(.*?)\}\}/m).any? { |expr| expr.first.match?(/\brunner\s*(?:\.|\[)/i) }
  end
  def self.lint_context(y)
    need(!runner_expression?(y.reject { |k, _| k == 'jobs' }), 'runner context at workflow scope')
    y['jobs'].each do |id, job|
      need(job.is_a?(Hash), "invalid job #{id}")
      # Step env/with/if/run may use runner; job-level env and scheduling
      # configuration may not. Job outputs are evaluated after steps.
      early = job.reject { |k, _| %w[steps outputs].include?(k) }
      need(!runner_expression?(early) && !job['if'].to_s.match?(/\brunner\s*(?:\.|\[)/i), "runner context at job scope: #{id}")
    end
  end
  def self.normal_pr?(t)
    return false unless t.key?('pull_request')
    pr = t['pull_request']
    !(pr.is_a?(Hash) && pr['types'] == ['labeled'])
  end
  def self.tag_only?(t)
    push = t['push']
    push.is_a?(Hash) && push.key?('tags') && (push.keys - %w[tags paths paths-ignore]).empty?
  end
  def self.one_shot_tag?(condition, t)
    return false unless tag_only?(t)
    t['push']['tags'].any? do |tag|
      condition == "github.event_name == 'push' && github.ref == 'refs/tags/#{tag}' && github.run_attempt == 1"
    end
  end
  def self.classify(file, y, t, source)
    credentials = credential_reference?(source)
    return 'release' if file == 'release-cli.yml'
    if credentials && LEGACY_BRANCH.key?(file)
      need(t['push'].is_a?(Hash) && t['push']['branches'] == [LEGACY_BRANCH[file]] &&
           (t.keys - %w[push workflow_dispatch]).empty?, 'legacy live branch trigger changed')
      return 'legacy-explicit-branch'
    end
    if credentials && normal_pr?(t)
      need(tag_only?(t) && (t.keys - %w[pull_request push]).empty?, 'unclassified automatic credential workflow')
      need(!credential_reference?(y.reject { |k, _| k == 'jobs' }), 'workflow-level credential in mixed lane')
      found = false
      y['jobs'].each_value do |job|
        if credential_reference?(job.reject { |k, _| k == 'steps' })
          need(one_shot_tag?(job['if'], t), 'unguarded credential-bearing job')
          found = true
        end
        job.fetch('steps', []).each do |step|
          next unless credential_reference?(step)
          found = true
          need(one_shot_tag?(job['if'], t) || one_shot_tag?(step['if'], t), 'unguarded credential-bearing step')
        end
      end
      need(found, 'unclassified credential syntax')
      return 'frozen-mixed-offline-pr-live-tag'
    end
    if credentials
      need((t.keys - %w[push pull_request workflow_dispatch]).empty? &&
           (!t.key?('push') || tag_only?(t)) && !normal_pr?(t), 'unclassified live trigger')
      return 'explicit-live-or-readiness'
    end
    return 'active-provider-free' if MUTABLE.include?(file)
    return 'historical-offline-or-packaging'
  end
  def self.entry(file, source)
    y, t = parse(source)
    lint_context(y)
    need((t.keys - %w[push pull_request workflow_dispatch release]).empty?, 'unreviewed event type')
    { 'file' => file, 'name' => y['name'], 'lane' => classify(file, y, t, source),
      'triggers' => t, 'jobs' => y['jobs'].keys.sort, 'secret_refs' => secret_names(source),
      'sha256' => Digest::SHA256.hexdigest(source) }
  rescue Invalid => e
    raise Invalid, "#{file}: #{e.message}"
  end
  def self.job_outcome(job)
    return 'incomplete' unless job['status'] == 'completed'
    return 'pass' if job['conclusion'] == 'success'
    return 'skipped' if job['conclusion'] == 'skipped'
    steps = job['steps']
    return 'allocation_or_pre_step_cancellation' if job['conclusion'] == 'cancelled' && steps == []
    return 'step_failure' if steps.is_a?(Array) && steps.any? { |s| s['conclusion'] == 'failure' }
    return 'cancelled_after_start' if job['conclusion'] == 'cancelled'
    'other_failure'
  end
  def self.retry_candidates(run, head, authorized:)
    # Only a reviewed provider-free PR gate and a completed run at the exact
    # desired SHA. Never resubmit live, historical, release or label events.
    need(authorized == true && head.is_a?(String) && head.match?(/\A[0-9a-f]{40}\z/) &&
         run['headSha'] == head && run['event'] == 'pull_request' &&
         run['workflowName'] == 'cli-platform-smoke' && run['status'] == 'completed',
         'retry not authorized for exact provider-free PR gate')
    jobs = run['jobs']
    need(jobs.is_a?(Array) && !jobs.empty? && jobs.all? { |j| j['status'] == 'completed' },
         'job evidence missing or incomplete')
    ids = jobs.map { |j| j['databaseId'] }
    need(ids.all? { |id| id.is_a?(Integer) && id > 0 } && ids.uniq == ids, 'job identity')
    jobs.select { |job| job_outcome(job) == 'allocation_or_pre_step_cancellation' }.map { |job| job['databaseId'] }
  end
  def self.snapshot(root)
    files = git(root, 'ls-tree', '-r', '--name-only', BASE, '.github/workflows').lines.map(&:strip)
    { 'baseline_commit' => BASE, 'workflows' => files.sort.map { |p| entry(File.basename(p), git(root, 'show', "#{BASE}:#{p}")) } }
  end
  def self.retirement_disposition(name)
    return 'historical-tag-only-shared-frozen-ledgers' if GROUP_PINS.key?(name)
    return 'historical-tag-only-frozen-ledger' if FROZEN_LEDGERS.key?(name)
    'historical-tag-only-no-current-reference'
  end
  def self.retired_files(expected, retirements)
    need(retirements.is_a?(Hash) && retirements.keys.sort == %w[baseline_commit retired] &&
         retirements['baseline_commit'] == BASE && retirements['retired'].is_a?(Array),
         'invalid retirement manifest')
    by_name = expected['workflows'].to_h { |entry| [entry['file'], entry] }
    names = retirements['retired'].map do |row|
      need(row.is_a?(Hash) && row.keys.sort == %w[disposition file frozen_commit sha256 trigger_commit trigger_tag],
           'invalid retirement entry')
      name = row['file']
      old = by_name[name]
      need(old && RETIREMENT_PINS.key?(name) && old['lane'] == 'explicit-live-or-readiness' &&
           old['triggers'].keys == ['push'] && old['triggers']['push']['tags'] == [row['trigger_tag']] &&
           row['frozen_commit'] == BASE && row['sha256'] == old['sha256'] &&
           row['trigger_commit'] == RETIREMENT_PINS[name] &&
           row['disposition'] == retirement_disposition(name),
           "unapproved or changed retirement: #{name}")
      name
    end
    need(names.sort == RETIREMENT_PINS.keys.sort, 'retirement set changed')
    names
  end
  # Historical verification deliberately reads immutable Git objects rather
  # than requiring retired workflow paths to exist on the current checkout.
  def self.verify_frozen_ledgers(root, expected, retirements)
    retired_files(expected, retirements)
    retirements['retired'].each do |row|
      name = row['file']
      ledger = FROZEN_LEDGERS[name]
      next unless ledger
      path = ".github/workflows/#{name}"
      frozen = row['trigger_commit']
      original = git(root, 'show', "#{frozen}:#{path}")
      need(Digest::SHA256.hexdigest(original) == row['sha256'], "trigger workflow hash changed: #{name}")
      ledger_bytes = git(root, 'show', "#{frozen}:#{ledger}")
      need(ledger_bytes == git(root, 'show', "#{BASE}:#{ledger}"), "frozen ledger mismatch: #{name}")
      need(ledger_bytes.lines.map(&:chomp).count("#{row['sha256']}  #{path}") == 1,
           "frozen ledger entry missing or ambiguous: #{name}")
      need(File.binread(File.join(root, ledger)) == ledger_bytes, "current historical ledger changed: #{name}")
    end
    true
  end
  def self.group_audit(raw)
    need(Digest::SHA256.hexdigest(raw) == GROUP_AUDIT_SHA256, 'retirement dependency audit changed')
    audit = JSON.parse(raw)
    need(audit['baseline_commit'] == BASE &&
         audit['workflows'].keys.sort == GROUP_PINS.keys.sort, 'retirement dependency scope changed')
    audit
  end
  def self.unapproved_group_references(paths, audit)
    paths - (audit['ledgers'].keys + ['scripts/workflow_governance.rb'])
  end
  def self.verify_group_dependencies(root, expected, retirements)
    retired_files(expected, retirements)
    audit = group_audit(File.binread(File.join(root, GROUP_AUDIT)))
    by_file = expected['workflows'].to_h { |e| [e['file'], e] }
    ledger_bytes = {}
    audit['ledgers'].each do |path, info|
      need(path.start_with?('fixtures/') && path.end_with?('.sha256'), 'unexpected ledger path')
      bytes = git(root, 'show', "#{BASE}:#{path}")
      need(Digest::SHA256.hexdigest(bytes) == info['sha256'] &&
           File.binread(File.join(root, path)) == bytes, "historical group ledger changed: #{path}")
      ledger_bytes[path] = bytes
    end
    audit['workflows'].each do |name, info|
      path = ".github/workflows/#{name}"
      digest = by_file.fetch(name)['sha256']
      info['direct_ledgers'].each do |ledger|
        need(ledger_bytes.fetch(ledger).lines.map(&:chomp).count("#{digest}  #{path}") == 1,
             "group workflow ledger mismatch: #{name}/#{ledger}")
      end
    end
    audit['ledgers'].each do |child, info|
      info['consumers'].each do |parent|
        next unless ledger_bytes.key?(parent)
        need(ledger_bytes[parent].lines.map(&:chomp).count("#{info['sha256']}  #{child}") == 1,
             "transitive historical ledger mismatch: #{child}/#{parent}")
      end
    end
    # Literal dependencies are checked in the tracked current working tree.
    # Dynamic paths are separately reviewed; this is not an execution sandbox.
    terms = GROUP_PINS.keys + audit['ledgers'].keys
    out, err, status = Open3.capture3('git', '-C', root, 'grep', '-l', '-F',
                                    *terms.flat_map { |term| ['-e', term] }, '--',
                                    '.github/workflows', 'scripts', 'crates', 'evaluation', 'fixtures')
    need([0, 1].include?(status.exitstatus), "dependency scan failed: #{err.strip}")
    unexpected = unapproved_group_references(out.lines.map(&:strip), audit)
    need(unexpected.empty?, "new current group dependency: #{unexpected.join(', ')}")
    true
  end
  # Optional full-history check for the original exact trigger objects. CI
  # checks baseline ledger bytes without fetching 55 extra historical commits;
  # release readiness independently verifies remote tag commit identities.
  def self.verify_group_trigger_objects(root, expected)
    by_file = expected['workflows'].to_h { |e| [e['file'], e] }
    GROUP_PINS.each do |name, commit|
      bytes = git(root, 'show', "#{commit}:.github/workflows/#{name}")
      need(Digest::SHA256.hexdigest(bytes) == by_file.fetch(name)['sha256'],
           "historical group trigger bytes mismatch: #{name}")
    end
    true
  end
  # Historical manual/label routes have no unique execution tag. Pin the
  # released baseline bytes separately from the recorded run history.
  def self.explicit_retired_files(root, expected)
    raw = File.binread(File.join(root, EXPLICIT_RETIREMENTS))
    need(Digest::SHA256.hexdigest(raw) == EXPLICIT_RETIREMENTS_SHA256, 'explicit retirement audit changed')
    audit = JSON.parse(raw)
    need(audit['schema'] == 'historical-explicit-route-retirements-v1' &&
         audit['baseline_commit'] == BASE && audit['baseline_tag'] == 'engine-v0.7.4',
         'explicit retirement provenance')
    by_name = expected['workflows'].to_h { |e| [e['file'], e] }
    names = audit['retired'].map do |row|
      old = by_name[row['file']]
      need(old && row['sha256'] == old['sha256'] &&
           row['latest_run']['status'] == 'completed', 'unapproved retirement identity')
      if row['disposition'] == 'historical-offline-gate-consolidated'
        need(row['file'] == 'engine07-realworld-results.yml' &&
             old['lane'] == 'historical-offline-or-packaging' &&
             old['triggers'].keys.sort == %w[pull_request push] &&
             old['secret_refs'].empty? &&
             row['trigger_kind'] == 'provider_free_pr_main' &&
             row['replacement'] == {
               'workflow' => 'ci.yml', 'job' => 'rust',
               'step' => 'Verify immutable practical first-observation archives (provider-free)',
               'command' => 'python3 scripts/verify_engine07_realworld_results.py'
             }, 'unapproved offline consolidation')
      elsif row['disposition'] == 'historical-product-offline-consolidated'
        need(row['file'].match?(/\Aproduct-external-info(?:-successor|-v3|-v4)?-freeze\.yml\z/) &&
             old['lane'] == 'historical-offline-or-packaging' &&
             old['secret_refs'].empty? &&
             old['triggers'].keys.sort == %w[pull_request push workflow_dispatch] &&
             row['trigger_kind'] == 'provider_free_pr_main' &&
             row['replacement'] == {
               'workflow' => 'ci.yml', 'job' => 'rust',
               'step' => 'Verify consolidated historical product external information gates (provider-free)',
               'script' => 'scripts/verify_product_external_archive.sh',
               'sha256' => "81e70dcc8d78571475e5aca1e24718de1982c5d1901cb0865187d3fd77df1180"
             }, 'unapproved product gate consolidation')
      elsif row['disposition'] == 'historical-mcp-adoption-offline-consolidated'
        need(row['file'] == 'mcp-identity-context-adoption.yml' &&
             old['lane'] == 'historical-offline-or-packaging' &&
             old['secret_refs'].empty? &&
             old['triggers'].keys.sort == %w[pull_request push] &&
             row['trigger_kind'] == 'provider_free_pr_main' &&
             row['replacement'] == {
               'workflow' => 'ci.yml', 'job' => 'rust',
               'step' => 'Verify historical MCP identity adoption contracts (provider-free)',
               'script' => 'scripts/verify_mcp_identity_adoption.sh',
               'sha256' => "a7ef4ee18d7ffd3888003aac9ea16f352fe314a7c402e5b4c4cfed728b593838"
             }, 'unapproved MCP adoption consolidation')
      elsif row['disposition'] == 'historical-cli-frozen-chain'
        need(old['lane'] == 'explicit-live-or-readiness' &&
             row['file'].match?(/\Acli-(?:normal-(?:real24-development|runtime)(?:-v2)?|repair-paired-(?:development|runtime))\.yml\z/) &&
             (old['triggers'] == {'workflow_dispatch' => {'inputs' => {'check_provider_readiness' => {'description' => 'Read-only metadata GET after independent exact-runtime PASS', 'type' => 'boolean', 'default' => false}}}} ||
              old['triggers'] == {'push' => {'tags' => [row['trigger_tag']]}}) &&
             row['trigger_workflow_sha256'] == row['sha256'] &&
             row['trigger_kind'] == 'legacy_exact_tag_or_runtime' &&
             row['upstream_commit'] == '6165de77c1544a7fe58fc1e675e7cb3a8ec7cc98' &&
             row['replacement'] == {
               'workflow' => 'ci.yml', 'job' => 'rust',
               'step' => 'Verify frozen CLI admission chain (provider-free)',
               'script' => 'scripts/verify_historical_cli_routes.py',
               'sha256' => "c763824cfea71ae872fa65a17d47ac1b8893ebe82d9f9eec799e7f9a8bb5f596"
             }, 'unapproved historical CLI retirement')
      elsif row['disposition'] == 'historical-realworld-frozen-replay'
        need(old['lane'] == 'frozen-mixed-offline-pr-live-tag' &&
             row['file'].match?(/\Aengine07-realworld-v[23]\.yml\z/) &&
             old['triggers'].keys.sort == %w[pull_request push] &&
             old['triggers']['push']['tags'] == [row['trigger_tag']] &&
             row['trigger_workflow_sha256'] == row['sha256'] &&
             row['trigger_kind'] == 'fixed_historical_pr_and_exact_tag' &&
             row['replacement'] == {
               'workflow' => 'ci.yml', 'job' => 'rust',
               'step' => 'Verify frozen practical evaluation scoring (provider-free)',
               'script' => 'scripts/verify_historical_realworld.py',
               'sha256' => "965072f76a829b79719f15c4fd06b13eec861eaa7fa12a4385098f8f5c119de6"
             }, 'unapproved historical realworld retirement')
      elsif row['disposition'] == 'historical-fixed-checkout-replay'
        need(old['lane'] == 'frozen-mixed-offline-pr-live-tag' &&
             row['file'].match?(/\Aengine074-reference-(?:v1|v2|resume-v1)\.yml\z/) &&
             old['triggers'].keys.sort == %w[pull_request push] &&
             old['triggers']['push']['tags'] == [row['trigger_tag']] &&
             row['trigger_kind'] == 'fixed_historical_pr_and_exact_tag',
             'unapproved fixed replay retirement')
      elsif row['disposition'] == 'historical-legacy-branch'
        need(old['lane'] == 'legacy-explicit-branch' &&
             row['trigger_kind'] == 'legacy_explicit_branch' &&
             row['retired_branch'] == LEGACY_BRANCH[row['file']] &&
             old['triggers']['push']['branches'] == [row['retired_branch']],
             'unapproved legacy branch retirement')
      else
        need(old['lane'] == 'explicit-live-or-readiness' &&
             old['triggers'].keys == [row['trigger_kind']] &&
             (row['trigger_kind'] == 'workflow_dispatch' ||
              old['triggers']['pull_request'] == {'types' => ['labeled']}) &&
             row['disposition'] == 'historical-explicit-route-no-retained-executable-reference',
             'unapproved explicit retirement')
      end
      row['file']
    end
    need(names.uniq == names, 'duplicate explicit retirement')
    names
  end
  # Separate reviewed successor references: exact immutable observation
  # bytes and the new runner's reuse of historical pure helpers. A name
  # embedded in source-attribution data is not a workflow dispatch.
  OPERATION_076_REFERENCES = 'docs/ci-operation-076-non-route-references-v2.json'
  OPERATION_076_REFERENCES_SHA256 = "16b6ba967108b97109801b7abb0e146d528e71d26030a7d6b31eee91d69027da"
  def self.operation_076_non_route_references(root)
    raw = File.binread(File.join(root, OPERATION_076_REFERENCES))
    need(Digest::SHA256.hexdigest(raw) == OPERATION_076_REFERENCES_SHA256,
         'operation-076 reference review manifest changed')
    audit = JSON.parse(raw)
    need(audit.keys.sort == %w[references schema] &&
         audit['schema'] == 'engine076-reviewed-non-route-references-v1' &&
         audit['references'].size == 2 &&
         audit['references'].values.map(&:size).sort == [2, 33],
         'operation-076 reviewed reference scope changed')
    audit['references'].to_h do |term, files|
      reviewed = files.to_h do |path, record|
        need(record.keys.sort == %w[file_sha256 reference_sha256],
             'invalid operation-076 reference record')
        bytes = File.binread(File.join(root, path))
        need(Digest::SHA256.hexdigest(bytes) == record['file_sha256'],
             "operation-076 reviewed file changed: #{path}")
        lines = bytes.lines.map(&:chomp).select { |line| line.include?(term) }
        need(!lines.empty? &&
             Digest::SHA256.hexdigest(lines.join("\n") + "\n") == record['reference_sha256'],
             "operation-076 reviewed reference changed: #{path}")
        [path, record['reference_sha256']]
      end
      [term, reviewed]
    end
  end
  # Reviewed offline-only observations and cost reader. Pin every byte;
  # never exempt a directory or restore a retired executable route.
  ENGINE080_COST_REFERENCES = 'docs/ci-engine080-cost-non-route-references-v1.json'
  ENGINE080_COST_REFERENCES_SHA256 = 'aec817ccebe41669e9da11c234b6f17ab906870ee6fb6af5a1c017547c371206'
  def self.engine080_cost_non_route_references(root)
    raw = File.binread(File.join(root, ENGINE080_COST_REFERENCES))
    need(Digest::SHA256.hexdigest(raw) == ENGINE080_COST_REFERENCES_SHA256,
         'engine080 archive reference manifest changed')
    audit = JSON.parse(raw)
    cost_term = ['engine074', 'reference', 'resume', 'v1'].join('-')
    scope_term = ['engine074', 'reference', 'v1'].join('-')
    cost_paths = %w[evaluation/engine080-stage-cost-dev-v1/aggregate.py evaluation/engine080-stage-cost-dev-v1/result.json]
    scope_paths = %w[baseline candidate-first candidate-second candidate-third].map do |name|
      "evaluation/engine080-source-scope-dev-v1/#{name}.json"
    end
    scope_paths += %w[evaluation/engine080-source-scope-dev-v1/score.py evaluation/engine080-source-scope-dev-v1/test_score.py evaluation/engine080-scoped-review-v1/candidate-783c5e76.json]
    need(audit.keys.sort == %w[references schema] &&
         audit['schema'] == 'engine080-reviewed-archive-references-v1' &&
         audit['references'].keys.sort == [cost_term, scope_term].sort &&
         audit['references'][cost_term].keys.sort == cost_paths.sort &&
         audit['references'][scope_term].keys.sort == scope_paths.sort,
         'engine080 archive reference scope changed')
    audit['references'].to_h do |term, files|
      reviewed = files.to_h do |path, record|
        bytes = File.binread(File.join(root, path))
        lines = bytes.lines.map(&:chomp).select { |line| line.include?(term) }
        need(record.keys.sort == %w[file_sha256 reference_sha256] &&
             Digest::SHA256.hexdigest(bytes) == record['file_sha256'] &&
             !lines.empty? &&
             Digest::SHA256.hexdigest(lines.join("\n") + "\n") == record['reference_sha256'],
             "engine080 archive reference changed: #{path}")
        [path, record['reference_sha256']]
      end
      [term, reviewed]
    end
  end
  # The paired observations use the legacy assessment policy identifier
  # as data. They do not dispatch or depend on a retired workflow. Pin
  # the complete manifest, each referenced result and the precise field.
  ENGINE080_PAIRED_ARCHIVES = {
    '48669245155' => ['268b715e1d317eb3676e7032c7425799da3bfaa9f3eb7745e14dc9791b38efb4', 3, 4],
    '48678319445' => ['38edb54e897d67d7574baf2ccf7873e5e6df96e3832eef71917728da49d532e6', 5, 5]
  }.freeze
  def self.engine080_paired_non_route_references(root)
    term = ['engine074', 'reference', 'v1'].join('-')
    reviewed = {}
    ENGINE080_PAIRED_ARCHIVES.each do |run, (digest, baseline_count, candidate_count)|
      folder = "evaluation/engine080-version-paired-v1/live-observation-#{run}-groq"
      raw = File.binread(File.join(root, folder, 'manifest.json'))
      need(Digest::SHA256.hexdigest(raw) == digest, 'paired observation manifest changed')
      manifest = JSON.parse(raw)
      need(manifest['run_id'] == run.to_i && manifest['files'].is_a?(Hash), 'paired observation manifest identity')
      expected_paths = {'baseline' => baseline_count, 'candidate' => candidate_count}.flat_map do |arm, count|
        (1..count).map { |i| format('%s/L3-080-P%02d/result.json', arm, i) }
      end
      expected_paths.each do |relative|
        path = "#{folder}/#{relative}"
        bytes = File.binread(File.join(root, path))
        need(Digest::SHA256.hexdigest(bytes) == manifest['files'][relative], "paired observation changed: #{path}")
        result = JSON.parse(bytes)
        need(result.dig('observation', 'assessment', 'policy_id') == term && bytes.scan(term).size == 1,
             "paired observation policy reference changed: #{path}")
        lines = bytes.lines.map(&:chomp).select { |line| line.include?(term) }
        reviewed[path] = Digest::SHA256.hexdigest(lines.join("\n") + "\n")
      end
    end
    # Complete latest paired archives, including real-source diagnostic.
    # Keep the exact manifest/field contract, not a directory exemption.
    {
      '48669245155-google' => ['bdf10865600bf81b1b5a4423ab775c061a1d2108d8ac1db09ed92ccf72ed0a00', true],
      '48694894504-groq' => ['5a5e8b3efa5ec9c34db732fbc59f6e4991f6a209716a50389f84da94806d97b6', false]
    }.each do |identity, (digest, candidate_real)|
      folder = "evaluation/engine080-version-paired-v1/live-observation-#{identity}"
      raw = File.binread(File.join(root, folder, 'manifest.json'))
      need(Digest::SHA256.hexdigest(raw) == digest, 'complete paired observation manifest changed')
      manifest = JSON.parse(raw)
      need(manifest['run_id'] == identity.split('-').first.to_i && manifest['files'].is_a?(Hash), 'complete paired observation identity')
      %w[baseline candidate].each do |arm|
        cases = (1..8).map { |i| format('L3-080-P%02d', i) } + (1..6).map { |i| format('L3-080-O%02d', i) }
        cases << 'L3-080-doc-versioning-workflows' if arm == 'baseline' || candidate_real
        cases.each do |id|
          relative = "#{arm}/#{id}/result.json"
          path = "#{folder}/#{relative}"
          bytes = File.binread(File.join(root, path))
          need(Digest::SHA256.hexdigest(bytes) == manifest['files'][relative], "complete paired observation changed: #{path}")
          need(JSON.parse(bytes).dig('observation', 'assessment', 'policy_id') == term && bytes.scan(term).size == 1, "complete paired policy reference changed: #{path}")
          lines = bytes.lines.map(&:chomp).select { |line| line.include?(term) }
          reviewed[path] = Digest::SHA256.hexdigest(lines.join("\n") + "\n")
        end
      end
    end
    # Final limited reassessment: only the 14 candidate result files per
    # provider are policy-ID references. Pin each manifest and result.
    {
      'google' => '8b8584e9ab0443b4b023da612bd14c5ade3c5423cf9ab2ca0bccd675940911a6',
      'groq' => '4a85d3bb30b2cd53627d3bbe07044c192383ba6cf99045e0ab60461f74ab504a'
    }.each do |provider, digest|
      folder = "evaluation/engine080-version-paired-v1/live-observation-48721511871-#{provider}"
      raw = File.binread(File.join(root, folder, 'manifest.json'))
      need(Digest::SHA256.hexdigest(raw) == digest, 'final paired observation manifest changed')
      manifest = JSON.parse(raw)
      need(manifest['run_id'] == 48721511871 && manifest['files'].is_a?(Hash), 'final paired observation identity')
      cases = (1..8).map { |i| format('L3-080-P%02d', i) } + (1..6).map { |i| format('L3-080-O%02d', i) }
      cases.each do |id|
        relative = "candidate/#{id}/result.json"
        path = "#{folder}/#{relative}"
        bytes = File.binread(File.join(root, path))
        need(Digest::SHA256.hexdigest(bytes) == manifest['files'][relative], "final paired observation changed: #{path}")
        need(JSON.parse(bytes).dig('observation', 'assessment', 'policy_id') == term && bytes.scan(term).size == 1, "final paired policy reference changed: #{path}")
        lines = bytes.lines.map(&:chomp).select { |line| line.include?(term) }
        reviewed[path] = Digest::SHA256.hexdigest(lines.join("\n") + "\n")
      end
    end
    {term => reviewed}
  end
  def self.verify_explicit_dependencies(root, expected)
    names = explicit_retired_files(root, expected)

    audit = JSON.parse(File.binread(File.join(root, EXPLICIT_RETIREMENTS)))
    rows = audit['retired'].to_h { |r| [r['file'], r] }
    # These six CLI filenames are exact route identities. Their display
    # names overlap with still-active v3/v5/v6 and historical profile IDs.
    # Check exact filenames and separately pin the isolated archive loader.
    terms = names + expected['workflows'].select { |e| names.include?(e['file']) &&
      rows[e['file']]['disposition'] != 'historical-cli-frozen-chain' }.map { |e| e['name'] }
    allowed_names = expected['workflows'].select { |e| names.include?(e['file']) }.to_h do |e|
      [e['name'], rows[e['file']].fetch('non_route_name_references', {})]
    end
    replacements = rows.values.select { |r| %w[historical-product-offline-consolidated historical-mcp-adoption-offline-consolidated historical-realworld-frozen-replay historical-cli-frozen-chain].include?(r['disposition']) }.map { |r| r.fetch('replacement') }.uniq
    need(replacements.size == 4, 'offline consolidation scope')
    replacements.each do |replacement|
      need(Digest::SHA256.hexdigest(File.binread(File.join(root, replacement['script']))) == replacement['sha256'],
           'consolidated product gate script changed')
    end
    rows.each do |file, row|
      next unless row['disposition'] == 'historical-cli-frozen-chain'
      path = ".github/workflows/#{file}"
      need(git(root, 'show', "#{row['trigger_commit']}:#{path}") == git(root, 'show', "#{BASE}:#{path}"),
           "historical CLI chain changed: #{file}")
    end
    rows.each do |file, row|
      next unless %w[historical-fixed-checkout-replay historical-realworld-frozen-replay].include?(row['disposition'])
      path = ".github/workflows/#{file}"
      frozen = git(root, 'show', "#{row['trigger_commit']}:#{path}")
      need(Digest::SHA256.hexdigest(frozen) == row['trigger_workflow_sha256'],
           'historical replay trigger bytes changed')
      original = git(root, 'show', "#{BASE}:#{path}")
      extra = "          # Historical offline replay only; new candidates have their own check.\n" +
              "          ref: ${{ github.event_name == 'pull_request' && '#{row['trigger_commit']}' || github.sha }}\n"
      if row['disposition'] == 'historical-realworld-frozen-replay'
        need(original == frozen, 'historical realworld workflow changed')
      else
        need(original.scan(extra).length == 1 && original.sub(extra, '') == frozen,
             'historical replay checkout delta changed')
      end
      row['immutable_paths'].each do |scope|
        need(git(root, 'diff', '--name-only', BASE, '--', scope).empty?,
             "historical replay input changed: #{scope}")
      end
    end
    rows.each do |file, row|
      row.fetch('frozen_file_references', {}).each do |path, proof|
        need(path.start_with?('fixtures/') && path.end_with?('.sha256'),
             'invalid historical route ledger path')
        bytes = File.binread(File.join(root, path))
        workflow = ".github/workflows/#{file}"
        hash = proof.fetch('workflow_sha256')
        original = git(root, 'show', "#{proof.fetch('workflow_commit')}:#{workflow}")
        need(bytes == git(root, 'show', "#{BASE}:#{path}") &&
             Digest::SHA256.hexdigest(bytes) == proof['ledger_sha256'] &&
             Digest::SHA256.hexdigest(original) == hash &&
             bytes.lines.map(&:chomp).count("#{hash}  #{workflow}") == 1,
             "historical route ledger changed: #{path}")
      end
    end
    operation_review = operation_076_non_route_references(root)
    cost_review = engine080_cost_non_route_references(root)
    paired_review = engine080_paired_non_route_references(root)
    terms.uniq.each do |term|
      out, err, status = Open3.capture3('git', '-C', root, 'grep', '-l', '-F',
                                      '-e', term, '--',
                                      '.github', 'scripts', 'crates', 'evaluation', 'fixtures', 'config')
      need([0, 1].include?(status.exitstatus), "explicit dependency scan failed: #{err.strip}")
      references = out.lines.map(&:strip)
      # The exact consolidation policy must name the retired file. This
      # is not an executable consumer of that workflow.
      if %w[engine07-realworld-results.yml mcp-identity-context-adoption.yml mcp-identity-context-adoption].include?(term)
        references -= ['scripts/workflow_governance.rb']
      end
      if LEGACY_BRANCH.keys.any? { |file| term == file || term == file.delete_suffix('.yml') }
        references -= ['scripts/workflow_governance.rb']
      end
      references -= rows.fetch(term, {}).fetch('frozen_file_references', {}).keys
      reviewed = allowed_names.fetch(term, {}).merge(rows.fetch(term, {}).fetch('non_route_file_references', {}))
                              .merge(operation_review.fetch(term, {})).merge(cost_review.fetch(term, {})).merge(paired_review.fetch(term, {}))
      need((references - reviewed.keys).empty?, "retained explicit-route consumer: #{term}: #{references.join(', ')}")
      references.each do |path|
        bytes = File.binread(File.join(root, path))
        lines = bytes.lines.map { |line| line.chomp }.select { |line| line.include?(term) }
        need(Digest::SHA256.hexdigest(lines.join("\n") + "\n") == reviewed[path],
             "reviewed non-route name reference changed: #{path}")
      end
    end
    true
  end
  # One specifically reviewed equivalence: identical adjacent deterministic
  # source-gate unittest commands in the original active CI floor.
  # No other command or step may be removed by this normalization.
  def self.reviewed_gate_step(file, job, step)
    # Exact active source-coordinate update only; keep every command,
    # including the strict engine assertion and CLI boundary.
    if file == 'fresh-install-acceptance.yml' && job == 'package-candidate' &&
       step['name'] == 'Assert release coordinate boundary'
      body = step.fetch('run')
      comment = '# Active source checkout targets Harness Engine 0.7.4.'
      assertion = 'test "$ENGINE_VERSION" = "0.7.4"'
      need(body.lines.count { |line| line.chomp == comment } == 1 &&
           body.lines.count { |line| line.chomp == assertion } == 1,
           'original release coordinate gate identity changed')
      return step.merge('run' => body.sub(comment, comment.sub('0.7.4', '0.8.0'))
                                     .sub(assertion, assertion.sub('0.7.4', '0.8.0')))
    end
    return step unless file == 'ci.yml' && job == 'rust' &&
      step['name'] == 'Test practical evaluation provider controls and runner offline'
    line = "PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s evaluation/engine073-source-gate-v1 -p 'test_*.py' -v\n"
    body = step.fetch('run')
    need(body.lines.count(line) == 2 && body.include?(line + line), 'original duplicate gate identity changed')
    step.merge('run' => body.sub(line + line, line))
  end
  # Reviewed additive, mutually exclusive mode of the existing manual
  # Google route. Every other definition and the old diagnostic job stay frozen.
  def self.verify_signed_numeric_route(original, successor)
    need(Digest::SHA256.hexdigest(original) == '1c5c6d724e913b38a604f29f1bd6c125014375108d523a091836d078f9188843' &&
         Digest::SHA256.hexdigest(successor) == "5cbb0e2d43af619405541f1236b390eb0c26e5645f0fb9b524132984b50536c1", 'unreviewed signed-numeric route bytes')
    old, = parse(original)
    latest, triggers = parse(successor)
    extra = latest.fetch('jobs').delete('signed-numeric')
    need(extra.fetch('if') == "inputs.target == 'signed-numeric-075' && github.ref == 'refs/heads/fix/engine075-signed-numeric-guard' && github.run_attempt == '1'",
         'signed-numeric job admission condition changed')
    need(latest['jobs']['probe'].delete('if') == "inputs.target != 'signed-numeric-075'",
         'diagnostic isolation changed')
    options = triggers.fetch('workflow_dispatch').fetch('inputs').fetch('target').fetch('options')
    need(options.delete('signed-numeric-075') == 'signed-numeric-075', 'signed-numeric input missing')
    need(old == latest, 'legacy Google diagnostic changed')
    true
  end
  # #658: exact additive manual route already exercised by first observation
  # 47338634551. Strip only its reviewed additions and re-run the original
  # signed-numeric verifier on the byte-identical predecessor.
  def self.verify_operation_076_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == '5b731a7e110ae959108b2b44d08eed8586c04c832d96db4beca7a4b0762ad9db',
         'unreviewed operation-076 route bytes')
    latest, triggers = parse(successor)
    extra = latest.fetch('jobs').fetch('operation-076')
    need(triggers.keys == ['workflow_dispatch'] &&
         extra.fetch('if') == "inputs.target == 'operation-076' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'" &&
         latest['jobs']['probe']['if'] == "inputs.target == 'both' || inputs.target == 'gemini' || inputs.target == 'gemma'",
         'operation-076 manual admission or diagnostic isolation changed')
    predecessor, appended = successor.split("\n  operation-076:\n", 2)
    need(!appended.nil?, 'operation-076 job missing')
    predecessor = predecessor.sub("          - operation-076\n", '')
                             .sub("    if: inputs.target == 'both' || inputs.target == 'gemini' || inputs.target == 'gemma'",
                                  "    if: inputs.target != 'signed-numeric-075'")
    verify_signed_numeric_route(original, predecessor)
  end
  # Reviewed single-assessment continuation. Reconstruct the exact prior
  # workflow before applying its existing signed-numeric/operation checks.
  def self.verify_operation_076_assessment_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "9e6d1c9e8cc4a060c759d7c8ccaa10b6a06b188648f07cd73c522a7515a822f5",
         'unreviewed operation-076 assessment route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-assessment').fetch('if') ==
           "inputs.target == 'operation-076-assessment' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'assessment route admission changed')
    predecessor, appended = successor.split("\n  operation-076-assessment:\n", 2)
    need(!appended.nil?, 'assessment job missing')
    verify_operation_076_route(original, predecessor.sub("          - operation-076-assessment\n", ''))
  end
  # Exact additive budget-path job. All previously reviewed manual routes
  # must remain byte-identical after removing its input and job.
  def self.verify_operation_076_budget_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "db64d8d36afb7bdb34959456ccd275c2b4c8ee8393f2836cb808ce4e67d66751",
         'unreviewed operation-076 budget route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-budget').fetch('if') ==
           "inputs.target == 'operation-076-budget' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'budget route admission changed')
    predecessor, appended = successor.split("\n  operation-076-budget:\n", 2)
    need(!appended.nil?, 'budget job missing')
    verify_operation_076_assessment_route(original, predecessor.sub("          - operation-076-budget\n", ''))
  end
  # Additive V2 route; reconstruct and verify the original V1 route.
  def self.verify_operation_076_budget_v2_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "21e5e83f18b0ea3c539298ac482f6eb4641eb917b86bb6aa6ebfc35a075e4afe",
         'unreviewed operation-076 budget v2 route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-budget-v2').fetch('if') ==
           "inputs.target == 'operation-076-budget-v2' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'budget v2 route admission changed')
    predecessor, appended = successor.split("\n  operation-076-budget-v2:\n", 2)
    need(!appended.nil?, 'budget v2 job missing')
    verify_operation_076_budget_route(original, predecessor.sub("          - operation-076-budget-v2\n", ''))
  end
  # The continuation reuses the same manual workflow and credential surface.
  def self.verify_operation_076_budget_v2_resume_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "4a23cc57c4d7b0613f3c5e443383b23686ff7d6f8e63f01b753f2f9f757d2296",
         'unreviewed operation-076 budget v2 resume route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-budget-v2-resume').fetch('if') ==
           "inputs.target == 'operation-076-budget-v2-resume' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'budget v2 resume route admission changed')
    predecessor, appended = successor.split("\n  operation-076-budget-v2-resume:\n", 2)
    need(!appended.nil?, 'budget v2 resume job missing')
    verify_operation_076_budget_v2_route(original, predecessor.sub("          - operation-076-budget-v2-resume\n", ''))
  end
  def self.verify_operation_076_captured_budget_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "61792ed6b30f23e7a46b5568e6c275343a166496f333c0356c1dd1c77169ae89",
         'unreviewed operation-076 captured budget route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-captured-budget-v1').fetch('if') ==
           "inputs.target == 'operation-076-captured-budget-v1' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'captured budget route admission changed')
    predecessor, appended = successor.split("\n  operation-076-captured-budget-v1:\n", 2)
    need(!appended.nil?, 'captured budget job missing')
    verify_operation_076_budget_v2_resume_route(original, predecessor.sub("          - operation-076-captured-budget-v1\n", ''))
  end
  def self.verify_operation_076_captured_budget_v2_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "2757af96271d8ea4879ca2504cd4d9266c0f34361d6e998c3f06182f98768453",
         'unreviewed operation-076 captured budget v2 route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-captured-budget-v2').fetch('if') ==
           "inputs.target == 'operation-076-captured-budget-v2' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'captured budget v2 route admission changed')
    predecessor, appended = successor.split("\n  operation-076-captured-budget-v2:\n", 2)
    need(!appended.nil?, 'captured budget v2 job missing')
    verify_operation_076_captured_budget_route(original, predecessor.sub("          - operation-076-captured-budget-v2\n", ''))
  end
  def self.verify_operation_076_degeneration_route(original, successor)
    need(Digest::SHA256.hexdigest(successor) == "c1180b788a02250eea890192e3597d7b0796e950ddc6d3b8148b256f12fb22d7",
         'unreviewed operation-076 degeneration diagnostic route bytes')
    latest, triggers = parse(successor)
    need(triggers.keys == ['workflow_dispatch'] &&
         latest.fetch('jobs').fetch('operation-076-captured-degeneration-diagnostic').fetch('if') ==
           "inputs.target == 'operation-076-captured-degeneration-diagnostic' && github.ref == 'refs/heads/fix/658-engine076-target-completeness' && github.run_attempt == '1'",
         'degeneration diagnostic route admission changed')
    predecessor, appended = successor.split("\n  operation-076-captured-degeneration-diagnostic:\n", 2)
    need(!appended.nil?, 'degeneration diagnostic job missing')
    verify_operation_076_captured_budget_v2_route(original, predecessor.sub("          - operation-076-captured-degeneration-diagnostic\n", ''))
  end
  def self.verify_google_manual_route(original, successor)
    if Digest::SHA256.hexdigest(successor) == '1832820121aa192c25fccfebf23ba893dba476d7b636f92925e615026a52f86d'
      predecessor, appended = successor.split("\n\n  cli060-gemini-schema-development-v1:\n", 2)
      need(!appended.nil?, 'CLI Gemini schema development route missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-gemini-schema-development-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'fd8828fdcd50caa6573d68f7d747b61babcadf06fe632b809dd0eb76a9b508de'
      predecessor, appended = successor.split("\n\n  cli060-product-pair-google-p04-p06-v1:\n", 2)
      need(!appended.nil?, 'CLI P04-P06 Google shard missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-product-pair-google-p04-p06-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '0bfbf6cd31ae6eea6e90c48ecae25dcfadb4d126c120a8fdcf243e7f240b3d61'
      predecessor, appended = successor.split("\n\n  cli060-product-pair-google-next-remainder-v1:\n", 2)
      need(!appended.nil?, 'CLI next Google product remainder missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-product-pair-google-next-remainder-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '44422bdd964a6837ce1822a18901b3cf1159783a1d563acb1a9f0a419da07a0e'
      predecessor, appended = successor.split("\n\n  cli060-product-pair-google-next-v1:\n", 2)
      need(!appended.nil?, 'CLI next Google product shard missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-product-pair-google-next-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'b332cd517ff39fa785adcf6ff33cfd8b1702b78b094b3af1a2bcca3418e4db5a'
      predecessor, appended = successor.split("\n\n  cli060-product-pair-google-first-remainder-v1:\n", 2)
      need(!appended.nil?, 'CLI first Google product remainder missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-product-pair-google-first-remainder-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '5ec84bb020a353cf2ec453252de4770b24a57a6082fdaf3dda44b67bb09d5aee'
      predecessor, appended = successor.split("\n\n  cli060-product-pair-google-first-v1:\n", 2)
      need(!appended.nil?, 'CLI first Google product pair job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-product-pair-google-first-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'b8ea46e723e008b97f22a8b7726690c700ab70fc2f2bd924e535224f2f8e9df2'
      predecessor, appended = successor.split("\n\n  cli060-product-pair-offline-v1:\n", 2)
      need(!appended.nil?, 'CLI offline product pair job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-product-pair-offline-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '6f317788313d5ea518d841c5f7cfbbd5482a05c79c63caa310e55b4a2657f6e4'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-groq-development-d12-v1:\n", 2)
      need(!appended.nil?, 'CLI D12 development job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-groq-development-d12-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '3c324d64297a28dc0e8cd5fad08614717845c028cab771a90d87447d257a92ba'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-groq-development-remainder-v1:\n", 2)
      need(!appended.nil?, 'CLI development remainder job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-groq-development-remainder-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'be211021fef736d6b97ccb684a48ca5335fc35f86ae14183e5177baee31b7ab1'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-groq-development-v1:\n", 2)
      need(!appended.nil?, 'CLI development job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-groq-development-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '4e4af53c404b7d35c4c985f80a2ca27f0df82ab655f2ff7190b01f1393387d6a'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-groq-negative-recovery:\n", 2)
      need(!appended.nil?, 'CLI Groq negative recovery job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-groq-negative-recovery\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'e528e4a475833bb122ed339eef118fd884df1c156596e28e6c4e8e700f2a2dfc'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-groq-free-confirmed:\n", 2)
      need(!appended.nil?, 'CLI Groq job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-groq-free-confirmed\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'c66b3afc024f93d263f8443ce6da4022a219e1878e9e25e8121110f6bde09e87'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-smoke-v1-retry:\n", 2)
      need(!appended.nil?, 'CLI retry job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-smoke-v1-retry\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'ea1243aa10f433c1a297fc46c45f8e194b7017ef03fd91eca85c815d156c6fad'
      predecessor, appended = successor.split("\n\n  cli060-ordinary-live-smoke-v1:\n", 2)
      need(!appended.nil?, 'CLI ordinary smoke job missing')
      verify_google_manual_route(original, predecessor.sub("          - cli060-ordinary-live-smoke-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'd138ce23c6ce15d1f48812090e32ba933c50c062047d6e62e0d986b3f90886bf'
      predecessor, appended = successor.split("\n  engine080-version-paired-translation-final:\n", 2)
      need(!appended.nil?, 'version paired translation final job missing')
      verify_google_manual_route(original, predecessor.sub("          - engine080-version-paired-translation-final\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'b27bf0505bdbbab2d348e52ed005b8f83a8201cd0c8ba6f65425bbd7fdbd6a92'
      predecessor, appended = successor.split("\n  engine080-version-paired-groq-recovery:\n", 2)
      need(!appended.nil?, 'version paired Groq recovery job missing')
      verify_google_manual_route(original, predecessor.sub("          - engine080-version-paired-groq-recovery\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '98b52945de43651fa15c72b2d25308b01432b383f822ced4e9fe1b842cd2b2f2'
      predecessor, appended = successor.split("\n  engine080-version-paired-groq-resume:\n", 2)
      need(!appended.nil?, 'version paired Groq resume job missing')
      verify_google_manual_route(original, predecessor.sub("          - engine080-version-paired-groq-resume\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '17793136bd9a8a9b71c048d3fb15ca2d87d8113eba54051f2c5f40d37f0a332e'
      predecessor, appended = successor.split("\n  engine080-version-paired:\n", 2)
      need(!appended.nil?, 'version paired job missing')
      verify_google_manual_route(original, predecessor.sub("          - engine080-version-paired\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '78f562decdeee9c464a25f230bfcb3a6a437a181506105e7f680127fd9983f02'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-audited-groq120b:\n", 2)
      need(!appended.nil?, 'groq audited regression job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-audited-groq120b\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'bf111912e262ea63aeca1103bdd3a884e1b83ff178e16e16954323bce9fe338c'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal-groq120b-strict:\n", 2)
      need(!appended.nil?, 'groq strict comparison job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal-groq120b-strict\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'b0c8a7b4a3a00aae819019b67e24b386cba787e4c2ad4b412636f486c3d084b4'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal-groq120b:\n", 2)
      need(!appended.nil?, 'groq comparison job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal-groq120b\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '3321e1c24f47e6891dca1856e9d30d093fd6a1c6917d90f44b972d8be54fa81d'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal-flash36:\n", 2)
      need(!appended.nil?, 'flash36 comparison job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal-flash36\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'e6039afe9c4d263d5e2fac46ff2ebe5f902d70eb0dcd9e4dcdfca2734e712340'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal-generate-probe:\n", 2)
      need(!appended.nil?, 'generate probe job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal-generate-probe\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '0388b83b0f2733a2c3ed2b96f2f3f4171f7263ea1f9f8494169a6210c1eb93f1'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal-flash38:\n", 2)
      need(!appended.nil?, 'flash38 comparison job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal-flash38\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'd04eec4c1f9082d1ffb3f19a423a6f88029f616e2b876a20a0e1c70808dedb99'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal-hydrogen:\n", 2)
      need(!appended.nil?, 'hydrogen comparison job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal-hydrogen\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'c12b506e61a3133e6987984af29ca8363750cd0a1de6409b87d71a373501d94c'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-causal:\n", 2)
      need(!appended.nil?, 'causal contrast job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-causal\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '6ecf78c2814e64134ee06d18318ad44b1b9ab9d809ebd6c4128b1f80b07ea6a0'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-audited-recovery:\n", 2)
      need(!appended.nil?, 'audited recovery job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-audited-recovery\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'fdb40253d81bdfc40404e0b25f719fe48029abb9a895d3d5a3e6cc57d70a8e23'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-audited-remainder:\n", 2)
      need(!appended.nil?, 'audited remainder job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-audited-remainder\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '020f04a0551bc33719f3749f529c3d4f7ab47bba8f2f12d10d6170da4907b9b5'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-audited:\n", 2)
      need(!appended.nil?, 'audited sufficiency job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-audited\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '9b8d5f1b789c2e971a1da49ea5bb8095a95617dfbd44c17b215f7c72f770f7d6'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-complex:\n", 2)
      need(!appended.nil?, 'complex sufficiency job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-complex\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '8a742c8c802d851d96addfe7c3b559394634bd508ce3d28bb775c3369da88585'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-expanded:\n", 2)
      need(!appended.nil?, 'expanded sufficiency job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-expanded\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '582563521256e4f9458ed89a316e50c77dd7fa31736c4704f42253c6807076df'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-v2:\n", 2)
      need(!appended.nil?, 'existing sufficiency v2 job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-v2\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '587102ba65f0b71e5354fe35428e19e90caddb20388515c24915ce37d17ece44'
      predecessor, appended = successor.split("\n  existing-sufficiency-080-remainder:\n", 2)
      need(!appended.nil?, 'existing sufficiency remainder job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080-remainder\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'e5d9048a1860200eed9299e126018b1c0e242525e557bb1bf2059b4aaac6d535'
      predecessor, appended = successor.split("\n  existing-sufficiency-080:\n", 2)
      need(!appended.nil?, 'existing sufficiency job missing')
      verify_google_manual_route(original, predecessor.sub("          - existing-sufficiency-080\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '1692b189db13fd64041f11411f30cacba2cb6424c1f9c9ba8aea2b28a9e3aa57'
      predecessor, appended = successor.split("\n  scoped-feasibility-080-v3:\n", 2)
      need(!appended.nil?, 'scoped membership job missing')
      verify_google_manual_route(original, predecessor.sub("          - scoped-feasibility-080-v3\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'dd7d92c598a88c55d985a6640b0865ccf4f1fed94cfbc43efa85303d8cd66f1c'
      predecessor, appended = successor.split("\n  scoped-feasibility-080-v2:\n", 2)
      need(!appended.nil?, 'scoped successor job missing')
      verify_google_manual_route(original, predecessor.sub("          - scoped-feasibility-080-v2\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '239eb88125265477b6eaffd8365b5f340adab92e12f8e63ecddc052d40329e6b'
      predecessor, appended = successor.split("\n  scoped-feasibility-080:\n", 2)
      need(!appended.nil?, 'scoped feasibility job missing')
      verify_google_manual_route(original, predecessor.sub("          - scoped-feasibility-080\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'e28ee79c5b8318286ddcd381125354c4836cd385ad670a14781903181e93c782'
      predecessor, appended = successor.split("\n  operation-076-captured-fresh-v1-remainder:\n", 2)
      need(!appended.nil?, 'fresh remainder job missing')
      verify_google_manual_route(original, predecessor.sub("          - operation-076-captured-fresh-v1-remainder\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == 'bd0040f7f2e04fa5fad90bb77c51eea8cb258e4265a280aa2b3b32d0c1418c5b'
      predecessor, appended = successor.split("\n  operation-076-captured-fresh-v1-continue:\n", 2)
      need(!appended.nil?, 'fresh continuation job missing')
      verify_google_manual_route(original, predecessor.sub("          - operation-076-captured-fresh-v1-continue\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '971638106ce15230d76d3da3fcf1daa7b47b82548e54ec554ed71648698f4cb8'
      predecessor, appended = successor.split("\n  operation-076-captured-fresh-v1:\n", 2)
      need(!appended.nil?, 'fresh captured job missing')
      verify_operation_076_degeneration_route(original, predecessor.sub("          - operation-076-captured-fresh-v1\n", ''))
    elsif Digest::SHA256.hexdigest(successor) == '5cbb0e2d43af619405541f1236b390eb0c26e5645f0fb9b524132984b50536c1'
      verify_signed_numeric_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == '5b731a7e110ae959108b2b44d08eed8586c04c832d96db4beca7a4b0762ad9db'
      verify_operation_076_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == '9e6d1c9e8cc4a060c759d7c8ccaa10b6a06b188648f07cd73c522a7515a822f5'
      verify_operation_076_assessment_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == 'db64d8d36afb7bdb34959456ccd275c2b4c8ee8393f2836cb808ce4e67d66751'
      verify_operation_076_budget_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == '21e5e83f18b0ea3c539298ac482f6eb4641eb917b86bb6aa6ebfc35a075e4afe'
      verify_operation_076_budget_v2_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == "4a23cc57c4d7b0613f3c5e443383b23686ff7d6f8e63f01b753f2f9f757d2296"
      verify_operation_076_budget_v2_resume_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == "61792ed6b30f23e7a46b5568e6c275343a166496f333c0356c1dd1c77169ae89"
      verify_operation_076_captured_budget_route(original, successor)
    elsif Digest::SHA256.hexdigest(successor) == "2757af96271d8ea4879ca2504cd4d9266c0f34361d6e998c3f06182f98768453"
      verify_operation_076_captured_budget_v2_route(original, successor)
    else
      verify_operation_076_degeneration_route(original, successor)
    end
  end
  def self.verify(root, expected, retirements:)
    need(expected == snapshot(root), 'inventory does not match immutable baseline')
    retired = retired_files(expected, retirements) + explicit_retired_files(root, expected)
    need(retired.uniq == retired, 'overlapping retirements')
    retained = expected['workflows'].reject { |e| retired.include?(e['file']) }
    paths = Dir[File.join(root, '.github/workflows/*.{yml,yaml}')].sort
    need(paths.map { |p| File.basename(p) } == retained.map { |e| e['file'] }, 'workflow set changed; explicit governance review required')
    retained.zip(paths).each do |old, path|
      current = entry(File.basename(path), File.binread(path))
      if MUTABLE.include?(old['file'])
        # CI code may evolve; event/credential surface cannot silently change.
        need(current.reject { |k, _| k == 'sha256' } ==
             old.reject { |k, _| k == 'sha256' }, "active workflow surface changed: #{old['file']}")
        baseline, = parse(git(root, 'show', "#{ACTIVE_FLOOR}:.github/workflows/#{old['file']}"))
        latest, = parse(File.binread(path))
        need(baseline.reject { |k, _| k == 'jobs' } == latest.reject { |k, _| k == 'jobs' },
             "active workflow configuration changed: #{old['file']}")
        baseline['jobs'].each do |id, original|
          job = latest['jobs'][id]
          need(original.reject { |k, _| k == 'steps' } == job.reject { |k, _| k == 'steps' },
               "active job configuration changed: #{old['file']}/#{id}")
          remaining = job.fetch('steps', []).dup
          original.fetch('steps', []).each do |step|
            index = remaining.index(step) || remaining.index(reviewed_gate_step(old['file'], id, step))
            need(!index.nil?, "baseline gate removed or altered: #{old['file']}/#{id}")
            remaining = remaining.drop(index + 1)
          end
        end
      elsif old['file'] == 'google-quota-single-probe.yml' && current != old
        verify_google_manual_route(git(root, 'show', "#{BASE}:.github/workflows/google-quota-single-probe.yml"),
                                   File.binread(path))
      else
        need(current == old, "frozen workflow changed: #{old['file']}")
      end
    end
    ci, = parse(File.binread(File.join(root, '.github/workflows/ci.yml')))
    steps = ci['jobs']['rust']['steps']
    need(steps.count { |step| step == {
      'name' => 'Verify evaluation provider failure evidence and replay (provider-free)',
      'run' => "PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_evaluation_provider_evidence.py -v\nPYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s evaluation/engine080-sufficiency-boundary-dev-v1 -p 'test_*.py' -v\nPYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s evaluation/engine080-version-paired-v1 -p 'test_*.py' -v\n"
    } } == 1, 'evaluation provider evidence regression gate missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify immutable practical first-observation archives (provider-free)',
      'run' => 'python3 scripts/verify_engine07_realworld_results.py'
    } } == 1, 'consolidated archive verification missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify historical semantic and sufficiency fixture checksums (provider-free)',
      'run' => "sha256sum --check fixtures/evidence-sufficiency-holdout-v1.sha256\nsha256sum --check fixtures/semantic-decidability-holdout-v5.sha256\n"
    } } == 1, 'consolidated historical fixture verification missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify consolidated historical product external information gates (provider-free)',
      'run' => "set -euo pipefail\ngit fetch --no-tags --depth=1 origin aa0a8325ea4c3b53b38c8fe83cf3aae691a38599 a365a46d5fa948063e9ac745ad14646c23456ede 103b898cc6fe6f41b4fd30c8debdef08f9d5ec7c ddaedd491941189a4d409de9bfe149b5d79abefd\nbash scripts/verify_product_external_archive.sh\n"
    } } == 1, 'consolidated product gate missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify historical reference runner contracts (provider-free)',
      'run' => "set -euo pipefail\nfor suite in v1 v2 resume-v1; do\n  PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s \"evaluation/engine074-reference-$suite\" -p 'test_*.py' -v\ndone\n"
    } } == 1, 'historical reference runner gate missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify historical MCP identity adoption contracts (provider-free)',
      'run' => "set -euo pipefail\ngit fetch --no-tags --depth=1 origin 49656e83316bdfc1dfe4cc4b84b75eab264924f9\nbash scripts/verify_mcp_identity_adoption.sh\n"
    } } == 1, 'MCP adoption gate missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify frozen practical evaluation scoring (provider-free)',
      'run' => "set -euo pipefail\ngit fetch --no-tags --depth=1 origin 107c05dc3f2ffe20ea2116db84a69e57e85a1389 7432710f61d747595cb8498aa2dea9e44d2ff7fb\nPYTHONDONTWRITEBYTECODE=1 python3 scripts/verify_historical_realworld.py\n"
    } } == 1, 'historical practical scoring gate missing or changed')
    need(steps.count { |step| step == {
      'name' => 'Verify frozen CLI admission chain (provider-free)',
      'run' => "set -euo pipefail\ngit fetch --no-tags --depth=1 origin 7073471d7490c64841200ae9ddaf252317c34721 dcf95657c6d61c40ab21f921ced441085236c50c 76dde2887d5110d8606cfd449ededabe6258ed36 6165de77c1544a7fe58fc1e675e7cb3a8ec7cc98\nPYTHONDONTWRITEBYTECODE=1 python3 scripts/verify_historical_cli_routes.py\n"
    } } == 1, 'historical CLI admission gate missing or changed')
    retained.group_by { |e| e['lane'] }.transform_values(&:size)
  end
end

if __FILE__ == $0
  begin
    if ARGV == ['--snapshot']
      puts JSON.pretty_generate(WorkflowGovernance.snapshot(WorkflowGovernance::ROOT))
    elsif ARGV == ['--verify-frozen-ledgers']
      expected = JSON.parse(File.read(File.join(WorkflowGovernance::ROOT, WorkflowGovernance::MANIFEST)))
      retirements = JSON.parse(File.read(File.join(WorkflowGovernance::ROOT, WorkflowGovernance::RETIREMENTS)))
      WorkflowGovernance.verify_frozen_ledgers(WorkflowGovernance::ROOT, expected, retirements)
      WorkflowGovernance.verify_group_dependencies(WorkflowGovernance::ROOT, expected, retirements)
      WorkflowGovernance.verify_explicit_dependencies(WorkflowGovernance::ROOT, expected)
      puts 'Frozen retirement ledgers verified'
    elsif ARGV == ['--verify-group-trigger-objects']
      WorkflowGovernance.verify_group_trigger_objects(WorkflowGovernance::ROOT, WorkflowGovernance.snapshot(WorkflowGovernance::ROOT))
      puts 'Frozen group trigger objects verified'
    elsif ARGV.empty?
      expected = JSON.parse(File.read(File.join(WorkflowGovernance::ROOT, WorkflowGovernance::MANIFEST)))
      retirements = JSON.parse(File.read(File.join(WorkflowGovernance::ROOT, WorkflowGovernance::RETIREMENTS)))
      puts JSON.generate(WorkflowGovernance.verify(WorkflowGovernance::ROOT, expected, retirements: retirements))
    else
      abort 'usage: workflow_governance.rb [--snapshot|--verify-frozen-ledgers|--verify-group-trigger-objects]'
    end
  rescue WorkflowGovernance::Invalid, JSON::ParserError => e
    abort e.message
  end
end
