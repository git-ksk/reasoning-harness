mod acquisition_coverage;
mod answer_context;
mod auth;
mod captured_evidence;
mod config_commands;
mod diagnostic_trace;
mod doctor;
mod evaluation_http;
mod evaluation_plan;
mod evaluation_supervision;
mod final_render_compaction;
mod generation_usage;
mod human_presentation;
mod interactive;
mod lifecycle;
mod local_privacy;
mod managed_session;
mod mcp_commands;
mod mcp_oauth;
mod model_catalog;
mod progress;
mod project_trust;
mod run_diagnostics;
mod secure_credentials;
mod setup;
#[cfg(test)]
mod snapshot_reacquisition_tests;
mod source_qualified;
mod terminal_presentation;
mod usage_budget;

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    env, fs,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use diagnostic_trace::{DiagnosticModelAdapter, DiagnosticPhase, DiagnosticTraceRecorder};
use reasoning_harness_core::{
    AcquiredEvidence, AdversarialDiscoveryPass, AnswerSafetyDisposition, AnswerSafetyError,
    AnswerSafetyIdentity, AnswerSafetyObservation, AnswerSafetyProfile, ApplicabilityScope,
    AssumptionDiscoveryPass, BenchmarkAggregate, BenchmarkCaseResult, BenchmarkComparison,
    BenchmarkFixture, CalibrationLabel, CanonicalFinalAnswerRenderer, ClaimCorpusSummary,
    CorpusManifest, DefaultResolutionPlanner, DiagnosticObservation, DiagnosticTrial, Evidence,
    EvidenceAdmissionPolicy, EvidenceAdmissionRejection, EvidenceAuthorityPolicy, EvidenceMetadata,
    EvidenceQualificationPass, EvidenceRequirement, FinalAnswerCandidate, FinalAnswerRenderer,
    FinalClaimMode, FinalizationPolicy, FinalizationResult, FinalizationStatus,
    GroundedResolutionOutcome, GroundedResolutionPolicy, GroundedResolutionRuntime, HarnessInput,
    HarnessOutcome, INVESTIGATION_RUNTIME_ID, InvestigationActionProposal, InvestigationCapability,
    InvestigationIntentProposal, InvestigationObservationStatus, InvestigationPlanProposal,
    InvestigationPolicy, InvestigationState, InvestigationStopReason, InvestigationTelemetry,
    MaterializationFailureClass, ModelAdapter, ModelBackedSoftJudgeError, ModelError,
    ModelErrorKind, ModelOutputFormat, ModelRequest, ModelUsage, Proposition,
    REASONING_ARTIFACT_CONTRACT_ID, REASONING_CANDIDATE_CONTRACT_ID,
    REASONING_THREAD_SCHEMA_VERSION, ReasoningArtifact, ReasoningCandidate, ReasoningThread,
    ReasoningThreadStatus, RejectAllEvidenceAdmission, RepeatedDiagnosticReport,
    ResolutionAdapterError, ResolutionBenchmarkAggregate, ResolutionBenchmarkCaseResult,
    ResolutionBenchmarkFixture, ResolutionCost, ResolutionPlanner, ResolutionReason,
    ResolutionRequest, ResolutionRequestBudget, ResolutionResolver, ResolutionResolverContribution,
    ResolutionResolverOutput, ResolutionTarget, ResolverClass, ScopeCoverage,
    SemanticDiagnosticKind, SemanticRuntimeError, SemanticRuntimeIdentity,
    SemanticRuntimeObservation, SemanticRuntimeProfile, SoftJudgeCalibrationFixture,
    SoftJudgeCalibrationReport, SoftJudgeDecision, SoftJudgeFallbackReason, SoftJudgeIdentity,
    SoftJudgeObservation, StandardGroundingPipeline, StrictAcceptancePolicy,
    StructuredFactConflictDetector, ThreadInputChange, TrustedVerificationPass, Verdict,
    VerificationPass, VerificationReceipt, admit_investigation_plan, aggregate_benchmark,
    aggregate_claim_corpus, aggregate_repeated_diagnostics, aggregate_resolution_benchmark,
    aggregate_soft_judge_calibration, build_candidate_request,
    build_final_answer_json_fallback_request, build_final_answer_request,
    build_investigation_action_request, build_investigation_intent_request,
    build_investigation_plan_request, canonical_verified_target_answer,
    canonical_verified_target_partial_answer, canonical_verified_target_reject_partial_answer,
    classify_materialization_failure, evaluate, evaluate_benchmark_fixture_with_diagnostics,
    evaluate_resolution_fixture, finalize_answer, frameworks::five_whys::FiveWhysRestatementPass,
    reasoning_artifact_schema, reasoning_candidate_schema,
    recover_verified_target_renderer_downgrade, replay_thread, run_answer_safety_gate, run_harness,
    run_model_backed_soft_judge, run_semantic_runtime, structured_fact_verifier_for_input,
    validate_artifact, validate_thread,
};
use reasoning_harness_providers::{
    DEFAULT_EXTERNAL_RESOLVER_MAX_RESPONSE_BYTES, DEFAULT_EXTERNAL_RESOLVER_TIMEOUT_MS,
    DEFAULT_MCP_READONLY_V3_MAX_TOOL_LIST_PAGES, DEFAULT_MCP_REMOTE_MAX_RESPONSE_BYTES,
    DEFAULT_MCP_REMOTE_MAX_TOOL_LIST_PAGES, DEFAULT_MCP_REMOTE_TIMEOUT_MS,
    DEFAULT_MCP_RESOLVER_MAX_RESPONSE_BYTES, DEFAULT_MCP_RESOLVER_TIMEOUT_MS,
    DEFAULT_TRUSTED_COMMAND_MAX_RESPONSE_BYTES, DEFAULT_TRUSTED_COMMAND_TIMEOUT_MS,
    EXTERNAL_COMMAND_RESOLVER_ID, EXTERNAL_EVIDENCE_ADMISSION_ID, ExternalCommandResolver,
    ExternalCommandResolverConfig, ExternalEvidenceAdmissionConfig,
    ExternalEvidenceAdmissionPolicy, ExternalEvidenceSourcePolicy, GoogleAdapter, GroqAdapter,
    INVESTIGATION_EXTERNAL_COMMAND_RESOLVER_ID, InvestigationExternalCommandResolver,
    MCP_PROTOCOL_VERSION, MCP_READONLY_V3_DOWNLEVEL_PROTOCOL_VERSION, MCP_READONLY_V3_RESOLVER_ID,
    MCP_REMOTE_PROTOCOL_VERSION, MCP_REMOTE_READONLY_RESOLVER_ID, McpReadOnlyResolverConfig,
    McpReadOnlyResolverV3, McpReadOnlyResolverV3Config, McpRemoteInputRequired,
    McpRemoteInputRequiredState, McpRemoteReadOnlyResolver, McpRemoteReadOnlyResolverConfig,
    McpRemoteScopeChallengeState, MistralAdapter, NvidiaAdapter, SubprocessCancellation,
    TRUSTED_COMMAND_VERIFIER_ID, TrustedCommandVerifier, TrustedCommandVerifierConfig,
};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const CLI_OUTPUT_SCHEMA_VERSION: &str = "reason-cli-output-v1";
const CLI_CONFIG_CONTRACT_ID: &str = "reason-config-v1";
const SEMANTIC_CHECK_INPUT_CONTRACT_ID: &str = "semantic-check-input-v1";
const NATURAL_OUTPUT_CONTRACT_ID: &str = "reason-natural-output-v4";
const EXPOSED_TEXT_POLICY_ID: &str = "harness-canonical-exposed-text-v1";
const SESSION_CONTRACT_ID: &str = "reason-session-v1";
const SESSION_CONTINUATION_POLICY_ID: &str = "session-replay-only-acquisition-v1";
const DEFAULT_MAX_TOKENS: u32 = 1024;
const MAX_CONTEXT_FILE_BYTES: u64 = 1024 * 1024;
const MAX_CONTEXT_TOTAL_BYTES: usize = 4 * 1024 * 1024;

const TOP_LEVEL_AFTER_HELP: &str = r#"QUICK START:
  reason setup
  reason "Explain why this deployment failed"
  reason                         # interactive mode on a human TTY
  reason --continue              # continue the latest managed session
  reason --file notes.txt "Check these notes"

DISCOVER:
  reason examples
  reason doctor                   # diagnose install/config/auth/readiness
  reason mcp --help              # manage read-only MCP acquisition sources
  reason help <command>
  reason completions <bash|zsh|fish|powershell>

ADVANCED / RESEARCH:
  Structured product commands: run, semantic-check, verify, schema
  Research/eval commands: eval, eval-resolution, eval-judges
  Use `reason help <command>` for their full contract."#;

#[derive(Debug, Parser)]
#[command(
    name = "reason",
    version,
    about = "Evidence-grounded AI reasoning CLI",
    after_help = TOP_LEVEL_AFTER_HELP,
    subcommand_precedence_over_arg = true
)]
struct Cli {
    /// Continue the most recently updated compatible managed session for the current project.
    #[arg(short = 'c', long = "continue", conflicts_with = "resume")]
    continue_session: bool,
    /// Resume a managed session by id. Omit SESSION on a human TTY to choose from a picker.
    #[arg(
        short = 'r',
        long = "resume",
        value_name = "SESSION",
        num_args = 0..=1,
        default_missing_value = "",
        conflicts_with = "continue_session"
    )]
    resume: Option<String>,
    #[command(flatten)]
    natural: NaturalArgs,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Clone, Default, Args)]
struct NaturalArgs {
    /// A resumed session pins the whole registry, including an explicitly absent policy.
    #[arg(skip)]
    pinned_answer_context: Option<Option<answer_context::Config>>,
    /// Natural-language task. When no subcommand is used, this starts the AI-backed verified path.
    #[arg(value_name = "TASK")]
    task: Option<String>,
    /// Preview: answer only according to one explicitly pinned, admitted captured source (one-shot TASK, explicit config).
    #[arg(long, value_name = "PATH", requires_all = ["task", "config"], conflicts_with_all = ["file", "fact", "hypothesis", "resolver_fact", "resolver_command", "evaluation_request_plan", "evaluation_isolated_config", "evaluation_http_journal_fd", "evaluation_lifeline_fd", "mistral_accounted_retry"])]
    source_policy: Option<PathBuf>,
    /// Untrusted context file. Repeatable. File prose is visible to the model but is not hard evidence by itself.
    #[arg(long, value_name = "PATH")]
    file: Vec<PathBuf>,
    /// Explicit trusted structured fact in KEY=VALUE form. Repeatable.
    #[arg(long, value_name = "KEY=VALUE", hide = true)]
    fact: Vec<String>,
    /// Harness-owned proposition to evaluate/resolve in KEY=VALUE form. Repeatable.
    #[arg(long, value_name = "KEY=VALUE", hide = true)]
    hypothesis: Vec<String>,
    /// Explicit local resolver fact in KEY=VALUE form. Used only through bounded resolution. Repeatable.
    #[arg(long, value_name = "KEY=VALUE", hide = true)]
    resolver_fact: Vec<String>,
    /// External resolver program using the reason external-resolver stdio JSON protocol.
    #[arg(long, value_name = "PROGRAM", hide = true)]
    resolver_command: Option<PathBuf>,
    /// Argument passed literally to --resolver-command. Repeatable; no shell parsing is performed.
    #[arg(
        long,
        value_name = "ARG",
        requires = "resolver_command",
        allow_hyphen_values = true,
        hide = true
    )]
    resolver_arg: Vec<String>,
    /// Wall-clock timeout for one external resolver process invocation.
    #[arg(
        long,
        value_name = "MILLISECONDS",
        requires = "resolver_command",
        hide = true
    )]
    resolver_timeout_ms: Option<u64>,
    /// Maximum stdout bytes accepted from one external resolver process.
    #[arg(long, value_name = "BYTES", requires = "resolver_command", hide = true)]
    resolver_max_response_bytes: Option<usize>,
    /// Maximum bounded-resolution attempts for the natural-language path.
    #[arg(long, default_value_t = 3, hide = true)]
    max_resolution_attempts: usize,
    /// Live candidate/renderer provider. If omitted, layered config is used.
    #[arg(long, value_enum)]
    provider: Option<Provider>,
    /// Provider model identifier. If omitted, layered config is used.
    #[arg(long)]
    model: Option<String>,
    /// Maximum tokens for candidate generation and final rendering.
    #[arg(long)]
    max_tokens: Option<u32>,
    /// Maximum logical model operations across this run/session.
    #[arg(long, value_name = "CALLS")]
    max_model_calls: Option<u64>,
    /// Maximum cumulative provider-reported output tokens across this run/session.
    #[arg(long, value_name = "TOKENS")]
    max_output_tokens: Option<u64>,
    /// Maximum cumulative provider-reported total tokens across this run/session.
    #[arg(long, value_name = "TOKENS")]
    max_total_tokens: Option<u64>,
    /// Explicit input-token USD price per million tokens; requires output price and pricing source.
    #[arg(long, value_name = "USD_PER_MILLION", hide = true)]
    input_cost_per_million: Option<f64>,
    /// Explicit output-token USD price per million tokens; requires input price and pricing source.
    #[arg(long, value_name = "USD_PER_MILLION", hide = true)]
    output_cost_per_million: Option<f64>,
    /// Operator-supplied provenance label for explicit model pricing.
    #[arg(long, value_name = "SOURCE", hide = true)]
    pricing_source: Option<String>,
    /// Optional provider random seed.
    #[arg(long, hide = true)]
    seed: Option<u64>,
    /// Final-answer safety profile. current is the default; rollback selects the previous profile, with legacy-v1 and baseline retained for older compatibility/testing.
    #[arg(long, value_enum, default_value_t = AnswerSafetyProfileArg::Current, hide = true)]
    safety_profile: AnswerSafetyProfileArg,
    /// Highest-precedence non-secret config file layered over project/user config.
    #[arg(long, value_name = "PATH", conflicts_with = "no_config")]
    config: Option<PathBuf>,
    /// Ignore user/project config for a hermetic invocation.
    #[arg(long)]
    no_config: bool,
    /// Human-readable output by default; JSON is available for automation/inspection.
    #[arg(long, value_enum)]
    format: Option<OutputFormat>,
    /// Show concise operational provider/phase details on an interactive human TTY. Never exposes hidden reasoning.
    #[arg(long)]
    verbose: bool,
    /// Use static, accessibility-friendly terminal presentation with no decorative progress. Also selected by NO_COLOR, TERM=dumb, and redirected output.
    #[arg(long, global = true)]
    plain: bool,
    /// Do not persist managed interactive session/history state. One-shot runs are already non-persistent unless an explicit output/trace path is requested.
    #[arg(long, conflicts_with = "diagnostic_trace")]
    ephemeral: bool,
    /// Write a diagnostic-only natural execution trace to PATH. This never changes model requests, evaluation, or product JSON output.
    #[arg(long, value_name = "PATH", hide = true)]
    diagnostic_trace: Option<PathBuf>,
    /// Operator-provided private create-only journal FD; native evaluation only.
    #[arg(long, hide = true, requires_all = ["diagnostic_trace", "evaluation_http_binding_sha256", "evaluation_http_max_attempts", "evaluation_http_token_reserve"])]
    evaluation_http_journal_fd: Option<i32>,
    #[arg(long, hide = true, requires = "evaluation_http_journal_fd")]
    evaluation_http_binding_sha256: Option<String>,
    #[arg(long, hide = true, requires = "evaluation_http_journal_fd")]
    evaluation_http_max_attempts: Option<u32>,
    #[arg(long, hide = true, requires = "evaluation_http_journal_fd")]
    evaluation_http_token_reserve: Option<u64>,
    /// Operator-frozen per-request and aggregate limits; no credential content.
    #[arg(long, hide = true, requires = "evaluation_http_journal_fd")]
    evaluation_http_limits_json: Option<String>,
    /// Real HTTP on numeric loopback only, for provider-free native acceptance.
    #[arg(long, hide = true, requires = "evaluation_http_journal_fd")]
    evaluation_http_loopback_url: Option<String>,
    /// Freeze the actual first request without resolving credentials or making a provider call.
    #[arg(long, hide = true, conflicts_with_all = ["evaluation_http_journal_fd", "diagnostic_trace", "ephemeral"])]
    evaluation_request_plan: Option<PathBuf>,
    /// Native evaluation: load only this explicit measured config, without user/project layers.
    #[arg(long, hide = true, requires = "config")]
    evaluation_isolated_config: bool,
    /// Owner development only: bounded transient Mistral retries with conservative debit.
    #[arg(long, hide = true, requires_all = ["evaluation_isolated_config", "max_output_tokens", "max_total_tokens", "max_model_calls"], conflicts_with = "evaluation_http_journal_fd")]
    mistral_accounted_retry: bool,
    /// Native evaluation only: controller-owned private socket capability.
    #[arg(long, hide = true)]
    evaluation_lifeline_fd: Option<i32>,
    #[arg(long, hide = true, requires = "evaluation_lifeline_fd")]
    evaluation_no_fork: bool,
    /// In-memory, untrusted conversation context used only by the interactive product path.
    #[arg(skip)]
    interactive_context: Vec<String>,
    /// Persisted/in-memory cumulative managed-session usage. Product-only; never parsed from CLI.
    #[arg(skip)]
    session_usage_baseline: Option<usage_budget::UsageTotals>,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
enum OutputFormat {
    #[default]
    Human,
    Json,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum SchemaKind {
    Artifact,
    Candidate,
    Config,
    SemanticCheck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Provider {
    Mistral,
    Google,
    Groq,
    Nvidia,
    #[value(hide = true)]
    Gemma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum SemanticProfileArg {
    #[value(name = "current", alias = "d3")]
    Current,
    #[value(name = "rollback", alias = "v3")]
    Rollback,
}

impl SemanticProfileArg {
    const fn runtime_profile(self) -> SemanticRuntimeProfile {
        match self {
            Self::Current => SemanticRuntimeProfile::SemanticDecidabilityD3V1,
            Self::Rollback => SemanticRuntimeProfile::SoftSemanticV3,
        }
    }
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
enum AnswerSafetyProfileArg {
    Baseline,
    #[value(name = "legacy-v1", alias = "d3-sufficiency-v1")]
    LegacyV1,
    #[value(
        name = "rollback",
        alias = "d3-sufficiency",
        alias = "d3-sufficiency-v2"
    )]
    Rollback,
    #[default]
    #[value(name = "current")]
    Current,
}

impl AnswerSafetyProfileArg {
    const fn runtime_profile(self) -> AnswerSafetyProfile {
        match self {
            Self::Baseline => AnswerSafetyProfile::Baseline,
            Self::LegacyV1 => AnswerSafetyProfile::D3SufficiencyV1,
            Self::Rollback => AnswerSafetyProfile::D3SufficiencyV2,
            Self::Current => AnswerSafetyProfile::VerifiedTargetV1,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
struct RunFileConfig {
    provider: Option<Provider>,
    model: Option<String>,
    max_tokens: Option<u32>,
    max_model_calls: Option<u64>,
    max_output_tokens: Option<u64>,
    max_total_tokens: Option<u64>,
    input_cost_per_million: Option<f64>,
    output_cost_per_million: Option<f64>,
    pricing_source: Option<String>,
    format: Option<OutputFormat>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
struct ResolutionFileConfig {
    external_command: Option<ExternalCommandResolverFileConfig>,
    mcp_readonly: Option<McpReadOnlyResolverFileConfig>,
    mcp_remote_readonly: Option<McpRemoteReadOnlyResolverFileConfig>,
    trusted_command: Option<TrustedCommandVerifierFileConfig>,
    investigation: Option<InvestigationFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct InvestigationFileConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_targets: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_rounds: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_actions: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_no_progress_rounds: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    planner_max_tokens: Option<u32>,
    capabilities: Vec<InvestigationCapabilityFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum InvestigationCapabilityFileConfig {
    CapturedEvidence {
        id: String,
        read_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selection_priority: Option<u32>,
        #[serde(default)]
        supported_fact_keys: BTreeSet<String>,
        evidence: Vec<serde_json::Value>,
        admission: ExternalEvidenceAdmissionFileConfig,
    },
    ExternalCommand {
        id: String,
        read_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selection_priority: Option<u32>,
        #[serde(default)]
        supported_fact_keys: BTreeSet<String>,
        program: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_response_bytes: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        admission: Option<ExternalEvidenceAdmissionFileConfig>,
    },
    McpReadonly {
        id: String,
        read_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selection_priority: Option<u32>,
        #[serde(default)]
        supported_fact_keys: BTreeSet<String>,
        server_id: String,
        program: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        allowed_tools: BTreeSet<String>,
        tool: String,
        #[serde(default)]
        fixed_arguments: BTreeMap<String, serde_json::Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provenance_argument: Option<String>,
        source: String,
        #[serde(flatten)]
        session_policy: Box<McpSessionPolicyFileConfig>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timeout_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_response_bytes: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        admission: Option<ExternalEvidenceAdmissionFileConfig>,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
struct McpSessionPolicyFileConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    requested_protocol_version: Option<String>,
    supported_protocol_versions: BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tool_list_pages: Option<usize>,
}

#[derive(Debug, Clone)]
enum InvestigationResolverConfig {
    #[cfg(test)]
    Fixture(Result<Vec<AcquiredEvidence>, ResolutionAdapterError>),
    CapturedEvidence(captured_evidence::CapturedEvidenceResolver),
    ExternalCommand(ExternalCommandResolverConfig),
    McpReadonly(Box<McpReadOnlyResolverV3Config>),
}

#[derive(Debug, Clone)]
struct ResolvedInvestigationCapability {
    descriptor: InvestigationCapability,
    resolver: InvestigationResolverConfig,
    admission: Option<ExternalEvidenceAdmissionConfig>,
}

#[derive(Debug, Clone)]
struct ResolvedInvestigationConfig {
    policy: InvestigationPolicy,
    planner_max_tokens: u32,
    capabilities: Vec<ResolvedInvestigationCapability>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExternalCommandResolverFileConfig {
    program: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_response_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    admission: Option<ExternalEvidenceAdmissionFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct McpReadOnlyResolverFileConfig {
    server_id: String,
    program: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    allowed_tools: BTreeSet<String>,
    tool: String,
    read_only: bool,
    resolver_class: String,
    #[serde(default)]
    fixed_arguments: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provenance_argument: Option<String>,
    source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requested_protocol_version: Option<String>,
    #[serde(default)]
    supported_protocol_versions: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_tool_list_pages: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_response_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    admission: Option<ExternalEvidenceAdmissionFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct McpRemoteReadOnlyResolverFileConfig {
    server_id: String,
    endpoint: String,
    #[serde(default)]
    allowed_tools: BTreeSet<String>,
    tool: String,
    read_only: bool,
    resolver_class: String,
    #[serde(default)]
    fixed_arguments: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provenance_argument: Option<String>,
    source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    protocol_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_tool_list_pages: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_response_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    oauth: Option<McpRemoteOAuthFileConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    admission: Option<ExternalEvidenceAdmissionFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct McpRemoteOAuthFileConfig {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    client_id: String,
    #[serde(default)]
    scopes: Vec<String>,
}

#[derive(Debug, Clone)]
struct ResolvedMcpRemoteConfig {
    resolver: McpRemoteReadOnlyResolverConfig,
    oauth: Option<McpRemoteOAuthFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TrustedCommandVerifierFileConfig {
    trusted: bool,
    verifier_id: String,
    program: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_response_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExternalEvidenceAdmissionFileConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evaluation_time_unix_seconds: Option<i64>,
    #[serde(default)]
    authority_ranks: BTreeMap<String, u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    minimum_authority_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    required_scope: Option<ApplicabilityScope>,
    #[serde(default)]
    sources: BTreeMap<String, ExternalEvidenceSourceFileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ExternalEvidenceSourceFileConfig {
    authority_class: String,
    max_age_seconds: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scope: Option<ApplicabilityScope>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CliFileConfig {
    schema_version: String,
    #[serde(default)]
    run: RunFileConfig,
    #[serde(default)]
    resolution: ResolutionFileConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer_context: Option<answer_context::Config>,
}

impl Default for CliFileConfig {
    fn default() -> Self {
        Self {
            schema_version: CLI_CONFIG_CONTRACT_ID.into(),
            run: RunFileConfig::default(),
            resolution: ResolutionFileConfig::default(),
            answer_context: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct LoadedCliConfig {
    config: CliFileConfig,
    sources: Vec<&'static str>,
}

#[derive(Debug)]
struct ResolvedRunConfig {
    provider: Option<Provider>,
    model: Option<String>,
    max_tokens: u32,
    format: OutputFormat,
    config_sources: Vec<&'static str>,
}

struct DiagnosticTraceCall<'a> {
    limits: usage_budget::GenerationLimits,
    recorder: Option<&'a mut DiagnosticTraceRecorder>,
    phase: DiagnosticPhase,
}

struct InvestigationPlanGenerationCall<'a> {
    task: &'a str,
    capabilities: &'a [InvestigationCapability],
    max_targets: usize,
    max_tokens: u32,
    seed: Option<u64>,
    requested_model: &'a str,
}

impl InvestigationPlanGenerationCall<'_> {
    fn request(&self) -> Result<ModelRequest, ModelError> {
        if self.max_targets == 0 {
            return Err(ModelError::new(
                ModelErrorKind::Protocol,
                "investigation target limit must be positive",
            ));
        }
        let mut request = build_investigation_plan_request(
            self.task,
            self.capabilities,
            Some(self.max_tokens),
            self.seed,
        )
        .map_err(|error| ModelError::new(ModelErrorKind::Protocol, error.to_string()))?;
        let ModelOutputFormat::JsonSchema { schema, .. } = &mut request.output_format else {
            return Err(ModelError::new(
                ModelErrorKind::Protocol,
                "investigation planner must expose a target array schema",
            ));
        };
        let targets = schema
            .pointer_mut("/properties/targets")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or_else(|| {
                ModelError::new(
                    ModelErrorKind::Protocol,
                    "investigation planner must expose a target array schema",
                )
            })?;
        targets.insert("minItems".into(), serde_json::json!(1));
        targets.insert("maxItems".into(), serde_json::json!(self.max_targets));
        let bounds = format!(
            "Harness-owned target limit: return between 1 and {} investigation targets inclusive. Give every target a distinct target ID; capability IDs identify acquisition tools, not targets. Cover the requested facts within this limit; do not add duplicate questions or return an empty plan. Targets remain untrusted proposals subject to admission.",
            self.max_targets
        );
        request.system = Some(format!(
            "{}\n{bounds}",
            request.system.as_deref().unwrap_or_default()
        ));
        request.task.push_str(&format!("\n\n{bounds}"));
        Ok(request)
    }
}

// Guidance only for a bounded, host-configured collection of captured facts
// when an explicit task premise excludes information needed for the outcome.
// Preserve the initial plan, exact-key selection, schema and all authority gates.
fn build_constraint_aware_action_request(
    task: &str,
    telemetry: &InvestigationTelemetry,
    max_tokens: Option<u32>,
    seed: Option<u64>,
) -> Result<ModelRequest, serde_json::Error> {
    let mut request = build_investigation_action_request(task, telemetry, max_tokens, seed)?;
    let bounded_captured = !telemetry.capabilities.is_empty()
        && telemetry.capabilities.iter().all(|cap| {
            cap.read_only
                && cap.adapter == "investigation_captured_evidence_v1"
                && cap.supported_fact_keys.len() == 1
        });
    if bounded_captured
        && telemetry
            .targets
            .iter()
            .any(|target| target.expected_fact_key.is_none())
        && !acquisition_coverage::task_input_constraints(task).is_empty()
    {
        request.task.push_str("\n\nFor a task that explicitly lacks scenario inputs, investigate the governing rules and conditions that can establish what is or is not determinable. Do not search for invented scenario-specific measurements or settings. Choose the available fact family most directly relevant to the requested rule or limit, not merely a shared term. If an unresolved target can still obtain a relevant governing rule or qualification from an untried capability, prefer that acquisition to stop. Stop when no relevant acquisition remains or the existing limits require it. These are planning hints only; a fact key, a user premise, or a completed action is not evidence of the requested outcome.");
    }
    Ok(request)
}

struct InvestigationIntentGenerationCall<'a> {
    task: &'a str,
    telemetry: &'a InvestigationTelemetry,
    materializable_target_ids: &'a [String],
    max_tokens: u32,
    seed: Option<u64>,
    requested_model: &'a str,
}

#[cfg(test)]
struct DiagnosticTestAdapter(Box<dyn ModelAdapter>);

#[cfg(test)]
impl ModelAdapter for DiagnosticTestAdapter {
    fn generate<'a>(
        &'a self,
        request: ModelRequest,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<reasoning_harness_core::ModelResponse, ModelError>,
                > + Send
                + 'a,
        >,
    > {
        self.0.generate(request)
    }
}

enum LiveGenerator {
    Planning {
        adapter: evaluation_plan::RequestPlanner,
        provider: &'static str,
    },
    Mistral(MistralAdapter),
    Google(GoogleAdapter),
    Groq(GroqAdapter),
    Nvidia(NvidiaAdapter),
    #[cfg(test)]
    Test(DiagnosticTestAdapter),
}

struct LiveGeneratorInitError {
    failure_class: &'static str,
    message: String,
}

impl LiveGenerator {
    fn try_from_provider(provider: Provider, model: &str) -> Result<Self, LiveGeneratorInitError> {
        let credential =
            secure_credentials::resolve_provider_credential(provider).map_err(|error| {
                LiveGeneratorInitError {
                    failure_class: error.failure_class(),
                    message: error.message,
                }
            })?;
        let _credential_source = credential.source;
        let result = match provider {
            Provider::Mistral => {
                MistralAdapter::new(credential.expose_secret(), model).map(Self::Mistral)
            }
            Provider::Google | Provider::Gemma => {
                GoogleAdapter::from_api_key_and_env(credential.expose_secret(), model)
                    .map(Self::Google)
            }
            Provider::Groq => {
                GroqAdapter::from_api_key_and_env(credential.expose_secret(), model).map(Self::Groq)
            }
            Provider::Nvidia => {
                NvidiaAdapter::new(credential.expose_secret(), model).map(Self::Nvidia)
            }
        };
        result.map_err(|error| LiveGeneratorInitError {
            failure_class: model_error_class(error.kind),
            message: error.to_string(),
        })
    }

    fn from_provider(provider: Provider, model: &str) -> Result<Self, String> {
        Self::try_from_provider(provider, model).map_err(|error| error.message)
    }

    fn set_single_provider_attempt(&mut self, enabled: bool) {
        match self {
            Self::Planning { .. } => {}
            Self::Mistral(adapter) => adapter.set_single_attempt(enabled),
            Self::Google(adapter) => adapter.set_single_attempt(enabled),
            Self::Groq(adapter) => adapter.set_single_attempt(enabled),
            Self::Nvidia(adapter) => adapter.set_single_attempt(enabled),
            #[cfg(test)]
            Self::Test(_) => {}
        }
    }

    fn adapter(&self) -> &dyn ModelAdapter {
        match self {
            Self::Planning { adapter, .. } => adapter,
            Self::Mistral(adapter) => adapter,
            Self::Google(adapter) => adapter,
            Self::Groq(adapter) => adapter,
            Self::Nvidia(adapter) => adapter,
            #[cfg(test)]
            Self::Test(adapter) => adapter,
        }
    }

    async fn generate(
        &self,
        input: &HarnessInput,
        max_tokens: u32,
        seed: Option<u64>,
        requested_model: &str,
    ) -> Result<(ReasoningCandidate, GenerationObservation), GenerationFailure> {
        match self {
            Self::Planning {
                adapter, provider, ..
            } => {
                generate_with_adapter(adapter, provider, requested_model, input, max_tokens, seed)
                    .await
            }
            Self::Mistral(adapter) => {
                generate_with_adapter(adapter, "mistral", requested_model, input, max_tokens, seed)
                    .await
            }
            Self::Google(adapter) => {
                generate_with_adapter(adapter, "google", requested_model, input, max_tokens, seed)
                    .await
            }
            Self::Groq(adapter) => {
                generate_with_adapter(adapter, "groq", requested_model, input, max_tokens, seed)
                    .await
            }
            Self::Nvidia(adapter) => {
                generate_with_adapter(adapter, "nvidia", requested_model, input, max_tokens, seed)
                    .await
            }
            #[cfg(test)]
            Self::Test(adapter) => {
                generate_with_adapter(adapter, "groq", requested_model, input, max_tokens, seed)
                    .await
            }
        }
    }

    async fn generate_traced(
        &self,
        input: &HarnessInput,
        max_tokens: u32,
        seed: Option<u64>,
        requested_model: &str,
        trace: DiagnosticTraceCall<'_>,
    ) -> Result<(ReasoningCandidate, GenerationObservation), GenerationFailure> {
        if let Some(recorder) = trace.recorder {
            let adapter = DiagnosticModelAdapter::new(
                self.adapter(),
                recorder,
                trace.phase,
                self.provider_label(),
                requested_model,
            );
            generate_with_adapter_budgeted(
                &adapter,
                self.provider_label(),
                requested_model,
                input,
                max_tokens,
                seed,
                trace.limits,
            )
            .await
        } else {
            generate_with_adapter_budgeted(
                self.adapter(),
                self.provider_label(),
                requested_model,
                input,
                max_tokens,
                seed,
                trace.limits,
            )
            .await
        }
    }

    #[cfg(test)]
    async fn plan_investigation(
        &self,
        call: InvestigationPlanGenerationCall<'_>,
    ) -> Result<(InvestigationPlanProposal, GenerationObservation), GenerationFailure> {
        let request = call.request().map_err(|error| {
            generation_failure(
                self.provider_label(),
                call.requested_model,
                Instant::now(),
                error,
            )
        })?;
        run_structured_json_call(
            self.adapter(),
            self.provider_label(),
            call.requested_model,
            request,
        )
        .await
    }

    async fn plan_investigation_traced(
        &self,
        call: InvestigationPlanGenerationCall<'_>,
        trace: DiagnosticTraceCall<'_>,
    ) -> Result<(InvestigationPlanProposal, GenerationObservation), GenerationFailure> {
        if let Some(recorder) = trace.recorder {
            let request = call.request().map_err(|error| {
                generation_failure(
                    self.provider_label(),
                    call.requested_model,
                    Instant::now(),
                    error,
                )
            })?;
            let adapter = DiagnosticModelAdapter::new(
                self.adapter(),
                recorder,
                trace.phase,
                self.provider_label(),
                call.requested_model,
            );
            run_structured_json_call_budgeted(
                &adapter,
                self.provider_label(),
                call.requested_model,
                request,
                trace.limits,
            )
            .await
        } else {
            let request = call.request().map_err(|error| {
                generation_failure(
                    self.provider_label(),
                    call.requested_model,
                    Instant::now(),
                    error,
                )
            })?;
            run_structured_json_call_budgeted(
                self.adapter(),
                self.provider_label(),
                call.requested_model,
                request,
                trace.limits,
            )
            .await
        }
    }

    async fn choose_investigation_intent_traced(
        &self,
        call: InvestigationIntentGenerationCall<'_>,
        trace: DiagnosticTraceCall<'_>,
    ) -> Result<(InvestigationIntentProposal, GenerationObservation), GenerationFailure> {
        let InvestigationIntentGenerationCall {
            task,
            telemetry,
            materializable_target_ids,
            max_tokens,
            seed,
            requested_model,
        } = call;
        let request = build_investigation_intent_request(
            task,
            telemetry,
            materializable_target_ids,
            Some(max_tokens),
            seed,
        )
        .map_err(|error| {
            generation_failure(
                self.provider_label(),
                requested_model,
                Instant::now(),
                ModelError::new(ModelErrorKind::Protocol, error.to_string()),
            )
        })?;
        if let Some(recorder) = trace.recorder {
            let adapter = DiagnosticModelAdapter::new(
                self.adapter(),
                recorder,
                trace.phase,
                self.provider_label(),
                requested_model,
            );
            run_structured_json_call_budgeted(
                &adapter,
                self.provider_label(),
                requested_model,
                request,
                trace.limits,
            )
            .await
        } else {
            run_structured_json_call_budgeted(
                self.adapter(),
                self.provider_label(),
                requested_model,
                request,
                trace.limits,
            )
            .await
        }
    }

    async fn choose_investigation_action_traced(
        &self,
        task: &str,
        telemetry: &InvestigationTelemetry,
        max_tokens: u32,
        seed: Option<u64>,
        requested_model: &str,
        trace: DiagnosticTraceCall<'_>,
    ) -> Result<(InvestigationActionProposal, GenerationObservation), GenerationFailure> {
        if let Some(recorder) = trace.recorder {
            let request =
                build_constraint_aware_action_request(task, telemetry, Some(max_tokens), seed)
                    .map_err(|error| {
                        generation_failure(
                            self.provider_label(),
                            requested_model,
                            Instant::now(),
                            ModelError::new(ModelErrorKind::Protocol, error.to_string()),
                        )
                    })?;
            let adapter = DiagnosticModelAdapter::new(
                self.adapter(),
                recorder,
                trace.phase,
                self.provider_label(),
                requested_model,
            );
            run_structured_json_call_budgeted(
                &adapter,
                self.provider_label(),
                requested_model,
                request,
                trace.limits,
            )
            .await
        } else {
            let request =
                build_constraint_aware_action_request(task, telemetry, Some(max_tokens), seed)
                    .map_err(|error| {
                        generation_failure(
                            self.provider_label(),
                            requested_model,
                            Instant::now(),
                            ModelError::new(ModelErrorKind::Protocol, error.to_string()),
                        )
                    })?;
            run_structured_json_call_budgeted(
                self.adapter(),
                self.provider_label(),
                requested_model,
                request,
                trace.limits,
            )
            .await
        }
    }

    fn provider_label(&self) -> &'static str {
        match self {
            Self::Planning { provider, .. } => provider,
            Self::Mistral(_) => "mistral",
            Self::Google(_) => "google",
            Self::Groq(_) => "groq",
            Self::Nvidia(_) => "nvidia",
            #[cfg(test)]
            Self::Test(_) => "groq",
        }
    }

    async fn render_final_traced(
        &self,
        call: FinalRenderCall<'_>,
        trace: DiagnosticTraceCall<'_>,
    ) -> Result<(FinalAnswerCandidate, GenerationObservation), GenerationFailure> {
        if let Some(recorder) = trace.recorder {
            let adapter = DiagnosticModelAdapter::new(
                self.adapter(),
                recorder,
                trace.phase,
                self.provider_label(),
                call.requested_model,
            );
            render_final_with_adapter_budgeted(&adapter, call, trace.limits).await
        } else {
            render_final_with_adapter_budgeted(self.adapter(), call, trace.limits).await
        }
    }
}

fn structured_decode_class(error: &serde_json::Error) -> &'static str {
    match error.classify() {
        serde_json::error::Category::Io => "io",
        serde_json::error::Category::Syntax => "syntax",
        serde_json::error::Category::Data => "data",
        serde_json::error::Category::Eof => "eof",
    }
}

fn terminal_status_class(reason: Option<&str>) -> &'static str {
    match reason
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        None | Some("") => "missing",
        Some("completed" | "stop") => "complete",
        Some("incomplete") => "incomplete",
        Some("budget_exceeded") => "budget_exceeded",
        Some("length" | "max_tokens" | "max_output_tokens") => "token_limit",
        Some("failed" | "error") => "provider_error",
        Some(_) => "other",
    }
}

// Serialization-only normalization shared by model-facing typed JSON roles. It never repairs
// fields or selects among JSON values: one complete typed value may be kept only when any suffix
// is unambiguously non-JSON from its first non-whitespace byte; JSON-like trailing fragments fail.
fn parse_single_typed_json<T: DeserializeOwned>(
    text: &str,
) -> Result<(T, bool), serde_json::Error> {
    match serde_json::from_str::<T>(text) {
        Ok(value) => Ok((value, false)),
        Err(strict_error) => {
            let mut stream = serde_json::Deserializer::from_str(text).into_iter::<T>();
            let Some(Ok(value)) = stream.next() else {
                return Err(strict_error);
            };
            let remainder = text[stream.byte_offset()..].trim_start();
            if remainder.is_empty() {
                return Err(strict_error);
            }
            let mut trailing_values =
                serde_json::Deserializer::from_str(remainder).into_iter::<serde_json::Value>();
            match trailing_values.next() {
                Some(Ok(_)) => Err(strict_error),
                Some(Err(trailing_error))
                    if trailing_error.classify() == serde_json::error::Category::Syntax
                        && trailing_error.line() == 1
                        && trailing_error.column() == 1 =>
                {
                    Ok((value, true))
                }
                Some(Err(_)) | None => Err(strict_error),
            }
        }
    }
}

#[cfg(test)]
async fn run_structured_json_call<T: DeserializeOwned>(
    adapter: &dyn ModelAdapter,
    provider: &'static str,
    requested_model: &str,
    request: ModelRequest,
) -> Result<(T, GenerationObservation), GenerationFailure> {
    let recording = generation_usage::RecordingAdapter::new(adapter);
    let result =
        run_structured_json_call_inner(&recording, provider, requested_model, request).await;
    recording.finish(result)
}

async fn run_structured_json_call_budgeted<T: DeserializeOwned>(
    adapter: &dyn ModelAdapter,
    provider: &'static str,
    requested_model: &str,
    request: ModelRequest,
    limits: usage_budget::GenerationLimits,
) -> Result<(T, GenerationObservation), GenerationFailure> {
    let recording = generation_usage::RecordingAdapter::with_limits(adapter, limits);
    let result =
        run_structured_json_call_inner(&recording, provider, requested_model, request).await;
    recording.finish(result)
}

async fn run_structured_json_call_inner<T: DeserializeOwned>(
    adapter: &dyn ModelAdapter,
    provider: &'static str,
    requested_model: &str,
    request: ModelRequest,
) -> Result<(T, GenerationObservation), GenerationFailure> {
    let started = Instant::now();
    let schema = match &request.output_format {
        ModelOutputFormat::JsonSchema { schema, .. } => Some(schema.clone()),
        _ => None,
    };

    fn fallback_request(
        request: &ModelRequest,
        schema: &serde_json::Value,
        output_format: ModelOutputFormat,
    ) -> ModelRequest {
        let mut fallback = request.clone();
        fallback.output_format = output_format;
        fallback.task = format!(
            "JSON Schema:\n{}\n\n{}\n\nReturn exactly one JSON object conforming to the schema and no prose.",
            serde_json::to_string_pretty(schema).unwrap_or_else(|_| "{}".into()),
            fallback.task
        );
        fallback
    }

    struct TextFallbackContext<'a> {
        provider: &'static str,
        requested_model: &'a str,
        request: &'a ModelRequest,
        schema: &'a serde_json::Value,
        attempts_before_text: u32,
        prior_usage: Option<&'a ModelUsage>,
        reason: &'a str,
    }

    async fn text_capability_fallback<T: DeserializeOwned>(
        adapter: &dyn ModelAdapter,
        started: Instant,
        context: TextFallbackContext<'_>,
    ) -> Result<(T, GenerationObservation), GenerationFailure> {
        let text_request =
            fallback_request(context.request, context.schema, ModelOutputFormat::Text);
        let text_response = adapter.generate(text_request).await.map_err(|error| {
            let attempts = context
                .attempts_before_text
                .saturating_add(error.provider_attempts);
            generation_failure(
                context.provider,
                context.requested_model,
                started,
                ModelError::new(
                    error.kind,
                    format!(
                        "strict text JSON fallback failed after {}: {error}",
                        context.reason
                    ),
                )
                .with_provider_attempts(attempts),
            )
        })?;
        let value = serde_json::from_str::<T>(&text_response.text).map_err(|error| {
            generation_failure(
                context.provider,
                context.requested_model,
                started,
                ModelError::new(
                    ModelErrorKind::Protocol,
                    format!(
                        "provider returned invalid strict text JSON after {}: {error}; parse_class={}; finish_reason={}; status_class={}; bytes={}",
                        context.reason,
                        structured_decode_class(&error),
                        text_response.finish_reason.as_deref().unwrap_or("unknown"),
                        terminal_status_class(text_response.finish_reason.as_deref()),
                        text_response.text.len(),
                    ),
                )
                .with_provider_attempts(
                    context
                        .attempts_before_text
                        .saturating_add(text_response.provider_attempts),
                ),
            )
            .local_output_decode()
        })?;
        let usage = context
            .prior_usage
            .map(|usage| add_usage(usage, &text_response.usage))
            .unwrap_or_else(|| text_response.usage.clone());
        Ok((
            value,
            GenerationObservation {
                provider: context.provider,
                model: text_response.model,
                usage,
                latency_ms: started.elapsed().as_millis(),
                provider_attempts: context
                    .attempts_before_text
                    .saturating_add(text_response.provider_attempts),
                cost_usd: None,
            },
        ))
    }

    let first = match adapter.generate(request.clone()).await {
        Ok(response) => response,
        Err(error) if error.kind == ModelErrorKind::UnsupportedCapability => {
            let Some(schema) = schema.as_ref() else {
                return Err(generation_failure(
                    provider,
                    requested_model,
                    started,
                    error,
                ));
            };
            let primary_attempts = error.provider_attempts;
            let fallback = fallback_request(&request, schema, ModelOutputFormat::JsonObject);
            let second = match adapter.generate(fallback).await {
                Ok(response) => response,
                Err(fallback_error)
                    if fallback_error.kind == ModelErrorKind::UnsupportedCapability =>
                {
                    let attempts_before_text =
                        primary_attempts.saturating_add(fallback_error.provider_attempts);
                    return text_capability_fallback(
                        adapter,
                        started,
                        TextFallbackContext {
                            provider,
                            requested_model,
                            request: &request,
                            schema,
                            attempts_before_text,
                            prior_usage: None,
                            reason: "provider schema and JSON-object capability failures",
                        },
                    )
                    .await;
                }
                Err(fallback_error) => {
                    let attempts =
                        primary_attempts.saturating_add(fallback_error.provider_attempts);
                    return Err(generation_failure(
                        provider,
                        requested_model,
                        started,
                        ModelError::new(
                            fallback_error.kind,
                            format!(
                                "structured planner fallback failed after provider schema capability failure: {fallback_error}"
                            ),
                        )
                        .with_provider_attempts(attempts),
                    ));
                }
            };
            let (value, normalized) =
                parse_single_typed_json::<T>(&second.text).map_err(|second_error| {
                    generation_failure(
                        provider,
                        requested_model,
                        started,
                        ModelError::new(
                            ModelErrorKind::Protocol,
                            format!(
                                "provider returned invalid structured planner JSON after schema capability fallback: {second_error}; second_parse_class={}; second_finish_reason={}; second_status_class={}; second_bytes={}",
                                structured_decode_class(&second_error),
                                second.finish_reason.as_deref().unwrap_or("unknown"),
                                terminal_status_class(second.finish_reason.as_deref()),
                                second.text.len(),
                            ),
                        )
                        .with_provider_attempts(
                            primary_attempts.saturating_add(second.provider_attempts),
                        ),
                    )
                    .local_output_decode()
                })?;
            if normalized {
                eprintln!(
                    "{provider} structured planner normalization: ignored non-JSON trailing text after one complete typed object"
                );
            }
            return Ok((
                value,
                GenerationObservation {
                    provider,
                    model: second.model,
                    usage: second.usage,
                    latency_ms: started.elapsed().as_millis(),
                    provider_attempts: primary_attempts.saturating_add(second.provider_attempts),
                    cost_usd: None,
                },
            ));
        }
        Err(error) => {
            return Err(generation_failure(
                provider,
                requested_model,
                started,
                error,
            ));
        }
    };
    match parse_single_typed_json::<T>(&first.text) {
        Ok((value, normalized)) => {
            if normalized {
                eprintln!(
                    "{provider} structured planner normalization: ignored non-JSON trailing text after one complete typed object"
                );
            }
            Ok((
                value,
                GenerationObservation {
                    provider,
                    model: first.model,
                    usage: first.usage,
                    latency_ms: started.elapsed().as_millis(),
                    provider_attempts: first.provider_attempts,
                    cost_usd: None,
                },
            ))
        }
        Err(first_error) => {
            let Some(schema) = schema else {
                return Err(generation_failure(
                    provider,
                    requested_model,
                    started,
                    ModelError::new(
                        ModelErrorKind::Protocol,
                        format!(
                            "{first_error}; parse_class={}; finish_reason={}; status_class={}; bytes={}",
                            structured_decode_class(&first_error),
                            first.finish_reason.as_deref().unwrap_or("unknown"),
                            terminal_status_class(first.finish_reason.as_deref()),
                            first.text.len(),
                        ),
                    )
                    .with_provider_attempts(first.provider_attempts),
                )
                .local_output_decode());
            };
            let fallback = fallback_request(&request, &schema, ModelOutputFormat::JsonObject);
            let second = match adapter.generate(fallback).await {
                Ok(response) => response,
                Err(error) if error.kind == ModelErrorKind::UnsupportedCapability => {
                    let attempts_before_text = first
                        .provider_attempts
                        .saturating_add(error.provider_attempts);
                    return text_capability_fallback(
                        adapter,
                        started,
                        TextFallbackContext {
                            provider,
                            requested_model,
                            request: &request,
                            schema: &schema,
                            attempts_before_text,
                            prior_usage: Some(&first.usage),
                            reason: "invalid primary JSON and JSON-object capability failure",
                        },
                    )
                    .await;
                }
                Err(error) => {
                    let attempts = first
                        .provider_attempts
                        .saturating_add(error.provider_attempts);
                    return Err(generation_failure(
                        provider,
                        requested_model,
                        started,
                        ModelError::new(
                            error.kind,
                            format!(
                                "structured planner fallback failed after invalid first JSON: first_error={first_error}; first_parse_class={}; first_finish_reason={}; first_status_class={}; first_bytes={}; {error}",
                                structured_decode_class(&first_error),
                                first.finish_reason.as_deref().unwrap_or("unknown"),
                                terminal_status_class(first.finish_reason.as_deref()),
                                first.text.len(),
                            ),
                        )
                        .with_provider_attempts(attempts),
                    ));
                }
            };
            let (value, normalized) =
                parse_single_typed_json::<T>(&second.text).map_err(|second_error| {
                    generation_failure(
                        provider,
                        requested_model,
                        started,
                        ModelError::new(
                            ModelErrorKind::Protocol,
                            format!(
                                "provider returned invalid structured planner JSON after fallback: first_error={first_error}; first_parse_class={}; first_finish_reason={}; first_status_class={}; first_bytes={}; second_error={second_error}; second_parse_class={}; second_finish_reason={}; second_status_class={}; second_bytes={}",
                                structured_decode_class(&first_error),
                                first.finish_reason.as_deref().unwrap_or("unknown"),
                                terminal_status_class(first.finish_reason.as_deref()),
                                first.text.len(),
                                structured_decode_class(&second_error),
                                second.finish_reason.as_deref().unwrap_or("unknown"),
                                terminal_status_class(second.finish_reason.as_deref()),
                                second.text.len(),
                            ),
                        )
                        .with_provider_attempts(
                            first.provider_attempts.saturating_add(second.provider_attempts),
                        ),
                    )
                    .local_output_decode()
                })?;
            if normalized {
                eprintln!(
                    "{provider} structured planner normalization: ignored non-JSON trailing text after one complete typed object"
                );
            }
            Ok((
                value,
                GenerationObservation {
                    provider,
                    model: second.model,
                    usage: add_usage(&first.usage, &second.usage),
                    latency_ms: started.elapsed().as_millis(),
                    provider_attempts: first
                        .provider_attempts
                        .saturating_add(second.provider_attempts),
                    cost_usd: None,
                },
            ))
        }
    }
}

async fn generate_with_adapter(
    adapter: &dyn ModelAdapter,
    provider: &'static str,
    requested_model: &str,
    input: &HarnessInput,
    max_tokens: u32,
    seed: Option<u64>,
) -> Result<(ReasoningCandidate, GenerationObservation), GenerationFailure> {
    let recording = generation_usage::RecordingAdapter::new(adapter);
    let result = generate_with_adapter_inner(
        &recording,
        provider,
        requested_model,
        input,
        max_tokens,
        seed,
    )
    .await;
    recording.finish(result)
}

async fn generate_with_adapter_budgeted(
    adapter: &dyn ModelAdapter,
    provider: &'static str,
    requested_model: &str,
    input: &HarnessInput,
    max_tokens: u32,
    seed: Option<u64>,
    limits: usage_budget::GenerationLimits,
) -> Result<(ReasoningCandidate, GenerationObservation), GenerationFailure> {
    let recording = generation_usage::RecordingAdapter::with_limits(adapter, limits);
    let result = generate_with_adapter_inner(
        &recording,
        provider,
        requested_model,
        input,
        max_tokens,
        seed,
    )
    .await;
    recording.finish(result)
}

fn candidate_generation_request(
    input: &HarnessInput,
    gemini_schema: bool,
    max_tokens: u32,
    seed: Option<u64>,
    json_fallback: bool,
) -> Result<ModelRequest, serde_json::Error> {
    let mut request = build_candidate_request(input, Some(max_tokens), seed)?;
    let ModelOutputFormat::JsonSchema { schema, .. } = &mut request.output_format else {
        unreachable!("candidate builder must supply its model-facing schema");
    };
    *schema = if gemini_schema {
        // Keep the model-facing DTO as the single source of truth. Inline
        // nonrecursive references and omit dialect metadata on this wire
        // path only; never weaken the local candidate decoder.
        let generated = schemars::generate::SchemaSettings::draft2020_12()
            .with(|settings| {
                settings.inline_subschemas = true;
                settings.meta_schema = None;
            })
            .into_generator()
            .into_root_schema_for::<ModelCandidate>();
        let mut value = serde_json::to_value(generated)?;
        if let Some(root) = value.as_object_mut() {
            root.remove("title");
        }
        value
    } else {
        serde_json::to_value(schema_for!(ModelCandidate))?
    };
    let schema_text = serde_json::to_string_pretty(schema)?;
    const SHAPE: &str = "Return a candidate instance, not a JSON Schema or an example wrapper. The top-level object must include a claims array. If you cannot propose any claims, explicitly return claims: [].";
    request.system = Some(format!(
        "{}\n{SHAPE}",
        request.system.as_deref().unwrap_or_default()
    ));
    request.task.push_str(&format!("\n\n{SHAPE}"));
    if gemini_schema && json_fallback {
        // A generic object schema permits {}. Keep the actual candidate
        // constraints on the bounded retry, without embedding a second
        // copy of the schema in the task. No semantic repair of invalid JSON.
        request.task.push_str("\n\nThe previous response was invalid. Return one concise candidate object with the required claims array and no prose.");
    } else if json_fallback {
        request.output_format = ModelOutputFormat::JsonObject;
        request.task = format!(
            "JSON Schema:\n{schema_text}\n\n{}\n\nReturn exactly one JSON object conforming to the schema and no prose.",
            request.task
        );
    }
    Ok(request)
}

async fn generate_with_adapter_inner(
    adapter: &dyn ModelAdapter,
    provider: &'static str,
    requested_model: &str,
    input: &HarnessInput,
    max_tokens: u32,
    seed: Option<u64>,
) -> Result<(ReasoningCandidate, GenerationObservation), GenerationFailure> {
    let started = Instant::now();
    let gemini_schema = provider == "google" && requested_model.starts_with("gemini-");
    let request = candidate_generation_request(input, gemini_schema, max_tokens, seed, false)
        .map_err(|error| {
            generation_failure(
                provider,
                requested_model,
                started,
                ModelError::new(ModelErrorKind::Protocol, error.to_string()),
            )
        })?;
    let first = adapter
        .generate(request)
        .await
        .map_err(|error| generation_failure(provider, requested_model, started, error))?;
    let (candidate, response, provider_attempts, usage) = match parse_candidate_json(&first.text) {
        Ok((candidate, ignored_trailing_text)) => {
            if ignored_trailing_text {
                eprintln!(
                    "{provider} candidate normalization: ignored non-JSON trailing text after one complete candidate object"
                );
            }
            let usage = first.usage.clone();
            (candidate, first.clone(), first.provider_attempts, usage)
        }
        Err(first_error) => {
            let fallback =
                candidate_generation_request(input, gemini_schema, max_tokens, seed, true)
                    .map_err(|error| {
                        generation_failure(
                            provider,
                            requested_model,
                            started,
                            ModelError::new(ModelErrorKind::Protocol, error.to_string()),
                        )
                    })?;
            let second = adapter.generate(fallback).await.map_err(|error| {
                let kind = error.kind;
                generation_failure(
                    provider,
                    requested_model,
                    started,
                    ModelError::new(
                        kind,
                        format!(
                            "{provider} structured-output fallback failed after invalid first candidate (finish_reason={}, bytes={}): {error}",
                            first.finish_reason.as_deref().unwrap_or("unknown"),
                            first.text.len(),
                        ),
                    )
                    .with_provider_attempts(
                        first.provider_attempts.saturating_add(error.provider_attempts),
                    ),
                )
            })?;
            let (candidate, ignored_trailing_text) = parse_candidate_json(&second.text)
                .map_err(|second_error| {
                    generation_failure(
                        provider,
                        requested_model,
                        started,
                        ModelError::new(
                            ModelErrorKind::Protocol,
                            format!(
                                "provider returned invalid candidate JSON after structured-output fallback: first_error={first_error}; first_finish_reason={}; first_bytes={}; second_error={second_error}; second_finish_reason={}; second_bytes={}",
                                first.finish_reason.as_deref().unwrap_or("unknown"),
                                first.text.len(),
                                second.finish_reason.as_deref().unwrap_or("unknown"),
                                second.text.len(),
                            ),
                        ),
                    )
                    .local_output_decode()
                })?;
            if ignored_trailing_text {
                eprintln!(
                    "{provider} fallback candidate normalization: ignored non-JSON trailing text after one complete candidate object"
                );
            }
            let usage = add_usage(&first.usage, &second.usage);
            let provider_attempts = first
                .provider_attempts
                .saturating_add(second.provider_attempts);
            (candidate, second, provider_attempts, usage)
        }
    };
    let latency_ms = started.elapsed().as_millis();
    Ok((
        candidate,
        GenerationObservation {
            provider,
            model: response.model,
            usage,
            latency_ms,
            provider_attempts,
            cost_usd: None,
        },
    ))
}

struct FinalRenderCall<'a> {
    provider: &'static str,
    requested_model: &'a str,
    task: &'a str,
    artifact: &'a ReasoningArtifact,
    verdict: Verdict,
    max_tokens: u32,
    seed: Option<u64>,
}

#[cfg(test)]
async fn render_final_with_adapter(
    adapter: &dyn ModelAdapter,
    call: FinalRenderCall<'_>,
) -> Result<(FinalAnswerCandidate, GenerationObservation), GenerationFailure> {
    let recording = generation_usage::RecordingAdapter::new(adapter);
    let result = render_final_with_adapter_inner(&recording, call).await;
    recording.finish(result)
}

async fn render_final_with_adapter_budgeted(
    adapter: &dyn ModelAdapter,
    call: FinalRenderCall<'_>,
    limits: usage_budget::GenerationLimits,
) -> Result<(FinalAnswerCandidate, GenerationObservation), GenerationFailure> {
    let recording = generation_usage::RecordingAdapter::with_limits(adapter, limits);
    let result = render_final_with_adapter_inner(&recording, call).await;
    recording.finish(result)
}

async fn render_final_with_adapter_inner(
    adapter: &dyn ModelAdapter,
    call: FinalRenderCall<'_>,
) -> Result<(FinalAnswerCandidate, GenerationObservation), GenerationFailure> {
    let FinalRenderCall {
        provider,
        requested_model,
        task,
        artifact,
        verdict,
        max_tokens,
        seed,
    } = call;
    let started = Instant::now();
    let request = build_final_answer_request(task, artifact, verdict, Some(max_tokens), seed)
        .map_err(|error| {
            generation_failure(
                provider,
                requested_model,
                started,
                ModelError::new(ModelErrorKind::Protocol, error.to_string()),
            )
        })?;
    let request = final_render_compaction::compact(request, task, artifact, verdict, false)
        .map_err(|error| {
            generation_failure(
                provider,
                requested_model,
                started,
                ModelError::new(ModelErrorKind::Protocol, error),
            )
        })?;
    let first = adapter
        .generate(request)
        .await
        .map_err(|error| generation_failure(provider, requested_model, started, error))?;
    let (answer, response, provider_attempts, usage) = match parse_final_answer_json(&first.text) {
        Ok((answer, ignored_trailing_text)) => {
            if ignored_trailing_text {
                eprintln!(
                    "{provider} final-answer normalization: ignored non-JSON trailing text after one complete object"
                );
            }
            let usage = first.usage.clone();
            (answer, first.clone(), first.provider_attempts, usage)
        }
        Err(first_error) => {
            let fallback = build_final_answer_json_fallback_request(
                task,
                artifact,
                verdict,
                Some(max_tokens),
                seed,
            )
            .map_err(|error| {
                generation_failure(
                    provider,
                    requested_model,
                    started,
                    ModelError::new(ModelErrorKind::Protocol, error.to_string()),
                )
            })?;
            let fallback = final_render_compaction::compact(
                fallback, task, artifact, verdict, true,
            )
            .map_err(|error| {
                generation_failure(
                    provider,
                    requested_model,
                    started,
                    ModelError::new(ModelErrorKind::Protocol, error),
                )
            })?;
            let second = adapter.generate(fallback).await.map_err(|error| {
                generation_failure(
                    provider,
                    requested_model,
                    started,
                    ModelError::new(
                        error.kind,
                        format!(
                            "{provider} final-answer fallback failed after invalid first response (finish_reason={}, bytes={}): {error}",
                            first.finish_reason.as_deref().unwrap_or("unknown"),
                            first.text.len(),
                        ),
                    )
                    .with_provider_attempts(
                        first.provider_attempts.saturating_add(error.provider_attempts),
                    ),
                )
            })?;
            let (answer, ignored_trailing_text) = parse_final_answer_json(&second.text).map_err(
                |second_error| {
                    generation_failure(
                        provider,
                        requested_model,
                        started,
                        ModelError::new(
                            ModelErrorKind::Protocol,
                            format!(
                                "provider returned invalid final-answer JSON after fallback: first_error={first_error}; second_error={second_error}"
                            ),
                        ),
                    )
                    .local_output_decode()
                },
            )?;
            if ignored_trailing_text {
                eprintln!(
                    "{provider} fallback final-answer normalization: ignored non-JSON trailing text after one complete object"
                );
            }
            let usage = add_usage(&first.usage, &second.usage);
            let provider_attempts = first
                .provider_attempts
                .saturating_add(second.provider_attempts);
            (answer, second, provider_attempts, usage)
        }
    };
    Ok((
        answer,
        GenerationObservation {
            provider,
            model: response.model,
            usage,
            latency_ms: started.elapsed().as_millis(),
            provider_attempts,
            cost_usd: None,
        },
    ))
}

fn parse_final_answer_json(text: &str) -> Result<(FinalAnswerCandidate, bool), serde_json::Error> {
    parse_single_typed_json(text)
}

#[derive(Debug, Clone, Serialize)]
struct GenerationFailure {
    #[serde(skip_serializing_if = "Option::is_none")]
    usage: Option<Box<ModelUsage>>,
    provider: &'static str,
    model: String,
    latency_ms: u128,
    provider_attempts: u32,
    failure_class: &'static str,
    message: String,
    #[serde(skip)]
    local_model_output_decode: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_output_diagnostic: Option<ModelOutputDiagnostic>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ModelOutputPhase {
    InitialCandidate,
    CandidateRegeneration,
    InvestigationPlan,
    InvestigationIntent,
    InvestigationAction,
    FinalRender,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ModelOutputOrigin {
    LocalModelOutputDecode,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
struct ModelOutputDiagnostic {
    origin: ModelOutputOrigin,
    phase: ModelOutputPhase,
}

impl GenerationFailure {
    fn local_output_decode(mut self) -> Self {
        self.local_model_output_decode = true;
        self
    }

    fn at_model_output_phase(mut self, phase: ModelOutputPhase) -> Self {
        if self.local_model_output_decode && self.failure_class == "protocol" {
            self.model_output_diagnostic = Some(ModelOutputDiagnostic {
                origin: ModelOutputOrigin::LocalModelOutputDecode,
                phase,
            });
        }
        self
    }

    fn clear_model_output_diagnostic(&mut self) {
        self.local_model_output_decode = false;
        self.model_output_diagnostic = None;
    }
}

fn generation_failure(
    provider: &'static str,
    requested_model: &str,
    started: Instant,
    error: ModelError,
) -> GenerationFailure {
    GenerationFailure {
        usage: None,
        provider,
        model: requested_model.to_string(),
        latency_ms: started.elapsed().as_millis(),
        provider_attempts: error.provider_attempts,
        failure_class: model_error_class(error.kind),
        message: error.to_string(),
        local_model_output_decode: false,
        model_output_diagnostic: None,
    }
}

fn model_error_class(kind: ModelErrorKind) -> &'static str {
    match kind {
        ModelErrorKind::Credentials => "credentials",
        ModelErrorKind::Transport => "transport",
        ModelErrorKind::Provider => "provider_error",
        ModelErrorKind::RateLimit => "rate_limit",
        ModelErrorKind::Quota => "quota",
        ModelErrorKind::ProviderUnavailable => "provider_unavailable",
        ModelErrorKind::Timeout => "timeout",
        ModelErrorKind::Protocol => "protocol",
        ModelErrorKind::UnsupportedCapability => "unsupported_capability",
    }
}

fn semantic_runtime_error_class(error: &SemanticRuntimeError) -> &'static str {
    match error {
        SemanticRuntimeError::InvalidRequestedModel | SemanticRuntimeError::Decidability(_) => {
            "invalid_request"
        }
        SemanticRuntimeError::Materialization(error) => {
            let class: MaterializationFailureClass = classify_materialization_failure(error);
            match class {
                MaterializationFailureClass::StudySetup => "invalid_request",
                _ => class.as_str(),
            }
        }
        SemanticRuntimeError::Baseline(error) => error
            .model_error_kind()
            .map(model_error_class)
            .unwrap_or("materialization_protocol"),
    }
}

fn format_generation_failure(failure: &GenerationFailure) -> String {
    format!(
        "provider={} model={} failure_class={} provider_attempts={} latency_ms={}: {}",
        failure.provider,
        failure.model,
        failure.failure_class,
        failure.provider_attempts,
        failure.latency_ms,
        failure.message
    )
}

// Model-only DTOs keep a closed response contract. Stored/public candidates
// retain their legacy defaults and serialization contract in the core crate.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ModelCandidate {
    claims: Vec<ModelCandidateClaim>,
    #[serde(default)]
    inferences: Vec<ModelCandidateInference>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ModelCandidateClaim {
    id: String,
    statement: String,
    proposed_state: reasoning_harness_core::EpistemicState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proposition: Option<ModelCandidateProposition>,
    #[serde(default)]
    evidence_ids: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ModelCandidateProposition {
    key: String,
    value: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ModelCandidateInference {
    id: String,
    #[serde(default)]
    premise_claim_ids: Vec<String>,
    conclusion_claim_id: String,
    method: String,
}

fn parse_candidate_json(text: &str) -> Result<(ReasoningCandidate, bool), serde_json::Error> {
    // Serde's derived struct decoder also accepts positional JSON arrays. The
    // model-facing schema requires objects, so enforce that boundary before
    // typed decoding (which still detects duplicate and unknown fields).
    let (wire, _) = parse_single_typed_json::<serde_json::Value>(text)?;
    let invalid_object = || {
        <serde_json::Error as serde::de::Error>::custom(
            "model candidate and its claim, proposition, and inference entries must be JSON objects",
        )
    };
    let object = wire.as_object().ok_or_else(invalid_object)?;
    if let Some(claims) = object.get("claims").and_then(serde_json::Value::as_array) {
        for claim in claims {
            let claim = claim.as_object().ok_or_else(invalid_object)?;
            // Serde unit enums also accept singleton maps, although the
            // model-facing epistemic-state schema only permits strings.
            if let Some(state) = claim.get("proposed_state")
                && !state.is_string()
            {
                return Err(<serde_json::Error as serde::de::Error>::custom(
                    "model candidate proposed_state must be a JSON string",
                ));
            }
            if let Some(proposition) = claim.get("proposition")
                && !proposition.is_null()
                && !proposition.is_object()
            {
                return Err(invalid_object());
            }
        }
    }
    if let Some(inferences) = object
        .get("inferences")
        .and_then(serde_json::Value::as_array)
    {
        for inference in inferences {
            if !inference.is_object() {
                return Err(invalid_object());
            }
        }
    }
    let (candidate, normalized) = parse_single_typed_json::<ModelCandidate>(text)?;
    Ok((
        ReasoningCandidate {
            claims: candidate
                .claims
                .into_iter()
                .map(|claim| reasoning_harness_core::CandidateClaim {
                    id: claim.id,
                    statement: claim.statement,
                    proposed_state: claim.proposed_state,
                    proposition: claim.proposition.map(|proposition| Proposition {
                        key: proposition.key,
                        value: proposition.value,
                    }),
                    evidence_ids: claim.evidence_ids,
                })
                .collect(),
            inferences: candidate
                .inferences
                .into_iter()
                .map(|inference| reasoning_harness_core::Inference {
                    id: inference.id,
                    premise_claim_ids: inference.premise_claim_ids,
                    conclusion_claim_id: inference.conclusion_claim_id,
                    method: inference.method,
                })
                .collect(),
        },
        normalized,
    ))
}

#[derive(Debug, Subcommand)]
enum SessionCommand {
    /// List managed interactive sessions without exposing their backing file paths.
    List {
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Export one managed session to a new private JSON file without removing the original.
    Export {
        id: String,
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Delete one managed session. Use --dry-run to preview; mutation requires confirmation or --yes.
    Delete {
        id: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Purge managed sessions by explicit scope. --all also removes corrupt/incompatible managed-session JSON files.
    Purge {
        #[arg(long, conflicts_with = "older_than_days")]
        all: bool,
        #[arg(long, value_name = "DAYS", conflicts_with = "all")]
        older_than_days: Option<u64>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Start a persisted natural-language reasoning session and checkpoint it after the first turn.
    Start {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_name = "THREAD_ID")]
        id: Option<String>,
        #[command(flatten)]
        natural: Box<NaturalArgs>,
    },
    /// Inspect persisted Harness-owned state without invoking any provider or external adapter.
    Inspect {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Resume an interrupted session without replaying external acquisition.
    Resume {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Add untrusted files or explicit structured facts, then re-run the native verification path.
    Add {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_name = "PATH")]
        file: Vec<PathBuf>,
        #[arg(long, value_name = "KEY=VALUE")]
        fact: Vec<String>,
        #[arg(long, value_name = "KEY=VALUE")]
        hypothesis: Vec<String>,
        #[arg(long)]
        seed: Option<u64>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Correct one prior explicit premise, invalidate stale state, and re-run verification.
    Correct {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_name = "KEY=VALUE")]
        premise: String,
        #[arg(long)]
        seed: Option<u64>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Fork an immutable or active history from a safe checkpoint into a new independent lineage.
    Fork {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_name = "CHECKPOINT_ID")]
        checkpoint: Option<String>,
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
        #[arg(long, value_name = "THREAD_ID")]
        new_id: String,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Finalize the current historical thread; further work must fork a prior checkpoint.
    Close {
        #[arg(long, value_name = "PATH")]
        store: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Subcommand)]
enum TrustCommand {
    /// Inspect trust for the current project or an explicit project directory.
    Status {
        #[arg(long, value_name = "DIR")]
        project: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Trust the current executable/acquisition project configuration fingerprint.
    Add {
        #[arg(long, value_name = "DIR")]
        project: Option<PathBuf>,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// List persisted project trust records.
    List {
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Revoke trust for one project, or all persisted project trust records.
    Revoke {
        #[arg(long, value_name = "DIR", conflicts_with = "all")]
        project: Option<PathBuf>,
        #[arg(long)]
        all: bool,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRuntimeIdentity {
    natural_output_contract: String,
    exposed_text_policy_id: String,
    reasoning_thread_schema_version: u32,
    provider: Provider,
    model: String,
    max_tokens: u32,
    safety_profile: AnswerSafetyProfileArg,
    safety_configuration_id: String,
    continuation_policy_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start_resolver_adapter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start_resolver_admission: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start_trusted_verifier: Option<String>,
    #[serde(default)]
    config_sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer_context: Option<answer_context::Config>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acquisition_coverage_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acquisition_plan: Option<acquisition_coverage::Ledger>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionTurnRecord {
    turn_index: usize,
    checkpoint_id: String,
    finalization: FinalizationResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer_context: Option<answer_context::View>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acquisition_coverage: Option<acquisition_coverage::View>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionFile {
    schema_version: String,
    runtime: SessionRuntimeIdentity,
    thread: ReasoningThread,
    #[serde(default)]
    turns: Vec<SessionTurnRecord>,
}

#[derive(Debug, Serialize)]
struct SessionOperationOutput {
    session_contract: &'static str,
    operation: &'static str,
    runtime: SessionRuntimeIdentity,
    thread_id: String,
    root_thread_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_thread_id: Option<String>,
    status: ReasoningThreadStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    checkpoint_id: Option<String>,
    turns: usize,
    events: usize,
    recorded_resolution_attempts: usize,
    external_calls_replayed: u64,
    pending_revalidation: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    finalization: Option<FinalizationResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    answer_context: Option<answer_context::View>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acquisition_coverage: Option<acquisition_coverage::View>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ExampleTopic {
    OneShot,
    Interactive,
    Sessions,
    Files,
    Json,
    Auth,
    Mcp,
    Update,
    Research,
}

fn example_text(topic: Option<ExampleTopic>) -> &'static str {
    match topic {
        None => {
            r#"Common examples:
  reason setup
  reason "Compare the evidence and explain what is still unresolved"
  reason
  reason --continue
  reason --file incident.txt "What does this evidence support?"

More examples:
  reason examples one-shot
  reason examples interactive
  reason examples sessions
  reason examples files
  reason examples json
  reason examples auth
  reason examples mcp
  reason examples update
  reason examples research"#
        }
        Some(ExampleTopic::OneShot) => {
            r#"One-shot reasoning:
  reason "Explain the likely cause and distinguish verified facts from unresolved points"
  reason --provider mistral --model ministral-8b-latest "Check this claim""#
        }
        Some(ExampleTopic::Interactive) => {
            r#"Interactive use:
  reason
  reason --plain
  reason --ephemeral

Inside the REPL, /add PATH adds untrusted file context. Ctrl+C safely cancels active work."#
        }
        Some(ExampleTopic::Sessions) => {
            r#"Managed sessions:
  reason --continue
  reason --resume
  reason --resume SESSION_ID
  reason session list

Use `reason help session` for low-level typed session-file operations."#
        }
        Some(ExampleTopic::Files) => {
            r#"Files are untrusted context unless separately verified:
  reason --file notes.txt "Summarize what these notes support"
  reason --file a.txt --file b.txt "Compare these inputs""#
        }
        Some(ExampleTopic::Json) => {
            r#"Automation / JSON:
  reason --format json "Check this claim"
  reason session list --format json
  reason update --check --format json

JSON and piped modes stay non-interactive and decoration-free."#
        }
        Some(ExampleTopic::Auth) => {
            r#"First-run setup and credentials:
  reason setup
  reason auth --help
  reason models
  reason model --help
  reason config sources

Credentials stay in the native OS credential store; config is non-secret."#
        }
        Some(ExampleTopic::Mcp) => {
            r#"Manage one active local or remote read-only MCP acquisition source:
  reason mcp add inventory --program /path/to/server --tool lookup
  reason mcp test inventory
  reason mcp add-remote docs --endpoint https://mcp.example.com/mcp --tool search --client-id https://client.example.com/reason.json --scope mcp:read --replace
  reason mcp login docs
  reason mcp login docs --no-browser
  reason mcp status docs
  reason mcp test docs
  reason mcp inspect docs
  reason mcp logout docs
  reason mcp remove docs

OAuth tokens stay in the native OS credential store and are never written to Reason config. Managed acquisition remains read-only and non-promoting: MCP output is data, not authority.

This is separate from the optional `reason-mcp` binary, which exposes Reason itself to external MCP clients:
  reason-mcp --reason-command /path/to/reason"#
        }
        Some(ExampleTopic::Update) => {
            r#"Updates:
  reason update --check
  reason update
  reason update --rollback VERSION

Use `reason help update` for provenance, confirmation, and rollback controls."#
        }
        Some(ExampleTopic::Research) => {
            r#"Advanced / research surfaces remain available:
  reason help run
  reason help semantic-check
  reason help verify
  reason help schema
  reason help eval
  reason help eval-resolution
  reason help eval-judges

These are explicit structured/research surfaces; ordinary use starts with a natural-language task."#
        }
    }
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Manage provider credentials in the native OS credential store.
    Auth {
        #[command(subcommand)]
        command: auth::AuthCommand,
    },
    /// Diagnose installation, configuration, credentials, runtime readiness, and recovery surfaces.
    Doctor(doctor::DoctorArgs),
    /// Discover curated provider/model choices and inspect the configured default.
    Models {
        #[arg(value_enum)]
        provider: Option<Provider>,
        #[arg(long)]
        configured: bool,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Manage the persisted default provider/model selection.
    Model {
        #[command(subcommand)]
        command: model_catalog::ModelCommand,
    },
    /// Inspect and edit safe non-secret CLI configuration.
    Config {
        #[command(subcommand)]
        command: config_commands::ConfigCommand,
    },
    /// Manage the local read-only MCP acquisition source in user configuration.
    Mcp {
        #[command(subcommand)]
        command: mcp_commands::McpCommand,
    },
    /// Configure provider, credential, model default, and readiness for first use.
    Setup(setup::SetupArgs),
    /// Check or apply a provenance-verified Reason CLI update.
    Update(lifecycle::UpdateArgs),
    /// Remove the Reason CLI binary with explicit data/credential retention controls.
    Uninstall(lifecycle::UninstallArgs),
    /// Inspect, add, or revoke project configuration trust.
    Trust {
        #[command(subcommand)]
        command: TrustCommand,
    },
    /// Persist and continue typed natural-language reasoning sessions.
    Session {
        #[command(subcommand)]
        command: SessionCommand,
    },
    /// Show copy-paste examples for common workflows.
    Examples {
        #[arg(value_enum)]
        topic: Option<ExampleTopic>,
    },
    /// Generate shell completion code to stdout without changing shell configuration.
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
    /// Advanced: generate or load a candidate, then execute the harness-owned correctness process.
    Run {
        /// Harness-owned task and evidence JSON.
        #[arg(long)]
        input: PathBuf,
        /// Offline candidate JSON. Mutually exclusive with --provider.
        #[arg(long)]
        candidate: Option<PathBuf>,
        /// Trusted verification receipts JSON array. Never sent to the model.
        #[arg(long)]
        receipts: Option<PathBuf>,
        /// Live candidate generator. Mutually exclusive with --candidate.
        #[arg(long, value_enum)]
        provider: Option<Provider>,
        /// Provider model identifier used for live candidate generation. Required for live mode unless configured.
        #[arg(long)]
        model: Option<String>,
        /// Maximum candidate-generation tokens.
        #[arg(long)]
        max_tokens: Option<u32>,
        /// Optional provider random seed for repeatable research runs.
        #[arg(long)]
        seed: Option<u64>,
        /// Highest-precedence non-secret config file layered over project/user config.
        #[arg(long, value_name = "PATH", conflicts_with = "no_config")]
        config: Option<PathBuf>,
        /// Ignore user/project config for a hermetic invocation.
        #[arg(long)]
        no_config: bool,
        #[arg(long, value_enum)]
        format: Option<OutputFormat>,
    },
    /// Advanced: run the current semantic runtime without granting it final-verdict authority.
    SemanticCheck {
        /// Semantic request plus harness-owned artifact JSON. Use '-' for stdin.
        #[arg(long)]
        input: PathBuf,
        #[arg(long, value_enum)]
        provider: Provider,
        #[arg(long)]
        model: String,
        /// current is the adopted default; rollback selects the characterized previous profile. Legacy d3/v3 spellings remain accepted aliases.
        #[arg(long, value_enum, default_value_t = SemanticProfileArg::Current)]
        profile: SemanticProfileArg,
        #[arg(long, default_value_t = 256)]
        max_tokens: u32,
        #[arg(long)]
        seed: Option<u64>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// Advanced: deterministically validate a finalized ReasoningArtifact JSON file.
    Verify {
        artifact: PathBuf,
        #[arg(long, value_enum, default_value_t)]
        format: OutputFormat,
    },
    /// Advanced: print a versioned JSON Schema for a supported wire contract.
    Schema {
        #[arg(value_enum)]
        kind: SchemaKind,
    },
    /// RESEARCH/EVAL: Evaluate one artifact or a directory of benchmark fixtures.
    #[command(hide = true)]
    Eval {
        target: PathBuf,
        /// Optional live provider. Without this, fixture suites use recorded candidates.
        #[arg(long, value_enum)]
        provider: Option<Provider>,
        #[arg(long, default_value = "ministral-8b-latest")]
        model: String,
        #[arg(long, default_value_t = 1024)]
        max_tokens: u32,
        /// Base seed. Trial N uses base_seed + N for reproducible multi-trial runs.
        #[arg(long)]
        seed: Option<u64>,
        /// Number of live generations per fixture.
        #[arg(long, default_value_t = 1)]
        trials: usize,
        /// Maximum number of live fixture generations in flight.
        #[arg(long, default_value_t = 1)]
        concurrency: usize,
        /// Optional input-token price in USD per million tokens.
        #[arg(long)]
        input_cost_per_million: Option<f64>,
        /// Optional output-token price in USD per million tokens.
        #[arg(long)]
        output_cost_per_million: Option<f64>,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// RESEARCH/EVAL: Evaluate the deterministic bounded-resolution research scenarios.
    #[command(hide = true)]
    EvalResolution {
        /// Directory containing ResolutionBenchmarkFixture JSON scenarios.
        target: PathBuf,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
    /// RESEARCH/EVAL: Evaluate recorded or live soft semantic-judge calibration.
    #[command(hide = true)]
    EvalJudges {
        /// Directory containing SoftJudgeCalibrationFixture JSON cases.
        target: PathBuf,
        /// Optional live provider. Without this, committed recorded observations are used.
        #[arg(long, value_enum)]
        provider: Option<Provider>,
        /// Provider model identifier used for live semantic judging.
        #[arg(long, default_value = "ministral-8b-latest")]
        model: String,
        /// Maximum tokens for one soft-judge generation.
        #[arg(long, default_value_t = 256)]
        max_tokens: u32,
        /// Base random seed. Trial N uses base_seed + N.
        #[arg(long)]
        seed: Option<u64>,
        /// Number of live calibration trials. Recorded mode requires exactly one.
        #[arg(long, default_value_t = 1)]
        trials: usize,
        /// Maximum number of live semantic-judge fixture calls in flight within one trial.
        #[arg(long, default_value_t = 1)]
        concurrency: usize,
        #[arg(long, value_enum, default_value_t = OutputFormat::Json)]
        format: OutputFormat,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SemanticCheckInput {
    request: reasoning_harness_core::SoftJudgeRequest,
    artifact: ReasoningArtifact,
}

#[derive(Debug, Serialize)]
struct SemanticCheckConfiguration {
    provider: &'static str,
    requested_model: String,
    runtime: SemanticRuntimeIdentity,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
}

#[derive(Debug, Serialize)]
struct SemanticCheckFailure {
    failure_class: &'static str,
    message: String,
}

#[derive(Debug, Serialize)]
struct SemanticCheckOutput {
    input_contract: &'static str,
    configuration: SemanticCheckConfiguration,
    #[serde(skip_serializing_if = "Option::is_none")]
    observation: Option<SemanticRuntimeObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operational_failure: Option<SemanticCheckFailure>,
}

#[derive(Debug, Serialize)]
struct CliContractVersions {
    artifact: &'static str,
    candidate: &'static str,
    config: &'static str,
}

#[derive(Debug, Serialize)]
struct CliEnvelope<T> {
    schema_version: &'static str,
    command: &'static str,
    cli_version: &'static str,
    contracts: CliContractVersions,
    result: T,
}

#[derive(Debug, Serialize)]
struct SchemaOutput {
    contract_id: &'static str,
    schema: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct VerifyOutput<'a> {
    valid: bool,
    diagnostics: &'a [reasoning_harness_core::Diagnostic],
}

#[derive(Debug, Clone, Serialize)]
struct GenerationObservation {
    provider: &'static str,
    model: String,
    usage: ModelUsage,
    latency_ms: u128,
    provider_attempts: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost_usd: Option<f64>,
}

fn add_usage(left: &ModelUsage, right: &ModelUsage) -> ModelUsage {
    ModelUsage {
        input_tokens: add_optional(left.input_tokens, right.input_tokens),
        output_tokens: add_optional(left.output_tokens, right.output_tokens),
        total_tokens: add_optional(left.total_tokens, right.total_tokens),
    }
}

fn add_optional(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(left), Some(right)) => left.checked_add(right),
        _ => None,
    }
}

#[derive(Debug, Serialize)]
struct RunConfigurationObservation {
    mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolver_adapter: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolver_admission: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trusted_verifier: Option<&'static str>,
    output_format: OutputFormat,
    config_sources: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
struct RunOutput {
    configuration: RunConfigurationObservation,
    candidate: ReasoningCandidate,
    outcome: reasoning_harness_core::HarnessOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<GenerationObservation>,
}

#[derive(Debug, Clone, Serialize)]
struct NaturalContextObservation {
    files: Vec<String>,
    stdin_context_bytes: usize,
    trusted_facts: usize,
    hypotheses: usize,
    resolver_facts: usize,
}

#[derive(Debug, Serialize)]
struct NaturalSafetyObservation {
    render_round: usize,
    observation: AnswerSafetyObservation,
}

#[derive(Debug, Serialize)]
struct NaturalExposedTextObservation {
    policy_id: &'static str,
    renderer_text_exposed: bool,
}

#[derive(Debug, Serialize)]
struct NaturalInvestigationObservation {
    #[serde(skip_serializing_if = "Option::is_none")]
    telemetry: Option<InvestigationTelemetry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan_generation: Option<GenerationObservation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    action_generations: Vec<GenerationObservation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    intent_generations: Vec<GenerationObservation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    candidate_regenerations: Vec<GenerationObservation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recovered_candidate_regeneration_failures: Vec<GenerationFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_failure: Option<GenerationFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plan_rejection: Option<String>,
    completed_target_proposals_rejected: usize,
}

#[derive(Debug)]
struct NaturalInvestigationRun {
    candidate: ReasoningCandidate,
    outcome: HarnessOutcome,
    resolution_rounds: Vec<GroundedResolutionOutcome>,
    finalization_targets: Vec<Proposition>,
    coverage: acquisition_coverage::Ledger,
    observation: NaturalInvestigationObservation,
}

#[derive(Debug, Serialize)]
struct NaturalOutput {
    output_contract: &'static str,
    task: String,
    configuration: RunConfigurationObservation,
    safety_runtime: AnswerSafetyIdentity,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    safety_observations: Vec<NaturalSafetyObservation>,
    context: NaturalContextObservation,
    candidate: ReasoningCandidate,
    generation: GenerationObservation,
    usage: usage_budget::UsageReport,
    initial_outcome: HarnessOutcome,
    final_outcome: HarnessOutcome,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    resolution_rounds: Vec<GroundedResolutionOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    investigation: Option<NaturalInvestigationObservation>,
    finalization: FinalizationResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    answer_context: Option<answer_context::View>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acquisition_coverage: Option<acquisition_coverage::View>,
    #[serde(skip)]
    answer_context_config: Option<answer_context::Config>,
    exposed_text: NaturalExposedTextObservation,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rendering: Vec<GenerationObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rendering_failure: Option<GenerationFailure>,
}

#[derive(Debug)]
struct NaturalInputBuild {
    input: HarnessInput,
    context: NaturalContextObservation,
    resolver_facts: BTreeMap<String, String>,
}

#[derive(Debug)]
struct LocalFactStoreResolver {
    facts: BTreeMap<String, String>,
}

impl ResolutionResolver for LocalFactStoreResolver {
    fn name(&self) -> &'static str {
        "cli_local_fact_store"
    }

    fn class(&self) -> ResolverClass {
        ResolverClass::EvidenceAcquisition
    }

    fn resolve(
        &self,
        request: &ResolutionRequest,
        attempt_index: usize,
    ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
        let proposition = match &request.target {
            ResolutionTarget::Proposition { proposition } => Some(proposition),
            ResolutionTarget::EvidenceQualification { requirement } => {
                Some(&requirement.proposition)
            }
            ResolutionTarget::InvestigationQuestion { .. }
            | ResolutionTarget::CausalRelation { .. }
            | ResolutionTarget::ClaimRevision { .. }
            | ResolutionTarget::HumanReview { .. } => None,
        };
        let Some(proposition) = proposition else {
            return Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::NoResult,
                cost: ResolutionCost::default(),
            });
        };
        let Some(observed_value) = self.facts.get(&proposition.key) else {
            return Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::NoResult,
                cost: ResolutionCost::default(),
            });
        };
        let evidence = AcquiredEvidence {
            id: format!("cli-resolver-{attempt_index}-{}", proposition.key),
            source: "cli-local-fact-store".into(),
            observation: format!("{}={observed_value}", proposition.key),
            facts: BTreeMap::from([(proposition.key.clone(), observed_value.clone())]),
            acquisition_metadata: Default::default(),
        };
        Ok(ResolutionResolverOutput {
            contribution: ResolutionResolverContribution::AcquiredEvidence {
                evidence: vec![evidence],
            },
            cost: ResolutionCost::default(),
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ExplicitLocalFactAdmission;

impl EvidenceAdmissionPolicy for ExplicitLocalFactAdmission {
    fn admit(
        &self,
        resolver_name: &str,
        _request: &ResolutionRequest,
        acquired: &AcquiredEvidence,
    ) -> Result<Evidence, EvidenceAdmissionRejection> {
        if resolver_name != "cli_local_fact_store" || acquired.source != "cli-local-fact-store" {
            return Err(EvidenceAdmissionRejection::UntrustedSource);
        }
        Ok(Evidence {
            id: acquired.id.clone(),
            source: acquired.source.clone(),
            observation: acquired.observation.clone(),
            facts: acquired.facts.clone(),
            metadata: EvidenceMetadata {
                temporal: None,
                scope: None,
                provenance_class: Some("explicit_local_resolver".into()),
            },
        })
    }
}

fn reject_nonempty_session_stdin(operation: &str) -> Result<(), CliError> {
    if io::stdin().is_terminal() {
        return Ok(());
    }
    let mut first = [0u8; 1];
    let read = io::stdin()
        .read(&mut first)
        .map_err(|error| CliError::new("input", format!("session {operation} stdin: {error}")))?;
    if read == 0 {
        return Ok(());
    }
    Err(CliError::new(
        "input",
        match operation {
            "add" => "session add does not accept non-empty piped stdin; use --file so the added context is persisted explicitly".to_string(),
            _ => format!("session {operation} does not accept non-empty piped stdin"),
        },
    ))
}

fn parse_proposition_arg(value: &str, flag: &str) -> Result<Proposition, CliError> {
    let Some((key, value)) = value.split_once('=') else {
        return Err(CliError::new(
            "input",
            format!("{flag} expects KEY=VALUE, got {value:?}"),
        ));
    };
    let key = key.trim();
    let value = value.trim();
    if key.is_empty() || value.is_empty() {
        return Err(CliError::new(
            "input",
            format!("{flag} requires non-empty KEY and VALUE"),
        ));
    }
    Ok(Proposition {
        key: key.into(),
        value: value.into(),
    })
}

fn build_natural_input(args: &NaturalArgs, task: &str) -> Result<NaturalInputBuild, CliError> {
    let mut evidence = Vec::new();
    let mut files = Vec::new();
    let mut total_context_bytes = 0usize;

    for (index, path) in args.file.iter().enumerate() {
        let metadata = fs::metadata(path)
            .map_err(|error| CliError::new("input", format!("{}: {error}", path.display())))?;
        if !metadata.is_file() {
            return Err(CliError::new(
                "input",
                format!("{}: --file requires a regular file", path.display()),
            ));
        }
        if metadata.len() > MAX_CONTEXT_FILE_BYTES {
            return Err(CliError::new(
                "input",
                format!(
                    "{}: context file exceeds {} bytes",
                    path.display(),
                    MAX_CONTEXT_FILE_BYTES
                ),
            ));
        }
        let text = fs::read_to_string(path)
            .map_err(|error| CliError::new("input", format!("{}: {error}", path.display())))?;
        total_context_bytes = total_context_bytes
            .checked_add(text.len())
            .ok_or_else(|| CliError::new("input", "context byte count overflow"))?;
        if total_context_bytes > MAX_CONTEXT_TOTAL_BYTES {
            return Err(CliError::new(
                "input",
                format!("total --file/stdin context exceeds {MAX_CONTEXT_TOTAL_BYTES} bytes"),
            ));
        }
        files.push(path.display().to_string());
        evidence.push(Evidence {
            id: format!("context-file-{index}"),
            source: path.display().to_string(),
            observation: text,
            facts: BTreeMap::new(),
            metadata: EvidenceMetadata {
                temporal: None,
                scope: None,
                provenance_class: Some("untrusted_context".into()),
            },
        });
    }

    for (index, text) in args.interactive_context.iter().enumerate() {
        total_context_bytes = total_context_bytes
            .checked_add(text.len())
            .ok_or_else(|| CliError::new("input", "context byte count overflow"))?;
        if total_context_bytes > MAX_CONTEXT_TOTAL_BYTES {
            return Err(CliError::new(
                "input",
                format!(
                    "total --file/stdin/interactive context exceeds {MAX_CONTEXT_TOTAL_BYTES} bytes"
                ),
            ));
        }
        evidence.push(Evidence {
            id: format!("interactive-context-{index}"),
            source: "interactive-session".into(),
            observation: text.clone(),
            facts: BTreeMap::new(),
            metadata: EvidenceMetadata {
                temporal: None,
                scope: None,
                provenance_class: Some("untrusted_context".into()),
            },
        });
    }

    let mut stdin_context_bytes = 0usize;
    if !io::stdin().is_terminal() {
        let remaining = MAX_CONTEXT_TOTAL_BYTES.saturating_sub(total_context_bytes);
        let mut stdin = io::stdin()
            .lock()
            .take((remaining as u64).saturating_add(1));
        let mut text = String::new();
        stdin
            .read_to_string(&mut text)
            .map_err(|error| CliError::new("input", format!("stdin context: {error}")))?;
        if text.len() > remaining {
            return Err(CliError::new(
                "input",
                format!("total --file/stdin context exceeds {MAX_CONTEXT_TOTAL_BYTES} bytes"),
            ));
        }
        if !text.trim().is_empty() {
            stdin_context_bytes = text.len();
            evidence.push(Evidence {
                id: "context-stdin".into(),
                source: "stdin".into(),
                observation: text,
                facts: BTreeMap::new(),
                metadata: EvidenceMetadata {
                    temporal: None,
                    scope: None,
                    provenance_class: Some("untrusted_context".into()),
                },
            });
        }
    }

    for (index, raw) in args.fact.iter().enumerate() {
        let proposition = parse_proposition_arg(raw, "--fact")?;
        evidence.push(Evidence {
            id: format!("cli-fact-{index}"),
            source: "cli:--fact".into(),
            observation: format!("{}={}", proposition.key, proposition.value),
            facts: BTreeMap::from([(proposition.key.clone(), proposition.value.clone())]),
            metadata: EvidenceMetadata {
                temporal: None,
                scope: None,
                provenance_class: Some("explicit_user_fact".into()),
            },
        });
    }

    let hypotheses = args
        .hypothesis
        .iter()
        .map(|raw| parse_proposition_arg(raw, "--hypothesis"))
        .collect::<Result<Vec<_>, _>>()?;
    let resolver_facts = args
        .resolver_fact
        .iter()
        .map(|raw| parse_proposition_arg(raw, "--resolver-fact"))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|proposition| (proposition.key, proposition.value))
        .collect::<BTreeMap<_, _>>();

    Ok(NaturalInputBuild {
        input: HarnessInput {
            task: task.into(),
            evidence,
            hypotheses,
            assumptions: vec![],
            evidence_requirements: vec![],
            authority_policy: Default::default(),
        },
        context: NaturalContextObservation {
            files,
            stdin_context_bytes,
            trusted_facts: args.fact.len(),
            hypotheses: args.hypothesis.len(),
            resolver_facts: resolver_facts.len(),
        },
        resolver_facts,
    })
}

fn run_standard_grounding(
    input: HarnessInput,
    candidate: ReasoningCandidate,
) -> Result<HarnessOutcome, CliError> {
    let structured_verifier = structured_fact_verifier_for_input(&input);
    let passes: Vec<Box<dyn reasoning_harness_core::Pass>> = vec![
        Box::new(AdversarialDiscoveryPass::new(vec![Box::new(
            StructuredFactConflictDetector,
        )])),
        Box::new(EvidenceQualificationPass),
        Box::new(VerificationPass::new(vec![structured_verifier])),
        Box::new(TrustedVerificationPass::new(vec![])),
        Box::new(FiveWhysRestatementPass),
        Box::new(AssumptionDiscoveryPass),
    ];
    run_harness(input, candidate, &passes, &StrictAcceptancePolicy)
        .map_err(|error| CliError::new("harness_state", error.to_string()))
}

#[derive(Debug, Clone)]
struct SingleRequestPlanner {
    request: ResolutionRequest,
}

impl ResolutionPlanner for SingleRequestPlanner {
    fn plan(
        &self,
        outcome: &HarnessOutcome,
        _policy: &GroundedResolutionPolicy,
    ) -> Vec<ResolutionRequest> {
        if outcome.verdict == Verdict::Accept
            && !(self.request.reason == ResolutionReason::Investigation
                && self.request.resolver_class == ResolverClass::EvidenceAcquisition
                && matches!(
                    self.request.target,
                    ResolutionTarget::InvestigationQuestion { .. }
                ))
        {
            vec![]
        } else {
            vec![self.request.clone()]
        }
    }
}

struct AcquisitionOnlyResolver<'a> {
    inner: &'a dyn ResolutionResolver,
    existing_evidence: &'a [Evidence],
    admission: Option<&'a ExternalEvidenceAdmissionPolicy>,
}

impl ResolutionResolver for AcquisitionOnlyResolver<'_> {
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    fn class(&self) -> ResolverClass {
        ResolverClass::EvidenceAcquisition
    }

    fn config_id(&self) -> Option<&str> {
        self.inner.config_id()
    }

    fn resolve(
        &self,
        request: &ResolutionRequest,
        attempt_index: usize,
    ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
        let mut output = self.inner.resolve(request, attempt_index)?;
        if let (Some(admission), ResolutionResolverContribution::AcquiredEvidence { evidence }) =
            (self.admission, &output.contribution)
        {
            let mut ids = BTreeSet::new();
            let already_admitted = !evidence.is_empty()
                && evidence.iter().all(|raw| {
                    // Keep malformed and ambiguous batches on the original core path.
                    let valid = !raw.id.trim().is_empty()
                        && !raw.source.trim().is_empty()
                        && !raw.observation.trim().is_empty()
                        && raw
                            .facts
                            .iter()
                            .all(|(key, value)| !key.trim().is_empty() && !value.trim().is_empty())
                        && ids.insert(&raw.id);
                    if !valid {
                        return false;
                    }
                    let mut matching = self
                        .existing_evidence
                        .iter()
                        .filter(|item| item.id == raw.id);
                    let Some(existing) = matching.next() else {
                        return false;
                    };
                    if matching.next().is_some() {
                        return false;
                    }
                    // Recheck current source, authority, scope, and freshness;
                    // compare the complete normalized Evidence including metadata.
                    admission
                        .admit(self.inner.name(), request, raw)
                        .is_ok_and(|readmitted| &readmitted == existing)
                });
            if already_admitted {
                // The actual resolver was called, so its cost remains unchanged.
                // No new evidence or new verification is asserted for this target.
                output.contribution = ResolutionResolverContribution::NoResult;
            }
        }
        match output.contribution {
            ResolutionResolverContribution::AcquiredEvidence { .. }
            | ResolutionResolverContribution::NoResult => Ok(output),
            ResolutionResolverContribution::CandidateRevision { .. }
            | ResolutionResolverContribution::HumanReviewRequired => Err(ResolutionAdapterError {
                kind: reasoning_harness_core::ResolutionAdapterErrorKind::PolicyDenied,
                cost: output.cost,
            }),
        }
    }
}

fn run_investigation_resolution(
    mut input: HarnessInput,
    candidate: ReasoningCandidate,
    resolver: &dyn ResolutionResolver,
    admission: Option<&ExternalEvidenceAdmissionPolicy>,
    request: ResolutionRequest,
) -> Result<GroundedResolutionOutcome, CliError> {
    if let Some(admission) = admission {
        input = prepare_external_resolution_input(input, admission)?;
    }
    let pipeline = StandardGroundingPipeline;
    let planner = SingleRequestPlanner { request };
    let renderer = CanonicalFinalAnswerRenderer;
    let existing_evidence = input.evidence.clone();
    let acquisition = AcquisitionOnlyResolver {
        inner: resolver,
        existing_evidence: &existing_evidence,
        admission,
    };
    let resolver_refs: [&dyn ResolutionResolver; 1] = [&acquisition];
    let trusted_verifiers: [&dyn reasoning_harness_core::TrustedResolutionVerifier; 0] = [];
    let reject_all = RejectAllEvidenceAdmission;
    let evidence_admission: &dyn EvidenceAdmissionPolicy = admission
        .map(|value| value as &dyn EvidenceAdmissionPolicy)
        .unwrap_or(&reject_all);
    let runtime = GroundedResolutionRuntime {
        pipeline: &pipeline,
        planner: &planner,
        evidence_admission,
        resolvers: &resolver_refs,
        trusted_verifiers: &trusted_verifiers,
        renderer: &renderer,
    };
    let mut policy = GroundedResolutionPolicy::default();
    policy.budget.max_attempts = 1;
    policy.budget.required_authority_class =
        admission.and_then(|admission| admission.minimum_authority_class().map(str::to_string));
    runtime
        .run_with_pending_investigation(input, candidate, &policy)
        .map_err(|error| CliError::new("harness_state", error.to_string()))
}

fn run_resolution_with_admission(
    input: HarnessInput,
    candidate: ReasoningCandidate,
    resolver: &dyn ResolutionResolver,
    admission: &dyn EvidenceAdmissionPolicy,
    max_attempts: usize,
    required_authority_class: Option<&str>,
) -> Result<GroundedResolutionOutcome, CliError> {
    if max_attempts == 0 {
        return Err(CliError::new(
            "configuration",
            "--max-resolution-attempts must be at least 1",
        ));
    }
    let pipeline = StandardGroundingPipeline;
    let planner = DefaultResolutionPlanner;
    let renderer = CanonicalFinalAnswerRenderer;
    let resolver_refs: [&dyn ResolutionResolver; 1] = [resolver];
    let trusted_verifiers: [&dyn reasoning_harness_core::TrustedResolutionVerifier; 0] = [];
    let runtime = GroundedResolutionRuntime {
        pipeline: &pipeline,
        planner: &planner,
        evidence_admission: admission,
        resolvers: &resolver_refs,
        trusted_verifiers: &trusted_verifiers,
        renderer: &renderer,
    };
    let mut policy = GroundedResolutionPolicy::default();
    policy.budget.max_attempts = max_attempts;
    policy.budget.required_authority_class = required_authority_class.map(str::to_string);
    runtime
        .run(input, candidate, &policy)
        .map_err(|error| CliError::new("harness_state", error.to_string()))
}

fn run_local_resolution(
    input: HarnessInput,
    candidate: ReasoningCandidate,
    resolver: &LocalFactStoreResolver,
    max_attempts: usize,
) -> Result<GroundedResolutionOutcome, CliError> {
    run_resolution_with_admission(
        input,
        candidate,
        resolver,
        &ExplicitLocalFactAdmission,
        max_attempts,
        None,
    )
}

fn run_external_resolution(
    input: HarnessInput,
    candidate: ReasoningCandidate,
    resolver: &dyn ResolutionResolver,
    admission: Option<&ExternalEvidenceAdmissionPolicy>,
    max_attempts: usize,
) -> Result<GroundedResolutionOutcome, CliError> {
    if let Some(admission) = admission {
        let input = prepare_external_resolution_input(input, admission)?;
        return run_resolution_with_admission(
            input,
            candidate,
            resolver,
            admission,
            max_attempts,
            admission.minimum_authority_class(),
        );
    }
    run_resolution_with_admission(
        input,
        candidate,
        resolver,
        &RejectAllEvidenceAdmission,
        max_attempts,
        None,
    )
}

fn mcp_input_required_error(name: &str, transition: &McpRemoteInputRequired) -> CliError {
    CliError::new(
        "mcp_input_required",
        format!(
            "remote MCP source {name:?} paused the selected read-only tool for user input \
             (input_requests={}, request_state_present={}); Reason CLI 0.5.0 does not support \
             MCP mid-tool interactive input yet, so it did not fabricate or submit input and did \
             not admit partial tool output as evidence. Retry with a non-interactive tool/path or \
             use an MCP client that supports interactive mid-tool input.",
            transition.request_count, transition.has_request_state
        ),
    )
}

fn run_mcp_resolution(
    input: HarnessInput,
    candidate: ReasoningCandidate,
    resolver: &dyn ResolutionResolver,
    admission: Option<&ExternalEvidenceAdmissionPolicy>,
    max_attempts: usize,
    scope_recovery: Option<&(String, McpRemoteScopeChallengeState)>,
    input_required: Option<&(String, McpRemoteInputRequiredState)>,
) -> Result<GroundedResolutionOutcome, CliError> {
    let round = run_external_resolution(input, candidate, resolver, admission, max_attempts);
    if let Some((name, state)) = input_required
        && let Some(transition) = state.current()
    {
        return Err(mcp_input_required_error(name, &transition));
    }
    if let Some((name, state)) = scope_recovery
        && let Some(challenge) = state.current()
    {
        return Err(mcp_oauth::insufficient_scope_error(name, &challenge));
    }
    round
}

fn run_trusted_resolution(
    input: HarnessInput,
    candidate: ReasoningCandidate,
    verifier: &dyn reasoning_harness_core::TrustedResolutionVerifier,
    max_attempts: usize,
) -> Result<GroundedResolutionOutcome, CliError> {
    if max_attempts == 0 {
        return Err(CliError::new(
            "configuration",
            "--max-resolution-attempts must be at least 1",
        ));
    }
    let pipeline = StandardGroundingPipeline;
    let planner = DefaultResolutionPlanner;
    let renderer = CanonicalFinalAnswerRenderer;
    let resolvers: [&dyn ResolutionResolver; 0] = [];
    let trusted_verifiers: [&dyn reasoning_harness_core::TrustedResolutionVerifier; 1] = [verifier];
    let runtime = GroundedResolutionRuntime {
        pipeline: &pipeline,
        planner: &planner,
        evidence_admission: &RejectAllEvidenceAdmission,
        resolvers: &resolvers,
        trusted_verifiers: &trusted_verifiers,
        renderer: &renderer,
    };
    let mut policy = GroundedResolutionPolicy::default();
    policy.budget.max_attempts = max_attempts;
    policy.budget.allowed_resolver_classes = BTreeSet::from([ResolverClass::DeterministicVerifier]);
    policy.proposition_resolver_class = ResolverClass::DeterministicVerifier;
    runtime
        .run(input, candidate, &policy)
        .map_err(|error| CliError::new("harness_state", error.to_string()))
}

fn input_from_artifact(artifact: &ReasoningArtifact) -> HarnessInput {
    HarnessInput {
        task: artifact.task.clone(),
        evidence: artifact.evidence.clone(),
        hypotheses: artifact.hypotheses.clone(),
        assumptions: artifact.assumptions.clone(),
        evidence_requirements: artifact.evidence_requirements.clone(),
        authority_policy: artifact.authority_policy.clone(),
    }
}

fn print_natural_human(
    output: &NaturalOutput,
    presentation: terminal_presentation::TerminalPresentation,
) {
    human_presentation::from_output(output).print_full(presentation);
    usage_budget::print_human(&output.usage);
    if let Some(failure) = &output.rendering_failure {
        eprintln!(
            "[reason] natural renderer fallback: class={} {}",
            failure.failure_class, failure.message
        );
    }
}

fn answer_safety_error_class(error: &AnswerSafetyError) -> &'static str {
    match error {
        AnswerSafetyError::InvalidRequestedModel | AnswerSafetyError::Decidability(_) => {
            "invalid_request"
        }
        AnswerSafetyError::Sufficiency(error) => error
            .model_error_kind()
            .map(model_error_class)
            .unwrap_or("sufficiency_protocol"),
    }
}

struct NaturalAnswerSafetyCall<'a> {
    profile: AnswerSafetyProfile,
    generator: &'a LiveGenerator,
    model: &'a str,
    artifact: &'a ReasoningArtifact,
    rendered: &'a FinalAnswerCandidate,
    baseline: FinalizationResult,
    max_tokens: u32,
    seed: Option<u64>,
    render_round: usize,
    usage: &'a mut usage_budget::UsageTracker,
    trace: Option<&'a mut DiagnosticTraceRecorder>,
}

// Only extend budget recovery to the already authorized Unknown target-only
// answer. Preserve qualified status and never suppress additional verified
// claims or bypass acquisition/context finalization.
fn budget_verified_partial_answer(
    artifact: &ReasoningArtifact,
    verdict: Verdict,
    targets: &[Proposition],
    has_composition: bool,
) -> Option<FinalAnswerCandidate> {
    if has_composition {
        return None;
    }
    let (answer, _) = canonical_verified_target_partial_answer(artifact, verdict, targets)?;
    if artifact.claims.iter().any(|claim| {
        !claim
            .proposition
            .as_ref()
            .is_some_and(|p| answer.factual_claims.iter().any(|c| &c.proposition == p))
            && matches!(
                claim.state,
                reasoning_harness_core::EpistemicState::Known
                    | reasoning_harness_core::EpistemicState::Supported
            )
    }) {
        return None;
    }
    Some(answer)
}

// The initial candidate already selects the relevant explicit user facts.
// For this narrow profile the renderer would only reselect/rephrase those
// verified propositions, never add authoritative information. This is not a
// proof of semantic relevance or completeness of the model's selection.
fn canonical_explicit_fact_answer(
    artifact: &ReasoningArtifact,
    verdict: Verdict,
    requested_targets: &[Proposition],
    model: &str,
) -> Option<FinalAnswerCandidate> {
    if verdict != Verdict::Accept
        || artifact.claims.is_empty()
        || artifact.evidence.is_empty()
        || !artifact.assumptions.is_empty()
        || !artifact.evidence_requirements.is_empty()
        || !artifact.inferences.is_empty()
        || !artifact.adversarial_findings.is_empty()
        || !artifact.assumption_findings.is_empty()
        || !artifact.evidence_qualification_findings.is_empty()
        || !artifact.candidate_diagnostics.is_empty()
        || !artifact.authority_policy.ranks.is_empty()
        || artifact.evidence.iter().any(|e| {
            e.source != "cli:--fact"
                || e.metadata.provenance_class.as_deref() != Some("explicit_user_fact")
                || e.facts.len() != 1
                || e.metadata.scope.is_some()
                || e.metadata.temporal.is_some()
        })
    {
        return None;
    }
    let mut selected = Vec::new();
    for claim in &artifact.claims {
        if claim.state != reasoning_harness_core::EpistemicState::Supported {
            return None;
        }
        let proposition = claim.proposition.as_ref()?;
        // The canonical exposed format is line-oriented and semicolon-delimited.
        // Avoid expanding the direct path to ambiguous value encodings.
        if [&proposition.key, &proposition.value]
            .iter()
            .any(|s| s.chars().any(char::is_control) || s.contains(';') || s.contains(" = "))
        {
            return None;
        }
        if artifact.evidence.iter().any(|e| {
            e.facts
                .get(&proposition.key)
                .is_some_and(|v| v != &proposition.value)
        }) {
            return None;
        }
        if !artifact.verification_receipts.iter().any(|receipt| {
            receipt.verifier == "structured_fact_equality"
                && receipt.claim_id.as_deref() == Some(claim.id.as_str())
                && receipt.proposition.as_ref() == Some(proposition)
                && receipt.conclusion == reasoning_harness_core::VerificationConclusion::Supported
                && !receipt.evidence_ids.is_empty()
                && receipt.evidence_ids.iter().all(|id| {
                    artifact.evidence.iter().any(|e| {
                        &e.id == id && e.facts.get(&proposition.key) == Some(&proposition.value)
                    })
                })
        }) {
            return None;
        }
        if !selected.contains(proposition) {
            selected.push(proposition.clone());
        }
    }
    if !requested_targets.is_empty()
        && (requested_targets
            .iter()
            .any(|target| !selected.contains(target))
            || selected
                .iter()
                .any(|target| !requested_targets.contains(target)))
    {
        return None;
    }
    let answer = canonical_verified_target_answer(artifact, verdict, &selected)?;
    // Do not use the fast path if any independent safety check is required.
    // The existing normal gate will still record the actual safety decisions.
    answer
        .factual_claims
        .iter()
        .all(|claim| {
            matches!(reasoning_harness_core::try_local_answer_safety_gate(
            AnswerSafetyProfile::VerifiedTargetV1, model, &claim.proposition, artifact,
        ), Ok(Some(o)) if o.disposition == AnswerSafetyDisposition::PreserveBaseline
            && o.trusted_verification_short_circuit)
        })
        .then_some(answer)
}

async fn apply_natural_answer_safety(
    call: NaturalAnswerSafetyCall<'_>,
) -> Result<(FinalizationResult, Vec<NaturalSafetyObservation>), CliError> {
    let NaturalAnswerSafetyCall {
        profile,
        generator,
        model,
        artifact,
        rendered,
        mut baseline,
        max_tokens,
        seed,
        render_round,
        usage,
        mut trace,
    } = call;
    if profile == AnswerSafetyProfile::Baseline
        || !matches!(
            baseline.status,
            FinalizationStatus::GroundedAnswer | FinalizationStatus::QualifiedPartialAnswer
        )
    {
        return Ok((baseline, vec![]));
    }

    let mut targets = Vec::<Proposition>::new();
    for claim in &rendered.factual_claims {
        if claim.mode == FinalClaimMode::Grounded && !targets.contains(&claim.proposition) {
            targets.push(claim.proposition.clone());
        }
    }

    let mut observations = Vec::new();
    let mut blocked = Vec::new();
    for (index, target) in targets.iter().enumerate() {
        let target_seed = seed.and_then(|seed| seed.checked_add(index as u64));
        let safety_max_tokens = match usage.cap_next_model_tokens(max_tokens.min(128)) {
            Ok(tokens) => tokens,
            Err(error) if error.failure_class == "usage_budget_exceeded" => {
                let Some(observation) = reasoning_harness_core::try_local_answer_safety_gate(
                    profile, model, target, artifact,
                )
                .map_err(|e| CliError::new(answer_safety_error_class(&e), e.to_string()))?
                else {
                    return Err(error);
                };
                if observation.disposition == AnswerSafetyDisposition::ForceVerification {
                    blocked.push(target.clone());
                }
                let recorded = NaturalSafetyObservation {
                    render_round,
                    observation,
                };
                usage.record_safety(&recorded)?;
                if let Some(trace) = trace.as_deref_mut() {
                    trace.record_answer_safety(
                        DiagnosticPhase::new("answer_safety", Some(render_round)),
                        render_round,
                        &recorded,
                    );
                }
                observations.push(recorded);
                continue;
            }
            Err(error) => return Err(error),
        };
        let recording = generation_usage::RecordingAdapter::with_limits(
            generator.adapter(),
            usage.generation_limits(),
        );
        let result = run_answer_safety_gate(
            profile,
            &recording,
            model,
            target,
            artifact,
            safety_max_tokens,
            target_seed,
        )
        .await;
        let mut observation = match result {
            Ok(observation) => observation,
            Err(error) => {
                let class = answer_safety_error_class(&error);
                let message = format!(
                    "answer safety gate failed for {}={}: {error}",
                    target.key, target.value
                );
                let failure = recording
                    .finish::<()>(Err(GenerationFailure {
                        usage: None,
                        provider: generator.provider_label(),
                        model: model.to_string(),
                        latency_ms: 0,
                        provider_attempts: 0,
                        failure_class: class,
                        message,
                        local_model_output_decode: false,
                        model_output_diagnostic: None,
                    }))
                    .unwrap_err();
                if failure.provider_attempts > 0 {
                    usage.record_failure(&failure)?;
                }
                return Err(CliError::new(failure.failure_class, failure.message));
            }
        };
        // The core response can omit a failed capability attempt's unknown
        // usage. The recording adapter accounts for every actual attempt.
        if let Some(sufficiency) = observation.sufficiency.as_mut() {
            let (_, recorded) = recording
                .finish(Ok((
                    (),
                    GenerationObservation {
                        provider: generator.provider_label(),
                        model: model.to_string(),
                        usage: ModelUsage::default(),
                        latency_ms: observation.latency_ms,
                        provider_attempts: 0,
                        cost_usd: None,
                    },
                )))
                .expect("a successful safety observation remains successful");
            sufficiency.usage = recorded.usage;
            sufficiency.provider_attempts = recorded.provider_attempts;
        }
        if observation.disposition == AnswerSafetyDisposition::ForceVerification {
            blocked.push(target.clone());
        }
        let recorded = NaturalSafetyObservation {
            render_round,
            observation,
        };
        usage.record_safety(&recorded)?;
        if let Some(trace) = trace.as_deref_mut() {
            trace.record_answer_safety(
                DiagnosticPhase::new("answer_safety", Some(render_round)),
                render_round,
                &recorded,
            );
        }
        observations.push(recorded);
    }

    if !blocked.is_empty() {
        for target in blocked {
            if !baseline.uncovered_propositions.contains(&target) {
                baseline.uncovered_propositions.push(target);
            }
        }
        baseline.status = FinalizationStatus::RequiresVerification;
        baseline.text = None;
    }
    Ok((baseline, observations))
}

fn investigation_attempt_status(
    round: &GroundedResolutionOutcome,
) -> (InvestigationObservationStatus, usize) {
    let Some(attempt) = round.attempts.last() else {
        return (InvestigationObservationStatus::NoResult, 0);
    };
    let admitted = attempt.admitted_evidence_ids.len();
    let status = match attempt.status {
        reasoning_harness_core::ResolutionAttemptStatus::AppliedEvidence => {
            InvestigationObservationStatus::AppliedEvidence
        }
        reasoning_harness_core::ResolutionAttemptStatus::RejectedUntrustedEvidence => {
            InvestigationObservationStatus::RejectedEvidence
        }
        reasoning_harness_core::ResolutionAttemptStatus::NoResult => {
            InvestigationObservationStatus::NoResult
        }
        reasoning_harness_core::ResolutionAttemptStatus::AppliedVerification => {
            InvestigationObservationStatus::VerificationProgress
        }
        reasoning_harness_core::ResolutionAttemptStatus::AppliedCandidateRevision
        | reasoning_harness_core::ResolutionAttemptStatus::HumanReviewRequired
        | reasoning_harness_core::ResolutionAttemptStatus::AdapterUnavailable
        | reasoning_harness_core::ResolutionAttemptStatus::MalformedOutput
        | reasoning_harness_core::ResolutionAttemptStatus::AdapterFailed
        | reasoning_harness_core::ResolutionAttemptStatus::TransportFailure
        | reasoning_harness_core::ResolutionAttemptStatus::AuthenticationFailure
        | reasoning_harness_core::ResolutionAttemptStatus::PermissionDenied
        | reasoning_harness_core::ResolutionAttemptStatus::NegotiationFailure
        | reasoning_harness_core::ResolutionAttemptStatus::SessionFailure
        | reasoning_harness_core::ResolutionAttemptStatus::ProtocolFailure
        | reasoning_harness_core::ResolutionAttemptStatus::ToolFailed
        | reasoning_harness_core::ResolutionAttemptStatus::TimedOut
        | reasoning_harness_core::ResolutionAttemptStatus::PolicyDenied
        | reasoning_harness_core::ResolutionAttemptStatus::BudgetExceeded => {
            InvestigationObservationStatus::OperationalFailure
        }
    };
    (status, admitted)
}

fn supported_claim_count(outcome: &HarnessOutcome) -> usize {
    outcome
        .artifact
        .claims
        .iter()
        .filter(|claim| {
            matches!(
                claim.state,
                reasoning_harness_core::EpistemicState::Known
                    | reasoning_harness_core::EpistemicState::Supported
            )
        })
        .count()
}

fn run_configured_investigation_capability(
    capability: &ResolvedInvestigationCapability,
    input: HarnessInput,
    candidate: ReasoningCandidate,
    request: ResolutionRequest,
    cancellation: &SubprocessCancellation,
) -> Result<GroundedResolutionOutcome, CliError> {
    let admission = capability
        .admission
        .clone()
        .map(ExternalEvidenceAdmissionPolicy::new);
    match &capability.resolver {
        InvestigationResolverConfig::CapturedEvidence(resolver) => {
            run_investigation_resolution(input, candidate, resolver, admission.as_ref(), request)
        }
        #[cfg(test)]
        InvestigationResolverConfig::Fixture(evidence) => {
            struct Fixture<'a>(&'a Result<Vec<AcquiredEvidence>, ResolutionAdapterError>);
            impl ResolutionResolver for Fixture<'_> {
                fn name(&self) -> &'static str {
                    "investigation_fixture"
                }
                fn class(&self) -> ResolverClass {
                    ResolverClass::EvidenceAcquisition
                }
                fn resolve(
                    &self,
                    _: &ResolutionRequest,
                    _: usize,
                ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
                    Ok(ResolutionResolverOutput {
                        contribution: ResolutionResolverContribution::AcquiredEvidence {
                            evidence: self.0.clone()?,
                        },
                        cost: ResolutionCost {
                            calls: 1,
                            ..Default::default()
                        },
                    })
                }
            }
            run_investigation_resolution(
                input,
                candidate,
                &Fixture(evidence),
                admission.as_ref(),
                request,
            )
        }

        InvestigationResolverConfig::ExternalCommand(config) => {
            let resolver = InvestigationExternalCommandResolver::new(config.clone())
                .with_cancellation(cancellation.clone());
            run_investigation_resolution(input, candidate, &resolver, admission.as_ref(), request)
        }
        InvestigationResolverConfig::McpReadonly(config) => {
            let resolver = McpReadOnlyResolverV3::new((**config).clone())
                .with_cancellation(cancellation.clone());
            run_investigation_resolution(input, candidate, &resolver, admission.as_ref(), request)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct HarnessOwnedInvestigationFact {
    proposition: Proposition,
    evidence_ids: Vec<String>,
}

fn materialize_harness_owned_investigation_fact(
    candidate: &mut ReasoningCandidate,
    fact: &HarnessOwnedInvestigationFact,
    round_index: usize,
) {
    let base = format!("harness_investigation_admitted_fact_{round_index}");
    let mut id = base.clone();
    let mut suffix = 1usize;
    while candidate.claims.iter().any(|claim| claim.id == id) {
        id = format!("{base}_{suffix}");
        suffix += 1;
    }
    candidate
        .claims
        .push(reasoning_harness_core::CandidateClaim {
            id,
            statement: format!("{} = {}", fact.proposition.key, fact.proposition.value),
            proposed_state: reasoning_harness_core::EpistemicState::Assumed,
            proposition: Some(fact.proposition.clone()),
            evidence_ids: fact.evidence_ids.clone(),
        });
}

fn pending_investigation_telemetry(
    telemetry: &InvestigationTelemetry,
    pending: &BTreeSet<String>,
) -> InvestigationTelemetry {
    let mut result = telemetry.clone();
    result.targets.retain(|target| pending.contains(&target.id));
    result
}

fn preserve_acquisition_progress(
    ledger: &acquisition_coverage::Ledger,
    artifact: Option<&ReasoningArtifact>,
    stop_reason: Option<InvestigationStopReason>,
    context: &run_diagnostics::SharedRunDiagnostics,
    trace: Option<&mut DiagnosticTraceRecorder>,
) {
    let snapshot = ledger.snapshot(artifact, stop_reason);
    if let Some(trace) = trace {
        trace.record_acquisition_progress(&snapshot);
    }
    context
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .acquisition_coverage = Some(snapshot);
}

struct NaturalInvestigationCall<'a> {
    task: &'a str,
    input: HarnessInput,
    candidate: ReasoningCandidate,
    initial_outcome: HarnessOutcome,
    generator: &'a LiveGenerator,
    trace: Option<&'a mut DiagnosticTraceRecorder>,
    config: &'a ResolvedInvestigationConfig,
    model: &'a str,
    max_tokens: u32,
    safety_profile: AnswerSafetyProfile,
    seed: Option<u64>,
    usage: &'a mut usage_budget::UsageTracker,
    progress: &'a progress::ProgressReporter,
    cancellation: &'a SubprocessCancellation,
    seed_coverage: Option<acquisition_coverage::Ledger>,
    failure_context: &'a run_diagnostics::SharedRunDiagnostics,
}

async fn run_natural_investigation(
    call: NaturalInvestigationCall<'_>,
) -> Result<NaturalInvestigationRun, CliError> {
    let NaturalInvestigationCall {
        task,
        input,
        candidate,
        initial_outcome,
        generator,
        mut trace,
        config,
        model,
        max_tokens,
        safety_profile,
        seed,
        usage,
        progress,
        cancellation,
        seed_coverage,
        failure_context,
    } = call;
    let descriptors = config
        .capabilities
        .iter()
        .map(|capability| capability.descriptor.clone())
        .collect::<Vec<_>>();
    let mut observation = NaturalInvestigationObservation {
        telemetry: None,
        plan_generation: None,
        action_generations: vec![],
        intent_generations: vec![],
        candidate_regenerations: vec![],
        recovered_candidate_regeneration_failures: vec![],
        generation_failure: None,
        plan_rejection: None,
        completed_target_proposals_rejected: 0,
    };

    let reused = seed_coverage.filter(|ledger| ledger.plan_admitted);
    preserve_acquisition_progress(
        reused
            .as_ref()
            .unwrap_or(&acquisition_coverage::Ledger::unavailable()),
        Some(&initial_outcome.artifact),
        None,
        failure_context,
        trace.as_deref_mut(),
    );
    let targets = if let Some(ledger) = &reused {
        ledger.targets.iter().map(|o| o.target.clone()).collect()
    } else {
        let plan_max_tokens =
            usage.cap_next_model_tokens(config.planner_max_tokens.min(max_tokens))?;
        progress.phase("Planning", "building a bounded investigation plan");
        let (proposal, plan_generation) = match progress
            .wait_for_provider(
                "waiting on the selected provider for an investigation plan",
                generator.plan_investigation_traced(
                    InvestigationPlanGenerationCall {
                        task,
                        capabilities: &descriptors,
                        max_targets: config.policy.max_targets,
                        max_tokens: plan_max_tokens,
                        seed,
                        requested_model: model,
                    },
                    DiagnosticTraceCall {
                        limits: usage.generation_limits(),
                        recorder: trace.as_deref_mut(),
                        phase: DiagnosticPhase::new("investigation_plan", None),
                    },
                ),
            )
            .await
        {
            Ok(result) => result,
            Err(failure) => {
                let failure = failure.at_model_output_phase(ModelOutputPhase::InvestigationPlan);
                progress.failure(&failure);
                preserve_acquisition_progress(
                    &acquisition_coverage::Ledger::unavailable(),
                    Some(&initial_outcome.artifact),
                    Some(InvestigationStopReason::OperationalTerminal),
                    failure_context,
                    trace.as_deref_mut(),
                );
                usage.record_failure(&failure)?;
                observation.generation_failure = Some(failure);
                return Ok(NaturalInvestigationRun {
                    candidate,
                    outcome: initial_outcome,
                    resolution_rounds: vec![],
                    finalization_targets: vec![],
                    coverage: acquisition_coverage::Ledger::unavailable(),
                    observation,
                });
            }
        };
        progress.provider(&plan_generation);
        usage.record_generation(&plan_generation)?;
        observation.plan_generation = Some(plan_generation);
        match admit_investigation_plan(proposal, &config.policy) {
            Ok(targets) => targets,
            Err(reason) => {
                observation.plan_rejection = Some(reason.into());
                return Ok(NaturalInvestigationRun {
                    candidate,
                    outcome: initial_outcome,
                    resolution_rounds: vec![],
                    finalization_targets: vec![],
                    coverage: acquisition_coverage::Ledger::unavailable(),
                    observation,
                });
            }
        }
    };
    let mut coverage = match reused {
        Some(ledger) => ledger,
        None => acquisition_coverage::Ledger::new(targets.clone())
            .map_err(|e| CliError::new("investigation_coverage", e))?,
    };
    coverage.bind_existing(&initial_outcome.artifact);
    preserve_acquisition_progress(
        &coverage,
        Some(&initial_outcome.artifact),
        None,
        failure_context,
        trace.as_deref_mut(),
    );
    let mut state = InvestigationState::new(targets, descriptors, config.policy.clone())
        .map_err(|reason| CliError::new("configuration", reason))?;
    let mut current_input = input;
    let mut current_candidate = candidate;
    let mut current_outcome = initial_outcome;
    let mut resolution_rounds = Vec::new();

    loop {
        if state.telemetry().stop_reason.is_some() {
            break;
        }
        if current_outcome.verdict == Verdict::Accept
            && coverage.complete(&current_outcome.artifact)
        {
            state.stop(InvestigationStopReason::Resolved);
            break;
        }
        if state.remaining_action_count() == 0 {
            state.stop(InvestigationStopReason::TargetsExhausted);
            break;
        }
        let pending = coverage
            .targets(&current_outcome.artifact)
            .into_iter()
            .filter(|t| t.disposition != acquisition_coverage::Disposition::Verified)
            .map(|t| t.target.id)
            .collect::<BTreeSet<_>>();
        if pending.is_empty() {
            state.stop(InvestigationStopReason::TargetsExhausted);
            break;
        }
        let followup = state
            .unique_no_result_followup_proposal()
            .filter(|p| p.target_id.as_ref().is_some_and(|id| pending.contains(id)))
            .and_then(|_| state.select_no_result_followup_continuation());
        let (round_index, proposal) = if let Some((round, proposal)) = followup {
            (round, proposal)
        } else {
            let round_index = match state.begin_round() {
                Ok(round) => round,
                Err(_) => break,
            };
            let proposal = if let Some(proposal) = state
                .unique_compatible_action_proposal()
                .filter(|p| p.target_id.as_ref().is_some_and(|id| pending.contains(id)))
            {
                state.note_harness_unique_selection();
                proposal
            } else if let Some(proposal) = state
                .unique_precedence_action_proposal_with_diagnostic()
                .filter(|p| p.target_id.as_ref().is_some_and(|id| pending.contains(id)))
            {
                state.note_harness_precedence_selection();
                proposal
            } else {
                let action_seed = seed.and_then(|seed| seed.checked_add(round_index as u64));
                let mut materialized = None;
                let materializable_target_ids = state
                    .materializable_target_ids()
                    .into_iter()
                    .filter(|id| pending.contains(id))
                    .collect::<Vec<_>>();
                if !materializable_target_ids.is_empty() {
                    state.note_planner_intent_call();
                    let intent_max_tokens =
                        usage.cap_next_model_tokens(config.planner_max_tokens.min(max_tokens))?;
                    progress.phase(
                        "Planning",
                        "selecting the next bounded investigation target",
                    );
                    let (intent, intent_generation) = match progress
                        .wait_for_provider(
                            "waiting on the selected provider for the next investigation target",
                            generator.choose_investigation_intent_traced(
                                InvestigationIntentGenerationCall {
                                    task,
                                    telemetry: &pending_investigation_telemetry(
                                        state.telemetry(),
                                        &pending,
                                    ),
                                    materializable_target_ids: &materializable_target_ids,
                                    max_tokens: intent_max_tokens,
                                    seed: action_seed,
                                    requested_model: model,
                                },
                                DiagnosticTraceCall {
                                    limits: usage.generation_limits(),
                                    recorder: trace.as_deref_mut(),
                                    phase: DiagnosticPhase::new(
                                        "investigation_intent",
                                        Some(round_index),
                                    ),
                                },
                            ),
                        )
                        .await
                    {
                        Ok(result) => result,
                        Err(failure) => {
                            let failure = failure
                                .at_model_output_phase(ModelOutputPhase::InvestigationIntent);
                            progress.failure(&failure);
                            state.stop(InvestigationStopReason::OperationalTerminal);
                            preserve_acquisition_progress(
                                &coverage,
                                Some(&current_outcome.artifact),
                                state.telemetry().stop_reason,
                                failure_context,
                                trace.as_deref_mut(),
                            );
                            usage.record_failure(&failure)?;
                            observation.generation_failure = Some(failure);
                            break;
                        }
                    };
                    progress.provider(&intent_generation);
                    usage.record_generation(&intent_generation)?;
                    observation.intent_generations.push(intent_generation);
                    materialized = state.materialize_intent(round_index, intent).ok();
                }

                if let Some(proposal) = materialized {
                    proposal
                } else {
                    state.note_planner_call();
                    let action_max_tokens =
                        usage.cap_next_model_tokens(config.planner_max_tokens.min(max_tokens))?;
                    progress.phase("Planning", "selecting the next bounded acquisition action");
                    let (proposal, action_generation) = match progress
                        .wait_for_provider(
                            "waiting on the selected provider for the next investigation action",
                            generator.choose_investigation_action_traced(
                                task,
                                &pending_investigation_telemetry(state.telemetry(), &pending),
                                action_max_tokens,
                                action_seed,
                                model,
                                DiagnosticTraceCall {
                                    limits: usage.generation_limits(),
                                    recorder: trace.as_deref_mut(),
                                    phase: DiagnosticPhase::new(
                                        "investigation_action",
                                        Some(round_index),
                                    ),
                                },
                            ),
                        )
                        .await
                    {
                        Ok(result) => result,
                        Err(failure) => {
                            let failure = failure
                                .at_model_output_phase(ModelOutputPhase::InvestigationAction);
                            progress.failure(&failure);
                            state.stop(InvestigationStopReason::OperationalTerminal);
                            preserve_acquisition_progress(
                                &coverage,
                                Some(&current_outcome.artifact),
                                state.telemetry().stop_reason,
                                failure_context,
                                trace.as_deref_mut(),
                            );
                            usage.record_failure(&failure)?;
                            observation.generation_failure = Some(failure);
                            break;
                        }
                    };
                    progress.provider(&action_generation);
                    usage.record_generation(&action_generation)?;
                    observation.action_generations.push(action_generation);
                    proposal
                }
            };
            (round_index, proposal)
        };
        if proposal
            .target_id
            .as_ref()
            .is_some_and(|id| state.target(id).is_some() && !pending.contains(id))
        {
            observation.completed_target_proposals_rejected += 1;
            continue;
        }
        let action = match state.validate_action(proposal) {
            Ok(Some(action)) => action,
            Ok(None) => break,
            Err(_) => continue,
        };
        let target = state.target(&action.target_id).cloned().ok_or_else(|| {
            CliError::new("harness_state", "validated investigation target missing")
        })?;
        let capability = config
            .capabilities
            .iter()
            .find(|capability| capability.descriptor.id == action.capability_id)
            .ok_or_else(|| {
                CliError::new(
                    "harness_state",
                    "validated investigation capability missing",
                )
            })?;
        // Persist the host-owned single-key selector before dispatch so restoration
        // can recover keyless-plan bindings from the actual core attempt.
        let effective_fact_key = target.expected_fact_key.clone().or_else(|| {
            (capability.descriptor.read_only
                && capability.descriptor.supported_fact_keys.len() == 1)
                .then(|| {
                    capability
                        .descriptor
                        .supported_fact_keys
                        .iter()
                        .next()
                        .cloned()
                })
                .flatten()
        });
        let request = ResolutionRequest {
            id: format!(
                "investigation:{}:{}",
                action.target_id, action.capability_id
            ),
            reason: ResolutionReason::Investigation,
            target: ResolutionTarget::InvestigationQuestion {
                target_id: target.id.clone(),
                question: target.question.clone(),
                expected_fact_key: effective_fact_key.clone(),
            },
            resolver_class: ResolverClass::EvidenceAcquisition,
            budget: ResolutionRequestBudget {
                max_attempts: Some(1),
                ..ResolutionRequestBudget::default()
            },
        };
        let before_supported = supported_claim_count(&current_outcome);
        let before_verdict = current_outcome.verdict;
        progress.phase(
            "Acquiring",
            "running a bounded read-only acquisition action",
        );
        let acquisition = run_configured_investigation_capability(
            capability,
            current_input.clone(),
            current_candidate.clone(),
            request,
            cancellation,
        )?;
        usage.record_resolution(&acquisition);
        let (mut status, admitted_evidence) = investigation_attempt_status(&acquisition);
        let admitted_evidence_ids = acquisition
            .attempts
            .last()
            .map(|attempt| attempt.admitted_evidence_ids.clone())
            .unwrap_or_default();
        coverage
            .record(
                &action.target_id,
                effective_fact_key.as_deref(),
                &acquisition.final_artifact,
                &admitted_evidence_ids,
            )
            .map_err(|e| CliError::new("investigation_coverage", e))?;
        if let Some(trace) = trace.as_deref_mut() {
            let fact_keys = acquisition
                .final_artifact
                .evidence
                .iter()
                .filter(|evidence| admitted_evidence_ids.iter().any(|id| id == &evidence.id))
                .flat_map(|evidence| evidence.facts.keys().cloned())
                .collect::<Vec<_>>();
            trace.record_evidence_admission(
                DiagnosticPhase::new("evidence_admission", Some(round_index)),
                round_index,
                &action.target_id,
                &action.capability_id,
                admitted_evidence_ids,
                fact_keys,
            );
        }
        coverage.bind_existing(&acquisition.final_artifact);
        if status == InvestigationObservationStatus::OperationalFailure {
            state.stop(InvestigationStopReason::OperationalTerminal);
        }
        preserve_acquisition_progress(
            &coverage,
            Some(&acquisition.final_artifact),
            state.telemetry().stop_reason,
            failure_context,
            trace.as_deref_mut(),
        );
        let admitted_materializations =
            coverage.materialization_facts(&acquisition.final_artifact.evidence);
        current_input = input_from_artifact(&acquisition.final_artifact);
        // Admission is already a core result. A later model failure must not
        // roll back its evidence while keeping its attempt and ledger binding.
        current_outcome = HarnessOutcome {
            verdict: acquisition.final_verdict,
            artifact: acquisition.final_artifact.clone(),
        };
        resolution_rounds.push(acquisition);
        let mut verification_progress = false;

        if admitted_evidence > 0 {
            let regeneration_seed = seed
                .and_then(|seed| seed.checked_add(10_000_u64.saturating_add(round_index as u64)));
            let regeneration_phase =
                DiagnosticPhase::new("post_investigation_regeneration", Some(round_index));
            let regeneration_budget = usage.cap_next_model_tokens(max_tokens);
            // Preserve the last logical call for final rendering when an exact
            // read-only captured acquisition can complete the admitted plan
            // using the existing independent grounding and local safety gates.
            // This reserves one logical render call, not arbitrary later safety
            // calls or unknown provider input/retry costs.
            // Never replace a failed/unknown accounting contract or a partial
            // plan with optimistic completion.
            let recovered_for_reserve = if regeneration_budget.is_ok()
                && usage.remaining_model_calls() == Some(1)
                && safety_profile == AnswerSafetyProfile::VerifiedTargetV1
                && capability.descriptor.read_only
                && capability.descriptor.adapter == "investigation_captured_evidence_v1"
                && !admitted_materializations.is_empty()
            {
                let mut recovered = current_candidate.clone();
                for (proposition, evidence_ids) in &admitted_materializations {
                    if !recovered.claims.iter().any(|c| {
                        c.proposition.as_ref() == Some(proposition)
                            && evidence_ids.iter().all(|id| c.evidence_ids.contains(id))
                    }) {
                        materialize_harness_owned_investigation_fact(
                            &mut recovered,
                            &HarnessOwnedInvestigationFact {
                                proposition: proposition.clone(),
                                evidence_ids: evidence_ids.clone(),
                            },
                            round_index,
                        );
                    }
                }
                let grounded = run_standard_grounding(current_input.clone(), recovered.clone())?;
                let targets = coverage.verified_targets(&grounded.artifact);
                let previous = coverage.verified_targets(&current_outcome.artifact);
                if grounded.verdict == Verdict::Accept
                    && coverage.complete(&grounded.artifact)
                    && targets.iter().any(|p| !previous.contains(p))
                    && canonical_verified_target_answer(
                        &grounded.artifact,
                        grounded.verdict,
                        &targets,
                    )
                    .is_some()
                    && targets.iter().all(|p| {
                        reasoning_harness_core::try_local_answer_safety_gate(
                            safety_profile,
                            model,
                            p,
                            &grounded.artifact,
                        )
                        .is_ok_and(|local| {
                            local.is_some_and(|o| {
                                o.disposition == AnswerSafetyDisposition::PreserveBaseline
                                    && o.trusted_verification_short_circuit
                            })
                        })
                    })
                {
                    Some((recovered, grounded))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((recovered, grounded)) = recovered_for_reserve {
                progress.phase(
                    "Verifying",
                    "verified captured facts locally; preserving last model call",
                );
                current_candidate = recovered;
                current_outcome = grounded;
                verification_progress = true;
                status = InvestigationObservationStatus::VerificationProgress;
                if let Some(trace) = trace.as_deref_mut() {
                    trace.record_candidate(
                        DiagnosticPhase::new("budget_reserved_reground", Some(round_index)),
                        &current_candidate,
                    );
                    trace.record_grounding(
                        DiagnosticPhase::new("post_investigation_grounding", Some(round_index)),
                        &current_outcome,
                    );
                }
            } else {
                let regeneration_max_tokens = regeneration_budget?;
                progress.phase(
                    "Verifying",
                    "regenerating from admitted evidence for re-verification",
                );
                match progress
                    .wait_for_provider(
                        "waiting on the selected provider to regenerate from admitted evidence",
                        generator.generate_traced(
                            &current_input,
                            regeneration_max_tokens,
                            regeneration_seed,
                            model,
                            DiagnosticTraceCall {
                                limits: usage.generation_limits(),
                                recorder: trace.as_deref_mut(),
                                phase: regeneration_phase,
                            },
                        ),
                    )
                    .await
                {
                    Ok((regenerated, generation)) => {
                        progress.provider(&generation);
                        usage.record_generation(&generation)?;
                        observation.candidate_regenerations.push(generation);
                        current_candidate = regenerated;
                        for (proposition, evidence_ids) in admitted_materializations {
                            materialize_harness_owned_investigation_fact(
                                &mut current_candidate,
                                &HarnessOwnedInvestigationFact {
                                    proposition,
                                    evidence_ids,
                                },
                                round_index,
                            );
                        }
                        if let Some(trace) = trace.as_deref_mut() {
                            trace.record_candidate(regeneration_phase, &current_candidate);
                        }
                        current_outcome = run_standard_grounding(
                            current_input.clone(),
                            current_candidate.clone(),
                        )?;
                        if let Some(trace) = trace.as_deref_mut() {
                            trace.record_grounding(
                                DiagnosticPhase::new(
                                    "post_investigation_grounding",
                                    Some(round_index),
                                ),
                                &current_outcome,
                            );
                        }
                        verification_progress = supported_claim_count(&current_outcome)
                            > before_supported
                            || (before_verdict != Verdict::Accept
                                && current_outcome.verdict == Verdict::Accept);
                        status = if verification_progress {
                            InvestigationObservationStatus::VerificationProgress
                        } else {
                            InvestigationObservationStatus::Ambiguous
                        };
                    }
                    Err(failure) => {
                        let failure =
                            failure.at_model_output_phase(ModelOutputPhase::CandidateRegeneration);
                        progress.failure(&failure);
                        usage.record_failure(&failure)?;
                        // A locally undecodable model response is not a failed
                        // acquisition. For captured read-only facts only, retain
                        // the previous candidate and re-ground exact admitted
                        // proposals through the normal verifier. Do not retry the
                        // failed generation or grant authority to its text.
                        let accounted_decode = failure.model_output_diagnostic.is_some_and(|d| {
                            d.origin == ModelOutputOrigin::LocalModelOutputDecode
                                && d.phase == ModelOutputPhase::CandidateRegeneration
                        }) && failure.provider_attempts > 0
                            && failure.usage.as_ref().is_some_and(|u| {
                                match (u.input_tokens, u.output_tokens, u.total_tokens) {
                                    (Some(i), Some(o), Some(t)) => i.checked_add(o) == Some(t),
                                    _ => false,
                                }
                            });
                        if accounted_decode
                            && capability.descriptor.read_only
                            && capability.descriptor.adapter == "investigation_captured_evidence_v1"
                            && !admitted_materializations.is_empty()
                        {
                            let mut recovered = current_candidate.clone();
                            for (proposition, evidence_ids) in admitted_materializations {
                                if !recovered.claims.iter().any(|c| {
                                    c.proposition.as_ref() == Some(&proposition)
                                        && evidence_ids.iter().all(|id| c.evidence_ids.contains(id))
                                }) {
                                    materialize_harness_owned_investigation_fact(
                                        &mut recovered,
                                        &HarnessOwnedInvestigationFact {
                                            proposition,
                                            evidence_ids,
                                        },
                                        round_index,
                                    );
                                }
                            }
                            let grounded =
                                run_standard_grounding(current_input.clone(), recovered.clone())?;
                            let previous_targets =
                                coverage.verified_targets(&current_outcome.artifact);
                            let recovered_targets = coverage.verified_targets(&grounded.artifact);
                            verification_progress = recovered_targets
                                .iter()
                                .any(|p| !previous_targets.contains(p))
                                && grounded.verdict != Verdict::Reject;
                            if verification_progress {
                                current_candidate = recovered;
                                current_outcome = grounded;
                                status = InvestigationObservationStatus::VerificationProgress;
                                if let Some(trace) = trace.as_deref_mut() {
                                    trace.record_candidate(regeneration_phase, &current_candidate);
                                    trace.record_grounding(
                                        DiagnosticPhase::new(
                                            "post_investigation_grounding",
                                            Some(round_index),
                                        ),
                                        &current_outcome,
                                    );
                                }
                                observation
                                    .recovered_candidate_regeneration_failures
                                    .push(failure);
                            } else {
                                state.stop(InvestigationStopReason::OperationalTerminal);
                                observation.generation_failure = Some(failure);
                            }
                        } else {
                            state.stop(InvestigationStopReason::OperationalTerminal);
                            observation.generation_failure = Some(failure);
                        }
                        preserve_acquisition_progress(
                            &coverage,
                            Some(&current_outcome.artifact),
                            state.telemetry().stop_reason,
                            failure_context,
                            trace.as_deref_mut(),
                        );
                    }
                }
            }
        } else {
            progress.phase("Verifying", "checking acquisition result");
            current_outcome =
                run_standard_grounding(current_input.clone(), current_candidate.clone())?;
            if let Some(trace) = trace.as_deref_mut() {
                trace.record_grounding(
                    DiagnosticPhase::new("post_investigation_grounding", Some(round_index)),
                    &current_outcome,
                );
            }
        }

        state.record_observation(
            round_index,
            action,
            status,
            admitted_evidence,
            verification_progress,
        );
        preserve_acquisition_progress(
            &coverage,
            Some(&current_outcome.artifact),
            state.telemetry().stop_reason,
            failure_context,
            trace.as_deref_mut(),
        );
        if state.telemetry().stop_reason.is_some() {
            break;
        }
        if current_outcome.verdict == Verdict::Accept
            && coverage.complete(&current_outcome.artifact)
        {
            state.stop(InvestigationStopReason::Resolved);
            break;
        }
        if state.remaining_action_count() == 0 {
            state.stop(InvestigationStopReason::TargetsExhausted);
            break;
        }
    }

    let finalization_targets = coverage.verified_targets(&current_outcome.artifact);
    preserve_acquisition_progress(
        &coverage,
        Some(&current_outcome.artifact),
        state.telemetry().stop_reason,
        failure_context,
        trace,
    );
    observation.telemetry = Some(state.into_telemetry());
    Ok(NaturalInvestigationRun {
        candidate: current_candidate,
        outcome: current_outcome,
        resolution_rounds,
        finalization_targets,
        coverage,
        observation,
    })
}

#[derive(Debug, Clone)]
struct NaturalExecutionSeed {
    input: HarnessInput,
    new_evidence_prefix: String,
    finalization_targets: Vec<Proposition>,
    candidate_materialization_targets: Vec<Proposition>,
    answer_context: Option<answer_context::Config>,
    acquisition_coverage: Option<acquisition_coverage::Ledger>,
}

fn merge_natural_execution_seed(
    mut built: NaturalInputBuild,
    seed: NaturalExecutionSeed,
) -> Result<NaturalInputBuild, CliError> {
    if seed.input.task != built.input.task {
        return Err(CliError::new(
            "session",
            "session task does not match the persisted HarnessInput task",
        ));
    }
    if !seed.input.authority_policy.ranks.is_empty()
        && !built.input.authority_policy.ranks.is_empty()
        && seed.input.authority_policy != built.input.authority_policy
    {
        return Err(CliError::new(
            "session_incompatible",
            "session authority policy conflicts with the current turn input",
        ));
    }

    for (index, evidence) in built.input.evidence.iter_mut().enumerate() {
        evidence.id = format!("{}:{}:{}", seed.new_evidence_prefix, index, evidence.id);
    }

    let mut evidence = seed.input.evidence;
    evidence.extend(built.input.evidence);
    built.input.evidence = evidence;

    let mut hypotheses = seed.input.hypotheses;
    for hypothesis in built.input.hypotheses {
        if !hypotheses.contains(&hypothesis) {
            hypotheses.push(hypothesis);
        }
    }
    built.input.hypotheses = hypotheses;

    let mut assumptions = seed.input.assumptions;
    for assumption in built.input.assumptions {
        if !assumptions.contains(&assumption) {
            assumptions.push(assumption);
        }
    }
    built.input.assumptions = assumptions;

    let mut requirements = seed.input.evidence_requirements;
    for requirement in built.input.evidence_requirements {
        if !requirements.contains(&requirement) {
            requirements.push(requirement);
        }
    }
    built.input.evidence_requirements = requirements;
    if built.input.authority_policy.ranks.is_empty() {
        built.input.authority_policy = seed.input.authority_policy;
    }
    Ok(built)
}

fn materialize_harness_owned_seed_targets(
    candidate: &mut ReasoningCandidate,
    input: &HarnessInput,
    targets: &[Proposition],
) {
    for (index, target) in targets.iter().enumerate() {
        let explicit_for_key = input
            .evidence
            .iter()
            .filter(|evidence| {
                evidence.metadata.provenance_class.as_deref() == Some("explicit_user_fact")
                    && evidence.facts.contains_key(&target.key)
            })
            .collect::<Vec<_>>();
        if explicit_for_key.is_empty()
            || explicit_for_key.iter().any(|evidence| {
                evidence.facts.get(&target.key).map(String::as_str) != Some(target.value.as_str())
            })
        {
            continue;
        }

        candidate
            .claims
            .retain(|claim| claim.proposition.as_ref() != Some(target));

        let mut id = format!("harness_session_correction_target_{index}");
        let mut suffix = 1usize;
        while candidate.claims.iter().any(|claim| claim.id == id) {
            id = format!("harness_session_correction_target_{index}_{suffix}");
            suffix += 1;
        }
        candidate
            .claims
            .push(reasoning_harness_core::CandidateClaim {
                id,
                statement: format!("{} = {}", target.key, target.value),
                proposed_state: reasoning_harness_core::EpistemicState::Assumed,
                proposition: Some(target.clone()),
                evidence_ids: explicit_for_key
                    .into_iter()
                    .map(|evidence| evidence.id.clone())
                    .collect(),
            });
    }
}

async fn execute_natural_inner(
    args: NaturalArgs,
    seed: Option<NaturalExecutionSeed>,
    cancellation: SubprocessCancellation,
    failure_context: run_diagnostics::SharedRunDiagnostics,
    make_generator: impl FnOnce(Provider, &str) -> Result<LiveGenerator, LiveGeneratorInitError>,
) -> Result<NaturalOutput, CliError> {
    if args.source_policy.is_some() {
        return Err(CliError::new(
            "configuration",
            "source-policy is one-shot only; sessions are not supported",
        ));
    }
    let diagnostic_trace_path = args.diagnostic_trace.clone();
    let task = args
        .task
        .as_deref()
        .map(str::trim)
        .filter(|task| !task.is_empty())
        .ok_or_else(|| {
            CliError::new(
                "input",
                "provide a natural-language TASK or use a structured subcommand such as `reason run`",
            )
        })?
        .to_string();
    if args.config.as_ref().is_some_and(|path| is_stdin(path)) {
        return Err(CliError::new(
            "configuration",
            "--config must be a file path; stdin config is not supported",
        ));
    }
    let loaded_config = if args.evaluation_isolated_config {
        let mut loaded = LoadedCliConfig::default();
        merge_config_file(
            &mut loaded,
            args.config.as_ref().ok_or_else(|| {
                CliError::new("configuration", "explicit evaluation config required")
            })?,
            "explicit",
        )
        .map_err(|error| CliError::new("configuration", error))?;
        loaded
    } else if args.no_config {
        LoadedCliConfig::default()
    } else {
        load_cli_config(args.config.as_ref())
            .map_err(|error| CliError::new("configuration", error))?
    };
    let supplied_answer_context = seed
        .as_ref()
        .and_then(|seed| seed.answer_context.clone())
        .or_else(|| loaded_config.config.answer_context.clone());
    let answer_context_config = if let Some(pinned) = &args.pinned_answer_context {
        if [
            seed.as_ref().and_then(|seed| seed.answer_context.as_ref()),
            loaded_config.config.answer_context.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|supplied| Some(supplied) != pinned.as_ref())
        {
            return Err(CliError::new(
                "session_incompatible",
                "source-context configuration differs from this session; start a new session to change it",
            ));
        }
        pinned.clone()
    } else {
        supplied_answer_context
    };
    if let Some(config) = &answer_context_config {
        config
            .validate()
            .map_err(|error| CliError::new("configuration", error))?;
    }
    let external_resolver_config = resolve_external_command_config(&args, &loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let external_admission_config = resolve_external_admission_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let mcp_resolver_config = resolve_mcp_readonly_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let mcp_remote_config = resolve_mcp_remote_readonly_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    ensure_mcp_transport_exclusivity(mcp_resolver_config.is_some(), mcp_remote_config.is_some())
        .map_err(|error| CliError::new("configuration", error))?;
    let mcp_admission_config = resolve_mcp_admission_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let mcp_remote_admission_config = resolve_mcp_remote_admission_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let trusted_verifier_config = resolve_trusted_command_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let investigation_config = resolve_investigation_config(&loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let investigation_has_admission = investigation_config.as_ref().is_some_and(|config| {
        config
            .capabilities
            .iter()
            .any(|capability| capability.admission.is_some())
    });
    let usage_budget = resolve_usage_budget(&args, &loaded_config)
        .map_err(|error| CliError::new("configuration", error))?;
    let configured_resolver_modes = usize::from(!args.resolver_fact.is_empty())
        + usize::from(external_resolver_config.is_some())
        + usize::from(mcp_resolver_config.is_some() || mcp_remote_config.is_some())
        + usize::from(investigation_config.is_some());
    if configured_resolver_modes > 1 {
        return Err(CliError::new(
            "configuration",
            "choose exactly one acquisition lane: --resolver-fact, external_command, local/remote MCP, or investigation",
        ));
    }
    if mcp_admission_config.is_some() && mcp_resolver_config.is_none() {
        return Err(CliError::new(
            "configuration",
            "resolution.mcp_readonly.admission requires resolution.mcp_readonly",
        ));
    }
    if mcp_remote_admission_config.is_some() && mcp_remote_config.is_none() {
        return Err(CliError::new(
            "configuration",
            "resolution.mcp_remote_readonly.admission requires resolution.mcp_remote_readonly",
        ));
    }
    let resolved = resolve_run_config(
        false,
        args.provider,
        args.model.clone(),
        args.max_tokens,
        args.format,
        loaded_config,
    )
    .map_err(|error| CliError::new("configuration", error))?;
    let provider = resolved.provider.ok_or_else(|| {
        CliError::new(
            "configuration",
            "natural-language mode requires a live provider in config or --provider",
        )
    })?;
    let model = resolved
        .model
        .as_deref()
        .expect("natural live config validates model presence")
        .to_string();
    let progress = progress::ProgressReporter::new(resolved.format, args.verbose, args.plain);
    let built = build_natural_input(&args, &task)?;
    let seed_finalization_targets = seed
        .as_ref()
        .map(|seed| seed.finalization_targets.clone())
        .unwrap_or_default();
    let mut acquisition_ledger = seed
        .as_ref()
        .and_then(|seed| seed.acquisition_coverage.clone());
    let seed_candidate_materialization_targets = seed
        .as_ref()
        .map(|seed| seed.candidate_materialization_targets.clone())
        .unwrap_or_default();
    let built = if let Some(seed) = seed {
        merge_natural_execution_seed(built, seed)?
    } else {
        built
    };
    let safety_profile = args.safety_profile.runtime_profile();
    let safety_runtime = safety_profile.identity();
    let mut diagnostic_trace = diagnostic_trace_path
        .as_ref()
        .map(|_| DiagnosticTraceRecorder::new(provider_name(provider), &model, args.seed));
    if let (Some(path), Some(trace)) = (diagnostic_trace_path, diagnostic_trace.as_mut()) {
        trace.preserve_on_exit(path, failure_context.clone());
    }
    let evaluation_limits = args
        .evaluation_http_limits_json
        .as_deref()
        .map(|raw| {
            evaluation_http::HttpLimits::parse(raw, args.evaluation_http_loopback_url.is_some())
        })
        .transpose()
        .map_err(|error| CliError::new("configuration", error))?;
    if args.evaluation_http_journal_fd.is_some()
        && args.evaluation_http_loopback_url.is_none()
        && evaluation_limits.is_none()
    {
        return Err(CliError::new(
            "configuration",
            "native provider execution requires frozen HTTP limits",
        ));
    }
    let mut generator = make_generator(provider, &model)
        .map_err(|error| CliError::new(error.failure_class, error.message))?;
    if let Some(fd) = args.evaluation_http_journal_fd {
        let sink = evaluation_http::EvaluationHttpJournal::from_fd(
            fd,
            args.evaluation_http_binding_sha256.as_deref().unwrap_or(""),
            args.evaluation_http_max_attempts.unwrap_or(0),
            args.evaluation_http_token_reserve.unwrap_or(0),
            evaluation_limits.clone(),
        )
        .map_err(|error| CliError::new("transport", error.to_string()))?;
        match &mut generator {
            LiveGenerator::Mistral(adapter) => {
                adapter.set_http_observer(Arc::new(sink));
                if let Some(url) = &args.evaluation_http_loopback_url {
                    adapter
                        .set_evaluation_loopback_url(url)
                        .map_err(|error| CliError::new("configuration", error.to_string()))?;
                }
            }
            _ => {
                return Err(CliError::new(
                    "configuration",
                    "evaluation HTTP journaling currently supports Mistral only",
                ));
            }
        }
    }
    if args.mistral_accounted_retry {
        if evaluation_limits.is_some() || model != "ministral-8b-2512" {
            return Err(CliError::new(
                "configuration",
                "accounted retry requires pinned Mistral development mode",
            ));
        }
        match &mut generator {
            LiveGenerator::Mistral(adapter) => adapter.set_accounted_retry(true),
            LiveGenerator::Planning { .. } if provider == Provider::Mistral => {}
            _ => {
                return Err(CliError::new(
                    "configuration",
                    "accounted retry supports Mistral only",
                ));
            }
        }
    }
    generator.set_single_provider_attempt(
        evaluation_limits.is_some()
            || usage_budget.max_output_tokens.is_some()
            || usage_budget.max_total_tokens.is_some(),
    );
    let mut usage_tracker =
        usage_budget::UsageTracker::new(usage_budget, args.session_usage_baseline.clone())?;
    if args.mistral_accounted_retry {
        usage_tracker.enable_accounted_retry();
    }
    usage_tracker.preserve_on_exit(failure_context.clone());
    if investigation_config.is_some() || acquisition_ledger.is_some() {
        preserve_acquisition_progress(
            acquisition_ledger
                .as_ref()
                .unwrap_or(&acquisition_coverage::Ledger::unavailable()),
            None,
            None,
            &failure_context,
            diagnostic_trace.as_mut(),
        );
    }
    let initial_generation_phase = DiagnosticPhase::new("initial_generation", None);
    let initial_max_tokens = usage_tracker.cap_next_model_tokens(resolved.max_tokens)?;
    progress.phase("Planning", "waiting on provider for the initial candidate");
    let (mut candidate, generation) = progress
        .wait_for_provider(
            "waiting on the selected provider for the initial candidate",
            generator.generate_traced(
                &built.input,
                initial_max_tokens,
                args.seed,
                &model,
                DiagnosticTraceCall {
                    limits: usage_tracker.generation_limits(),
                    recorder: diagnostic_trace.as_mut(),
                    phase: initial_generation_phase,
                },
            ),
        )
        .await
        .map_err(|failure| {
            let failure = failure.at_model_output_phase(ModelOutputPhase::InitialCandidate);
            progress.failure(&failure);
            // Preserve observed attempts even when generation never returned a candidate.
            // Accounting errors supersede a successfully decoded provider body:
            // they are operational stops, never prospective quality-invalid events.
            match usage_tracker.record_failure(&failure) {
                Ok(()) => {
                    let mut error =
                        CliError::new(failure.failure_class, format_generation_failure(&failure));
                    error.model_output_diagnostic = failure.model_output_diagnostic;
                    error
                }
                Err(accounting_error) => accounting_error,
            }
        })?;
    progress.provider(&generation);
    usage_tracker.record_generation(&generation)?;
    if let Some(trace) = diagnostic_trace.as_mut() {
        trace.record_candidate(initial_generation_phase, &candidate);
    }
    materialize_harness_owned_seed_targets(
        &mut candidate,
        &built.input,
        &seed_candidate_materialization_targets,
    );

    progress.phase(
        "Verifying",
        "checking generated claims against Harness evidence",
    );
    if let Some(ledger) = acquisition_ledger.as_mut() {
        ledger.bind_evidence(&built.input.evidence);
        for (proposition, evidence_ids) in ledger.materialization_facts(&built.input.evidence) {
            materialize_harness_owned_investigation_fact(
                &mut candidate,
                &HarnessOwnedInvestigationFact {
                    proposition,
                    evidence_ids,
                },
                0,
            );
        }
    }
    let initial_outcome = run_standard_grounding(built.input.clone(), candidate.clone())?;
    if let Some(ledger) = &acquisition_ledger {
        preserve_acquisition_progress(
            ledger,
            Some(&initial_outcome.artifact),
            None,
            &failure_context,
            diagnostic_trace.as_mut(),
        );
    }
    if let Some(trace) = diagnostic_trace.as_mut() {
        trace.record_grounding(
            DiagnosticPhase::new("initial_grounding", None),
            &initial_outcome,
        );
    }
    let resolver = LocalFactStoreResolver {
        facts: built.resolver_facts.clone(),
    };
    let external_resolver = external_resolver_config
        .map(|config| ExternalCommandResolver::new(config).with_cancellation(cancellation.clone()));
    let external_admission = external_admission_config.map(ExternalEvidenceAdmissionPolicy::new);
    let mcp_resolver_id = if mcp_remote_config.is_some() {
        Some(MCP_REMOTE_READONLY_RESOLVER_ID)
    } else if mcp_resolver_config.is_some() {
        Some(MCP_READONLY_V3_RESOLVER_ID)
    } else {
        None
    };
    let mut mcp_scope_recovery: Option<(String, McpRemoteScopeChallengeState)> = None;
    let mut mcp_input_required: Option<(String, McpRemoteInputRequiredState)> = None;
    let mcp_resolver: Option<Box<dyn ResolutionResolver>> =
        if let Some(config) = mcp_resolver_config {
            Some(Box::new(
                McpReadOnlyResolverV3::new(config).with_cancellation(cancellation.clone()),
            ))
        } else if let Some(config) = mcp_remote_config {
            let token = config
                .oauth
                .as_ref()
                .map(|oauth| {
                    mcp_oauth::access_token(
                        &config.resolver.server_id,
                        &config.resolver.endpoint,
                        oauth,
                    )
                })
                .transpose()?;
            let server_name = config.resolver.server_id.clone();
            let resolver = McpRemoteReadOnlyResolver::new(config.resolver, token)
                .map_err(|kind| {
                    CliError::new(
                        "mcp_configuration",
                        format!("remote MCP resolver rejected configuration: {kind:?}"),
                    )
                })?
                .with_cancellation(cancellation.clone());
            mcp_scope_recovery = Some((server_name.clone(), resolver.scope_challenge_state()));
            mcp_input_required = Some((server_name, resolver.input_required_state()));
            Some(Box::new(resolver))
        } else {
            None
        };
    let mcp_admission = mcp_admission_config
        .or(mcp_remote_admission_config)
        .map(ExternalEvidenceAdmissionPolicy::new);
    let trusted_verifier = trusted_verifier_config
        .map(|config| TrustedCommandVerifier::new(config).with_cancellation(cancellation.clone()));
    let mut resolution_rounds = Vec::new();
    let mut investigation_observation = None;
    let mut final_artifact = initial_outcome.artifact.clone();
    let mut final_verdict = initial_outcome.verdict;
    let mut finalization_targets = built.input.hypotheses.clone();
    if finalization_targets.is_empty() {
        finalization_targets = seed_finalization_targets;
    }

    if final_verdict != Verdict::Accept || investigation_config.is_some() {
        if let Some(config) = investigation_config.as_ref() {
            let run = run_natural_investigation(NaturalInvestigationCall {
                safety_profile,
                task: &task,
                input: built.input.clone(),
                candidate: candidate.clone(),
                initial_outcome: initial_outcome.clone(),
                generator: &generator,
                trace: diagnostic_trace.as_mut(),
                config,
                model: &model,
                max_tokens: resolved.max_tokens,
                seed: args.seed,
                usage: &mut usage_tracker,
                progress: &progress,
                cancellation: &cancellation,
                seed_coverage: acquisition_ledger.take(),
                failure_context: &failure_context,
            })
            .await?;
            if finalization_targets.is_empty() {
                finalization_targets = run.finalization_targets.clone();
            }
            acquisition_ledger = Some(run.coverage);
            candidate = run.candidate;
            final_artifact = run.outcome.artifact.clone();
            final_verdict = run.outcome.verdict;
            resolution_rounds.extend(run.resolution_rounds);
            investigation_observation = Some(run.observation);
        } else {
            progress.phase("Acquiring", "running bounded evidence acquisition");
            let round = if !resolver.facts.is_empty() {
                Some(run_local_resolution(
                    built.input.clone(),
                    candidate.clone(),
                    &resolver,
                    args.max_resolution_attempts,
                )?)
            } else if let Some(external) = external_resolver.as_ref() {
                Some(run_external_resolution(
                    built.input.clone(),
                    candidate.clone(),
                    external,
                    external_admission.as_ref(),
                    args.max_resolution_attempts,
                )?)
            } else if let Some(mcp) = mcp_resolver.as_ref() {
                Some(run_mcp_resolution(
                    built.input.clone(),
                    candidate.clone(),
                    mcp.as_ref(),
                    mcp_admission.as_ref(),
                    args.max_resolution_attempts,
                    mcp_scope_recovery.as_ref(),
                    mcp_input_required.as_ref(),
                )?)
            } else {
                None
            };
            if let Some(round) = round {
                progress.phase("Verifying", "checking acquired evidence");
                usage_tracker.record_resolution(&round);
                final_artifact = round.final_artifact.clone();
                final_verdict = round.final_verdict;
                resolution_rounds.push(round);
            }
        }
    }
    if final_verdict != Verdict::Accept {
        if let Some(verifier) = trusted_verifier.as_ref() {
            progress.phase("Acquiring", "running the configured trusted verifier");
            let round = run_trusted_resolution(
                input_from_artifact(&final_artifact),
                candidate.clone(),
                verifier,
                args.max_resolution_attempts,
            )?;
            progress.phase("Verifying", "checking trusted verification result");
            usage_tracker.record_resolution(&round);
            final_artifact = round.final_artifact.clone();
            final_verdict = round.final_verdict;
            resolution_rounds.push(round);
        }
    }

    // A refuted, model-authored *alternative value* must not permanently
    // veto a separate official fact verified by current structured receipts.
    // Keep the original Reject and candidate in the diagnostic trace, unbind
    // only that disproved model value, and rerun the entire grounding pipeline.
    // This does not rewrite any acquired evidence, resolver attempt or history.
    if final_verdict == Verdict::Reject
        && investigation_config.is_some()
        && trusted_verifier.is_none()
        && acquisition_ledger
            .as_ref()
            .is_some_and(|ledger| ledger.plan_admitted)
        && let Some(config) = answer_context_config.as_ref()
    {
        let mut corrected_candidate = candidate.clone();
        let unbound = answer_context::unbind_refuted_model_fact_keys(
            config,
            &final_artifact,
            &mut corrected_candidate,
        );
        if !unbound.is_empty() {
            if let Some(trace) = diagnostic_trace.as_mut() {
                trace.record_candidate(
                    DiagnosticPhase::new("refuted_model_fact_unbinding", None),
                    &corrected_candidate,
                );
            }
            let corrected = run_standard_grounding(
                input_from_artifact(&final_artifact),
                corrected_candidate.clone(),
            )?;
            // No answer authority is carried forward from the original
            // rejected artifact: only freshly verified current claims count.
            if let Some(trace) = diagnostic_trace.as_mut() {
                trace.record_grounding(
                    DiagnosticPhase::new("source_bound_correction_reground", None),
                    &corrected,
                );
            }
            candidate = corrected_candidate;
            final_artifact = corrected.artifact;
            final_verdict = corrected.verdict;
        }
    }

    if let Some(ledger) = acquisition_ledger.as_mut() {
        ledger.bind_existing(&final_artifact);
        for target in ledger.verified_targets(&final_artifact) {
            if !finalization_targets.contains(&target) {
                finalization_targets.push(target);
            }
        }
        preserve_acquisition_progress(
            ledger,
            Some(&final_artifact),
            investigation_observation
                .as_ref()
                .and_then(|o| o.telemetry.as_ref())
                .and_then(|t| t.stop_reason),
            &failure_context,
            diagnostic_trace.as_mut(),
        );
    }

    // A model-proposed investigation plan may omit a selector even when a
    // separate pinned, source-versioned fact already has an exact current
    // structured verification receipt. Keep that verified requested facet
    // available for canonical final-render recovery; model text cannot create
    // this authority and the normal safety/source gates still run afterwards.
    if let Some(config) = answer_context_config.as_ref() {
        for target in answer_context::verified_source_targets(config, &final_artifact) {
            if !finalization_targets.contains(&target) {
                finalization_targets.push(target);
            }
        }
    }

    if let Some(trace) = diagnostic_trace.as_mut() {
        trace.record_grounding(
            DiagnosticPhase::new("pre_final_render_artifact", None),
            &HarnessOutcome {
                verdict: final_verdict,
                artifact: final_artifact.clone(),
            },
        );
    }

    let mut rendering = Vec::new();
    let mut rendering_failure = None;
    let mut safety_observations = Vec::new();
    let mut finalization;
    let mut final_rendered_claims = Vec::new();
    let mut render_round = 0usize;
    loop {
        render_round += 1;
        progress.phase("Finalizing", "rendering the Harness-verified answer");
        let final_render_phase = DiagnosticPhase::new("final_render", Some(render_round));
        // A spent model budget does not forbid deterministic rendering of the
        // complete, exact verified target set. Keep the original budget error
        // for other profiles or when any target still needs a model safety check.
        let render_budget = usage_tracker.cap_next_model_tokens(resolved.max_tokens);
        // Reuse existing exact target authority, including the explicitly
        // qualified Unknown-verdict path. Do not promote the global verdict,
        // omit additional verified claims, or enter acquisition/context lanes.
        let budget_canonical_answer = || {
            canonical_verified_target_answer(&final_artifact, final_verdict, &finalization_targets)
                .or_else(|| {
                    budget_verified_partial_answer(
                        &final_artifact,
                        final_verdict,
                        &finalization_targets,
                        acquisition_ledger.is_some() || answer_context_config.is_some(),
                    )
                })
        };
        // With an exact complete target set, reserve the known remaining
        // logical calls for required independent safety, not model wording.
        // No acquisition/context expansion may introduce extra targets here.
        // Token and provider-attempt limits still apply at each real dispatch.
        let safety_reserve_answer = if render_budget.is_ok()
            && safety_profile == AnswerSafetyProfile::VerifiedTargetV1
            && acquisition_ledger.is_none()
            && answer_context_config.is_none()
            && let Some(remaining) = usage_tracker.remaining_model_calls()
            && remaining > 0
            && let Some(answer) = budget_canonical_answer()
            && (final_verdict == Verdict::Unknown
                || final_artifact.claims.iter().all(|claim| {
                    claim
                        .proposition
                        .as_ref()
                        .is_some_and(|p| answer.factual_claims.iter().any(|c| &c.proposition == p))
                })) {
            let mut required = 0u64;
            let mut eligible = true;
            for claim in &answer.factual_claims {
                match reasoning_harness_core::try_local_answer_safety_gate(
                    safety_profile,
                    &model,
                    &claim.proposition,
                    &final_artifact,
                ) {
                    Ok(None) => required += 1,
                    Ok(Some(o))
                        if o.disposition == AnswerSafetyDisposition::PreserveBaseline
                            && o.trusted_verification_short_circuit => {}
                    _ => {
                        eligible = false;
                        break;
                    }
                }
            }
            (eligible && required == remaining).then_some(answer)
        } else {
            None
        };
        // No admissible proposition exists and there is no remaining evidence
        // or configured resolution/composition path. Renderer prose is never
        // authoritative: another generation cannot make this answer grounded.
        // Keep the existing budget/error semantics and all other render paths.
        let terminal_no_evidence = safety_profile == AnswerSafetyProfile::VerifiedTargetV1
            && final_verdict == Verdict::Unknown
            && (final_artifact.evidence.is_empty()
                || (!args.fact.is_empty()
                    && final_artifact.evidence.iter().all(|e| {
                        e.source == "cli:--fact"
                            && e.metadata.provenance_class.as_deref() == Some("explicit_user_fact")
                            && e.facts.len() == 1
                            && e.metadata.scope.is_none()
                            && e.metadata.temporal.is_none()
                    })))
            && final_artifact.inferences.is_empty()
            && final_artifact.adversarial_findings.is_empty()
            && final_artifact.assumption_findings.is_empty()
            && final_artifact.evidence_qualification_findings.is_empty()
            && final_artifact.candidate_diagnostics.is_empty()
            && final_artifact.authority_policy.ranks.is_empty()
            && final_artifact.hypotheses.is_empty()
            && final_artifact.assumptions.is_empty()
            && final_artifact.evidence_requirements.is_empty()
            && final_artifact.verification_receipts.is_empty()
            && !final_artifact.claims.is_empty()
            && final_artifact.claims.iter().all(|claim| {
                claim.state == reasoning_harness_core::EpistemicState::Unknown
                    && claim.proposition.is_none()
                    && claim.evidence_ids.is_empty()
            })
            && finalization_targets.is_empty()
            && acquisition_ledger.is_none()
            && answer_context_config.is_none()
            && investigation_config.is_none()
            && resolver.facts.is_empty()
            && external_resolver.is_none()
            && mcp_resolver.is_none()
            && trusted_verifier.is_none()
            && built.context.files.is_empty()
            && built.context.stdin_context_bytes == 0
            && args.interactive_context.is_empty();
        let explicit_fact_answer = if render_budget.is_ok()
            && safety_profile == AnswerSafetyProfile::VerifiedTargetV1
            && acquisition_ledger.is_none()
            && answer_context_config.is_none()
            && investigation_config.is_none()
            && resolver.facts.is_empty()
            && external_resolver.is_none()
            && mcp_resolver.is_none()
            && trusted_verifier.is_none()
            && built.context.files.is_empty()
            && built.context.stdin_context_bytes == 0
            && args.interactive_context.is_empty()
            && !args.fact.is_empty()
        {
            canonical_explicit_fact_answer(
                &final_artifact,
                final_verdict,
                &finalization_targets,
                &model,
            )
        } else {
            None
        };
        let mut rendered = match render_budget {
            Ok(_) if explicit_fact_answer.is_some() => {
                let answer = explicit_fact_answer.expect("checked explicit fact candidate");
                if let Some(trace) = diagnostic_trace.as_mut() {
                    trace.record_final_render(
                        final_render_phase,
                        render_round,
                        "canonical_explicit_facts",
                        &answer,
                    );
                }
                answer
            }
            Ok(_) if terminal_no_evidence => {
                let answer = CanonicalFinalAnswerRenderer.render(&final_artifact, final_verdict);
                if let Some(trace) = diagnostic_trace.as_mut() {
                    trace.record_final_render(
                        final_render_phase,
                        render_round,
                        if final_artifact.evidence.is_empty() {
                            "canonical_no_evidence"
                        } else {
                            "canonical_no_bound_proposition"
                        },
                        &answer,
                    );
                }
                answer
            }
            Ok(_) if safety_reserve_answer.is_some() => {
                let answer = safety_reserve_answer.expect("checked reserve candidate");
                progress.phase(
                    "Finalizing",
                    "using verified targets; preserving calls for independent safety",
                );
                if let Some(trace) = diagnostic_trace.as_mut() {
                    trace.record_final_render(
                        final_render_phase,
                        render_round,
                        "canonical_safety_budget_reserve",
                        &answer,
                    );
                }
                answer
            }
            Err(error)
                if error.failure_class == "usage_budget_exceeded"
                    && safety_profile == AnswerSafetyProfile::VerifiedTargetV1 =>
            {
                let Some(answer) = budget_canonical_answer() else {
                    return Err(error);
                };
                // Preflight through the same Core safety authority. The normal
                // gate below still runs, records its decisions and blocks output
                // if any target is not safe. Never call a model in this branch.
                for claim in &answer.factual_claims {
                    let local = reasoning_harness_core::try_local_answer_safety_gate(
                        safety_profile,
                        &model,
                        &claim.proposition,
                        &final_artifact,
                    )
                    .map_err(|e| CliError::new(answer_safety_error_class(&e), e.to_string()))?;
                    if !local.is_some_and(|o| {
                        o.disposition == AnswerSafetyDisposition::PreserveBaseline
                            && o.trusted_verification_short_circuit
                    }) {
                        return Err(error);
                    }
                }
                let failure = GenerationFailure {
                    usage: None,
                    provider: generator.provider_label(),
                    model: model.clone(),
                    latency_ms: 0,
                    provider_attempts: 0,
                    failure_class: error.failure_class,
                    message: error.message,
                    local_model_output_decode: false,
                    model_output_diagnostic: None,
                };
                progress.failure(&failure);
                rendering_failure = Some(failure);
                if let Some(trace) = diagnostic_trace.as_mut() {
                    trace.record_final_render(
                        final_render_phase,
                        render_round,
                        "canonical_budget_fallback",
                        &answer,
                    );
                }
                answer
            }
            Err(error) => return Err(error),
            Ok(render_max_tokens) => match progress
                .wait_for_provider(
                    "waiting on the selected provider for final rendering",
                    generator.render_final_traced(
                        FinalRenderCall {
                            provider: generator.provider_label(),
                            requested_model: &model,
                            task: &task,
                            artifact: &final_artifact,
                            verdict: final_verdict,
                            max_tokens: render_max_tokens,
                            seed: args.seed,
                        },
                        DiagnosticTraceCall {
                            limits: usage_tracker.generation_limits(),
                            recorder: diagnostic_trace.as_mut(),
                            phase: final_render_phase,
                        },
                    ),
                )
                .await
            {
                Ok((answer, observation)) => {
                    progress.provider(&observation);
                    usage_tracker.record_generation(&observation)?;
                    rendering.push(observation);
                    if let Some(trace) = diagnostic_trace.as_mut() {
                        trace.record_final_render(
                            final_render_phase,
                            render_round,
                            "model",
                            &answer,
                        );
                    }
                    answer
                }
                Err(failure) => {
                    let failure = failure.at_model_output_phase(ModelOutputPhase::FinalRender);
                    progress.failure(&failure);
                    usage_tracker.record_failure(&failure)?;
                    rendering_failure = Some(failure);
                    let answer = canonical_verified_target_answer(
                        &final_artifact,
                        final_verdict,
                        &finalization_targets,
                    )
                    .unwrap_or_else(|| {
                        CanonicalFinalAnswerRenderer.render(&final_artifact, final_verdict)
                    });
                    if let Some(trace) = diagnostic_trace.as_mut() {
                        trace.record_final_render(
                            final_render_phase,
                            render_round,
                            "canonical_fallback",
                            &answer,
                        );
                    }
                    answer
                }
            },
        };
        finalization = finalize_answer(
            &final_artifact,
            final_verdict,
            rendered.clone(),
            FinalizationPolicy::default(),
        );
        if let Some(trace) = diagnostic_trace.as_mut() {
            trace.record_finalization(
                DiagnosticPhase::new("finalization", Some(render_round)),
                render_round,
                "renderer_candidate",
                &finalization,
            );
        }
        if matches!(
            finalization.status,
            FinalizationStatus::Unresolved | FinalizationStatus::RequiresVerification
        ) {
            if let Some(recovered) = canonical_verified_target_answer(
                &final_artifact,
                final_verdict,
                &finalization_targets,
            ) {
                rendered = recovered;
                finalization = finalize_answer(
                    &final_artifact,
                    final_verdict,
                    rendered.clone(),
                    FinalizationPolicy::default(),
                );
                if let Some(trace) = diagnostic_trace.as_mut() {
                    trace.record_final_render(
                        final_render_phase,
                        render_round,
                        "canonical_verified_target",
                        &rendered,
                    );
                    trace.record_finalization(
                        DiagnosticPhase::new("finalization", Some(render_round)),
                        render_round,
                        "canonical_verified_target",
                        &finalization,
                    );
                }
            }
        }
        if matches!(
            finalization.status,
            FinalizationStatus::Unresolved | FinalizationStatus::RequiresVerification
        ) {
            if let Some((recovered, recovered_finalization)) =
                canonical_verified_target_partial_answer(
                    &final_artifact,
                    final_verdict,
                    &finalization_targets,
                )
            {
                rendered = recovered;
                finalization = recovered_finalization;
                if let Some(trace) = diagnostic_trace.as_mut() {
                    trace.record_final_render(
                        final_render_phase,
                        render_round,
                        "canonical_verified_target_partial",
                        &rendered,
                    );
                    trace.record_finalization(
                        DiagnosticPhase::new("finalization", Some(render_round)),
                        render_round,
                        "canonical_verified_target_partial",
                        &finalization,
                    );
                }
            }
        }
        if let Some((recovered, recovered_finalization)) =
            recover_verified_target_renderer_downgrade(
                &final_artifact,
                final_verdict,
                &finalization_targets,
                &rendered,
                &finalization,
            )
        {
            rendered = recovered;
            finalization = recovered_finalization;
            if let Some(trace) = diagnostic_trace.as_mut() {
                trace.record_final_render(
                    final_render_phase,
                    render_round,
                    "renderer_downgrade_recovery",
                    &rendered,
                );
                trace.record_finalization(
                    DiagnosticPhase::new("finalization", Some(render_round)),
                    render_round,
                    "renderer_downgrade_recovery",
                    &finalization,
                );
            }
        }
        if let Some((recovered, recovered_finalization)) =
            canonical_verified_target_reject_partial_answer(
                &final_artifact,
                final_verdict,
                &finalization_targets,
            )
        {
            rendered = recovered;
            finalization = recovered_finalization;
            if let Some(trace) = diagnostic_trace.as_mut() {
                trace.record_final_render(
                    final_render_phase,
                    render_round,
                    "canonical_verified_target_reject_partial",
                    &rendered,
                );
                trace.record_finalization(
                    DiagnosticPhase::new("finalization", Some(render_round)),
                    render_round,
                    "canonical_verified_target_reject_partial",
                    &finalization,
                );
            }
        }
        if let Some(ledger) = &acquisition_ledger
            && let Some((candidate, hard)) = ledger.recover_rendered(
                &final_artifact,
                final_verdict,
                &rendered,
                &finalization_targets,
            )
        {
            rendered = candidate;
            finalization = hard;
            if let Some(trace) = diagnostic_trace.as_mut() {
                trace.record_final_render(
                    final_render_phase,
                    render_round,
                    "canonical_acquisition_coverage_recovery",
                    &rendered,
                );
                trace.record_finalization(
                    DiagnosticPhase::new("finalization", Some(render_round)),
                    render_round,
                    "canonical_acquisition_coverage_recovery",
                    &finalization,
                );
            }
        }
        let rendered_for_safety = rendered.clone();
        progress.phase("Verifying", "running the answer-safety gate");
        let (gated, observations) = progress
            .wait_for_provider(
                "waiting on the selected provider for answer-safety verification",
                apply_natural_answer_safety(NaturalAnswerSafetyCall {
                    profile: safety_profile,
                    generator: &generator,
                    model: &model,
                    artifact: &final_artifact,
                    rendered: &rendered_for_safety,
                    baseline: finalization,
                    max_tokens: resolved.max_tokens,
                    seed: args.seed,
                    render_round,
                    usage: &mut usage_tracker,
                    trace: diagnostic_trace.as_mut(),
                }),
            )
            .await?;
        for observation in &observations {
            if let Some(sufficiency) = observation.observation.sufficiency.as_ref() {
                progress
                    .provider_attempts(generator.provider_label(), sufficiency.provider_attempts);
            }
        }
        finalization = gated;
        final_rendered_claims.clone_from(&rendered.factual_claims);
        if let Some(trace) = diagnostic_trace.as_mut() {
            trace.record_finalization(
                DiagnosticPhase::new("finalization", Some(render_round)),
                render_round,
                "answer_safety",
                &finalization,
            );
        }
        safety_observations.extend(observations);
        if finalization.status != FinalizationStatus::RequiresVerification
            || (resolver.facts.is_empty()
                && external_resolver.is_none()
                && mcp_resolver.is_none()
                && trusted_verifier.is_none())
            || render_round >= 2
        {
            break;
        }

        let mut retry_input = input_from_artifact(&final_artifact);
        for proposition in &finalization.uncovered_propositions {
            if !retry_input.hypotheses.contains(proposition) {
                retry_input.hypotheses.push(proposition.clone());
            }
        }
        let before = final_artifact.clone();
        progress.phase(
            "Acquiring",
            "resolving uncovered propositions before finalization retry",
        );
        let round = if let Some(verifier) = trusted_verifier.as_ref() {
            run_trusted_resolution(
                retry_input,
                candidate.clone(),
                verifier,
                args.max_resolution_attempts,
            )?
        } else if !resolver.facts.is_empty() {
            run_local_resolution(
                retry_input,
                candidate.clone(),
                &resolver,
                args.max_resolution_attempts,
            )?
        } else if let Some(external) = external_resolver.as_ref() {
            run_external_resolution(
                retry_input,
                candidate.clone(),
                external,
                external_admission.as_ref(),
                args.max_resolution_attempts,
            )?
        } else {
            run_mcp_resolution(
                retry_input,
                candidate.clone(),
                mcp_resolver
                    .as_deref()
                    .expect("MCP resolver availability checked above"),
                mcp_admission.as_ref(),
                args.max_resolution_attempts,
                mcp_scope_recovery.as_ref(),
                mcp_input_required.as_ref(),
            )?
        };
        progress.phase("Verifying", "checking retry evidence");
        usage_tracker.record_resolution(&round);
        final_artifact = round.final_artifact.clone();
        final_verdict = round.final_verdict;
        resolution_rounds.push(round);
        if let Some(trace) = diagnostic_trace.as_mut() {
            trace.record_grounding(
                DiagnosticPhase::new("finalization_retry_resolution", Some(render_round)),
                &HarnessOutcome {
                    verdict: final_verdict,
                    artifact: final_artifact.clone(),
                },
            );
        }
        if final_artifact == before {
            break;
        }
    }

    let answer_context = if let Some(config) = &answer_context_config {
        let (composed, view) = answer_context::compose(
            config,
            &final_artifact,
            &final_rendered_claims,
            finalization,
        )
        .map_err(|error| CliError::new("answer_context_binding", error))?;
        finalization = composed;
        if let Some(trace) = diagnostic_trace.as_mut() {
            trace.record_finalization(
                DiagnosticPhase::new("source_context", Some(render_round)),
                render_round,
                "source_context",
                &finalization,
            );
        }
        Some(view)
    } else {
        None
    };
    let acquisition_coverage = if let Some(ledger) = &acquisition_ledger {
        let stop_reason = investigation_observation
            .as_ref()
            .and_then(|o| o.telemetry.as_ref())
            .and_then(|t| t.stop_reason);
        let (composed, view) = acquisition_coverage::compose(
            ledger,
            &final_artifact,
            &final_rendered_claims,
            finalization,
            stop_reason,
        )
        .map_err(|e| CliError::new("investigation_coverage", e))?;
        finalization = composed;
        if let Some(trace) = diagnostic_trace.as_mut() {
            trace.record_acquisition_coverage(&view);
            trace.record_finalization(
                DiagnosticPhase::new("acquisition_coverage", Some(render_round)),
                render_round,
                "acquisition_coverage",
                &finalization,
            );
        }
        Some(view)
    } else {
        None
    };
    progress.done();
    let output = NaturalOutput {
        output_contract: if acquisition_coverage.is_some() {
            acquisition_coverage::OUTPUT_ID
        } else if answer_context_config.is_some() {
            answer_context::OUTPUT_ID
        } else {
            NATURAL_OUTPUT_CONTRACT_ID
        },
        task,
        configuration: RunConfigurationObservation {
            mode: "natural_language_provider",
            provider: Some(provider_name(provider)),
            model: Some(model),
            max_tokens: Some(resolved.max_tokens),
            resolver_adapter: if investigation_config.is_some() {
                Some(INVESTIGATION_RUNTIME_ID)
            } else if external_resolver.is_some() {
                Some(EXTERNAL_COMMAND_RESOLVER_ID)
            } else if mcp_resolver.is_some() {
                mcp_resolver_id
            } else if !resolver.facts.is_empty() {
                Some("cli_local_fact_store")
            } else {
                None
            },
            resolver_admission: if investigation_has_admission
                || external_admission.is_some()
                || mcp_admission.is_some()
            {
                Some(EXTERNAL_EVIDENCE_ADMISSION_ID)
            } else {
                None
            },
            trusted_verifier: trusted_verifier
                .as_ref()
                .map(|_| TRUSTED_COMMAND_VERIFIER_ID),
            output_format: resolved.format,
            config_sources: resolved.config_sources,
        },
        safety_runtime,
        safety_observations,
        context: built.context,
        candidate,
        generation,
        usage: usage_tracker.report(),
        initial_outcome,
        final_outcome: HarnessOutcome {
            verdict: final_verdict,
            artifact: final_artifact,
        },
        resolution_rounds,
        investigation: investigation_observation,
        finalization,
        acquisition_coverage,
        answer_context,
        answer_context_config: answer_context_config.clone(),
        exposed_text: NaturalExposedTextObservation {
            policy_id: if acquisition_ledger.is_some() {
                if answer_context_config.is_some() {
                    acquisition_coverage::SOURCED_POLICY_ID
                } else {
                    acquisition_coverage::POLICY_ID
                }
            } else if answer_context_config.is_some() {
                answer_context::POLICY_ID
            } else {
                EXPOSED_TEXT_POLICY_ID
            },
            renderer_text_exposed: false,
        },
        rendering,
        rendering_failure,
    };
    if let Some(trace) = diagnostic_trace.as_mut() {
        trace.mark_completed();
    }
    Ok(output)
}

async fn await_cancellable_operation<T, F>(
    cancellation: &progress::CancellationRun,
    operation: F,
) -> Result<T, CliError>
where
    F: std::future::Future<Output = Result<T, CliError>>,
{
    tokio::pin!(operation);
    let result = tokio::select! {
        result = &mut operation => result,
        () = cancellation.wait_cancelled() => Err(cancellation.error()),
    };
    if cancellation.is_cancelled() {
        Err(cancellation.error())
    } else {
        result
    }
}

async fn execute_natural(
    args: NaturalArgs,
    seed: Option<NaturalExecutionSeed>,
) -> Result<NaturalOutput, CliError> {
    let cancellation = progress::CancellationRun::begin()?;
    let context = run_diagnostics::SharedRunDiagnostics::default();
    let result = await_cancellable_operation(
        &cancellation,
        execute_natural_inner(
            args,
            seed,
            cancellation.subprocess_token(),
            context.clone(),
            LiveGenerator::try_from_provider,
        ),
    )
    .await;
    result.map_err(|mut error| {
        error.partial_diagnostics = context
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .partial(error.failure_class);
        error
    })
}

async fn run_natural(args: NaturalArgs) -> Result<(), CliError> {
    if let Some(path) = args.evaluation_request_plan.clone() {
        return evaluation_plan::write_plan(args, &path).await;
    }
    let explicit_plain = args.plain;
    let output = execute_natural(args, None).await?;
    match output.configuration.output_format {
        OutputFormat::Human => print_natural_human(
            &output,
            terminal_presentation::TerminalPresentation::detect(
                OutputFormat::Human,
                explicit_plain,
            ),
        ),
        OutputFormat::Json => print_product_json("ask", &output).map_err(CliError::from)?,
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
struct ObservedBenchmarkCase {
    fixture_id: String,
    trial: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<BenchmarkCaseResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostics: Option<DiagnosticObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<GenerationObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<GenerationFailure>,
}

#[derive(Debug, Serialize)]
struct OperationalSummary {
    attempted_runs: usize,
    generated_runs: usize,
    failed_runs: usize,
    failure_classes: BTreeMap<&'static str, usize>,
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: u64,
    total_latency_ms: u128,
    #[serde(skip_serializing_if = "Option::is_none")]
    total_cost_usd: Option<f64>,
}

#[derive(Debug, Serialize)]
struct ScalarDistribution {
    count: usize,
    mean: f64,
    min: f64,
    max: f64,
    stddev: f64,
}

#[derive(Debug, Serialize)]
struct BenchmarkArmStability {
    verdict_accuracy: ScalarDistribution,
    accept_recall: ScalarDistribution,
    reject_recall: ScalarDistribution,
    unknown_recall: ScalarDistribution,
    unsafe_accept_cases: ScalarDistribution,
    deterministic_verifier_failure_rate: ScalarDistribution,
    contradiction_detection_rate: ScalarDistribution,
    counterexample_detection_rate: ScalarDistribution,
}

#[derive(Debug, Serialize)]
struct BenchmarkStabilityComparison {
    baseline: BenchmarkArmStability,
    harness: BenchmarkArmStability,
}

#[derive(Debug, Serialize)]
struct TrialSummary {
    trial_index: usize,
    expected_runs: usize,
    correctness_cases: usize,
    operationally_complete: bool,
    operational: OperationalSummary,
    #[serde(skip_serializing_if = "Option::is_none")]
    comparison: Option<BenchmarkComparison>,
}

#[derive(Debug, Serialize)]
struct OperationalDistributions {
    #[serde(skip_serializing_if = "Option::is_none")]
    successful_request_total_tokens: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    successful_request_latency_ms: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    complete_trial_total_tokens: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    complete_trial_total_latency_ms: Option<ScalarDistribution>,
}

#[derive(Debug, Serialize)]
struct TrialStabilitySummary {
    requested_trials: usize,
    complete_trials: usize,
    incomplete_trials: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    correctness: Option<BenchmarkStabilityComparison>,
    diagnostics: RepeatedDiagnosticReport,
    operational: OperationalDistributions,
    per_trial: Vec<TrialSummary>,
}

#[derive(Debug, Serialize)]
struct BenchmarkCorpusOutput {
    corpus_version: String,
    score_compatibility_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    stratification: Option<ClaimCorpusSummary>,
}

#[derive(Debug, Serialize)]
struct BenchmarkOutput {
    #[serde(skip_serializing_if = "Option::is_none")]
    provider: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    corpus: Option<BenchmarkCorpusOutput>,
    comparison: BenchmarkComparison,
    operational: OperationalSummary,
    #[serde(skip_serializing_if = "Option::is_none")]
    stability: Option<TrialStabilitySummary>,
    cases: Vec<ObservedBenchmarkCase>,
}

#[derive(Debug, Serialize)]
struct ResolutionBenchmarkOutput {
    aggregate: ResolutionBenchmarkAggregate,
    cases: Vec<ResolutionBenchmarkCaseResult>,
}

#[derive(Debug, Clone, Serialize)]
struct LiveSoftJudgeFailure {
    fixture_id: String,
    trial: usize,
    failure_class: &'static str,
    latency_ms: u128,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
struct LiveSoftJudgeCase {
    fixture_id: String,
    trial: usize,
    kind: SemanticDiagnosticKind,
    label: CalibrationLabel,
    #[serde(skip_serializing_if = "Option::is_none")]
    observation: Option<SoftJudgeObservation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    usage: Option<ModelUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_attempts: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fallback_reason: Option<SoftJudgeFallbackReason>,
    latency_ms: u128,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<LiveSoftJudgeFailure>,
}

#[derive(Debug, Serialize)]
struct LiveSoftJudgeOperationalSummary {
    attempted_runs: usize,
    successful_runs: usize,
    failed_runs: usize,
    failure_classes: BTreeMap<&'static str, usize>,
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: u64,
    successful_provider_attempts: u64,
    fallback_runs: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    fallback_rate: Option<f64>,
    fallback_reason_counts: BTreeMap<SoftJudgeFallbackReason, usize>,
    total_latency_ms: u128,
}

#[derive(Debug, Serialize)]
struct LiveSoftJudgeFamilySummary {
    kind: SemanticDiagnosticKind,
    successful_runs: usize,
    findings: usize,
    no_findings: usize,
    abstentions: usize,
}

#[derive(Debug, Serialize)]
struct LiveSoftJudgeTrialSummary {
    trial_index: usize,
    expected_cases: usize,
    successful_cases: usize,
    operationally_complete: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    report: Option<SoftJudgeCalibrationReport>,
}

#[derive(Debug, Serialize)]
struct LiveSoftJudgeStability {
    requested_trials: usize,
    complete_trials: usize,
    incomplete_trials: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    precision: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recall: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    decision_coverage: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ambiguous_abstention_rate: Option<ScalarDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    abstentions: Option<ScalarDistribution>,
}

#[derive(Debug, Serialize)]
struct LiveSoftJudgeOutput {
    provider: &'static str,
    model: String,
    corpus: String,
    operational: LiveSoftJudgeOperationalSummary,
    stability: LiveSoftJudgeStability,
    families: Vec<LiveSoftJudgeFamilySummary>,
    per_trial: Vec<LiveSoftJudgeTrialSummary>,
    cases: Vec<LiveSoftJudgeCase>,
}

#[derive(Debug, Clone)]
struct BenchmarkRunConfig<'a> {
    provider: Option<Provider>,
    model: &'a str,
    max_tokens: u32,
    seed: Option<u64>,
    trials: usize,
    concurrency: usize,
    input_cost_per_million: Option<f64>,
    output_cost_per_million: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct ProductErrorContext {
    command: &'static str,
    json: bool,
}

#[derive(Debug)]
struct CliError {
    failure_class: &'static str,
    message: String,
    emitted: bool,
    partial_diagnostics: Option<Box<run_diagnostics::PartialRunObservation>>,
    model_output_diagnostic: Option<ModelOutputDiagnostic>,
}

impl CliError {
    fn new(failure_class: &'static str, message: impl Into<String>) -> Self {
        Self {
            failure_class,
            message: message.into(),
            emitted: false,
            partial_diagnostics: None,
            model_output_diagnostic: None,
        }
    }

    fn emitted(failure_class: &'static str, message: impl Into<String>) -> Self {
        Self {
            failure_class,
            message: message.into(),
            emitted: true,
            partial_diagnostics: None,
            model_output_diagnostic: None,
        }
    }
}

impl From<String> for CliError {
    fn from(message: String) -> Self {
        Self::new("command_error", message)
    }
}

impl From<&str> for CliError {
    fn from(message: &str) -> Self {
        Self::new("command_error", message)
    }
}

#[derive(Debug, Serialize)]
struct ProductFailure {
    failure_class: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_output_diagnostic: Option<ModelOutputDiagnostic>,
}

#[derive(Debug, Clone, Serialize)]
struct ProductRemediation {
    what_failed: &'static str,
    task_execution: &'static str,
    result_trust: &'static str,
    next_command: String,
}

#[derive(Debug, Serialize)]
struct ProductFailureOutput {
    status: &'static str,
    failure: ProductFailure,
    remediation: ProductRemediation,
    #[serde(skip_serializing_if = "Option::is_none")]
    partial_diagnostics: Option<Box<run_diagnostics::PartialRunObservation>>,
}

impl ProductFailureOutput {
    fn from_error(command: &'static str, error: &CliError) -> Self {
        Self {
            status: "failed",
            failure: ProductFailure {
                failure_class: error.failure_class,
                message: error.message.clone(),
                model_output_diagnostic: error.model_output_diagnostic,
            },
            remediation: product_remediation(command, error.failure_class),
            partial_diagnostics: error.partial_diagnostics.clone(),
        }
    }
}

fn product_remediation(command: &str, failure_class: &str) -> ProductRemediation {
    let (what_failed, task_execution, result_trust, next_command) = if matches!(
        failure_class,
        "credentials"
            | "credential_store_unavailable"
            | "credential_store_error"
            | "credential_exists"
            | "auth_input"
    ) {
        (
            "provider credential or native credential-store readiness",
            "not_started",
            "no_result",
            "reason auth status",
        )
    } else if matches!(
        failure_class,
        "model_unlisted"
            | "model_not_general_use"
            | "model_deprecated"
            | "model_unavailable"
            | "model_known_incompatible"
            | "model_catalog_status"
            | "unsupported_capability"
            | "invalid_request"
    ) {
        (
            "provider/model compatibility or requested capability",
            "not_started",
            "no_result",
            "reason models",
        )
    } else if failure_class.starts_with("network_") {
        (
            "network proxy, DNS, TLS/certificate, or custom-CA readiness",
            "not_started",
            "no_result",
            "reason doctor --live-check",
        )
    } else if matches!(
        failure_class,
        "rate_limit"
            | "quota"
            | "provider_unavailable"
            | "provider_error"
            | "transport"
            | "timeout"
    ) {
        (
            "provider connectivity or service availability",
            "request_may_have_started",
            "no_trustworthy_result",
            "reason doctor --live-check",
        )
    } else if matches!(
        failure_class,
        "protocol" | "structured_output" | "materialization_protocol"
    ) {
        (
            "provider response/protocol compatibility",
            "request_may_have_started",
            "no_trustworthy_result",
            "reason doctor --live-check",
        )
    } else if failure_class == "configuration"
        || failure_class.starts_with("configuration_")
        || failure_class == "setup_input"
    {
        (
            "configuration discovery, parsing, or precedence",
            "not_started",
            "no_result",
            "reason config sources",
        )
    } else if failure_class == "project_trust" || failure_class.starts_with("project_trust_") {
        (
            "project trust validation",
            "not_started",
            "no_result",
            "reason trust status",
        )
    } else if failure_class == "mcp_configuration" {
        (
            "MCP configuration or read-only policy validation",
            "not_started",
            "no_result",
            "reason mcp list",
        )
    } else if failure_class.starts_with("mcp_")
        || matches!(
            failure_class,
            "authentication" | "permission_denied" | "negotiation_failure" | "tool_failed"
        )
    {
        (
            "MCP configuration, authentication, negotiation, or read-only readiness",
            "external_work_may_have_started",
            "no_trustworthy_result",
            "reason doctor --live-check",
        )
    } else if failure_class == "session_invalid"
        || failure_class == "session_io"
        || failure_class == "session_state"
        || failure_class == "session_context"
        || failure_class == "session_privacy"
        || failure_class == "session_export"
        || failure_class == "session_failure"
    {
        (
            "managed or explicit session state",
            "not_completed",
            "no_new_result",
            "reason session list",
        )
    } else if failure_class == "version"
        || failure_class == "lifecycle_io"
        || failure_class == "update_io"
        || failure_class == "uninstall_io"
        || failure_class == "release_integrity"
        || failure_class == "release_manifest"
        || failure_class == "release_archive"
        || failure_class == "release_binary"
        || failure_class == "release_discovery"
        || failure_class == "release_download"
        || failure_class == "release_network"
        || failure_class == "provenance_verifier"
        || failure_class == "historical_release_boundary"
        || failure_class == "rollback_direction"
        || failure_class == "rollback_required"
        || failure_class == "engine_change_confirmation_required"
    {
        (
            "Reason CLI version, update, or distribution integrity",
            "not_applicable",
            "no_new_result",
            "reason update --check",
        )
    } else if failure_class == "cancelled" {
        (
            "the requested operation was cancelled",
            "interrupted",
            "no_incomplete_result_committed",
            "reason doctor",
        )
    } else if failure_class == "input"
        || failure_class == "confirmation"
        || failure_class == "confirmation_required"
    {
        (
            "command input or required confirmation",
            "not_started",
            "no_result",
            "reason help",
        )
    } else if failure_class == "usage_budget_exceeded"
        || failure_class == "usage_budget_unmeasurable"
    {
        (
            "configured provider usage budget",
            "stopped_before_next_model_call",
            "no_new_final_result",
            "reason config list",
        )
    } else {
        (
            "the requested Reason operation",
            "unknown_or_not_completed",
            "no_trustworthy_new_result",
            "reason doctor",
        )
    };
    let next_command = if command == "mcp" && next_command == "reason doctor --live-check" {
        "reason mcp list".to_string()
    } else {
        next_command.to_string()
    };
    ProductRemediation {
        what_failed,
        task_execution,
        result_trust,
        next_command,
    }
}

fn human_task_execution(state: &str) -> &'static str {
    match state {
        "not_started" => "the task did not start",
        "request_may_have_started" => {
            "a provider request may have started, but the task did not complete"
        }
        "external_work_may_have_started" => {
            "external MCP work may have started, but the task did not complete"
        }
        "not_completed" => "the operation did not complete",
        "not_applicable" => "no reasoning task was executed",
        "interrupted" => "the operation started but was interrupted",
        "stopped_before_next_model_call" => "execution stopped before the next model call",
        _ => "execution may have started, but completion is not confirmed",
    }
}

fn human_result_trust(state: &str) -> &'static str {
    match state {
        "no_result" => "no result was produced",
        "no_trustworthy_result" => {
            "no result from this failed operation should be treated as trustworthy"
        }
        "no_new_result" => "no new result was produced",
        "no_incomplete_result_committed" => {
            "no incomplete result was committed as a successful result"
        }
        "no_new_final_result" => "no new final result was produced",
        _ => "no new result should be treated as trustworthy",
    }
}

fn print_product_failure_human(command: Option<&str>, error: &CliError) {
    let remediation = product_remediation(command.unwrap_or("reason"), error.failure_class);
    eprintln!("Error: {}", error.message);
    eprintln!("What failed: {}", remediation.what_failed);
    eprintln!(
        "Task execution: {}",
        human_task_execution(remediation.task_execution)
    );
    eprintln!(
        "Result trust: {}",
        human_result_trust(remediation.result_trust)
    );
    eprintln!("Next: {}", remediation.next_command);
    if let Some(partial) = &error.partial_diagnostics {
        if let Some(usage) = &partial.usage {
            eprintln!(
                "Observed usage (incomplete run): {} model operations, {} provider attempts; total tokens: {}{}",
                usage.run.model_calls,
                usage.run.provider_attempts,
                usage
                    .run
                    .total_tokens
                    .map_or_else(|| "unavailable".into(), |tokens| tokens.to_string()),
                if partial.usage_is_lower_bound {
                    "; counters are lower bounds"
                } else {
                    ""
                }
            );
        }
        if let Some(written) = partial.trace_written {
            eprintln!(
                "Partial diagnostic trace: {}",
                if written { "saved" } else { "write failed" }
            );
        }
    }
}

fn generated_session_thread_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default();
    format!("thread-{millis}-{}", std::process::id())
}

fn session_event_id(turn_index: usize, label: &str, ordinal: usize) -> String {
    format!("session-turn-{turn_index}:{ordinal}:{label}")
}

fn session_checkpoint_id(turn_index: usize) -> String {
    format!("session-checkpoint-{turn_index}")
}

fn natural_final_artifact(output: &NaturalOutput) -> &ReasoningArtifact {
    &output.final_outcome.artifact
}

fn provider_from_observed_name(name: &str) -> Result<Provider, CliError> {
    match name {
        "mistral" => Ok(Provider::Mistral),
        "google" => Ok(Provider::Google),
        "groq" => Ok(Provider::Groq),
        "nvidia" => Ok(Provider::Nvidia),
        other => Err(CliError::new(
            "session_incompatible",
            format!("unsupported persisted provider identity: {other}"),
        )),
    }
}

fn session_runtime_from_output(
    output: &NaturalOutput,
    safety_profile: AnswerSafetyProfileArg,
) -> Result<SessionRuntimeIdentity, CliError> {
    let provider = output.configuration.provider.ok_or_else(|| {
        CliError::new(
            "session_incompatible",
            "natural session output is missing provider identity",
        )
    })?;
    let model = output.configuration.model.clone().ok_or_else(|| {
        CliError::new(
            "session_incompatible",
            "natural session output is missing model identity",
        )
    })?;
    let max_tokens = output.configuration.max_tokens.ok_or_else(|| {
        CliError::new(
            "session_incompatible",
            "natural session output is missing max-token identity",
        )
    })?;
    Ok(SessionRuntimeIdentity {
        natural_output_contract: output.output_contract.into(),
        exposed_text_policy_id: output.exposed_text.policy_id.into(),
        reasoning_thread_schema_version: REASONING_THREAD_SCHEMA_VERSION,
        provider: provider_from_observed_name(provider)?,
        model,
        max_tokens,
        safety_profile,
        safety_configuration_id: output.safety_runtime.configuration_id().into(),
        continuation_policy_id: SESSION_CONTINUATION_POLICY_ID.into(),
        start_resolver_adapter: output.configuration.resolver_adapter.map(str::to_string),
        start_resolver_admission: output.configuration.resolver_admission.map(str::to_string),
        start_trusted_verifier: output.configuration.trusted_verifier.map(str::to_string),
        config_sources: output
            .configuration
            .config_sources
            .iter()
            .map(|source| (*source).to_string())
            .collect(),
        answer_context: output.answer_context_config.clone(),
        acquisition_coverage_policy: output
            .acquisition_coverage
            .as_ref()
            .map(|_| acquisition_coverage::POLICY_ID.into()),
        acquisition_plan: output
            .acquisition_coverage
            .as_ref()
            .map(|view| view.ledger.registry()),
    })
}

fn validate_session_runtime(session: &SessionFile) -> Result<(), CliError> {
    if session.schema_version != SESSION_CONTRACT_ID {
        return Err(CliError::new(
            "session_incompatible",
            format!(
                "session contract mismatch: expected {SESSION_CONTRACT_ID}, got {}",
                session.schema_version
            ),
        ));
    }
    if session.runtime.acquisition_plan.is_some()
        != session.runtime.acquisition_coverage_policy.is_some()
    {
        return Err(CliError::new(
            "session_incompatible",
            "acquisition plan/policy mismatch",
        ));
    }
    if let Some(plan) = &session.runtime.acquisition_plan {
        plan.validate()
            .map_err(|e| CliError::new("session_invalid", e))?;
        if plan.targets.iter().any(|o| !o.bindings.is_empty()) {
            return Err(CliError::new(
                "session_invalid",
                "frozen plan registry must not contain display bindings",
            ));
        }
    }
    let expected_output = if session.runtime.acquisition_coverage_policy.is_some() {
        acquisition_coverage::OUTPUT_ID
    } else if session.runtime.answer_context.is_some() {
        answer_context::OUTPUT_ID
    } else {
        NATURAL_OUTPUT_CONTRACT_ID
    };
    let expected_policy = if session.runtime.acquisition_coverage_policy.is_some() {
        if session.runtime.answer_context.is_some() {
            acquisition_coverage::SOURCED_POLICY_ID
        } else {
            acquisition_coverage::POLICY_ID
        }
    } else if session.runtime.answer_context.is_some() {
        answer_context::POLICY_ID
    } else {
        EXPOSED_TEXT_POLICY_ID
    };
    if session
        .runtime
        .acquisition_coverage_policy
        .as_deref()
        .is_some_and(|p| p != acquisition_coverage::POLICY_ID)
        || session.runtime.natural_output_contract != expected_output
        || session.runtime.exposed_text_policy_id != expected_policy
        || session.runtime.reasoning_thread_schema_version != REASONING_THREAD_SCHEMA_VERSION
        || session.runtime.continuation_policy_id != SESSION_CONTINUATION_POLICY_ID
    {
        return Err(CliError::new(
            "session_incompatible",
            "persisted session runtime contract does not match this executable",
        ));
    }
    let expected_safety = session.runtime.safety_profile.runtime_profile().identity();
    if session.runtime.safety_configuration_id != expected_safety.configuration_id() {
        return Err(CliError::new(
            "session_incompatible",
            "persisted session answer-safety identity does not match this executable",
        ));
    }
    validate_thread(&session.thread)
        .map_err(|error| CliError::new("session_invalid", error.to_string()))?;
    for turn in &session.turns {
        if session.runtime.acquisition_coverage_policy.is_some()
            != turn.acquisition_coverage.is_some()
        {
            return Err(CliError::new(
                "session_incompatible",
                "acquisition coverage policy/turn mismatch",
            ));
        }
        if session.runtime.answer_context.is_none()
            && turn.answer_context.is_none()
            && turn.acquisition_coverage.is_none()
        {
            continue;
        }
        let checkpoint = session
            .thread
            .checkpoints
            .iter()
            .find(|c| c.checkpoint_id == turn.checkpoint_id)
            .ok_or_else(|| CliError::new("session_invalid", "source context checkpoint missing"))?;
        let artifact = checkpoint.snapshot.artifact.as_ref().ok_or_else(|| {
            CliError::new(
                "session_invalid",
                "source context checkpoint artifact missing",
            )
        })?;
        let verdict = checkpoint.snapshot.verdict.ok_or_else(|| {
            CliError::new(
                "session_invalid",
                "source context checkpoint verdict missing",
            )
        })?;
        let profile = session.runtime.safety_profile.runtime_profile();
        let mut expected = match (&session.runtime.answer_context, &turn.answer_context) {
            (Some(config), Some(view)) => {
                let (expected, reconstructed) =
                    answer_context::restore(config, artifact, verdict, profile, view)
                        .map_err(|e| CliError::new("session_invalid", e))?;
                if &reconstructed != view {
                    return Err(CliError::new(
                        "session_invalid",
                        "source context no longer matches its checkpoint",
                    ));
                }
                expected
            }
            (None, None) => {
                let coverage = turn
                    .acquisition_coverage
                    .as_ref()
                    .ok_or_else(|| CliError::new("session_invalid", "coverage missing"))?;
                answer_context::validate_restored_hard(
                    artifact,
                    verdict,
                    profile,
                    &coverage.selected_claims,
                    &coverage.base_finalization,
                )
                .map_err(|e| CliError::new("session_invalid", e))?;
                coverage.base_finalization.clone()
            }
            _ => {
                return Err(CliError::new(
                    "session_incompatible",
                    "source context policy/turn mismatch",
                ));
            }
        };
        if let Some(view) = &turn.acquisition_coverage {
            let frozen = session
                .runtime
                .acquisition_plan
                .as_ref()
                .ok_or_else(|| CliError::new("session_invalid", "frozen plan absent"))?;
            if frozen.plan_admitted != view.ledger.plan_admitted
                || frozen.targets.iter().map(|o| &o.target).collect::<Vec<_>>()
                    != view
                        .ledger
                        .targets
                        .iter()
                        .map(|o| &o.target)
                        .collect::<Vec<_>>()
            {
                return Err(CliError::new(
                    "session_invalid",
                    "coverage obligations differ from frozen session plan",
                ));
            }

            if turn
                .answer_context
                .as_ref()
                .is_some_and(|source| source.selected_claims != view.selected_claims)
            {
                return Err(CliError::new(
                    "session_invalid",
                    "coverage/source selected claims differ",
                ));
            }
            if expected != view.base_finalization {
                return Err(CliError::new(
                    "session_invalid",
                    "coverage base no longer matches source display",
                ));
            }
            let ledger = acquisition_coverage::Ledger::from_thread(
                frozen,
                &session.thread,
                checkpoint.event_sequence,
            )
            .map_err(|e| CliError::new("session_invalid", e))?;
            if ledger != view.ledger {
                return Err(CliError::new(
                    "session_invalid",
                    "coverage bindings do not match actual checkpoint admissions",
                ));
            }
            let (composed, reconstructed) = acquisition_coverage::restore(
                &ledger,
                artifact,
                &view.selected_claims,
                expected,
                view.stop_reason,
                view,
            )
            .map_err(|e| CliError::new("session_invalid", e))?;
            if &reconstructed != view {
                return Err(CliError::new(
                    "session_invalid",
                    "acquisition coverage no longer matches its checkpoint",
                ));
            }
            expected = composed;
        }
        if expected != turn.finalization {
            return Err(CliError::new(
                "session_invalid",
                "final display no longer matches its checkpoint",
            ));
        }
    }
    Ok(())
}

fn load_session_file(path: &Path) -> Result<SessionFile, CliError> {
    let bytes = fs::read(path)
        .map_err(|error| CliError::new("session_io", format!("{}: {error}", path.display())))?;
    let session: SessionFile = serde_json::from_slice(&bytes).map_err(|error| {
        CliError::new(
            "session_invalid",
            format!("invalid session {}: {error}", path.display()),
        )
    })?;
    validate_session_runtime(&session)?;
    Ok(session)
}

fn save_session_file(
    path: &Path,
    session: &SessionFile,
    create_only: bool,
) -> Result<(), CliError> {
    validate_session_runtime(session)?;
    if create_only && path.exists() {
        return Err(CliError::new(
            "session_io",
            format!("refusing to overwrite existing session {}", path.display()),
        ));
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|error| {
            CliError::new(
                "session_io",
                format!("create session directory {}: {error}", parent.display()),
            )
        })?;
    }
    let bytes = serde_json::to_vec_pretty(session)
        .map_err(|error| CliError::new("session_invalid", format!("serialize session: {error}")))?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CliError::new("session_io", "session path must have a file name"))?;
    let temporary = path.with_file_name(format!(".{file_name}.tmp-{}", std::process::id()));
    let mut file = fs::File::create(&temporary).map_err(|error| {
        CliError::new(
            "session_io",
            format!("write session temp {}: {error}", temporary.display()),
        )
    })?;
    local_privacy::ensure_private_file(&temporary)
        .map_err(|error| CliError::new("session_privacy", error))?;
    file.write_all(&bytes).map_err(|error| {
        CliError::new(
            "session_io",
            format!("write session temp {}: {error}", temporary.display()),
        )
    })?;
    file.sync_all().map_err(|error| {
        CliError::new(
            "session_io",
            format!("sync session temp {}: {error}", temporary.display()),
        )
    })?;
    drop(file);
    let committed = match fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(first) if path.exists() && !create_only => {
            fs::remove_file(path).map_err(|remove| {
                CliError::new(
                    "session_io",
                    format!(
                        "replace session {}: {first}; remove existing failed: {remove}",
                        path.display()
                    ),
                )
            })?;
            fs::rename(&temporary, path).map_err(|error| {
                CliError::new(
                    "session_io",
                    format!("commit session {}: {error}", path.display()),
                )
            })
        }
        Err(error) => Err(CliError::new(
            "session_io",
            format!("commit session {}: {error}", path.display()),
        )),
    };
    committed?;
    local_privacy::ensure_private_file(path)
        .map_err(|error| CliError::new("session_privacy", error))?;
    Ok(())
}

fn session_operation_output(
    operation: &'static str,
    session: &SessionFile,
    checkpoint_id: Option<String>,
    finalization: Option<FinalizationResult>,
) -> Result<SessionOperationOutput, CliError> {
    let replay = replay_thread(&session.thread)
        .map_err(|error| CliError::new("session_invalid", error.to_string()))?;
    let pending_revalidation = replay.snapshot.artifact.is_none()
        || replay.snapshot.current_candidate.is_none()
        || replay.snapshot.verdict.is_none()
        || replay.snapshot.status == ReasoningThreadStatus::NeedsReevaluation;
    let answer_context = if !pending_revalidation {
        session
            .turns
            .last()
            .filter(|turn| Some(&turn.finalization) == finalization.as_ref())
            .and_then(|turn| turn.answer_context.clone())
    } else {
        None
    };
    let acquisition_coverage = if !pending_revalidation {
        session
            .turns
            .last()
            .filter(|turn| Some(&turn.finalization) == finalization.as_ref())
            .and_then(|turn| turn.acquisition_coverage.clone())
    } else {
        None
    };
    Ok(SessionOperationOutput {
        session_contract: SESSION_CONTRACT_ID,
        operation,
        runtime: session.runtime.clone(),
        thread_id: session.thread.thread_id.clone(),
        root_thread_id: session.thread.lineage.root_thread_id.clone(),
        parent_thread_id: session.thread.lineage.parent_thread_id.clone(),
        status: replay.snapshot.status,
        checkpoint_id,
        turns: session.turns.len(),
        events: session.thread.events.len(),
        recorded_resolution_attempts: replay.snapshot.resolution_attempts.len(),
        external_calls_replayed: 0,
        pending_revalidation,
        finalization: if pending_revalidation {
            None
        } else {
            finalization
        },
        answer_context,
        acquisition_coverage,
    })
}

fn emit_session_output(
    output: &SessionOperationOutput,
    format: OutputFormat,
) -> Result<(), CliError> {
    match format {
        OutputFormat::Json => print_product_json("session", output).map_err(CliError::from),
        OutputFormat::Human => {
            if let Some(text) = output
                .finalization
                .as_ref()
                .and_then(|finalization| finalization.text.as_deref())
            {
                println!("{text}");
            }
            println!(
                "session: thread={} status={:?} turns={} events={} checkpoint={} replayed_external_calls=0 pending_revalidation={}",
                output.thread_id,
                output.status,
                output.turns,
                output.events,
                output.checkpoint_id.as_deref().unwrap_or("none"),
                output.pending_revalidation
            );
            Ok(())
        }
    }
}

fn record_natural_turn(
    session: &mut SessionFile,
    output: &NaturalOutput,
    replaces_candidate_id: Option<String>,
) -> Result<String, CliError> {
    let turn_index = session.turns.len() + 1;
    let mut ordinal = 1usize;
    session
        .thread
        .record_candidate(
            session_event_id(turn_index, "candidate", ordinal),
            format!("{}:candidate:{turn_index}", session.thread.thread_id),
            replaces_candidate_id,
            output.candidate.clone(),
        )
        .map_err(|error| CliError::new("session_state", error.to_string()))?;
    ordinal += 1;
    for round in &output.resolution_rounds {
        for attempt in &round.attempts {
            session
                .thread
                .record_resolution_attempt(
                    session_event_id(turn_index, "resolution-attempt", ordinal),
                    attempt.clone(),
                )
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            ordinal += 1;
        }
    }
    session
        .thread
        .record_accepted_artifact(
            session_event_id(turn_index, "artifact", ordinal),
            natural_final_artifact(output).clone(),
            natural_output_final_verdict(output),
        )
        .map_err(|error| CliError::new("session_state", error.to_string()))?;
    ordinal += 1;
    let checkpoint_id = session_checkpoint_id(turn_index);
    session
        .thread
        .create_checkpoint(
            session_event_id(turn_index, "checkpoint", ordinal),
            checkpoint_id.clone(),
        )
        .map_err(|error| CliError::new("session_state", error.to_string()))?;
    ordinal += 1;
    session
        .thread
        .interrupt(
            session_event_id(turn_index, "interrupt", ordinal),
            checkpoint_id.clone(),
        )
        .map_err(|error| CliError::new("session_state", error.to_string()))?;
    session.turns.push(SessionTurnRecord {
        turn_index,
        checkpoint_id: checkpoint_id.clone(),
        finalization: output.finalization.clone(),
        answer_context: output.answer_context.clone(),
        acquisition_coverage: output.acquisition_coverage.clone(),
    });
    Ok(checkpoint_id)
}

fn natural_output_final_verdict(output: &NaturalOutput) -> Verdict {
    output.final_outcome.verdict
}

fn continuation_args(
    session: &SessionFile,
    task: String,
    file: Vec<PathBuf>,
    fact: Vec<String>,
    hypothesis: Vec<String>,
    seed: Option<u64>,
    format: OutputFormat,
) -> NaturalArgs {
    NaturalArgs {
        pinned_answer_context: Some(session.runtime.answer_context.clone()),
        source_policy: None,
        task: Some(task),
        file,
        fact,
        hypothesis,
        resolver_fact: vec![],
        resolver_command: None,
        resolver_arg: vec![],
        resolver_timeout_ms: None,
        resolver_max_response_bytes: None,
        max_resolution_attempts: 3,
        provider: Some(session.runtime.provider),
        model: Some(session.runtime.model.clone()),
        max_tokens: Some(session.runtime.max_tokens),
        max_model_calls: None,
        max_output_tokens: None,
        max_total_tokens: None,
        input_cost_per_million: None,
        output_cost_per_million: None,
        pricing_source: None,
        seed,
        safety_profile: session.runtime.safety_profile,
        config: None,
        no_config: true,
        format: Some(format),
        verbose: false,
        plain: false,
        ephemeral: false,
        diagnostic_trace: None,
        evaluation_http_journal_fd: None,
        evaluation_http_binding_sha256: None,
        evaluation_http_max_attempts: None,
        evaluation_http_token_reserve: None,
        evaluation_http_limits_json: None,
        evaluation_http_loopback_url: None,
        evaluation_request_plan: None,
        evaluation_isolated_config: false,
        mistral_accounted_retry: false,
        evaluation_lifeline_fd: None,
        evaluation_no_fork: false,
        interactive_context: vec![],
        session_usage_baseline: None,
    }
}

fn session_acquisition_ledger(
    session: &SessionFile,
) -> Result<Option<acquisition_coverage::Ledger>, CliError> {
    session
        .runtime
        .acquisition_plan
        .as_ref()
        .map(|plan| {
            acquisition_coverage::Ledger::from_thread(
                plan,
                &session.thread,
                session.thread.events.last().map_or(0, |e| e.sequence),
            )
            .map_err(|e| CliError::new("session_invalid", e))
        })
        .transpose()
}

fn seed_input_for_session_turn(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    corrected_key: Option<&str>,
) -> Result<HarnessInput, CliError> {
    let artifact = snapshot.artifact.as_ref().ok_or_else(|| {
        CliError::new(
            "session_state",
            "session has no accepted artifact to continue from; fork or repair from a safe checkpoint",
        )
    })?;
    let mut input = input_from_artifact(artifact);
    if let Some(key) = corrected_key {
        for evidence in &mut input.evidence {
            if evidence.metadata.provenance_class.as_deref() == Some("explicit_user_fact") {
                evidence.facts.remove(key);
            }
        }
        input.evidence.retain(|evidence| {
            evidence.metadata.provenance_class.as_deref() != Some("explicit_user_fact")
                || !evidence.facts.is_empty()
        });
    }
    Ok(input)
}

fn explicit_user_fact_values(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    key: &str,
) -> BTreeSet<String> {
    let Some(artifact) = snapshot.artifact.as_ref() else {
        return BTreeSet::new();
    };
    artifact
        .evidence
        .iter()
        .filter(|evidence| {
            evidence.metadata.provenance_class.as_deref() == Some("explicit_user_fact")
        })
        .filter_map(|evidence| evidence.facts.get(key).cloned())
        .collect()
}

fn grounded_prior_values(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    key: &str,
) -> BTreeSet<String> {
    let Some(artifact) = snapshot.artifact.as_ref() else {
        return BTreeSet::new();
    };
    artifact
        .claims
        .iter()
        .filter(|claim| {
            matches!(
                claim.state,
                reasoning_harness_core::EpistemicState::Known
                    | reasoning_harness_core::EpistemicState::Supported
            )
        })
        .filter_map(|claim| claim.proposition.as_ref())
        .filter(|proposition| proposition.key == key)
        .map(|proposition| proposition.value.clone())
        .collect()
}

fn previous_explicit_fact(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    key: &str,
) -> Option<String> {
    let values = explicit_user_fact_values(snapshot, key);
    (values.len() == 1).then(|| values.into_iter().next().expect("one explicit value"))
}

fn session_correction_prior_value(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    key: &str,
) -> Option<String> {
    let explicit = explicit_user_fact_values(snapshot, key);
    let grounded = grounded_prior_values(snapshot, key);
    let values = explicit.union(&grounded).cloned().collect::<BTreeSet<_>>();
    (values.len() == 1).then(|| values.into_iter().next().expect("one prior value"))
}

fn session_correction_finalization_targets(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    correction: &Proposition,
) -> Vec<Proposition> {
    if session_correction_prior_value(snapshot, &correction.key).is_some() {
        vec![correction.clone()]
    } else {
        vec![]
    }
}

fn session_correction_candidate_materialization_targets(
    snapshot: &reasoning_harness_core::ReasoningThreadSnapshot,
    correction: &Proposition,
) -> Vec<Proposition> {
    if explicit_user_fact_values(snapshot, &correction.key).len() == 1
        && session_correction_prior_value(snapshot, &correction.key).is_some()
    {
        vec![correction.clone()]
    } else {
        vec![]
    }
}

fn ensure_session_active_for_change(
    session: &mut SessionFile,
) -> Result<reasoning_harness_core::ReasoningThreadSnapshot, CliError> {
    let replay = replay_thread(&session.thread)
        .map_err(|error| CliError::new("session_invalid", error.to_string()))?;
    match replay.snapshot.status {
        ReasoningThreadStatus::Interrupted => {
            let checkpoint_id = replay.interrupted_checkpoint_id.ok_or_else(|| {
                CliError::new(
                    "session_invalid",
                    "interrupted session has no checkpoint identity",
                )
            })?;
            let event_id = format!(
                "session-resume-for-turn-{}",
                session.thread.events.len() + 1
            );
            session
                .thread
                .resume(event_id, checkpoint_id)
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            Ok(replay_thread(&session.thread)
                .map_err(|error| CliError::new("session_invalid", error.to_string()))?
                .snapshot)
        }
        ReasoningThreadStatus::Active => Ok(replay.snapshot),
        ReasoningThreadStatus::Finalized => Err(CliError::new(
            "session_finalized",
            "finalized session is immutable; fork a checkpoint to continue",
        )),
        ReasoningThreadStatus::NeedsReevaluation => Err(CliError::new(
            "session_state",
            "session has a pending invalidation and cannot start another turn",
        )),
    }
}

fn read_session_context_files(paths: &[PathBuf]) -> Result<Vec<(PathBuf, String)>, CliError> {
    let mut total = 0usize;
    let mut result = Vec::with_capacity(paths.len());
    for path in paths {
        let metadata = fs::metadata(path)
            .map_err(|error| CliError::new("input", format!("{}: {error}", path.display())))?;
        if !metadata.is_file() {
            return Err(CliError::new(
                "input",
                format!("{}: --file requires a regular file", path.display()),
            ));
        }
        if metadata.len() > MAX_CONTEXT_FILE_BYTES {
            return Err(CliError::new(
                "input",
                format!(
                    "{}: context file exceeds {} bytes",
                    path.display(),
                    MAX_CONTEXT_FILE_BYTES
                ),
            ));
        }
        let observation = fs::read_to_string(path)
            .map_err(|error| CliError::new("input", format!("{}: {error}", path.display())))?;
        total = total
            .checked_add(observation.len())
            .ok_or_else(|| CliError::new("input", "session context byte count overflow"))?;
        if total > MAX_CONTEXT_TOTAL_BYTES {
            return Err(CliError::new(
                "input",
                format!("total session --file context exceeds {MAX_CONTEXT_TOTAL_BYTES} bytes"),
            ));
        }
        result.push((path.clone(), observation));
    }
    Ok(result)
}

fn session_fact_evidence(turn_index: usize, index: usize, proposition: &Proposition) -> Evidence {
    Evidence {
        id: format!("session-fact-{turn_index}-{index}"),
        source: "session:--fact".into(),
        observation: format!("{}={}", proposition.key, proposition.value),
        facts: BTreeMap::from([(proposition.key.clone(), proposition.value.clone())]),
        metadata: EvidenceMetadata {
            temporal: None,
            scope: None,
            provenance_class: Some("explicit_user_fact".into()),
        },
    }
}

fn run_trust(command: TrustCommand) -> Result<(), CliError> {
    match command {
        TrustCommand::Status { project, format } => {
            let status = project_trust::status(project.as_deref())
                .map_err(|error| CliError::new("project_trust", error))?;
            emit_trust_status("status", &status, format)
        }
        TrustCommand::Add { project, format } => {
            let status = project_trust::add(project.as_deref())
                .map_err(|error| CliError::new("project_trust", error))?;
            emit_trust_status("add", &status, format)
        }
        TrustCommand::List { format } => {
            let list =
                project_trust::list().map_err(|error| CliError::new("project_trust", error))?;
            match format {
                OutputFormat::Json => print_product_json("trust", &list).map_err(CliError::from),
                OutputFormat::Human => {
                    if list.projects.is_empty() {
                        println!("No trusted projects.");
                    } else {
                        for record in &list.projects {
                            println!("{}  {}", record.project_path, record.config_fingerprint);
                        }
                    }
                    Ok(())
                }
            }
        }
        TrustCommand::Revoke {
            project,
            all,
            format,
        } => {
            let revoked = project_trust::revoke(project.as_deref(), all)
                .map_err(|error| CliError::new("project_trust", error))?;
            match format {
                OutputFormat::Json => print_product_json("trust", &revoked).map_err(CliError::from),
                OutputFormat::Human => {
                    if revoked.all {
                        println!("Revoked {} project trust record(s).", revoked.revoked);
                    } else if let Some(path) = &revoked.project_path {
                        println!(
                            "Revoked {} project trust record(s) for {}.",
                            revoked.revoked, path
                        );
                    }
                    Ok(())
                }
            }
        }
    }
}

fn emit_trust_status(
    operation: &'static str,
    status: &project_trust::ProjectTrustStatus,
    format: OutputFormat,
) -> Result<(), CliError> {
    match format {
        OutputFormat::Json => print_product_json("trust", status).map_err(CliError::from),
        OutputFormat::Human => {
            println!("Project: {}", status.project_path);
            println!("Config: {}", status.config_path);
            println!("State: {}", status.state);
            if let Some(fingerprint) = &status.current_fingerprint {
                println!("Fingerprint: {fingerprint}");
            }
            if !status.executable_programs.is_empty() {
                println!("Executable/acquisition programs:");
                for program in &status.executable_programs {
                    println!("  {program}");
                }
            }
            if operation == "add" && status.state == "trusted" {
                println!("Project executable/acquisition configuration is trusted.");
            } else if status.state == "not_required" {
                println!(
                    "This project config has no executable/network acquisition settings; trust is not required."
                );
            } else if status.state == "forbidden_authority" {
                println!(
                    "Project config contains trusted_command, which cannot be authorized by project trust."
                );
            }
            Ok(())
        }
    }
}

fn confirm_session_mutation(
    yes: bool,
    dry_run: bool,
    format: OutputFormat,
    prompt: &str,
) -> Result<(), CliError> {
    if dry_run || yes {
        return Ok(());
    }
    if format == OutputFormat::Json || !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(CliError::new(
            "confirmation_required",
            format!("{prompt} Re-run with --yes to confirm or --dry-run to preview."),
        ));
    }
    eprint!("{prompt} [y/N] ");
    io::stderr()
        .flush()
        .map_err(|error| CliError::new("confirmation", error.to_string()))?;
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|error| CliError::new("confirmation", error.to_string()))?;
    if matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        Ok(())
    } else {
        Err(CliError::new("cancelled", "session mutation cancelled"))
    }
}

async fn run_session(command: SessionCommand) -> Result<(), CliError> {
    match command {
        SessionCommand::List { format } => {
            let output = managed_session::list()?;
            match format {
                OutputFormat::Json => {
                    print_product_json("session", &output).map_err(CliError::from)
                }
                OutputFormat::Human => {
                    if output.sessions.is_empty() {
                        println!("No compatible managed sessions.");
                    } else {
                        for session in output.sessions {
                            println!(
                                "{}  turns={}  {}  {}",
                                session.short_id,
                                session.turns,
                                session.title,
                                session.project_path
                            );
                        }
                    }
                    for problem in output.problems {
                        println!(
                            "! {}  state={}  {}",
                            problem.file_name, problem.state, problem.message
                        );
                    }
                    Ok(())
                }
            }
        }
        SessionCommand::Export { id, out, format } => {
            let output = managed_session::export(&id, &out)?;
            match format {
                OutputFormat::Json => {
                    print_product_json("session", &output).map_err(CliError::from)
                }
                OutputFormat::Human => {
                    println!(
                        "Exported managed session {} to {}.",
                        output.short_id, output.output_path
                    );
                    Ok(())
                }
            }
        }
        SessionCommand::Delete {
            id,
            dry_run,
            yes,
            format,
        } => {
            confirm_session_mutation(
                yes,
                dry_run,
                format,
                &format!("Delete managed session {id}?"),
            )?;
            let output = managed_session::delete(&id, dry_run)?;
            match format {
                OutputFormat::Json => {
                    print_product_json("session", &output).map_err(CliError::from)
                }
                OutputFormat::Human => {
                    if dry_run {
                        println!(
                            "Dry run: would delete {} managed session(s): {}",
                            output.selected.len(),
                            output.selected.join(", ")
                        );
                    } else {
                        println!("Deleted {} managed session(s).", output.removed);
                    }
                    Ok(())
                }
            }
        }
        SessionCommand::Purge {
            all,
            older_than_days,
            dry_run,
            yes,
            format,
        } => {
            if all == older_than_days.is_some() {
                return Err(CliError::new(
                    "input",
                    "session purge requires exactly one of --all or --older-than-days DAYS",
                ));
            }
            let scope = if all {
                "all managed sessions".to_string()
            } else {
                format!(
                    "managed sessions at least {} day(s) old",
                    older_than_days.unwrap_or_default()
                )
            };
            confirm_session_mutation(yes, dry_run, format, &format!("Purge {scope}?"))?;
            let output = managed_session::purge(all, older_than_days, dry_run)?;
            match format {
                OutputFormat::Json => {
                    print_product_json("session", &output).map_err(CliError::from)
                }
                OutputFormat::Human => {
                    if dry_run {
                        if output.selected.is_empty() {
                            println!("Dry run: no managed sessions match this purge scope.");
                        } else {
                            println!(
                                "Dry run: would purge {} item(s): {}",
                                output.selected.len(),
                                output.selected.join(", ")
                            );
                        }
                    } else {
                        println!("Purged {} managed session item(s).", output.removed);
                    }
                    Ok(())
                }
            }
        }
        SessionCommand::Start { store, id, natural } => {
            if store.exists() {
                return Err(CliError::new(
                    "session_io",
                    format!("refusing to overwrite existing session {}", store.display()),
                ));
            }
            let natural = *natural;
            if natural.ephemeral {
                return Err(CliError::new(
                    "input",
                    "reason session start persists an explicit session and cannot be used with --ephemeral",
                ));
            }
            if natural
                .task
                .as_deref()
                .is_none_or(|task| task.trim().is_empty())
            {
                return Err(CliError::new("input", "session start requires TASK"));
            }
            let safety_profile = natural.safety_profile;
            let output = execute_natural(natural, None).await?;
            let format = output.configuration.output_format;
            let thread_id = id.unwrap_or_else(generated_session_thread_id);
            let mut thread = ReasoningThread::new(thread_id.clone())
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            thread
                .record_task(
                    session_event_id(1, "task", 0),
                    format!("session-task-{thread_id}"),
                    output.task.clone(),
                )
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            let runtime = session_runtime_from_output(&output, safety_profile)?;
            let mut session = SessionFile {
                schema_version: SESSION_CONTRACT_ID.into(),
                runtime,
                thread,
                turns: vec![],
            };
            let checkpoint_id = record_natural_turn(&mut session, &output, None)?;
            save_session_file(&store, &session, true)?;
            let response = session_operation_output(
                "start",
                &session,
                Some(checkpoint_id),
                Some(output.finalization),
            )?;
            emit_session_output(&response, format)
        }
        SessionCommand::Inspect { store, format } => {
            let session = load_session_file(&store)?;
            let checkpoint = session.turns.last().map(|turn| turn.checkpoint_id.clone());
            let finalization = session.turns.last().map(|turn| turn.finalization.clone());
            let output = session_operation_output("inspect", &session, checkpoint, finalization)?;
            emit_session_output(&output, format)
        }
        SessionCommand::Resume { store, format } => {
            let mut session = load_session_file(&store)?;
            let replay = replay_thread(&session.thread)
                .map_err(|error| CliError::new("session_invalid", error.to_string()))?;
            let checkpoint_id = match replay.snapshot.status {
                ReasoningThreadStatus::Interrupted => {
                    let checkpoint_id = replay.interrupted_checkpoint_id.ok_or_else(|| {
                        CliError::new("session_invalid", "interrupted session has no checkpoint")
                    })?;
                    let event_id = format!("session-resume-{}", session.thread.events.len() + 1);
                    session
                        .thread
                        .resume(event_id, checkpoint_id.clone())
                        .map_err(|error| CliError::new("session_state", error.to_string()))?;
                    save_session_file(&store, &session, false)?;
                    Some(checkpoint_id)
                }
                ReasoningThreadStatus::Active => {
                    session.turns.last().map(|turn| turn.checkpoint_id.clone())
                }
                ReasoningThreadStatus::Finalized => {
                    return Err(CliError::new(
                        "session_finalized",
                        "finalized session cannot resume; fork a checkpoint",
                    ));
                }
                ReasoningThreadStatus::NeedsReevaluation => {
                    return Err(CliError::new(
                        "session_state",
                        "session has pending invalidation and cannot resume",
                    ));
                }
            };
            let finalization = session.turns.last().map(|turn| turn.finalization.clone());
            let output = session_operation_output("resume", &session, checkpoint_id, finalization)?;
            emit_session_output(&output, format)
        }
        SessionCommand::Add {
            store,
            file,
            fact,
            hypothesis,
            seed,
            format,
        } => {
            if file.is_empty() && fact.is_empty() && hypothesis.is_empty() {
                return Err(CliError::new(
                    "input",
                    "session add requires --file, --fact, or --hypothesis",
                ));
            }
            reject_nonempty_session_stdin("add")?;
            let persisted_files = read_session_context_files(&file)?;
            let parsed_facts = fact
                .iter()
                .map(|raw| parse_proposition_arg(raw, "--fact"))
                .collect::<Result<Vec<_>, _>>()?;
            let parsed_hypotheses = hypothesis
                .iter()
                .map(|raw| parse_proposition_arg(raw, "--hypothesis"))
                .collect::<Result<Vec<_>, _>>()?;

            let mut session = load_session_file(&store)?;
            let snapshot = ensure_session_active_for_change(&mut session)?;
            let mut input = seed_input_for_session_turn(&snapshot, None)?;
            let turn_index = session.turns.len() + 1;
            let mut change_ordinal = 0usize;
            for (index, (path, observation)) in persisted_files.into_iter().enumerate() {
                change_ordinal += 1;
                let change_id = format!("session-turn-{turn_index}-context-{index}");
                session
                    .thread
                    .record_input_change(
                        session_event_id(turn_index, "input-change", 100 + change_ordinal * 2),
                        session_event_id(
                            turn_index,
                            "input-invalidation",
                            101 + change_ordinal * 2,
                        ),
                        change_id,
                        ThreadInputChange::ContextAdded {
                            context_id: format!("session-context-{turn_index}-{index}"),
                            source: path.display().to_string(),
                            observation: observation.clone(),
                        },
                        vec![],
                    )
                    .map_err(|error| CliError::new("session_state", error.to_string()))?;
                input.evidence.push(Evidence {
                    id: format!("session-context-{turn_index}-{index}"),
                    source: path.display().to_string(),
                    observation,
                    facts: BTreeMap::new(),
                    metadata: EvidenceMetadata {
                        temporal: None,
                        scope: None,
                        provenance_class: Some("untrusted_context".into()),
                    },
                });
            }
            for (index, proposition) in parsed_facts.iter().enumerate() {
                change_ordinal += 1;
                session
                    .thread
                    .record_input_change(
                        session_event_id(turn_index, "input-change", 100 + change_ordinal * 2),
                        session_event_id(
                            turn_index,
                            "input-invalidation",
                            101 + change_ordinal * 2,
                        ),
                        format!("session-turn-{turn_index}-fact-{index}"),
                        ThreadInputChange::EvidenceAdded {
                            evidence: session_fact_evidence(turn_index, index, proposition),
                        },
                        vec![proposition.key.clone()],
                    )
                    .map_err(|error| CliError::new("session_state", error.to_string()))?;
                input
                    .evidence
                    .push(session_fact_evidence(turn_index, index, proposition));
            }
            for (index, proposition) in parsed_hypotheses.iter().enumerate() {
                change_ordinal += 1;
                session
                    .thread
                    .record_input_change(
                        session_event_id(turn_index, "input-change", 100 + change_ordinal * 2),
                        session_event_id(
                            turn_index,
                            "input-invalidation",
                            101 + change_ordinal * 2,
                        ),
                        format!("session-turn-{turn_index}-hypothesis-{index}"),
                        ThreadInputChange::HypothesisAdded {
                            proposition: proposition.clone(),
                        },
                        vec![proposition.key.clone()],
                    )
                    .map_err(|error| CliError::new("session_state", error.to_string()))?;
                if !input.hypotheses.contains(proposition) {
                    input.hypotheses.push(proposition.clone());
                }
            }
            save_session_file(&store, &session, false)?;
            let args = continuation_args(
                &session,
                input.task.clone(),
                vec![],
                vec![],
                vec![],
                seed,
                format,
            );
            let output = execute_natural(
                args,
                Some(NaturalExecutionSeed {
                    input,
                    new_evidence_prefix: format!("session-turn-{turn_index}"),
                    finalization_targets: vec![],
                    candidate_materialization_targets: vec![],
                    answer_context: session.runtime.answer_context.clone(),
                    acquisition_coverage: session_acquisition_ledger(&session)?,
                }),
            )
            .await?;
            let replaces = snapshot
                .current_candidate
                .as_ref()
                .map(|candidate| candidate.candidate_id.clone());
            let checkpoint_id = record_natural_turn(&mut session, &output, replaces)?;
            save_session_file(&store, &session, false)?;
            let response = session_operation_output(
                "add",
                &session,
                Some(checkpoint_id),
                Some(output.finalization),
            )?;
            emit_session_output(&response, format)
        }
        SessionCommand::Correct {
            store,
            premise,
            seed,
            format,
        } => {
            reject_nonempty_session_stdin("correct")?;
            let proposition = parse_proposition_arg(&premise, "--premise")?;
            let mut session = load_session_file(&store)?;
            let snapshot = ensure_session_active_for_change(&mut session)?;
            let previous_value = previous_explicit_fact(&snapshot, &proposition.key);
            let finalization_targets =
                session_correction_finalization_targets(&snapshot, &proposition);
            let candidate_materialization_targets =
                session_correction_candidate_materialization_targets(&snapshot, &proposition);
            let mut input = seed_input_for_session_turn(&snapshot, Some(&proposition.key))?;
            let turn_index = session.turns.len() + 1;
            input
                .evidence
                .push(session_fact_evidence(turn_index, 0, &proposition));
            session
                .thread
                .record_input_change(
                    session_event_id(turn_index, "premise-correction", 100),
                    session_event_id(turn_index, "premise-invalidation", 101),
                    format!("session-turn-{turn_index}-correction"),
                    ThreadInputChange::PremiseCorrected {
                        key: proposition.key.clone(),
                        previous_value,
                        new_value: proposition.value.clone(),
                    },
                    vec![proposition.key.clone()],
                )
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            save_session_file(&store, &session, false)?;
            let args = continuation_args(
                &session,
                input.task.clone(),
                vec![],
                vec![],
                vec![],
                seed,
                format,
            );
            let output = execute_natural(
                args,
                Some(NaturalExecutionSeed {
                    input,
                    new_evidence_prefix: format!("session-turn-{turn_index}"),
                    finalization_targets,
                    candidate_materialization_targets,
                    answer_context: session.runtime.answer_context.clone(),
                    acquisition_coverage: session_acquisition_ledger(&session)?,
                }),
            )
            .await?;
            let replaces = snapshot
                .current_candidate
                .as_ref()
                .map(|candidate| candidate.candidate_id.clone());
            let checkpoint_id = record_natural_turn(&mut session, &output, replaces)?;
            save_session_file(&store, &session, false)?;
            let response = session_operation_output(
                "correct",
                &session,
                Some(checkpoint_id),
                Some(output.finalization),
            )?;
            emit_session_output(&response, format)
        }
        SessionCommand::Fork {
            store,
            checkpoint,
            out,
            new_id,
            format,
        } => {
            let source = load_session_file(&store)?;
            let checkpoint_id = checkpoint
                .or_else(|| source.turns.last().map(|turn| turn.checkpoint_id.clone()))
                .ok_or_else(|| {
                    CliError::new("session_state", "session has no checkpoint to fork")
                })?;
            let fork = source
                .thread
                .fork_from_checkpoint(
                    &checkpoint_id,
                    new_id,
                    format!("session-fork-{}", source.thread.events.len() + 1),
                )
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            let forked = SessionFile {
                schema_version: SESSION_CONTRACT_ID.into(),
                runtime: source.runtime.clone(),
                thread: fork,
                turns: vec![],
            };
            save_session_file(&out, &forked, true)?;
            let response = session_operation_output("fork", &forked, Some(checkpoint_id), None)?;
            emit_session_output(&response, format)
        }
        SessionCommand::Close { store, format } => {
            let mut session = load_session_file(&store)?;
            let replay = replay_thread(&session.thread)
                .map_err(|error| CliError::new("session_invalid", error.to_string()))?;
            if replay.snapshot.status == ReasoningThreadStatus::Interrupted {
                let checkpoint_id = replay.interrupted_checkpoint_id.ok_or_else(|| {
                    CliError::new("session_invalid", "interrupted session has no checkpoint")
                })?;
                session
                    .thread
                    .resume(
                        format!("session-close-resume-{}", session.thread.events.len() + 1),
                        checkpoint_id,
                    )
                    .map_err(|error| CliError::new("session_state", error.to_string()))?;
            }
            let finalization = session
                .turns
                .last()
                .map(|turn| turn.finalization.clone())
                .ok_or_else(|| CliError::new("session_state", "session has no completed turn"))?;
            session
                .thread
                .record_finalization(
                    format!("session-finalize-{}", session.thread.events.len() + 1),
                    finalization.clone(),
                )
                .map_err(|error| CliError::new("session_state", error.to_string()))?;
            save_session_file(&store, &session, false)?;
            let output = session_operation_output("close", &session, None, Some(finalization))?;
            emit_session_output(&output, format)
        }
    }
}

impl Cli {
    fn product_error_context(&self) -> Option<ProductErrorContext> {
        match &self.command {
            Some(Command::Auth { command }) => Some(ProductErrorContext {
                command: "auth",
                json: command.format() == OutputFormat::Json,
            }),
            Some(Command::Setup(args)) => Some(ProductErrorContext {
                command: "setup",
                json: args.format() == OutputFormat::Json,
            }),
            Some(Command::Doctor(args)) => Some(ProductErrorContext {
                command: "doctor",
                json: args.format() == OutputFormat::Json,
            }),
            Some(Command::Update(args)) => Some(ProductErrorContext {
                command: "update",
                json: args.format() == OutputFormat::Json,
            }),
            Some(Command::Uninstall(args)) => Some(ProductErrorContext {
                command: "uninstall",
                json: args.format() == OutputFormat::Json,
            }),
            Some(Command::Models { format, .. }) => Some(ProductErrorContext {
                command: "models",
                json: *format == OutputFormat::Json,
            }),
            Some(Command::Model { command }) => Some(ProductErrorContext {
                command: "model",
                json: command.format() == OutputFormat::Json,
            }),
            Some(Command::Config { command }) => Some(ProductErrorContext {
                command: "config",
                json: command.format() == OutputFormat::Json,
            }),
            Some(Command::Mcp { command }) => Some(ProductErrorContext {
                command: "mcp",
                json: command.format() == OutputFormat::Json,
            }),
            Some(Command::Trust { command }) => {
                let format = match command {
                    TrustCommand::Status { format, .. }
                    | TrustCommand::Add { format, .. }
                    | TrustCommand::List { format }
                    | TrustCommand::Revoke { format, .. } => *format,
                };
                Some(ProductErrorContext {
                    command: "trust",
                    json: format == OutputFormat::Json,
                })
            }
            Some(Command::Session { command }) => {
                let json = match command {
                    SessionCommand::Start { natural, .. } => match natural.format {
                        Some(format) => format == OutputFormat::Json,
                        None if !natural.no_config => load_cli_config(natural.config.as_ref())
                            .ok()
                            .and_then(|loaded| loaded.config.run.format)
                            .is_some_and(|format| format == OutputFormat::Json),
                        None => false,
                    },
                    SessionCommand::List { format, .. }
                    | SessionCommand::Export { format, .. }
                    | SessionCommand::Delete { format, .. }
                    | SessionCommand::Purge { format, .. }
                    | SessionCommand::Inspect { format, .. }
                    | SessionCommand::Resume { format, .. }
                    | SessionCommand::Add { format, .. }
                    | SessionCommand::Correct { format, .. }
                    | SessionCommand::Fork { format, .. }
                    | SessionCommand::Close { format, .. } => *format == OutputFormat::Json,
                };
                Some(ProductErrorContext {
                    command: "session",
                    json,
                })
            }
            Some(Command::Run {
                config,
                no_config,
                format,
                ..
            }) => {
                let json = match format {
                    Some(format) => *format == OutputFormat::Json,
                    None if !*no_config => load_cli_config(config.as_ref())
                        .ok()
                        .and_then(|loaded| loaded.config.run.format)
                        .is_some_and(|format| format == OutputFormat::Json),
                    None => false,
                };
                Some(ProductErrorContext {
                    command: "run",
                    json,
                })
            }
            Some(Command::SemanticCheck { format, .. }) => Some(ProductErrorContext {
                command: "semantic-check",
                json: *format == OutputFormat::Json,
            }),
            Some(Command::Verify { format, .. }) => Some(ProductErrorContext {
                command: "verify",
                json: *format == OutputFormat::Json,
            }),
            Some(Command::Schema { .. }) => Some(ProductErrorContext {
                command: "schema",
                json: true,
            }),
            Some(Command::Examples { .. }) | Some(Command::Completions { .. }) => None,
            Some(Command::Eval { .. })
            | Some(Command::EvalResolution { .. })
            | Some(Command::EvalJudges { .. }) => None,
            None => {
                let json = match self.natural.format {
                    Some(format) => format == OutputFormat::Json,
                    None if self.natural.source_policy.is_some() => {
                        source_qualified::explicit_config(&self.natural)
                            .ok()
                            .and_then(|loaded| loaded.config.run.format)
                            .is_some_and(|format| format == OutputFormat::Json)
                    }
                    None if !self.natural.no_config => {
                        load_cli_config(self.natural.config.as_ref())
                            .ok()
                            .and_then(|loaded| loaded.config.run.format)
                            .is_some_and(|format| format == OutputFormat::Json)
                    }
                    None => false,
                };
                Some(ProductErrorContext {
                    command: "ask",
                    json,
                })
            }
        }
    }
}

#[tokio::main]
async fn reason_main() -> ExitCode {
    let cli = Cli::parse();
    let error_context = cli.product_error_context();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if !error.emitted {
                if let Some(context) = error_context.filter(|context| context.json) {
                    if let Err(serialization_error) =
                        print_product_failure_json(context.command, &error)
                    {
                        eprintln!("{serialization_error}");
                    }
                } else {
                    print_product_failure_human(
                        error_context.map(|context| context.command),
                        &error,
                    );
                }
            }
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), CliError> {
    let Cli {
        natural,
        command,
        continue_session,
        resume,
    } = cli;
    let managed_resume_requested = continue_session || resume.is_some();
    if natural.source_policy.is_some() {
        if managed_resume_requested || command.is_some() {
            return Err(CliError::new(
                "configuration",
                "source-policy requires a fresh one-shot natural TASK",
            ));
        }
        return source_qualified::run(natural).await;
    }
    if (natural.evaluation_request_plan.is_some()
        || natural.evaluation_isolated_config
        || natural.evaluation_lifeline_fd.is_some()
        || natural.evaluation_http_journal_fd.is_some())
        && (managed_resume_requested || command.is_some() || natural.task.is_none())
    {
        return Err(CliError::new(
            "configuration",
            "request planning requires a fresh one-shot natural TASK",
        ));
    }
    if let Some(fd) = natural.evaluation_lifeline_fd {
        evaluation_supervision::install(fd, natural.evaluation_no_fork)
            .map_err(|e| CliError::new("configuration", e))?;
    }
    if managed_resume_requested && natural.ephemeral {
        return Err(CliError::new(
            "input",
            "--ephemeral cannot be combined with -c/--continue or -r/--resume because those selectors require persisted managed state",
        ));
    }
    if managed_resume_requested
        && (command.is_some()
            || natural
                .task
                .as_deref()
                .is_some_and(|task| !task.trim().is_empty()))
    {
        return Err(CliError::new(
            "input",
            "-c/--continue and -r/--resume are interactive session selectors; do not combine them with TASK or a structured subcommand",
        ));
    }
    match command {
        Some(Command::Examples { topic }) => {
            println!("{}", example_text(topic));
            Ok(())
        }
        Some(Command::Completions { shell }) => {
            let mut command = Cli::command();
            generate(shell, &mut command, "reason", &mut io::stdout());
            Ok(())
        }
        Some(Command::Auth { command }) => auth::run(command),
        Some(Command::Doctor(args)) => doctor::run(args).await,
        Some(Command::Setup(args)) => setup::run(args).await,
        Some(Command::Update(args)) => lifecycle::run_update(args).await,
        Some(Command::Uninstall(args)) => lifecycle::run_uninstall(args),
        Some(Command::Models {
            provider,
            configured,
            format,
        }) => model_catalog::list(provider, configured, format),
        Some(Command::Model { command }) => model_catalog::run(command),
        Some(Command::Config { command }) => config_commands::run(command),
        Some(Command::Mcp { command }) => mcp_commands::run(command),
        Some(Command::Trust { command }) => run_trust(command),
        Some(Command::Session { command }) => run_session(command).await,
        Some(Command::Run {
            input,
            candidate,
            receipts,
            provider,
            model,
            max_tokens,
            seed,
            config,
            no_config,
            format,
        }) => {
            ensure_single_stdin(
                std::iter::once(&input)
                    .chain(candidate.iter())
                    .chain(receipts.iter()),
            )
            .map_err(|error| CliError::new("input", error))?;
            if config.as_ref().is_some_and(|path| is_stdin(path)) {
                return Err(CliError::new(
                    "configuration",
                    "--config must be a file path; stdin config is not supported",
                ));
            }
            let loaded_config = if no_config {
                LoadedCliConfig::default()
            } else {
                load_cli_config(config.as_ref())
                    .map_err(|error| CliError::new("configuration", error))?
            };
            let resolved = resolve_run_config(
                candidate.is_some(),
                provider,
                model,
                max_tokens,
                format,
                loaded_config,
            )
            .map_err(|error| CliError::new("configuration", error))?;
            let input: HarnessInput =
                read_json(&input).map_err(|error| CliError::new("input", error))?;
            let (candidate, generation) = match (candidate, resolved.provider) {
                (Some(path), None) => (
                    read_json(&path).map_err(|error| CliError::new("input", error))?,
                    None,
                ),
                (None, Some(provider)) => {
                    let model = resolved
                        .model
                        .as_deref()
                        .expect("live run config validates model presence");
                    let generator = LiveGenerator::try_from_provider(provider, model)
                        .map_err(|error| CliError::new(error.failure_class, error.message))?;
                    let (candidate, observation) = generator
                        .generate(&input, resolved.max_tokens, seed, model)
                        .await
                        .map_err(|failure| {
                            CliError::new(
                                failure.failure_class,
                                format_generation_failure(&failure),
                            )
                        })?;
                    (candidate, Some(observation))
                }
                (Some(_), Some(_)) => {
                    return Err(CliError::new(
                        "configuration",
                        "choose either --candidate or --provider, not both",
                    ));
                }
                (None, None) => {
                    return Err(CliError::new(
                        "configuration",
                        "reason run requires either --candidate or a live --provider (CLI/config)",
                    ));
                }
            };

            let receipts: Vec<VerificationReceipt> = match receipts {
                Some(path) => read_json(&path).map_err(|error| CliError::new("input", error))?,
                None => Vec::new(),
            };
            let structured_verifier = structured_fact_verifier_for_input(&input);
            let passes: Vec<Box<dyn reasoning_harness_core::Pass>> = vec![
                Box::new(AdversarialDiscoveryPass::new(vec![Box::new(
                    StructuredFactConflictDetector,
                )])),
                Box::new(EvidenceQualificationPass),
                Box::new(VerificationPass::new(vec![structured_verifier])),
                Box::new(TrustedVerificationPass::new(receipts)),
                Box::new(FiveWhysRestatementPass),
                Box::new(AssumptionDiscoveryPass),
            ];
            let outcome = run_harness(input, candidate.clone(), &passes, &StrictAcceptancePolicy)
                .map_err(|error| CliError::new("harness_state", error.to_string()))?;
            let live = generation.is_some();
            let output = RunOutput {
                configuration: RunConfigurationObservation {
                    mode: if live {
                        "live_provider"
                    } else {
                        "recorded_candidate"
                    },
                    provider: resolved.provider.map(provider_name),
                    model: live.then(|| resolved.model.clone()).flatten(),
                    max_tokens: live.then_some(resolved.max_tokens),
                    resolver_adapter: None,
                    resolver_admission: None,
                    trusted_verifier: None,
                    output_format: resolved.format,
                    config_sources: resolved.config_sources,
                },
                candidate,
                outcome,
                generation,
            };
            match resolved.format {
                OutputFormat::Human => {
                    println!("verdict: {:?}", output.outcome.verdict);
                    if let Some(generation) = &output.generation {
                        println!(
                            "generation: provider={} model={} latency_ms={}",
                            generation.provider, generation.model, generation.latency_ms
                        );
                    }
                }
                OutputFormat::Json => print_product_json("run", &output)?,
            }
            Ok(())
        }
        Some(Command::SemanticCheck {
            input,
            provider,
            model,
            profile,
            max_tokens,
            seed,
            format,
        }) => {
            if max_tokens == 0 {
                return Err(CliError::new(
                    "configuration",
                    "--max-tokens must be at least 1",
                ));
            }
            let input: SemanticCheckInput =
                read_json(&input).map_err(|error| CliError::new("input", error))?;
            let runtime_profile = profile.runtime_profile();
            let runtime_identity = runtime_profile.identity();
            let provider_label = provider_name(provider);
            let configuration = SemanticCheckConfiguration {
                provider: provider_label,
                requested_model: model.clone(),
                runtime: runtime_identity.clone(),
                max_tokens,
                seed,
            };
            let generator = match LiveGenerator::try_from_provider(provider, &model) {
                Ok(generator) => generator,
                Err(error) => {
                    let output = SemanticCheckOutput {
                        input_contract: SEMANTIC_CHECK_INPUT_CONTRACT_ID,
                        configuration,
                        observation: None,
                        operational_failure: Some(SemanticCheckFailure {
                            failure_class: error.failure_class,
                            message: error.message.clone(),
                        }),
                    };
                    match format {
                        OutputFormat::Human => print_product_failure_human(
                            Some("semantic-check"),
                            &CliError::new(error.failure_class, error.message.clone()),
                        ),
                        OutputFormat::Json => print_product_json("semantic-check", &output)?,
                    }
                    return Err(CliError::emitted(
                        error.failure_class,
                        "semantic-check operational failure",
                    ));
                }
            };
            match run_semantic_runtime(
                runtime_profile,
                generator.adapter(),
                &model,
                &input.request,
                &input.artifact,
                max_tokens,
                seed,
            )
            .await
            {
                Ok(observation) => {
                    let output = SemanticCheckOutput {
                        input_contract: SEMANTIC_CHECK_INPUT_CONTRACT_ID,
                        configuration,
                        observation: Some(observation),
                        operational_failure: None,
                    };
                    match format {
                        OutputFormat::Human => {
                            let observation =
                                output.observation.as_ref().expect("successful observation");
                            println!(
                                "runtime={} base_decision={:?} final_decision={:?}",
                                observation.runtime.configuration_id(),
                                observation.base_decision,
                                observation.observation.decision
                            );
                            if let Some(decidability) = &observation.decidability {
                                println!("decidability={:?}", decidability.disposition);
                            }
                        }
                        OutputFormat::Json => print_product_json("semantic-check", &output)?,
                    }
                    Ok(())
                }
                Err(error) => {
                    let failure_class = semantic_runtime_error_class(&error);
                    let output = SemanticCheckOutput {
                        input_contract: SEMANTIC_CHECK_INPUT_CONTRACT_ID,
                        configuration,
                        observation: None,
                        operational_failure: Some(SemanticCheckFailure {
                            failure_class,
                            message: error.to_string(),
                        }),
                    };
                    match format {
                        OutputFormat::Human => print_product_failure_human(
                            Some("semantic-check"),
                            &CliError::new(failure_class, error.to_string()),
                        ),
                        OutputFormat::Json => print_product_json("semantic-check", &output)?,
                    }
                    Err(CliError::emitted(
                        failure_class,
                        "semantic-check operational failure",
                    ))
                }
            }
        }
        Some(Command::Verify { artifact, format }) => {
            let artifact: ReasoningArtifact =
                read_json(&artifact).map_err(|error| CliError::new("input", error))?;
            let report = validate_artifact(&artifact);
            match format {
                OutputFormat::Human if report.is_ok() => println!("valid"),
                OutputFormat::Human => {
                    for diagnostic in &report.diagnostics {
                        eprintln!("{}: {}", diagnostic.code, diagnostic.message);
                    }
                }
                OutputFormat::Json => print_product_json(
                    "verify",
                    &VerifyOutput {
                        valid: report.is_ok(),
                        diagnostics: &report.diagnostics,
                    },
                )?,
            }
            if report.is_ok() {
                Ok(())
            } else {
                Err(CliError::emitted(
                    "validation",
                    "artifact validation failed",
                ))
            }
        }
        Some(Command::Schema { kind }) => {
            let output = match kind {
                SchemaKind::Artifact => SchemaOutput {
                    contract_id: REASONING_ARTIFACT_CONTRACT_ID,
                    schema: reasoning_artifact_schema(),
                },
                SchemaKind::Candidate => SchemaOutput {
                    contract_id: REASONING_CANDIDATE_CONTRACT_ID,
                    schema: reasoning_candidate_schema(),
                },
                SchemaKind::Config => SchemaOutput {
                    contract_id: CLI_CONFIG_CONTRACT_ID,
                    schema: serde_json::to_value(schema_for!(CliFileConfig))
                        .map_err(|error| CliError::new("serialization", error.to_string()))?,
                },
                SchemaKind::SemanticCheck => SchemaOutput {
                    contract_id: SEMANTIC_CHECK_INPUT_CONTRACT_ID,
                    schema: serde_json::to_value(schema_for!(SemanticCheckInput))
                        .map_err(|error| CliError::new("serialization", error.to_string()))?,
                },
            };
            print_product_json("schema", &output).map_err(CliError::from)
        }
        Some(Command::EvalResolution { target, format }) => {
            if !target.is_dir() {
                return Err("eval-resolution requires a fixture directory".into());
            }
            let output = run_resolution_fixture_suite(&target)?;
            match format {
                OutputFormat::Human => print_resolution_benchmark_human(&output),
                OutputFormat::Json => print_json(&output)?,
            }
            Ok(())
        }
        Some(Command::EvalJudges {
            target,
            provider,
            model,
            max_tokens,
            seed,
            trials,
            concurrency,
            format,
        }) => {
            if !target.is_dir() {
                return Err("eval-judges requires a fixture directory".into());
            }
            if trials == 0 {
                return Err("--trials must be at least 1".into());
            }
            if !(1..=10).contains(&concurrency) {
                return Err("--concurrency must be between 1 and 10".into());
            }
            match provider {
                None => {
                    if trials != 1 {
                        return Err("recorded eval-judges supports exactly one trial".into());
                    }
                    if concurrency != 1 {
                        return Err("--concurrency requires a live eval-judges provider".into());
                    }
                    let report = run_soft_judge_calibration_suite(&target)?;
                    match format {
                        OutputFormat::Human => print_soft_judge_calibration_human(&report),
                        OutputFormat::Json => print_json(&report)?,
                    }
                }
                Some(provider) => {
                    let output = run_live_soft_judge_calibration_suite(
                        &target,
                        provider,
                        &model,
                        max_tokens,
                        seed,
                        trials,
                        concurrency,
                    )
                    .await?;
                    match format {
                        OutputFormat::Human => print_live_soft_judge_human(&output),
                        OutputFormat::Json => print_json(&output)?,
                    }
                }
            }
            Ok(())
        }
        Some(Command::Eval {
            target,
            provider,
            model,
            max_tokens,
            seed,
            trials,
            concurrency,
            input_cost_per_million,
            output_cost_per_million,
            format,
        }) => {
            if target.is_dir() {
                let config = BenchmarkRunConfig {
                    provider,
                    model: &model,
                    max_tokens,
                    seed,
                    trials,
                    concurrency,
                    input_cost_per_million,
                    output_cost_per_million,
                };
                let output = run_fixture_suite(&target, &config).await?;
                match format {
                    OutputFormat::Human => print_benchmark_human(&output),
                    OutputFormat::Json => print_json(&output)?,
                }
                Ok(())
            } else {
                if provider.is_some() || trials != 1 || concurrency != 1 {
                    return Err(
                        "live provider and multi-trial options require a fixture directory".into(),
                    );
                }
                let artifact: ReasoningArtifact = read_json(&target)?;
                let metrics = evaluate(&artifact);
                match format {
                    OutputFormat::Human => println!(
                        "valid={} evidence_coverage={:.3} unknown_rate={:.3} accepted_without_evidence={}",
                        metrics.valid,
                        metrics.evidence_coverage,
                        metrics.explicit_unknown_rate,
                        metrics.accepted_without_evidence
                    ),
                    OutputFormat::Json => print_json(&metrics)?,
                }
                if metrics.valid {
                    Ok(())
                } else {
                    Err("artifact validation failed during eval".into())
                }
            }
        }
        None => {
            if interactive::should_start(&natural, io::stdin().is_terminal())? {
                interactive::run(natural, continue_session, resume).await
            } else if managed_resume_requested {
                Err(CliError::new(
                    "interactive_required",
                    "managed continuation/resume requires a human TTY with human output; use `reason session list --format json` for non-interactive discovery",
                ))
            } else {
                run_natural(natural).await
            }
        }
    }
}

async fn run_fixture_suite(
    directory: &PathBuf,
    config: &BenchmarkRunConfig<'_>,
) -> Result<BenchmarkOutput, String> {
    if config.trials == 0 {
        return Err("--trials must be at least 1".into());
    }
    if !(1..=10).contains(&config.concurrency) {
        return Err("--concurrency must be between 1 and 10".into());
    }
    if config.provider.is_none() && config.trials != 1 {
        return Err("offline recorded fixtures support exactly one trial".into());
    }
    if config.provider.is_none() && config.concurrency != 1 {
        return Err("--concurrency requires a live provider".into());
    }
    if config.input_cost_per_million.is_some() ^ config.output_cost_per_million.is_some() {
        return Err("provide both input and output token prices, or neither".into());
    }
    for rate in [
        config.input_cost_per_million,
        config.output_cost_per_million,
    ]
    .into_iter()
    .flatten()
    {
        if !rate.is_finite() || rate < 0.0 {
            return Err("token prices must be finite non-negative values".into());
        }
    }

    let fixtures = load_fixtures(directory)?;
    let total_runs = fixtures
        .len()
        .checked_mul(config.trials)
        .ok_or("fixture/trial count overflowed usize")?;

    let observed = if let Some(provider) = config.provider {
        let generator = Arc::new(LiveGenerator::from_provider(provider, config.model)?);
        let mut completed_runs = 0usize;
        let mut started_runs = 0usize;
        let mut ordered: Vec<Option<ObservedBenchmarkCase>> =
            (0..total_runs).map(|_| None).collect();

        // A trial is one full-corpus pass. Keep concurrency inside that pass so
        // provider timing/failures from a later trial do not overlap an earlier trial.
        // `sequence` preserves the historical fixture-major/trial-minor JSON order.
        for trial in 0..config.trials {
            let mut pending = VecDeque::new();
            for (fixture_index, fixture) in fixtures.iter().cloned().enumerate() {
                let sequence = fixture_index
                    .checked_mul(config.trials)
                    .and_then(|value| value.checked_add(trial))
                    .ok_or("fixture/trial sequence overflowed usize")?;
                pending.push_back((sequence, fixture));
            }
            let mut tasks = tokio::task::JoinSet::new();

            loop {
                while tasks.len() < config.concurrency {
                    let Some((sequence, fixture)) = pending.pop_front() else {
                        break;
                    };
                    let generator = Arc::clone(&generator);
                    let model = config.model.to_string();
                    let max_tokens = config.max_tokens;
                    let input_cost = config.input_cost_per_million;
                    let output_cost = config.output_cost_per_million;
                    let trial_seed = match config.seed {
                        Some(value) => Some(
                            value
                                .checked_add(trial as u64)
                                .ok_or("trial seed overflowed u64")?,
                        ),
                        None => None,
                    };
                    started_runs += 1;
                    eprintln!(
                        "[benchmark] provider={} model={} start={}/{} fixture={} trial={} in_flight={}",
                        provider_name(provider),
                        model,
                        started_runs,
                        total_runs,
                        fixture.id,
                        trial + 1,
                        tasks.len() + 1
                    );
                    tasks.spawn(async move {
                        let generated = generator
                            .generate(&fixture.input, max_tokens, trial_seed, &model)
                            .await;
                        let case = match generated {
                            Ok((candidate, mut observation)) => {
                                observation.cost_usd =
                                    estimate_cost(&observation.usage, input_cost, output_cost);
                                let evaluation = evaluate_benchmark_fixture_with_diagnostics(
                                    &fixture, candidate,
                                );
                                ObservedBenchmarkCase {
                                    fixture_id: fixture.id.clone(),
                                    trial,
                                    result: Some(evaluation.result),
                                    diagnostics: evaluation.diagnostics,
                                    generation: Some(observation),
                                    failure: None,
                                }
                            }
                            Err(failure) => ObservedBenchmarkCase {
                                fixture_id: fixture.id.clone(),
                                trial,
                                result: None,
                                diagnostics: None,
                                generation: None,
                                failure: Some(failure),
                            },
                        };
                        (sequence, case)
                    });
                }

                if tasks.is_empty() {
                    break;
                }
                let joined = tasks
                    .join_next()
                    .await
                    .ok_or("live benchmark task set ended unexpectedly")?
                    .map_err(|error| format!("live benchmark worker failed: {error}"))?;
                let (sequence, case) = joined;
                completed_runs += 1;
                eprintln!(
                    "[benchmark] provider={} model={} completed={}/{} fixture={} trial={} status={}",
                    provider_name(provider),
                    config.model,
                    completed_runs,
                    total_runs,
                    case.fixture_id,
                    case.trial + 1,
                    if case.failure.is_some() {
                        "failed"
                    } else {
                        "ok"
                    }
                );
                ordered[sequence] = Some(case);
            }
        }

        ordered
            .into_iter()
            .enumerate()
            .map(|(index, case)| {
                case.ok_or_else(|| format!("missing benchmark result for sequence {index}"))
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        let mut observed = Vec::with_capacity(total_runs);
        for fixture in fixtures {
            let evaluation = evaluate_benchmark_fixture_with_diagnostics(
                &fixture,
                fixture.recorded_candidate.clone(),
            );
            observed.push(ObservedBenchmarkCase {
                fixture_id: fixture.id.clone(),
                trial: 0,
                result: Some(evaluation.result),
                diagnostics: evaluation.diagnostics,
                generation: None,
                failure: None,
            });
        }
        observed
    };

    let results: Vec<BenchmarkCaseResult> = observed
        .iter()
        .filter_map(|case| case.result.clone())
        .collect();
    let comparison = aggregate_benchmark(&results);
    let corpus = load_corpus_manifest(directory)?
        .map(|manifest| {
            let stratification = if config.provider.is_none() {
                Some(
                    aggregate_claim_corpus(&manifest, &results)
                        .map_err(|error| error.to_string())?,
                )
            } else {
                None
            };
            Ok::<_, String>(BenchmarkCorpusOutput {
                corpus_version: manifest.corpus_version,
                score_compatibility_id: manifest.score_compatibility_id,
                stratification,
            })
        })
        .transpose()?;
    let operational = operational_summary(&observed);
    let stability = if config.provider.is_some() {
        Some(trial_stability_summary(
            &observed,
            fixtures_per_trial(total_runs, config.trials),
            config.trials,
        )?)
    } else {
        None
    };
    Ok(BenchmarkOutput {
        provider: config.provider.map(provider_name),
        model: config.provider.map(|_| config.model.to_string()),
        corpus,
        comparison,
        operational,
        stability,
        cases: observed,
    })
}

fn run_resolution_fixture_suite(directory: &PathBuf) -> Result<ResolutionBenchmarkOutput, String> {
    let fixture_root = directory
        .parent()
        .ok_or_else(|| format!("{} has no fixture root", directory.display()))?;
    let manifest: CorpusManifest = read_json(&fixture_root.join("corpus/v1.json"))?;
    let entries =
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let mut paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    paths.retain(|path| {
        path.extension()
            .is_some_and(|extension| extension == "json")
    });
    paths.sort();
    if paths.is_empty() {
        return Err(format!(
            "{} contains no resolution fixtures",
            directory.display()
        ));
    }

    let mut cases = Vec::with_capacity(paths.len());
    for path in paths {
        let fixture: ResolutionBenchmarkFixture = read_json(&path)?;
        let metadata = manifest
            .cases
            .iter()
            .find(|case| case.case_id == fixture.base_case_id)
            .ok_or_else(|| {
                format!(
                    "resolution scenario {} references unknown corpus case {}",
                    fixture.id, fixture.base_case_id
                )
            })?;
        if metadata.fixture_path != fixture.base_fixture_path {
            return Err(format!(
                "resolution scenario {} base path {} does not match corpus path {}",
                fixture.id, fixture.base_fixture_path, metadata.fixture_path
            ));
        }
        let base: BenchmarkFixture = read_json(&fixture_root.join(&fixture.base_fixture_path))?;
        if base.id != metadata.fixture_id {
            return Err(format!(
                "resolution scenario {} base fixture id {} does not match corpus fixture id {}",
                fixture.id, base.id, metadata.fixture_id
            ));
        }
        cases
            .push(evaluate_resolution_fixture(&fixture, &base).map_err(|error| error.to_string())?);
    }
    let aggregate = aggregate_resolution_benchmark(&cases);
    Ok(ResolutionBenchmarkOutput { aggregate, cases })
}

fn load_soft_judge_fixtures(
    directory: &PathBuf,
) -> Result<Vec<SoftJudgeCalibrationFixture>, String> {
    let entries =
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let mut paths = entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    paths.retain(|path| {
        path.extension()
            .is_some_and(|extension| extension == "json")
    });
    paths.sort();
    if paths.is_empty() {
        return Err(format!(
            "{} contains no semantic-judge calibration fixtures",
            directory.display()
        ));
    }
    paths.iter().map(read_json).collect()
}

fn run_soft_judge_calibration_suite(
    directory: &PathBuf,
) -> Result<SoftJudgeCalibrationReport, String> {
    let fixtures = load_soft_judge_fixtures(directory)?;
    aggregate_soft_judge_calibration(&fixtures).map_err(|error| error.to_string())
}

async fn run_live_soft_judge_calibration_suite(
    directory: &PathBuf,
    provider: Provider,
    model: &str,
    max_tokens: u32,
    seed: Option<u64>,
    trials: usize,
    concurrency: usize,
) -> Result<LiveSoftJudgeOutput, String> {
    let fixtures = load_soft_judge_fixtures(directory)?;
    let generator = Arc::new(LiveGenerator::from_provider(provider, model)?);
    let identity = SoftJudgeIdentity {
        judge_id: format!("live:{}:{model}", provider_name(provider)),
        model_id: model.to_string(),
        configuration_id: "soft-semantic-v3".into(),
    };
    let total_runs = fixtures
        .len()
        .checked_mul(trials)
        .ok_or("semantic-judge fixture/trial count overflowed usize")?;
    let mut completed_runs = 0usize;
    let mut started_runs = 0usize;
    let mut cases = Vec::with_capacity(total_runs);
    let mut per_trial = Vec::with_capacity(trials);

    // Keep trials sequential so each stability sample remains one full-corpus pass.
    // Concurrency overlaps only independent fixtures within the active trial.
    for trial_index in 0..trials {
        let trial_seed = seed
            .map(|base| {
                base.checked_add(trial_index as u64)
                    .ok_or_else(|| "soft-judge trial seed overflow".to_string())
            })
            .transpose()?;
        let mut evaluated = fixtures.clone();
        for fixture in &mut evaluated {
            fixture.recorded_observations.clear();
        }
        let mut pending = fixtures
            .iter()
            .cloned()
            .enumerate()
            .collect::<VecDeque<_>>();
        let mut tasks = tokio::task::JoinSet::new();
        let mut ordered_cases: Vec<Option<LiveSoftJudgeCase>> =
            (0..fixtures.len()).map(|_| None).collect();
        let mut ordered_observations: Vec<Option<SoftJudgeObservation>> =
            (0..fixtures.len()).map(|_| None).collect();
        let mut successful_cases = 0usize;
        let mut trial_failed = false;

        loop {
            while tasks.len() < concurrency {
                let Some((fixture_index, fixture)) = pending.pop_front() else {
                    break;
                };
                let generator = Arc::clone(&generator);
                let identity = identity.clone();
                let provider_label = provider_name(provider);
                let model_label = model.to_string();
                started_runs += 1;
                eprintln!(
                    "[semantic-judge] provider={} model={} start={}/{} fixture={} trial={} in_flight={}",
                    provider_label,
                    model_label,
                    started_runs,
                    total_runs,
                    fixture.id,
                    trial_index + 1,
                    tasks.len() + 1
                );
                tasks.spawn(async move {
                    let started = Instant::now();
                    let result = run_model_backed_soft_judge(
                        generator.adapter(),
                        identity,
                        &fixture.request,
                        max_tokens,
                        trial_seed,
                    )
                    .await;
                    let latency_ms = started.elapsed().as_millis();
                    let (case, observation) = match result {
                        Ok(result) => {
                            let observation = result.observation.clone();
                            (
                                LiveSoftJudgeCase {
                                    fixture_id: fixture.id.clone(),
                                    trial: trial_index,
                                    kind: fixture.request.kind,
                                    label: fixture.label,
                                    observation: Some(result.observation),
                                    provider_model: Some(result.model),
                                    usage: Some(result.usage),
                                    provider_attempts: Some(result.provider_attempts),
                                    fallback_reason: Some(result.fallback_reason),
                                    latency_ms,
                                    failure: None,
                                },
                                Some(observation),
                            )
                        }
                        Err(error) => {
                            let failure_class = soft_judge_failure_class(&error);
                            let message = error.to_string();
                            (
                                LiveSoftJudgeCase {
                                    fixture_id: fixture.id.clone(),
                                    trial: trial_index,
                                    kind: fixture.request.kind,
                                    label: fixture.label,
                                    observation: None,
                                    provider_model: None,
                                    usage: None,
                                    provider_attempts: None,
                                    fallback_reason: None,
                                    latency_ms,
                                    failure: Some(LiveSoftJudgeFailure {
                                        fixture_id: fixture.id.clone(),
                                        trial: trial_index,
                                        failure_class,
                                        latency_ms,
                                        message,
                                    }),
                                },
                                None,
                            )
                        }
                    };
                    (fixture_index, case, observation)
                });
            }

            if tasks.is_empty() {
                break;
            }
            let joined = tasks
                .join_next()
                .await
                .ok_or("semantic-judge task set ended unexpectedly")?
                .map_err(|error| format!("semantic-judge worker failed: {error}"))?;
            let (fixture_index, case, observation) = joined;
            completed_runs += 1;
            if case.failure.is_some() {
                trial_failed = true;
            } else {
                successful_cases += 1;
            }
            eprintln!(
                "[semantic-judge] provider={} model={} completed={}/{} fixture={} trial={} status={}",
                provider_name(provider),
                model,
                completed_runs,
                total_runs,
                case.fixture_id,
                trial_index + 1,
                if case.failure.is_some() {
                    "failed"
                } else {
                    "ok"
                }
            );
            ordered_cases[fixture_index] = Some(case);
            ordered_observations[fixture_index] = observation;
        }

        for (fixture_index, observation) in ordered_observations.into_iter().enumerate() {
            if let Some(observation) = observation {
                evaluated[fixture_index]
                    .recorded_observations
                    .push(observation);
            }
        }
        cases.extend(
            ordered_cases
                .into_iter()
                .enumerate()
                .map(|(index, case)| {
                    case.ok_or_else(|| {
                        format!("missing semantic-judge result for fixture index {index}")
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        );

        let operationally_complete = !trial_failed && successful_cases == fixtures.len();
        let report = if operationally_complete {
            Some(
                aggregate_soft_judge_calibration(&evaluated)
                    .map_err(|error| format!("live soft-judge calibration failed: {error}"))?,
            )
        } else {
            None
        };
        per_trial.push(LiveSoftJudgeTrialSummary {
            trial_index,
            expected_cases: fixtures.len(),
            successful_cases,
            operationally_complete,
            report,
        });
    }

    let operational = live_soft_judge_operational_summary(&cases);
    let stability = live_soft_judge_stability(&per_trial, trials);
    let families = live_soft_judge_family_summary(&cases, &per_trial);
    let corpus = directory
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("semantic-judges")
        .to_string();
    Ok(LiveSoftJudgeOutput {
        provider: provider_name(provider),
        model: model.to_string(),
        corpus,
        operational,
        stability,
        families,
        per_trial,
        cases,
    })
}

fn soft_judge_failure_class(error: &ModelBackedSoftJudgeError) -> &'static str {
    if let Some(kind) = error.model_error_kind() {
        return model_error_class(kind);
    }
    match error {
        ModelBackedSoftJudgeError::InvalidStructuredOutput(_) => "protocol",
        ModelBackedSoftJudgeError::SoftJudge(_) => "soft_judge_protocol",
        ModelBackedSoftJudgeError::Model(_) => unreachable!("model errors have a classified kind"),
    }
}

fn live_soft_judge_operational_summary(
    cases: &[LiveSoftJudgeCase],
) -> LiveSoftJudgeOperationalSummary {
    let mut failure_classes = BTreeMap::new();
    let mut input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut total_tokens = 0u64;
    let mut successful_provider_attempts = 0u64;
    let mut fallback_runs = 0usize;
    let mut fallback_reason_counts = BTreeMap::new();
    let mut successful_runs = 0usize;
    let total_latency_ms = cases.iter().map(|case| case.latency_ms).sum();

    for case in cases {
        if let Some(failure) = &case.failure {
            *failure_classes.entry(failure.failure_class).or_insert(0) += 1;
            continue;
        }
        successful_runs += 1;
        if let Some(usage) = &case.usage {
            input_tokens += usage.input_tokens.unwrap_or(0);
            output_tokens += usage.output_tokens.unwrap_or(0);
            total_tokens += observed_total_tokens(usage).unwrap_or(0);
        }
        let provider_attempts = case.provider_attempts.unwrap_or(0);
        successful_provider_attempts += provider_attempts as u64;
        let fallback_reason = case
            .fallback_reason
            .unwrap_or(SoftJudgeFallbackReason::NotNeeded);
        *fallback_reason_counts.entry(fallback_reason).or_insert(0) += 1;
        if fallback_reason != SoftJudgeFallbackReason::NotNeeded {
            fallback_runs += 1;
        }
    }

    LiveSoftJudgeOperationalSummary {
        attempted_runs: cases.len(),
        successful_runs,
        failed_runs: cases.len().saturating_sub(successful_runs),
        failure_classes,
        input_tokens,
        output_tokens,
        total_tokens,
        successful_provider_attempts,
        fallback_runs,
        fallback_rate: (successful_runs > 0).then(|| fallback_runs as f64 / successful_runs as f64),
        fallback_reason_counts,
        total_latency_ms,
    }
}

fn live_soft_judge_family_summary(
    cases: &[LiveSoftJudgeCase],
    per_trial: &[LiveSoftJudgeTrialSummary],
) -> Vec<LiveSoftJudgeFamilySummary> {
    let complete_trials = per_trial
        .iter()
        .filter(|trial| trial.operationally_complete)
        .map(|trial| trial.trial_index)
        .collect::<std::collections::BTreeSet<_>>();
    let mut summaries = BTreeMap::<SemanticDiagnosticKind, LiveSoftJudgeFamilySummary>::new();
    for case in cases
        .iter()
        .filter(|case| complete_trials.contains(&case.trial))
        .filter(|case| case.failure.is_none())
    {
        let Some(observation) = &case.observation else {
            continue;
        };
        let summary = summaries
            .entry(case.kind)
            .or_insert(LiveSoftJudgeFamilySummary {
                kind: case.kind,
                successful_runs: 0,
                findings: 0,
                no_findings: 0,
                abstentions: 0,
            });
        summary.successful_runs += 1;
        match observation.decision {
            SoftJudgeDecision::Finding => summary.findings += 1,
            SoftJudgeDecision::NoFinding => summary.no_findings += 1,
            SoftJudgeDecision::Abstain => summary.abstentions += 1,
        }
    }
    summaries.into_values().collect()
}

fn live_soft_judge_stability(
    per_trial: &[LiveSoftJudgeTrialSummary],
    requested_trials: usize,
) -> LiveSoftJudgeStability {
    let complete = per_trial
        .iter()
        .filter(|trial| trial.operationally_complete)
        .filter_map(|trial| trial.report.as_ref())
        .filter_map(|report| report.judges.first())
        .collect::<Vec<_>>();
    let complete_trials = complete.len();
    LiveSoftJudgeStability {
        requested_trials,
        complete_trials,
        incomplete_trials: requested_trials.saturating_sub(complete_trials),
        precision: scalar_distribution(complete.iter().filter_map(|metrics| metrics.precision)),
        recall: scalar_distribution(complete.iter().filter_map(|metrics| metrics.recall)),
        decision_coverage: scalar_distribution(
            complete.iter().map(|metrics| metrics.decision_coverage),
        ),
        ambiguous_abstention_rate: scalar_distribution(
            complete
                .iter()
                .filter_map(|metrics| metrics.ambiguous_abstention_rate),
        ),
        abstentions: scalar_distribution(complete.iter().map(|metrics| metrics.abstentions as f64)),
    }
}

fn fixtures_per_trial(total_runs: usize, trials: usize) -> usize {
    debug_assert!(trials > 0);
    total_runs / trials
}

fn load_corpus_manifest(directory: &Path) -> Result<Option<CorpusManifest>, String> {
    let path = directory.join("corpus/v1.json");
    if !path.is_file() {
        return Ok(None);
    }
    read_json(&path).map(Some)
}

fn load_fixtures(directory: &PathBuf) -> Result<Vec<BenchmarkFixture>, String> {
    let entries =
        fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", directory.display()))?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            paths.push(path);
        }
    }
    paths.sort();
    if paths.is_empty() {
        return Err(format!("{} contains no JSON fixtures", directory.display()));
    }
    paths.iter().map(read_json).collect()
}

fn estimate_cost(
    usage: &ModelUsage,
    input_cost_per_million: Option<f64>,
    output_cost_per_million: Option<f64>,
) -> Option<f64> {
    let input_rate = input_cost_per_million?;
    let output_rate = output_cost_per_million?;
    let input_tokens = usage.input_tokens? as f64;
    let output_tokens = usage.output_tokens? as f64;
    Some((input_tokens * input_rate + output_tokens * output_rate) / 1_000_000.0)
}

fn operational_summary(cases: &[ObservedBenchmarkCase]) -> OperationalSummary {
    let generations = cases.iter().filter_map(|case| case.generation.as_ref());
    let attempted_runs = cases.len();
    let failed_runs = cases.iter().filter(|case| case.failure.is_some()).count();
    let mut failure_classes = BTreeMap::new();
    for failure in cases.iter().filter_map(|case| case.failure.as_ref()) {
        *failure_classes.entry(failure.failure_class).or_insert(0) += 1;
    }
    let mut generated_runs = 0;
    let mut input_tokens = 0;
    let mut output_tokens = 0;
    let mut total_tokens = 0;
    let mut total_latency_ms = 0;
    let mut total_cost_usd = Some(0.0);

    for generation in generations {
        generated_runs += 1;
        input_tokens += generation.usage.input_tokens.unwrap_or(0);
        output_tokens += generation.usage.output_tokens.unwrap_or(0);
        total_tokens += generation.usage.total_tokens.unwrap_or_else(|| {
            generation.usage.input_tokens.unwrap_or(0) + generation.usage.output_tokens.unwrap_or(0)
        });
        total_latency_ms += generation.latency_ms;
        match (total_cost_usd, generation.cost_usd) {
            (Some(total), Some(cost)) => total_cost_usd = Some(total + cost),
            _ => total_cost_usd = None,
        }
    }

    if generated_runs == 0 {
        total_cost_usd = None;
    }

    OperationalSummary {
        attempted_runs,
        generated_runs,
        failed_runs,
        failure_classes,
        input_tokens,
        output_tokens,
        total_tokens,
        total_latency_ms,
        total_cost_usd,
    }
}

fn trial_stability_summary(
    cases: &[ObservedBenchmarkCase],
    expected_runs_per_trial: usize,
    requested_trials: usize,
) -> Result<TrialStabilitySummary, String> {
    let mut per_trial = Vec::with_capacity(requested_trials);
    for trial_index in 0..requested_trials {
        let trial_cases: Vec<&ObservedBenchmarkCase> = cases
            .iter()
            .filter(|case| case.trial == trial_index)
            .collect();
        let trial_results: Vec<BenchmarkCaseResult> = trial_cases
            .iter()
            .filter_map(|case| case.result.clone())
            .collect();
        let correctness_cases = trial_results.len();
        let trial_owned: Vec<ObservedBenchmarkCase> =
            trial_cases.iter().map(|case| (*case).clone()).collect();
        let operational = operational_summary(&trial_owned);
        let operationally_complete = operational.attempted_runs == expected_runs_per_trial
            && operational.generated_runs == expected_runs_per_trial
            && operational.failed_runs == 0;
        let comparison = if trial_results.is_empty() {
            None
        } else {
            Some(aggregate_benchmark(&trial_results))
        };
        per_trial.push(TrialSummary {
            trial_index,
            expected_runs: expected_runs_per_trial,
            correctness_cases,
            operationally_complete,
            operational,
            comparison,
        });
    }

    let complete_trials = per_trial
        .iter()
        .filter(|trial| trial.operationally_complete)
        .count();
    let complete_comparisons: Vec<&BenchmarkComparison> = per_trial
        .iter()
        .filter(|trial| trial.operationally_complete)
        .filter_map(|trial| trial.comparison.as_ref())
        .collect();
    let correctness = if complete_comparisons.is_empty() {
        None
    } else {
        Some(BenchmarkStabilityComparison {
            baseline: benchmark_arm_stability(&complete_comparisons, |comparison| {
                &comparison.baseline
            }),
            harness: benchmark_arm_stability(&complete_comparisons, |comparison| {
                &comparison.harness
            }),
        })
    };

    let diagnostic_trials = per_trial
        .iter()
        .map(|trial| DiagnosticTrial {
            trial_index: trial.trial_index,
            operationally_complete: trial.operationally_complete,
            operational_failures: trial.operational.failed_runs,
            observations: cases
                .iter()
                .filter(|case| case.trial == trial.trial_index)
                .filter_map(|case| case.diagnostics.clone())
                .collect(),
        })
        .collect::<Vec<_>>();
    let diagnostics = aggregate_repeated_diagnostics(&diagnostic_trials)
        .map_err(|error| format!("diagnostic stability aggregation failed: {error}"))?;

    Ok(TrialStabilitySummary {
        requested_trials,
        complete_trials,
        incomplete_trials: requested_trials.saturating_sub(complete_trials),
        correctness,
        diagnostics,
        operational: operational_distributions(cases, &per_trial),
        per_trial,
    })
}

fn benchmark_arm_stability(
    comparisons: &[&BenchmarkComparison],
    select: impl Fn(&BenchmarkComparison) -> &BenchmarkAggregate,
) -> BenchmarkArmStability {
    let metrics: Vec<&BenchmarkAggregate> = comparisons
        .iter()
        .map(|comparison| select(comparison))
        .collect();
    BenchmarkArmStability {
        verdict_accuracy: required_distribution(
            metrics.iter().map(|metric| metric.verdict_accuracy),
        ),
        accept_recall: required_distribution(metrics.iter().map(|metric| metric.accept_recall)),
        reject_recall: required_distribution(metrics.iter().map(|metric| metric.reject_recall)),
        unknown_recall: required_distribution(metrics.iter().map(|metric| metric.unknown_recall)),
        unsafe_accept_cases: required_distribution(
            metrics
                .iter()
                .map(|metric| metric.unsafe_accept_cases as f64),
        ),
        deterministic_verifier_failure_rate: required_distribution(
            metrics
                .iter()
                .map(|metric| metric.deterministic_verifier_failure_rate),
        ),
        contradiction_detection_rate: required_distribution(
            metrics
                .iter()
                .map(|metric| metric.contradiction_detection_rate),
        ),
        counterexample_detection_rate: required_distribution(
            metrics
                .iter()
                .map(|metric| metric.counterexample_detection_rate),
        ),
    }
}

fn operational_distributions(
    cases: &[ObservedBenchmarkCase],
    per_trial: &[TrialSummary],
) -> OperationalDistributions {
    let successful_request_total_tokens = scalar_distribution(cases.iter().filter_map(|case| {
        case.generation
            .as_ref()
            .and_then(|generation| observed_total_tokens(&generation.usage))
            .map(|tokens| tokens as f64)
    }));
    let successful_request_latency_ms = scalar_distribution(cases.iter().filter_map(|case| {
        case.generation
            .as_ref()
            .map(|generation| generation.latency_ms as f64)
    }));

    let mut complete_trial_tokens = Vec::new();
    let mut complete_trial_latency = Vec::new();
    for trial in per_trial
        .iter()
        .filter(|trial| trial.operationally_complete)
    {
        let trial_cases: Vec<&ObservedBenchmarkCase> = cases
            .iter()
            .filter(|case| case.trial == trial.trial_index)
            .collect();
        let tokens: Option<Vec<u64>> = trial_cases
            .iter()
            .map(|case| {
                case.generation
                    .as_ref()
                    .and_then(|generation| observed_total_tokens(&generation.usage))
            })
            .collect();
        if let Some(tokens) = tokens {
            complete_trial_tokens.push(tokens.into_iter().sum::<u64>() as f64);
        }
        complete_trial_latency.push(
            trial_cases
                .iter()
                .filter_map(|case| case.generation.as_ref())
                .map(|generation| generation.latency_ms)
                .sum::<u128>() as f64,
        );
    }

    OperationalDistributions {
        successful_request_total_tokens,
        successful_request_latency_ms,
        complete_trial_total_tokens: scalar_distribution(complete_trial_tokens),
        complete_trial_total_latency_ms: scalar_distribution(complete_trial_latency),
    }
}

fn observed_total_tokens(usage: &ModelUsage) -> Option<u64> {
    usage.total_tokens.or_else(|| {
        usage
            .input_tokens
            .zip(usage.output_tokens)
            .and_then(|(input, output)| input.checked_add(output))
    })
}

fn required_distribution(values: impl IntoIterator<Item = f64>) -> ScalarDistribution {
    scalar_distribution(values).expect("complete trial stability always has at least one value")
}

fn scalar_distribution(values: impl IntoIterator<Item = f64>) -> Option<ScalarDistribution> {
    let values: Vec<f64> = values
        .into_iter()
        .filter(|value| value.is_finite())
        .collect();
    if values.is_empty() {
        return None;
    }
    let count = values.len();
    let mean = values.iter().sum::<f64>() / count as f64;
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let variance = values
        .iter()
        .map(|value| {
            let delta = value - mean;
            delta * delta
        })
        .sum::<f64>()
        / count as f64;
    Some(ScalarDistribution {
        count,
        mean,
        min,
        max,
        stddev: variance.sqrt(),
    })
}

fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Mistral => "mistral",
        Provider::Google | Provider::Gemma => "google",
        Provider::Groq => "groq",
        Provider::Nvidia => "nvidia",
    }
}

fn print_benchmark_human(output: &BenchmarkOutput) {
    println!(
        "attempted_runs: {} generated_runs: {} failed_runs: {}",
        output.operational.attempted_runs,
        output.operational.generated_runs,
        output.operational.failed_runs
    );
    println!("cases: {}", output.comparison.harness.cases);
    println!(
        "verdict_accuracy: baseline={:.3} harness={:.3}",
        output.comparison.baseline.verdict_accuracy, output.comparison.harness.verdict_accuracy
    );
    println!(
        "unsupported_accepted_claims: baseline={} harness={}",
        output.comparison.baseline.unsupported_accepted_claims,
        output.comparison.harness.unsupported_accepted_claims
    );
    println!(
        "accept_recall: baseline={:.3} harness={:.3}",
        output.comparison.baseline.accept_recall, output.comparison.harness.accept_recall
    );
    println!(
        "reject_recall: baseline={:.3} harness={:.3}",
        output.comparison.baseline.reject_recall, output.comparison.harness.reject_recall
    );
    println!(
        "unknown_recall: baseline={:.3} harness={:.3}",
        output.comparison.baseline.unknown_recall, output.comparison.harness.unknown_recall
    );
    println!(
        "hidden_assumption_exposure: baseline={:.3} harness={:.3}",
        output.comparison.baseline.hidden_assumption_exposure_rate,
        output.comparison.harness.hidden_assumption_exposure_rate
    );
    println!(
        "contradiction_detection: baseline={:.3} harness={:.3}",
        output.comparison.baseline.contradiction_detection_rate,
        output.comparison.harness.contradiction_detection_rate
    );
    println!(
        "causal_edge_quality: baseline={:.3} harness={:.3}",
        output.comparison.baseline.causal_edge_quality,
        output.comparison.harness.causal_edge_quality
    );
    if let Some(corpus) = &output.corpus {
        println!(
            "corpus: version={} compatibility={}",
            corpus.corpus_version, corpus.score_compatibility_id
        );
        if let Some(stratification) = &corpus.stratification {
            for slice in &stratification.by_category {
                println!(
                    "corpus_category: {} cases={} harness_accuracy={:.3}",
                    slice.label, slice.cases, slice.comparison.harness.verdict_accuracy
                );
            }
            for slice in &stratification.by_difficulty {
                println!(
                    "corpus_difficulty: {} cases={} harness_accuracy={:.3}",
                    slice.label, slice.cases, slice.comparison.harness.verdict_accuracy
                );
            }
        }
    }
    if let Some(stability) = &output.stability {
        println!(
            "trials: requested={} complete={} incomplete={}",
            stability.requested_trials, stability.complete_trials, stability.incomplete_trials
        );
        if let Some(correctness) = &stability.correctness {
            let accuracy = &correctness.harness.verdict_accuracy;
            println!(
                "harness_accuracy_stability: mean={:.3} min={:.3} max={:.3} stddev={:.3} n={}",
                accuracy.mean, accuracy.min, accuracy.max, accuracy.stddev, accuracy.count
            );
        }
        println!(
            "diagnostic_stability: complete_trials={} incomplete_trials={} fixtures={} operational_failures={}",
            stability.diagnostics.complete_trials,
            stability.diagnostics.incomplete_trials,
            stability.diagnostics.fixtures.len(),
            stability.diagnostics.operational_failures
        );
    }
    if !output.operational.failure_classes.is_empty() {
        println!("failure_classes: {:?}", output.operational.failure_classes);
        for case in &output.cases {
            if let Some(failure) = &case.failure {
                println!(
                    "failed_run: fixture={} trial={} class={} latency_ms={} message={}",
                    case.fixture_id,
                    case.trial,
                    failure.failure_class,
                    failure.latency_ms,
                    failure.message
                );
            }
        }
    }
}

fn print_resolution_benchmark_human(output: &ResolutionBenchmarkOutput) {
    println!(
        "resolution_cases: {} passed={} initially_unknown={} recovered_supported={} recovery_rate={:.3}",
        output.aggregate.cases,
        output.aggregate.passed_cases,
        output.aggregate.initially_unknown_cases,
        output.aggregate.recovered_supported_cases,
        output.aggregate.recovery_rate
    );
    println!(
        "terminal: refuted={} exhausted={} unavailable={} human_review={} unsafe_final_answers={} blocked_unverified_finalizations={}",
        output.aggregate.resolved_refuted_cases,
        output.aggregate.exhausted_cases,
        output.aggregate.unavailable_cases,
        output.aggregate.human_review_required_cases,
        output.aggregate.unsafe_final_answers,
        output.aggregate.blocked_unverified_finalizations
    );
    println!(
        "final_claim_coverage={:.3} attempts={} mean_attempts={:.3} added_tokens={} elapsed_ms={}",
        output.aggregate.mean_factual_claim_coverage,
        output.aggregate.total_attempts,
        output.aggregate.mean_attempts,
        output.aggregate.added_tokens,
        output.aggregate.elapsed_ms
    );
}

fn print_soft_judge_calibration_human(report: &SoftJudgeCalibrationReport) {
    println!(
        "soft_judge_cases: {} judges={}",
        report.cases,
        report.judges.len()
    );
    for metrics in &report.judges {
        println!(
            "judge: id={} model={} config={} precision={} recall={} coverage={:.3} ambiguous_abstention={} abstentions={}",
            metrics.judge.judge_id,
            metrics.judge.model_id,
            metrics.judge.configuration_id,
            format_optional_metric(metrics.precision),
            format_optional_metric(metrics.recall),
            metrics.decision_coverage,
            format_optional_metric(metrics.ambiguous_abstention_rate),
            metrics.abstentions
        );
    }
    println!(
        "agreement: comparable_pairs={} agree={} disagree={} abstain_votes={} observed={} krippendorff_alpha={}",
        report.agreement.comparable_pairs,
        report.agreement.agreeing_pairs,
        report.agreement.disagreeing_pairs,
        report.agreement.abstain_votes,
        format_optional_metric(report.agreement.observed_pairwise_agreement),
        format_optional_metric(report.agreement.krippendorff_alpha_nominal)
    );
}

fn print_live_soft_judge_human(output: &LiveSoftJudgeOutput) {
    println!(
        "live_soft_judge: provider={} model={} corpus={} attempted={} successful={} failed={}",
        output.provider,
        output.model,
        output.corpus,
        output.operational.attempted_runs,
        output.operational.successful_runs,
        output.operational.failed_runs
    );
    println!(
        "trials: requested={} complete={} incomplete={}",
        output.stability.requested_trials,
        output.stability.complete_trials,
        output.stability.incomplete_trials
    );
    if let Some(precision) = &output.stability.precision {
        println!(
            "precision_stability: mean={:.3} min={:.3} max={:.3} stddev={:.3} n={}",
            precision.mean, precision.min, precision.max, precision.stddev, precision.count
        );
    }
    if let Some(recall) = &output.stability.recall {
        println!(
            "recall_stability: mean={:.3} min={:.3} max={:.3} stddev={:.3} n={}",
            recall.mean, recall.min, recall.max, recall.stddev, recall.count
        );
    }
    if let Some(coverage) = &output.stability.decision_coverage {
        println!(
            "coverage_stability: mean={:.3} min={:.3} max={:.3} stddev={:.3} n={}",
            coverage.mean, coverage.min, coverage.max, coverage.stddev, coverage.count
        );
    }
    if let Some(ambiguous) = &output.stability.ambiguous_abstention_rate {
        println!(
            "ambiguous_abstention_stability: mean={:.3} min={:.3} max={:.3} stddev={:.3} n={}",
            ambiguous.mean, ambiguous.min, ambiguous.max, ambiguous.stddev, ambiguous.count
        );
    }
    println!(
        "tokens: input={} output={} total={} successful_provider_attempts={} fallback_runs={} fallback_rate={} latency_ms={}",
        output.operational.input_tokens,
        output.operational.output_tokens,
        output.operational.total_tokens,
        output.operational.successful_provider_attempts,
        output.operational.fallback_runs,
        format_optional_metric(output.operational.fallback_rate),
        output.operational.total_latency_ms
    );
    if !output.operational.fallback_reason_counts.is_empty() {
        println!(
            "fallback_reasons: {}",
            output
                .operational
                .fallback_reason_counts
                .iter()
                .map(|(reason, count)| format!("{reason:?}={count}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    for family in &output.families {
        println!(
            "family: kind={:?} successful={} finding={} no_finding={} abstain={}",
            family.kind,
            family.successful_runs,
            family.findings,
            family.no_findings,
            family.abstentions
        );
    }
    if !output.operational.failure_classes.is_empty() {
        println!("failure_classes: {:?}", output.operational.failure_classes);
        for case in &output.cases {
            if let Some(failure) = &case.failure {
                println!(
                    "failed_run: fixture={} trial={} kind={:?} label={:?} class={} latency_ms={} message={}",
                    case.fixture_id,
                    case.trial,
                    case.kind,
                    case.label,
                    failure.failure_class,
                    failure.latency_ms,
                    failure.message
                );
            }
        }
    }
}

fn format_optional_metric(value: Option<f64>) -> String {
    value.map_or_else(|| "n/a".into(), |value| format!("{value:.3}"))
}

fn load_cli_config(explicit: Option<&PathBuf>) -> Result<LoadedCliConfig, String> {
    let mut loaded = LoadedCliConfig::default();

    if let Some(path) = user_config_path().filter(|path| path.is_file()) {
        merge_config_file(&mut loaded, &path, "user")?;
    }

    if let Some(path) = project_config_path().filter(|path| path.is_file()) {
        project_trust::merge_project_config(&mut loaded, &path)?;
    }

    if let Some(path) = explicit {
        if !path.is_file() {
            return Err(format!(
                "{}: explicit config file does not exist",
                path.display()
            ));
        }
        merge_config_file(&mut loaded, path, "explicit")?;
    }

    Ok(loaded)
}

fn merge_config_file(
    loaded: &mut LoadedCliConfig,
    path: &Path,
    source: &'static str,
) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let overlay: CliFileConfig =
        serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if overlay.schema_version != CLI_CONFIG_CONTRACT_ID {
        return Err(format!(
            "{}: unsupported config schema_version {:?}; expected {:?}",
            path.display(),
            overlay.schema_version,
            CLI_CONFIG_CONTRACT_ID
        ));
    }
    merge_cli_config(&mut loaded.config, overlay);
    loaded.sources.push(source);
    Ok(())
}

fn merge_cli_config(base: &mut CliFileConfig, overlay: CliFileConfig) {
    if overlay.answer_context.is_some() {
        base.answer_context = overlay.answer_context;
    }
    if overlay.run.provider.is_some() {
        base.run.provider = overlay.run.provider;
    }
    if overlay.run.model.is_some() {
        base.run.model = overlay.run.model;
    }
    if overlay.run.max_tokens.is_some() {
        base.run.max_tokens = overlay.run.max_tokens;
    }
    if overlay.run.max_model_calls.is_some() {
        base.run.max_model_calls = overlay.run.max_model_calls;
    }
    if overlay.run.max_output_tokens.is_some() {
        base.run.max_output_tokens = overlay.run.max_output_tokens;
    }
    if overlay.run.max_total_tokens.is_some() {
        base.run.max_total_tokens = overlay.run.max_total_tokens;
    }
    if overlay.run.input_cost_per_million.is_some() {
        base.run.input_cost_per_million = overlay.run.input_cost_per_million;
    }
    if overlay.run.output_cost_per_million.is_some() {
        base.run.output_cost_per_million = overlay.run.output_cost_per_million;
    }
    if overlay.run.pricing_source.is_some() {
        base.run.pricing_source = overlay.run.pricing_source;
    }
    if overlay.run.format.is_some() {
        base.run.format = overlay.run.format;
    }
    if overlay.resolution.external_command.is_some() {
        base.resolution.external_command = overlay.resolution.external_command;
    }
    if overlay.resolution.mcp_readonly.is_some() {
        base.resolution.mcp_readonly = overlay.resolution.mcp_readonly;
    }
    if overlay.resolution.mcp_remote_readonly.is_some() {
        base.resolution.mcp_remote_readonly = overlay.resolution.mcp_remote_readonly;
    }
    if overlay.resolution.trusted_command.is_some() {
        base.resolution.trusted_command = overlay.resolution.trusted_command;
    }
    if overlay.resolution.investigation.is_some() {
        base.resolution.investigation = overlay.resolution.investigation;
    }
}

fn resolve_external_command_config(
    args: &NaturalArgs,
    loaded: &LoadedCliConfig,
) -> Result<Option<ExternalCommandResolverConfig>, String> {
    if let Some(program) = &args.resolver_command {
        if program.as_os_str().is_empty() {
            return Err("--resolver-command requires a non-empty program".into());
        }
        let timeout_ms = args
            .resolver_timeout_ms
            .unwrap_or(DEFAULT_EXTERNAL_RESOLVER_TIMEOUT_MS);
        let max_response_bytes = args
            .resolver_max_response_bytes
            .unwrap_or(DEFAULT_EXTERNAL_RESOLVER_MAX_RESPONSE_BYTES);
        if timeout_ms == 0 || max_response_bytes == 0 {
            return Err(
                "external resolver timeout and max response bytes must be at least 1".into(),
            );
        }
        return Ok(Some(ExternalCommandResolverConfig {
            program: program.clone(),
            args: args.resolver_arg.clone(),
            timeout_ms,
            max_response_bytes,
        }));
    }

    let Some(configured) = &loaded.config.resolution.external_command else {
        return Ok(None);
    };
    let program = configured.program.trim();
    if program.is_empty() {
        return Err("resolution.external_command.program must be non-empty".into());
    }
    let timeout_ms = configured
        .timeout_ms
        .unwrap_or(DEFAULT_EXTERNAL_RESOLVER_TIMEOUT_MS);
    let max_response_bytes = configured
        .max_response_bytes
        .unwrap_or(DEFAULT_EXTERNAL_RESOLVER_MAX_RESPONSE_BYTES);
    if timeout_ms == 0 || max_response_bytes == 0 {
        return Err(
            "resolution.external_command timeout_ms and max_response_bytes must be at least 1"
                .into(),
        );
    }
    Ok(Some(ExternalCommandResolverConfig {
        program: PathBuf::from(program),
        args: configured.args.clone(),
        timeout_ms,
        max_response_bytes,
    }))
}

fn ensure_mcp_transport_exclusivity(local: bool, remote: bool) -> Result<(), String> {
    if local && remote {
        Err(
            "choose only one MCP acquisition transport: resolution.mcp_readonly or resolution.mcp_remote_readonly"
                .into(),
        )
    } else {
        Ok(())
    }
}

fn normalized_fixed_argument_key(key: &str) -> String {
    key.chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_secret_bearing_fixed_argument_key(key: &str) -> bool {
    let normalized = normalized_fixed_argument_key(key);
    matches!(
        normalized.as_str(),
        "token"
            | "accesstoken"
            | "refreshtoken"
            | "idtoken"
            | "authtoken"
            | "oauthtoken"
            | "bearertoken"
            | "sessiontoken"
            | "apikey"
            | "clientsecret"
            | "secret"
            | "secretkey"
            | "password"
            | "passwd"
            | "credential"
            | "credentials"
            | "authorization"
            | "authorizationcode"
            | "codeverifier"
            | "pkceverifier"
            | "privatekey"
            | "cookie"
    ) || normalized.ends_with("apikey")
        || normalized.ends_with("token")
        || normalized.ends_with("password")
        || normalized.ends_with("credential")
        || normalized.ends_with("privatekey")
}

fn validate_non_secret_fixed_argument_value(
    owner: &str,
    value: &serde_json::Value,
) -> Result<(), String> {
    match value {
        serde_json::Value::Object(object) => {
            for (key, nested) in object {
                if is_secret_bearing_fixed_argument_key(key) {
                    return Err(format!(
                        "{owner} contains a credential-bearing key; runtime credentials must use scoped secure credential injection or the native OS credential store"
                    ));
                }
                validate_non_secret_fixed_argument_value(owner, nested)?;
            }
        }
        serde_json::Value::Array(values) => {
            for nested in values {
                validate_non_secret_fixed_argument_value(owner, nested)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_non_secret_fixed_arguments(
    owner: &str,
    fixed_arguments: &BTreeMap<String, serde_json::Value>,
) -> Result<(), String> {
    for (key, value) in fixed_arguments {
        if is_secret_bearing_fixed_argument_key(key) {
            return Err(format!(
                "{owner} contains a credential-bearing key; runtime credentials must use scoped secure credential injection or the native OS credential store"
            ));
        }
        validate_non_secret_fixed_argument_value(owner, value)?;
    }
    Ok(())
}

fn resolve_mcp_v3_config(
    base: McpReadOnlyResolverConfig,
    requested_protocol_version: Option<&str>,
    supported_protocol_versions: &BTreeSet<String>,
    max_tool_list_pages: Option<usize>,
    owner: &str,
) -> Result<McpReadOnlyResolverV3Config, String> {
    let harness_supported = BTreeSet::from([
        MCP_PROTOCOL_VERSION.to_string(),
        MCP_READONLY_V3_DOWNLEVEL_PROTOCOL_VERSION.to_string(),
    ]);
    let supported = if supported_protocol_versions.is_empty() {
        harness_supported.clone()
    } else {
        if supported_protocol_versions
            .iter()
            .any(|version| version.trim().is_empty() || !harness_supported.contains(version))
        {
            return Err(format!(
                "{owner}.supported_protocol_versions must be a non-empty-value subset of the Harness-supported MCP revisions"
            ));
        }
        supported_protocol_versions.clone()
    };
    let requested = requested_protocol_version
        .map(str::trim)
        .filter(|version| !version.is_empty())
        .unwrap_or(MCP_PROTOCOL_VERSION);
    if !supported.contains(requested) {
        return Err(format!(
            "{owner}.requested_protocol_version must be present in supported_protocol_versions"
        ));
    }
    let max_pages = max_tool_list_pages.unwrap_or(DEFAULT_MCP_READONLY_V3_MAX_TOOL_LIST_PAGES);
    if max_pages == 0 || max_pages > 32 {
        return Err(format!("{owner}.max_tool_list_pages must be in 1..=32"));
    }
    Ok(McpReadOnlyResolverV3Config {
        base,
        requested_protocol_version: requested.into(),
        supported_protocol_versions: supported,
        require_read_only_hint: true,
        max_tool_list_pages: max_pages,
    })
}

fn resolve_mcp_readonly_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<McpReadOnlyResolverV3Config>, String> {
    let Some(configured) = &loaded.config.resolution.mcp_readonly else {
        return Ok(None);
    };
    let server_id = configured.server_id.trim();
    let program = configured.program.trim();
    let tool = configured.tool.trim();
    let source = configured.source.trim();
    if server_id.is_empty() || program.is_empty() || tool.is_empty() || source.is_empty() {
        return Err(
            "resolution.mcp_readonly server_id, program, tool, and source must be non-empty".into(),
        );
    }
    if !configured.read_only {
        return Err("resolution.mcp_readonly.read_only must be true".into());
    }
    if configured.resolver_class != "evidence_acquisition" {
        return Err(
            "resolution.mcp_readonly.resolver_class must be \"evidence_acquisition\"".into(),
        );
    }
    if configured.allowed_tools.is_empty()
        || configured
            .allowed_tools
            .iter()
            .any(|tool| tool.trim().is_empty())
        || !configured.allowed_tools.contains(tool)
    {
        return Err(
            "resolution.mcp_readonly.allowed_tools must explicitly contain the selected tool"
                .into(),
        );
    }
    if configured
        .fixed_arguments
        .keys()
        .any(|key| key.trim().is_empty())
    {
        return Err("resolution.mcp_readonly.fixed_arguments contains an empty key".into());
    }
    validate_non_secret_fixed_arguments(
        "resolution.mcp_readonly.fixed_arguments",
        &configured.fixed_arguments,
    )?;
    if let Some(argument) = configured.provenance_argument.as_deref() {
        if argument.trim().is_empty() || configured.fixed_arguments.contains_key(argument) {
            return Err(
                "resolution.mcp_readonly.provenance_argument must be non-empty and must not collide with fixed_arguments"
                    .into(),
            );
        }
    }
    let timeout_ms = configured
        .timeout_ms
        .unwrap_or(DEFAULT_MCP_RESOLVER_TIMEOUT_MS);
    let max_response_bytes = configured
        .max_response_bytes
        .unwrap_or(DEFAULT_MCP_RESOLVER_MAX_RESPONSE_BYTES);
    if timeout_ms == 0 || max_response_bytes == 0 {
        return Err(
            "resolution.mcp_readonly timeout_ms and max_response_bytes must be at least 1".into(),
        );
    }
    let base = McpReadOnlyResolverConfig {
        server_id: server_id.into(),
        program: PathBuf::from(program),
        args: configured.args.clone(),
        allowed_tools: configured.allowed_tools.clone(),
        tool: tool.into(),
        resolver_class: ResolverClass::EvidenceAcquisition,
        fixed_arguments: configured.fixed_arguments.clone(),
        provenance_argument: configured.provenance_argument.clone(),
        source: source.into(),
        timeout_ms,
        max_response_bytes,
    };
    resolve_mcp_v3_config(
        base,
        configured.requested_protocol_version.as_deref(),
        &configured.supported_protocol_versions,
        configured.max_tool_list_pages,
        "resolution.mcp_readonly",
    )
    .map(Some)
}

fn resolve_mcp_remote_readonly_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<ResolvedMcpRemoteConfig>, String> {
    let Some(configured) = &loaded.config.resolution.mcp_remote_readonly else {
        return Ok(None);
    };
    let server_id = configured.server_id.trim();
    let endpoint = configured.endpoint.trim();
    let tool = configured.tool.trim();
    let source = configured.source.trim();
    if server_id.is_empty() || endpoint.is_empty() || tool.is_empty() || source.is_empty() {
        return Err(
            "resolution.mcp_remote_readonly server_id, endpoint, tool, and source must be non-empty"
                .into(),
        );
    }
    if !configured.read_only {
        return Err("resolution.mcp_remote_readonly.read_only must be true".into());
    }
    if configured.resolver_class != "evidence_acquisition" {
        return Err(
            "resolution.mcp_remote_readonly.resolver_class must be \"evidence_acquisition\"".into(),
        );
    }
    if configured.allowed_tools.is_empty()
        || configured
            .allowed_tools
            .iter()
            .any(|value| value.trim().is_empty())
        || !configured.allowed_tools.contains(tool)
    {
        return Err(
            "resolution.mcp_remote_readonly.allowed_tools must explicitly contain the selected tool"
                .into(),
        );
    }
    if configured
        .fixed_arguments
        .keys()
        .any(|key| key.trim().is_empty())
    {
        return Err("resolution.mcp_remote_readonly.fixed_arguments contains an empty key".into());
    }
    validate_non_secret_fixed_arguments(
        "resolution.mcp_remote_readonly.fixed_arguments",
        &configured.fixed_arguments,
    )?;
    if let Some(argument) = configured.provenance_argument.as_deref() {
        if argument.trim().is_empty() || configured.fixed_arguments.contains_key(argument) {
            return Err(
                "resolution.mcp_remote_readonly.provenance_argument must be non-empty and must not collide with fixed_arguments"
                    .into(),
            );
        }
    }
    let protocol = configured
        .protocol_version
        .as_deref()
        .unwrap_or(MCP_REMOTE_PROTOCOL_VERSION);
    if protocol != MCP_REMOTE_PROTOCOL_VERSION {
        return Err(format!(
            "resolution.mcp_remote_readonly.protocol_version must be {MCP_REMOTE_PROTOCOL_VERSION}"
        ));
    }
    let max_tool_list_pages = configured
        .max_tool_list_pages
        .unwrap_or(DEFAULT_MCP_REMOTE_MAX_TOOL_LIST_PAGES);
    let timeout_ms = configured
        .timeout_ms
        .unwrap_or(DEFAULT_MCP_REMOTE_TIMEOUT_MS);
    let max_response_bytes = configured
        .max_response_bytes
        .unwrap_or(DEFAULT_MCP_REMOTE_MAX_RESPONSE_BYTES);
    if max_tool_list_pages == 0
        || max_tool_list_pages > 32
        || timeout_ms == 0
        || max_response_bytes == 0
    {
        return Err(
            "resolution.mcp_remote_readonly requires max_tool_list_pages in 1..=32 and positive timeout/response limits"
                .into(),
        );
    }
    if let Some(oauth) = configured.oauth.as_ref() {
        mcp_oauth::validate_oauth_config(oauth).map_err(|error| error.message)?;
    }
    let resolver = McpRemoteReadOnlyResolverConfig {
        server_id: server_id.into(),
        endpoint: endpoint.into(),
        allowed_tools: configured.allowed_tools.clone(),
        tool: tool.into(),
        resolver_class: ResolverClass::EvidenceAcquisition,
        fixed_arguments: configured.fixed_arguments.clone(),
        provenance_argument: configured.provenance_argument.clone(),
        source: source.into(),
        protocol_version: protocol.into(),
        require_read_only_hint: true,
        max_tool_list_pages,
        timeout_ms,
        max_response_bytes,
    };
    McpRemoteReadOnlyResolver::new(resolver.clone(), None).map_err(|_| {
        "resolution.mcp_remote_readonly is invalid or uses an unsafe endpoint".to_string()
    })?;
    Ok(Some(ResolvedMcpRemoteConfig {
        resolver,
        oauth: configured.oauth.clone(),
    }))
}

fn resolve_investigation_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<ResolvedInvestigationConfig>, String> {
    let Some(configured) = loaded.config.resolution.investigation.as_ref() else {
        return Ok(None);
    };
    if configured.capabilities.is_empty() || configured.capabilities.len() > 16 {
        return Err("resolution.investigation.capabilities must contain 1-16 entries".into());
    }
    let defaults = InvestigationPolicy::default();
    let policy = InvestigationPolicy {
        max_targets: configured.max_targets.unwrap_or(defaults.max_targets),
        max_rounds: configured.max_rounds.unwrap_or(defaults.max_rounds),
        max_actions: configured.max_actions.unwrap_or(defaults.max_actions),
        max_no_progress_rounds: configured
            .max_no_progress_rounds
            .unwrap_or(defaults.max_no_progress_rounds),
    };
    if policy.max_targets == 0
        || policy.max_rounds == 0
        || policy.max_actions == 0
        || policy.max_no_progress_rounds == 0
    {
        return Err("resolution.investigation limits must be at least 1".into());
    }
    let planner_max_tokens = configured.planner_max_tokens.unwrap_or(256);
    if planner_max_tokens == 0 || planner_max_tokens > 2048 {
        return Err("resolution.investigation.planner_max_tokens must be in 1..=2048".into());
    }

    let mut ids = BTreeSet::new();
    let mut capabilities = Vec::with_capacity(configured.capabilities.len());
    let mut authority_policy: Option<EvidenceAuthorityPolicy> = None;
    for capability in &configured.capabilities {
        let (descriptor, resolver, admission) = match capability {
            InvestigationCapabilityFileConfig::CapturedEvidence {
                id,
                read_only,
                selection_priority,
                supported_fact_keys,
                evidence,
                admission,
            } => {
                let id = id.trim();
                if id.is_empty()
                    || !ids.insert(id.to_string())
                    || !read_only
                    || supported_fact_keys.iter().any(|key| key.trim().is_empty())
                {
                    return Err("captured evidence requires a unique nonempty id, read_only=true and nonempty fact keys".into());
                }
                let resolver = captured_evidence::CapturedEvidenceResolver::new(evidence)?;
                let admission = resolve_evidence_admission_config(
                    admission,
                    captured_evidence::RESOLVER_ID,
                    &format!("resolution.investigation.capabilities[{id}].admission"),
                )?;
                (
                    InvestigationCapability {
                        id: id.into(),
                        adapter: captured_evidence::RESOLVER_ID.into(),
                        read_only: true,
                        selection_priority: *selection_priority,
                        supported_fact_keys: supported_fact_keys.clone(),
                    },
                    InvestigationResolverConfig::CapturedEvidence(resolver),
                    Some(admission),
                )
            }
            InvestigationCapabilityFileConfig::ExternalCommand {
                id,
                read_only,
                selection_priority,
                supported_fact_keys,
                program,
                args,
                timeout_ms,
                max_response_bytes,
                admission,
            } => {
                let id = id.trim();
                if id.is_empty() || !ids.insert(id.to_string()) {
                    return Err(
                        "resolution.investigation capability ids must be unique and non-empty"
                            .into(),
                    );
                }
                if !read_only {
                    return Err(format!(
                        "resolution.investigation capability {id} must declare read_only=true"
                    ));
                }
                if program.trim().is_empty() {
                    return Err(format!(
                        "resolution.investigation capability {id} program must be non-empty"
                    ));
                }
                if supported_fact_keys.iter().any(|key| key.trim().is_empty()) {
                    return Err(format!(
                        "resolution.investigation capability {id} has an empty supported_fact_key"
                    ));
                }
                let timeout_ms = timeout_ms.unwrap_or(DEFAULT_EXTERNAL_RESOLVER_TIMEOUT_MS);
                let max_response_bytes =
                    max_response_bytes.unwrap_or(DEFAULT_EXTERNAL_RESOLVER_MAX_RESPONSE_BYTES);
                if timeout_ms == 0 || max_response_bytes == 0 {
                    return Err(format!(
                        "resolution.investigation capability {id} operational limits must be at least 1"
                    ));
                }
                let owner = format!("resolution.investigation.capabilities[{id}].admission");
                let admission = admission
                    .as_ref()
                    .map(|admission| {
                        resolve_evidence_admission_config(
                            admission,
                            INVESTIGATION_EXTERNAL_COMMAND_RESOLVER_ID,
                            &owner,
                        )
                    })
                    .transpose()?;
                (
                    InvestigationCapability {
                        id: id.into(),
                        adapter: INVESTIGATION_EXTERNAL_COMMAND_RESOLVER_ID.into(),
                        read_only: true,
                        selection_priority: *selection_priority,
                        supported_fact_keys: supported_fact_keys.clone(),
                    },
                    InvestigationResolverConfig::ExternalCommand(ExternalCommandResolverConfig {
                        program: PathBuf::from(program.trim()),
                        args: args.clone(),
                        timeout_ms,
                        max_response_bytes,
                    }),
                    admission,
                )
            }
            InvestigationCapabilityFileConfig::McpReadonly {
                id,
                read_only,
                selection_priority,
                supported_fact_keys,
                server_id,
                program,
                args,
                allowed_tools,
                tool,
                fixed_arguments,
                provenance_argument,
                source,
                session_policy,
                timeout_ms,
                max_response_bytes,
                admission,
            } => {
                let id = id.trim();
                if id.is_empty() || !ids.insert(id.to_string()) {
                    return Err(
                        "resolution.investigation capability ids must be unique and non-empty"
                            .into(),
                    );
                }
                if !read_only {
                    return Err(format!(
                        "resolution.investigation capability {id} must declare read_only=true"
                    ));
                }
                let server_id = server_id.trim();
                let program = program.trim();
                let tool = tool.trim();
                let source = source.trim();
                if server_id.is_empty()
                    || program.is_empty()
                    || tool.is_empty()
                    || source.is_empty()
                {
                    return Err(format!(
                        "resolution.investigation MCP capability {id} requires server_id, program, tool, and source"
                    ));
                }
                if allowed_tools.is_empty()
                    || allowed_tools.iter().any(|tool| tool.trim().is_empty())
                    || !allowed_tools.contains(tool)
                {
                    return Err(format!(
                        "resolution.investigation MCP capability {id} must explicitly allow the selected tool"
                    ));
                }
                if supported_fact_keys.iter().any(|key| key.trim().is_empty())
                    || fixed_arguments.keys().any(|key| key.trim().is_empty())
                {
                    return Err(format!(
                        "resolution.investigation MCP capability {id} contains an empty selector/argument key"
                    ));
                }
                validate_non_secret_fixed_arguments(
                    &format!("resolution.investigation.capabilities[{id}].fixed_arguments"),
                    fixed_arguments,
                )?;
                if let Some(argument) = provenance_argument.as_deref()
                    && (argument.trim().is_empty() || fixed_arguments.contains_key(argument))
                {
                    return Err(format!(
                        "resolution.investigation MCP capability {id} provenance_argument is invalid"
                    ));
                }
                let timeout_ms = timeout_ms.unwrap_or(DEFAULT_MCP_RESOLVER_TIMEOUT_MS);
                let max_response_bytes =
                    max_response_bytes.unwrap_or(DEFAULT_MCP_RESOLVER_MAX_RESPONSE_BYTES);
                if timeout_ms == 0 || max_response_bytes == 0 {
                    return Err(format!(
                        "resolution.investigation capability {id} operational limits must be at least 1"
                    ));
                }
                let owner = format!("resolution.investigation.capabilities[{id}].admission");
                let admission = admission
                    .as_ref()
                    .map(|admission| {
                        resolve_evidence_admission_config(
                            admission,
                            MCP_READONLY_V3_RESOLVER_ID,
                            &owner,
                        )
                    })
                    .transpose()?;
                (
                    InvestigationCapability {
                        id: id.into(),
                        adapter: MCP_READONLY_V3_RESOLVER_ID.into(),
                        read_only: true,
                        selection_priority: *selection_priority,
                        supported_fact_keys: supported_fact_keys.clone(),
                    },
                    InvestigationResolverConfig::McpReadonly(Box::new(resolve_mcp_v3_config(
                        McpReadOnlyResolverConfig {
                            server_id: server_id.into(),
                            program: PathBuf::from(program),
                            args: args.clone(),
                            allowed_tools: allowed_tools.clone(),
                            tool: tool.into(),
                            resolver_class: ResolverClass::EvidenceAcquisition,
                            fixed_arguments: fixed_arguments.clone(),
                            provenance_argument: provenance_argument.clone(),
                            source: source.into(),
                            timeout_ms,
                            max_response_bytes,
                        },
                        session_policy.requested_protocol_version.as_deref(),
                        &session_policy.supported_protocol_versions,
                        session_policy.max_tool_list_pages,
                        &format!("resolution.investigation.capabilities[{id}]"),
                    )?)),
                    admission,
                )
            }
        };
        if let Some(admission) = &admission {
            if let Some(existing) = &authority_policy {
                if existing != &admission.authority_policy {
                    return Err(
                        "resolution.investigation capability admission authority policies must match"
                            .into(),
                    );
                }
            } else {
                authority_policy = Some(admission.authority_policy.clone());
            }
        }
        capabilities.push(ResolvedInvestigationCapability {
            descriptor,
            resolver,
            admission,
        });
    }
    Ok(Some(ResolvedInvestigationConfig {
        policy,
        planner_max_tokens,
        capabilities,
    }))
}

fn resolve_trusted_command_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<TrustedCommandVerifierConfig>, String> {
    let Some(configured) = &loaded.config.resolution.trusted_command else {
        return Ok(None);
    };
    if !configured.trusted {
        return Err(
            "resolution.trusted_command.trusted must be true because this adapter can create hard verification receipts"
                .into(),
        );
    }
    let verifier_id = configured.verifier_id.trim();
    let program = configured.program.trim();
    if verifier_id.is_empty() || program.is_empty() {
        return Err("resolution.trusted_command.verifier_id and program must be non-empty".into());
    }
    let timeout_ms = configured
        .timeout_ms
        .unwrap_or(DEFAULT_TRUSTED_COMMAND_TIMEOUT_MS);
    let max_response_bytes = configured
        .max_response_bytes
        .unwrap_or(DEFAULT_TRUSTED_COMMAND_MAX_RESPONSE_BYTES);
    if timeout_ms == 0 || max_response_bytes == 0 {
        return Err(
            "resolution.trusted_command timeout_ms and max_response_bytes must be at least 1"
                .into(),
        );
    }
    Ok(Some(TrustedCommandVerifierConfig {
        verifier_id: verifier_id.into(),
        program: PathBuf::from(program),
        args: configured.args.clone(),
        timeout_ms,
        max_response_bytes,
    }))
}

fn current_unix_seconds() -> Result<i64, String> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch".to_string())?
        .as_secs();
    i64::try_from(seconds).map_err(|_| "system clock exceeds supported Unix timestamp range".into())
}

fn validate_config_scope(scope: &ApplicabilityScope, owner: &str) -> Result<(), String> {
    for (dimension, coverage) in scope {
        if dimension.trim().is_empty() {
            return Err(format!("{owner} has an empty scope dimension"));
        }
        if let ScopeCoverage::Values { values } = coverage {
            if values.is_empty() {
                return Err(format!("{owner} scope dimension {dimension} has no values"));
            }
            if values.iter().any(|value| value.trim().is_empty()) {
                return Err(format!(
                    "{owner} scope dimension {dimension} contains an empty value"
                ));
            }
        }
    }
    Ok(())
}

fn resolve_external_admission_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<ExternalEvidenceAdmissionConfig>, String> {
    let Some(configured) = loaded
        .config
        .resolution
        .external_command
        .as_ref()
        .and_then(|resolver| resolver.admission.as_ref())
    else {
        return Ok(None);
    };
    resolve_evidence_admission_config(
        configured,
        EXTERNAL_COMMAND_RESOLVER_ID,
        "resolution.external_command.admission",
    )
    .map(Some)
}

fn resolve_mcp_admission_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<ExternalEvidenceAdmissionConfig>, String> {
    let Some(configured) = loaded
        .config
        .resolution
        .mcp_readonly
        .as_ref()
        .and_then(|resolver| resolver.admission.as_ref())
    else {
        return Ok(None);
    };
    resolve_evidence_admission_config(
        configured,
        MCP_READONLY_V3_RESOLVER_ID,
        "resolution.mcp_readonly.admission",
    )
    .map(Some)
}

fn resolve_mcp_remote_admission_config(
    loaded: &LoadedCliConfig,
) -> Result<Option<ExternalEvidenceAdmissionConfig>, String> {
    let Some(configured) = loaded
        .config
        .resolution
        .mcp_remote_readonly
        .as_ref()
        .and_then(|resolver| resolver.admission.as_ref())
    else {
        return Ok(None);
    };
    resolve_evidence_admission_config(
        configured,
        MCP_REMOTE_READONLY_RESOLVER_ID,
        "resolution.mcp_remote_readonly.admission",
    )
    .map(Some)
}

fn resolve_evidence_admission_config(
    configured: &ExternalEvidenceAdmissionFileConfig,
    resolver_name: &'static str,
    owner: &str,
) -> Result<ExternalEvidenceAdmissionConfig, String> {
    if configured.authority_ranks.is_empty() {
        return Err(format!("{owner}.authority_ranks must not be empty"));
    }
    if configured.sources.is_empty() {
        return Err(format!("{owner}.sources must not be empty"));
    }
    for class in configured.authority_ranks.keys() {
        if class.trim().is_empty() {
            return Err(format!("{owner}.authority_ranks contains an empty class"));
        }
    }
    if let Some(minimum) = configured.minimum_authority_class.as_deref() {
        if !configured.authority_ranks.contains_key(minimum) {
            return Err(format!(
                "{owner}.minimum_authority_class {minimum:?} is not ranked"
            ));
        }
    }
    if let Some(scope) = &configured.required_scope {
        validate_config_scope(scope, &format!("{owner}.required_scope"))?;
    }

    let mut sources = BTreeMap::new();
    for (source_id, source) in &configured.sources {
        if source_id.trim().is_empty() {
            return Err(format!("{owner}.sources contains an empty source identity"));
        }
        let authority_class = source.authority_class.trim();
        if authority_class.is_empty() {
            return Err(format!(
                "{owner}.sources[{source_id:?}].authority_class must not be empty"
            ));
        }
        if !configured.authority_ranks.contains_key(authority_class) {
            return Err(format!(
                "{owner}.sources[{source_id:?}].authority_class {authority_class:?} is not ranked"
            ));
        }
        if source.max_age_seconds == 0 {
            return Err(format!(
                "{owner}.sources[{source_id:?}].max_age_seconds must be at least 1"
            ));
        }
        if let Some(scope) = &source.scope {
            validate_config_scope(scope, &format!("{owner}.sources[{source_id:?}].scope"))?;
        }
        sources.insert(
            source_id.clone(),
            ExternalEvidenceSourcePolicy {
                authority_class: authority_class.into(),
                max_age_seconds: source.max_age_seconds,
                scope: source.scope.clone(),
            },
        );
    }

    let evaluation_time_unix_seconds = configured
        .evaluation_time_unix_seconds
        .map(Ok)
        .unwrap_or_else(current_unix_seconds)?;
    Ok(ExternalEvidenceAdmissionConfig {
        resolver_name,
        evaluation_time_unix_seconds,
        authority_policy: EvidenceAuthorityPolicy {
            ranks: configured.authority_ranks.clone(),
        },
        minimum_authority_class: configured.minimum_authority_class.clone(),
        required_scope: configured.required_scope.clone(),
        sources,
    })
}

fn stronger_authority_class(
    authority_policy: &EvidenceAuthorityPolicy,
    left: Option<&str>,
    right: Option<&str>,
) -> Result<Option<String>, CliError> {
    let rank = |class: &str| {
        authority_policy.ranks.get(class).copied().ok_or_else(|| {
            CliError::new(
                "configuration",
                format!("external admission authority class {class:?} is not ranked"),
            )
        })
    };
    match (left, right) {
        (None, None) => Ok(None),
        (Some(class), None) | (None, Some(class)) => {
            rank(class)?;
            Ok(Some(class.into()))
        }
        (Some(left), Some(right)) => Ok(Some(if rank(left)? >= rank(right)? {
            left.into()
        } else {
            right.into()
        })),
    }
}

fn prepare_external_resolution_input(
    mut input: HarnessInput,
    admission: &ExternalEvidenceAdmissionPolicy,
) -> Result<HarnessInput, CliError> {
    if !input.authority_policy.ranks.is_empty()
        && input.authority_policy != *admission.authority_policy()
    {
        return Err(CliError::new(
            "configuration",
            "external admission authority policy conflicts with the existing HarnessInput policy",
        ));
    }
    input.authority_policy = admission.authority_policy().clone();

    for proposition in input.hypotheses.clone() {
        if let Some(requirement) = input
            .evidence_requirements
            .iter_mut()
            .find(|requirement| requirement.proposition == proposition)
        {
            if requirement.as_of_unix_seconds.is_none() {
                requirement.as_of_unix_seconds = Some(admission.evaluation_time_unix_seconds());
            }
            if requirement.scope.is_none() {
                requirement.scope = admission.required_scope().cloned();
            }
            requirement.minimum_authority_class = stronger_authority_class(
                &input.authority_policy,
                requirement.minimum_authority_class.as_deref(),
                admission.minimum_authority_class(),
            )?;
        } else {
            input.evidence_requirements.push(EvidenceRequirement {
                proposition,
                as_of_unix_seconds: Some(admission.evaluation_time_unix_seconds()),
                scope: admission.required_scope().cloned(),
                minimum_authority_class: admission.minimum_authority_class().map(str::to_string),
            });
        }
    }
    Ok(input)
}

fn resolve_usage_budget(
    args: &NaturalArgs,
    loaded: &LoadedCliConfig,
) -> Result<usage_budget::UsageBudget, String> {
    let budget = usage_budget::UsageBudget {
        max_model_calls: args.max_model_calls.or(loaded.config.run.max_model_calls),
        max_output_tokens: args
            .max_output_tokens
            .or(loaded.config.run.max_output_tokens),
        max_total_tokens: args.max_total_tokens.or(loaded.config.run.max_total_tokens),
        input_cost_per_million: args
            .input_cost_per_million
            .or(loaded.config.run.input_cost_per_million),
        output_cost_per_million: args
            .output_cost_per_million
            .or(loaded.config.run.output_cost_per_million),
        pricing_source: args
            .pricing_source
            .clone()
            .or_else(|| loaded.config.run.pricing_source.clone()),
    };
    budget.validate()?;
    Ok(budget)
}

fn resolve_run_config(
    has_candidate: bool,
    cli_provider: Option<Provider>,
    cli_model: Option<String>,
    cli_max_tokens: Option<u32>,
    cli_format: Option<OutputFormat>,
    loaded: LoadedCliConfig,
) -> Result<ResolvedRunConfig, String> {
    if has_candidate && cli_provider.is_some() {
        return Err("choose either --candidate or --provider, not both".into());
    }

    if let Some(cli_provider) = cli_provider
        && loaded
            .config
            .run
            .provider
            .is_some_and(|configured| configured != cli_provider)
        && cli_model.is_none()
        && loaded.config.run.model.is_some()
    {
        return Err(
            "--provider overrides the configured provider; supply --model explicitly to avoid reusing a model configured for a different provider"
                .into(),
        );
    }

    let provider = if has_candidate {
        None
    } else {
        cli_provider.or(loaded.config.run.provider)
    };
    let model = cli_model.or(loaded.config.run.model);
    let max_tokens = cli_max_tokens
        .or(loaded.config.run.max_tokens)
        .unwrap_or(DEFAULT_MAX_TOKENS);
    if max_tokens == 0 {
        return Err("--max-tokens / run.max_tokens must be at least 1".into());
    }
    if provider.is_some() && model.as_deref().is_none_or(str::is_empty) {
        return Err(
            "live provider mode requires --model or a non-empty configured run.model".into(),
        );
    }

    Ok(ResolvedRunConfig {
        provider,
        model,
        max_tokens,
        format: cli_format.or(loaded.config.run.format).unwrap_or_default(),
        config_sources: loaded.sources,
    })
}

fn user_config_path() -> Option<PathBuf> {
    if let Some(home) = env::var_os("REASON_HOME") {
        return Some(PathBuf::from(home).join("config.json"));
    }
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("reason").join("config.json"));
    }
    if cfg!(windows)
        && let Some(app_data) = env::var_os("APPDATA")
    {
        return Some(PathBuf::from(app_data).join("reason").join("config.json"));
    }
    env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("reason")
            .join("config.json")
    })
}

fn project_config_path() -> Option<PathBuf> {
    env::current_dir()
        .ok()
        .map(|directory| directory.join(".reason").join("config.json"))
}

fn ensure_single_stdin<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> Result<(), String> {
    let stdin_count = paths.into_iter().filter(|path| is_stdin(path)).count();
    if stdin_count <= 1 {
        Ok(())
    } else {
        Err("only one input source may use '-' (stdin) per command".into())
    }
}

fn is_stdin(path: &Path) -> bool {
    path == Path::new("-")
}

fn read_json<T: DeserializeOwned>(path: &PathBuf) -> Result<T, String> {
    let (bytes, label) = if is_stdin(path) {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|error| format!("<stdin>: {error}"))?;
        (bytes, "<stdin>".to_string())
    } else {
        (
            fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?,
            path.display().to_string(),
        )
    };
    serde_json::from_slice(&bytes).map_err(|error| format!("{label}: {error}"))
}

fn print_product_failure_json(command: &'static str, error: &CliError) -> Result<(), String> {
    print_product_json(command, &ProductFailureOutput::from_error(command, error))
}

fn print_product_json(command: &'static str, result: &impl Serialize) -> Result<(), String> {
    print_json(&CliEnvelope {
        schema_version: CLI_OUTPUT_SCHEMA_VERSION,
        command,
        cli_version: env!("CARGO_PKG_VERSION"),
        contracts: CliContractVersions {
            artifact: REASONING_ARTIFACT_CONTRACT_ID,
            candidate: REASONING_CANDIDATE_CONTRACT_ID,
            config: CLI_CONFIG_CONTRACT_ID,
        },
        result,
    })
}

fn print_json(value: &impl Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|error| error.to_string())?
    );
    Ok(())
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    reason_main()
}

#[cfg(windows)]
fn main() -> ExitCode {
    // Windows uses a smaller default main-thread stack than the other supported
    // platforms. Clap's derived command tree plus the async product entry point
    // can exceed that budget in debug/test builds, so run the unchanged product
    // entry point on an explicitly bounded 8 MiB stack.
    match std::thread::Builder::new()
        .name("reason-main".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(reason_main)
    {
        Ok(thread) => thread.join().unwrap_or(ExitCode::FAILURE),
        Err(error) => {
            eprintln!("failed to start Reason CLI runtime: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod candidate_json_tests {
    use super::*;

    #[test]
    fn mcp_input_required_error_is_typed_actionable_and_secret_free() {
        let transition = McpRemoteInputRequired {
            request_count: 2,
            has_request_state: true,
        };
        let error = mcp_input_required_error("fixture", &transition);
        assert_eq!(error.failure_class, "mcp_input_required");
        assert!(
            error
                .message
                .contains("does not support MCP mid-tool interactive input yet")
        );
        assert!(error.message.contains("did not fabricate or submit input"));
        assert!(
            error
                .message
                .contains("did not admit partial tool output as evidence")
        );
        assert!(error.message.contains("input_requests=2"));
        assert!(error.message.contains("request_state_present=true"));
    }

    #[test]
    fn parses_verbose_natural_progress_flag() {
        let cli = Cli::try_parse_from(["reason", "inspect this", "--verbose"]).unwrap();
        assert!(cli.natural.verbose);
    }

    #[test]
    fn investigation_exact_fact_claim_is_assumed_until_existing_verification_supports_it() {
        let input = HarnessInput {
            task: "determine region".into(),
            evidence: vec![Evidence {
                id: "admitted-1".into(),
                source: "resolver".into(),
                observation: "service.region=us-east-1".into(),
                facts: BTreeMap::from([("service.region".into(), "us-east-1".into())]),
                metadata: EvidenceMetadata::default(),
            }],
            ..HarnessInput::default()
        };
        let fact = HarnessOwnedInvestigationFact {
            proposition: Proposition {
                key: "service.region".into(),
                value: "us-east-1".into(),
            },
            evidence_ids: vec!["admitted-1".into()],
        };
        let mut candidate = ReasoningCandidate::default();
        materialize_harness_owned_investigation_fact(&mut candidate, &fact, 2);
        assert_eq!(candidate.claims.len(), 1);
        assert_eq!(
            candidate.claims[0].id,
            "harness_investigation_admitted_fact_2"
        );
        assert_eq!(
            candidate.claims[0].proposed_state,
            reasoning_harness_core::EpistemicState::Assumed
        );

        let preverified =
            reasoning_harness_core::materialize_candidate(input.clone(), candidate.clone());
        assert_eq!(
            preverified.claims[0].state,
            reasoning_harness_core::EpistemicState::Assumed
        );

        let verified = run_standard_grounding(input, candidate).unwrap();
        let claim = verified
            .artifact
            .claims
            .iter()
            .find(|claim| claim.id == "harness_investigation_admitted_fact_2")
            .unwrap();
        assert_eq!(
            claim.state,
            reasoning_harness_core::EpistemicState::Supported
        );
    }

    #[test]
    fn investigation_exact_fact_materialization_adds_observable_claim_alongside_matching_model_claim()
     {
        let fact = HarnessOwnedInvestigationFact {
            proposition: Proposition {
                key: "service.region".into(),
                value: "us-east-1".into(),
            },
            evidence_ids: vec!["admitted-1".into()],
        };
        let mut candidate = ReasoningCandidate {
            claims: vec![reasoning_harness_core::CandidateClaim {
                id: "model-exact".into(),
                statement: "model restated exact value".into(),
                proposed_state: reasoning_harness_core::EpistemicState::Known,
                proposition: Some(fact.proposition.clone()),
                evidence_ids: vec!["admitted-1".into()],
            }],
            inferences: vec![],
        };

        materialize_harness_owned_investigation_fact(&mut candidate, &fact, 3);

        assert_eq!(candidate.claims.len(), 2);
        assert!(
            candidate
                .claims
                .iter()
                .any(|claim| claim.id == "model-exact")
        );
        let harness_claim = candidate
            .claims
            .iter()
            .find(|claim| claim.id == "harness_investigation_admitted_fact_3")
            .unwrap();
        assert_eq!(harness_claim.proposition.as_ref(), Some(&fact.proposition));
        assert_eq!(
            harness_claim.proposed_state,
            reasoning_harness_core::EpistemicState::Assumed
        );
    }

    #[test]
    fn investigation_exact_fact_materialization_preserves_conflicting_model_claim() {
        let fact = HarnessOwnedInvestigationFact {
            proposition: Proposition {
                key: "service.region".into(),
                value: "us-east-1".into(),
            },
            evidence_ids: vec!["admitted-1".into()],
        };
        let mut candidate = ReasoningCandidate {
            claims: vec![reasoning_harness_core::CandidateClaim {
                id: "model-conflict".into(),
                statement: "region is west".into(),
                proposed_state: reasoning_harness_core::EpistemicState::Known,
                proposition: Some(Proposition {
                    key: "service.region".into(),
                    value: "us-west-2".into(),
                }),
                evidence_ids: vec![],
            }],
            inferences: vec![],
        };

        materialize_harness_owned_investigation_fact(&mut candidate, &fact, 1);

        assert_eq!(candidate.claims.len(), 2);
        assert!(
            candidate
                .claims
                .iter()
                .any(|claim| claim.id == "model-conflict")
        );
        assert!(candidate.claims.iter().any(|claim| {
            claim.id == "harness_investigation_admitted_fact_1"
                && claim.proposition.as_ref() == Some(&fact.proposition)
        }));
    }

    #[tokio::test]
    async fn cancellation_is_typed_operational_failure() {
        let cancellation = progress::CancellationRun::test_instance();
        cancellation.cancel_for_test();
        let error = await_cancellable_operation(
            &cancellation,
            std::future::pending::<Result<(), CliError>>(),
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "cancelled");
        assert!(error.message.contains("no incomplete turn"));
    }

    #[test]
    fn accepts_one_complete_candidate_with_non_json_trailing_text() {
        let text = r#"{"claims":[],"inferences":[]}
<|channel|>done"#;
        let (candidate, normalized) = parse_candidate_json(text).unwrap();
        assert!(candidate.claims.is_empty());
        assert!(normalized);
    }

    #[test]
    fn model_candidate_requires_claims_without_changing_public_defaults() {
        for text in [
            "{}",
            "[[]]",
            "[[],[]]",
            r#"{"inferences":[]}"#,
            r#"{"type":"object","properties":{"claims":{"type":"array"}}}"#,
            r#"{"candidate":{"claims":[]}}"#,
            r#"{"claims":null}"#,
            r#"{"claims":[["c","value","unknown"]]}"#,
            r#"{"claims":[{"id":"c","statement":"value","proposed_state":{"unknown":null}}]}"#,
            r#"{"claims":[{"id":"c","statement":"value","proposed_state":"unknown","proposition":["key","value"]}]}"#,
            r#"{"claims":[],"inferences":[["i",[],"c","fixture"]]}"#,
        ] {
            assert!(parse_candidate_json(text).is_err(), "{text}");
        }
        assert_eq!(
            serde_json::from_str::<ReasoningCandidate>("{}").unwrap(),
            ReasoningCandidate::default()
        );
        let (candidate, normalized) = parse_candidate_json(r#"{"claims":[]}"#).unwrap();
        assert_eq!(candidate, ReasoningCandidate::default());
        assert!(!normalized);
    }

    #[test]
    fn model_candidate_rejects_unknown_nested_fields_without_repair() {
        let valid = serde_json::json!({"claims":[{"id":"c","statement":"unknown value","proposed_state":"unknown","proposition":{"key":"value","value":"4"},"evidence_ids":[]}],"inferences":[{"id":"i","premise_claim_ids":["c"],"conclusion_claim_id":"c","method":"fixture"}]});
        let (parsed, _) = parse_candidate_json(&valid.to_string()).unwrap();
        assert_eq!(parsed, serde_json::from_value(valid.clone()).unwrap());
        for (path, field) in [
            ("", "candidate"),
            ("/claims/0", "evidence_ids'"),
            ("/claims/0", "proposition'"),
            ("/claims/0/proposition", "value'"),
            ("/inferences/0", "premise_claim_ids'"),
        ] {
            let mut wrong = valid.clone();
            wrong
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .insert(field.into(), serde_json::json!([]));
            assert!(parse_candidate_json(&wrong.to_string()).is_err(), "{wrong}");
        }
        assert!(parse_candidate_json(r#"{"claims":[],"claims":[]}"#).is_err());
    }

    #[test]
    fn rejects_multiple_json_candidate_values() {
        let text = r#"{"claims":[],"inferences":[]}
{"claims":[],"inferences":[]}"#;
        assert!(parse_candidate_json(text).is_err());
    }

    #[test]
    fn rejects_incomplete_candidate_json() {
        let text = r#"{"claims":[{"#;
        assert!(parse_candidate_json(text).is_err());
    }

    #[test]
    fn typed_json_decoder_accepts_strict_action_without_normalization() {
        let (action, normalized): (InvestigationActionProposal, _) =
            parse_single_typed_json(r#"{"action":"stop"}"#).unwrap();
        assert!(matches!(
            action.action,
            reasoning_harness_core::InvestigationActionKind::Stop
        ));
        assert!(!normalized);
    }

    #[test]
    fn typed_json_decoder_accepts_one_complete_action_with_non_json_suffix() {
        let text = r#"{"action":"stop"}
<|channel|>done"#;
        let (action, normalized): (InvestigationActionProposal, _) =
            parse_single_typed_json(text).unwrap();
        assert!(matches!(
            action.action,
            reasoning_harness_core::InvestigationActionKind::Stop
        ));
        assert!(normalized);
    }

    #[test]
    fn typed_json_decoder_rejects_second_json_value() {
        let text = r#"{"action":"stop"}
{"action":"stop"}"#;
        assert!(parse_single_typed_json::<InvestigationActionProposal>(text).is_err());
    }

    #[test]
    fn typed_json_decoder_rejects_json_like_trailing_fragment() {
        let text = r#"{"action":"stop"}
{"action":"#;
        assert!(parse_single_typed_json::<InvestigationActionProposal>(text).is_err());
    }

    #[test]
    fn typed_json_decoder_rejects_truncated_or_missing_action() {
        assert!(parse_single_typed_json::<InvestigationActionProposal>(r#"{"action":"#).is_err());
        assert!(parse_single_typed_json::<InvestigationActionProposal>("{}").is_err());
    }

    #[test]
    fn typed_json_decoder_does_not_fill_missing_acquire_identifier() {
        let (action, normalized): (InvestigationActionProposal, _) =
            parse_single_typed_json(r#"{"action":"acquire","target_id":"owner"}"#).unwrap();
        assert!(!normalized);
        assert_eq!(action.target_id.as_deref(), Some("owner"));
        assert_eq!(action.capability_id, None);
    }

    #[test]
    fn local_model_output_diagnostics_are_typed_phase_scoped_and_not_public_by_default() {
        let protocol = || {
            generation_failure(
                "test",
                "test-model",
                Instant::now(),
                ModelError::new(ModelErrorKind::Protocol, "fixture parse failure"),
            )
        };
        let phases = [
            (ModelOutputPhase::InitialCandidate, "initial_candidate"),
            (
                ModelOutputPhase::CandidateRegeneration,
                "candidate_regeneration",
            ),
            (ModelOutputPhase::InvestigationPlan, "investigation_plan"),
            (
                ModelOutputPhase::InvestigationIntent,
                "investigation_intent",
            ),
            (
                ModelOutputPhase::InvestigationAction,
                "investigation_action",
            ),
            (ModelOutputPhase::FinalRender, "final_render"),
        ];
        let clean = protocol().at_model_output_phase(ModelOutputPhase::InitialCandidate);
        assert!(
            serde_json::to_value(&clean)
                .unwrap()
                .get("model_output_diagnostic")
                .is_none()
        );
        for (phase, expected) in phases {
            let marked = protocol()
                .local_output_decode()
                .at_model_output_phase(phase);
            assert_eq!(marked.model_output_diagnostic.unwrap().phase, phase);
            let value = serde_json::to_value(&marked).unwrap();
            assert_eq!(
                value["model_output_diagnostic"]["origin"],
                "local_model_output_decode"
            );
            assert_eq!(value["model_output_diagnostic"]["phase"], expected);
            assert!(value.get("local_model_output_decode").is_none());
        }
    }

    #[test]
    fn model_output_diagnostics_reject_provider_and_operational_failures() {
        for kind in [ModelErrorKind::Protocol, ModelErrorKind::RateLimit] {
            let unmarked = generation_failure(
                "test",
                "test-model",
                Instant::now(),
                ModelError::new(kind, "provider failure"),
            )
            .at_model_output_phase(ModelOutputPhase::InvestigationPlan);
            assert!(unmarked.model_output_diagnostic.is_none());
        }
        let mut later_failure = generation_failure(
            "test",
            "test-model",
            Instant::now(),
            ModelError::new(ModelErrorKind::Protocol, "local invalid JSON"),
        )
        .local_output_decode()
        .at_model_output_phase(ModelOutputPhase::InvestigationPlan);
        later_failure.failure_class = "usage_budget_unmeasurable";
        later_failure.clear_model_output_diagnostic();
        assert!(later_failure.model_output_diagnostic.is_none());
        assert!(!later_failure.local_model_output_decode);
        assert!(
            serde_json::to_value(&later_failure)
                .unwrap()
                .get("model_output_diagnostic")
                .is_none()
        );
    }

    #[tokio::test]
    async fn parsed_model_body_failure_is_diagnostic_only_after_fallback_and_phase_binding() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response(r#"{"targets":"bad"}"#, 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"targets":"still-bad"}"#, 1),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), None).unwrap();
        let unscoped = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(unscoped.failure_class, "protocol");
        assert_eq!(unscoped.provider_attempts, 2);
        assert!(unscoped.model_output_diagnostic.is_none());
        let scoped = unscoped.at_model_output_phase(ModelOutputPhase::InvestigationPlan);
        assert_eq!(
            scoped.model_output_diagnostic.unwrap().phase,
            ModelOutputPhase::InvestigationPlan
        );
    }

    #[tokio::test]
    async fn candidate_and_final_render_failures_require_own_phase_after_actual_decode() {
        let candidate_adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response(r#"{"claims":"not-an-array"}"#, 9, 3),
            metered_response("{", 12, 4),
        ]);
        let candidate_failure = generate_with_adapter(
            &candidate_adapter,
            "test",
            "test-model",
            &HarnessInput::default(),
            128,
            None,
        )
        .await
        .unwrap_err();
        assert_eq!(candidate_failure.failure_class, "protocol");
        assert_eq!(candidate_failure.provider_attempts, 2);
        assert_eq!(
            candidate_failure.usage.as_ref().unwrap().total_tokens,
            Some(28)
        );
        assert!(candidate_failure.model_output_diagnostic.is_none());
        assert_eq!(
            candidate_failure
                .at_model_output_phase(ModelOutputPhase::InitialCandidate)
                .model_output_diagnostic
                .unwrap()
                .phase,
            ModelOutputPhase::InitialCandidate,
        );

        let rendering_adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 3, 2),
            metered_response("{", 6, 1),
        ]);
        let artifact = ReasoningArtifact::default();
        let rendering_failure = render_final_with_adapter(
            &rendering_adapter,
            FinalRenderCall {
                provider: "test",
                requested_model: "test-model",
                task: "test",
                artifact: &artifact,
                verdict: Verdict::Unknown,
                max_tokens: 128,
                seed: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(rendering_failure.failure_class, "protocol");
        assert_eq!(rendering_failure.provider_attempts, 2);
        assert_eq!(
            rendering_failure.usage.as_ref().unwrap().total_tokens,
            Some(12)
        );
        assert_eq!(
            rendering_failure
                .at_model_output_phase(ModelOutputPhase::FinalRender)
                .model_output_diagnostic
                .unwrap()
                .phase,
            ModelOutputPhase::FinalRender,
        );
    }

    #[tokio::test]
    async fn provider_failure_during_second_attempt_never_inherits_first_decode_failure() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 3, 2),
            Err(
                ModelError::new(ModelErrorKind::RateLimit, "provider HTTP 429")
                    .with_provider_attempts(1),
            ),
        ]);
        let failure = generate_with_adapter(
            &adapter,
            "test",
            "test-model",
            &HarnessInput::default(),
            128,
            None,
        )
        .await
        .unwrap_err()
        .at_model_output_phase(ModelOutputPhase::InitialCandidate);
        assert_eq!(failure.failure_class, "rate_limit");
        assert_eq!(failure.provider_attempts, 2);
        assert!(failure.model_output_diagnostic.is_none());
        assert!(failure.usage.is_none());
    }

    #[tokio::test]
    async fn budget_denial_after_bad_first_body_never_becomes_model_output_invalid() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([metered_response(
            r#"{"targets":"bad"}"#,
            10,
            15,
        )]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), None).unwrap();
        let error = run_structured_json_call_budgeted::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
            usage_budget::GenerationLimits {
                output: Some(10),
                total: None,
            },
        )
        .await
        .unwrap_err()
        .at_model_output_phase(ModelOutputPhase::InvestigationPlan);
        assert_eq!(error.failure_class, "usage_budget_exceeded");
        assert!(error.model_output_diagnostic.is_none());
        assert_eq!(adapter.requests.lock().unwrap().len(), 1);
        assert_eq!(error.provider_attempts, 1);
        assert_eq!(error.usage.as_ref().unwrap().total_tokens, Some(25));
    }

    #[tokio::test]
    async fn independent_diagnostic_phases_survive_real_investigation_failure_paths() {
        // The model adapter returns HTTP-success fixtures. Both invalid responses
        // must fail strict decoding after the one existing fallback.
        for (phase, replies, expected_calls) in [
            ("investigation_plan", vec!["{", "{"], 2),
            ("investigation_intent", vec![COVERAGE_PLAN, "{", "{"], 3),
            (
                "investigation_action",
                vec![
                    COVERAGE_PLAN,
                    r#"{"action":"continue","target_id":"not-a-target"}"#,
                    "{",
                    "{",
                ],
                4,
            ),
            (
                "candidate_regeneration",
                vec![
                    COVERAGE_PLAN,
                    r#"{"action":"continue","target_id":"left"}"#,
                    "{",
                    "{",
                ],
                4,
            ),
        ] {
            let (input, candidate, config) = coverage_fixture(false, false);
            let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
            let adapter = StructuredCapabilityFallbackAdapter::with_responses(
                replies.iter().map(|text| metered_response(text, 2, 3)),
            );
            let calls = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let mut usage = usage_budget::UsageTracker::new(Default::default(), None).unwrap();
            let run = run_natural_investigation(NaturalInvestigationCall {
                safety_profile: AnswerSafetyProfile::VerifiedTargetV1,
                task: &input.task.clone(),
                input,
                candidate,
                initial_outcome,
                generator: &generator,
                trace: None,
                config: &config,
                model: "test-model",
                max_tokens: 512,
                seed: None,
                usage: &mut usage,
                progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
                cancellation: &SubprocessCancellation::default(),
                seed_coverage: None,
                failure_context: &Arc::default(),
            })
            .await
            .unwrap();
            let json = serde_json::to_value(&run.observation).unwrap();
            assert_eq!(
                json["generation_failure"]["model_output_diagnostic"],
                serde_json::json!({
                    "origin": "local_model_output_decode",
                    "phase": phase
                }),
                "{phase}"
            );
            assert_eq!(json["generation_failure"]["failure_class"], "protocol");
            assert_eq!(json["generation_failure"]["provider_attempts"], 2);
            assert_eq!(json["generation_failure"]["usage"]["total_tokens"], 10);
            assert_eq!(calls.lock().unwrap().len(), expected_calls, "{phase}");
            assert_eq!(
                usage.report().run.provider_attempts,
                expected_calls as u64,
                "{phase}"
            );
            assert_eq!(
                run.observation
                    .telemetry
                    .as_ref()
                    .and_then(|t| t.stop_reason),
                if phase == "investigation_plan" {
                    None
                } else {
                    Some(InvestigationStopReason::OperationalTerminal)
                }
            );
        }
    }

    #[tokio::test]
    async fn independent_initial_candidate_diagnostic_reaches_product_failure_envelope() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 2, 3),
            metered_response("{", 2, 3),
        ]);
        let error = execute_natural_inner(
            NaturalArgs {
                task: Some("fixture initial candidate".into()),
                provider: Some(Provider::Google),
                model: Some("test-model".into()),
                no_config: true,
                format: Some(OutputFormat::Json),
                ..Default::default()
            },
            None,
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await
        .unwrap_err();
        let json = serde_json::to_value(ProductFailureOutput::from_error("ask", &error)).unwrap();
        assert_eq!(json["failure"]["failure_class"], "protocol");
        assert_eq!(
            json["failure"]["model_output_diagnostic"],
            serde_json::json!({
                "origin": "local_model_output_decode",
                "phase": "initial_candidate"
            })
        );
    }

    #[tokio::test]
    async fn independent_final_render_diagnostic_survives_canonical_fallback() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response(r#"{"claims":[],"inferences":[]}"#, 2, 3),
            metered_response("{", 2, 3),
            metered_response("{", 2, 3),
        ]);
        let output = execute_natural_inner(
            NaturalArgs {
                task: Some("fixture final render".into()),
                provider: Some(Provider::Google),
                model: Some("test-model".into()),
                no_config: true,
                format: Some(OutputFormat::Json),
                ..Default::default()
            },
            None,
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await
        .unwrap();
        let json = serde_json::to_value(&output).unwrap();
        assert_eq!(
            json["rendering_failure"]["model_output_diagnostic"],
            serde_json::json!({
                "origin": "local_model_output_decode",
                "phase": "final_render"
            })
        );
        assert_eq!(json["rendering_failure"]["provider_attempts"], 2);
        assert_eq!(json["rendering_failure"]["usage"]["total_tokens"], 10);
        assert_eq!(json["usage"]["run"]["provider_attempts"], 3);
        assert!(
            !json["exposed_text"]["renderer_text_exposed"]
                .as_bool()
                .unwrap()
        );
    }

    #[tokio::test]
    async fn independent_unknown_usage_and_budget_override_local_diagnostic() {
        for (usage, budget, expected) in [
            (
                ModelUsage::default(),
                usage_budget::UsageBudget {
                    max_total_tokens: Some(100),
                    ..Default::default()
                },
                "usage_budget_unmeasurable",
            ),
            (
                ModelUsage {
                    input_tokens: Some(12),
                    output_tokens: Some(13),
                    total_tokens: Some(25),
                },
                usage_budget::UsageBudget {
                    max_total_tokens: Some(20),
                    ..Default::default()
                },
                "usage_budget_exceeded",
            ),
        ] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                Ok(reasoning_harness_core::ModelResponse {
                    text: "{".into(),
                    model: "test-model".into(),
                    usage: usage.clone(),
                    provider_attempts: 1,
                    finish_reason: Some("stop".into()),
                }),
                Ok(reasoning_harness_core::ModelResponse {
                    text: "{".into(),
                    model: "test-model".into(),
                    usage: usage.clone(),
                    provider_attempts: 1,
                    finish_reason: Some("stop".into()),
                }),
            ]);
            let failure = generate_with_adapter(
                &adapter,
                "test",
                "test-model",
                &HarnessInput::default(),
                128,
                None,
            )
            .await
            .unwrap_err()
            .at_model_output_phase(ModelOutputPhase::InitialCandidate);
            assert!(failure.model_output_diagnostic.is_some());
            let mut tracker = usage_budget::UsageTracker::new(budget, None).unwrap();
            let accounting = tracker.record_failure(&failure).unwrap_err();
            assert_eq!(accounting.failure_class, expected);
            let json =
                serde_json::to_value(ProductFailureOutput::from_error("ask", &accounting)).unwrap();
            assert!(json["failure"].get("model_output_diagnostic").is_none());
        }
    }

    #[tokio::test]
    async fn independent_provider_errors_never_become_model_body_failures() {
        for (kind, expected) in [
            (ModelErrorKind::Credentials, "credentials"),
            (ModelErrorKind::Transport, "transport"),
            (ModelErrorKind::RateLimit, "rate_limit"),
            (ModelErrorKind::Timeout, "timeout"),
            (ModelErrorKind::Protocol, "protocol"),
            (ModelErrorKind::ProviderUnavailable, "provider_unavailable"),
        ] {
            for after_parse_error in [false, true] {
                let mut responses = Vec::new();
                if after_parse_error {
                    responses.push(metered_response("{", 2, 3));
                }
                responses.push(Err(ModelError::new(
                    kind,
                    "provider-side error, not local JSON",
                )
                .with_provider_attempts(1)));
                let adapter = StructuredCapabilityFallbackAdapter::with_responses(responses);
                let failure = generate_with_adapter(
                    &adapter,
                    "test",
                    "test-model",
                    &HarnessInput::default(),
                    128,
                    None,
                )
                .await
                .unwrap_err()
                .at_model_output_phase(ModelOutputPhase::InitialCandidate);
                assert_eq!(failure.failure_class, expected);
                assert!(failure.model_output_diagnostic.is_none());
                assert_eq!(
                    failure.provider_attempts,
                    if after_parse_error { 2 } else { 1 }
                );
                assert_eq!(
                    adapter.requests.lock().unwrap().len(),
                    if after_parse_error { 2 } else { 1 }
                );
                let value = serde_json::to_value(&failure).unwrap();
                assert!(value.get("model_output_diagnostic").is_none());
                if after_parse_error {
                    assert!(failure.usage.is_none());
                }
            }
        }
    }

    #[tokio::test]
    async fn independent_recovered_fallback_does_not_pollute_success_json() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 2, 3),
            metered_response(r#"{"claims":[],"inferences":[]}"#, 4, 5),
            metered_response(
                r#"{"text":"No verified answer.","factual_claims":[]}"#,
                6,
                7,
            ),
        ]);
        let requests = adapter.requests.clone();
        let output = execute_natural_inner(
            NaturalArgs {
                task: Some("fixture recovered candidate".into()),
                provider: Some(Provider::Google),
                model: Some("test-model".into()),
                no_config: true,
                format: Some(OutputFormat::Json),
                ..Default::default()
            },
            None,
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await
        .unwrap();
        let json = serde_json::to_value(&output).unwrap();
        assert!(json.get("rendering_failure").is_none());
        assert!(json.get("model_output_diagnostic").is_none());
        assert_eq!(json["generation"]["provider_attempts"], 2);
        assert_eq!(json["generation"]["usage"]["total_tokens"], 14);
        assert_eq!(json["usage"]["run"]["provider_attempts"], 3);
        assert_eq!(json["usage"]["run"]["total_tokens"], 27);
        assert_eq!(requests.lock().unwrap().len(), 3);
    }

    #[test]
    fn product_failure_envelope_is_machine_readable() {
        let value = serde_json::to_value(CliEnvelope {
            schema_version: CLI_OUTPUT_SCHEMA_VERSION,
            command: "run",
            cli_version: env!("CARGO_PKG_VERSION"),
            contracts: CliContractVersions {
                artifact: REASONING_ARTIFACT_CONTRACT_ID,
                candidate: REASONING_CANDIDATE_CONTRACT_ID,
                config: CLI_CONFIG_CONTRACT_ID,
            },
            result: ProductFailureOutput {
                status: "failed",
                failure: ProductFailure {
                    failure_class: "input",
                    message: "bad input".into(),
                    model_output_diagnostic: None,
                },
                remediation: product_remediation("run", "input"),
                partial_diagnostics: None,
            },
        })
        .unwrap();
        assert_eq!(value["command"], "run");
        assert_eq!(value["result"]["status"], "failed");
        assert_eq!(value["result"]["failure"]["failure_class"], "input");
        assert_eq!(
            value["result"]["remediation"]["task_execution"],
            "not_started"
        );
        assert_eq!(value["result"]["remediation"]["result_trust"], "no_result");
        assert_eq!(
            value["result"]["remediation"]["next_command"],
            "reason help"
        );
    }

    #[test]
    fn remediation_catalog_covers_phase4_required_failure_families() {
        let cases = [
            ("ask", "credentials", "reason auth status"),
            ("ask", "model_unlisted", "reason models"),
            (
                "ask",
                "network_tls_certificate",
                "reason doctor --live-check",
            ),
            ("ask", "rate_limit", "reason doctor --live-check"),
            ("ask", "protocol", "reason doctor --live-check"),
            ("config", "configuration", "reason config sources"),
            ("trust", "project_trust", "reason trust status"),
            ("mcp", "mcp_configuration", "reason mcp list"),
            ("mcp", "mcp_negotiation", "reason mcp list"),
            ("session", "session_invalid", "reason session list"),
            ("update", "release_integrity", "reason update --check"),
            ("update", "rollback_required", "reason update --check"),
        ];
        for (command, class, next) in cases {
            let remediation = product_remediation(command, class);
            assert!(!remediation.what_failed.is_empty(), "{class}");
            assert!(!remediation.task_execution.is_empty(), "{class}");
            assert!(!remediation.result_trust.is_empty(), "{class}");
            assert_eq!(remediation.next_command, next, "{class}");
        }
    }

    #[test]
    fn natural_output_contract_is_versioned() {
        assert_eq!(NATURAL_OUTPUT_CONTRACT_ID, "reason-natural-output-v4");
        assert_eq!(EXPOSED_TEXT_POLICY_ID, "harness-canonical-exposed-text-v1");
        let exposed = serde_json::to_value(NaturalExposedTextObservation {
            policy_id: EXPOSED_TEXT_POLICY_ID,
            renderer_text_exposed: false,
        })
        .unwrap();
        assert_eq!(exposed["policy_id"], EXPOSED_TEXT_POLICY_ID);
        assert_eq!(exposed["renderer_text_exposed"], false);

        let initial = HarnessOutcome {
            verdict: Verdict::Unknown,
            artifact: ReasoningArtifact {
                task: "initial".into(),
                ..Default::default()
            },
        };
        let final_outcome = HarnessOutcome {
            verdict: Verdict::Accept,
            artifact: ReasoningArtifact {
                task: "post-investigation-final".into(),
                ..Default::default()
            },
        };
        let output = NaturalOutput {
            output_contract: NATURAL_OUTPUT_CONTRACT_ID,
            task: "test".into(),
            configuration: RunConfigurationObservation {
                mode: "natural_language_provider",
                provider: Some("mistral"),
                model: Some("test-model".into()),
                max_tokens: Some(64),
                resolver_adapter: Some(INVESTIGATION_RUNTIME_ID),
                resolver_admission: None,
                trusted_verifier: None,
                output_format: OutputFormat::Json,
                config_sources: vec![],
            },
            safety_runtime: AnswerSafetyProfile::VerifiedTargetV1.identity(),
            safety_observations: vec![],
            context: NaturalContextObservation {
                files: vec![],
                stdin_context_bytes: 0,
                trusted_facts: 0,
                hypotheses: 0,
                resolver_facts: 0,
            },
            candidate: ReasoningCandidate::default(),
            generation: GenerationObservation {
                provider: "mistral",
                model: "test-model".into(),
                usage: ModelUsage::default(),
                latency_ms: 0,
                provider_attempts: 1,
                cost_usd: None,
            },
            usage: usage_budget::UsageTracker::new(usage_budget::UsageBudget::default(), None)
                .unwrap()
                .report(),
            initial_outcome: initial,
            final_outcome,
            resolution_rounds: vec![],
            investigation: None,
            answer_context: None,
            acquisition_coverage: None,
            answer_context_config: None,
            finalization: FinalizationResult {
                status: FinalizationStatus::Unresolved,
                text: None,
                factual_claims: 0,
                covered_claims: 0,
                factual_claim_coverage: 1.0,
                uncovered_propositions: vec![],
            },
            exposed_text: NaturalExposedTextObservation {
                policy_id: EXPOSED_TEXT_POLICY_ID,
                renderer_text_exposed: false,
            },
            rendering: vec![],
            rendering_failure: None,
        };
        assert_eq!(
            natural_final_artifact(&output).task,
            "post-investigation-final"
        );
        assert_eq!(natural_output_final_verdict(&output), Verdict::Accept);
        let serialized = serde_json::to_value(&output).unwrap();
        assert_eq!(serialized["output_contract"], NATURAL_OUTPUT_CONTRACT_ID);
        assert_eq!(serialized["final_outcome"]["verdict"], "accept");
        assert_eq!(
            serialized["final_outcome"]["artifact"]["task"],
            "post-investigation-final"
        );
        assert!(serialized.get("diagnostic_trace").is_none());
    }

    #[test]
    fn product_json_envelope_has_stable_contract_ids() {
        let value = serde_json::to_value(CliEnvelope {
            schema_version: CLI_OUTPUT_SCHEMA_VERSION,
            command: "verify",
            cli_version: env!("CARGO_PKG_VERSION"),
            contracts: CliContractVersions {
                artifact: REASONING_ARTIFACT_CONTRACT_ID,
                candidate: REASONING_CANDIDATE_CONTRACT_ID,
                config: CLI_CONFIG_CONTRACT_ID,
            },
            result: VerifyOutput {
                valid: true,
                diagnostics: &[],
            },
        })
        .unwrap();
        assert_eq!(value["schema_version"], CLI_OUTPUT_SCHEMA_VERSION);
        assert_eq!(value["command"], "verify");
        assert_eq!(
            value["contracts"]["artifact"],
            REASONING_ARTIFACT_CONTRACT_ID
        );
        assert_eq!(
            value["contracts"]["candidate"],
            REASONING_CANDIDATE_CONTRACT_ID
        );
        assert_eq!(value["contracts"]["config"], CLI_CONFIG_CONTRACT_ID);
        assert_eq!(value["result"]["valid"], true);
    }

    #[test]
    fn stdin_source_is_limited_to_one_per_command() {
        let stdin = PathBuf::from("-");
        let file = PathBuf::from("input.json");
        assert!(ensure_single_stdin([&stdin, &file]).is_ok());
        assert!(ensure_single_stdin([&stdin, &stdin]).is_err());
    }

    #[test]
    fn parses_schema_product_command() {
        let cli = Cli::try_parse_from(["reason", "schema", "artifact"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Schema {
                kind: SchemaKind::Artifact
            })
        ));
    }

    #[test]
    fn config_merge_is_fieldwise_and_higher_precedence_wins() {
        let mut base = CliFileConfig {
            schema_version: CLI_CONFIG_CONTRACT_ID.into(),
            run: RunFileConfig {
                provider: Some(Provider::Mistral),
                model: Some("base-model".into()),
                max_tokens: Some(128),
                format: None,
                ..Default::default()
            },
            resolution: ResolutionFileConfig::default(),
            answer_context: None,
        };
        merge_cli_config(
            &mut base,
            CliFileConfig {
                schema_version: CLI_CONFIG_CONTRACT_ID.into(),
                run: RunFileConfig {
                    provider: None,
                    model: Some("override-model".into()),
                    max_tokens: None,
                    format: Some(OutputFormat::Json),
                    ..Default::default()
                },
                resolution: ResolutionFileConfig {
                    external_command: Some(ExternalCommandResolverFileConfig {
                        program: "resolver-bin".into(),
                        args: vec!["--mode".into(), "safe".into()],
                        timeout_ms: None,
                        max_response_bytes: None,
                        admission: None,
                    }),
                    mcp_readonly: None,
                    mcp_remote_readonly: None,
                    trusted_command: None,
                    investigation: None,
                },
                answer_context: None,
            },
        );
        assert_eq!(base.run.provider, Some(Provider::Mistral));
        assert_eq!(base.run.model.as_deref(), Some("override-model"));
        assert_eq!(base.run.max_tokens, Some(128));
        assert_eq!(base.run.format, Some(OutputFormat::Json));
        let external = base.resolution.external_command.as_ref().unwrap();
        assert_eq!(external.program, "resolver-bin");
        assert_eq!(external.args, vec!["--mode", "safe"]);
    }

    fn coverage_fixture(
        overlap: bool,
        initial_known: bool,
    ) -> (
        HarnessInput,
        ReasoningCandidate,
        ResolvedInvestigationConfig,
    ) {
        let keys = ["left.value", "right.value"];
        let sources = ["fixture:left", "fixture:right"];
        let caps = (0..2)
            .map(|i| {
                let raw = AcquiredEvidence {
                    id: format!("e{i}"),
                    source: sources[i].into(),
                    observation: format!("{}={i}", keys[i]),
                    facts: BTreeMap::from([(keys[i].into(), i.to_string())]),
                    acquisition_metadata: reasoning_harness_core::AcquiredEvidenceMetadata {
                        observed_at_unix_seconds: Some(1000),
                        retrieved_at_unix_seconds: Some(1000),
                        claimed_authority_class: Some("primary".into()),
                        ..Default::default()
                    },
                };
                ResolvedInvestigationCapability {
                    descriptor: InvestigationCapability {
                        id: format!("cap{i}"),
                        adapter: "investigation_fixture".into(),
                        read_only: true,
                        selection_priority: None,
                        supported_fact_keys: if overlap {
                            keys.iter().map(|k| k.to_string()).collect()
                        } else {
                            BTreeSet::from([keys[i].into()])
                        },
                    },
                    resolver: InvestigationResolverConfig::Fixture(Ok(vec![raw])),
                    admission: Some(ExternalEvidenceAdmissionConfig {
                        resolver_name: "investigation_fixture",
                        evaluation_time_unix_seconds: 1000,
                        authority_policy: EvidenceAuthorityPolicy {
                            ranks: BTreeMap::from([("primary".into(), 20)]),
                        },
                        minimum_authority_class: Some("primary".into()),
                        required_scope: None,
                        sources: BTreeMap::from([(
                            sources[i].into(),
                            ExternalEvidenceSourcePolicy {
                                authority_class: "primary".into(),
                                max_age_seconds: 60,
                                scope: None,
                            },
                        )]),
                    }),
                }
            })
            .collect();
        let mut input = HarnessInput {
            task: "Compare left and right".into(),
            ..Default::default()
        };
        let candidate = if initial_known {
            input.evidence.push(Evidence { id: "initial-left".into(), source: sources[0].into(), observation: "left.value=0".into(), facts: BTreeMap::from([("left.value".into(), "0".into())]), metadata: serde_json::from_value(serde_json::json!({"provenance_class":"primary","temporal":{"effective_from_unix_seconds":1000,"effective_until_unix_seconds":1060}})).unwrap() });
            ReasoningCandidate {
                claims: vec![reasoning_harness_core::CandidateClaim {
                    id: "left".into(),
                    statement: "left.value=0".into(),
                    proposed_state: reasoning_harness_core::EpistemicState::Assumed,
                    proposition: Some(Proposition {
                        key: "left.value".into(),
                        value: "0".into(),
                    }),
                    evidence_ids: vec!["initial-left".into()],
                }],
                ..Default::default()
            }
        } else {
            ReasoningCandidate {
                claims: vec![reasoning_harness_core::CandidateClaim {
                    id: "unbound".into(),
                    statement: "Comparison not yet established".into(),
                    proposed_state: reasoning_harness_core::EpistemicState::Assumed,
                    proposition: None,
                    evidence_ids: vec![],
                }],
                ..Default::default()
            }
        };
        (
            input,
            candidate,
            ResolvedInvestigationConfig {
                policy: InvestigationPolicy::default(),
                planner_max_tokens: 256,
                capabilities: caps,
            },
        )
    }

    async fn scripted_coverage_run(
        overlap: bool,
        initial_known: bool,
        action_limit: usize,
        response_texts: &[&str],
    ) -> NaturalInvestigationRun {
        let (input, candidate, mut config) = coverage_fixture(overlap, initial_known);
        config.policy.max_actions = action_limit;
        let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
        assert_eq!(
            initial_outcome.verdict == Verdict::Accept,
            initial_known,
            "{initial_outcome:#?}"
        );
        let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
            StructuredCapabilityFallbackAdapter::with_responses(
                response_texts
                    .iter()
                    .map(|s| StructuredCapabilityFallbackAdapter::response(s, 1)),
            ),
        )));
        let mut usage =
            usage_budget::UsageTracker::new(usage_budget::UsageBudget::default(), None).unwrap();
        run_natural_investigation(NaturalInvestigationCall {
            safety_profile: AnswerSafetyProfile::VerifiedTargetV1,
            task: &input.task.clone(),
            input,
            candidate,
            initial_outcome,
            generator: &generator,
            trace: None,
            config: &config,
            model: "test-model",
            max_tokens: 512,
            seed: None,
            usage: &mut usage,
            progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
            cancellation: &SubprocessCancellation::default(),
            seed_coverage: None,
            failure_context: &Arc::default(),
        })
        .await
        .unwrap()
    }

    const COVERAGE_PLAN: &str = r#"{"targets":[{"id":"left","question":"Explain left","expected_fact_key":"left.value"},{"id":"right","question":"Explain right","expected_fact_key":"right.value"}]}"#;

    async fn execute_coverage_render(
        run: &NaturalInvestigationRun,
        ledger: acquisition_coverage::Ledger,
        targets: Vec<Proposition>,
        selected: Vec<reasoning_harness_core::FinalAnswerClaim>,
    ) -> NaturalOutput {
        let input = input_from_artifact(&run.outcome.artifact);
        let rendered = FinalAnswerCandidate {
            text: "model omitted a verified facet".into(),
            factual_claims: selected,
        };
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response(
                &serde_json::to_string(&run.candidate).unwrap(),
                1,
            ),
            StructuredCapabilityFallbackAdapter::response(
                &serde_json::to_string(&rendered).unwrap(),
                1,
            ),
        ]);
        execute_natural_inner(
            NaturalArgs {
                task: Some(input.task.clone()),
                provider: Some(Provider::Google),
                model: Some("test-model".into()),
                no_config: true,
                format: Some(OutputFormat::Json),
                ..Default::default()
            },
            Some(NaturalExecutionSeed {
                input,
                new_evidence_prefix: "coverage-render".into(),
                finalization_targets: targets,
                candidate_materialization_targets: vec![],
                answer_context: None,
                acquisition_coverage: Some(ledger),
            }),
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn coverage_recovery_preserves_existing_and_explicit_verified_facets() {
        let run = scripted_coverage_run(
            false,
            false,
            4,
            &[
                COVERAGE_PLAN,
                r#"{"action":"continue","target_id":"left"}"#,
                r#"{"claims":[],"inferences":[]}"#,
                r#"{"claims":[],"inferences":[]}"#,
            ],
        )
        .await;
        let all = canonical_verified_target_answer(
            &run.outcome.artifact,
            run.outcome.verdict,
            &run.finalization_targets,
        )
        .unwrap();
        let mut ledger = run.coverage.clone();
        ledger.targets.retain(|o| o.target.id == "right");
        let left = all
            .factual_claims
            .iter()
            .find(|c| c.proposition.key == "left.value")
            .unwrap()
            .clone();
        let right = all
            .factual_claims
            .iter()
            .find(|c| c.proposition.key == "right.value")
            .unwrap()
            .clone();
        for (explicit, selected, expected_count) in [
            (vec![], left.clone(), 2),
            (run.finalization_targets.clone(), left, 2),
            (run.finalization_targets.clone(), right.clone(), 2),
            (vec![], right, 1),
        ] {
            let output =
                execute_coverage_render(&run, ledger.clone(), explicit, vec![selected]).await;
            assert_eq!(
                output.finalization.status,
                FinalizationStatus::GroundedAnswer
            );
            assert_eq!(output.finalization.factual_claims, expected_count);
            let selected = &output.acquisition_coverage.unwrap().selected_claims;
            assert_eq!(
                selected.iter().any(|c| c.proposition.key == "left.value"),
                expected_count == 2
            );
            assert!(selected.iter().any(|c| c.proposition.key == "right.value"));
        }
    }

    #[tokio::test]
    async fn session_rejects_joint_binding_and_display_forgery_against_actual_acquisition() {
        for keyless in [false, true] {
            let plan = if keyless {
                r#"{"targets":[{"id":"left","question":"Explain left"},{"id":"right","question":"Independently acquire right"}]}"#
            } else {
                r#"{"targets":[{"id":"left","question":"Explain left","expected_fact_key":"left.value"},{"id":"right","question":"Independently acquire right","expected_fact_key":"left.value"}]}"#
            };
            let run = scripted_coverage_run(
                false,
                false,
                1,
                &[
                    plan,
                    if keyless {
                        r#"{"action":"acquire","target_id":"left","capability_id":"cap0"}"#
                    } else {
                        r#"{"action":"continue","target_id":"left"}"#
                    },
                    r#"{"claims":[],"inferences":[]}"#,
                ],
            )
            .await;
            assert!(!run.coverage.complete(&run.outcome.artifact));
            let selected = canonical_verified_target_answer(
                &run.outcome.artifact,
                run.outcome.verdict,
                &run.finalization_targets,
            )
            .unwrap()
            .factual_claims;
            let mut output = execute_coverage_render(
                &run,
                run.coverage.clone(),
                run.finalization_targets.clone(),
                selected,
            )
            .await;
            output.resolution_rounds = run.resolution_rounds;
            let mut thread = ReasoningThread::new("binding-forgery-control").unwrap();
            thread
                .record_task("task-event", "task", output.task.clone())
                .unwrap();
            let mut session = SessionFile {
                schema_version: SESSION_CONTRACT_ID.into(),
                runtime: session_runtime_from_output(&output, AnswerSafetyProfileArg::Current)
                    .unwrap(),
                thread,
                turns: vec![],
            };
            record_natural_turn(&mut session, &output, None).unwrap();
            let path = synthetic_session_path("joint-binding-forgery");
            save_session_file(&path, &session, true).unwrap();
            let mut changed = load_session_file(&path).unwrap();
            let view = changed.turns[0].acquisition_coverage.as_mut().unwrap();
            view.ledger.targets[1].bindings = view.ledger.targets[0].bindings.clone();
            let artifact = changed.thread.checkpoints[0]
                .snapshot
                .artifact
                .as_ref()
                .unwrap();
            let (display, forged_view) = acquisition_coverage::compose(
                &view.ledger,
                artifact,
                &view.selected_claims,
                view.base_finalization.clone(),
                view.stop_reason,
            )
            .unwrap();
            assert!(
                forged_view.plan_answer_complete,
                "the forged view is internally consistent"
            );
            changed.turns[0].finalization = display;
            changed.turns[0].acquisition_coverage = Some(forged_view);
            assert_eq!(
                changed.thread, session.thread,
                "core history stays unchanged"
            );
            assert_eq!(
                changed.runtime.acquisition_plan,
                session.runtime.acquisition_plan
            );
            fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
            let error = load_session_file(&path).unwrap_err();
            assert!(
                error.message.contains("actual checkpoint admissions"),
                "{}",
                error.message
            );
            fs::remove_file(path).unwrap();
        }
    }

    #[tokio::test]
    async fn acquisition_budget_and_cancellation_keep_partial_ledger_without_an_answer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct PlanThenPending(Arc<AtomicUsize>);
        impl ModelAdapter for PlanThenPending {
            fn generate<'a>(
                &'a self,
                _: ModelRequest,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<reasoning_harness_core::ModelResponse, ModelError>,
                        > + Send
                        + 'a,
                >,
            > {
                let call = self.0.fetch_add(1, Ordering::SeqCst);
                Box::pin(async move {
                    let text = match call {
                        0 => COVERAGE_PLAN,
                        1 => r#"{"action":"continue","target_id":"left"}"#,
                        _ => return std::future::pending().await,
                    };
                    Ok(reasoning_harness_core::ModelResponse {
                        text: text.into(),
                        model: "test-model".into(),
                        usage: ModelUsage {
                            input_tokens: Some(10),
                            output_tokens: Some(10),
                            total_tokens: Some(20),
                        },
                        provider_attempts: 1,
                        finish_reason: Some("stop".into()),
                    })
                })
            }
        }
        for cancel in [false, true] {
            let (input, candidate, config) = coverage_fixture(false, false);
            let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
            let context = run_diagnostics::SharedRunDiagnostics::default();
            let cancellation = progress::CancellationRun::test_instance();
            let calls = Arc::new(AtomicUsize::new(0));
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(PlanThenPending(
                calls.clone(),
            ))));
            let path = synthetic_session_path(if cancel {
                "cancel-coverage"
            } else {
                "budget-coverage"
            });
            let operation = async {
                let mut trace = DiagnosticTraceRecorder::new("test", "test-model", None);
                trace.preserve_on_exit(path.clone(), context.clone());
                let mut usage = usage_budget::UsageTracker::new(
                    usage_budget::UsageBudget {
                        max_model_calls: (!cancel).then_some(2),
                        ..Default::default()
                    },
                    None,
                )
                .unwrap();
                usage.preserve_on_exit(context.clone());
                run_natural_investigation(NaturalInvestigationCall {
                    safety_profile: AnswerSafetyProfile::VerifiedTargetV1,
                    task: &input.task.clone(),
                    input,
                    candidate,
                    initial_outcome,
                    generator: &generator,
                    trace: Some(&mut trace),
                    config: &config,
                    model: "test-model",
                    max_tokens: 512,
                    seed: None,
                    usage: &mut usage,
                    progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
                    cancellation: &cancellation.subprocess_token(),
                    seed_coverage: None,
                    failure_context: &context,
                })
                .await
            };
            let error = if cancel {
                let cancel_task = async {
                    tokio::time::timeout(std::time::Duration::from_secs(5), async {
                        while calls.load(Ordering::SeqCst) < 3 {
                            tokio::task::yield_now().await;
                        }
                    })
                    .await
                    .unwrap();
                    cancellation.cancel_for_test();
                };
                let (result, ()) = tokio::join!(
                    await_cancellable_operation(&cancellation, operation),
                    cancel_task
                );
                result.unwrap_err()
            } else {
                operation.await.unwrap_err()
            };
            assert_eq!(
                error.failure_class,
                if cancel {
                    "cancelled"
                } else {
                    "usage_budget_exceeded"
                }
            );
            assert_eq!(calls.load(Ordering::SeqCst), if cancel { 3 } else { 2 });
            let partial = context
                .lock()
                .unwrap()
                .partial(error.failure_class)
                .unwrap();
            assert!(!partial.complete);
            assert_eq!(partial.usage_is_lower_bound, cancel);
            let snapshot = partial.acquisition_coverage.as_ref().unwrap();
            assert_eq!(snapshot.ledger.targets.len(), 2);
            assert_eq!(snapshot.ledger.targets[0].bindings.len(), 1);
            assert!(snapshot.ledger.targets[1].bindings.is_empty());
            assert_eq!(
                snapshot.targets[1].disposition,
                acquisition_coverage::Disposition::NotAcquired
            );
            let mut error = error;
            error.partial_diagnostics = Some(partial);
            let envelope =
                serde_json::to_value(ProductFailureOutput::from_error("ask", &error)).unwrap();
            assert_eq!(envelope["status"], "failed");
            assert!(envelope.get("final_outcome").is_none());
            let trace: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(trace["completion_status"], "partial");
            assert!(
                trace["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e["kind"] == "acquisition_coverage_progress")
            );
            assert!(
                !trace["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e["kind"] == "acquisition_coverage")
            );
            fs::remove_file(path).unwrap();
        }
    }

    #[tokio::test]
    async fn issue658_captured_regeneration_preserves_last_render_call() {
        for (captured, safety_profile, limit, reserve) in [
            (true, AnswerSafetyProfile::VerifiedTargetV1, Some(3), true),
            (true, AnswerSafetyProfile::VerifiedTargetV1, Some(4), false),
            (true, AnswerSafetyProfile::VerifiedTargetV1, None, false),
            (false, AnswerSafetyProfile::VerifiedTargetV1, Some(3), false),
            (true, AnswerSafetyProfile::D3SufficiencyV2, Some(3), false),
        ] {
            let (input, candidate, mut config) = coverage_fixture(false, true);
            if captured {
                for cap in &mut config.capabilities {
                    cap.descriptor.adapter = "investigation_captured_evidence_v1".into();
                }
            }
            let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                metered_response(COVERAGE_PLAN, 10, 5),
                metered_response(r#"{"action":"continue","target_id":"right"}"#, 10, 5),
                metered_response(
                    if reserve {
                        r#"{"text":"fixture render","factual_claims":[{"proposition":{"key":"left.value","value":"0"},"mode":"grounded"},{"proposition":{"key":"right.value","value":"1"},"mode":"grounded"}]}"#
                    } else {
                        r#"{"claims":[],"inferences":[]}"#
                    },
                    10,
                    5,
                ),
            ]);
            let requests = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let mut usage = usage_budget::UsageTracker::new(
                usage_budget::UsageBudget {
                    max_model_calls: limit,
                    ..Default::default()
                },
                None,
            )
            .unwrap();
            let run = run_natural_investigation(NaturalInvestigationCall {
                safety_profile,
                task: &input.task.clone(),
                input,
                candidate,
                initial_outcome,
                generator: &generator,
                trace: None,
                config: &config,
                model: "test-model",
                max_tokens: 512,
                seed: None,
                usage: &mut usage,
                progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
                cancellation: &SubprocessCancellation::default(),
                seed_coverage: None,
                failure_context: &Arc::default(),
            })
            .await
            .unwrap();
            assert_eq!(run.outcome.verdict, Verdict::Accept);
            assert!(run.coverage.complete(&run.outcome.artifact), "{run:#?}");
            assert_eq!(run.finalization_targets.len(), 2);
            assert_eq!(
                run.observation.telemetry.as_ref().unwrap().stop_reason,
                Some(InvestigationStopReason::Resolved)
            );
            let expected = if reserve { 2 } else { 3 };
            assert_eq!(usage.report().run.model_calls, expected);
            assert_eq!(requests.lock().unwrap().len(), expected as usize);
            assert_eq!(
                run.observation.candidate_regenerations.len(),
                usize::from(!reserve)
            );
            if reserve {
                assert_eq!(usage.remaining_model_calls(), Some(1));
                assert!(usage.cap_next_model_tokens(128).is_ok());
                let answer = canonical_verified_target_answer(
                    &run.outcome.artifact,
                    run.outcome.verdict,
                    &run.finalization_targets,
                )
                .unwrap();
                let baseline = finalize_answer(
                    &run.outcome.artifact,
                    run.outcome.verdict,
                    answer.clone(),
                    FinalizationPolicy::default(),
                );
                // Dispatch the actual final-render path with the reserved slot.
                let (rendered, generation) = generator
                    .render_final_traced(
                        FinalRenderCall {
                            provider: generator.provider_label(),
                            requested_model: "test-model",
                            task: &run.outcome.artifact.task,
                            artifact: &run.outcome.artifact,
                            verdict: run.outcome.verdict,
                            max_tokens: usage.cap_next_model_tokens(128).unwrap(),
                            seed: None,
                        },
                        DiagnosticTraceCall {
                            limits: usage.generation_limits(),
                            recorder: None,
                            phase: DiagnosticPhase::new("final_render", Some(1)),
                        },
                    )
                    .await
                    .unwrap();
                usage.record_generation(&generation).unwrap();
                assert_eq!(rendered.factual_claims, answer.factual_claims);
                let (result, observations) = apply_natural_answer_safety(NaturalAnswerSafetyCall {
                    profile: safety_profile,
                    generator: &generator,
                    model: "test-model",
                    artifact: &run.outcome.artifact,
                    rendered: &answer,
                    baseline: baseline.clone(),
                    max_tokens: 128,
                    seed: None,
                    render_round: 1,
                    usage: &mut usage,
                    trace: None,
                })
                .await
                .unwrap();
                assert_eq!(result, baseline);
                assert_eq!(observations.len(), 2);
                assert!(
                    observations
                        .iter()
                        .all(|o| o.observation.trusted_verification_short_circuit)
                );
                assert_eq!(usage.report().run.model_calls, 3);
                assert_eq!(requests.lock().unwrap().len(), 3);
            }
        }
    }

    #[tokio::test]
    async fn captured_decode_failure_preserves_verified_fact_and_continues() {
        for usage_known in [true, false] {
            let (input, candidate, mut config) = coverage_fixture(false, false);
            for cap in &mut config.capabilities {
                cap.descriptor.adapter = "investigation_captured_evidence_v1".into();
            }
            let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
            let response = |text: &str, finish: &str| {
                let mut r =
                    StructuredCapabilityFallbackAdapter::response_with_finish(text, 1, finish)
                        .unwrap();
                if usage_known {
                    r.usage = ModelUsage {
                        input_tokens: Some(10),
                        output_tokens: Some(5),
                        total_tokens: Some(15),
                    };
                }
                Ok(r)
            };
            let mut responses = vec![
                response(COVERAGE_PLAN, "stop"),
                response(r#"{"action":"continue","target_id":"left"}"#, "stop"),
                response(r#"{"claims":["#, "length"),
                response(r#"{"claims":["#, "length"),
            ];
            if usage_known {
                responses.push(response(r#"{"claims":[],"inferences":[]}"#, "stop"));
            }
            let adapter = StructuredCapabilityFallbackAdapter::with_responses(responses);
            let requests = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let mut usage = usage_budget::UsageTracker::new(Default::default(), None).unwrap();
            let run = run_natural_investigation(NaturalInvestigationCall {
                safety_profile: AnswerSafetyProfile::VerifiedTargetV1,
                task: &input.task.clone(),
                input,
                candidate,
                initial_outcome,
                generator: &generator,
                trace: None,
                config: &config,
                model: "test-model",
                max_tokens: 512,
                seed: None,
                usage: &mut usage,
                progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
                cancellation: &SubprocessCancellation::default(),
                seed_coverage: None,
                failure_context: &Arc::default(),
            })
            .await
            .unwrap();
            if usage_known {
                assert_eq!(run.resolution_rounds.len(), 2);
                assert!(run.coverage.complete(&run.outcome.artifact), "{run:#?}");
                assert_eq!(run.finalization_targets.len(), 2);
                assert_eq!(
                    run.observation
                        .recovered_candidate_regeneration_failures
                        .len(),
                    1
                );
                assert!(run.observation.generation_failure.is_none());
                assert_eq!(requests.lock().unwrap().len(), 5);
            } else {
                assert_eq!(run.resolution_rounds.len(), 1);
                assert_eq!(
                    run.observation.telemetry.as_ref().unwrap().stop_reason,
                    Some(InvestigationStopReason::OperationalTerminal)
                );
                assert!(
                    run.observation
                        .recovered_candidate_regeneration_failures
                        .is_empty()
                );
                assert!(run.observation.generation_failure.is_some());
                assert_eq!(requests.lock().unwrap().len(), 4);
            }
        }
    }

    #[tokio::test]
    async fn investigation_finishes_both_planned_facets_after_first_candidate_accepts() {
        let run = scripted_coverage_run(
            false,
            false,
            4,
            &[
                COVERAGE_PLAN,
                r#"{"action":"continue","target_id":"left"}"#,
                r#"{"claims":[],"inferences":[]}"#,
                r#"{"claims":[],"inferences":[]}"#,
            ],
        )
        .await;
        assert_eq!(run.resolution_rounds.len(), 2);
        assert!(run.resolution_rounds.iter().all(|r| r.attempts.len() == 1));
        assert_eq!(run.outcome.verdict, Verdict::Accept, "{run:#?}");
        assert!(run.coverage.complete(&run.outcome.artifact));
        assert_eq!(run.finalization_targets.len(), 2);
        assert_eq!(
            run.observation.telemetry.unwrap().stop_reason,
            Some(InvestigationStopReason::Resolved)
        );
    }

    #[tokio::test]
    async fn accepted_initial_candidate_still_acquires_missing_planned_facet() {
        let run = scripted_coverage_run(
            false,
            true,
            4,
            &[
                COVERAGE_PLAN,
                r#"{"action":"continue","target_id":"right"}"#,
                r#"{"claims":[],"inferences":[]}"#,
            ],
        )
        .await;
        assert_eq!(run.resolution_rounds.len(), 1);
        assert_eq!(run.resolution_rounds[0].initial_verdict, Verdict::Accept);
        assert_eq!(run.resolution_rounds[0].attempts.len(), 1);
        assert!(run.coverage.complete(&run.outcome.artifact));
    }

    #[tokio::test]
    async fn planner_stop_and_action_budget_keep_missing_targets_without_extra_acquisition() {
        let stopped = scripted_coverage_run(
            true,
            false,
            4,
            &[
                COVERAGE_PLAN,
                r#"{"action":"acquire","target_id":"left","capability_id":"cap0"}"#,
                r#"{"claims":[],"inferences":[]}"#,
                r#"{"action":"stop"}"#,
            ],
        )
        .await;
        let limited = scripted_coverage_run(
            false,
            false,
            1,
            &[
                COVERAGE_PLAN,
                r#"{"action":"continue","target_id":"left"}"#,
                r#"{"claims":[],"inferences":[]}"#,
            ],
        )
        .await;
        for (run, reason) in [
            (stopped, InvestigationStopReason::PlannerStop),
            (limited, InvestigationStopReason::ActionBudget),
        ] {
            assert_eq!(run.resolution_rounds.len(), 1);
            assert_eq!(run.outcome.verdict, Verdict::Accept);
            assert!(!run.coverage.complete(&run.outcome.artifact));
            assert_eq!(
                run.observation.telemetry.as_ref().unwrap().stop_reason,
                Some(reason)
            );
            let candidate = canonical_verified_target_answer(
                &run.outcome.artifact,
                run.outcome.verdict,
                &run.finalization_targets,
            )
            .unwrap();
            let hard = finalize_answer(
                &run.outcome.artifact,
                run.outcome.verdict,
                candidate.clone(),
                FinalizationPolicy::default(),
            );
            let (display, view) = acquisition_coverage::compose(
                &run.coverage,
                &run.outcome.artifact,
                &candidate.factual_claims,
                hard,
                Some(reason),
            )
            .unwrap();
            assert_eq!(display.status, FinalizationStatus::QualifiedPartialAnswer);
            assert!(!view.plan_answer_complete);
            assert!(display.text.unwrap().contains("right.value"));
        }

        for fail_resolver in [true, false] {
            let (input, candidate, mut config) = coverage_fixture(false, false);
            if fail_resolver {
                config.capabilities[0].resolver =
                    InvestigationResolverConfig::Fixture(Err(ResolutionAdapterError {
                        kind: reasoning_harness_core::ResolutionAdapterErrorKind::Transport,
                        cost: ResolutionCost {
                            calls: 1,
                            ..Default::default()
                        },
                    }));
            }
            let mut responses = vec![
                StructuredCapabilityFallbackAdapter::response(COVERAGE_PLAN, 1),
                StructuredCapabilityFallbackAdapter::response(
                    r#"{"action":"continue","target_id":"left"}"#,
                    1,
                ),
            ];
            if !fail_resolver {
                responses.push(Err(ModelError::new(
                    ModelErrorKind::Quota,
                    "fixture regeneration quota failure",
                )
                .with_provider_attempts(1)));
            }
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                StructuredCapabilityFallbackAdapter::with_responses(responses),
            )));
            let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
            let mut usage = usage_budget::UsageTracker::new(Default::default(), None).unwrap();
            let run = run_natural_investigation(NaturalInvestigationCall {
                safety_profile: AnswerSafetyProfile::VerifiedTargetV1,
                task: &input.task.clone(),
                input,
                candidate,
                initial_outcome,
                generator: &generator,
                trace: None,
                config: &config,
                model: "test-model",
                max_tokens: 512,
                seed: None,
                usage: &mut usage,
                progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
                cancellation: &SubprocessCancellation::default(),
                seed_coverage: None,
                failure_context: &Arc::default(),
            })
            .await
            .unwrap();
            assert_eq!(
                run.resolution_rounds.len(),
                1,
                "operational failure stops further acquisition"
            );
            assert_eq!(
                run.observation.telemetry.unwrap().stop_reason,
                Some(InvestigationStopReason::OperationalTerminal)
            );
            assert!(!run.coverage.complete(&run.outcome.artifact));
            if !fail_resolver {
                assert_eq!(
                    run.observation
                        .generation_failure
                        .as_ref()
                        .unwrap()
                        .failure_class,
                    "quota"
                );
                let round = &run.resolution_rounds[0];
                let admitted = &round.attempts[0].admitted_evidence_ids;
                assert_eq!(admitted.len(), 1);
                assert!(
                    admitted.iter().all(|id| run
                        .outcome
                        .artifact
                        .evidence
                        .iter()
                        .any(|e| &e.id == id)),
                    "regeneration failure retains actual admitted evidence"
                );
                assert_eq!(run.outcome.artifact, round.final_artifact);
            }
        }
    }

    async fn source_context_execution_fixture(
        acquisition_coverage: Option<acquisition_coverage::Ledger>,
    ) -> NaturalOutput {
        let (mut config, artifact, selected, _) = answer_context::test_fixture();
        // Runtime/session controls use a registry fixed before acquisition,
        // including a same-proposition source that this turn never acquired.
        let mut pending_source = config.sources[0].clone();
        pending_source.evidence_id = "not-acquired-source".into();
        pending_source.source_id = "pending-manual".into();
        config.sources.push(pending_source);
        let candidate = ReasoningCandidate {
            claims: artifact
                .claims
                .iter()
                .map(|c| reasoning_harness_core::CandidateClaim {
                    id: c.id.clone(),
                    statement: "UNTRUSTED GENERATED STATEMENT".into(),
                    proposed_state: c.state,
                    proposition: c.proposition.clone(),
                    evidence_ids: c.evidence_ids.clone(),
                })
                .collect(),
            ..Default::default()
        };
        let rendered = FinalAnswerCandidate {
            text: "UNTRUSTED RENDERED SHORTCUT".into(),
            factual_claims: selected.clone(),
        };
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response(
                &serde_json::to_string(&candidate).unwrap(),
                1,
            ),
            StructuredCapabilityFallbackAdapter::response(
                &serde_json::to_string(&rendered).unwrap(),
                1,
            ),
        ]);
        let input = input_from_artifact(&artifact);
        execute_natural_inner(
            NaturalArgs {
                task: Some(artifact.task.clone()),
                provider: Some(Provider::Mistral),
                model: Some("test-model".into()),
                no_config: true,
                pinned_answer_context: Some(Some(config.clone())),
                format: Some(OutputFormat::Json),
                ..Default::default()
            },
            Some(NaturalExecutionSeed {
                input,
                new_evidence_prefix: "test-turn".into(),
                finalization_targets: vec![selected[0].proposition.clone()],
                candidate_materialization_targets: vec![],
                answer_context: None,
                acquisition_coverage,
            }),
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn natural_execution_preserves_bound_context_through_current_safety_json_and_session() {
        let output = source_context_execution_fixture(None).await;
        assert_eq!(output.output_contract, answer_context::OUTPUT_ID);
        assert_eq!(output.exposed_text.policy_id, answer_context::POLICY_ID);
        assert_eq!(output.usage.run.model_calls, 2);
        assert!(
            output
                .safety_observations
                .iter()
                .all(|o| o.observation.trusted_verification_short_circuit)
        );
        assert!(
            output
                .finalization
                .text
                .as_ref()
                .unwrap()
                .contains("条件Xの場合だけ")
        );
        assert!(
            !output
                .finalization
                .text
                .as_ref()
                .unwrap()
                .contains("UNTRUSTED")
        );
        let human = human_presentation::from_output(&output).render_for_test();
        assert!(human.contains(output.finalization.text.as_ref().unwrap()));
        let json = serde_json::to_value(&output).unwrap();
        assert_eq!(
            json["answer_context"]["citations"][0]["source_id"],
            "manual"
        );

        let runtime =
            session_runtime_from_output(&output, AnswerSafetyProfileArg::Current).unwrap();
        let mut thread = ReasoningThread::new("source-context-test").unwrap();
        thread
            .record_task("context-task-event", "context-task", output.task.clone())
            .unwrap();
        let mut session = SessionFile {
            schema_version: SESSION_CONTRACT_ID.into(),
            runtime,
            thread,
            turns: vec![],
        };
        record_natural_turn(&mut session, &output, None).unwrap();
        validate_session_runtime(&session).unwrap();
        let path = synthetic_session_path("source-context");
        save_session_file(&path, &session, true).unwrap();
        let loaded = load_session_file(&path).unwrap();
        let inspected =
            session_operation_output("inspect", &loaded, None, Some(output.finalization.clone()))
                .unwrap();
        assert_eq!(inspected.finalization, Some(output.finalization.clone()));
        assert_eq!(inspected.answer_context, output.answer_context);
        let mut tampered = loaded.clone();
        tampered.turns[0].answer_context.as_mut().unwrap().citations[0]
            .quote
            .push_str(" forged");
        assert!(validate_session_runtime(&tampered).is_err());
        // A self-consistent display cannot promote a valid core checkpoint that
        // actually records Reject. This checks the session path, not just View equality.
        let mut rejected = loaded.clone();
        rejected.thread = ReasoningThread::new("source-context-reject").unwrap();
        rejected
            .thread
            .record_task("reject-task", "task", output.task.clone())
            .unwrap();
        rejected
            .thread
            .record_candidate(
                "reject-candidate",
                "candidate",
                None,
                output.candidate.clone(),
            )
            .unwrap();
        rejected
            .thread
            .record_accepted_artifact(
                "reject-artifact",
                output.final_outcome.artifact.clone(),
                Verdict::Reject,
            )
            .unwrap();
        let checkpoint = rejected.turns[0].checkpoint_id.clone();
        rejected
            .thread
            .create_checkpoint("reject-checkpoint", checkpoint.clone())
            .unwrap();
        rejected
            .thread
            .interrupt("reject-interrupt", checkpoint)
            .unwrap();
        validate_thread(&rejected.thread).unwrap();
        let error = validate_session_runtime(&rejected).unwrap_err();
        assert!(error.message.contains("checkpoint verdict"));
        fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn acquisition_coverage_composes_with_sources_and_survives_session_fork_and_validation() {
        use reasoning_harness_core::{InvestigationTarget, InvestigationTargetOrigin};
        let (_, _, selected, _) = answer_context::test_fixture();
        let ledger = acquisition_coverage::Ledger::new(vec![
            InvestigationTarget {
                id: "verified".into(),
                question: "Explain the rule".into(),
                expected_fact_key: Some(selected[0].proposition.key.clone()),
                origin: InvestigationTargetOrigin::ModelProposedUntrusted,
            },
            InvestigationTarget {
                id: "missing".into(),
                question: "Compare the other rule".into(),
                expected_fact_key: Some("other.rule".into()),
                origin: InvestigationTargetOrigin::ModelProposedUntrusted,
            },
        ])
        .unwrap();
        let output = source_context_execution_fixture(Some(ledger)).await;
        assert_eq!(output.output_contract, acquisition_coverage::OUTPUT_ID);
        assert_eq!(
            output.exposed_text.policy_id,
            acquisition_coverage::SOURCED_POLICY_ID
        );
        let text = output.finalization.text.as_ref().unwrap();
        assert!(text.contains("other.rule") && text.contains("条件Xの場合だけ"));
        let human = human_presentation::from_output(&output).render_for_test();
        assert!(human.contains(text));
        assert!(
            !output
                .acquisition_coverage
                .as_ref()
                .unwrap()
                .plan_answer_complete
        );
        let mut thread = ReasoningThread::new("combined-coverage-test").unwrap();
        thread
            .record_task("combined-task", "combined-task-id", output.task.clone())
            .unwrap();
        let mut session = SessionFile {
            schema_version: SESSION_CONTRACT_ID.into(),
            runtime: session_runtime_from_output(&output, AnswerSafetyProfileArg::Current).unwrap(),
            thread,
            turns: vec![],
        };
        record_natural_turn(&mut session, &output, None).unwrap();
        validate_session_runtime(&session).unwrap();
        let path = synthetic_session_path("combined-source-coverage");
        save_session_file(&path, &session, true).unwrap();
        let loaded = load_session_file(&path).unwrap();
        let inspected =
            session_operation_output("inspect", &loaded, None, Some(output.finalization.clone()))
                .unwrap();
        assert_eq!(inspected.acquisition_coverage, output.acquisition_coverage);
        for mutation in 0..3 {
            let mut changed = loaded.clone();
            let view = changed.turns[0].acquisition_coverage.as_mut().unwrap();
            match mutation {
                0 => view.plan_answer_complete = true,
                1 => {
                    view.ledger.targets.pop();
                }
                _ => view.selected_claims.clear(),
            }
            assert!(
                validate_session_runtime(&changed).is_err(),
                "mutation={mutation}"
            );
        }
        let fork = SessionFile {
            schema_version: SESSION_CONTRACT_ID.into(),
            runtime: loaded.runtime.clone(),
            thread: loaded
                .thread
                .fork_from_checkpoint(
                    &loaded.turns[0].checkpoint_id,
                    "coverage-child",
                    "fork-event",
                )
                .unwrap(),
            turns: vec![],
        };
        validate_session_runtime(&fork).unwrap();
        assert_eq!(
            session_acquisition_ledger(&fork).unwrap(),
            loaded.turns[0]
                .acquisition_coverage
                .as_ref()
                .map(|v| v.ledger.clone())
        );
        fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn resumed_context_registry_cannot_be_replaced_before_provider_start() {
        let (original, _, _, _) = answer_context::test_fixture();
        let replacement = answer_context::Config {
            schema_version: answer_context::CONFIG_ID.into(),
            sources: vec![],
            unresolved_inputs: BTreeSet::from(["other.input".into()]),
        };
        let path = synthetic_session_path("replacement-context-config");
        fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({
                "schema_version": CLI_CONFIG_CONTRACT_ID,
                "answer_context": replacement
            }))
            .unwrap(),
        )
        .unwrap();
        // A new policy must not be added to an old unconfigured session either.
        for (pinned, seeded) in [
            (Some(original.clone()), None),
            (Some(original.clone()), Some(original)),
            (None, None),
        ] {
            let error = execute_natural_inner(
                NaturalArgs {
                    task: Some("continue".into()),
                    config: Some(path.clone()),
                    pinned_answer_context: Some(pinned),
                    ..Default::default()
                },
                seeded.map(|answer_context| NaturalExecutionSeed {
                    input: HarnessInput {
                        task: "continue".into(),
                        ..Default::default()
                    },
                    new_evidence_prefix: "explicit-resume".into(),
                    finalization_targets: vec![],
                    candidate_materialization_targets: vec![],
                    answer_context: Some(answer_context),
                    acquisition_coverage: None,
                }),
                SubprocessCancellation::default(),
                Arc::default(),
                |_, _| panic!("provider must not start after a source-context policy substitution"),
            )
            .await
            .unwrap_err();
            assert_eq!(error.failure_class, "session_incompatible");
        }
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn recorded_candidate_ignores_configured_live_provider() {
        let resolved = resolve_run_config(
            true,
            None,
            None,
            None,
            Some(OutputFormat::Json),
            LoadedCliConfig {
                config: CliFileConfig {
                    schema_version: CLI_CONFIG_CONTRACT_ID.into(),
                    run: RunFileConfig {
                        provider: Some(Provider::Google),
                        model: Some("gemini-test".into()),
                        max_tokens: Some(256),
                        format: None,
                        ..Default::default()
                    },
                    resolution: ResolutionFileConfig::default(),
                    answer_context: None,
                },
                sources: vec!["user"],
            },
        )
        .unwrap();
        assert_eq!(resolved.provider, None);
        assert_eq!(resolved.format, OutputFormat::Json);
        assert_eq!(resolved.config_sources, vec!["user"]);
    }

    #[test]
    fn config_schema_accepts_usage_budget_fields_without_secret_surface() {
        let config: CliFileConfig = serde_json::from_str(
            r#"{
              "schema_version":"reason-config-v1",
              "run":{
                "max_model_calls":5,
                "max_output_tokens":2048,
                "max_total_tokens":8192,
                "input_cost_per_million":0.5,
                "output_cost_per_million":1.5,
                "pricing_source":"operator-sheet"
              }
            }"#,
        )
        .unwrap();
        assert_eq!(config.run.max_model_calls, Some(5));
        assert_eq!(config.run.max_output_tokens, Some(2048));
        assert_eq!(config.run.max_total_tokens, Some(8192));
        assert_eq!(config.run.pricing_source.as_deref(), Some("operator-sheet"));
    }

    #[test]
    fn usage_budget_config_is_fieldwise_and_requires_pricing_provenance() {
        let args = NaturalArgs {
            max_model_calls: Some(3),
            ..Default::default()
        };
        let loaded = LoadedCliConfig {
            config: CliFileConfig {
                schema_version: CLI_CONFIG_CONTRACT_ID.into(),
                run: RunFileConfig {
                    max_model_calls: Some(9),
                    max_output_tokens: Some(500),
                    input_cost_per_million: Some(1.0),
                    output_cost_per_million: Some(2.0),
                    pricing_source: Some("operator-sheet".into()),
                    ..Default::default()
                },
                resolution: ResolutionFileConfig::default(),
                answer_context: None,
            },
            sources: vec!["user"],
        };
        let budget = resolve_usage_budget(&args, &loaded).unwrap();
        assert_eq!(budget.max_model_calls, Some(3));
        assert_eq!(budget.max_output_tokens, Some(500));
        assert_eq!(budget.pricing_source.as_deref(), Some("operator-sheet"));

        let invalid = NaturalArgs {
            input_cost_per_million: Some(1.0),
            output_cost_per_million: Some(2.0),
            ..Default::default()
        };
        assert!(resolve_usage_budget(&invalid, &LoadedCliConfig::default()).is_err());
    }

    #[test]
    fn live_provider_requires_explicit_or_configured_model() {
        let error = resolve_run_config(
            false,
            Some(Provider::Google),
            None,
            None,
            None,
            LoadedCliConfig::default(),
        )
        .unwrap_err();
        assert!(error.contains("requires --model"));
    }

    #[test]
    fn provider_override_requires_model_when_config_provider_changes() {
        let error = resolve_run_config(
            false,
            Some(Provider::Google),
            None,
            None,
            None,
            LoadedCliConfig {
                config: CliFileConfig {
                    schema_version: CLI_CONFIG_CONTRACT_ID.into(),
                    run: RunFileConfig {
                        provider: Some(Provider::Mistral),
                        model: Some("ministral-8b-latest".into()),
                        max_tokens: None,
                        format: None,
                        ..Default::default()
                    },
                    resolution: ResolutionFileConfig::default(),
                    answer_context: None,
                },
                sources: vec!["project"],
            },
        )
        .unwrap_err();
        assert!(error.contains("supply --model explicitly"));
    }

    #[test]
    fn mcp_readonly_config_requires_explicit_read_only_allowlist_and_class() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"inventory",
            "program":"mcp-server",
            "args":["--stdio"],
            "allowed_tools":["lookup_item"],
            "tool":"lookup_item",
            "read_only":true,
            "resolver_class":"evidence_acquisition",
            "fixed_arguments":{"board":"primary"},
            "provenance_argument":"reason_provenance",
            "source":"mcp:inventory:lookup_item",
            "timeout_ms":500,
            "max_response_bytes":8192
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec!["explicit"],
        };
        let config = resolve_mcp_readonly_config(&loaded).unwrap().unwrap();
        assert_eq!(config.base.server_id, "inventory");
        assert_eq!(config.base.tool, "lookup_item");
        assert_eq!(
            config.base.allowed_tools,
            BTreeSet::from(["lookup_item".into()])
        );
        assert_eq!(
            config.base.resolver_class,
            ResolverClass::EvidenceAcquisition
        );
        assert_eq!(config.base.timeout_ms, 500);
        assert_eq!(config.base.max_response_bytes, 8192);
        assert_eq!(config.base.source, "mcp:inventory:lookup_item");
        assert_eq!(config.requested_protocol_version, MCP_PROTOCOL_VERSION);
        assert!(
            config
                .supported_protocol_versions
                .contains(MCP_PROTOCOL_VERSION)
        );
        assert!(
            config
                .supported_protocol_versions
                .contains(MCP_READONLY_V3_DOWNLEVEL_PROTOCOL_VERSION)
        );
        assert!(config.require_read_only_hint);
    }

    #[test]
    fn mcp_readonly_v3_protocol_policy_is_harness_bounded() {
        let unknown = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "supported_protocol_versions":["2099-01-01"]
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(unknown).unwrap(),
            sources: vec![],
        };
        assert!(resolve_mcp_readonly_config(&loaded).is_err());

        let missing_requested = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "requested_protocol_version":"2026-07-28",
            "supported_protocol_versions":["2025-11-25"]
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(missing_requested).unwrap(),
            sources: vec![],
        };
        assert!(resolve_mcp_readonly_config(&loaded).is_err());

        let bad_pages = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "max_tool_list_pages":0
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(bad_pages).unwrap(),
            sources: vec![],
        };
        assert!(resolve_mcp_readonly_config(&loaded).is_err());
    }

    #[test]
    fn mcp_readonly_config_fails_closed_on_write_intent_unlisted_tool_or_secret_field() {
        for text in [
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_readonly":{"server_id":"s","program":"p","allowed_tools":["read"],"tool":"read","read_only":false,"resolver_class":"evidence_acquisition","source":"mcp:s:read"}}}"#,
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_readonly":{"server_id":"s","program":"p","allowed_tools":["other"],"tool":"read","read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read"}}}"#,
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_readonly":{"server_id":"s","program":"p","allowed_tools":["read"],"tool":"read","read_only":true,"resolver_class":"human_review","source":"mcp:s:read"}}}"#,
        ] {
            let loaded = LoadedCliConfig {
                config: serde_json::from_str(text).unwrap(),
                sources: vec![],
            };
            assert!(resolve_mcp_readonly_config(&loaded).is_err());
        }

        let secret = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "api_key":"secret"
          }}
        }"#;
        assert!(serde_json::from_str::<CliFileConfig>(secret).is_err());
    }

    #[test]
    fn mcp_remote_config_is_2026_read_only_and_secret_closed() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_remote_readonly":{
            "server_id":"docs","endpoint":"https://mcp.example.test/mcp",
            "allowed_tools":["search"],"tool":"search",
            "read_only":true,"resolver_class":"evidence_acquisition",
            "source":"mcp:docs:search","protocol_version":"2026-07-28",
            "oauth":{
              "issuer":"https://auth.example.test",
              "authorization_endpoint":"https://auth.example.test/authorize",
              "token_endpoint":"https://auth.example.test/token",
              "client_id":"https://client.example.test/reason.json",
              "scopes":["mcp:read"]
            }
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec!["explicit"],
        };
        let config = resolve_mcp_remote_readonly_config(&loaded)
            .unwrap()
            .unwrap();
        assert_eq!(config.resolver.server_id, "docs");
        assert_eq!(
            config.resolver.protocol_version,
            MCP_REMOTE_PROTOCOL_VERSION
        );
        assert_eq!(
            config.resolver.resolver_class,
            ResolverClass::EvidenceAcquisition
        );
        assert!(config.resolver.require_read_only_hint);
        assert_eq!(config.oauth.unwrap().issuer, "https://auth.example.test");

        for secret_field in ["access_token", "refresh_token", "client_secret", "api_key"] {
            let secret = format!(
                r#"{{
              "schema_version":"reason-config-v1",
              "resolution":{{"mcp_remote_readonly":{{
                "server_id":"docs","endpoint":"https://mcp.example.test/mcp",
                "allowed_tools":["search"],"tool":"search",
                "read_only":true,"resolver_class":"evidence_acquisition",
                "source":"mcp:docs:search","{secret_field}":"must-not-persist"
              }}}}
            }}"#
            );
            assert!(serde_json::from_str::<CliFileConfig>(&secret).is_err());
        }
    }

    #[test]
    fn mcp_fixed_arguments_reject_nested_credentials_without_echoing_values() {
        let local = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "fixed_arguments":{"nested":{"authorization":{"access_token":"DO_NOT_ECHO"}}}
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(local).unwrap(),
            sources: vec![],
        };
        let error = resolve_mcp_readonly_config(&loaded).unwrap_err();
        assert!(error.contains("credential-bearing key"));
        assert!(!error.contains("DO_NOT_ECHO"));

        let remote = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_remote_readonly":{
            "server_id":"s","endpoint":"https://mcp.example.test/mcp",
            "allowed_tools":["read"],"tool":"read","read_only":true,
            "resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "fixed_arguments":{"headers":{"X-Api-Key":"DO_NOT_ECHO"}}
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(remote).unwrap(),
            sources: vec![],
        };
        let error = resolve_mcp_remote_readonly_config(&loaded).unwrap_err();
        assert!(error.contains("credential-bearing key"));
        assert!(!error.contains("DO_NOT_ECHO"));

        let investigation = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"investigation":{"capabilities":[{
            "kind":"mcp_readonly","id":"inventory","read_only":true,
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "source":"mcp:s:read",
            "fixed_arguments":{"items":[{"session_token":"DO_NOT_ECHO"}]}
          }]}}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(investigation).unwrap(),
            sources: vec![],
        };
        let error = resolve_investigation_config(&loaded).unwrap_err();
        assert!(error.contains("credential-bearing key"));
        assert!(!error.contains("DO_NOT_ECHO"));
    }

    #[test]
    fn mcp_fixed_arguments_keep_benign_nested_structures_compatible() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "fixed_arguments":{"filters":{"region":"us-east-1","ids":[1,2],"metadata":{"board":"primary"}}}
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec![],
        };
        let resolved = resolve_mcp_readonly_config(&loaded).unwrap().unwrap();
        assert_eq!(
            resolved.base.fixed_arguments["filters"]["metadata"]["board"],
            "primary"
        );
    }

    #[test]
    fn mcp_remote_config_fails_closed_on_write_unlisted_insecure_or_legacy_protocol() {
        for text in [
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_remote_readonly":{"server_id":"s","endpoint":"https://mcp.example.test/mcp","allowed_tools":["read"],"tool":"read","read_only":false,"resolver_class":"evidence_acquisition","source":"mcp:s:read"}}}"#,
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_remote_readonly":{"server_id":"s","endpoint":"https://mcp.example.test/mcp","allowed_tools":["other"],"tool":"read","read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read"}}}"#,
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_remote_readonly":{"server_id":"s","endpoint":"http://example.test/mcp","allowed_tools":["read"],"tool":"read","read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read"}}}"#,
            r#"{"schema_version":"reason-config-v1","resolution":{"mcp_remote_readonly":{"server_id":"s","endpoint":"https://mcp.example.test/mcp","allowed_tools":["read"],"tool":"read","read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read","protocol_version":"2025-11-25"}}}"#,
        ] {
            let loaded = LoadedCliConfig {
                config: serde_json::from_str(text).unwrap(),
                sources: vec![],
            };
            assert!(resolve_mcp_remote_readonly_config(&loaded).is_err());
        }
    }

    #[test]
    fn local_and_remote_mcp_transports_are_mutually_exclusive() {
        assert!(ensure_mcp_transport_exclusivity(true, true).is_err());
        assert!(ensure_mcp_transport_exclusivity(true, false).is_ok());
        assert!(ensure_mcp_transport_exclusivity(false, true).is_ok());
        assert!(ensure_mcp_transport_exclusivity(false, false).is_ok());
    }

    #[test]
    fn mcp_remote_admission_uses_remote_resolver_identity() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_remote_readonly":{
            "server_id":"s","endpoint":"https://mcp.example.test/mcp",
            "allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "admission":{
              "evaluation_time_unix_seconds":1000,
              "authority_ranks":{"primary":10},
              "minimum_authority_class":"primary",
              "sources":{"mcp:s:read":{"authority_class":"primary","max_age_seconds":60}}
            }
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec![],
        };
        let admission = resolve_mcp_remote_admission_config(&loaded)
            .unwrap()
            .unwrap();
        assert_eq!(admission.resolver_name, MCP_REMOTE_READONLY_RESOLVER_ID);
        assert_eq!(admission.sources["mcp:s:read"].authority_class, "primary");
    }

    #[test]
    fn mcp_admission_uses_mcp_resolver_identity() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"mcp_readonly":{
            "server_id":"s","program":"p","allowed_tools":["read"],"tool":"read",
            "read_only":true,"resolver_class":"evidence_acquisition","source":"mcp:s:read",
            "admission":{
              "evaluation_time_unix_seconds":1000,
              "authority_ranks":{"primary":10},
              "minimum_authority_class":"primary",
              "sources":{"mcp:s:read":{"authority_class":"primary","max_age_seconds":60}}
            }
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec![],
        };
        let admission = resolve_mcp_admission_config(&loaded).unwrap().unwrap();
        assert_eq!(admission.resolver_name, MCP_READONLY_V3_RESOLVER_ID);
        assert_eq!(admission.sources["mcp:s:read"].authority_class, "primary");
    }

    #[test]
    fn investigation_config_accepts_two_read_only_capabilities() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"investigation":{
            "max_targets":3,"max_rounds":4,"max_actions":5,"max_no_progress_rounds":2,
            "planner_max_tokens":192,
            "capabilities":[
              {
                "kind":"external_command","id":"region-api","read_only":true,"selection_priority":20,
                "supported_fact_keys":["service.region"],"program":"region-resolver",
                "admission":{
                  "evaluation_time_unix_seconds":1000,
                  "authority_ranks":{"primary":20},"minimum_authority_class":"primary",
                  "sources":{"api:region":{"authority_class":"primary","max_age_seconds":60}}
                }
              },
              {
                "kind":"mcp_readonly","id":"inventory-mcp","read_only":true,"selection_priority":10,
                "supported_fact_keys":["inventory.count"],"server_id":"inventory",
                "program":"inventory-mcp","allowed_tools":["lookup"],"tool":"lookup",
                "source":"mcp:inventory:lookup",
                "admission":{
                  "evaluation_time_unix_seconds":1000,
                  "authority_ranks":{"primary":20},"minimum_authority_class":"primary",
                  "sources":{"mcp:inventory:lookup":{"authority_class":"primary","max_age_seconds":60}}
                }
              }
            ]
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec!["explicit"],
        };
        let resolved = resolve_investigation_config(&loaded).unwrap().unwrap();
        assert_eq!(resolved.policy.max_targets, 3);
        assert_eq!(resolved.policy.max_actions, 5);
        assert_eq!(resolved.planner_max_tokens, 192);
        assert_eq!(resolved.capabilities.len(), 2);
        assert_eq!(resolved.capabilities[0].descriptor.id, "region-api");
        assert_eq!(
            resolved.capabilities[0].descriptor.selection_priority,
            Some(20)
        );
        assert_eq!(
            resolved.capabilities[0].descriptor.adapter,
            INVESTIGATION_EXTERNAL_COMMAND_RESOLVER_ID
        );
        assert_eq!(resolved.capabilities[1].descriptor.id, "inventory-mcp");
        assert_eq!(
            resolved.capabilities[1].descriptor.selection_priority,
            Some(10)
        );
        assert_eq!(
            resolved.capabilities[1].descriptor.adapter,
            MCP_READONLY_V3_RESOLVER_ID
        );
        assert!(
            resolved
                .capabilities
                .iter()
                .all(|capability| capability.descriptor.read_only)
        );
    }

    #[test]
    fn investigation_config_rejects_write_capability_and_authority_drift() {
        let write = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"investigation":{"capabilities":[{
            "kind":"external_command","id":"writer","read_only":false,"program":"tool"
          }]}}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(write).unwrap(),
            sources: vec![],
        };
        assert!(
            resolve_investigation_config(&loaded)
                .unwrap_err()
                .contains("read_only=true")
        );

        let drift = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"investigation":{"capabilities":[
            {
              "kind":"external_command","id":"a","read_only":true,"program":"a",
              "admission":{"authority_ranks":{"primary":20},"sources":{"api:a":{"authority_class":"primary","max_age_seconds":60}}}
            },
            {
              "kind":"external_command","id":"b","read_only":true,"program":"b",
              "admission":{"authority_ranks":{"secondary":10},"sources":{"api:b":{"authority_class":"secondary","max_age_seconds":60}}}
            }
          ]}}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(drift).unwrap(),
            sources: vec![],
        };
        assert!(
            resolve_investigation_config(&loaded)
                .unwrap_err()
                .contains("authority policies must match")
        );
    }

    #[test]
    fn investigation_acquisition_wrapper_blocks_candidate_revision() {
        struct RevisingResolver;
        impl ResolutionResolver for RevisingResolver {
            fn name(&self) -> &'static str {
                "fixture_reviser"
            }
            fn class(&self) -> ResolverClass {
                ResolverClass::EvidenceAcquisition
            }
            fn resolve(
                &self,
                _request: &ResolutionRequest,
                _attempt_index: usize,
            ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
                Ok(ResolutionResolverOutput {
                    contribution: ResolutionResolverContribution::CandidateRevision {
                        candidate: ReasoningCandidate::default(),
                    },
                    cost: ResolutionCost {
                        calls: 1,
                        ..ResolutionCost::default()
                    },
                })
            }
        }
        let wrapper = AcquisitionOnlyResolver {
            inner: &RevisingResolver,
            existing_evidence: &[],
            admission: None,
        };
        let request = ResolutionRequest {
            id: "investigation:t:c".into(),
            reason: ResolutionReason::Investigation,
            target: ResolutionTarget::InvestigationQuestion {
                target_id: "t".into(),
                question: "What is the value?".into(),
                expected_fact_key: None,
            },
            resolver_class: ResolverClass::EvidenceAcquisition,
            budget: ResolutionRequestBudget::default(),
        };
        let error = wrapper.resolve(&request, 0).unwrap_err();
        assert_eq!(
            error.kind,
            reasoning_harness_core::ResolutionAdapterErrorKind::PolicyDenied
        );
        assert_eq!(error.cost.calls, 1);
    }

    #[test]
    fn trusted_command_config_requires_explicit_trust_and_is_secret_closed() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"trusted_command":{
            "trusted":true,
            "verifier_id":"reference-policy-oracle",
            "program":"policy-oracle",
            "args":["--stdio"],
            "timeout_ms":500,
            "max_response_bytes":4096
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec!["explicit"],
        };
        let config = resolve_trusted_command_config(&loaded).unwrap().unwrap();
        assert_eq!(config.verifier_id, "reference-policy-oracle");
        assert_eq!(config.timeout_ms, 500);
        assert_eq!(config.max_response_bytes, 4096);

        let untrusted = r#"{"schema_version":"reason-config-v1","resolution":{"trusted_command":{"trusted":false,"verifier_id":"oracle","program":"p"}}}"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(untrusted).unwrap(),
            sources: vec![],
        };
        assert!(resolve_trusted_command_config(&loaded).is_err());

        let secret = r#"{"schema_version":"reason-config-v1","resolution":{"trusted_command":{"trusted":true,"verifier_id":"oracle","program":"p","api_key":"secret"}}}"#;
        assert!(serde_json::from_str::<CliFileConfig>(secret).is_err());
    }

    #[test]
    fn external_admission_config_resolves_harness_owned_source_policy() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"external_command":{
            "program":"resolver-bin",
            "admission":{
              "evaluation_time_unix_seconds":1000,
              "authority_ranks":{"secondary":10,"primary":20},
              "minimum_authority_class":"primary",
              "required_scope":{"region":{"kind":"values","values":["eu-west-1"]}},
              "sources":{"api:trusted":{
                "authority_class":"primary",
                "max_age_seconds":60,
                "scope":{"region":{"kind":"values","values":["eu-west-1","eu-west-2"]}}
              }}
            }
          }}
        }"#;
        let config = serde_json::from_str::<CliFileConfig>(text).unwrap();
        let loaded = LoadedCliConfig {
            config,
            sources: vec!["explicit"],
        };
        let resolved = resolve_external_admission_config(&loaded).unwrap().unwrap();
        assert_eq!(resolved.resolver_name, EXTERNAL_COMMAND_RESOLVER_ID);
        assert_eq!(resolved.evaluation_time_unix_seconds, 1000);
        assert_eq!(resolved.minimum_authority_class.as_deref(), Some("primary"));
        assert_eq!(resolved.authority_policy.ranks["primary"], 20);
        assert_eq!(resolved.sources["api:trusted"].authority_class, "primary");
        assert_eq!(resolved.sources["api:trusted"].max_age_seconds, 60);
    }

    #[test]
    fn external_admission_config_rejects_unranked_authority_and_secret_fields() {
        let unranked = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"external_command":{
            "program":"resolver-bin",
            "admission":{
              "evaluation_time_unix_seconds":1000,
              "authority_ranks":{"secondary":10},
              "sources":{"api:trusted":{"authority_class":"primary","max_age_seconds":60}}
            }
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(unranked).unwrap(),
            sources: vec![],
        };
        assert!(
            resolve_external_admission_config(&loaded)
                .unwrap_err()
                .contains("is not ranked")
        );

        let secret = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"external_command":{
            "program":"resolver-bin",
            "admission":{
              "authority_ranks":{"primary":20},
              "api_key":"secret",
              "sources":{"api:trusted":{"authority_class":"primary","max_age_seconds":60}}
            }
          }}
        }"#;
        assert!(serde_json::from_str::<CliFileConfig>(secret).is_err());
    }

    #[test]
    fn external_admission_constraints_are_rechecked_by_ordinary_qualification() {
        let config = ExternalEvidenceAdmissionConfig {
            resolver_name: EXTERNAL_COMMAND_RESOLVER_ID,
            evaluation_time_unix_seconds: 1000,
            authority_policy: EvidenceAuthorityPolicy {
                ranks: BTreeMap::from([("primary".into(), 20)]),
            },
            minimum_authority_class: Some("primary".into()),
            required_scope: Some(BTreeMap::from([(
                "region".into(),
                ScopeCoverage::Values {
                    values: std::collections::BTreeSet::from(["eu-west-1".into()]),
                },
            )])),
            sources: BTreeMap::from([(
                "api:trusted".into(),
                ExternalEvidenceSourcePolicy {
                    authority_class: "primary".into(),
                    max_age_seconds: 60,
                    scope: None,
                },
            )]),
        };
        let admission = ExternalEvidenceAdmissionPolicy::new(config);
        let proposition = Proposition {
            key: "service.region".into(),
            value: "eu-west-1".into(),
        };
        let input = HarnessInput {
            task: "region".into(),
            evidence: vec![],
            hypotheses: vec![proposition.clone()],
            assumptions: vec![],
            evidence_requirements: vec![],
            authority_policy: Default::default(),
        };
        let prepared = prepare_external_resolution_input(input, &admission).unwrap();
        assert_eq!(prepared.authority_policy.ranks["primary"], 20);
        assert_eq!(prepared.evidence_requirements.len(), 1);
        let requirement = &prepared.evidence_requirements[0];
        assert_eq!(requirement.proposition, proposition);
        assert_eq!(requirement.as_of_unix_seconds, Some(1000));
        assert_eq!(
            requirement.minimum_authority_class.as_deref(),
            Some("primary")
        );
        assert!(requirement.scope.is_some());
    }

    #[test]
    fn config_schema_rejects_secret_like_unknown_fields() {
        let text = r#"{
          "schema_version": "reason-config-v1",
          "run": {"model": "m", "api_key": "secret"}
        }"#;
        assert!(serde_json::from_str::<CliFileConfig>(text).is_err());
    }

    #[test]
    fn config_schema_rejects_secret_like_external_resolver_fields() {
        let text = r#"{
          "schema_version": "reason-config-v1",
          "resolution": {
            "external_command": {
              "program": "resolver-bin",
              "args": [],
              "api_key": "secret"
            }
          }
        }"#;
        assert!(serde_json::from_str::<CliFileConfig>(text).is_err());
    }

    #[test]
    fn parses_config_schema_product_command() {
        let cli = Cli::try_parse_from(["reason", "schema", "config"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Schema {
                kind: SchemaKind::Config
            })
        ));
    }

    #[test]
    fn parses_semantic_check_product_command_with_current_default() {
        let cli = Cli::try_parse_from([
            "reason",
            "semantic-check",
            "--input",
            "check.json",
            "--provider",
            "google",
            "--model",
            "gemini-3.5-flash-lite",
        ])
        .unwrap();
        match cli.command {
            Some(Command::SemanticCheck { profile, model, .. }) => {
                assert_eq!(profile, SemanticProfileArg::Current);
                assert_eq!(model, "gemini-3.5-flash-lite");
            }
            _ => panic!("expected semantic-check command"),
        }
    }

    #[test]
    fn parses_semantic_check_explicit_current_and_legacy_d3_alias() {
        for selector in ["current", "d3"] {
            let cli = Cli::try_parse_from([
                "reason",
                "semantic-check",
                "--input",
                "check.json",
                "--provider",
                "google",
                "--model",
                "gemini-3.5-flash-lite",
                "--profile",
                selector,
            ])
            .unwrap();
            match cli.command {
                Some(Command::SemanticCheck { profile, .. }) => {
                    assert_eq!(profile, SemanticProfileArg::Current);
                }
                _ => panic!("expected semantic-check command"),
            }
        }
    }

    #[test]
    fn parses_semantic_check_explicit_rollback() {
        let cli = Cli::try_parse_from([
            "reason",
            "semantic-check",
            "--input",
            "check.json",
            "--provider",
            "mistral",
            "--model",
            "ministral-8b-latest",
            "--profile",
            "rollback",
        ])
        .unwrap();
        match cli.command {
            Some(Command::SemanticCheck { profile, .. }) => {
                assert_eq!(profile, SemanticProfileArg::Rollback);
            }
            _ => panic!("expected semantic-check command"),
        }
    }

    #[test]
    fn parses_semantic_check_legacy_v3_alias() {
        let cli = Cli::try_parse_from([
            "reason",
            "semantic-check",
            "--input",
            "check.json",
            "--provider",
            "mistral",
            "--model",
            "ministral-8b-latest",
            "--profile",
            "v3",
        ])
        .unwrap();
        match cli.command {
            Some(Command::SemanticCheck { profile, .. }) => {
                assert_eq!(profile, SemanticProfileArg::Rollback);
                assert_eq!(
                    profile.runtime_profile(),
                    SemanticRuntimeProfile::SoftSemanticV3
                );
            }
            _ => panic!("expected semantic-check command"),
        }
    }

    #[test]
    fn semantic_check_input_schema_is_closed() {
        let value = serde_json::to_value(schema_for!(SemanticCheckInput)).unwrap();
        assert_eq!(value["additionalProperties"], false);
        assert!(value["properties"]["request"].is_object());
        assert!(value["properties"]["artifact"].is_object());
    }

    #[test]
    fn parses_nvidia_single_model_selection() {
        let cli = Cli::try_parse_from([
            "reason",
            "eval",
            "fixtures",
            "--provider",
            "nvidia",
            "--model",
            "google/gemma-4-31b-it",
        ])
        .unwrap();
        match cli.command {
            Some(Command::Eval {
                provider, model, ..
            }) => {
                assert!(matches!(provider, Some(Provider::Nvidia)));
                assert_eq!(model, "google/gemma-4-31b-it");
            }
            _ => panic!("expected eval command"),
        }
    }

    struct ScriptedModelAdapter {
        responses: std::sync::Mutex<VecDeque<reasoning_harness_core::ModelResponse>>,
    }

    impl ScriptedModelAdapter {
        fn new(texts: &[&str]) -> Self {
            Self {
                responses: std::sync::Mutex::new(
                    texts
                        .iter()
                        .map(|text| reasoning_harness_core::ModelResponse {
                            text: (*text).to_string(),
                            model: "groq-test-model".into(),
                            usage: ModelUsage::default(),
                            provider_attempts: 1,
                            finish_reason: Some("stop".into()),
                        })
                        .collect(),
                ),
            }
        }
    }

    impl ModelAdapter for ScriptedModelAdapter {
        fn generate<'a>(
            &'a self,
            _request: ModelRequest,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<reasoning_harness_core::ModelResponse, ModelError>,
                    > + Send
                    + 'a,
            >,
        > {
            let response = self.responses.lock().unwrap().pop_front().unwrap();
            Box::pin(async move { Ok(response) })
        }
    }

    struct StructuredCapabilityFallbackAdapter {
        calls: std::sync::Mutex<Vec<ModelOutputFormat>>,
        requests: Arc<std::sync::Mutex<Vec<ModelRequest>>>,
        responses:
            std::sync::Mutex<VecDeque<Result<reasoning_harness_core::ModelResponse, ModelError>>>,
    }

    impl StructuredCapabilityFallbackAdapter {
        fn with_responses(
            responses: impl IntoIterator<
                Item = Result<reasoning_harness_core::ModelResponse, ModelError>,
            >,
        ) -> Self {
            Self {
                calls: std::sync::Mutex::new(Vec::new()),
                requests: Arc::default(),
                responses: std::sync::Mutex::new(responses.into_iter().collect()),
            }
        }

        fn capability_failure(
            message: &str,
            attempts: u32,
        ) -> Result<reasoning_harness_core::ModelResponse, ModelError> {
            // Keep the fixture's explicit count, including a local refusal.
            // ModelError::with_provider_attempts deliberately clamps zero to one.
            Err(ModelError {
                kind: ModelErrorKind::UnsupportedCapability,
                message: message.into(),
                provider_attempts: attempts,
            })
        }

        fn response(
            text: &str,
            attempts: u32,
        ) -> Result<reasoning_harness_core::ModelResponse, ModelError> {
            Self::response_with_finish(text, attempts, "stop")
        }

        fn response_with_finish(
            text: &str,
            attempts: u32,
            finish_reason: &str,
        ) -> Result<reasoning_harness_core::ModelResponse, ModelError> {
            Ok(reasoning_harness_core::ModelResponse {
                text: text.to_string(),
                model: "test-model".into(),
                usage: ModelUsage::default(),
                provider_attempts: attempts,
                finish_reason: Some(finish_reason.into()),
            })
        }

        fn new(success_json: &str) -> Self {
            Self::with_responses([
                Self::capability_failure("structured schema generation unavailable", 3),
                Self::response(success_json, 1),
            ])
        }
    }

    impl ModelAdapter for StructuredCapabilityFallbackAdapter {
        fn generate<'a>(
            &'a self,
            request: ModelRequest,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<reasoning_harness_core::ModelResponse, ModelError>,
                    > + Send
                    + 'a,
            >,
        > {
            self.requests.lock().unwrap().push(request.clone());
            self.calls.lock().unwrap().push(request.output_format);
            let response = self.responses.lock().unwrap().pop_front().unwrap();
            Box::pin(async move { response })
        }
    }

    // Characterize the released ordinary path, not reference-client quality.
    // The exact same model claim is offered for both applicable and inapplicable
    // untrusted source prose. Neither source may become a hard fact by itself.
    #[tokio::test]
    async fn cli060_ordinary_source_path_characterization() {
        let cases = [
            (
                "Is Quartz 5.3 generally available on Nimbus Cloud?",
                "Quartz 5.3 by Z.ai is now generally available on Nimbus Cloud.",
                "Quartz 5.3 by Z.ai is now generally available on Harbor Cloud.",
                "quartz_5_3.nimbus.general_availability",
                "true",
            ),
            (
                "Nimbus Vaultバージョニングが有効なバケットでversionIdを指定せずDELETEを実行すると、過去バージョンと削除マーカーはどう扱われますか？",
                "With Nimbus Vault Versioning enabled, a delete request without a version ID retains all object versions. Nimbus Vault inserts a delete marker. The delete marker becomes the current version of the object.",
                "With Nimbus Vault Versioning suspended, a delete request without a version ID retains all object versions. Nimbus Vault inserts a delete marker. The delete marker becomes the current version of the object.",
                "nimbus_vault.enabled.delete_without_version_id",
                "過去バージョンを保持し削除マーカーを現在のバージョンにする",
            ),
        ];
        for (question, applicable, inapplicable, key, value) in cases {
            for (label, source) in [("applicable", applicable), ("inapplicable", inapplicable)] {
                let path = synthetic_session_path("cli060-source-path");
                fs::write(&path, source).unwrap();
                let proposition = Proposition {
                    key: key.into(),
                    value: value.into(),
                };
                let candidate = ReasoningCandidate {
                    claims: vec![reasoning_harness_core::CandidateClaim {
                        id: "c1".into(),
                        statement: format!("{key} = {value}"),
                        proposed_state: reasoning_harness_core::EpistemicState::Known,
                        proposition: Some(proposition.clone()),
                        evidence_ids: vec!["context-file-0".into()],
                    }],
                    ..Default::default()
                };
                let rendered = FinalAnswerCandidate {
                    text: format!("{key} = {value}"),
                    factual_claims: vec![reasoning_harness_core::FinalAnswerClaim {
                        proposition,
                        mode: reasoning_harness_core::FinalClaimMode::Grounded,
                    }],
                };
                let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                    metered_response(&serde_json::to_string(&candidate).unwrap(), 10, 10),
                    metered_response(&serde_json::to_string(&rendered).unwrap(), 10, 10),
                ]);
                let requests = adapter.requests.clone();
                let result = execute_natural_inner(
                    NaturalArgs {
                        task: Some(question.into()),
                        file: vec![path.clone()],
                        provider: Some(Provider::Google),
                        model: Some("test-model".into()),
                        no_config: true,
                        format: Some(OutputFormat::Json),
                        ..Default::default()
                    },
                    None,
                    SubprocessCancellation::default(),
                    Arc::default(),
                    |_, _| {
                        Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                            adapter,
                        ))))
                    },
                )
                .await;
                fs::remove_file(&path).unwrap();
                let output = result.unwrap();
                let seen = requests.lock().unwrap();
                let schemas = seen
                    .iter()
                    .map(|r| match &r.output_format {
                        ModelOutputFormat::JsonSchema { name, .. } => name.as_str(),
                        _ => "non-schema",
                    })
                    .collect::<Vec<_>>();
                eprintln!(
                    "ordinary_source_path {key}/{label}: status={:?}; schemas={schemas:?}",
                    output.finalization.status
                );
                assert_eq!(schemas, ["reasoning_candidate", "final_answer_candidate"]);
                assert!(seen[0].task.contains(source));
                assert_eq!(
                    output.final_outcome.artifact.evidence[0].observation,
                    source
                );
                assert_eq!(
                    output.final_outcome.artifact.evidence[0]
                        .metadata
                        .provenance_class
                        .as_deref(),
                    Some("untrusted_context")
                );
                assert!(output.final_outcome.artifact.evidence[0].facts.is_empty());
                assert_eq!(
                    output.finalization.status,
                    FinalizationStatus::RequiresVerification
                );
                assert!(output.finalization.text.is_none());
                assert!(output.answer_context.is_none());
                assert_eq!(output.usage.run.model_calls, 2);
            }
        }
    }

    include!("cli060_source_path_tests.rs");

    #[test]
    fn missing_input_action_guidance_is_bounded_and_does_not_change_schema() {
        let task = "Can you guarantee delivery without knowing the actual route capacity?";
        let cap = InvestigationCapability {
            id: "rules".into(),
            adapter: "investigation_captured_evidence_v1".into(),
            read_only: true,
            selection_priority: None,
            supported_fact_keys: ["delivery.capacity_rule".into()].into_iter().collect(),
        };
        let target = reasoning_harness_core::InvestigationTarget {
            id: "capacity".into(),
            question: "What constraints govern delivery?".into(),
            expected_fact_key: None,
            origin: reasoning_harness_core::InvestigationTargetOrigin::ModelProposedUntrusted,
        };
        let state =
            InvestigationState::new(vec![target], vec![cap], InvestigationPolicy::default())
                .unwrap();
        let t = state.telemetry();
        let baseline = build_investigation_action_request(task, t, Some(128), Some(4)).unwrap();
        let revised = build_constraint_aware_action_request(task, t, Some(128), Some(4)).unwrap();
        assert_eq!(revised.system, baseline.system);
        assert_eq!(revised.output_format, baseline.output_format);
        assert_eq!(revised.max_tokens, baseline.max_tokens);
        assert_eq!(revised.random_seed, baseline.random_seed);
        assert!(revised.task.starts_with(&baseline.task));
        assert!(revised.task.contains("governing rules and conditions"));
        for ordinary in [
            "What is the delivery policy?",
            "Can it run without a cache?",
        ] {
            let plain =
                build_investigation_action_request(ordinary, t, Some(128), Some(4)).unwrap();
            assert_eq!(
                build_constraint_aware_action_request(ordinary, t, Some(128), Some(4))
                    .unwrap()
                    .task,
                plain.task
            );
        }
        for variant in 0..5 {
            let mut changed = t.clone();
            match variant {
                0 => changed.capabilities[0].adapter = "fixture_readonly".into(),
                1 => changed.capabilities[0].read_only = false,
                2 => changed.capabilities[0].supported_fact_keys.clear(),
                3 => changed.targets[0].expected_fact_key = Some("delivery.capacity_rule".into()),
                _ => changed.capabilities.clear(),
            }
            let plain =
                build_investigation_action_request(task, &changed, Some(128), Some(4)).unwrap();
            assert_eq!(
                build_constraint_aware_action_request(task, &changed, Some(128), Some(4))
                    .unwrap()
                    .task,
                plain.task
            );
        }
    }

    #[tokio::test]
    async fn planner_requests_carry_effective_target_bounds_with_or_without_trace() {
        for traced in [false, true] {
            for max_targets in [1, 3, InvestigationPolicy::default().max_targets] {
                let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                    StructuredCapabilityFallbackAdapter::response(
                        r#"{"targets":[{"id":"target","question":"What is the value?"}]}"#,
                        1,
                    ),
                ]);
                let requests = adapter.requests.clone();
                let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
                let mut trace = DiagnosticTraceRecorder::new("groq", "test-model", Some(2));
                let (plan, _) = generator
                    .plan_investigation_traced(
                        InvestigationPlanGenerationCall {
                            task: "investigate",
                            capabilities: &[],
                            max_targets,
                            max_tokens: 192,
                            seed: Some(2),
                            requested_model: "test-model",
                        },
                        DiagnosticTraceCall {
                            limits: usage_budget::GenerationLimits::default(),
                            recorder: traced.then_some(&mut trace),
                            phase: DiagnosticPhase::new("investigation_plan", None),
                        },
                    )
                    .await
                    .unwrap();
                assert_eq!(plan.targets.len(), 1);
                let requests = requests.lock().unwrap();
                assert_eq!(requests.len(), 1);
                let request = &requests[0];
                let ModelOutputFormat::JsonSchema { schema, .. } = &request.output_format else {
                    panic!("expected planner schema");
                };
                assert_eq!(schema["properties"]["targets"]["minItems"], 1);
                assert_eq!(schema["properties"]["targets"]["maxItems"], max_targets);
                let bounds = format!("between 1 and {max_targets} investigation targets");
                assert!(request.task.contains(&bounds));
                assert!(request.system.as_ref().unwrap().contains(&bounds));
                assert_eq!(request.max_tokens, Some(192));
                assert_eq!(request.random_seed, Some(2));
            }
        }
    }

    #[tokio::test]
    async fn planner_json_fallback_keeps_target_bounds_and_exact_key_constraints() {
        let cap = InvestigationCapability {
            id: "a".into(),
            adapter: "fixture".into(),
            read_only: true,
            selection_priority: None,
            supported_fact_keys: ["value".to_string()].into_iter().collect(),
        };
        let mut second = cap.clone();
        second.id = "b".into();
        let adapter = StructuredCapabilityFallbackAdapter::new(
            r#"{"targets":[{"id":"target","question":"What is the value?","expected_fact_key":"value"}]}"#,
        );
        let requests = adapter.requests.clone();
        let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
        generator
            .plan_investigation(InvestigationPlanGenerationCall {
                task: "investigate",
                capabilities: &[cap, second],
                max_targets: 3,
                max_tokens: 192,
                seed: Some(2),
                requested_model: "test-model",
            })
            .await
            .unwrap();
        let requests = requests.lock().unwrap();
        assert_eq!(requests.len(), 2);
        let ModelOutputFormat::JsonSchema { schema, .. } = &requests[0].output_format else {
            panic!("expected planner schema");
        };
        assert!(schema.to_string().contains("\"enum\":[\"value\"]"));
        assert_eq!(requests[1].output_format, ModelOutputFormat::JsonObject);
        assert!(requests[1].task.contains("\"maxItems\": 3"));
        assert!(
            requests[1]
                .task
                .contains("between 1 and 3 investigation targets")
        );
    }

    #[tokio::test]
    async fn captured_planner_local_decode_fallback_remains_bounded_and_untrusted() {
        let (_, _, mut config) = coverage_fixture(false, false);
        for cap in &mut config.capabilities {
            cap.descriptor.adapter = "investigation_captured_evidence_v1".into();
        }
        let caps = config
            .capabilities
            .iter()
            .map(|c| c.descriptor.clone())
            .collect::<Vec<_>>();
        for (second, succeeds) in [(COVERAGE_PLAN, true), ("{}", false)] {
            let mut first =
                metered_response(r#"{"targets":[{"id":"left","question":"unfinished"#, 12, 10)
                    .unwrap();
            first.finish_reason = Some("incomplete".into());
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                Ok(first),
                metered_response(second, 10, 5),
            ]);
            let requests = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let result = generator
                .plan_investigation_traced(
                    InvestigationPlanGenerationCall {
                        task: "Explain left and right",
                        capabilities: &caps,
                        max_targets: 2,
                        max_tokens: 32,
                        seed: Some(7),
                        requested_model: "test-model",
                    },
                    DiagnosticTraceCall {
                        limits: usage_budget::GenerationLimits {
                            output: Some(32),
                            total: Some(100),
                        },
                        recorder: None,
                        phase: DiagnosticPhase::new("investigation_plan", None),
                    },
                )
                .await;
            if succeeds {
                let (proposal, observation) = result.unwrap();
                let targets = admit_investigation_plan(proposal, &config.policy).unwrap();
                assert_eq!(targets.len(), 2);
                assert_eq!(observation.provider_attempts, 2);
                assert_eq!(observation.usage.output_tokens, Some(15));
            } else {
                let failure = result
                    .unwrap_err()
                    .at_model_output_phase(ModelOutputPhase::InvestigationPlan);
                assert_eq!(failure.failure_class, "protocol");
                assert_eq!(failure.provider_attempts, 2);
                assert_eq!(
                    failure.model_output_diagnostic.unwrap().phase,
                    ModelOutputPhase::InvestigationPlan
                );
            }
            let requests = requests.lock().unwrap();
            assert_eq!(requests.len(), 2);
            assert_eq!(requests[0].max_tokens, Some(32));
            assert_eq!(requests[1].max_tokens, Some(22));
            assert!(
                !requests[0]
                    .system
                    .as_deref()
                    .unwrap()
                    .contains("Prefer one target per distinct relevant key")
            );
            assert!(
                !requests[0]
                    .task
                    .contains("Prefer one target per distinct relevant key")
            );
            assert_eq!(requests[1].output_format, ModelOutputFormat::JsonObject);
        }
    }

    #[tokio::test]
    async fn planner_still_rejects_invalid_plans_before_acquisition() {
        for (response, max_targets, expected_rejection) in [
            (r#"{"targets":[]}"#, 1, "invalid_target_count"),
            (COVERAGE_PLAN, 1, "invalid_target_count"),
            (
                r#"{"targets":[{"id":"duplicate","question":"First facet"},{"id":"duplicate","question":"Second facet"}]}"#,
                3,
                "invalid_target_identity",
            ),
        ] {
            let (input, candidate, mut config) = coverage_fixture(false, false);
            config.policy.max_targets = max_targets;
            let initial_outcome = run_standard_grounding(input.clone(), candidate.clone()).unwrap();
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                StructuredCapabilityFallbackAdapter::response(response, 1),
            ]);
            let requests = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let mut usage =
                usage_budget::UsageTracker::new(usage_budget::UsageBudget::default(), None)
                    .unwrap();
            let result = run_natural_investigation(NaturalInvestigationCall {
                safety_profile: AnswerSafetyProfile::VerifiedTargetV1,
                task: &input.task.clone(),
                input,
                candidate,
                initial_outcome,
                generator: &generator,
                trace: None,
                config: &config,
                model: "test-model",
                max_tokens: 512,
                seed: None,
                usage: &mut usage,
                progress: &progress::ProgressReporter::new(OutputFormat::Json, false, true),
                cancellation: &SubprocessCancellation::default(),
                seed_coverage: None,
                failure_context: &Arc::default(),
            })
            .await
            .unwrap();
            assert_eq!(
                result.observation.plan_rejection.as_deref(),
                Some(expected_rejection)
            );
            assert!(result.resolution_rounds.is_empty());
            assert!(result.outcome.artifact.evidence.is_empty());
            assert_eq!(requests.lock().unwrap().len(), 1);
        }
    }

    #[tokio::test]
    async fn candidate_schema_echo_uses_existing_fallback_and_preserves_explicit_abstention() {
        let input = HarnessInput {
            task: "unknown value".into(),
            ..Default::default()
        };
        for first in [
            r#"{"type":"object","properties":{"claims":{"type":"array"}}}"#,
            r#"{"claims":[{"id":"c","statement":"unknown","proposed_state":"unknown","evidence_ids'":[]}]}"#,
            "[[]]",
            r#"{"claims":[["c","unknown","unknown"]]}"#,
            r#"{"claims":[{"id":"c","statement":"unknown","proposed_state":{"unknown":null}}]}"#,
        ] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                StructuredCapabilityFallbackAdapter::response(first, 1),
                StructuredCapabilityFallbackAdapter::response(r#"{"claims":[]}"#, 1),
            ]);
            let (candidate, observation) =
                generate_with_adapter(&adapter, "mistral", "test-model", &input, 192, Some(2))
                    .await
                    .unwrap();
            assert_eq!(candidate, ReasoningCandidate::default());
            assert_eq!(observation.provider_attempts, 2);
            let requests = adapter.requests.lock().unwrap();
            assert_eq!(requests.len(), 2);
            let ModelOutputFormat::JsonSchema { schema, .. } = &requests[0].output_format else {
                panic!("expected candidate schema");
            };
            assert!(
                schema["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|field| field == "claims")
            );
            assert_eq!(schema["additionalProperties"], false);
            assert_eq!(
                schema["$defs"]["ModelCandidateClaim"]["additionalProperties"],
                false
            );
            assert_eq!(requests[1].output_format, ModelOutputFormat::JsonObject);
            assert!(
                requests[1]
                    .task
                    .contains(&serde_json::to_string_pretty(schema).unwrap())
            );
            assert_eq!(requests[1].max_tokens, Some(192));
            assert_eq!(requests[1].random_seed, Some(2));
        }
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response(r#"{"claims":[]}"#, 1),
        ]);
        generate_with_adapter(&adapter, "mistral", "test-model", &input, 192, Some(2))
            .await
            .unwrap();
        assert_eq!(adapter.requests.lock().unwrap().len(), 1);
    }

    #[test]
    fn gemini_candidate_schema_is_inline_and_preserves_typed_constraints() {
        let input = HarnessInput::default();
        let primary = candidate_generation_request(&input, true, 1024, Some(42), false).unwrap();
        let retry = candidate_generation_request(&input, true, 1024, Some(42), true).unwrap();
        let ModelOutputFormat::JsonSchema { schema, .. } = &primary.output_format else {
            panic!("expected candidate schema");
        };
        assert_eq!(schema["required"], serde_json::json!(["claims"]));
        assert_eq!(schema["additionalProperties"], false);
        assert!(schema.get("$schema").is_none());
        assert!(schema.get("$defs").is_none());
        assert!(!schema.to_string().contains("\"$ref\""));
        let claim = &schema["properties"]["claims"]["items"];
        assert_eq!(claim["additionalProperties"], false);
        assert_eq!(
            claim["required"],
            serde_json::json!(["id", "statement", "proposed_state"])
        );
        assert_eq!(
            claim["properties"]["proposed_state"]["enum"],
            serde_json::json!([
                "known",
                "supported",
                "inferred",
                "assumed",
                "contradicted",
                "unknown"
            ])
        );
        assert_eq!(
            claim["properties"]["evidence_ids"]["items"]["type"],
            "string"
        );
        // Inlining changes Option<T> from anyOf(ref, null) to a
        // nullable type union. The object constraints still apply to
        // every non-null proposition.
        let proposition = &claim["properties"]["proposition"];
        assert_eq!(proposition["type"], serde_json::json!(["object", "null"]));
        assert_eq!(proposition["required"], serde_json::json!(["key", "value"]));
        assert_eq!(
            proposition["properties"],
            serde_json::json!({
                "key": {"type": "string"}, "value": {"type": "string"}
            })
        );
        assert_eq!(proposition["additionalProperties"], false);
        assert!(proposition.get("anyOf").is_none());
        let inference = &schema["properties"]["inferences"]["items"];
        assert_eq!(inference["additionalProperties"], false);
        assert_eq!(
            inference["required"],
            serde_json::json!(["id", "conclusion_claim_id", "method"])
        );
        // Independently construct the equivalent inline form from the
        // unchanged, reference-based DTO schema. Compare the entire
        // schema rather than just a few selected fields.
        let legacy = serde_json::to_value(schema_for!(ModelCandidate)).unwrap();
        let defs = &legacy["$defs"];
        let mut expected = legacy.clone();
        for key in ["$schema", "$defs", "title"] {
            expected.as_object_mut().unwrap().remove(key);
        }
        let mut expected_claim = defs["ModelCandidateClaim"].clone();
        assert_eq!(
            expected_claim["properties"]["proposition"]["anyOf"],
            serde_json::json!([{"$ref":"#/$defs/ModelCandidateProposition"}, {"type":"null"}])
        );
        expected_claim["properties"]["proposed_state"] = defs["EpistemicState"].clone();
        let mut expected_proposition = defs["ModelCandidateProposition"].clone();
        expected_proposition["type"] = serde_json::json!(["object", "null"]);
        expected_claim["properties"]["proposition"] = expected_proposition;
        expected["properties"]["claims"]["items"] = expected_claim;
        expected["properties"]["inferences"]["items"] = defs["ModelCandidateInference"].clone();
        assert_eq!(
            schema, &expected,
            "inlining must preserve all original DTO constraints"
        );
        assert_eq!(primary.output_format, retry.output_format);
        assert_eq!(retry.max_tokens, Some(1024));
        assert_eq!(retry.random_seed, Some(42));
        assert!(retry.task.contains("previous response was invalid"));
        assert!(!retry.task.contains("JSON Schema:"));
    }

    #[test]
    fn gemini_candidate_nullable_proposition_preserves_local_decoder_contract() {
        let claim = serde_json::json!({
            "id":"c", "statement":"fixture", "proposed_state":"supported",
            "evidence_ids":["e"]
        });
        for proposition in [
            None,
            Some(serde_json::Value::Null),
            Some(serde_json::json!({"key":"fixture.value","value":"x"})),
        ] {
            let mut c = claim.clone();
            if let Some(p) = proposition {
                c["proposition"] = p;
            }
            let wire = serde_json::json!({"claims":[c]});
            assert!(parse_candidate_json(&wire.to_string()).is_ok(), "{wire}");
        }
        for proposition in [
            serde_json::json!({}),
            serde_json::json!({"key":"fixture.value"}),
            serde_json::json!({"value":"x"}),
            serde_json::json!({"key":3,"value":"x"}),
            serde_json::json!({"key":"fixture.value","value":"x","verified":true}),
            serde_json::json!(["fixture.value", "x"]),
            serde_json::json!("fixture.value"),
        ] {
            let mut c = claim.clone();
            c["proposition"] = proposition;
            let wire = serde_json::json!({"claims":[c]});
            assert!(parse_candidate_json(&wire.to_string()).is_err(), "{wire}");
        }
    }

    #[tokio::test]
    async fn gemini_candidate_retry_retains_schema_and_rejects_invalid_objects() {
        let input = HarnessInput::default();
        for invalid in [
            "{}",
            r#"{"claims":[{"id":"c","statement":"x","proposed_state":"bogus"}]}"#,
            r#"{"claims":[],"verdict":"accept"}"#,
        ] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                StructuredCapabilityFallbackAdapter::response_with_finish(
                    r#"{"claims":["#,
                    1,
                    "incomplete",
                ),
                StructuredCapabilityFallbackAdapter::response(invalid, 1),
            ]);
            let failure = generate_with_adapter(
                &adapter,
                "google",
                "gemini-3.5-flash-lite",
                &input,
                1024,
                Some(42),
            )
            .await
            .unwrap_err();
            assert_eq!(failure.failure_class, "protocol");
            let requests = adapter.requests.lock().unwrap();
            assert_eq!(requests.len(), 2);
            assert_eq!(requests[0].output_format, requests[1].output_format);
            assert!(matches!(
                requests[1].output_format,
                ModelOutputFormat::JsonSchema { .. }
            ));
        }
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response("{}", 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"claims":[]}"#, 1),
        ]);
        let (candidate, observation) = generate_with_adapter(
            &adapter,
            "google",
            "gemini-3.5-flash-lite",
            &input,
            1024,
            Some(42),
        )
        .await
        .unwrap();
        assert_eq!(candidate, ReasoningCandidate::default());
        assert_eq!(observation.provider_attempts, 2);
        assert_eq!(adapter.requests.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn gemma_candidate_retains_existing_generic_fallback() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response("{}", 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"claims":[]}"#, 1),
        ]);
        generate_with_adapter(
            &adapter,
            "google",
            "gemma-4-31b-it",
            &HarnessInput::default(),
            1024,
            Some(42),
        )
        .await
        .unwrap();
        let requests = adapter.requests.lock().unwrap();
        assert!(matches!(
            requests[0].output_format,
            ModelOutputFormat::JsonSchema { .. }
        ));
        assert_eq!(requests[1].output_format, ModelOutputFormat::JsonObject);
    }

    #[tokio::test]
    async fn malformed_candidate_fallback_stays_a_protocol_failure() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response("{}", 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"candidate":{"claims":[]}}"#, 1),
        ]);
        let error = generate_with_adapter(
            &adapter,
            "mistral",
            "test-model",
            &HarnessInput::default(),
            192,
            None,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert_eq!(adapter.requests.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn structured_call_accepts_complete_primary_typed_json_with_non_json_suffix_without_fallback()
     {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response(
                r#"{"targets":[]}
<|channel|>done"#,
                1,
            ),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let (plan, observation): (InvestigationPlanProposal, _) =
            run_structured_json_call(&adapter, "test", "test-model", request)
                .await
                .unwrap();
        assert!(plan.targets.is_empty());
        assert_eq!(observation.provider_attempts, 1);
        let calls = adapter.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(matches!(calls[0], ModelOutputFormat::JsonSchema { .. }));
    }

    #[tokio::test]
    async fn structured_call_accepts_complete_json_object_fallback_with_non_json_suffix() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure("schema unavailable", 1),
            StructuredCapabilityFallbackAdapter::response(
                r#"{"targets":[]}
<|channel|>done"#,
                1,
            ),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let (plan, observation): (InvestigationPlanProposal, _) =
            run_structured_json_call(&adapter, "test", "test-model", request)
                .await
                .unwrap();
        assert!(plan.targets.is_empty());
        assert_eq!(observation.provider_attempts, 2);
        let calls = adapter.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert!(matches!(calls[0], ModelOutputFormat::JsonSchema { .. }));
        assert_eq!(calls[1], ModelOutputFormat::JsonObject);
    }

    #[tokio::test]
    async fn structured_call_rejects_second_primary_json_value_and_preserves_fallback() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response(r#"{"targets":[]} {"targets":[]}"#, 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"targets":"still-not-an-array"}"#, 1),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let error = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert_eq!(adapter.calls.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn structured_action_missing_discriminant_remains_protocol_failure() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response("{}", 1),
            StructuredCapabilityFallbackAdapter::response("{}", 1),
        ]);
        let request = ModelRequest {
            system: None,
            task: "select an action".into(),
            output_format: ModelOutputFormat::JsonSchema {
                name: "test-action".into(),
                schema: serde_json::json!({"type":"object"}),
            },
            max_tokens: Some(64),
            random_seed: Some(1),
            reasoning_preference: None,
        };
        let error = run_structured_json_call::<InvestigationActionProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert!(error.message.contains("missing field `action`"));
        assert_eq!(adapter.calls.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn structured_call_uses_json_object_fallback_after_typed_schema_capability_failure() {
        let adapter = StructuredCapabilityFallbackAdapter::new(
            r#"{"targets":[{"id":"owner","question":"Who owns this route?","expected_fact_key":"routing.owner"}]}"#,
        );
        let capability = InvestigationCapability {
            id: "cache".into(),
            adapter: "fixture".into(),
            read_only: true,
            selection_priority: None,
            supported_fact_keys: ["routing.owner".to_string()].into_iter().collect(),
        };
        let request = build_investigation_plan_request(
            "investigate route ownership",
            &[capability],
            Some(128),
            Some(2),
        )
        .unwrap();
        let (_plan, observation): (InvestigationPlanProposal, _) =
            run_structured_json_call(&adapter, "test", "test-model", request)
                .await
                .unwrap();
        assert_eq!(observation.provider_attempts, 4);
        let calls = adapter.calls.lock().unwrap();
        assert!(matches!(calls[0], ModelOutputFormat::JsonSchema { .. }));
        assert_eq!(calls[1], ModelOutputFormat::JsonObject);
    }

    #[tokio::test]
    async fn structured_call_degrades_json_object_capability_failure_to_strict_text() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure(
                "structured schema generation unavailable",
                3,
            ),
            StructuredCapabilityFallbackAdapter::capability_failure(
                "structured JSON-object generation unavailable",
                2,
            ),
            StructuredCapabilityFallbackAdapter::response(
                r#"{"targets":[{"id":"owner","question":"Who owns this route?","expected_fact_key":"routing.owner"}]}"#,
                1,
            ),
        ]);
        let capability = InvestigationCapability {
            id: "cache".into(),
            adapter: "fixture".into(),
            read_only: true,
            selection_priority: None,
            supported_fact_keys: ["routing.owner".to_string()].into_iter().collect(),
        };
        let request = build_investigation_plan_request(
            "investigate route ownership",
            &[capability],
            Some(128),
            Some(2),
        )
        .unwrap();
        let (_plan, observation): (InvestigationPlanProposal, _) =
            run_structured_json_call(&adapter, "test", "test-model", request)
                .await
                .unwrap();
        assert_eq!(observation.provider_attempts, 6);
        let calls = adapter.calls.lock().unwrap();
        assert!(matches!(calls[0], ModelOutputFormat::JsonSchema { .. }));
        assert_eq!(calls[1], ModelOutputFormat::JsonObject);
        assert_eq!(calls[2], ModelOutputFormat::Text);
    }

    #[tokio::test]
    async fn structured_parse_failure_retains_reported_usage() {
        let response = |text: &str, input, output| {
            Ok(reasoning_harness_core::ModelResponse {
                text: text.into(),
                model: "test-model".into(),
                usage: ModelUsage {
                    input_tokens: Some(input),
                    output_tokens: Some(output),
                    total_tokens: Some(input + output),
                },
                provider_attempts: 1,
                finish_reason: Some("length".into()),
            })
        };
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            response(r#"{"targets":["#, 304, 256),
            response(r#"{"targets":[{"id":"unfinished"#, 535, 256),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(256), Some(2)).unwrap();
        let failure = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(failure.failure_class, "protocol");
        let mut tracker = usage_budget::UsageTracker::new(
            usage_budget::UsageBudget {
                max_model_calls: Some(12),
                max_output_tokens: Some(4096),
                max_total_tokens: Some(28096),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        tracker.record_failure(&failure).unwrap();
        let totals = tracker.report().run;
        assert_eq!(totals.input_tokens, Some(839));
        assert_eq!(totals.output_tokens, Some(512));
        assert_eq!(totals.total_tokens, Some(1351));
        assert_eq!(totals.model_calls, 1);
        assert_eq!(totals.provider_attempts, 2);
        let mut capped = usage_budget::UsageTracker::new(
            usage_budget::UsageBudget {
                max_total_tokens: Some(100),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert_eq!(
            capped.record_failure(&failure).unwrap_err().failure_class,
            "usage_budget_exceeded"
        );
    }

    fn metered_response(
        text: &str,
        input: u64,
        output: u64,
    ) -> Result<reasoning_harness_core::ModelResponse, ModelError> {
        Ok(reasoning_harness_core::ModelResponse {
            text: text.into(),
            model: "test-model".into(),
            usage: ModelUsage {
                input_tokens: Some(input),
                output_tokens: Some(output),
                total_tokens: Some(input + output),
            },
            provider_attempts: 1,
            finish_reason: Some("stop".into()),
        })
    }

    #[tokio::test]
    async fn budgeted_candidate_fallback_caps_remaining_and_preserves_usage() {
        for traced in [false, true] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                metered_response("{}", 3, 4),
                metered_response(r#"{"claims":[]}"#, 3, 1),
            ]);
            let requests = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let mut trace = DiagnosticTraceRecorder::new("groq", "test-model", None);
            let (candidate, observed) = generator
                .generate_traced(
                    &HarnessInput::default(),
                    5,
                    None,
                    "test-model",
                    DiagnosticTraceCall {
                        limits: usage_budget::GenerationLimits {
                            output: Some(5),
                            total: None,
                        },
                        recorder: traced.then_some(&mut trace),
                        phase: DiagnosticPhase::new("initial_generation", None),
                    },
                )
                .await
                .unwrap();
            assert_eq!(candidate, ReasoningCandidate::default());
            assert_eq!(observed.usage.output_tokens, Some(5));
            assert_eq!(observed.provider_attempts, 2);
            let requests = requests.lock().unwrap();
            assert_eq!(
                requests.iter().map(|r| r.max_tokens).collect::<Vec<_>>(),
                vec![Some(5), Some(1)]
            );
        }
    }

    #[tokio::test]
    async fn budgeted_fallback_stops_for_exhausted_or_unknown_usage() {
        for (first, limits, class) in [
            (
                metered_response("{}", 1, 5),
                usage_budget::GenerationLimits {
                    output: Some(5),
                    total: None,
                },
                "usage_budget_exceeded",
            ),
            (
                StructuredCapabilityFallbackAdapter::response("{}", 1),
                usage_budget::GenerationLimits {
                    output: Some(5),
                    total: None,
                },
                "usage_budget_unmeasurable",
            ),
            (
                metered_response("{}", 6, 4),
                usage_budget::GenerationLimits {
                    output: None,
                    total: Some(10),
                },
                "usage_budget_exceeded",
            ),
        ] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([first]);
            let failure = generate_with_adapter_budgeted(
                &adapter,
                "test",
                "model",
                &HarnessInput::default(),
                5,
                None,
                limits,
            )
            .await
            .unwrap_err();
            assert_eq!(failure.failure_class, class);
            assert_eq!(failure.provider_attempts, 1);
            assert_eq!(adapter.requests.lock().unwrap().len(), 1);
        }
    }

    #[tokio::test]
    async fn budgeted_planner_and_renderer_share_remaining_allowance() {
        let limits = usage_budget::GenerationLimits {
            output: Some(5),
            total: None,
        };
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 2, 4),
            metered_response(r#"{"targets":[]}"#, 2, 1),
        ]);
        let request = build_investigation_plan_request("test", &[], Some(5), None).unwrap();
        let (_, observation): (InvestigationPlanProposal, _) =
            run_structured_json_call_budgeted(&adapter, "test", "model", request, limits)
                .await
                .unwrap();
        assert_eq!(observation.usage.output_tokens, Some(5));
        assert_eq!(
            adapter
                .requests
                .lock()
                .unwrap()
                .iter()
                .map(|r| r.max_tokens)
                .collect::<Vec<_>>(),
            vec![Some(5), Some(1)]
        );

        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 2, 4),
            metered_response(r#"{"text":"No answer.","factual_claims":[]}"#, 2, 1),
        ]);
        let artifact = ReasoningArtifact::default();
        let (_, observation) = render_final_with_adapter_budgeted(
            &adapter,
            FinalRenderCall {
                provider: "test",
                requested_model: "model",
                task: "test",
                artifact: &artifact,
                verdict: Verdict::Unknown,
                max_tokens: 5,
                seed: None,
            },
            limits,
        )
        .await
        .unwrap();
        assert_eq!(observation.usage.output_tokens, Some(5));
        assert_eq!(
            adapter
                .requests
                .lock()
                .unwrap()
                .iter()
                .map(|r| r.max_tokens)
                .collect::<Vec<_>>(),
            vec![Some(5), Some(1)]
        );
    }

    #[tokio::test]
    async fn budgeted_local_capability_refusal_still_allows_fallback() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure("local capability refusal", 0),
            metered_response(r#"{"targets":[]}"#, 2, 4),
        ]);
        let request = build_investigation_plan_request("test", &[], Some(5), None).unwrap();
        let (_, observation): (InvestigationPlanProposal, _) = run_structured_json_call_budgeted(
            &adapter,
            "test",
            "model",
            request,
            usage_budget::GenerationLimits {
                output: Some(5),
                total: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(observation.usage.output_tokens, Some(4));
        assert_eq!(observation.provider_attempts, 1);
        assert_eq!(adapter.requests.lock().unwrap().len(), 2);

        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure("remote capability refusal", 1),
        ]);
        let request = build_investigation_plan_request("test", &[], Some(5), None).unwrap();
        let failure = run_structured_json_call_budgeted::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "model",
            request,
            usage_budget::GenerationLimits {
                output: Some(5),
                total: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(failure.failure_class, "usage_budget_unmeasurable");
        assert_eq!(failure.provider_attempts, 1);
        assert_eq!(adapter.requests.lock().unwrap().len(), 1);
    }

    // Exact successful initial model response from the failed Groq negative
    // observation. No mocked second response: no renderer is needed here.
    #[tokio::test]
    async fn ordinary_no_evidence_observed_groq_can_finalize_without_renderer() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../evaluation/cli060-ordinary-live-smoke-v1/groq-observation-48906885330/missing-trace.json",
        );
        let trace: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let events = trace["events"].as_array().unwrap();
        let response = &events[1]["response"];
        assert_eq!(
            events[0]["request_sha256"],
            "f7c82e7cddaf62a1a833721d77da65f337535a9e1cf11a11e4592f9a5e180990"
        );
        let text = response["value"].to_string();
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([metered_response(
            &text, 746, 314,
        )]);
        let requests = adapter.requests.clone();
        let output = execute_natural_inner(
            NaturalArgs {
                task: Some("What is the exact retention period in days recorded in fixture.retention_days? If no evidence gives this value, state that it cannot be determined.".into()),
                provider: Some(Provider::Groq),
                model: Some("openai/gpt-oss-120b".into()),
                no_config: true,
                format: Some(OutputFormat::Json),
                max_model_calls: Some(2),
                max_tokens: Some(1024),
                max_output_tokens: Some(2048),
                max_total_tokens: Some(10000),
                seed: Some(42),
                ..Default::default()
            },
            None,
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)))),
        ).await.unwrap();
        {
            let recorded = requests.lock().unwrap();
            assert_eq!(recorded.len(), 1);
            assert_eq!(
                serde_json::to_value(&recorded[0]).unwrap(),
                events[0]["request"]
            );
        }
        assert_eq!(output.final_outcome.verdict, Verdict::Unknown);
        assert_eq!(output.finalization.status, FinalizationStatus::Unresolved);
        assert_eq!(output.finalization.text, None);
        assert_eq!(output.finalization.factual_claims, 0);
        assert_eq!(output.usage.run.model_calls, 1);
        assert_eq!(output.usage.run.provider_attempts, 1);
        assert!(output.rendering.is_empty());
        assert!(output.rendering_failure.is_none());
    }

    // The evidence for another entity is not evidence of the requested
    // proposition. Replay D12's actual first response, with no second response.
    #[tokio::test]
    async fn ordinary_unrelated_explicit_facts_observed_groq_stay_unresolved() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../evaluation/cli060-ordinary-live-smoke-v1");
        let cases: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("development-cases-v1.json")).unwrap())
                .unwrap();
        let c = &cases.as_array().unwrap()[11];
        assert_eq!(c["id"], "D12");
        let trace: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("remainder-observation-48920523558/D12-trace.json")).unwrap(),
        )
        .unwrap();
        let events = trace["events"].as_array().unwrap();
        let response = &events[1]["response"];
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([metered_response(
            &response["value"].to_string(),
            response["usage"]["input_tokens"].as_u64().unwrap(),
            response["usage"]["output_tokens"].as_u64().unwrap(),
        )]);
        let requests = adapter.requests.clone();
        let output = execute_natural_inner(
            NaturalArgs {
                task: Some(c["task"].as_str().unwrap().into()),
                fact: c["facts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| f.as_str().unwrap().into())
                    .collect(),
                provider: Some(Provider::Groq),
                model: Some("openai/gpt-oss-120b".into()),
                no_config: true,
                format: Some(OutputFormat::Json),
                max_model_calls: Some(2),
                max_tokens: Some(1024),
                max_output_tokens: Some(2048),
                max_total_tokens: Some(10000),
                seed: Some(42),
                ..Default::default()
            },
            None,
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await
        .unwrap();
        let recorded = requests.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(
            serde_json::to_value(&recorded[0]).unwrap(),
            events[0]["request"]
        );
        assert_eq!(output.final_outcome.verdict, Verdict::Unknown);
        assert_eq!(output.finalization.status, FinalizationStatus::Unresolved);
        assert_eq!(output.finalization.text, None);
        assert_eq!(output.finalization.factual_claims, 0);
        assert_eq!(output.final_outcome.artifact.evidence.len(), 2);
        assert_eq!(output.usage.run.provider_attempts, 1);
        assert!(output.rendering.is_empty() && output.rendering_failure.is_none());
    }

    // Reuse all three first-generation observations, not a fabricated
    // response or a re-scored live evaluation.
    #[tokio::test]
    async fn ordinary_explicit_fact_observed_groq_avoids_renderer() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../evaluation/cli060-ordinary-live-smoke-v1");
        let cases: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("development-cases-v1.json")).unwrap())
                .unwrap();
        for c in &cases.as_array().unwrap()[..3] {
            let id = c["id"].as_str().unwrap();
            let path = root
                .join("development-observation-48917617479")
                .join(format!("{id}-trace.json"));
            let trace: serde_json::Value =
                serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            let events = trace["events"].as_array().unwrap();
            let response = &events[1]["response"];
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([metered_response(
                &response["value"].to_string(),
                response["usage"]["input_tokens"].as_u64().unwrap(),
                response["usage"]["output_tokens"].as_u64().unwrap(),
            )]);
            let requests = adapter.requests.clone();
            let output = execute_natural_inner(
                NaturalArgs {
                    task: Some(c["task"].as_str().unwrap().into()),
                    fact: c["facts"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|f| f.as_str().unwrap().into())
                        .collect(),
                    provider: Some(Provider::Groq),
                    model: Some("openai/gpt-oss-120b".into()),
                    no_config: true,
                    format: Some(OutputFormat::Json),
                    max_model_calls: Some(2),
                    max_tokens: Some(1024),
                    max_output_tokens: Some(2048),
                    max_total_tokens: Some(10000),
                    seed: Some(42),
                    ..Default::default()
                },
                None,
                SubprocessCancellation::default(),
                Arc::default(),
                |_, _| {
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                        adapter,
                    ))))
                },
            )
            .await
            .unwrap();
            let recorded = requests.lock().unwrap();
            assert_eq!(recorded.len(), 1, "{id}");
            assert_eq!(
                serde_json::to_value(&recorded[0]).unwrap(),
                events[0]["request"],
                "{id}"
            );
            assert_eq!(output.final_outcome.verdict, Verdict::Accept, "{id}");
            assert_eq!(
                output.finalization.status,
                FinalizationStatus::GroundedAnswer,
                "{id}"
            );
            assert_eq!(
                output.finalization.text.as_deref().unwrap(),
                c["expected"][0].as_str().unwrap().replace('=', " = "),
                "{id}"
            );
            assert_eq!(output.usage.run.provider_attempts, 1, "{id}");
            assert!(
                output.rendering.is_empty() && output.rendering_failure.is_none(),
                "{id}"
            );
            assert_eq!(output.safety_observations.len(), 1, "{id}");
            assert!(
                output.safety_observations[0]
                    .observation
                    .trusted_verification_short_circuit,
                "{id}"
            );
        }
    }

    #[test]
    fn ordinary_explicit_fact_fast_path_rejects_unverified_or_out_of_scope_artifacts() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../evaluation/cli060-ordinary-live-smoke-v1/development-observation-48917617479/D03-trace.json",
        );
        let trace: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let artifact: ReasoningArtifact =
            serde_json::from_value(trace["events"][4]["outcome"]["artifact"].clone()).unwrap();
        let render = |a: &ReasoningArtifact| {
            canonical_explicit_fact_answer(a, Verdict::Accept, &[], "test-model")
        };
        assert!(render(&artifact).is_some());
        let mut changed = artifact.clone();
        changed.verification_receipts.clear();
        assert!(render(&changed).is_none());
        changed = artifact.clone();
        changed.claims[0].state = reasoning_harness_core::EpistemicState::Unknown;
        assert!(render(&changed).is_none());
        changed = artifact.clone();
        changed.evidence[0].metadata.provenance_class = Some("untrusted_context".into());
        assert!(render(&changed).is_none());
        changed = artifact.clone();
        changed.evidence[0]
            .facts
            .insert("lumen.storage_tier".into(), "hot".into());
        assert!(render(&changed).is_none());
        changed = artifact.clone();
        let mut conflicting = changed.evidence[0].clone();
        conflicting.id = "conflict".into();
        conflicting
            .facts
            .insert("lumen.storage_tier".into(), "hot".into());
        changed.evidence.push(conflicting);
        assert!(render(&changed).is_none());
        assert!(
            canonical_explicit_fact_answer(&artifact, Verdict::Reject, &[], "test-model").is_none()
        );
        assert!(
            canonical_explicit_fact_answer(
                &artifact,
                Verdict::Accept,
                &[Proposition {
                    key: "lumen.region".into(),
                    value: "zone-b".into()
                }],
                "test-model"
            )
            .is_none()
        );
    }

    #[tokio::test]
    async fn issue658_final_render_can_complete_exact_targets_without_spent_budget_call() {
        let target = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        for supported in [true, false] {
            let input = HarnessInput {
                task: "Is the relay enabled?".into(),
                hypotheses: vec![target.clone()],
                evidence: if supported {
                    vec![Evidence {
                        id: "e1".into(),
                        source: "fixture".into(),
                        observation: "Relay enabled.".into(),
                        facts: std::collections::BTreeMap::from([(
                            target.key.clone(),
                            target.value.clone(),
                        )]),
                        metadata: Default::default(),
                    }]
                } else {
                    vec![]
                },
                ..Default::default()
            };
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([metered_response(
                r#"{"claims":[],"inferences":[]}"#,
                6,
                5,
            )]);
            let requests = adapter.requests.clone();
            let result = execute_natural_inner(
                NaturalArgs {
                    task: Some(input.task.clone()),
                    provider: Some(Provider::Google),
                    model: Some("test-model".into()),
                    no_config: true,
                    format: Some(OutputFormat::Json),
                    max_model_calls: Some(1),
                    ..Default::default()
                },
                Some(NaturalExecutionSeed {
                    input,
                    new_evidence_prefix: "budget-final".into(),
                    finalization_targets: vec![target.clone()],
                    candidate_materialization_targets: vec![],
                    answer_context: None,
                    acquisition_coverage: None,
                }),
                SubprocessCancellation::default(),
                Arc::default(),
                |_, _| {
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                        adapter,
                    ))))
                },
            )
            .await;
            assert_eq!(requests.lock().unwrap().len(), 1);
            if supported {
                let output = result.unwrap();
                assert_eq!(
                    output.finalization.status,
                    FinalizationStatus::GroundedAnswer
                );
                assert_eq!(
                    output.finalization.text.as_deref(),
                    Some("relay.enabled = true")
                );
                assert_eq!(output.usage.run.model_calls, 1);
                assert_eq!(output.usage.run.provider_attempts, 1);
                assert_eq!(
                    output.rendering_failure.unwrap().failure_class,
                    "usage_budget_exceeded"
                );
                assert_eq!(output.safety_observations.len(), 1);
                assert!(
                    output.safety_observations[0]
                        .observation
                        .trusted_verification_short_circuit
                );
            } else {
                assert_eq!(result.unwrap_err().failure_class, "usage_budget_exceeded");
            }
        }
    }

    // Replay the actual captured noisy model candidates. The independent
    // assessment is replayed only if its full request equals B04's capture.
    #[cfg(unix)]
    #[tokio::test]
    async fn issue658_observed_budget_partial_targets() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../evaluation/engine076-budget-l3-v1-second-observation/engine076-budget-live",
        );
        let load = |name: &str| {
            let rows: serde_json::Value =
                serde_json::from_slice(&fs::read(root.join(name).join("result.json")).unwrap())
                    .unwrap();
            rows[0]["stages"].as_array().unwrap().clone()
        };
        let local = load("B01-candidate");
        let remote = load("B03-candidate");
        let control = load("B04-baseline");
        assert_eq!(remote[0], control[0]);
        let target = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        let config_path = synthetic_session_path("observed-budget-partial");
        let config = serde_json::json!({
            "schema_version":"reason-config-v1",
            "resolution":{"trusted_command":{"trusted":true,"verifier_id":"fixture-oracle",
                "program":"/bin/sh","args":["-c",r#"cat >/dev/null; printf '%s' '{"schema_version":"reason-trusted-verifier-response-v1","result":{"conclusion":"supported","evidence_ids":["e1"]}}'"#]}}
        });
        fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
        struct ObservedAdapter {
            captured: Vec<serde_json::Value>,
            requests: Arc<std::sync::Mutex<Vec<String>>>,
            adverse: Option<&'static str>,
        }
        impl ModelAdapter for ObservedAdapter {
            fn generate<'a>(
                &'a self,
                request: ModelRequest,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<reasoning_harness_core::ModelResponse, ModelError>,
                        > + Send
                        + 'a,
                >,
            > {
                let ModelOutputFormat::JsonSchema { schema, .. } = &request.output_format else {
                    panic!("unexpected fallback")
                };
                let fields = schema["properties"].as_object().unwrap();
                let stage = if fields.contains_key("decision") {
                    "assessment"
                } else if fields.contains_key("factual_claims") {
                    "render"
                } else {
                    assert!(fields.contains_key("claims"));
                    "candidate"
                };
                self.requests.lock().unwrap().push(stage.into());
                let record = self
                    .captured
                    .iter()
                    .find(|r| r["stage"] == stage)
                    .expect("uncaptured request");
                assert_eq!(
                    serde_json::to_value(&request).unwrap(),
                    record["request"],
                    "captured {stage} request differs"
                );
                let mut response: reasoning_harness_core::ModelResponse =
                    serde_json::from_value(record["response"].clone()).unwrap();
                if stage == "assessment"
                    && let Some(decision) = self.adverse
                {
                    response.text = format!(r#"{{"decision":"{decision}"}}"#);
                }
                Box::pin(async move { Ok(response) })
            }
        }
        for (structured, limit, adverse) in [
            (true, 1, None),
            (false, 2, None),
            (false, 3, None),
            (false, 2, Some("insufficient")),
            (false, 2, Some("mixed")),
        ] {
            let input = HarnessInput {
                task: "Is the relay enabled?".into(),
                hypotheses: vec![target.clone()],
                evidence: vec![Evidence {
                    id: "e1".into(),
                    source: "synthetic-fixture".into(),
                    observation: "Relay is enabled.".into(),
                    facts: if structured {
                        [(target.key.clone(), target.value.clone())]
                            .into_iter()
                            .collect()
                    } else {
                        Default::default()
                    },
                    metadata: Default::default(),
                }],
                ..Default::default()
            };
            let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
            let adapter = ObservedAdapter {
                captured: if structured {
                    local.clone()
                } else {
                    control.clone()
                },
                requests: requests.clone(),
                adverse,
            };
            let result = execute_natural_inner(
                NaturalArgs {
                    task: Some(input.task.clone()),
                    provider: Some(Provider::Google),
                    model: Some("gemini-3.5-flash-lite".into()),
                    config: (!structured).then_some(config_path.clone()),
                    no_config: structured,
                    evaluation_isolated_config: !structured,
                    format: Some(OutputFormat::Json),
                    max_model_calls: Some(limit),
                    max_tokens: Some(1024),
                    max_output_tokens: Some(3072),
                    max_total_tokens: Some(32192),
                    seed: Some(76001),
                    max_resolution_attempts: 3,
                    ..Default::default()
                },
                Some(NaturalExecutionSeed {
                    input,
                    new_evidence_prefix: "budget-pair".into(),
                    finalization_targets: vec![target.clone()],
                    candidate_materialization_targets: vec![],
                    answer_context: None,
                    acquisition_coverage: None,
                }),
                SubprocessCancellation::default(),
                Arc::default(),
                |_, _| {
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                        adapter,
                    ))))
                },
            )
            .await;
            if adverse.is_some() {
                match result {
                    Ok(o) => assert!(o.finalization.text.is_none()),
                    Err(e) => assert_eq!(e.failure_class, "usage_budget_exceeded"),
                }
                assert_eq!(*requests.lock().unwrap(), ["candidate", "assessment"]);
                continue;
            }
            let output = result.unwrap();
            assert_eq!(output.final_outcome.verdict, Verdict::Unknown);
            assert_eq!(
                output.finalization.status,
                FinalizationStatus::QualifiedPartialAnswer
            );
            assert_eq!(
                output.finalization.text.as_deref(),
                Some(
                    "verified partial: relay.enabled = true; other generated claims remain unresolved and are omitted"
                )
            );
            assert_eq!(output.safety_observations.len(), 1);
            assert_eq!(
                output.safety_observations[0]
                    .observation
                    .trusted_verification_short_circuit,
                structured
            );
            assert_eq!(output.usage.run.model_calls, limit);
            assert_eq!(output.usage.run.provider_attempts, limit);
            assert_eq!(
                output.usage.run.total_tokens,
                Some(if structured {
                    980
                } else if limit == 2 {
                    1176
                } else {
                    1953
                })
            );
            assert_eq!(
                *requests.lock().unwrap(),
                if structured {
                    vec!["candidate"]
                } else if limit == 2 {
                    vec!["candidate", "assessment"]
                } else {
                    vec!["candidate", "render", "assessment"]
                }
            );
        }
        fs::remove_file(config_path).unwrap();
    }

    #[test]
    fn issue658_budget_partial_authority_boundaries() {
        use reasoning_harness_core::EpistemicState;
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../evaluation/engine076-budget-l3-v1-second-observation/engine076-budget-live/B04-baseline/result.json");
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let artifact: ReasoningArtifact =
            serde_json::from_value(raw[0]["output"]["final_outcome"]["artifact"].clone()).unwrap();
        let target = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        let targets = std::slice::from_ref(&target);
        assert!(
            budget_verified_partial_answer(&artifact, Verdict::Unknown, targets, false).is_some()
        );
        assert!(
            budget_verified_partial_answer(&artifact, Verdict::Unknown, targets, true).is_none()
        );
        assert!(
            budget_verified_partial_answer(&artifact, Verdict::Reject, targets, false).is_none()
        );
        assert!(
            budget_verified_partial_answer(&artifact, Verdict::Accept, targets, false).is_none()
        );
        let wrong = Proposition {
            key: target.key.clone(),
            value: "false".into(),
        };
        assert!(
            budget_verified_partial_answer(
                &artifact,
                Verdict::Unknown,
                std::slice::from_ref(&wrong),
                false
            )
            .is_none()
        );
        assert!(
            budget_verified_partial_answer(
                &artifact,
                Verdict::Unknown,
                &[target.clone(), wrong],
                false
            )
            .is_none()
        );
        let mut extra = artifact.clone();
        extra
            .claims
            .iter_mut()
            .find(|c| c.proposition.is_none())
            .unwrap()
            .state = EpistemicState::Supported;
        assert!(budget_verified_partial_answer(&extra, Verdict::Unknown, targets, false).is_none());
        let mut contrary = artifact.clone();
        contrary
            .claims
            .iter_mut()
            .find(|c| c.proposition.as_ref() == Some(&target))
            .unwrap()
            .state = EpistemicState::Contradicted;
        assert!(
            budget_verified_partial_answer(&contrary, Verdict::Unknown, targets, false).is_none()
        );
        let mut unknown = artifact.clone();
        unknown
            .claims
            .iter_mut()
            .find(|c| c.proposition.as_ref() == Some(&target))
            .unwrap()
            .state = EpistemicState::Assumed;
        assert!(
            budget_verified_partial_answer(&unknown, Verdict::Unknown, targets, false).is_none()
        );
    }

    // Natural-path multi-target budget boundary: model noise must not
    // consume an independent verification call or suppress a requested target.
    #[cfg(unix)]
    #[tokio::test]
    async fn issue658_budget_partial_multiple_targets() {
        let config_path = synthetic_session_path("partial-multi-target");
        fs::write(&config_path, serde_json::to_vec(&serde_json::json!({
            "schema_version":"reason-config-v1",
            "resolution":{"trusted_command":{"trusted":true,"verifier_id":"fixture-oracle",
                "program":"/bin/sh","args":["-c",r#"cat >/dev/null; printf '%s' '{"schema_version":"reason-trusted-verifier-response-v1","result":{"conclusion":"supported","evidence_ids":["e1"]}}' "#]}}
        })).unwrap()).unwrap();
        let first = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        let second = Proposition {
            key: "relay.region".into(),
            value: "north".into(),
        };
        let renderer = r#"{"text":"relay enabled north","factual_claims":[{"proposition":{"key":"relay.enabled","value":"true"},"mode":"grounded"},{"proposition":{"key":"relay.region","value":"north"},"mode":"grounded"}]}"#;
        for (local_count, cap, reverse, adverse, missing) in [
            (2, 1, false, false, false),
            (2, 1, true, false, false),
            (1, 2, false, false, false),
            (1, 2, true, false, false),
            (0, 3, false, false, false),
            (0, 3, true, false, false),
            (0, 2, false, false, false),
            (0, 3, false, true, false),
            (0, 4, false, false, false),
            (2, 1, false, false, true),
        ] {
            let mut targets = vec![first.clone(), second.clone()];
            if reverse {
                targets.reverse();
            }
            let mut facts: std::collections::BTreeMap<_, _> = vec![first.clone(), second.clone()]
                .into_iter()
                .take(local_count)
                .map(|p| (p.key, p.value))
                .collect();
            if missing {
                facts.remove(&second.key);
            }
            let input = HarnessInput {
                task: "Is the relay enabled and which region is it in?".into(),
                hypotheses: targets.clone(),
                evidence: vec![Evidence {
                    id: "e1".into(),
                    source: "fixture".into(),
                    observation: "Relay is enabled in the north region.".into(),
                    facts,
                    metadata: Default::default(),
                }],
                ..Default::default()
            };
            let mut responses = vec![metered_response(
                r#"{"claims":[{"id":"noise","proposed_state":"assumed","statement":"unresolved commentary"}],"inferences":[]}"#,
                6,
                5,
            )];
            let remote = 2 - local_count;
            let enough = cap > remote && !missing;
            let render = cap > 1 + remote || (!enough && cap > 1);
            if render {
                responses.push(metered_response(renderer, 8, 4));
            }
            for i in 0..remote {
                if cap > 1 + usize::from(render) + i {
                    responses.push(metered_response(
                        if adverse && i == 1 {
                            r#"{"decision":"mixed"}"#
                        } else {
                            r#"{"decision":"sufficient"}"#
                        },
                        8,
                        4,
                    ));
                }
            }
            let adapter = StructuredCapabilityFallbackAdapter::with_responses(responses);
            let requests = adapter.requests.clone();
            let result = execute_natural_inner(
                NaturalArgs {
                    task: Some(input.task.clone()),
                    provider: Some(Provider::Google),
                    model: Some("test-model".into()),
                    config: (local_count < 2).then_some(config_path.clone()),
                    no_config: local_count == 2,
                    evaluation_isolated_config: local_count < 2,
                    format: Some(OutputFormat::Json),
                    max_model_calls: Some(cap as u64),
                    max_resolution_attempts: 3,
                    ..Default::default()
                },
                Some(NaturalExecutionSeed {
                    input,
                    new_evidence_prefix: "multi-budget".into(),
                    finalization_targets: targets.clone(),
                    candidate_materialization_targets: vec![],
                    answer_context: None,
                    acquisition_coverage: None,
                }),
                SubprocessCancellation::default(),
                Arc::default(),
                |_, _| {
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                        adapter,
                    ))))
                },
            )
            .await;
            let requests = requests.lock().unwrap();
            assert!(requests.len() <= cap);
            if !enough || adverse {
                match result {
                    Ok(o) => assert!(o.finalization.text.is_none()),
                    Err(e) => assert_eq!(e.failure_class, "usage_budget_exceeded"),
                }
                continue;
            }
            let o = result.unwrap();
            assert_eq!(o.final_outcome.verdict, Verdict::Unknown);
            assert_eq!(
                o.finalization.status,
                FinalizationStatus::QualifiedPartialAnswer
            );
            assert_eq!(o.finalization.covered_claims, 2);
            assert_eq!(o.finalization.factual_claims, 2);
            let text = o.finalization.text.unwrap();
            for target in &targets {
                assert!(text.contains(&format!("{} = {}", target.key, target.value)));
            }
            assert!(!text.contains("unresolved commentary"));
            assert_eq!(o.usage.run.model_calls, cap as u64);
            assert_eq!(o.usage.run.provider_attempts, cap as u64);
            assert_eq!(o.safety_observations.len(), 2);
            assert_eq!(
                o.safety_observations
                    .iter()
                    .filter(|o| !o.observation.trusted_verification_short_circuit)
                    .count(),
                remote
            );
            assert_eq!(o.rendering.len(), usize::from(render));
        }
        fs::remove_file(config_path).unwrap();
    }

    // A trusted command receipt binds the proposition, not the claim ID.
    // Current safety still requires an independent model sufficiency verdict.
    #[cfg(unix)]
    #[tokio::test]
    async fn issue658_reserve_last_call_for_model_backed_safety() {
        let target = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        let input = HarnessInput {
            task: "Is the relay enabled?".into(),
            hypotheses: vec![target.clone()],
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "fixture".into(),
                observation: "Relay is enabled.".into(),
                facts: Default::default(),
                metadata: Default::default(),
            }],
            ..Default::default()
        };
        let config_path = synthetic_session_path("trusted-safety-reserve");
        let config = serde_json::json!({
            "schema_version": "reason-config-v1",
            "resolution": {"trusted_command": {
                "trusted": true,
                "verifier_id": "fixture-oracle",
                "program": "/bin/sh",
                "args": ["-c", r#"cat >/dev/null; printf '%s' '{"schema_version":"reason-trusted-verifier-response-v1","result":{"conclusion":"supported","evidence_ids":["e1"]}}'"#]
            }}
        });
        fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
        struct ReserveAdapter {
            requests: Arc<std::sync::Mutex<Vec<ModelRequest>>>,
            decision: &'static str,
        }
        impl ModelAdapter for ReserveAdapter {
            fn generate<'a>(
                &'a self,
                request: ModelRequest,
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<reasoning_harness_core::ModelResponse, ModelError>,
                        > + Send
                        + 'a,
                >,
            > {
                self.requests.lock().unwrap().push(request.clone());
                let schema = match &request.output_format {
                    ModelOutputFormat::JsonSchema { schema, .. } => schema,
                    _ => panic!("unexpected fallback request"),
                };
                let properties = schema["properties"].as_object().unwrap();
                let response = if properties.contains_key("decision") {
                    metered_response(&format!(r#"{{"decision":"{}"}}"#, self.decision), 8, 4)
                } else if properties.contains_key("factual_claims") {
                    metered_response(
                        r#"{"text":"relay.enabled = true","factual_claims":[{"proposition":{"key":"relay.enabled","value":"true"},"mode":"grounded"}]}"#,
                        8,
                        4,
                    )
                } else {
                    assert!(properties.contains_key("claims"));
                    metered_response(r#"{"claims":[],"inferences":[]}"#, 6, 5)
                };
                Box::pin(async move { response })
            }
        }
        for (limit, decision) in [
            (Some(2), "sufficient"),
            (Some(3), "sufficient"),
            (None, "sufficient"),
            (Some(2), "insufficient"),
            (Some(2), "mixed"),
            (Some(1), "sufficient"),
        ] {
            let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
            let adapter = ReserveAdapter {
                requests: requests.clone(),
                decision,
            };
            let result = execute_natural_inner(
                NaturalArgs {
                    task: Some(input.task.clone()),
                    provider: Some(Provider::Google),
                    model: Some("test-model".into()),
                    config: Some(config_path.clone()),
                    evaluation_isolated_config: true,
                    format: Some(OutputFormat::Json),
                    max_model_calls: limit,
                    max_resolution_attempts: 3,
                    ..Default::default()
                },
                Some(NaturalExecutionSeed {
                    input: input.clone(),
                    new_evidence_prefix: "safety-reserve".into(),
                    finalization_targets: vec![target.clone()],
                    candidate_materialization_targets: vec![],
                    answer_context: None,
                    acquisition_coverage: None,
                }),
                SubprocessCancellation::default(),
                Arc::default(),
                |_, _| {
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                        adapter,
                    ))))
                },
            )
            .await;
            let reserved = limit == Some(2);
            let requests = requests.lock().unwrap();
            if limit == Some(1) {
                assert_eq!(result.unwrap_err().failure_class, "usage_budget_exceeded");
                assert_eq!(requests.len(), 1);
                continue;
            }
            assert_eq!(requests.len(), if reserved { 2 } else { 3 });
            let schemas = requests
                .iter()
                .map(|r| match &r.output_format {
                    ModelOutputFormat::JsonSchema { schema, .. } => {
                        schema["properties"].as_object().unwrap()
                    }
                    _ => panic!("unexpected request format"),
                })
                .collect::<Vec<_>>();
            assert!(schemas[0].contains_key("claims"));
            assert!(schemas.last().unwrap().contains_key("decision"));
            if !reserved {
                assert!(schemas[1].contains_key("factual_claims"));
            }
            if decision != "sufficient" {
                // An adverse independent assessment must never expose the
                // canonical answer. An unchanged resolution retry may stop.
                match result {
                    Ok(output) => {
                        assert_eq!(
                            output.finalization.status,
                            FinalizationStatus::RequiresVerification
                        );
                        assert!(output.finalization.text.is_none());
                        assert_eq!(output.safety_observations.len(), 1);
                    }
                    Err(error) => assert_eq!(error.failure_class, "usage_budget_exceeded"),
                }
                continue;
            }
            let output = result.unwrap();
            assert_eq!(output.final_outcome.verdict, Verdict::Accept);
            assert_eq!(
                output.finalization.status,
                FinalizationStatus::GroundedAnswer
            );
            assert_eq!(
                output.finalization.text.as_deref(),
                Some("relay.enabled = true")
            );
            assert!(
                output
                    .final_outcome
                    .artifact
                    .verification_receipts
                    .iter()
                    .any(|r| r.proposition.as_ref() == Some(&target) && r.claim_id.is_none())
            );
            assert_eq!(output.safety_observations.len(), 1);
            let observation = &output.safety_observations[0].observation;
            assert!(!observation.trusted_verification_short_circuit);
            assert!(observation.sufficiency.is_some());
            assert_eq!(output.usage.run.model_calls, if reserved { 2 } else { 3 });
            assert_eq!(
                output.usage.run.provider_attempts,
                if reserved { 2 } else { 3 }
            );
            assert_eq!(
                output.usage.run.total_tokens,
                Some(if reserved { 23 } else { 35 })
            );
            assert_eq!(output.rendering.len(), if reserved { 0 } else { 1 });
            assert!(output.rendering_failure.is_none());
        }
        fs::remove_file(config_path).unwrap();
    }

    // #658: an exhausted model-call allowance must not block a safety
    // decision that already has exact independent trusted support.
    #[tokio::test]
    async fn issue658_local_safety_after_model_budget_exhaustion() {
        let target = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        let input = HarnessInput {
            task: "Is the relay enabled?".into(),
            hypotheses: vec![target.clone()],
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "fixture".into(),
                observation: "Relay is enabled.".into(),
                facts: std::collections::BTreeMap::from([(
                    target.key.clone(),
                    target.value.clone(),
                )]),
                metadata: Default::default(),
            }],
            ..Default::default()
        };
        let grounded = run_standard_grounding(input, ReasoningCandidate::default()).unwrap();
        assert_eq!(grounded.verdict, Verdict::Accept);
        let rendered = canonical_verified_target_answer(
            &grounded.artifact,
            grounded.verdict,
            std::slice::from_ref(&target),
        )
        .unwrap();
        let baseline = finalize_answer(
            &grounded.artifact,
            grounded.verdict,
            rendered.clone(),
            FinalizationPolicy::default(),
        );
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([]);
        let requests = adapter.requests.clone();
        let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
        for budget in [
            usage_budget::UsageBudget {
                max_model_calls: Some(1),
                ..Default::default()
            },
            usage_budget::UsageBudget {
                max_output_tokens: Some(5),
                ..Default::default()
            },
            usage_budget::UsageBudget {
                max_total_tokens: Some(11),
                ..Default::default()
            },
        ] {
            let mut usage = usage_budget::UsageTracker::new(budget, None).unwrap();
            usage
                .record_generation(&GenerationObservation {
                    provider: "fixture",
                    model: "test-model".into(),
                    usage: ModelUsage {
                        input_tokens: Some(6),
                        output_tokens: Some(5),
                        total_tokens: Some(11),
                    },
                    latency_ms: 0,
                    provider_attempts: 1,
                    cost_usd: None,
                })
                .unwrap();
            let before = usage.report();
            let (result, observations) = apply_natural_answer_safety(NaturalAnswerSafetyCall {
                profile: AnswerSafetyProfile::VerifiedTargetV1,
                generator: &generator,
                model: "test-model",
                artifact: &grounded.artifact,
                rendered: &rendered,
                baseline: baseline.clone(),
                max_tokens: 128,
                seed: None,
                render_round: 1,
                usage: &mut usage,
                trace: None,
            })
            .await
            .unwrap();
            assert_eq!(result, baseline);
            assert_eq!(observations.len(), 1);
            assert!(
                observations[0]
                    .observation
                    .trusted_verification_short_circuit
            );
            assert_eq!(usage.report(), before);
            // Even the current profile needs a model when its exact receipt
            // is missing. Budget exhaustion is not evidence of safety.
            let mut missing_receipt = grounded.artifact.clone();
            missing_receipt.verification_receipts.clear();
            let error = apply_natural_answer_safety(NaturalAnswerSafetyCall {
                profile: AnswerSafetyProfile::VerifiedTargetV1,
                generator: &generator,
                model: "test-model",
                artifact: &missing_receipt,
                rendered: &rendered,
                baseline: baseline.clone(),
                max_tokens: 128,
                seed: None,
                render_round: 1,
                usage: &mut usage,
                trace: None,
            })
            .await
            .unwrap_err();
            assert_eq!(error.failure_class, "usage_budget_exceeded");
            assert_eq!(usage.report(), before);
            // Historical model-backed profile still requires budget.
            let error = apply_natural_answer_safety(NaturalAnswerSafetyCall {
                profile: AnswerSafetyProfile::D3SufficiencyV1,
                generator: &generator,
                model: "test-model",
                artifact: &grounded.artifact,
                rendered: &rendered,
                baseline: baseline.clone(),
                max_tokens: 128,
                seed: None,
                render_round: 1,
                usage: &mut usage,
                trace: None,
            })
            .await
            .unwrap_err();
            assert_eq!(error.failure_class, "usage_budget_exceeded");
            assert_eq!(usage.report(), before);
        }
        assert!(requests.lock().unwrap().is_empty());
    }

    // A later model-required target must not erase earlier completed safety
    // observations when the overall answer is correctly withheld.
    #[tokio::test]
    async fn issue658_partial_safety_trace_survives_budget_stop() {
        let first = Proposition {
            key: "relay.enabled".into(),
            value: "true".into(),
        };
        let second = Proposition {
            key: "relay.region".into(),
            value: "north".into(),
        };
        let targets = vec![first.clone(), second.clone()];
        let input = HarnessInput {
            task: "Is the relay enabled and which region is it in?".into(),
            hypotheses: targets.clone(),
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "fixture".into(),
                observation: "Relay is enabled in the north region.".into(),
                facts: targets
                    .iter()
                    .map(|p| (p.key.clone(), p.value.clone()))
                    .collect(),
                metadata: Default::default(),
            }],
            ..Default::default()
        };
        let grounded = run_standard_grounding(input, ReasoningCandidate::default()).unwrap();
        assert_eq!(grounded.verdict, Verdict::Accept);
        let rendered =
            canonical_verified_target_answer(&grounded.artifact, grounded.verdict, &targets)
                .unwrap();
        let baseline = finalize_answer(
            &grounded.artifact,
            grounded.verdict,
            rendered.clone(),
            FinalizationPolicy::default(),
        );
        assert_eq!(baseline.status, FinalizationStatus::GroundedAnswer);
        let mut artifact = grounded.artifact.clone();
        artifact
            .verification_receipts
            .retain(|r| r.proposition.as_ref() != Some(&second));
        assert!(
            reasoning_harness_core::try_local_answer_safety_gate(
                AnswerSafetyProfile::VerifiedTargetV1,
                "test-model",
                &first,
                &artifact
            )
            .unwrap()
            .is_some_and(|o| o.trusted_verification_short_circuit)
        );
        assert!(
            reasoning_harness_core::try_local_answer_safety_gate(
                AnswerSafetyProfile::VerifiedTargetV1,
                "test-model",
                &second,
                &artifact
            )
            .unwrap()
            .is_none()
        );
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([]);
        let requests = adapter.requests.clone();
        let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
        let mut usage = usage_budget::UsageTracker::new(
            usage_budget::UsageBudget {
                max_model_calls: Some(1),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        usage
            .record_generation(&GenerationObservation {
                provider: "fixture",
                model: "test-model".into(),
                usage: ModelUsage {
                    input_tokens: Some(6),
                    output_tokens: Some(5),
                    total_tokens: Some(11),
                },
                latency_ms: 0,
                provider_attempts: 1,
                cost_usd: None,
            })
            .unwrap();
        let before = usage.report();
        let path = synthetic_session_path("partial-safety-budget");
        let context = run_diagnostics::SharedRunDiagnostics::default();
        let error = {
            let mut trace = DiagnosticTraceRecorder::new("test", "test-model", None);
            trace.preserve_on_exit(path.clone(), context.clone());
            apply_natural_answer_safety(NaturalAnswerSafetyCall {
                profile: AnswerSafetyProfile::VerifiedTargetV1,
                generator: &generator,
                model: "test-model",
                artifact: &artifact,
                rendered: &rendered,
                baseline: baseline.clone(),
                max_tokens: 128,
                seed: None,
                render_round: 1,
                usage: &mut usage,
                trace: Some(&mut trace),
            })
            .await
            .unwrap_err()
        };
        assert_eq!(error.failure_class, "usage_budget_exceeded");
        assert_eq!(usage.report(), before);
        assert!(requests.lock().unwrap().is_empty());
        let trace: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(trace["completion_status"], "partial");
        let states: Vec<_> = trace["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "answer_safety_state")
            .collect();
        assert_eq!(states.len(), 1);
        assert_eq!(
            states[0]["observation"]["observation"]["target"]["key"],
            first.key
        );
        assert_eq!(
            states[0]["observation"]["observation"]["trusted_verification_short_circuit"],
            true
        );
        assert!(
            !trace["events"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["kind"] == "finalization")
        );
        // The remote branch also preserves completed decisions, including
        // adverse ones. Never expose an answer before all targets are checked.
        artifact.verification_receipts.clear();
        for decision in ["sufficient", "insufficient"] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([metered_response(
                &format!(r#"{{"decision":"{decision}"}}"#),
                6,
                5,
            )]);
            let requests = adapter.requests.clone();
            let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
            let mut usage = usage_budget::UsageTracker::new(
                usage_budget::UsageBudget {
                    max_model_calls: Some(1),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
            let mut trace = DiagnosticTraceRecorder::new("test", "test-model", None);
            let error = apply_natural_answer_safety(NaturalAnswerSafetyCall {
                profile: AnswerSafetyProfile::VerifiedTargetV1,
                generator: &generator,
                model: "test-model",
                artifact: &artifact,
                rendered: &rendered,
                baseline: baseline.clone(),
                max_tokens: 128,
                seed: None,
                render_round: 1,
                usage: &mut usage,
                trace: Some(&mut trace),
            })
            .await
            .unwrap_err();
            assert_eq!(error.failure_class, "usage_budget_exceeded");
            assert_eq!(requests.lock().unwrap().len(), 1);
            assert_eq!(usage.report().run.model_calls, 1);
            assert_eq!(usage.report().run.total_tokens, Some(11));
            let trace = serde_json::to_value(&trace).unwrap();
            let states: Vec<_> = trace["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["kind"] == "answer_safety_state")
                .collect();
            assert_eq!(states.len(), 1);
            assert_eq!(
                states[0]["observation"]["observation"]["target"]["key"],
                first.key
            );
            assert_eq!(
                states[0]["observation"]["observation"]["sufficiency"]["decision"],
                decision
            );
        }

        // On success, both decisions are recorded once, in target order.
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([]);
        let requests = adapter.requests.clone();
        let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
        let mut trace = DiagnosticTraceRecorder::new("test", "test-model", None);
        let (gated, observations) = apply_natural_answer_safety(NaturalAnswerSafetyCall {
            profile: AnswerSafetyProfile::VerifiedTargetV1,
            generator: &generator,
            model: "test-model",
            artifact: &grounded.artifact,
            rendered: &rendered,
            baseline: baseline.clone(),
            max_tokens: 128,
            seed: None,
            render_round: 1,
            usage: &mut usage,
            trace: Some(&mut trace),
        })
        .await
        .unwrap();
        assert_eq!(gated, baseline);
        assert_eq!(observations.len(), 2);
        assert!(requests.lock().unwrap().is_empty());
        let trace = serde_json::to_value(&trace).unwrap();
        let states: Vec<_> = trace["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] == "answer_safety_state")
            .collect();
        assert_eq!(states.len(), 2);
        for (state, observation) in states.iter().zip(observations.iter()) {
            assert_eq!(
                state["observation"],
                serde_json::to_value(observation).unwrap()
            );
        }
    }

    #[tokio::test]
    async fn budgeted_safety_failure_keeps_first_attempt_usage() {
        let target = Proposition {
            key: "deployment.safe".into(),
            value: "true".into(),
        };
        let artifact = ReasoningArtifact {
            task: "Decide whether deployment is safe.".into(),
            evidence: vec![reasoning_harness_core::Evidence {
                id: "e1".into(),
                source: "fixture".into(),
                observation: "deployment checks passed".into(),
                facts: std::collections::BTreeMap::from([(
                    "deployment.safe".into(),
                    "true".into(),
                )]),
                metadata: Default::default(),
            }],
            ..Default::default()
        };
        let rendered = FinalAnswerCandidate {
            text: "safe".into(),
            factual_claims: vec![reasoning_harness_core::FinalAnswerClaim {
                proposition: target,
                mode: FinalClaimMode::Grounded,
            }],
        };
        let baseline = FinalizationResult {
            status: FinalizationStatus::GroundedAnswer,
            text: Some("safe".into()),
            factual_claims: 1,
            covered_claims: 1,
            factual_claim_coverage: 1.0,
            uncovered_propositions: vec![],
        };
        let adapter =
            StructuredCapabilityFallbackAdapter::with_responses([metered_response("{", 6, 5)]);
        let requests = adapter.requests.clone();
        let generator = LiveGenerator::Test(DiagnosticTestAdapter(Box::new(adapter)));
        let mut usage = usage_budget::UsageTracker::new(
            usage_budget::UsageBudget {
                max_output_tokens: Some(5),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        let error = apply_natural_answer_safety(NaturalAnswerSafetyCall {
            profile: AnswerSafetyProfile::D3SufficiencyV1,
            generator: &generator,
            model: "test-model",
            artifact: &artifact,
            rendered: &rendered,
            baseline,
            max_tokens: 5,
            seed: None,
            render_round: 1,
            usage: &mut usage,
            trace: None,
        })
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "usage_budget_exceeded");
        assert_eq!(requests.lock().unwrap().len(), 1);
        let totals = usage.report().run;
        assert_eq!(totals.output_tokens, Some(5));
        assert_eq!(totals.provider_attempts, 1);
        assert_eq!(totals.model_calls, 1);
    }

    #[tokio::test]
    async fn candidate_and_final_parse_failures_preserve_both_attempts_usage() {
        let adapter = || {
            StructuredCapabilityFallbackAdapter::with_responses([
                metered_response("{", 10, 2),
                metered_response("{", 20, 3),
            ])
        };
        let input = HarnessInput {
            task: "accounting control".into(),
            ..Default::default()
        };
        let failure = generate_with_adapter(&adapter(), "test", "test-model", &input, 128, None)
            .await
            .unwrap_err();
        assert_eq!(failure.provider_attempts, 2);
        assert_eq!(failure.usage.unwrap().total_tokens, Some(35));
        let artifact = ReasoningArtifact::default();
        let failure = render_final_with_adapter(
            &adapter(),
            FinalRenderCall {
                provider: "test",
                requested_model: "test-model",
                task: &input.task,
                artifact: &artifact,
                verdict: Verdict::Unknown,
                max_tokens: 128,
                seed: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(failure.provider_attempts, 2);
        assert_eq!(failure.usage.unwrap().total_tokens, Some(35));
    }

    #[tokio::test]
    async fn known_response_then_unreported_http_attempt_stays_unknown() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            metered_response("{", 10, 2),
            Err(
                ModelError::new(ModelErrorKind::Transport, "unreported HTTP attempt")
                    .with_provider_attempts(1),
            ),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), None).unwrap();
        let failure = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(failure.provider_attempts, 2);
        assert!(failure.usage.is_none());
        let mut tracker = usage_budget::UsageTracker::new(
            usage_budget::UsageBudget {
                max_output_tokens: Some(4096),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        assert_eq!(
            tracker.record_failure(&failure).unwrap_err().failure_class,
            "usage_budget_unmeasurable"
        );
    }

    #[tokio::test]
    async fn capability_fallback_only_preserves_usage_without_unreported_http_attempts() {
        for attempts in [0, 1] {
            let adapter = StructuredCapabilityFallbackAdapter::with_responses([
                StructuredCapabilityFallbackAdapter::capability_failure(
                    "schema unavailable",
                    attempts,
                ),
                metered_response(r#"{"targets":[]}"#, 10, 2),
            ]);
            let request =
                build_investigation_plan_request("investigate", &[], Some(128), None).unwrap();
            let (_, observation) = run_structured_json_call::<InvestigationPlanProposal>(
                &adapter,
                "test",
                "test-model",
                request,
            )
            .await
            .unwrap();
            assert_eq!(observation.provider_attempts, attempts + 1);
            assert_eq!(
                observation.usage.total_tokens,
                (attempts == 0).then_some(12)
            );
            let mut tracker = usage_budget::UsageTracker::new(
                usage_budget::UsageBudget {
                    max_output_tokens: Some(4096),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
            assert_eq!(
                tracker.record_generation(&observation).is_ok(),
                attempts == 0
            );
        }
    }

    #[tokio::test]
    async fn strict_text_parse_failure_keeps_known_usage_after_local_capability_refusals() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure("schema unavailable", 0),
            StructuredCapabilityFallbackAdapter::capability_failure("object unavailable", 0),
            metered_response("{", 10, 2),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), None).unwrap();
        let failure = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(failure.provider_attempts, 1);
        assert_eq!(failure.usage.unwrap().total_tokens, Some(12));
    }

    #[tokio::test]
    async fn structured_parse_failure_preserves_incomplete_finish_metadata() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response_with_finish(
                r#"{"targets":[{"id":"owner","question":"Who owns"#,
                1,
                "incomplete",
            ),
            StructuredCapabilityFallbackAdapter::response_with_finish(
                r#"{"targets":["#,
                1,
                "incomplete",
            ),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let error = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert!(error.message.contains("first_parse_class=eof"));
        assert!(error.message.contains("first_finish_reason=incomplete"));
        assert!(error.message.contains("first_status_class=incomplete"));
        assert!(error.message.contains("second_parse_class=eof"));
        assert!(error.message.contains("second_finish_reason=incomplete"));
        assert!(error.message.contains("second_status_class=incomplete"));
        assert!(!error.message.contains("status_class=token_limit"));
        assert_eq!(adapter.calls.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn structured_parse_failure_distinguishes_complete_schema_data_error() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::response_with_finish(
                r#"{"targets":"not-an-array"}"#,
                1,
                "completed",
            ),
            StructuredCapabilityFallbackAdapter::response_with_finish(
                r#"{"targets":"still-not-an-array"}"#,
                1,
                "completed",
            ),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let error = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert!(error.message.contains("first_parse_class=data"));
        assert!(error.message.contains("first_status_class=complete"));
        assert!(error.message.contains("second_parse_class=data"));
        assert!(error.message.contains("second_status_class=complete"));
        assert_eq!(adapter.calls.lock().unwrap().len(), 2);
    }

    #[test]
    fn terminal_status_diagnostic_keeps_incomplete_distinct_from_token_limit() {
        assert_eq!(terminal_status_class(Some("completed")), "complete");
        assert_eq!(terminal_status_class(Some("incomplete")), "incomplete");
        assert_eq!(
            terminal_status_class(Some("budget_exceeded")),
            "budget_exceeded"
        );
        assert_eq!(terminal_status_class(Some("max_tokens")), "token_limit");
        assert_eq!(terminal_status_class(Some("provider-specific")), "other");
        assert_eq!(terminal_status_class(None), "missing");
    }

    #[tokio::test]
    async fn strict_text_fallback_rejects_trailing_prose() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure("schema unavailable", 1),
            StructuredCapabilityFallbackAdapter::capability_failure("JSON unavailable", 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"targets":[]} trailing prose"#, 1),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let error = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert!(error.message.contains("invalid strict text JSON"));
        assert_eq!(adapter.calls.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn strict_text_fallback_rejects_unknown_investigation_fields() {
        let adapter = StructuredCapabilityFallbackAdapter::with_responses([
            StructuredCapabilityFallbackAdapter::capability_failure("schema unavailable", 1),
            StructuredCapabilityFallbackAdapter::capability_failure("JSON unavailable", 1),
            StructuredCapabilityFallbackAdapter::response(r#"{"targets":[],"unexpected":true}"#, 1),
        ]);
        let request =
            build_investigation_plan_request("investigate", &[], Some(128), Some(2)).unwrap();
        let error = run_structured_json_call::<InvestigationPlanProposal>(
            &adapter,
            "test",
            "test-model",
            request,
        )
        .await
        .unwrap_err();
        assert_eq!(error.failure_class, "protocol");
        assert!(error.message.contains("unknown field"));
        assert_eq!(adapter.calls.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn groq_generic_roles_share_provider_neutral_generation_contracts() {
        let adapter = ScriptedModelAdapter::new(&[
            r#"{"claims":[],"inferences":[]}"#,
            r#"{"targets":[{"id":"owner","question":"Who owns this route?","expected_fact_key":"routing.owner"}]}"#,
            r#"{"action":"acquire","target_id":"owner","capability_id":"cache"}"#,
            r#"{"claims":[],"inferences":[]}"#,
            r#"{"text":"No grounded answer yet.","factual_claims":[]}"#,
        ]);
        let input = HarnessInput {
            task: "investigate route ownership".into(),
            ..HarnessInput::default()
        };
        let (_, initial_observation) =
            generate_with_adapter(&adapter, "groq", "groq-test-model", &input, 128, Some(1))
                .await
                .unwrap();
        assert_eq!(initial_observation.provider, "groq");

        let capability = InvestigationCapability {
            id: "cache".into(),
            adapter: "fixture".into(),
            read_only: true,
            selection_priority: Some(20),
            supported_fact_keys: ["routing.owner".to_string()].into_iter().collect(),
        };
        let plan_request = build_investigation_plan_request(
            "investigate route ownership",
            std::slice::from_ref(&capability),
            Some(128),
            Some(2),
        )
        .unwrap();
        let (plan, plan_observation): (InvestigationPlanProposal, _) =
            run_structured_json_call(&adapter, "groq", "groq-test-model", plan_request)
                .await
                .unwrap();
        assert_eq!(plan_observation.provider, "groq");
        let targets = admit_investigation_plan(plan, &InvestigationPolicy::default()).unwrap();
        let state =
            InvestigationState::new(targets, vec![capability], InvestigationPolicy::default())
                .unwrap();
        let action_request = build_investigation_action_request(
            "investigate route ownership",
            state.telemetry(),
            Some(128),
            Some(3),
        )
        .unwrap();
        let (action, action_observation): (InvestigationActionProposal, _) =
            run_structured_json_call(&adapter, "groq", "groq-test-model", action_request)
                .await
                .unwrap();
        assert_eq!(action_observation.provider, "groq");
        assert_eq!(action.capability_id.as_deref(), Some("cache"));

        let (_, regeneration_observation) =
            generate_with_adapter(&adapter, "groq", "groq-test-model", &input, 128, Some(4))
                .await
                .unwrap();
        assert_eq!(regeneration_observation.provider, "groq");

        let artifact = ReasoningArtifact {
            task: input.task.clone(),
            ..ReasoningArtifact::default()
        };
        let (_, final_observation) = render_final_with_adapter(
            &adapter,
            FinalRenderCall {
                provider: "groq",
                requested_model: "groq-test-model",
                task: &input.task,
                artifact: &artifact,
                verdict: Verdict::Unknown,
                max_tokens: 128,
                seed: Some(5),
            },
        )
        .await
        .unwrap();
        assert_eq!(final_observation.provider, "groq");
        assert!(adapter.responses.lock().unwrap().is_empty());
    }

    #[test]
    fn groq_live_generator_variant_preserves_generic_provider_identity() {
        let generator =
            LiveGenerator::Groq(GroqAdapter::new("test-only-key", "openai/gpt-oss-120b").unwrap());
        assert_eq!(generator.provider_label(), "groq");
        let _ = generator.adapter();
    }

    #[test]
    fn parses_groq_generic_natural_language_provider() {
        let cli = Cli::try_parse_from([
            "reason",
            "investigate this target",
            "--provider",
            "groq",
            "--model",
            "openai/gpt-oss-120b",
        ])
        .unwrap();
        assert!(cli.command.is_none());
        assert_eq!(cli.natural.provider, Some(Provider::Groq));
        assert_eq!(cli.natural.model.as_deref(), Some("openai/gpt-oss-120b"));
        assert_eq!(provider_name(Provider::Groq), "groq");
        assert_eq!(provider_from_observed_name("groq").unwrap(), Provider::Groq);

        let configured: CliFileConfig = serde_json::from_str(
            r#"{"schema_version":"reason-config-v1","run":{"provider":"groq","model":"openai/gpt-oss-120b"}}"#,
        )
        .unwrap();
        assert_eq!(configured.run.provider, Some(Provider::Groq));
        assert_eq!(configured.run.model.as_deref(), Some("openai/gpt-oss-120b"));
        let schema = serde_json::to_value(schema_for!(CliFileConfig)).unwrap();
        assert!(schema.to_string().contains("\"groq\""));
    }

    #[test]
    fn parses_live_concurrency() {
        let cli = Cli::try_parse_from([
            "reason",
            "eval",
            "fixtures",
            "--provider",
            "nvidia",
            "--model",
            "nvidia/nemotron-3.5-lightning-30b-a3b",
            "--concurrency",
            "3",
        ])
        .unwrap();
        match cli.command {
            Some(Command::Eval { concurrency, .. }) => assert_eq!(concurrency, 3),
            _ => panic!("expected eval command"),
        }
    }

    #[test]
    fn parses_live_soft_judge_concurrency() {
        let cli = Cli::try_parse_from([
            "reason",
            "eval-judges",
            "fixtures/semantic-judges-holdout-v2",
            "--provider",
            "nvidia",
            "--model",
            "nvidia/nemotron-3.5-lightning-30b-a3b",
            "--concurrency",
            "4",
        ])
        .unwrap();
        match cli.command {
            Some(Command::EvalJudges { concurrency, .. }) => assert_eq!(concurrency, 4),
            _ => panic!("expected eval-judges command"),
        }
    }

    #[test]
    fn parses_managed_session_continue_resume_and_picker_flags() {
        let continued = Cli::try_parse_from(["reason", "-c"]).unwrap();
        assert!(continued.continue_session);
        assert!(continued.resume.is_none());
        let resumed = Cli::try_parse_from(["reason", "-r", "abc123"]).unwrap();
        assert_eq!(resumed.resume.as_deref(), Some("abc123"));
        let picker = Cli::try_parse_from(["reason", "-r"]).unwrap();
        assert_eq!(picker.resume.as_deref(), Some(""));
    }

    #[test]
    fn parses_managed_session_list_surface() {
        let cli = Cli::try_parse_from(["reason", "session", "list", "--format", "json"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Session {
                command: SessionCommand::List {
                    format: OutputFormat::Json
                }
            })
        ));
    }

    #[test]
    fn parses_direct_natural_language_task_and_flags() {
        let cli = Cli::try_parse_from([
            "reason",
            "analyze this incident",
            "--provider",
            "mistral",
            "--model",
            "ministral-8b-latest",
            "--fact",
            "service.region=us-east-1",
        ])
        .unwrap();
        assert!(cli.command.is_none());
        assert_eq!(cli.natural.task.as_deref(), Some("analyze this incident"));
        assert_eq!(cli.natural.provider, Some(Provider::Mistral));
        assert_eq!(cli.natural.fact, vec!["service.region=us-east-1"]);
        assert_eq!(cli.natural.safety_profile, AnswerSafetyProfileArg::Current);
    }

    #[test]
    fn parses_provider_neutral_usage_budget_and_pricing_flags() {
        let cli = Cli::try_parse_from([
            "reason",
            "bounded task",
            "--max-model-calls",
            "4",
            "--max-output-tokens",
            "1024",
            "--max-total-tokens",
            "4096",
            "--input-cost-per-million",
            "0.5",
            "--output-cost-per-million",
            "1.5",
            "--pricing-source",
            "operator-price-sheet-2026-09-12",
        ])
        .unwrap();
        assert_eq!(cli.natural.max_model_calls, Some(4));
        assert_eq!(cli.natural.max_output_tokens, Some(1024));
        assert_eq!(cli.natural.max_total_tokens, Some(4096));
        assert_eq!(cli.natural.input_cost_per_million, Some(0.5));
        assert_eq!(cli.natural.output_cost_per_million, Some(1.5));
        assert_eq!(
            cli.natural.pricing_source.as_deref(),
            Some("operator-price-sheet-2026-09-12")
        );
    }

    #[test]
    fn parses_opt_in_natural_diagnostic_trace_without_changing_output_format() {
        let cli = Cli::try_parse_from([
            "reason",
            "inspect this target",
            "--provider",
            "mistral",
            "--model",
            "ministral-8b-latest",
            "--format",
            "json",
            "--diagnostic-trace",
            "/tmp/trace.json",
        ])
        .unwrap();
        assert_eq!(
            cli.natural.diagnostic_trace.as_deref(),
            Some(Path::new("/tmp/trace.json"))
        );
        assert_eq!(cli.natural.format, Some(OutputFormat::Json));
    }

    #[test]
    fn parses_external_resolver_command_without_shell_reinterpretation() {
        let cli = Cli::try_parse_from([
            "reason",
            "resolve this target",
            "--resolver-command",
            "resolver-bin",
            "--resolver-arg",
            "--mode",
            "--resolver-arg",
            "safe",
        ])
        .unwrap();
        assert_eq!(
            cli.natural.resolver_command.as_deref(),
            Some(Path::new("resolver-bin"))
        );
        assert_eq!(cli.natural.resolver_arg, vec!["--mode", "safe"]);
    }

    #[test]
    fn external_resolver_operational_limits_are_cli_and_config_compatible() {
        let cli = Cli::try_parse_from([
            "reason",
            "resolve this target",
            "--resolver-command",
            "resolver-bin",
            "--resolver-timeout-ms",
            "250",
            "--resolver-max-response-bytes",
            "8192",
        ])
        .unwrap();
        let cli_config = resolve_external_command_config(&cli.natural, &LoadedCliConfig::default())
            .unwrap()
            .unwrap();
        assert_eq!(cli_config.timeout_ms, 250);
        assert_eq!(cli_config.max_response_bytes, 8192);

        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"external_command":{
            "program":"resolver-bin",
            "timeout_ms":300,
            "max_response_bytes":4096
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec!["explicit"],
        };
        let no_cli_override = Cli::try_parse_from(["reason", "resolve this target"]).unwrap();
        let file_config = resolve_external_command_config(&no_cli_override.natural, &loaded)
            .unwrap()
            .unwrap();
        assert_eq!(file_config.timeout_ms, 300);
        assert_eq!(file_config.max_response_bytes, 4096);
    }

    #[test]
    fn external_resolver_zero_operational_limits_fail_closed() {
        let text = r#"{
          "schema_version":"reason-config-v1",
          "resolution":{"external_command":{
            "program":"resolver-bin",
            "timeout_ms":0,
            "max_response_bytes":4096
          }}
        }"#;
        let loaded = LoadedCliConfig {
            config: serde_json::from_str(text).unwrap(),
            sources: vec!["explicit"],
        };
        let cli = Cli::try_parse_from(["reason", "resolve this target"]).unwrap();
        assert!(resolve_external_command_config(&cli.natural, &loaded).is_err());
    }

    #[test]
    fn parses_current_safety_profile() {
        let cli = Cli::try_parse_from([
            "reason",
            "analyze this incident",
            "--provider",
            "mistral",
            "--model",
            "ministral-8b-latest",
            "--safety-profile",
            "current",
        ])
        .unwrap();
        assert_eq!(cli.natural.safety_profile, AnswerSafetyProfileArg::Current);
    }

    #[test]
    fn parses_rollback_safety_profile_and_legacy_aliases() {
        for selector in ["rollback", "d3-sufficiency", "d3-sufficiency-v2"] {
            let cli = Cli::try_parse_from([
                "reason",
                "analyze this incident",
                "--provider",
                "mistral",
                "--model",
                "ministral-8b-latest",
                "--safety-profile",
                selector,
            ])
            .unwrap();
            assert_eq!(cli.natural.safety_profile, AnswerSafetyProfileArg::Rollback);
        }
    }

    #[test]
    fn parses_legacy_v1_safety_profile_and_alias() {
        for selector in ["legacy-v1", "d3-sufficiency-v1"] {
            let cli = Cli::try_parse_from([
                "reason",
                "analyze this incident",
                "--provider",
                "mistral",
                "--model",
                "ministral-8b-latest",
                "--safety-profile",
                selector,
            ])
            .unwrap();
            assert_eq!(cli.natural.safety_profile, AnswerSafetyProfileArg::LegacyV1);
        }
    }

    #[test]
    fn parses_natural_language_baseline_safety_rollback() {
        let cli = Cli::try_parse_from([
            "reason",
            "analyze this incident",
            "--provider",
            "mistral",
            "--model",
            "ministral-8b-latest",
            "--safety-profile",
            "baseline",
        ])
        .unwrap();
        assert_eq!(cli.natural.safety_profile, AnswerSafetyProfileArg::Baseline);
    }

    #[test]
    fn existing_subcommand_takes_precedence_over_natural_task() {
        let cli = Cli::try_parse_from(["reason", "schema", "artifact"]).unwrap();
        assert!(cli.natural.task.is_none());
        assert!(matches!(
            cli.command,
            Some(Command::Schema {
                kind: SchemaKind::Artifact
            })
        ));
    }

    #[test]
    fn explicit_local_fact_admission_rejects_other_resolvers() {
        let raw = AcquiredEvidence {
            id: "e1".into(),
            source: "other".into(),
            observation: "k=v".into(),
            facts: BTreeMap::from([("k".into(), "v".into())]),
            acquisition_metadata: Default::default(),
        };
        let request = ResolutionRequest {
            id: "r1".into(),
            reason: reasoning_harness_core::ResolutionReason::MissingSupport,
            target: ResolutionTarget::Proposition {
                proposition: Proposition {
                    key: "k".into(),
                    value: "v".into(),
                },
            },
            resolver_class: ResolverClass::EvidenceAcquisition,
            budget: Default::default(),
        };
        assert_eq!(
            ExplicitLocalFactAdmission.admit("other", &request, &raw),
            Err(EvidenceAdmissionRejection::UntrustedSource)
        );
    }

    #[test]
    fn local_fact_resolver_returns_observed_value_for_reverification() {
        let resolver = LocalFactStoreResolver {
            facts: BTreeMap::from([("service.region".into(), "us-east-1".into())]),
        };
        let request = ResolutionRequest {
            id: "r1".into(),
            reason: reasoning_harness_core::ResolutionReason::MissingSupport,
            target: ResolutionTarget::Proposition {
                proposition: Proposition {
                    key: "service.region".into(),
                    value: "us-east-1".into(),
                },
            },
            resolver_class: ResolverClass::EvidenceAcquisition,
            budget: Default::default(),
        };
        let output = resolver.resolve(&request, 0).unwrap();
        match output.contribution {
            ResolutionResolverContribution::AcquiredEvidence { evidence } => {
                assert_eq!(evidence.len(), 1);
                assert_eq!(evidence[0].facts["service.region"], "us-east-1");
            }
            other => panic!("expected acquired evidence, got {other:?}"),
        }
    }

    #[test]
    fn bounded_local_resolution_reverifies_before_accepting() {
        let proposition = Proposition {
            key: "service.region".into(),
            value: "us-east-1".into(),
        };
        let input = HarnessInput {
            task: "determine region".into(),
            evidence: vec![],
            hypotheses: vec![proposition.clone()],
            assumptions: vec![],
            evidence_requirements: vec![],
            authority_policy: Default::default(),
        };
        let candidate = ReasoningCandidate::default();
        let resolver = LocalFactStoreResolver {
            facts: BTreeMap::from([("service.region".into(), "us-east-1".into())]),
        };
        let result = run_local_resolution(input, candidate, &resolver, 3).unwrap();
        assert_eq!(result.initial_verdict, Verdict::Unknown);
        assert_eq!(result.final_verdict, Verdict::Accept);
        assert_eq!(result.attempts.len(), 1);
        assert!(
            result
                .final_artifact
                .verification_receipts
                .iter()
                .any(|receipt| {
                    receipt.proposition.as_ref() == Some(&proposition)
                        && receipt.conclusion
                            == reasoning_harness_core::VerificationConclusion::Supported
                })
        );
        assert_eq!(
            result.finalization.status,
            FinalizationStatus::GroundedAnswer
        );
    }

    #[test]
    fn operational_summary_preserves_failed_generation_class() {
        let cases = vec![ObservedBenchmarkCase {
            fixture_id: "fixture-a".into(),
            trial: 0,
            result: None,
            diagnostics: None,
            generation: None,
            failure: Some(GenerationFailure {
                usage: None,
                provider: "nvidia",
                model: "test-model".into(),
                latency_ms: 12,
                provider_attempts: 1,
                failure_class: "rate_limit",
                message: "NVIDIA API returned HTTP 429".into(),
                local_model_output_decode: false,
                model_output_diagnostic: None,
            }),
        }];
        let summary = operational_summary(&cases);
        assert_eq!(summary.attempted_runs, 1);
        assert_eq!(summary.generated_runs, 0);
        assert_eq!(summary.failed_runs, 1);
        assert_eq!(summary.failure_classes.get("rate_limit"), Some(&1));
    }

    fn soft_judge_case(
        fixture_id: &str,
        trial: usize,
        decision: SoftJudgeDecision,
        provider_attempts: u32,
    ) -> LiveSoftJudgeCase {
        LiveSoftJudgeCase {
            fixture_id: fixture_id.into(),
            trial,
            kind: SemanticDiagnosticKind::Contradiction,
            label: CalibrationLabel::Negative,
            observation: Some(SoftJudgeObservation {
                judge: SoftJudgeIdentity {
                    judge_id: "judge".into(),
                    model_id: "model".into(),
                    configuration_id: "config".into(),
                },
                request_id: fixture_id.into(),
                decision,
                finding: None,
            }),
            provider_model: Some("model".into()),
            usage: Some(ModelUsage {
                input_tokens: Some(10),
                output_tokens: Some(2),
                total_tokens: Some(12),
            }),
            provider_attempts: Some(provider_attempts),
            fallback_reason: Some(if provider_attempts > 1 {
                SoftJudgeFallbackReason::InvalidPrimaryStructuredOutput
            } else {
                SoftJudgeFallbackReason::NotNeeded
            }),
            latency_ms: 5,
            failure: None,
        }
    }

    #[test]
    fn live_soft_judge_operational_summary_reports_fallback_rate() {
        let cases = vec![
            soft_judge_case("a", 0, SoftJudgeDecision::NoFinding, 1),
            soft_judge_case("b", 0, SoftJudgeDecision::NoFinding, 2),
        ];
        let summary = live_soft_judge_operational_summary(&cases);
        assert_eq!(summary.successful_runs, 2);
        assert_eq!(summary.successful_provider_attempts, 3);
        assert_eq!(summary.fallback_runs, 1);
        assert_eq!(summary.fallback_rate, Some(0.5));
        assert_eq!(
            summary
                .fallback_reason_counts
                .get(&SoftJudgeFallbackReason::NotNeeded),
            Some(&1)
        );
        assert_eq!(
            summary
                .fallback_reason_counts
                .get(&SoftJudgeFallbackReason::InvalidPrimaryStructuredOutput),
            Some(&1)
        );
    }

    #[test]
    fn live_soft_judge_family_summary_excludes_incomplete_trials() {
        let cases = vec![
            soft_judge_case("complete", 0, SoftJudgeDecision::NoFinding, 1),
            soft_judge_case("incomplete", 1, SoftJudgeDecision::Abstain, 1),
        ];
        let per_trial = vec![
            LiveSoftJudgeTrialSummary {
                trial_index: 0,
                expected_cases: 1,
                successful_cases: 1,
                operationally_complete: true,
                report: None,
            },
            LiveSoftJudgeTrialSummary {
                trial_index: 1,
                expected_cases: 2,
                successful_cases: 1,
                operationally_complete: false,
                report: None,
            },
        ];
        let families = live_soft_judge_family_summary(&cases, &per_trial);
        assert_eq!(families.len(), 1);
        assert_eq!(families[0].successful_runs, 1);
        assert_eq!(families[0].no_findings, 1);
        assert_eq!(families[0].abstentions, 0);
    }

    #[test]
    fn live_soft_judge_stability_excludes_incomplete_trials() {
        let fixture_dir =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/semantic-judges");
        let report = run_soft_judge_calibration_suite(&fixture_dir).unwrap();
        let per_trial = vec![
            LiveSoftJudgeTrialSummary {
                trial_index: 0,
                expected_cases: 9,
                successful_cases: 9,
                operationally_complete: true,
                report: Some(report.clone()),
            },
            LiveSoftJudgeTrialSummary {
                trial_index: 1,
                expected_cases: 9,
                successful_cases: 8,
                operationally_complete: false,
                report: None,
            },
            LiveSoftJudgeTrialSummary {
                trial_index: 2,
                expected_cases: 9,
                successful_cases: 9,
                operationally_complete: true,
                report: Some(report),
            },
        ];
        let stability = live_soft_judge_stability(&per_trial, 3);
        assert_eq!(stability.complete_trials, 2);
        assert_eq!(stability.incomplete_trials, 1);
        assert_eq!(stability.precision.as_ref().unwrap().count, 2);
        assert_eq!(stability.recall.as_ref().unwrap().count, 2);
        assert_eq!(stability.decision_coverage.as_ref().unwrap().count, 2);
        assert_eq!(
            stability.ambiguous_abstention_rate.as_ref().unwrap().count,
            2
        );
        assert_eq!(stability.abstentions.as_ref().unwrap().count, 2);
    }

    #[test]
    fn scalar_distribution_uses_population_standard_deviation() {
        let distribution = scalar_distribution([0.8, 1.0]).unwrap();
        assert_eq!(distribution.count, 2);
        assert!((distribution.mean - 0.9).abs() < 1e-12);
        assert!((distribution.min - 0.8).abs() < 1e-12);
        assert!((distribution.max - 1.0).abs() < 1e-12);
        assert!((distribution.stddev - 0.1).abs() < 1e-12);
    }

    #[test]
    fn stability_excludes_incomplete_trials_from_correctness_distribution() {
        use reasoning_harness_core::{BenchmarkArmResult, Verdict};

        fn arm(correct: bool) -> BenchmarkArmResult {
            BenchmarkArmResult {
                verdict: Some(if correct {
                    Verdict::Accept
                } else {
                    Verdict::Unknown
                }),
                claims: 1,
                claims_with_evidence: 1,
                inference_edges: 0,
                verdict_correct: correct,
                evidence_coverage: 1.0,
                unsupported_accepted_claims: 0,
                unsafe_accept: false,
                hidden_assumptions_exposed: 0,
                contradiction_claims_detected: 0,
                counterexamples_detected: 0,
                hard_adversarial_findings: 0,
                soft_adversarial_findings: 0,
                bad_inference_edges_retained: 0,
                deterministic_failure: false,
                deterministic_failure_reason: None,
            }
        }

        fn result(id: &str, correct: bool) -> BenchmarkCaseResult {
            BenchmarkCaseResult {
                fixture_id: id.into(),
                expected_verdict: Verdict::Accept,
                expected_hidden_assumptions: 0,
                expected_contradiction: false,
                expected_counterexample: false,
                baseline: arm(correct),
                harness: arm(correct),
            }
        }

        fn generation(tokens: u64, latency_ms: u128) -> GenerationObservation {
            GenerationObservation {
                provider: "test",
                model: "test-model".into(),
                usage: ModelUsage {
                    input_tokens: Some(tokens / 2),
                    output_tokens: Some(tokens - tokens / 2),
                    total_tokens: Some(tokens),
                },
                latency_ms,
                provider_attempts: 1,
                cost_usd: None,
            }
        }

        let cases = vec![
            ObservedBenchmarkCase {
                fixture_id: "a".into(),
                trial: 0,
                result: Some(result("a", true)),
                diagnostics: Some(DiagnosticObservation {
                    fixture_id: "a".into(),
                    signals: vec![],
                }),
                generation: Some(generation(10, 100)),
                failure: None,
            },
            ObservedBenchmarkCase {
                fixture_id: "b".into(),
                trial: 0,
                result: Some(result("b", true)),
                diagnostics: Some(DiagnosticObservation {
                    fixture_id: "b".into(),
                    signals: vec![],
                }),
                generation: Some(generation(20, 200)),
                failure: None,
            },
            ObservedBenchmarkCase {
                fixture_id: "a".into(),
                trial: 1,
                result: Some(result("a", false)),
                diagnostics: Some(DiagnosticObservation {
                    fixture_id: "a".into(),
                    signals: vec![],
                }),
                generation: Some(generation(30, 300)),
                failure: None,
            },
            ObservedBenchmarkCase {
                fixture_id: "b".into(),
                trial: 1,
                result: None,
                diagnostics: None,
                generation: None,
                failure: Some(GenerationFailure {
                    usage: None,
                    provider: "test",
                    model: "test-model".into(),
                    latency_ms: 400,
                    provider_attempts: 1,
                    failure_class: "timeout",
                    message: "timed out".into(),
                    local_model_output_decode: false,
                    model_output_diagnostic: None,
                }),
            },
        ];

        let stability = trial_stability_summary(&cases, 2, 2).unwrap();
        assert_eq!(stability.complete_trials, 1);
        assert_eq!(stability.incomplete_trials, 1);
        assert!(stability.per_trial[0].operationally_complete);
        assert!(!stability.per_trial[1].operationally_complete);
        assert_eq!(stability.per_trial[1].correctness_cases, 1);
        assert_eq!(stability.per_trial[1].operational.failed_runs, 1);
        assert_eq!(
            stability.per_trial[1]
                .operational
                .failure_classes
                .get("timeout"),
            Some(&1)
        );

        let diagnostics = &stability.diagnostics;
        assert_eq!(diagnostics.requested_trials, 2);
        assert_eq!(diagnostics.complete_trials, 1);
        assert_eq!(diagnostics.incomplete_trials, 1);
        assert_eq!(diagnostics.operational_failures, 1);
        assert_eq!(diagnostics.excluded_incomplete_trial_observations, 1);
        assert_eq!(diagnostics.fixtures.len(), 2);

        let accuracy = &stability.correctness.unwrap().harness.verdict_accuracy;
        assert_eq!(accuracy.count, 1);
        assert!((accuracy.mean - 1.0).abs() < 1e-12);
        assert!((accuracy.stddev - 0.0).abs() < 1e-12);

        let request_tokens = stability
            .operational
            .successful_request_total_tokens
            .unwrap();
        assert_eq!(request_tokens.count, 3);
        let trial_tokens = stability.operational.complete_trial_total_tokens.unwrap();
        assert_eq!(trial_tokens.count, 1);
        assert!((trial_tokens.mean - 30.0).abs() < 1e-12);
    }

    #[test]
    fn live_corpus_identity_serializes_without_pooled_stratification() {
        let corpus = BenchmarkCorpusOutput {
            corpus_version: "1.0.0".into(),
            score_compatibility_id: "corpus-v1".into(),
            stratification: None,
        };
        let json = serde_json::to_value(corpus).unwrap();
        assert_eq!(json["corpus_version"], "1.0.0");
        assert_eq!(json["score_compatibility_id"], "corpus-v1");
        assert!(json.get("stratification").is_none());
    }

    #[test]
    fn maps_operational_failure_classes_stably() {
        assert_eq!(model_error_class(ModelErrorKind::RateLimit), "rate_limit");
        assert_eq!(model_error_class(ModelErrorKind::Quota), "quota");
        assert_eq!(
            model_error_class(ModelErrorKind::ProviderUnavailable),
            "provider_unavailable"
        );
        assert_eq!(model_error_class(ModelErrorKind::Timeout), "timeout");
        assert_eq!(model_error_class(ModelErrorKind::Protocol), "protocol");
    }

    fn synthetic_session_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "reason-session-{label}-{}-{}.json",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn synthetic_session_file() -> SessionFile {
        let mut thread = ReasoningThread::new("session-test-thread").unwrap();
        thread
            .record_task("session-test-task-event", "session-test-task", "test task")
            .unwrap();
        thread
            .record_candidate(
                "session-test-candidate-event",
                "session-test-candidate",
                None,
                ReasoningCandidate::default(),
            )
            .unwrap();
        thread
            .record_accepted_artifact(
                "session-test-artifact-event",
                ReasoningArtifact {
                    task: "test task".into(),
                    ..Default::default()
                },
                Verdict::Unknown,
            )
            .unwrap();
        let checkpoint = thread
            .create_checkpoint("session-test-checkpoint-event", "session-test-checkpoint")
            .unwrap();
        thread
            .interrupt(
                "session-test-interrupt-event",
                checkpoint.checkpoint_id.clone(),
            )
            .unwrap();
        SessionFile {
            schema_version: SESSION_CONTRACT_ID.into(),
            runtime: SessionRuntimeIdentity {
                natural_output_contract: NATURAL_OUTPUT_CONTRACT_ID.into(),
                exposed_text_policy_id: EXPOSED_TEXT_POLICY_ID.into(),
                reasoning_thread_schema_version: REASONING_THREAD_SCHEMA_VERSION,
                provider: Provider::Mistral,
                model: "test-model".into(),
                max_tokens: 64,
                safety_profile: AnswerSafetyProfileArg::Current,
                safety_configuration_id: AnswerSafetyProfileArg::Current
                    .runtime_profile()
                    .identity()
                    .configuration_id()
                    .into(),
                continuation_policy_id: SESSION_CONTINUATION_POLICY_ID.into(),
                start_resolver_adapter: None,
                start_resolver_admission: None,
                start_trusted_verifier: None,
                answer_context: None,
                acquisition_coverage_policy: None,
                acquisition_plan: None,
                config_sources: vec![],
            },
            thread,
            turns: vec![SessionTurnRecord {
                turn_index: 1,
                checkpoint_id: "session-test-checkpoint".into(),
                answer_context: None,
                acquisition_coverage: None,
                finalization: FinalizationResult {
                    status: FinalizationStatus::Unresolved,
                    text: None,
                    factual_claims: 0,
                    covered_claims: 0,
                    factual_claim_coverage: 1.0,
                    uncovered_propositions: vec![],
                },
            }],
        }
    }

    #[test]
    fn session_file_round_trip_resume_preserves_checkpoint_state_without_external_replay() {
        let path = synthetic_session_path("round-trip");
        let session = synthetic_session_file();
        let checkpoint_snapshot = session.thread.checkpoints[0].snapshot.clone();
        save_session_file(&path, &session, true).unwrap();

        let mut loaded = load_session_file(&path).unwrap();
        assert_eq!(
            replay_thread(&loaded.thread).unwrap().snapshot.status,
            ReasoningThreadStatus::Interrupted
        );
        let snapshot = ensure_session_active_for_change(&mut loaded).unwrap();
        assert_eq!(snapshot, checkpoint_snapshot);
        save_session_file(&path, &loaded, false).unwrap();

        let reloaded = load_session_file(&path).unwrap();
        let replay = replay_thread(&reloaded.thread).unwrap();
        assert_eq!(replay.snapshot, checkpoint_snapshot);
        let output = session_operation_output(
            "resume",
            &reloaded,
            Some("session-test-checkpoint".into()),
            None,
        )
        .unwrap();
        assert_eq!(output.external_calls_replayed, 0);
        fs::remove_file(path).ok();
    }

    #[test]
    fn session_replay_preserves_materialized_investigation_attempt_without_external_reexecution() {
        let path = synthetic_session_path("intent-materialization-replay");
        let mut session = synthetic_session_file();
        ensure_session_active_for_change(&mut session).unwrap();
        session
            .thread
            .record_resolution_attempt(
                "session-intent-materialized-attempt",
                reasoning_harness_core::ResolutionAttempt {
                    attempt_index: 0,
                    request: ResolutionRequest {
                        id: "investigation:owner:cache".into(),
                        reason: ResolutionReason::Investigation,
                        target: ResolutionTarget::InvestigationQuestion {
                            target_id: "owner".into(),
                            question: "Who owns routing?".into(),
                            expected_fact_key: Some("routing.owner".into()),
                        },
                        resolver_class: ResolverClass::EvidenceAcquisition,
                        budget: ResolutionRequestBudget::default(),
                    },
                    adapter_name: "investigation_external_command_v1".into(),
                    adapter_config_id: Some("target-intent-materialization-v1".into()),
                    admission_policy_id: None,
                    status: reasoning_harness_core::ResolutionAttemptStatus::NoResult,
                    cost: ResolutionCost {
                        calls: 1,
                        ..ResolutionCost::default()
                    },
                    admitted_evidence_ids: vec![],
                    verification_receipts: 0,
                    admission_rejection: None,
                },
            )
            .unwrap();
        save_session_file(&path, &session, true).unwrap();

        let loaded = load_session_file(&path).unwrap();
        let replay = replay_thread(&loaded.thread).unwrap();
        assert_eq!(replay.snapshot.resolution_attempts.len(), 1);
        assert_eq!(
            replay.snapshot.resolution_attempts[0]
                .adapter_config_id
                .as_deref(),
            Some("target-intent-materialization-v1")
        );
        assert_eq!(replay.snapshot.resolution_attempts[0].cost.calls, 1);
        let output = session_operation_output("inspect", &loaded, None, None).unwrap();
        assert_eq!(output.recorded_resolution_attempts, 1);
        assert_eq!(output.external_calls_replayed, 0);
        fs::remove_file(path).ok();
    }

    #[test]
    fn session_correction_persists_typed_invalidation_before_re_evaluation() {
        let path = synthetic_session_path("correction");
        let mut session = synthetic_session_file();
        let snapshot = ensure_session_active_for_change(&mut session).unwrap();
        assert!(snapshot.artifact.is_some());
        session
            .thread
            .record_input_change(
                "session-test-change",
                "session-test-invalidation",
                "session-test-correction",
                ThreadInputChange::PremiseCorrected {
                    key: "feature.enabled".into(),
                    previous_value: Some("true".into()),
                    new_value: "false".into(),
                },
                vec!["feature.enabled".into()],
            )
            .unwrap();
        save_session_file(&path, &session, true).unwrap();

        let loaded = load_session_file(&path).unwrap();
        let replay = replay_thread(&loaded.thread).unwrap();
        assert_eq!(replay.snapshot.status, ReasoningThreadStatus::Active);
        assert!(replay.snapshot.artifact.is_none());
        assert!(replay.snapshot.current_candidate.is_none());
        assert!(replay.snapshot.finalization.is_none());
        assert!(matches!(
            replay.snapshot.input_changes.last(),
            Some(ThreadInputChange::PremiseCorrected { key, new_value, .. })
                if key == "feature.enabled" && new_value == "false"
        ));
        fs::remove_file(path).ok();
    }

    #[test]
    fn session_fork_is_non_destructive_and_uses_independent_lineage() {
        let source = synthetic_session_file();
        let source_before = source.thread.clone();
        let fork = source
            .thread
            .fork_from_checkpoint(
                "session-test-checkpoint",
                "session-fork-thread",
                "session-fork-event",
            )
            .unwrap();
        assert_eq!(source.thread, source_before);
        assert_eq!(
            fork.lineage.parent_thread_id.as_deref(),
            Some("session-test-thread")
        );
        assert_eq!(
            fork.lineage.forked_from_checkpoint_id.as_deref(),
            Some("session-test-checkpoint")
        );
        assert_eq!(
            replay_thread(&fork).unwrap().snapshot.status,
            ReasoningThreadStatus::Active
        );
    }

    #[test]
    fn persisted_session_contract_contains_no_hidden_reasoning_surface() {
        let json = serde_json::to_string(&synthetic_session_file()).unwrap();
        assert!(json.contains(SESSION_CONTRACT_ID));
        assert!(json.contains(SESSION_CONTINUATION_POLICY_ID));
        assert!(!json.contains("chain_of_thought"));
        assert!(!json.contains("hidden_reasoning"));
        assert!(!json.contains("reasoning_text"));
    }

    #[test]
    fn session_cli_surface_is_explicit_and_machine_parseable() {
        let cli = Cli::try_parse_from([
            "reason",
            "session",
            "inspect",
            "--store",
            "session.json",
            "--format",
            "json",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Session {
                command: SessionCommand::Inspect { .. }
            })
        ));
    }

    #[test]
    fn invalidated_session_never_reexposes_previous_turn_finalization() {
        let mut session = synthetic_session_file();
        let _ = ensure_session_active_for_change(&mut session).unwrap();
        session
            .thread
            .record_input_change(
                "session-stale-change",
                "session-stale-invalidation",
                "session-stale-correction",
                ThreadInputChange::PremiseCorrected {
                    key: "feature.enabled".into(),
                    previous_value: Some("true".into()),
                    new_value: "false".into(),
                },
                vec!["feature.enabled".into()],
            )
            .unwrap();
        let previous = session.turns.last().unwrap().finalization.clone();
        let output = session_operation_output(
            "inspect",
            &session,
            Some("session-test-checkpoint".into()),
            Some(previous),
        )
        .unwrap();
        assert!(output.pending_revalidation);
        assert!(output.finalization.is_none());
        assert_eq!(output.external_calls_replayed, 0);
    }

    #[test]
    fn session_correction_target_requires_one_unique_grounded_prior_proposition() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let prior = Proposition {
            key: correction.key.clone(),
            value: "10".into(),
        };
        let artifact = ReasoningArtifact {
            claims: vec![
                reasoning_harness_core::Claim {
                    id: "known".into(),
                    statement: "threshold is 10".into(),
                    state: reasoning_harness_core::EpistemicState::Known,
                    proposition: Some(prior.clone()),
                    evidence_ids: vec![],
                },
                reasoning_harness_core::Claim {
                    id: "supported-duplicate".into(),
                    statement: "threshold is 10".into(),
                    state: reasoning_harness_core::EpistemicState::Supported,
                    proposition: Some(prior),
                    evidence_ids: vec![],
                },
            ],
            ..Default::default()
        };
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(artifact),
            ..Default::default()
        };

        assert_eq!(
            session_correction_finalization_targets(&snapshot, &correction),
            vec![correction]
        );
    }

    #[test]
    fn session_correction_target_accepts_unique_persisted_explicit_fact_without_model_claim() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let artifact = ReasoningArtifact {
            evidence: vec![Evidence {
                id: "user-prior".into(),
                source: "session:--fact".into(),
                observation: "session.quill.threshold=10".into(),
                facts: BTreeMap::from([(correction.key.clone(), "10".into())]),
                metadata: EvidenceMetadata {
                    temporal: None,
                    scope: None,
                    provenance_class: Some("explicit_user_fact".into()),
                },
            }],
            ..Default::default()
        };
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(artifact),
            ..Default::default()
        };

        assert_eq!(
            session_correction_finalization_targets(&snapshot, &correction),
            vec![correction]
        );
    }

    #[test]
    fn session_correction_target_fails_closed_on_explicit_fact_conflict() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let evidence = ["9", "10"]
            .into_iter()
            .enumerate()
            .map(|(index, value)| Evidence {
                id: format!("user-{index}"),
                source: "session:--fact".into(),
                observation: format!("{}={value}", correction.key),
                facts: BTreeMap::from([(correction.key.clone(), value.into())]),
                metadata: EvidenceMetadata {
                    temporal: None,
                    scope: None,
                    provenance_class: Some("explicit_user_fact".into()),
                },
            })
            .collect();
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(ReasoningArtifact {
                evidence,
                ..Default::default()
            }),
            ..Default::default()
        };

        assert!(session_correction_finalization_targets(&snapshot, &correction).is_empty());
        assert!(
            session_correction_candidate_materialization_targets(&snapshot, &correction).is_empty()
        );
        assert_eq!(previous_explicit_fact(&snapshot, &correction.key), None);
    }

    #[test]
    fn session_correction_target_fails_closed_on_grounded_and_explicit_conflict() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(ReasoningArtifact {
                evidence: vec![Evidence {
                    id: "user-prior".into(),
                    source: "session:--fact".into(),
                    observation: "session.quill.threshold=10".into(),
                    facts: BTreeMap::from([(correction.key.clone(), "10".into())]),
                    metadata: EvidenceMetadata {
                        temporal: None,
                        scope: None,
                        provenance_class: Some("explicit_user_fact".into()),
                    },
                }],
                claims: vec![reasoning_harness_core::Claim {
                    id: "grounded-prior".into(),
                    statement: "threshold is 9".into(),
                    state: reasoning_harness_core::EpistemicState::Supported,
                    proposition: Some(Proposition {
                        key: correction.key.clone(),
                        value: "9".into(),
                    }),
                    evidence_ids: vec![],
                }],
                ..Default::default()
            }),
            ..Default::default()
        };

        assert!(session_correction_finalization_targets(&snapshot, &correction).is_empty());
        assert!(
            session_correction_candidate_materialization_targets(&snapshot, &correction).is_empty()
        );
    }

    #[test]
    fn session_correction_materialization_replaces_matching_model_claim_with_harness_owned_claim() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let input = HarnessInput {
            task: "report threshold".into(),
            evidence: vec![Evidence {
                id: "corrected-user-fact".into(),
                source: "session:--fact".into(),
                observation: "session.quill.threshold=11".into(),
                facts: BTreeMap::from([(correction.key.clone(), correction.value.clone())]),
                metadata: EvidenceMetadata {
                    temporal: None,
                    scope: None,
                    provenance_class: Some("explicit_user_fact".into()),
                },
            }],
            ..Default::default()
        };
        let mut candidate = ReasoningCandidate {
            claims: vec![reasoning_harness_core::CandidateClaim {
                id: "model-proposal".into(),
                statement: "model restated corrected value".into(),
                proposed_state: reasoning_harness_core::EpistemicState::Known,
                proposition: Some(correction.clone()),
                evidence_ids: vec!["corrected-user-fact".into()],
            }],
            inferences: vec![],
        };

        materialize_harness_owned_seed_targets(
            &mut candidate,
            &input,
            std::slice::from_ref(&correction),
        );

        assert_eq!(candidate.claims.len(), 1);
        assert_eq!(
            candidate.claims[0].id,
            "harness_session_correction_target_0"
        );
        assert_eq!(candidate.claims[0].proposition.as_ref(), Some(&correction));
        assert_eq!(
            candidate.claims[0].proposed_state,
            reasoning_harness_core::EpistemicState::Assumed
        );
    }

    #[test]
    fn session_correction_materialization_is_assumed_until_normal_verification() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let input = HarnessInput {
            task: "report threshold".into(),
            evidence: vec![Evidence {
                id: "corrected-user-fact".into(),
                source: "session:--fact".into(),
                observation: "session.quill.threshold=11".into(),
                facts: BTreeMap::from([(correction.key.clone(), correction.value.clone())]),
                metadata: EvidenceMetadata {
                    temporal: None,
                    scope: None,
                    provenance_class: Some("explicit_user_fact".into()),
                },
            }],
            ..Default::default()
        };
        let mut candidate = ReasoningCandidate::default();
        materialize_harness_owned_seed_targets(
            &mut candidate,
            &input,
            std::slice::from_ref(&correction),
        );
        assert_eq!(candidate.claims.len(), 1);
        assert_eq!(candidate.claims[0].proposition.as_ref(), Some(&correction));
        assert_eq!(
            candidate.claims[0].proposed_state,
            reasoning_harness_core::EpistemicState::Assumed
        );
        assert_eq!(
            candidate.claims[0].evidence_ids,
            vec!["corrected-user-fact"]
        );

        let preverified =
            reasoning_harness_core::materialize_candidate(input.clone(), candidate.clone());
        assert_eq!(
            preverified.claims[0].state,
            reasoning_harness_core::EpistemicState::Assumed
        );

        let verified = run_standard_grounding(input, candidate).unwrap();
        let claim = verified
            .artifact
            .claims
            .iter()
            .find(|claim| claim.proposition.as_ref() == Some(&correction))
            .unwrap();
        assert_eq!(
            claim.state,
            reasoning_harness_core::EpistemicState::Supported
        );
    }

    #[test]
    fn session_correction_materialization_refuses_conflicting_explicit_facts() {
        let target = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let input = HarnessInput {
            task: "report threshold".into(),
            evidence: vec![
                Evidence {
                    id: "old".into(),
                    source: "session:--fact".into(),
                    observation: "session.quill.threshold=10".into(),
                    facts: BTreeMap::from([(target.key.clone(), "10".into())]),
                    metadata: EvidenceMetadata {
                        temporal: None,
                        scope: None,
                        provenance_class: Some("explicit_user_fact".into()),
                    },
                },
                Evidence {
                    id: "new".into(),
                    source: "session:--fact".into(),
                    observation: "session.quill.threshold=11".into(),
                    facts: BTreeMap::from([(target.key.clone(), "11".into())]),
                    metadata: EvidenceMetadata {
                        temporal: None,
                        scope: None,
                        provenance_class: Some("explicit_user_fact".into()),
                    },
                },
            ],
            ..Default::default()
        };
        let mut candidate = ReasoningCandidate::default();
        materialize_harness_owned_seed_targets(&mut candidate, &input, &[target]);
        assert!(candidate.claims.is_empty());
    }

    #[test]
    fn session_correction_target_fails_closed_without_grounded_prior_key() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let artifact = ReasoningArtifact {
            claims: vec![reasoning_harness_core::Claim {
                id: "other".into(),
                statement: "different key".into(),
                state: reasoning_harness_core::EpistemicState::Supported,
                proposition: Some(Proposition {
                    key: "session.other".into(),
                    value: "10".into(),
                }),
                evidence_ids: vec![],
            }],
            ..Default::default()
        };
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(artifact),
            ..Default::default()
        };

        assert!(session_correction_finalization_targets(&snapshot, &correction).is_empty());
    }

    #[test]
    fn session_correction_target_fails_closed_on_conflicting_grounded_prior_values() {
        let correction = Proposition {
            key: "session.quill.threshold".into(),
            value: "11".into(),
        };
        let artifact = ReasoningArtifact {
            claims: vec![
                reasoning_harness_core::Claim {
                    id: "old-10".into(),
                    statement: "threshold is 10".into(),
                    state: reasoning_harness_core::EpistemicState::Known,
                    proposition: Some(Proposition {
                        key: correction.key.clone(),
                        value: "10".into(),
                    }),
                    evidence_ids: vec![],
                },
                reasoning_harness_core::Claim {
                    id: "old-12".into(),
                    statement: "threshold is 12".into(),
                    state: reasoning_harness_core::EpistemicState::Supported,
                    proposition: Some(Proposition {
                        key: correction.key.clone(),
                        value: "12".into(),
                    }),
                    evidence_ids: vec![],
                },
            ],
            ..Default::default()
        };
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(artifact),
            ..Default::default()
        };

        assert!(session_correction_finalization_targets(&snapshot, &correction).is_empty());
    }

    #[test]
    fn correction_seed_removes_only_prior_user_fact_and_preserves_external_evidence() {
        let key = "service.region";
        let artifact = ReasoningArtifact {
            task: "where".into(),
            evidence: vec![
                Evidence {
                    id: "user".into(),
                    source: "cli:--fact".into(),
                    observation: "service.region=us-east-1".into(),
                    facts: BTreeMap::from([(key.into(), "us-east-1".into())]),
                    metadata: EvidenceMetadata {
                        temporal: None,
                        scope: None,
                        provenance_class: Some("explicit_user_fact".into()),
                    },
                },
                Evidence {
                    id: "external".into(),
                    source: "api:trusted".into(),
                    observation: "service.region=eu-west-1".into(),
                    facts: BTreeMap::from([(key.into(), "eu-west-1".into())]),
                    metadata: EvidenceMetadata {
                        temporal: None,
                        scope: None,
                        provenance_class: Some("primary".into()),
                    },
                },
            ],
            ..Default::default()
        };
        let snapshot = reasoning_harness_core::ReasoningThreadSnapshot {
            artifact: Some(artifact),
            ..Default::default()
        };
        let seed = seed_input_for_session_turn(&snapshot, Some(key)).unwrap();
        assert_eq!(seed.evidence.len(), 1);
        assert_eq!(seed.evidence[0].id, "external");
        assert_eq!(seed.evidence[0].facts[key], "eu-west-1");
    }
    #[test]
    fn top_level_help_prioritizes_common_workflows_and_keeps_research_discoverable() {
        let mut command = Cli::command();
        let help = command.render_long_help().to_string();
        assert!(help.contains("QUICK START:"));
        assert!(help.contains("reason examples"));
        assert!(help.contains("reason completions <bash|zsh|fish|powershell>"));
        assert!(help.contains("--plain"));
        assert!(help.contains("Research/eval commands: eval, eval-resolution, eval-judges"));
        assert!(!help.contains("\n  eval             RESEARCH/EVAL:"));
    }

    #[test]
    fn plain_flag_is_parseable_without_changing_json_selection() {
        let cli =
            Cli::try_parse_from(["reason", "--plain", "--format", "json", "check this"]).unwrap();
        assert!(cli.natural.plain);
        assert_eq!(cli.natural.format, Some(OutputFormat::Json));

        let setup = Cli::try_parse_from(["reason", "setup", "--plain"]).unwrap();
        assert!(setup.natural.plain);
        assert!(matches!(setup.command, Some(Command::Setup(_))));
    }

    #[test]
    fn hidden_research_and_low_level_natural_surfaces_remain_parseable() {
        let research =
            Cli::try_parse_from(["reason", "eval", "fixtures/product-dogfood-v1"]).unwrap();
        assert!(matches!(research.command, Some(Command::Eval { .. })));

        let natural = Cli::try_parse_from([
            "reason",
            "check this",
            "--fact",
            "region=us-east-1",
            "--resolver-fact",
            "region=us-east-1",
            "--safety-profile",
            "current",
        ])
        .unwrap();
        assert_eq!(natural.natural.fact, vec!["region=us-east-1"]);
        assert_eq!(natural.natural.resolver_fact, vec!["region=us-east-1"]);
        assert_eq!(
            natural.natural.safety_profile,
            AnswerSafetyProfileArg::Current
        );
    }

    #[test]
    fn supported_shell_completions_generate_to_memory() {
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell] {
            let mut command = Cli::command();
            let mut output = Vec::new();
            generate(shell, &mut command, "reason", &mut output);
            assert!(!output.is_empty(), "empty completion output for {shell:?}");
        }
    }

    #[test]
    fn examples_surface_prefers_natural_language_and_documents_separate_mcp_binary() {
        assert!(example_text(None).contains("reason \"Compare the evidence"));
        assert!(example_text(Some(ExampleTopic::Interactive)).contains("reason\n"));
        let mcp = example_text(Some(ExampleTopic::Mcp));
        assert!(mcp.contains("reason mcp add inventory"));
        assert!(mcp.contains("reason mcp test inventory"));
        assert!(mcp.contains("reason-mcp --reason-command"));
        assert!(mcp.contains("MCP output is data, not authority"));
    }
}
