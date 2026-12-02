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
  # Reviewed retirement slices only. Expanding this set requires
  # a dependency review and a separately reviewed policy change.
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
  }.freeze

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
           row['disposition'] == (FROZEN_LEDGERS.key?(name) ? 'historical-tag-only-frozen-ledger' : 'historical-tag-only-no-current-reference'),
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
  def self.verify(root, expected, retirements:)
    need(expected == snapshot(root), 'inventory does not match immutable baseline')
    retired = retired_files(expected, retirements)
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
            index = remaining.index(step)
            need(!index.nil?, "baseline gate removed or altered: #{old['file']}/#{id}")
            remaining = remaining.drop(index + 1)
          end
        end
      else
        need(current == old, "frozen workflow changed: #{old['file']}")
      end
    end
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
      puts 'Frozen retirement ledgers verified'
    elsif ARGV.empty?
      expected = JSON.parse(File.read(File.join(WorkflowGovernance::ROOT, WorkflowGovernance::MANIFEST)))
      retirements = JSON.parse(File.read(File.join(WorkflowGovernance::ROOT, WorkflowGovernance::RETIREMENTS)))
      puts JSON.generate(WorkflowGovernance.verify(WorkflowGovernance::ROOT, expected, retirements: retirements))
    else
      abort 'usage: workflow_governance.rb [--snapshot|--verify-frozen-ledgers]'
    end
  rescue WorkflowGovernance::Invalid, JSON::ParserError => e
    abort e.message
  end
end
