use std::{
    env, fs,
    fs::OpenOptions,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::mistral_retry_budget::{self as retry_budget, Tokens};
use reasoning_harness_core::{
    ModelAdapter, ModelError, ModelErrorKind, ModelExecutionBudget,
    ModelExecutionTelemetrySnapshot, ModelOutputFormat, ModelRequest, ModelResponse, ModelUsage,
};
use reqwest::{Client, StatusCode, Url, header::RETRY_AFTER};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DEFAULT_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_RATE_LIMIT_RETRIES: usize = 3;
const MAX_PROVIDER_ATTEMPTS: u32 = 4;
const MAX_TRANSIENT_RETRIES: usize = MAX_PROVIDER_ATTEMPTS as usize - 1;
const MAX_EMPTY_TEXT_RETRIES: usize = MAX_PROVIDER_ATTEMPTS as usize - 1;
const INITIAL_RATE_LIMIT_BACKOFF: Duration = Duration::from_secs(10);
const TRANSIENT_BACKOFF_SCHEDULE: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];
const GOOGLE_RECOMMENDED_TEMPERATURE: f32 = 1.0;
const GOOGLE_MIN_REQUEST_INTERVAL_MS_ENV: &str = "REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS";
const GOOGLE_SHARED_PACER_PATH_ENV: &str = "REASON_GOOGLE_SHARED_PACER_PATH";
const GOOGLE_ATTEMPT_TELEMETRY_PATH_ENV: &str = "REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH";
const MAX_CONFIGURED_REQUEST_INTERVAL: Duration = Duration::from_secs(60);
const MAX_STRUCTURED_SHORT_RETRY_DELAY: Duration = Duration::from_secs(120);
static GOOGLE_ATTEMPT_TELEMETRY_CALL_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Google Gemini API / AI Studio adapter for Google-hosted text models.
///
/// This adapter is intentionally limited to untrusted candidate generation. It never
/// participates in harness verification or verdict authority.
pub struct GoogleAdapter {
    client: Client,
    api_key: String,
    base_url: Url,
    model: String,
    single_attempt: bool,
    accounted_retry: bool,
    request_pacer: Option<Arc<RequestPacer>>,
    attempt_telemetry_path: Option<PathBuf>,
    execution_budget: Mutex<Option<ModelExecutionBudget>>,
    execution_telemetry: crate::network::ExecutionTelemetryCounters,
}

#[derive(Debug, Serialize)]
struct GoogleAttemptTelemetryEvent<'a> {
    schema_version: &'static str,
    event: &'a str,
    call_id: &'a str,
    model: &'a str,
    attempt: u32,
    elapsed_ms: u128,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_code: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_class: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retry_delay_ms: Option<u128>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quota_window: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_status: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rate_limit_headers: Option<&'a str>,
}

struct GoogleAttemptTelemetryGuard<'a> {
    path: Option<&'a Path>,
    call_id: &'a str,
    model: &'a str,
    attempt: u32,
    started: Instant,
    completed: bool,
}

impl<'a> GoogleAttemptTelemetryGuard<'a> {
    fn start(path: Option<&'a Path>, call_id: &'a str, model: &'a str, attempt: u32) -> Self {
        let guard = Self {
            path,
            call_id,
            model,
            attempt,
            started: Instant::now(),
            completed: false,
        };
        log_google_attempt_telemetry(
            path,
            GoogleAttemptTelemetryEvent {
                schema_version: "reason-google-attempt-telemetry-v1",
                event: "attempt_start",
                call_id,
                model,
                attempt,
                elapsed_ms: 0,
                status_code: None,
                error_class: None,
                retry_delay_ms: None,
                quota_window: None,
                provider_status: None,
                rate_limit_headers: None,
            },
        );
        guard
    }

    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn complete(&mut self) {
        self.completed = true;
    }
}

impl Drop for GoogleAttemptTelemetryGuard<'_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        log_google_attempt_telemetry(
            self.path,
            GoogleAttemptTelemetryEvent {
                schema_version: "reason-google-attempt-telemetry-v1",
                event: "cancelled_in_flight",
                call_id: self.call_id,
                model: self.model,
                attempt: self.attempt,
                elapsed_ms: self.elapsed().as_millis(),
                status_code: None,
                error_class: Some("cancelled_before_response"),
                retry_delay_ms: None,
                quota_window: None,
                provider_status: None,
                rate_limit_headers: None,
            },
        );
    }
}

struct RequestPacer {
    min_interval: Duration,
    next_start: tokio::sync::Mutex<tokio::time::Instant>,
    shared_path: Option<PathBuf>,
}

impl RequestPacer {
    fn new(min_interval: Duration, shared_path: Option<PathBuf>) -> Self {
        Self {
            min_interval,
            next_start: tokio::sync::Mutex::new(tokio::time::Instant::now()),
            shared_path,
        }
    }

    async fn wait(
        &self,
        budget: Option<ModelExecutionBudget>,
        used_wait: Duration,
    ) -> Result<Duration, ModelError> {
        let started = Instant::now();
        if let Some(path) = &self.shared_path {
            wait_shared_request_slot(path, self.min_interval, budget, used_wait).await?;
            return Ok(started.elapsed());
        }
        let mut next_start = self.next_start.lock().await;
        let now = tokio::time::Instant::now();
        if *next_start > now {
            let requested = *next_start - now;
            crate::network::bounded_wait(requested, used_wait, budget)?;
            tokio::time::sleep_until(*next_start).await;
        }
        *next_start = tokio::time::Instant::now() + self.min_interval;
        Ok(started.elapsed())
    }
}

async fn wait_shared_request_slot(
    path: &Path,
    min_interval: Duration,
    budget: Option<ModelExecutionBudget>,
    used_wait: Duration,
) -> Result<(), ModelError> {
    let lock_dir = path.with_extension("lock");
    loop {
        match fs::create_dir(&lock_dir) {
            Ok(()) => break,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(error) => {
                return Err(ModelError::new(
                    ModelErrorKind::Provider,
                    format!("failed to acquire shared Google request pacer: {error}"),
                ));
            }
        }
    }

    let result = (|| -> Result<Duration, ModelError> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| {
                ModelError::new(
                    ModelErrorKind::Provider,
                    format!("system clock before Unix epoch: {error}"),
                )
            })?
            .as_millis() as u64;
        let next_ms = match fs::read_to_string(path) {
            Ok(value) => value.trim().parse::<u64>().map_err(|error| {
                ModelError::new(
                    ModelErrorKind::Provider,
                    format!("invalid shared Google pacer state: {error}"),
                )
            })?,
            Err(error) if error.kind() == ErrorKind::NotFound => now_ms,
            Err(error) => {
                return Err(ModelError::new(
                    ModelErrorKind::Provider,
                    format!("failed to read shared Google pacer state: {error}"),
                ));
            }
        };
        let wait_ms = next_ms.saturating_sub(now_ms);
        let base_ms = next_ms.max(now_ms);
        let updated_ms = base_ms.saturating_add(min_interval.as_millis() as u64);
        fs::write(path, format!("{updated_ms}\n")).map_err(|error| {
            ModelError::new(
                ModelErrorKind::Provider,
                format!("failed to write shared Google pacer state: {error}"),
            )
        })?;
        Ok(Duration::from_millis(wait_ms))
    })();
    let _ = fs::remove_dir(&lock_dir);
    let wait = result?;
    crate::network::bounded_wait(wait, used_wait, budget)?;
    if !wait.is_zero() {
        tokio::time::sleep(wait).await;
    }
    Ok(())
}

impl GoogleAdapter {
    /// Disable adapter-internal HTTP retries for cumulative token-budget enforcement.
    pub fn set_single_attempt(&mut self, enabled: bool) {
        self.single_attempt = enabled;
    }

    /// Opt-in owner development mode; normal and formal paths are unchanged.
    pub fn set_accounted_retry(&mut self, enabled: bool) {
        self.accounted_retry = enabled;
    }

    pub fn from_env(model: impl Into<String>) -> Result<Self, ModelError> {
        let api_key = env::var("GEMINI_API_KEY").map_err(|_| {
            ModelError::new(ModelErrorKind::Credentials, "GEMINI_API_KEY is not set")
        })?;
        Self::from_api_key_and_env(api_key, model)
    }

    pub fn from_api_key_and_env(
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Result<Self, ModelError> {
        let mut adapter = Self::new(api_key, model)?;
        if let Some(interval) = configured_request_interval_from_env()? {
            let shared_path = configured_shared_pacer_path_from_env()?;
            adapter.request_pacer = Some(Arc::new(RequestPacer::new(interval, shared_path)));
        }
        adapter.attempt_telemetry_path = configured_attempt_telemetry_path_from_env()?;
        Ok(adapter)
    }

    pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Result<Self, ModelError> {
        Self::with_base_url(api_key, model, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(
        api_key: impl Into<String>,
        model: impl Into<String>,
        base_url: &str,
    ) -> Result<Self, ModelError> {
        let api_key = api_key.into();
        let model = model.into();
        if api_key.trim().is_empty() {
            return Err(ModelError::new(
                ModelErrorKind::Credentials,
                "Gemini API key must not be empty",
            ));
        }
        if model.trim().is_empty() {
            return Err(ModelError::new(
                ModelErrorKind::Protocol,
                "Google model identifier must not be empty",
            ));
        }

        let base_url = Url::parse(base_url).map_err(|error| {
            ModelError::new(
                ModelErrorKind::Protocol,
                format!("invalid Gemini API base URL: {error}"),
            )
        })?;
        let client = crate::network::client_builder()
            .map_err(|error| {
                ModelError::new(
                    ModelErrorKind::Transport,
                    format!("failed to configure HTTP client: {}", error.message()),
                )
            })?
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(DEFAULT_TIMEOUT)
            .build()
            .map_err(|error| {
                ModelError::new(
                    ModelErrorKind::Transport,
                    format!("failed to build HTTP client: {error}"),
                )
            })?;

        Ok(Self {
            client,
            api_key,
            base_url,
            model,
            single_attempt: false,
            accounted_retry: false,
            request_pacer: None,
            attempt_telemetry_path: None,
            execution_budget: Mutex::new(None),
            execution_telemetry: crate::network::ExecutionTelemetryCounters::default(),
        })
    }

    fn write_accounting_event(&self, value: Value, attempts: u32) -> Result<(), ModelError> {
        let fail = || {
            ModelError::new(
                ModelErrorKind::Protocol,
                "Google accounted telemetry write failed",
            )
            .with_provider_attempts(attempts)
        };
        let path = self.attempt_telemetry_path.as_ref().ok_or_else(fail)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|_| fail())?;
        writeln!(file, "{value}").map_err(|_| fail())
    }

    fn log_accounted(
        &self,
        call: &str,
        attempt: u32,
        status: u16,
        usage: &str,
        debit: Tokens,
        reserve: Tokens,
    ) -> Result<(), ModelError> {
        self.write_accounting_event(json!({"schema_version":"reason-google-accounted-v1",
            "event":"accounted_attempt","model":self.model,"call_id":call,"attempt":attempt,
            "status_code":status,"usage":usage,"charged_input":debit.input,"charged_output":debit.output,
            "charged_total":debit.total(),"reserved_input":reserve.input,"reserved_output":reserve.output}), attempt)
    }

    fn log_retry_event(
        &self,
        call: &str,
        attempt: u32,
        event: &str,
        reason: &str,
        delay: Duration,
        elapsed: Duration,
    ) -> Result<(), ModelError> {
        self.write_accounting_event(
            json!({"schema_version":"reason-google-accounted-v1",
            "event":event,"model":self.model,"call_id":call,"attempt":attempt,
            "reason":reason,"wait_ms":delay.as_millis(),"elapsed_ms":elapsed.as_millis()}),
            attempt,
        )
    }

    async fn generate_inner(&self, request: ModelRequest) -> Result<ModelResponse, ModelError> {
        let endpoint = self.base_url.join("interactions").map_err(|error| {
            ModelError::new(
                ModelErrorKind::Protocol,
                format!("failed to construct Gemini Interactions endpoint: {error}"),
            )
        })?;

        let logical_bytes = if self.accounted_retry {
            Some(
                crate::http_observation::measure_model_request(&request)?
                    .1
                    .request_utf8_json_bytes,
            )
        } else {
            None
        };
        let body = InteractionRequest {
            model: &self.model,
            input: request.task,
            system_instruction: request.system,
            response_format: response_format(request.output_format),
            generation_config: GenerationConfig {
                max_output_tokens: request.max_tokens,
                seed: request.random_seed.map(normalize_google_seed),
                temperature: GOOGLE_RECOMMENDED_TEMPERATURE,
            },
            store: false,
        };

        let accounting = if self.accounted_retry {
            let limits = retry_budget::limits().ok_or_else(|| {
                ModelError::new(
                    ModelErrorKind::Protocol,
                    "missing Google accounted retry limits",
                )
            })?;
            if self.model != "gemini-3.5-flash-lite"
                || !self.single_attempt
                || self.attempt_telemetry_path.is_none()
            {
                return Err(ModelError::new(
                    ModelErrorKind::Protocol,
                    "invalid Google accounted retry mode",
                ));
            }
            let output = body
                .generation_config
                .max_output_tokens
                .filter(|n| (1..=1024).contains(n))
                .ok_or_else(|| {
                    ModelError::new(
                        ModelErrorKind::Protocol,
                        "invalid Google accounted output cap",
                    )
                })?;
            let wire = serde_json::to_vec(&body)
                .map_err(|_| {
                    ModelError::new(ModelErrorKind::Protocol, "invalid Google accounted wire")
                })?
                .len() as u64;
            Some((
                limits,
                Tokens {
                    input: wire
                        .max(logical_bytes.unwrap_or_default())
                        .saturating_add(retry_budget::INPUT_OVERHEAD),
                    output: u64::from(output),
                },
            ))
        } else {
            None
        };
        let mut charged = Tokens::default();
        let mut retry_wait = Duration::ZERO;
        let call_sequence = GOOGLE_ATTEMPT_TELEMETRY_CALL_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let call_id = format!("g{}-{call_sequence}", std::process::id());
        let mut provider_attempts = 0u32;
        let mut rate_limit_retries = 0usize;
        let mut transient_retries = 0usize;
        let mut empty_text_retries = 0usize;
        let mut cumulative_usage = ModelUsage {
            input_tokens: Some(0),
            output_tokens: Some(0),
            total_tokens: Some(0),
        };
        let execution_budget = *self
            .execution_budget
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut used_wait = Duration::ZERO;
        let mut used_active = Duration::ZERO;

        loop {
            if let Some((limits, reserve)) = accounting {
                if !charged.add(reserve).fits(limits) {
                    retry_budget::publish(charged.usage());
                    retry_budget::refuse("google_attempt_reservation_exhausted");
                    return Err(ModelError {
                        kind: ModelErrorKind::Protocol,
                        message: "google_attempt_reservation_exhausted".into(),
                        provider_attempts,
                    });
                }
            }
            if let Some(pacer) = &self.request_pacer {
                let waited = pacer
                    .wait(execution_budget, used_wait)
                    .await
                    .map_err(|e| e.with_provider_attempts(provider_attempts))?;
                crate::network::bounded_wait(waited, used_wait, execution_budget)
                    .map_err(|e| e.with_provider_attempts(provider_attempts))?;
                used_wait = used_wait.saturating_add(waited);
                self.execution_telemetry
                    .wait_completed(crate::network::ProviderWaitKind::Pacing, waited);
            }

            let active_remaining =
                crate::network::remaining_active_budget(used_active, execution_budget)
                    .map_err(|e| e.with_provider_attempts(provider_attempts))?;
            provider_attempts = provider_attempts.saturating_add(1);
            self.execution_telemetry.attempt_started();
            let mut attempt_telemetry = GoogleAttemptTelemetryGuard::start(
                self.attempt_telemetry_path.as_deref(),
                &call_id,
                &self.model,
                provider_attempts,
            );
            let attempt_started = Instant::now();
            let send = self
                .client
                .post(endpoint.clone())
                .header("x-goog-api-key", &self.api_key)
                .json(&body)
                .send();
            let response = if let Some(remaining) = active_remaining {
                match tokio::time::timeout(remaining, send).await {
                    Ok(result) => {
                        let elapsed = attempt_started.elapsed();
                        used_active = used_active.saturating_add(elapsed);
                        self.execution_telemetry.attempt_completed(elapsed);
                        result
                    }
                    Err(_) => {
                        let elapsed = attempt_started.elapsed();
                        self.execution_telemetry.active_elapsed(elapsed);
                        return Err(ModelError::new(
                            ModelErrorKind::Timeout,
                            "Gemini provider active execution budget exhausted",
                        )
                        .with_provider_attempts(provider_attempts));
                    }
                }
            } else {
                let result = send.await;
                let elapsed = attempt_started.elapsed();
                used_active = used_active.saturating_add(elapsed);
                self.execution_telemetry.attempt_completed(elapsed);
                result
            };
            let response = match response {
                Ok(response) => response,
                Err(error) => {
                    let kind = if error.is_timeout() {
                        ModelErrorKind::Timeout
                    } else {
                        ModelErrorKind::Transport
                    };
                    attempt_telemetry.complete();
                    log_google_attempt_telemetry(
                        self.attempt_telemetry_path.as_deref(),
                        GoogleAttemptTelemetryEvent {
                            schema_version: "reason-google-attempt-telemetry-v1",
                            event: "transport_error",
                            call_id: &call_id,
                            model: &self.model,
                            attempt: provider_attempts,
                            elapsed_ms: attempt_telemetry.elapsed().as_millis(),
                            status_code: None,
                            error_class: Some(model_error_kind_name(kind)),
                            retry_delay_ms: None,
                            quota_window: None,
                            provider_status: None,
                            rate_limit_headers: None,
                        },
                    );
                    let detail = if error.is_timeout() {
                        "Gemini API request timed out".to_string()
                    } else {
                        format!("Gemini API request failed: {error}")
                    };
                    return Err(
                        ModelError::new(kind, detail).with_provider_attempts(provider_attempts)
                    );
                }
            };

            let status = response.status();
            if self.accounted_retry && status.is_success() && status != StatusCode::OK {
                return Err(ModelError::new(
                    ModelErrorKind::Protocol,
                    "unexpected Google success status",
                )
                .with_provider_attempts(provider_attempts));
            }
            let rate_limit_headers = google_rate_limit_header_summary(response.headers());
            log_google_attempt_telemetry(
                self.attempt_telemetry_path.as_deref(),
                GoogleAttemptTelemetryEvent {
                    schema_version: "reason-google-attempt-telemetry-v1",
                    event: "http_headers",
                    call_id: &call_id,
                    model: &self.model,
                    attempt: provider_attempts,
                    elapsed_ms: attempt_telemetry.elapsed().as_millis(),
                    status_code: Some(status.as_u16()),
                    error_class: None,
                    retry_delay_ms: None,
                    quota_window: None,
                    provider_status: None,
                    rate_limit_headers: (!rate_limit_headers.is_empty())
                        .then_some(rate_limit_headers.as_str()),
                },
            );
            if !status.is_success() {
                let headers = response.headers().clone();
                let rate_limit_delay = rate_limit_delay(&headers, rate_limit_retries);
                let error_body = response.text().await;
                if self.accounted_retry && error_body.is_err() {
                    return Err(ModelError::new(
                        ModelErrorKind::Transport,
                        "Google error response body unreadable",
                    )
                    .with_provider_attempts(provider_attempts));
                }
                let body = error_body.unwrap_or_default();
                let kind = classify_http_error(status, &body);
                let quota_window = structured_google_quota_window(&body).map(quota_window_name);
                let provider_status = if self.accounted_retry && status == StatusCode::BAD_REQUEST {
                    None // Only the allowlisted status is recorded in http_400_diagnostic.
                } else {
                    google_provider_status(&body)
                };
                let detail = google_error_detail(&body);
                log_google_attempt_telemetry(
                    self.attempt_telemetry_path.as_deref(),
                    GoogleAttemptTelemetryEvent {
                        schema_version: "reason-google-attempt-telemetry-v1",
                        event: "http_response",
                        call_id: &call_id,
                        model: &self.model,
                        attempt: provider_attempts,
                        elapsed_ms: attempt_telemetry.elapsed().as_millis(),
                        status_code: Some(status.as_u16()),
                        error_class: Some(model_error_kind_name(kind)),
                        retry_delay_ms: None,
                        quota_window,
                        provider_status: provider_status.as_deref(),
                        rate_limit_headers: (!rate_limit_headers.is_empty())
                            .then_some(rate_limit_headers.as_str()),
                    },
                );
                attempt_telemetry.complete();

                if let Some((limits, reserve)) = accounting {
                    if status == StatusCode::BAD_REQUEST {
                        let mut diagnostic = google_bad_request_diagnostic(&body);
                        diagnostic["schema_version"] = json!("reason-google-accounted-v1");
                        diagnostic["event"] = json!("http_400_diagnostic");
                        diagnostic["model"] = json!(self.model);
                        diagnostic["call_id"] = json!(call_id);
                        diagnostic["attempt"] = json!(provider_attempts);
                        diagnostic["reserved_input"] = json!(reserve.input);
                        diagnostic["reserved_output"] = json!(reserve.output);
                        diagnostic["retry_after_present"] =
                            json!(headers.contains_key(RETRY_AFTER));
                        self.write_accounting_event(diagnostic, provider_attempts)?;
                    }
                    // Only a directly observed 503 is eligible. Unknown usage on a rejected
                    // attempt is charged the entire reservation, never zero.
                    if status == StatusCode::SERVICE_UNAVAILABLE {
                        let decision =
                            accounted_503_delay(&headers, &body, provider_attempts, retry_wait);
                        if decision.is_ok()
                            || matches!(
                                decision,
                                Err("attempt_limit" | "retry_wait_limit" | "retry_hint_invalid")
                            )
                        {
                            let debit = match google_error_debit(&body, reserve) {
                                Ok(debit) => debit,
                                Err(error) => {
                                    self.log_retry_event(
                                        &call_id,
                                        provider_attempts,
                                        "retry_decision",
                                        "invalid_error_usage",
                                        Duration::ZERO,
                                        Duration::ZERO,
                                    )?;
                                    return Err(error.with_provider_attempts(provider_attempts));
                                }
                            };
                            if !debit.0.within(reserve) || !charged.add(debit.0).fits(limits) {
                                return Err(ModelError::new(
                                    ModelErrorKind::Protocol,
                                    "Google error usage outside reservation",
                                )
                                .with_provider_attempts(provider_attempts));
                            }
                            charged = charged.add(debit.0);
                            self.log_accounted(
                                &call_id,
                                provider_attempts,
                                503,
                                debit.1,
                                debit.0,
                                reserve,
                            )?;
                            let decision = decision.and_then(|delay| {
                                if !charged.add(reserve).fits(limits) {
                                    return Err("token_reservation_limit");
                                }
                                crate::network::bounded_wait(delay, used_wait, execution_budget)
                                    .map_err(|_| "execution_wait_budget")
                            });
                            match decision {
                                Ok(delay) => {
                                    self.log_retry_event(
                                        &call_id,
                                        provider_attempts,
                                        "retry_decision",
                                        "retry",
                                        delay,
                                        Duration::ZERO,
                                    )?;
                                    let started = Instant::now();
                                    tokio::time::sleep(delay).await;
                                    let elapsed = started.elapsed();
                                    self.log_retry_event(
                                        &call_id,
                                        provider_attempts,
                                        "retry_wait",
                                        "retry",
                                        delay,
                                        elapsed,
                                    )?;
                                    retry_wait = retry_wait.saturating_add(delay);
                                    used_wait = used_wait.saturating_add(delay);
                                    self.execution_telemetry.wait_completed(
                                        crate::network::ProviderWaitKind::Retry,
                                        delay,
                                    );
                                    continue;
                                }
                                Err(reason) => {
                                    self.log_retry_event(
                                        &call_id,
                                        provider_attempts,
                                        "retry_decision",
                                        reason,
                                        Duration::ZERO,
                                        Duration::ZERO,
                                    )?;
                                    retry_budget::publish(charged.usage());
                                    return Err(ModelError::new(
                                        ModelErrorKind::ProviderUnavailable,
                                        format!("Google HTTP 503; retry_decision={reason}"),
                                    )
                                    .with_provider_attempts(provider_attempts));
                                }
                            }
                        } else if let Err(reason) = decision {
                            // Preserve fixed diagnostic labels only. Conflicting evidence
                            // must never become eligible for retry or quarantine.
                            if reason == "conflicting_error" {
                                self.write_accounting_event(json!({
                                    "schema_version":"reason-google-accounted-v1",
                                    "event":"http_503_conflict_diagnostic", "model":self.model,
                                    "call_id":call_id, "attempt":provider_attempts,
                                    "conflict_class":google_503_conflict_reason(&body).unwrap_or("unknown"),
                                    "failure_policy":google_error_policy(503, &body),
                                    "interactions_code":google_interactions_error_code(&body),
                                }), provider_attempts)?;
                            }
                            self.log_retry_event(
                                &call_id,
                                provider_attempts,
                                "retry_decision",
                                reason,
                                Duration::ZERO,
                                Duration::ZERO,
                            )?;
                        }
                    }
                    // No replays for quota/auth/billing, 429, timeouts, other 5xx, or
                    // conflicting/malformed error evidence.
                    return Err(ModelError::new(
                        kind,
                        format!("Google HTTP {status}; non-retryable accounted failure"),
                    )
                    .with_provider_attempts(provider_attempts));
                }

                if status == StatusCode::TOO_MANY_REQUESTS
                    && kind == ModelErrorKind::RateLimit
                    && !self.single_attempt
                    && rate_limit_retries < MAX_RATE_LIMIT_RETRIES
                    && provider_attempts < MAX_PROVIDER_ATTEMPTS
                {
                    rate_limit_retries += 1;
                    log_retry_scheduled_telemetry(
                        &attempt_telemetry,
                        kind,
                        rate_limit_delay,
                        quota_window,
                    );
                    let delay =
                        crate::network::bounded_wait(rate_limit_delay, used_wait, execution_budget)
                            .map_err(|error| error.with_provider_attempts(provider_attempts))?;
                    tokio::time::sleep(delay).await;
                    used_wait = used_wait.saturating_add(delay);
                    self.execution_telemetry
                        .wait_completed(crate::network::ProviderWaitKind::Retry, delay);
                    // Error responses do not report model usage through this
                    // contract; a later success must not appear complete.
                    cumulative_usage = ModelUsage::default();
                    continue;
                }

                if is_transient_http_status(status)
                    && !self.single_attempt
                    && transient_retries < MAX_TRANSIENT_RETRIES
                    && provider_attempts < MAX_PROVIDER_ATTEMPTS
                {
                    let delay = transient_retry_delay(transient_retries);
                    transient_retries += 1;
                    log_retry_scheduled_telemetry(&attempt_telemetry, kind, delay, quota_window);
                    let delay = crate::network::bounded_wait(delay, used_wait, execution_budget)
                        .map_err(|error| error.with_provider_attempts(provider_attempts))?;
                    tokio::time::sleep(delay).await;
                    used_wait = used_wait.saturating_add(delay);
                    self.execution_telemetry
                        .wait_completed(crate::network::ProviderWaitKind::Retry, delay);
                    cumulative_usage = ModelUsage::default();
                    continue;
                }

                return Err(ModelError::new(
                    kind,
                    format!(
                        "Gemini API returned HTTP {status} after {provider_attempts} provider attempts{detail}"
                    ),
                )
                .with_provider_attempts(provider_attempts));
            }

            log_google_attempt_telemetry(
                self.attempt_telemetry_path.as_deref(),
                GoogleAttemptTelemetryEvent {
                    schema_version: "reason-google-attempt-telemetry-v1",
                    event: "http_response",
                    call_id: &call_id,
                    model: &self.model,
                    attempt: provider_attempts,
                    elapsed_ms: attempt_telemetry.elapsed().as_millis(),
                    status_code: Some(status.as_u16()),
                    error_class: None,
                    retry_delay_ms: None,
                    quota_window: None,
                    provider_status: None,
                    rate_limit_headers: (!rate_limit_headers.is_empty())
                        .then_some(rate_limit_headers.as_str()),
                },
            );
            attempt_telemetry.complete();

            let response: InteractionResponse = response.json().await.map_err(|error| {
                ModelError::new(
                    ModelErrorKind::Protocol,
                    format!("invalid Gemini Interactions response: {error}"),
                )
                .with_provider_attempts(provider_attempts)
            })?;
            // Empty-text responses can still consume tokens. Preserve every
            // measurable field across successful HTTP responses before retrying.
            // Missing fields and arithmetic overflow remain unmeasurable.
            let usage = response.usage.as_ref();
            cumulative_usage.input_tokens = add_reported_usage(
                cumulative_usage.input_tokens,
                usage.and_then(|usage| usage.total_input_tokens),
            );
            cumulative_usage.output_tokens = add_reported_usage(
                cumulative_usage.output_tokens,
                usage.and_then(|usage| usage.total_output_tokens),
            );
            cumulative_usage.total_tokens = add_reported_usage(
                cumulative_usage.total_tokens,
                usage.and_then(|usage| usage.total_tokens),
            );
            if let Some((limits, reserve)) = accounting {
                let exact = Tokens::from_usage(&cumulative_usage).ok_or_else(|| {
                    ModelError::new(
                        ModelErrorKind::Protocol,
                        "Google successful response usage unknown",
                    )
                    .with_provider_attempts(provider_attempts)
                })?;
                if !exact.within(reserve)
                    || !charged.add(exact).fits(limits)
                    || response.model.as_deref() != Some(self.model.as_str())
                {
                    return Err(ModelError::new(
                        ModelErrorKind::Protocol,
                        "Google response violated model pin or reservation",
                    )
                    .with_provider_attempts(provider_attempts));
                }
                charged = charged.add(exact);
                self.log_accounted(&call_id, provider_attempts, 200, "reported", exact, reserve)?;
                retry_budget::publish(charged.usage());
                // The task-local debit includes reservations. Adapter usage remains
                // actual only when every attempt is reported.
                if provider_attempts > 1 {
                    cumulative_usage = ModelUsage::default();
                }
            }
            let text = match response.text() {
                Ok(text) => text,
                Err(error)
                    if error.kind == ModelErrorKind::Protocol
                        && !self.single_attempt
                        && empty_text_retries < MAX_EMPTY_TEXT_RETRIES
                        && provider_attempts < MAX_PROVIDER_ATTEMPTS =>
                {
                    empty_text_retries += 1;
                    let delay = crate::network::bounded_wait(
                        transient_retry_delay(0),
                        used_wait,
                        execution_budget,
                    )
                    .map_err(|error| error.with_provider_attempts(provider_attempts))?;
                    tokio::time::sleep(delay).await;
                    used_wait = used_wait.saturating_add(delay);
                    self.execution_telemetry
                        .wait_completed(crate::network::ProviderWaitKind::Retry, delay);
                    continue;
                }
                Err(error) => return Err(error.with_provider_attempts(provider_attempts)),
            };
            return Ok(ModelResponse {
                text,
                model: response.model.unwrap_or_else(|| self.model.clone()),
                usage: cumulative_usage,
                provider_attempts,
                finish_reason: response.status,
            });
        }
    }
}

fn google_error_debit(body: &str, reserve: Tokens) -> Result<(Tokens, &'static str), ModelError> {
    let parsed = serde_json::from_str::<Value>(body).ok();
    if parsed.is_none() && (body.trim_start().starts_with('{') || body.contains("\"usage\"")) {
        return Err(ModelError::new(
            ModelErrorKind::Protocol,
            "Google malformed error envelope",
        ));
    }
    if let Some(u) = parsed.as_ref().and_then(|v| v.get("usage")) {
        let invalid = || ModelError::new(ModelErrorKind::Protocol, "Google malformed error usage");
        let usage: Usage = serde_json::from_value(u.clone()).map_err(|_| invalid())?;
        let exact = Tokens::from_usage(&ModelUsage {
            input_tokens: usage.total_input_tokens,
            output_tokens: usage.total_output_tokens,
            total_tokens: usage.total_tokens,
        })
        .ok_or_else(invalid)?;
        Ok((exact, "reported"))
    } else {
        Ok((reserve, "reserved"))
    }
}

// Interactions errors use string codes, unlike the legacy RPC envelope.
// Keep the original fail-closed global-marker and status checks.
fn google_503_conflict_reason(body: &str) -> Option<&'static str> {
    let lower = body.to_ascii_lowercase();
    if [
        "quota",
        "billing",
        "credit",
        "resource_exhausted",
        "permission_denied",
        "unauthenticated",
        "api_key_invalid",
        "invalid api key",
        "payment",
        "daily limit",
        "forbidden",
        "rate limit",
        "rate_limit",
        "too_many_requests",
        "authentication",
        "permission denied",
        "unauthorized",
        "failed_precondition",
        "api key",
    ]
    .iter()
    .any(|x| lower.contains(x))
    {
        return Some("global_marker");
    }
    let parsed = serde_json::from_str::<Value>(body).ok();
    if let Some(error) = parsed.as_ref().and_then(|v| v.get("error")) {
        if !error.is_object() {
            return Some("invalid_error_envelope");
        }
        if error
            .get("status")
            .is_some_and(|v| v.as_str() != Some("UNAVAILABLE"))
        {
            return Some("status_mismatch");
        }
        if error
            .get("code")
            .is_some_and(|v| v.as_u64() != Some(503) && v.as_str() != Some("service_unavailable"))
        {
            return Some("code_mismatch");
        }
        if error.get("code").and_then(Value::as_str) == Some("service_unavailable")
            && !error
                .get("message")
                .and_then(Value::as_str)
                .is_some_and(|v| !v.trim().is_empty())
        {
            return Some("invalid_error_envelope");
        }
    }
    None
}

fn accounted_503_delay(
    headers: &reqwest::header::HeaderMap,
    body: &str,
    attempt: u32,
    spent: Duration,
) -> Result<Duration, &'static str> {
    if google_error_policy(503, body) != "transient_unavailable" {
        return Err("conflicting_error");
    }
    if !(1..=4).contains(&attempt) {
        return Err("attempt_limit");
    }
    let parsed = serde_json::from_str::<Value>(body).ok();
    // Validate the final attempt's provider wait hint too, before allowing
    // the coordinator to quarantine an exhausted transient observation.
    let mut delay = Duration::from_secs([30, 60, 120, 0][attempt as usize - 1]);
    for value in headers.get_all(RETRY_AFTER) {
        let value = value.to_str().map_err(|_| "retry_hint_invalid")?;
        let hint = if let Ok(secs) = value.parse::<u64>() {
            Duration::from_secs(secs)
        } else {
            httpdate::parse_http_date(value)
                .map_err(|_| "retry_hint_invalid")?
                .duration_since(SystemTime::now())
                .unwrap_or_default()
        };
        delay = delay.max(hint);
    }
    if let Some(details) = parsed
        .as_ref()
        .and_then(|v| v.pointer("/error/details"))
        .and_then(Value::as_array)
    {
        for item in details {
            if item
                .get("@type")
                .and_then(Value::as_str)
                .is_some_and(|s| s.ends_with("google.rpc.RetryInfo"))
            {
                let hint = item
                    .get("retryDelay")
                    .or_else(|| item.get("retry_delay"))
                    .and_then(Value::as_str)
                    .and_then(parse_google_duration)
                    .ok_or("retry_hint_invalid")?;
                delay = delay.max(hint);
            }
        }
    }
    if delay > Duration::from_secs(120) {
        return Err("retry_wait_limit");
    }
    if attempt == 4 {
        return Err("attempt_limit");
    }
    if spent.saturating_add(delay) > Duration::from_secs(210) {
        return Err("retry_wait_limit");
    }
    Ok(delay)
}

fn add_reported_usage(total: Option<u64>, next: Option<u64>) -> Option<u64> {
    total
        .zip(next)
        .and_then(|(total, next)| total.checked_add(next))
}

impl ModelAdapter for GoogleAdapter {
    fn generate<'a>(
        &'a self,
        request: ModelRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<ModelResponse, ModelError>> + Send + 'a>,
    > {
        Box::pin(self.generate_inner(request))
    }

    fn configure_execution_budget(&self, budget: Option<ModelExecutionBudget>) {
        *self
            .execution_budget
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = budget;
    }

    fn execution_telemetry_snapshot(&self) -> Option<ModelExecutionTelemetrySnapshot> {
        Some(self.execution_telemetry.snapshot())
    }
}

#[derive(Debug, Serialize)]
struct InteractionRequest<'a> {
    model: &'a str,
    input: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<String>,
    response_format: ResponseFormat,
    generation_config: GenerationConfig,
    store: bool,
}

#[derive(Debug, Serialize)]
struct GenerationConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u32>,
    temperature: f32,
}

fn normalize_google_seed(seed: u64) -> u32 {
    const GOOGLE_SEED_DOMAIN: u64 = i32::MAX as u64 + 1;
    (seed % GOOGLE_SEED_DOMAIN) as u32
}

#[derive(Debug, Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    kind: &'static str,
    mime_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    schema: Option<Value>,
}

fn configured_request_interval_from_env() -> Result<Option<Duration>, ModelError> {
    let Ok(raw) = env::var(GOOGLE_MIN_REQUEST_INTERVAL_MS_ENV) else {
        return Ok(None);
    };
    parse_request_interval_ms(&raw)
}

fn configured_shared_pacer_path_from_env() -> Result<Option<PathBuf>, ModelError> {
    let Ok(raw) = env::var(GOOGLE_SHARED_PACER_PATH_ENV) else {
        return Ok(None);
    };
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err(ModelError::new(
            ModelErrorKind::Protocol,
            format!("{GOOGLE_SHARED_PACER_PATH_ENV} must be an absolute path"),
        ));
    }
    Ok(Some(path))
}

fn configured_attempt_telemetry_path_from_env() -> Result<Option<PathBuf>, ModelError> {
    let Ok(raw) = env::var(GOOGLE_ATTEMPT_TELEMETRY_PATH_ENV) else {
        return Ok(None);
    };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let path = PathBuf::from(raw);
    if !path.is_absolute() {
        return Err(ModelError::new(
            ModelErrorKind::Protocol,
            format!("{GOOGLE_ATTEMPT_TELEMETRY_PATH_ENV} must be an absolute path"),
        ));
    }
    Ok(Some(path))
}

fn log_google_attempt_telemetry(path: Option<&Path>, event: GoogleAttemptTelemetryEvent<'_>) {
    let Some(path) = path else {
        return;
    };
    let Ok(line) = serde_json::to_string(&event) else {
        eprintln!("[google-attempt-telemetry-error] failed to serialize event");
        return;
    };
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(mut file) => {
            if let Err(error) = writeln!(file, "{line}") {
                eprintln!("[google-attempt-telemetry-error] failed to append event: {error}");
            }
        }
        Err(error) => {
            eprintln!("[google-attempt-telemetry-error] failed to open telemetry path: {error}");
        }
    }
}

fn parse_request_interval_ms(raw: &str) -> Result<Option<Duration>, ModelError> {
    let millis = raw.trim().parse::<u64>().map_err(|_| {
        ModelError::new(
            ModelErrorKind::Protocol,
            format!(
                "{GOOGLE_MIN_REQUEST_INTERVAL_MS_ENV} must be an integer number of milliseconds"
            ),
        )
    })?;
    if millis == 0 {
        return Ok(None);
    }
    let interval = Duration::from_millis(millis);
    if interval > MAX_CONFIGURED_REQUEST_INTERVAL {
        return Err(ModelError::new(
            ModelErrorKind::Protocol,
            format!(
                "{GOOGLE_MIN_REQUEST_INTERVAL_MS_ENV} must not exceed {} ms",
                MAX_CONFIGURED_REQUEST_INTERVAL.as_millis()
            ),
        ));
    }
    Ok(Some(interval))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GoogleQuotaWindow {
    ShortWindow,
    Daily,
    Ambiguous,
}

fn parse_google_duration(value: &str) -> Option<Duration> {
    let seconds = value.strip_suffix('s')?.parse::<f64>().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    Duration::try_from_secs_f64(seconds).ok()
}

fn structured_google_quota_window(body: &str) -> Option<GoogleQuotaWindow> {
    let value = serde_json::from_str::<Value>(body).ok()?;
    let error = value.get("error")?;
    let details = error.get("details").and_then(Value::as_array)?;

    let mut saw_quota_violation = false;
    let mut saw_short_window = false;
    let mut saw_daily = false;
    let mut saw_short_retry_info = false;

    for detail in details {
        let item_type = detail
            .get("@type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if item_type.ends_with("google.rpc.RetryInfo") {
            saw_short_retry_info = detail
                .get("retryDelay")
                .or_else(|| detail.get("retry_delay"))
                .and_then(Value::as_str)
                .and_then(parse_google_duration)
                .is_some_and(|delay| {
                    delay > Duration::ZERO && delay <= MAX_STRUCTURED_SHORT_RETRY_DELAY
                });
        }

        let Some(violations) = detail.get("violations").and_then(Value::as_array) else {
            continue;
        };
        for violation in violations {
            saw_quota_violation = true;
            let quota_id = violation
                .get("quotaId")
                .or_else(|| violation.get("quota_id"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if quota_id.contains("perday") || quota_id.contains("daily") {
                saw_daily = true;
            } else if quota_id.contains("perminute")
                || quota_id.contains("persecond")
                || quota_id.contains("per10minute")
                || quota_id.contains("per10minutes")
            {
                saw_short_window = true;
            }
        }
    }

    // Daily evidence always wins. A bounded structured RetryInfo can identify a short
    // reset only when it is conflict-free; generic quota text remains fail-closed.
    if saw_daily {
        Some(GoogleQuotaWindow::Daily)
    } else if saw_short_window || saw_short_retry_info {
        Some(GoogleQuotaWindow::ShortWindow)
    } else if saw_quota_violation {
        Some(GoogleQuotaWindow::Ambiguous)
    } else {
        None
    }
}

fn quota_window_name(window: GoogleQuotaWindow) -> &'static str {
    match window {
        GoogleQuotaWindow::ShortWindow => "short_window",
        GoogleQuotaWindow::Daily => "daily",
        GoogleQuotaWindow::Ambiguous => "ambiguous",
    }
}

fn model_error_kind_name(kind: ModelErrorKind) -> &'static str {
    match kind {
        ModelErrorKind::Credentials => "credentials",
        ModelErrorKind::Transport => "transport",
        ModelErrorKind::Provider => "provider",
        ModelErrorKind::RateLimit => "rate_limit",
        ModelErrorKind::Quota => "quota",
        ModelErrorKind::ProviderUnavailable => "provider_unavailable",
        ModelErrorKind::Timeout => "timeout",
        ModelErrorKind::Protocol => "protocol",
        ModelErrorKind::UnsupportedCapability => "unsupported_capability",
    }
}

fn google_rate_limit_header_summary(headers: &reqwest::header::HeaderMap) -> String {
    const SAFE_HEADERS: &[&str] = &[
        "retry-after",
        "ratelimit-limit",
        "ratelimit-remaining",
        "ratelimit-reset",
        "x-ratelimit-limit",
        "x-ratelimit-remaining",
        "x-ratelimit-reset",
        "x-ratelimit-limit-requests",
        "x-ratelimit-remaining-requests",
        "x-ratelimit-reset-requests",
        "x-ratelimit-limit-tokens",
        "x-ratelimit-remaining-tokens",
        "x-ratelimit-reset-tokens",
    ];

    SAFE_HEADERS
        .iter()
        .filter_map(|name| {
            headers
                .get(*name)
                .and_then(|value| value.to_str().ok())
                .map(|value| format!("{name}={}", truncate_diagnostic(value, 96)))
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn log_retry_scheduled_telemetry(
    attempt: &GoogleAttemptTelemetryGuard<'_>,
    kind: ModelErrorKind,
    delay: Duration,
    quota_window: Option<&str>,
) {
    log_google_attempt_telemetry(
        attempt.path,
        GoogleAttemptTelemetryEvent {
            schema_version: "reason-google-attempt-telemetry-v1",
            event: "retry_scheduled",
            call_id: attempt.call_id,
            model: attempt.model,
            attempt: attempt.attempt,
            elapsed_ms: attempt.elapsed().as_millis(),
            status_code: None,
            error_class: Some(model_error_kind_name(kind)),
            retry_delay_ms: Some(delay.as_millis()),
            quota_window,
            provider_status: None,
            rate_limit_headers: None,
        },
    );
}

fn classify_http_error(status: StatusCode, body: &str) -> ModelErrorKind {
    if status == StatusCode::TOO_MANY_REQUESTS {
        match structured_google_quota_window(body) {
            Some(GoogleQuotaWindow::ShortWindow) => return ModelErrorKind::RateLimit,
            Some(GoogleQuotaWindow::Daily | GoogleQuotaWindow::Ambiguous) => {
                return ModelErrorKind::Quota;
            }
            None => {}
        }

        let normalized = body.to_ascii_lowercase();
        if [
            "quota",
            "billing",
            "credit",
            "resource_exhausted",
            "free_tier_requests",
        ]
        .iter()
        .any(|needle| normalized.contains(needle))
        {
            ModelErrorKind::Quota
        } else {
            ModelErrorKind::RateLimit
        }
    } else if status == StatusCode::PAYMENT_REQUIRED {
        ModelErrorKind::Quota
    } else if status == StatusCode::REQUEST_TIMEOUT || status == StatusCode::GATEWAY_TIMEOUT {
        ModelErrorKind::Timeout
    } else if matches!(status.as_u16(), 502 | 503) || status.is_server_error() {
        ModelErrorKind::ProviderUnavailable
    } else if status == StatusCode::UNAUTHORIZED {
        ModelErrorKind::Credentials
    } else {
        ModelErrorKind::Provider
    }
}

fn is_transient_http_status(status: StatusCode) -> bool {
    matches!(status.as_u16(), 500 | 502 | 503 | 504)
}

fn transient_retry_base_delay(retry_index: usize) -> Duration {
    TRANSIENT_BACKOFF_SCHEDULE
        .get(retry_index)
        .copied()
        .unwrap_or_else(|| {
            *TRANSIENT_BACKOFF_SCHEDULE
                .last()
                .expect("non-empty schedule")
        })
}

fn retry_delay_with_equal_jitter(base: Duration) -> Duration {
    retry_delay_with_equal_jitter_entropy(base, rand::random::<u64>())
}

fn retry_delay_with_equal_jitter_entropy(base: Duration, entropy: u64) -> Duration {
    let base_ms = u64::try_from(base.as_millis()).unwrap_or(u64::MAX);
    if base_ms <= 1 {
        return base;
    }
    let floor_ms = base_ms / 2;
    let jitter_span_ms = base_ms.saturating_sub(floor_ms);
    let jitter_ms = entropy % jitter_span_ms.saturating_add(1);
    Duration::from_millis(floor_ms.saturating_add(jitter_ms))
}

fn transient_retry_delay(retry_index: usize) -> Duration {
    retry_delay_with_equal_jitter(transient_retry_base_delay(retry_index))
}

// Diagnostic labels only; never emit provider-supplied free text, headers,
// request content, API credentials, or arbitrary JSON fields.
fn google_interactions_error_code(body: &str) -> &'static str {
    let parsed = serde_json::from_str::<Value>(body).ok();
    match parsed
        .as_ref()
        .and_then(|v| v.pointer("/error/code"))
        .and_then(Value::as_str)
    {
        Some("service_unavailable") => "service_unavailable",
        Some("safety") => "safety",
        Some("recitation") => "recitation",
        Some("language") => "language",
        Some("prohibited_content") => "prohibited_content",
        Some("spii") => "spii",
        Some("blocklist") => "blocklist",
        Some("content_blocked") => "content_blocked",
        Some("quota_exceeded" | "rate_limit_exceeded" | "too_many_requests") => {
            "quota_or_rate_limit"
        }
        Some(
            "authentication" | "permission_denied" | "payment_required" | "failed_precondition",
        ) => "global_restriction",
        Some("invalid_request" | "parameter_unknown") => "invalid_request",
        Some(_) => "other",
        None => "absent_or_legacy",
    }
}

// Hard restrictions are distinct from generic availability/advisory wording.
// In particular a content-rejection message may mention retry without granting
// permission to retry that prompt or indicating a project-wide failure.
fn google_hard_global_conflict(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    [
        "quota",
        "billing",
        "resource_exhausted",
        "permission_denied",
        "unauthenticated",
        "api_key_invalid",
        "api key",
        "payment",
        "daily limit",
        "rate limit",
        "rate_limit",
        "too_many_requests",
        "permission denied",
        "unauthorized",
        "authentication",
        "failed_precondition",
        "credit balance",
        "insufficient credit",
        "credit exhausted",
        "credits exhausted",
        "out of credits",
        "no credits",
        "forbidden access",
    ]
    .iter()
    .any(|term| lower.contains(term))
}

fn google_content_code(code: &str) -> bool {
    matches!(
        code,
        "safety"
            | "recitation"
            | "language"
            | "prohibited_content"
            | "spii"
            | "blocklist"
            | "content_blocked"
    )
}

// A single disposition contract for the accounted evaluation transport.
// Never infer a successful response or weaken project-wide failure controls.
fn google_error_policy(http: u16, body: &str) -> &'static str {
    let code = google_interactions_error_code(body);
    if matches!(http, 401 | 402 | 403 | 429)
        || matches!(code, "quota_or_rate_limit" | "global_restriction")
        || google_hard_global_conflict(body)
    {
        return "global_stop";
    }
    let parsed = serde_json::from_str::<Value>(body).ok();
    let error = parsed.as_ref().and_then(|v| v.get("error"));
    let status = error.and_then(|v| v.get("status"));
    if status.is_some_and(|v| {
        matches!(
            v.as_str(),
            Some(
                "RESOURCE_EXHAUSTED"
                    | "PERMISSION_DENIED"
                    | "UNAUTHENTICATED"
                    | "FAILED_PRECONDITION"
            )
        )
    }) {
        return "global_stop";
    }
    if http == 400 && google_content_code(code) {
        let valid = error.is_some_and(Value::is_object)
            && error
                .and_then(|v| v.get("message"))
                .and_then(Value::as_str)
                .is_some_and(|v| !v.trim().is_empty())
            && status.is_none_or(|v| v.as_str() == Some("INVALID_ARGUMENT"))
            && error.is_some_and(|v| {
                v.as_object().is_some_and(|m| {
                    m.keys()
                        .all(|k| matches!(k.as_str(), "code" | "message" | "status"))
                })
            })
            && parsed.as_ref().is_some_and(|v| {
                v.as_object()
                    .is_some_and(|m| m.keys().all(|k| k == "error"))
            });
        return if valid {
            "content_rejection"
        } else {
            "ambiguous_stop"
        };
    }
    if http == 503 && google_503_conflict_reason(body).is_none() {
        // A directly observed empty 503 or valid legacy/Interactions JSON may
        // use the existing conservative reservation and bounded retry policy.
        if body.trim().is_empty() || parsed.as_ref().is_some_and(Value::is_object) {
            return "transient_unavailable";
        }
    }
    if http == 400 && code == "absent_or_legacy" {
        return "legacy_content_candidate";
    }
    "ambiguous_stop"
}

fn google_bad_request_diagnostic(body: &str) -> Value {
    let parsed = serde_json::from_str::<Value>(body).ok();
    let error = parsed.as_ref().and_then(|v| v.get("error"));
    let lower = body.to_ascii_lowercase();
    let shape = if body.trim().is_empty() {
        "empty"
    } else if error.is_some_and(Value::is_object) {
        "json_error"
    } else if parsed.is_some() {
        "json_other"
    } else if lower.trim_start().starts_with("<!doctype html")
        || lower.trim_start().starts_with("<html")
    {
        "html"
    } else {
        "non_json"
    };
    let status_field = error.and_then(|e| e.get("status"));
    let rpc_status = match status_field.and_then(Value::as_str) {
        Some("INVALID_ARGUMENT") => "invalid_argument",
        Some("FAILED_PRECONDITION") => "failed_precondition",
        Some("OUT_OF_RANGE") => "out_of_range",
        Some("RESOURCE_EXHAUSTED") => "resource_exhausted",
        Some("PERMISSION_DENIED") => "permission_denied",
        Some("UNAUTHENTICATED") => "unauthenticated",
        Some("UNAVAILABLE") => "unavailable",
        Some(_) => "other",
        None if status_field.is_some() => "other",
        None => "absent",
    };
    let classes = [
        (
            "schema",
            &[
                "response_schema",
                "response schema",
                "response_format",
                "json schema",
            ][..],
        ),
        (
            "context_length",
            &[
                "context length",
                "input token",
                "input length",
                "too many tokens",
            ][..],
        ),
        (
            "output_limit",
            &[
                "max_output_tokens",
                "max output tokens",
                "output token limit",
            ][..],
        ),
        (
            "malformed_request",
            &[
                "invalid json",
                "malformed",
                "invalid argument",
                "unknown field",
                "invalid field",
            ][..],
        ),
        (
            "quota_or_billing",
            &["quota", "billing", "resource_exhausted", "payment"][..],
        ),
        (
            "credentials",
            &["api key", "unauthenticated", "permission denied"][..],
        ),
        (
            "model_or_feature",
            &[
                "unsupported",
                "not supported",
                "model not found",
                "not available",
            ][..],
        ),
        ("safety", &["safety", "blocked", "prohibited content"][..]),
        ("gateway", &["bad request", "proxy", "gateway"][..]),
    ]
    .into_iter()
    .filter_map(|(label, needles)| {
        needles
            .iter()
            .any(|needle| lower.contains(needle))
            .then_some(label)
    })
    .collect::<Vec<_>>();
    let message = error
        .and_then(|e| e.get("message"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    // A keyword alone is not evidence of an explicit refusal. Never retry a
    // rejected prompt, alter safety settings, or infer zero token usage.
    let explicit_safety_rejection = (message.contains("safety")
        && [
            "blocked",
            "rejected",
            "filter",
            "violation",
            "violated",
            "unsafe",
            "prohibited",
            "not allowed",
        ]
        .iter()
        .any(|term| message.contains(term)))
        || message.contains("prohibited content");
    let advisory_global_marker = [
        "quota",
        "billing",
        "credit",
        "resource_exhausted",
        "permission_denied",
        "unauthenticated",
        "api_key_invalid",
        "api key",
        "payment",
        "daily limit",
        "rate limit",
        "forbidden",
        "permission denied",
        "unauthorized",
        "authentication",
        "retry",
        "capacity",
        "unavailable",
    ]
    .iter()
    .any(|term| lower.contains(term));
    let code = error.and_then(|e| e.get("code"));
    let rpc_code = match code {
        None => "absent",
        Some(v) if v.as_u64() == Some(400) => "matches_400",
        Some(_) => "conflicting",
    };
    let usage_present = parsed.as_ref().is_some_and(|v| {
        v.get("usage").is_some()
            || v.get("usageMetadata").is_some()
            || v.get("usage_metadata").is_some()
    }) || error
        .is_some_and(|v| v.get("usage").is_some() || v.get("details").is_some());
    json!({"body_shape":shape,"body_bytes":body.len(),"rpc_status":rpc_status,
        "rpc_code_matches_400":rpc_code=="matches_400","rpc_code":rpc_code,
        "diagnostic_classes":classes,"explicit_safety_rejection":explicit_safety_rejection,
        "interactions_code":google_interactions_error_code(body),
        "error_message_present":!message.trim().is_empty(),
        "failure_policy":google_error_policy(400, body),
        "hard_global_conflict":google_hard_global_conflict(body),
        "global_conflict":advisory_global_marker,"usage_or_details_present":usage_present})
}

fn google_provider_status(body: &str) -> Option<String> {
    serde_json::from_str::<Value>(body)
        .ok()?
        .get("error")?
        .get("status")?
        .as_str()
        .map(|value| truncate_diagnostic(value, 64))
}

fn google_error_detail(body: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return String::new();
    };
    let Some(error) = value.get("error") else {
        return String::new();
    };
    let provider_status = error.get("status").and_then(Value::as_str);
    let message = error.get("message").and_then(Value::as_str);
    let mut detail = match (provider_status, message) {
        (Some(status), Some(message)) => format!(
            "; provider_status={status}; message={}",
            truncate_diagnostic(message, 512)
        ),
        (Some(status), None) => format!("; provider_status={status}"),
        (None, Some(message)) => format!("; message={}", truncate_diagnostic(message, 512)),
        (None, None) => String::new(),
    };

    let mut quota_ids = Vec::new();
    let mut retry_delay = None;
    if let Some(details) = error.get("details").and_then(Value::as_array) {
        for item in details {
            if let Some(violations) = item.get("violations").and_then(Value::as_array) {
                for violation in violations {
                    if let Some(quota_id) = violation
                        .get("quotaId")
                        .or_else(|| violation.get("quota_id"))
                        .and_then(Value::as_str)
                    {
                        let quota_id = truncate_diagnostic(quota_id, 128);
                        if !quota_ids.contains(&quota_id) && quota_ids.len() < 4 {
                            quota_ids.push(quota_id);
                        }
                    }
                }
            }
            let item_type = item
                .get("@type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if item_type.ends_with("google.rpc.RetryInfo") {
                retry_delay = item
                    .get("retryDelay")
                    .or_else(|| item.get("retry_delay"))
                    .and_then(Value::as_str)
                    .map(|value| truncate_diagnostic(value, 32));
            }
        }
    }
    if !quota_ids.is_empty() {
        detail.push_str("; quota_ids=");
        detail.push_str(&quota_ids.join(","));
    }
    if let Some(retry_delay) = retry_delay {
        detail.push_str("; retry_delay=");
        detail.push_str(&retry_delay);
    }
    detail
}

fn truncate_diagnostic(value: &str, max_chars: usize) -> String {
    let normalized = value.replace(['\n', '\r'], " ");
    let mut chars = normalized.chars();
    let prefix = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

fn rate_limit_delay(headers: &reqwest::header::HeaderMap, retry_index: usize) -> Duration {
    if let Some(seconds) = headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
    {
        return Duration::from_secs(seconds.max(1));
    }

    let multiplier = 1u32.checked_shl(retry_index as u32).unwrap_or(u32::MAX);
    let base = INITIAL_RATE_LIMIT_BACKOFF
        .checked_mul(multiplier)
        .unwrap_or(Duration::MAX);
    retry_delay_with_equal_jitter(base)
}

fn response_format(format: ModelOutputFormat) -> ResponseFormat {
    match format {
        ModelOutputFormat::Text => ResponseFormat {
            kind: "text",
            mime_type: "text/plain",
            schema: None,
        },
        ModelOutputFormat::JsonObject => ResponseFormat {
            kind: "text",
            mime_type: "application/json",
            schema: Some(json!({"type": "object"})),
        },
        ModelOutputFormat::JsonSchema { schema, .. } => ResponseFormat {
            kind: "text",
            mime_type: "application/json",
            schema: Some(schema),
        },
    }
}

#[derive(Debug, Deserialize)]
struct InteractionResponse {
    model: Option<String>,
    status: Option<String>,
    #[serde(default)]
    steps: Vec<InteractionStep>,
    usage: Option<Usage>,
}

impl InteractionResponse {
    fn text(&self) -> Result<String, ModelError> {
        let text = self
            .steps
            .iter()
            .filter(|step| step.kind.as_deref() == Some("model_output"))
            .flat_map(|step| step.content.iter())
            .filter(|content| content.kind.as_deref() == Some("text"))
            .filter_map(|content| content.text.as_deref())
            .collect::<String>();
        if text.is_empty() {
            Err(ModelError::new(
                ModelErrorKind::Protocol,
                "Gemini Interactions response contained no model text output",
            ))
        } else {
            Ok(text)
        }
    }
}

#[derive(Debug, Deserialize)]
struct InteractionStep {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    content: Vec<InteractionContent>,
}

#[derive(Debug, Deserialize)]
struct InteractionContent {
    #[serde(rename = "type")]
    kind: Option<String>,
    text: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Usage {
    total_input_tokens: Option<u64>,
    total_output_tokens: Option<u64>,
    total_tokens: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_interactions_json_schema_without_authority_fields() {
        let value = serde_json::to_value(response_format(ModelOutputFormat::JsonSchema {
            name: "candidate".into(),
            schema: json!({"type": "object", "properties": {"claims": {"type": "array"}}}),
        }))
        .unwrap();

        assert_eq!(value["type"], "text");
        assert_eq!(value["mime_type"], "application/json");
        assert_eq!(value["schema"]["type"], "object");
        assert!(value.get("verdict").is_none());
    }

    #[test]
    fn parses_model_output_text_and_usage() {
        let response: InteractionResponse = serde_json::from_value(json!({
            "model": "gemma-4-26b-a4b-it",
            "status": "completed",
            "steps": [{
                "type": "model_output",
                "content": [{"type": "text", "text": "{\"claims\":[]}"}]
            }],
            "usage": {
                "total_input_tokens": 10,
                "total_output_tokens": 4,
                "total_tokens": 14
            }
        }))
        .unwrap();
        assert_eq!(response.text().unwrap(), "{\"claims\":[]}");
        assert_eq!(response.usage.unwrap().total_tokens, Some(14));
    }

    #[test]
    fn normalizes_random_seed_to_google_supported_signed_32_bit_domain() {
        assert_eq!(normalize_google_seed(0), 0);
        assert_eq!(normalize_google_seed(i32::MAX as u64), i32::MAX as u32);
        assert_eq!(normalize_google_seed(i32::MAX as u64 + 1), 0);
        assert!(normalize_google_seed(0xa93c_2b41) <= i32::MAX as u32);
        assert!(normalize_google_seed(u64::MAX) <= i32::MAX as u32);
    }

    #[test]
    fn uses_google_recommended_sampling_temperature() {
        let value = serde_json::to_value(GenerationConfig {
            max_output_tokens: Some(4096),
            seed: Some(7),
            temperature: GOOGLE_RECOMMENDED_TEMPERATURE,
        })
        .unwrap();
        assert_eq!(value["temperature"], 1.0);
    }

    #[test]
    fn parses_opt_in_google_request_pacing_without_changing_default() {
        assert_eq!(parse_request_interval_ms("0").unwrap(), None);
        assert_eq!(
            parse_request_interval_ms("4500").unwrap(),
            Some(Duration::from_millis(4500))
        );
        assert!(parse_request_interval_ms("not-a-number").is_err());
        assert!(parse_request_interval_ms("60001").is_err());
    }

    #[test]
    fn shared_google_pacer_path_requires_absolute_path() {
        let key = GOOGLE_SHARED_PACER_PATH_ENV;
        unsafe { std::env::set_var(key, "relative/pacer") };
        let error = configured_shared_pacer_path_from_env().unwrap_err();
        assert_eq!(error.kind, ModelErrorKind::Protocol);
        unsafe { std::env::remove_var(key) };
    }

    #[tokio::test]
    async fn shared_google_pacer_serializes_request_slots_across_instances() {
        let dir = std::env::temp_dir().join(format!(
            "reason-google-pacer-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shared.state");
        let interval = Duration::from_millis(80);
        let a = RequestPacer::new(interval, Some(path.clone()));
        let b = RequestPacer::new(interval, Some(path.clone()));
        let start = tokio::time::Instant::now();
        let (ra, rb) = tokio::join!(a.wait(None, Duration::ZERO), b.wait(None, Duration::ZERO));
        ra.unwrap();
        rb.unwrap();
        assert!(start.elapsed() >= Duration::from_millis(70));
        let _ = fs::remove_file(path);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn retryable_google_transients_use_full_provider_attempt_budget() {
        let max_retries = MAX_PROVIDER_ATTEMPTS as usize - 1;
        assert_eq!(MAX_TRANSIENT_RETRIES, max_retries);
        assert_eq!(MAX_EMPTY_TEXT_RETRIES, max_retries);
    }

    #[test]
    fn google_request_timeout_allows_slow_provider_responses() {
        assert_eq!(DEFAULT_TIMEOUT, Duration::from_secs(300));
    }

    #[test]
    fn transient_5xx_backoff_keeps_bounded_base_schedule() {
        assert_eq!(transient_retry_base_delay(0), Duration::from_secs(2));
        assert_eq!(transient_retry_base_delay(1), Duration::from_secs(5));
        assert_eq!(transient_retry_base_delay(2), Duration::from_secs(10));
        assert_eq!(transient_retry_base_delay(3), Duration::from_secs(10));
    }

    #[test]
    fn retry_delay_uses_bounded_equal_jitter() {
        let base = Duration::from_secs(10);
        assert_eq!(
            retry_delay_with_equal_jitter_entropy(base, 0),
            Duration::from_secs(5)
        );
        assert_eq!(
            retry_delay_with_equal_jitter_entropy(base, 5_000),
            Duration::from_secs(10)
        );
        let sampled = retry_delay_with_equal_jitter(base);
        assert!(sampled >= Duration::from_secs(5));
        assert!(sampled <= Duration::from_secs(10));
    }

    #[test]
    fn rate_limit_delay_prefers_retry_after_header() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(RETRY_AFTER, reqwest::header::HeaderValue::from_static("7"));
        assert_eq!(rate_limit_delay(&headers, 2), Duration::from_secs(7));
    }

    #[test]
    fn rate_limit_delay_uses_bounded_jittered_exponential_fallback() {
        let headers = reqwest::header::HeaderMap::new();
        for (retry_index, base_secs) in [(0, 10), (1, 20), (2, 40)] {
            let delay = rate_limit_delay(&headers, retry_index);
            assert!(delay >= Duration::from_secs(base_secs / 2));
            assert!(delay <= Duration::from_secs(base_secs));
        }
    }

    #[test]
    fn extracts_bounded_google_provider_error_detail() {
        let detail = google_error_detail(
            r#"{"error":{"code":400,"status":"INVALID_ARGUMENT","message":"bad request\nwithout secrets"}}"#,
        );
        assert!(detail.contains("provider_status=INVALID_ARGUMENT"));
        assert!(detail.contains("message=bad request without secrets"));
        assert!(!detail.contains('\n'));

        let quota_detail = google_error_detail(
            r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"10s"}]}}"#,
        );
        assert!(
            quota_detail.contains("quota_ids=GenerateRequestsPerMinutePerProjectPerModel-FreeTier")
        );
        assert!(quota_detail.contains("retry_delay=10s"));
    }

    #[test]
    fn structured_google_quota_window_distinguishes_short_daily_and_ambiguous() {
        let per_minute = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier","quotaMetric":"generativelanguage.googleapis.com/generate_content_free_tier_requests"}]}]}}"#;
        let per_day = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;
        let mixed = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier"},{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;
        let ambiguous = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaMetric":"generativelanguage.googleapis.com/generate_content_free_tier_requests"}]}]}}"#;

        assert_eq!(
            structured_google_quota_window(per_minute),
            Some(GoogleQuotaWindow::ShortWindow)
        );
        assert_eq!(
            structured_google_quota_window(per_day),
            Some(GoogleQuotaWindow::Daily)
        );
        assert_eq!(
            structured_google_quota_window(mixed),
            Some(GoogleQuotaWindow::Daily)
        );
        assert_eq!(
            structured_google_quota_window(ambiguous),
            Some(GoogleQuotaWindow::Ambiguous)
        );
    }

    #[test]
    fn structured_retry_info_without_quota_id_is_short_window_only_when_bounded_and_conflict_free()
    {
        let retry_only = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"51.410081504s"}]}}"#;
        let ambiguous_with_retry = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaMetric":"generativelanguage.googleapis.com/generate_content_free_tier_requests"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"39.4s"}]}}"#;
        let daily_with_retry = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"51s"}]}}"#;
        let long_retry = r#"{"error":{"details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"3600s"}]}}"#;

        assert_eq!(
            structured_google_quota_window(retry_only),
            Some(GoogleQuotaWindow::ShortWindow)
        );
        assert_eq!(
            structured_google_quota_window(ambiguous_with_retry),
            Some(GoogleQuotaWindow::ShortWindow)
        );
        assert_eq!(
            structured_google_quota_window(daily_with_retry),
            Some(GoogleQuotaWindow::Daily)
        );
        assert_eq!(structured_google_quota_window(long_retry), None);
    }

    #[test]
    fn classifies_quota_id_absent_structured_retry_info_as_rate_limit() {
        let body = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"You exceeded your current quota","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaMetric":"generativelanguage.googleapis.com/generate_content_free_tier_requests"}]},{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"49.751743601s"}]}}"#;
        assert_eq!(
            classify_http_error(StatusCode::TOO_MANY_REQUESTS, body),
            ModelErrorKind::RateLimit
        );
    }

    #[test]
    fn classifies_structured_short_window_google_quota_as_rate_limit_only() {
        let per_minute = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier","quotaMetric":"generativelanguage.googleapis.com/generate_content_free_tier_requests"}]}]}}"#;
        let per_day = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;

        assert_eq!(
            classify_http_error(StatusCode::TOO_MANY_REQUESTS, per_minute),
            ModelErrorKind::RateLimit
        );
        assert_eq!(
            classify_http_error(StatusCode::TOO_MANY_REQUESTS, per_day),
            ModelErrorKind::Quota
        );
    }

    #[test]
    fn classifies_google_quota_rate_limit_and_availability_errors() {
        assert_eq!(
            classify_http_error(
                StatusCode::TOO_MANY_REQUESTS,
                r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"Quota exceeded for free_tier_requests"}}"#,
            ),
            ModelErrorKind::Quota
        );
        assert_eq!(
            classify_http_error(StatusCode::TOO_MANY_REQUESTS, "slow down"),
            ModelErrorKind::RateLimit
        );
        assert_eq!(
            classify_http_error(StatusCode::SERVICE_UNAVAILABLE, "temporary"),
            ModelErrorKind::ProviderUnavailable
        );
        assert_eq!(
            classify_http_error(StatusCode::GATEWAY_TIMEOUT, "timeout"),
            ModelErrorKind::Timeout
        );
        assert_eq!(
            classify_http_error(StatusCode::UNAUTHORIZED, "bad key"),
            ModelErrorKind::Credentials
        );
    }

    #[test]
    fn rejects_empty_credentials_without_echoing_them() {
        let error = GoogleAdapter::new("", "gemma-4-26b-a4b-it").err().unwrap();
        assert_eq!(error.kind, ModelErrorKind::Credentials);
        assert!(!error.to_string().contains("x-goog-api-key"));
    }

    fn test_request() -> ModelRequest {
        ModelRequest {
            task: "test".into(),
            system: None,
            output_format: ModelOutputFormat::Text,
            max_tokens: Some(8),
            random_seed: None,
            reasoning_preference: None,
        }
    }

    fn success_body(text: &str) -> String {
        serde_json::json!({
            "model": "test-model",
            "status": "completed",
            "steps": [{
                "type": "model_output",
                "content": [{"type": "text", "text": text}]
            }],
            "usage": {
                "total_input_tokens": 2,
                "total_output_tokens": 1,
                "total_tokens": 3
            }
        })
        .to_string()
    }

    fn empty_text_body() -> String {
        serde_json::json!({
            "model": "test-model",
            "status": "completed",
            "steps": [],
            "usage": {
                "total_input_tokens": 2,
                "total_output_tokens": 0,
                "total_tokens": 2
            }
        })
        .to_string()
    }

    fn spawn_sequence_server(
        responses: Vec<(&'static str, String, &'static str)>,
    ) -> (String, std::thread::JoinHandle<()>) {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
        };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for (status, body, extra_headers) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 8192];
                let _ = stream.read(&mut buffer);
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{extra_headers}\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        (format!("http://{address}/v1beta/"), server)
    }

    fn accounted_adapter(base: &str, path: PathBuf) -> GoogleAdapter {
        let mut adapter =
            GoogleAdapter::with_base_url("test-key", "gemini-3.5-flash-lite", base).unwrap();
        adapter.set_single_attempt(true);
        adapter.set_accounted_retry(true);
        adapter.attempt_telemetry_path = Some(path);
        adapter
    }

    fn accounted_test_path() -> PathBuf {
        env::temp_dir().join(format!(
            "rh-google-accounted-{}-{}.jsonl",
            std::process::id(),
            GOOGLE_ATTEMPT_TELEMETRY_CALL_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn unified_interactions_policy_distinguishes_advisory_content_and_global_restrictions() {
        // Synthetic wording matches the observed recitation + advisory-marker
        // diagnostic shape; the original provider message was not retained.
        let recitation = r#"{"error":{"code":"recitation","message":"Output blocked by safety filters. Please retry with a different request."}}"#;
        let d = google_bad_request_diagnostic(recitation);
        assert_eq!(d["interactions_code"], "recitation");
        assert_eq!(d["global_conflict"], true);
        assert_eq!(d["hard_global_conflict"], false);
        assert_eq!(d["failure_policy"], "content_rejection");
        assert_eq!(google_error_policy(503, recitation), "ambiguous_stop");
        for body in [
            r#"{"error":{"code":"recitation","message":"Quota exceeded"}}"#,
            r#"{"error":{"code":"safety","status":"PERMISSION_DENIED","message":"Blocked"}}"#,
            r#"{"error":{"code":"recitation","message":"Billing required"}}"#,
            r#"{"error":{"code":"safety","message":"API key invalid"}}"#,
        ] {
            assert_eq!(google_error_policy(400, body), "global_stop");
        }
        for body in [
            r#"{"error":{"code":"recitation","message":"Blocked","details":[]}}"#,
            r#"{"error":{"code":"recitation","status":null,"message":"Blocked"}}"#,
            r#"{"error":{"code":"safety","message":""}}"#,
            r#"{"error":{"code":"unknown","message":"Blocked"}}"#,
            r#"{"error":{"code":"safety","message":"Blocked"},"usage":{}}"#,
        ] {
            assert_eq!(google_error_policy(400, body), "ambiguous_stop");
        }
        for status in [401, 402, 403, 429] {
            assert_eq!(google_error_policy(status, recitation), "global_stop");
        }
        assert_eq!(
            google_error_policy(
                503,
                r#"{"error":{"code":"service_unavailable","message":"High demand"}}"#
            ),
            "transient_unavailable"
        );
        assert_eq!(
            google_error_policy(503, "unknown gateway payload"),
            "ambiguous_stop"
        );
    }

    #[test]
    fn interactions_string_error_contract_and_conflicts() {
        let mut h = reqwest::header::HeaderMap::new();
        let body = r#"{"error":{"code":"service_unavailable","message":"High demand"}}"#;
        assert_eq!(
            accounted_503_delay(&h, body, 1, Duration::ZERO),
            Ok(Duration::from_secs(30))
        );
        assert_eq!(google_503_conflict_reason(body), None);
        assert_eq!(
            accounted_503_delay(&h, body, 4, Duration::from_secs(210)),
            Err("attempt_limit")
        );
        h.insert(RETRY_AFTER, "121".parse().unwrap());
        assert_eq!(
            accounted_503_delay(&h, body, 4, Duration::from_secs(210)),
            Err("retry_wait_limit")
        );
        h.clear();
        for body in [
            r#"{"error":{"code":"quota_exceeded","message":"Limit reached"}}"#,
            r#"{"error":{"code":"authentication","message":"Denied"}}"#,
            r#"{"error":{"code":"service_unavailable","message":"Billing required"}}"#,
            r#"{"error":{"code":"service_unavailable","status":"PERMISSION_DENIED","message":"High demand"}}"#,
            r#"{"error":{"code":"service_unavailable"}}"#,
            r#"{"error":{"code":"unknown","message":"High demand"}}"#,
        ] {
            assert_eq!(
                accounted_503_delay(&h, body, 1, Duration::ZERO),
                Err("conflicting_error")
            );
            assert!(google_503_conflict_reason(body).is_some());
        }
        let d = google_bad_request_diagnostic(
            r#"{"error":{"code":"safety","message":"Generation was blocked"}}"#,
        );
        assert_eq!(d["interactions_code"], "safety");
        assert_eq!(d["error_message_present"], true);
        assert_eq!(d["rpc_code"], "conflicting");
        assert_eq!(d["global_conflict"], false);
        assert_eq!(
            google_interactions_error_code(r#"{"error":{"code":"private-canary"}}"#),
            "other"
        );
    }

    #[test]
    fn accounted_503_delay_and_usage_controls() {
        let mut h = reqwest::header::HeaderMap::new();
        for (attempt, sec) in [(1, 30), (2, 60), (3, 120)] {
            assert_eq!(
                accounted_503_delay(&h, "", attempt, Duration::ZERO),
                Ok(Duration::from_secs(sec))
            );
        }
        assert_eq!(
            accounted_503_delay(&h, "", 4, Duration::ZERO),
            Err("attempt_limit")
        );
        assert_eq!(
            accounted_503_delay(&h, "", 3, Duration::from_secs(91)),
            Err("retry_wait_limit")
        );
        h.insert(RETRY_AFTER, "45".parse().unwrap());
        assert_eq!(
            accounted_503_delay(&h, "", 1, Duration::ZERO),
            Ok(Duration::from_secs(45))
        );
        h.append(RETRY_AFTER, "121".parse().unwrap());
        assert_eq!(
            accounted_503_delay(&h, "", 1, Duration::ZERO),
            Err("retry_wait_limit")
        );
        h.clear();
        h.insert(RETRY_AFTER, "invalid".parse().unwrap());
        assert_eq!(
            accounted_503_delay(&h, "", 1, Duration::ZERO),
            Err("retry_hint_invalid")
        );
        h.clear();
        for body in [
            "billing disabled",
            "quota exceeded",
            r#"{"error":{"code":429}}"#,
            r#"{"error":{"status":"PERMISSION_DENIED"}}"#,
        ] {
            assert_eq!(
                accounted_503_delay(&h, body, 1, Duration::ZERO),
                Err("conflicting_error")
            );
        }
        let body = r#"{"error":{"status":"UNAVAILABLE","details":[{"@type":"type.googleapis.com/google.rpc.RetryInfo","retryDelay":"55s"}]}}"#;
        assert_eq!(
            accounted_503_delay(&h, body, 1, Duration::ZERO),
            Ok(Duration::from_secs(55))
        );
        for invalid in ["1e300s", "NaNs", "-1s", "not-a-duration"] {
            assert!(parse_google_duration(invalid).is_none());
        }
        let reserve = Tokens {
            input: 1000,
            output: 8,
        };
        assert_eq!(
            google_error_debit("", reserve).unwrap(),
            (reserve, "reserved")
        );
        assert_eq!(
            google_error_debit(
                r#"{"usage":{"total_input_tokens":2,"total_output_tokens":1,"total_tokens":3}}"#,
                reserve
            )
            .unwrap(),
            (
                Tokens {
                    input: 2,
                    output: 1
                },
                "reported"
            )
        );
        for bad in [
            r#"{"usage":null}"#,
            r#"{"usage":{"total_tokens":4}}"#,
            r#"{"usage":{"total_input_tokens":2,"total_output_tokens":1,"total_tokens":9}}"#,
            r#"{"usage":"#,
        ] {
            assert!(google_error_debit(bad, reserve).is_err());
        }
    }

    #[tokio::test]
    async fn accounted_503_recovers_and_debits_reservation() {
        let (base, server) = spawn_sequence_server(vec![
            (
                "503 Service Unavailable",
                r#"{"error":{"code":"service_unavailable","message":"High demand"}}"#.into(),
                "",
            ),
            (
                "200 OK",
                success_body("ok").replace("test-model", "gemini-3.5-flash-lite"),
                "",
            ),
        ]);
        let path = accounted_test_path();
        let adapter = accounted_adapter(&base, path.clone());
        let (result, account, refusal) =
            retry_budget::with_limits(Some(32), Some(8192), adapter.generate(test_request())).await;
        let response = result.unwrap();
        assert_eq!(response.provider_attempts, 2);
        assert_eq!(response.usage.total_tokens, None);
        let debit = account.unwrap();
        assert_eq!(debit.output_tokens, Some(9));
        assert!(debit.input_tokens.unwrap() > 512);
        assert_eq!(refusal, None);
        let rows = fs::read_to_string(&path).unwrap();
        assert!(
            rows.contains("accounted_attempt")
                && rows.contains("retry_wait")
                && rows.contains("reserved")
        );
        fs::remove_file(path).unwrap();
        server.join().unwrap();
    }

    #[tokio::test]
    async fn accounted_503_stops_at_reservation_or_invalid_hint() {
        for (output, header, reason) in [
            (8, "", "token_reservation_limit"),
            (32, "Retry-After: 121\r\n", "retry_wait_limit"),
        ] {
            let (base, server) =
                spawn_sequence_server(vec![("503 Service Unavailable", String::new(), header)]);
            let path = accounted_test_path();
            let adapter = accounted_adapter(&base, path.clone());
            let (result, account, _) = retry_budget::with_limits(
                Some(output),
                Some(8192),
                adapter.generate(test_request()),
            )
            .await;
            let e = result.unwrap_err();
            assert_eq!(e.provider_attempts, 1);
            assert!(e.message.contains(reason));
            assert_eq!(account.unwrap().output_tokens, Some(8));
            fs::remove_file(path).unwrap();
            server.join().unwrap();
        }
    }

    #[test]
    fn bad_request_diagnostic_uses_fixed_labels_without_echoing_text() {
        let v = google_bad_request_diagnostic(
            r#"{"error":{"code":400,"status":"INVALID_ARGUMENT","message":"Invalid response schema secret-canary"}}"#,
        );
        assert_eq!(v["body_shape"], "json_error");
        assert_eq!(v["rpc_status"], "invalid_argument");
        assert_eq!(v["rpc_code_matches_400"], true);
        assert_eq!(v["diagnostic_classes"], json!(["schema"]));
        assert!(!v.to_string().contains("secret-canary"));
        assert_eq!(v["explicit_safety_rejection"], false);
        let safety = google_bad_request_diagnostic(
            r#"{"error":{"message":"Response was blocked due to safety reasons; secret-canary"}}"#,
        );
        assert_eq!(safety["explicit_safety_rejection"], true);
        assert_eq!(safety["global_conflict"], false);
        assert_eq!(safety["rpc_code"], "absent");
        assert_eq!(safety["usage_or_details_present"], false);
        assert!(!safety.to_string().contains("secret-canary"));
        let conflict = google_bad_request_diagnostic(
            r#"{"error":{"message":"Safety blocked; daily limit exceeded","code":429}}"#,
        );
        assert_eq!(conflict["global_conflict"], true);
        assert_eq!(conflict["rpc_code"], "conflicting");

        assert_eq!(
            google_bad_request_diagnostic("<html>Bad Request</html>")["body_shape"],
            "html"
        );
        assert_eq!(google_bad_request_diagnostic("")["body_shape"], "empty");
        assert_eq!(
            google_bad_request_diagnostic("unstructured secret-canary")["body_shape"],
            "non_json"
        );
    }

    #[tokio::test]
    async fn accounted_google_nonretryable_and_unmeasurable_fail_closed() {
        for (status, body) in [
            ("429 Too Many Requests", "quota".into()),
            ("400 Bad Request", r#"{"error":{"code":400,"status":"INVALID_ARGUMENT","message":"Invalid response schema secret-canary"}}"#.into()),
            ("401 Unauthorized", String::new()),
            ("402 Payment Required", String::new()),
            ("500 Internal Server Error", String::new()),
            ("503 Service Unavailable", "billing disabled".into()),
            (
                "503 Service Unavailable",
                r#"{"usage":{"total_tokens":1}}"#.into(),
            ),
            ("200 OK", success_body("ok")),
            (
                "200 OK",
                r#"{"model":"gemini-3.5-flash-lite","steps":[]}"#.into(),
            ),
        ] {
            let (base, server) = spawn_sequence_server(vec![(status, body, "")]);
            let path = accounted_test_path();
            let adapter = accounted_adapter(&base, path.clone());
            let (result, account, _) =
                retry_budget::with_limits(Some(32), Some(8192), adapter.generate(test_request()))
                    .await;
            assert_eq!(result.unwrap_err().provider_attempts, 1);
            assert!(account.is_none());
            let rows = fs::read_to_string(&path).unwrap();
            if status == "400 Bad Request" {
                assert!(rows.contains("http_400_diagnostic"));
                assert!(rows.contains("schema"));
                assert!(!rows.contains("secret-canary"));
                assert!(!rows.contains("retry_decision"));
                assert!(!rows.contains("accounted_attempt"));
            }
            if status == "503 Service Unavailable" {
                assert!(rows.contains("retry_decision"));
                assert!(rows.contains("conflicting_error") || rows.contains("invalid_error_usage"));
            }
            fs::remove_file(path).unwrap();
            server.join().unwrap();
        }
    }

    #[tokio::test]
    async fn accounted_content_rejection_never_retries_and_records_reservation() {
        let body = r#"{"error":{"code":"recitation","message":"Output blocked by safety filters. Please retry. secret-canary"}}"#;
        let (base, server) = spawn_sequence_server(vec![("400 Bad Request", body.into(), "")]);
        let path = accounted_test_path();
        let adapter = accounted_adapter(&base, path.clone());
        let (result, account, _) =
            retry_budget::with_limits(Some(32), Some(8192), adapter.generate(test_request())).await;
        assert_eq!(result.unwrap_err().provider_attempts, 1);
        assert!(account.is_none());
        let rows = fs::read_to_string(&path).unwrap();
        let events: Vec<Value> = rows
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let last = events.last().unwrap();
        assert_eq!(last["event"], "http_400_diagnostic");
        assert_eq!(last["failure_policy"], "content_rejection");
        assert_eq!(last["global_conflict"], true);
        assert_eq!(last["hard_global_conflict"], false);
        assert_eq!(last["reserved_output"], 8);
        assert!(last["reserved_input"].as_u64().unwrap() > 512);
        assert!(!rows.contains("retry_decision"));
        assert!(!rows.contains("accounted_attempt"));
        assert!(!rows.contains("secret-canary"));
        fs::remove_file(path).unwrap();
        server.join().unwrap();
    }

    #[tokio::test]
    async fn accounted_google_initial_reservation_refusal_sends_nothing() {
        let path = accounted_test_path();
        let adapter = accounted_adapter("http://127.0.0.1:1/v1beta/", path.clone());
        let (result, account, refusal) =
            retry_budget::with_limits(Some(32), Some(1), adapter.generate(test_request())).await;
        assert_eq!(result.unwrap_err().provider_attempts, 0);
        assert_eq!(account.unwrap().total_tokens, Some(0));
        assert_eq!(refusal, Some("google_attempt_reservation_exhausted"));
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn retries_http_500_then_returns_success_with_attempt_count() {
        let (base_url, server) = spawn_sequence_server(vec![
            (
                "500 Internal Server Error",
                r#"{"error":{"message":"high demand"}}"#.into(),
                "",
            ),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.text, "ok");
        assert_eq!(response.provider_attempts, 2);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn transient_5xx_can_recover_on_final_allowed_attempt() {
        let busy = r#"{\"error\":{\"message\":\"high demand\"}}"#.to_string();
        let (base_url, server) = spawn_sequence_server(vec![
            ("503 Service Unavailable", busy.clone(), ""),
            ("503 Service Unavailable", busy.clone(), ""),
            ("503 Service Unavailable", busy, ""),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.text, "ok");
        assert_eq!(response.provider_attempts, 4);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn repeated_transient_5xx_fails_after_bounded_retries() {
        let busy = r#"{"error":{"message":"high demand"}}"#.to_string();
        let (base_url, server) = spawn_sequence_server(vec![
            ("503 Service Unavailable", busy.clone(), ""),
            ("503 Service Unavailable", busy.clone(), ""),
            ("503 Service Unavailable", busy.clone(), ""),
            ("503 Service Unavailable", busy, ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let error = adapter.generate(test_request()).await.unwrap_err();
        assert_eq!(error.kind, ModelErrorKind::ProviderUnavailable);
        assert_eq!(error.provider_attempts, 4);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn retries_one_empty_model_text_then_returns_success() {
        let (base_url, server) = spawn_sequence_server(vec![
            ("200 OK", empty_text_body(), ""),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.text, "ok");
        assert_eq!(response.provider_attempts, 2);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn empty_response_retry_preserves_all_reported_usage() {
        let (base_url, server) = spawn_sequence_server(vec![
            ("200 OK", empty_text_body(), ""),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.provider_attempts, 2);
        assert_eq!(response.usage.input_tokens, Some(4));
        assert_eq!(response.usage.output_tokens, Some(1));
        assert_eq!(response.usage.total_tokens, Some(5));
        server.join().unwrap();
    }

    #[tokio::test]
    async fn empty_response_retry_retains_missing_and_overflow_as_unknown() {
        for first_usage in [
            serde_json::json!({"total_output_tokens": 0, "total_tokens": 2}),
            serde_json::json!({"total_input_tokens": u64::MAX, "total_output_tokens": 0, "total_tokens": 2}),
        ] {
            let mut empty: serde_json::Value = serde_json::from_str(&empty_text_body()).unwrap();
            empty["usage"] = first_usage;
            let (base_url, server) = spawn_sequence_server(vec![
                ("200 OK", empty.to_string(), ""),
                ("200 OK", success_body("ok"), ""),
            ]);
            let adapter =
                GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
            let response = adapter.generate(test_request()).await.unwrap();
            assert_eq!(response.provider_attempts, 2);
            assert_eq!(response.usage.input_tokens, None);
            assert_eq!(response.usage.output_tokens, Some(1));
            assert_eq!(response.usage.total_tokens, Some(5));
            server.join().unwrap();
        }
    }

    #[tokio::test]
    async fn unreported_failed_http_retry_makes_later_usage_unknown() {
        let (base_url, server) = spawn_sequence_server(vec![
            (
                "503 Service Unavailable",
                r#"{"error":{"message":"busy"}}"#.into(),
                "",
            ),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.provider_attempts, 2);
        assert_eq!(response.usage, ModelUsage::default());
        server.join().unwrap();
    }

    #[tokio::test]
    async fn empty_model_text_can_recover_on_final_allowed_attempt() {
        let (base_url, server) = spawn_sequence_server(vec![
            ("200 OK", empty_text_body(), ""),
            ("200 OK", empty_text_body(), ""),
            ("200 OK", empty_text_body(), ""),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.text, "ok");
        assert_eq!(response.provider_attempts, 4);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn repeated_empty_model_text_remains_protocol_failure() {
        let (base_url, server) = spawn_sequence_server(vec![
            ("200 OK", empty_text_body(), ""),
            ("200 OK", empty_text_body(), ""),
            ("200 OK", empty_text_body(), ""),
            ("200 OK", empty_text_body(), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let error = adapter.generate(test_request()).await.unwrap_err();
        assert_eq!(error.kind, ModelErrorKind::Protocol);
        assert_eq!(error.provider_attempts, 4);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn deterministic_http_failures_and_quota_do_not_retry() {
        for (status, body, expected) in [
            (
                "400 Bad Request",
                r#"{"error":{"status":"INVALID_ARGUMENT","message":"bad request"}}"#,
                ModelErrorKind::Provider,
            ),
            (
                "401 Unauthorized",
                r#"{"error":{"status":"UNAUTHENTICATED","message":"bad key"}}"#,
                ModelErrorKind::Credentials,
            ),
            (
                "429 Too Many Requests",
                r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"Quota exceeded for free_tier_requests"}}"#,
                ModelErrorKind::Quota,
            ),
        ] {
            let (base_url, server) = spawn_sequence_server(vec![(status, body.to_string(), "")]);
            let adapter =
                GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
            let error = adapter.generate(test_request()).await.unwrap_err();
            assert_eq!(error.kind, expected);
            assert_eq!(error.provider_attempts, 1);
            server.join().unwrap();
        }
    }

    #[tokio::test]
    async fn structured_per_minute_quota_uses_existing_bounded_rate_limit_retry() {
        let short_window = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier"}]}]}}"#;
        let (base_url, server) = spawn_sequence_server(vec![
            (
                "429 Too Many Requests",
                short_window.into(),
                "Retry-After: 1\r\n",
            ),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.text, "ok");
        assert_eq!(response.provider_attempts, 2);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn execution_budget_rejects_long_short_window_retry_without_sleep() {
        let short_window = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerMinutePerProjectPerModel-FreeTier"}]}]}}"#;
        let (base_url, server) = spawn_sequence_server(vec![(
            "429 Too Many Requests",
            short_window.into(),
            "Retry-After: 31\r\n",
        )]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        adapter.configure_execution_budget(Some(ModelExecutionBudget {
            max_active_ms: 60_000,
            max_wait_ms: 45_000,
            max_single_wait_ms: 30_000,
        }));

        let started = Instant::now();
        let error = adapter.generate(test_request()).await.unwrap_err();
        assert_eq!(error.kind, ModelErrorKind::RateLimit);
        assert!(started.elapsed() < Duration::from_secs(1));
        let telemetry = adapter.execution_telemetry_snapshot().unwrap();
        assert_eq!(telemetry.provider_attempts_started, 1);
        assert_eq!(telemetry.provider_attempts_completed, 1);
        assert_eq!(telemetry.retry_wait_ms, 0);
        server.join().unwrap();
    }

    #[tokio::test]
    async fn structured_per_day_quota_remains_non_retryable() {
        let daily = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;
        let (base_url, server) =
            spawn_sequence_server(vec![("429 Too Many Requests", daily.into(), "")]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let error = adapter.generate(test_request()).await.unwrap_err();
        assert_eq!(error.kind, ModelErrorKind::Quota);
        assert_eq!(error.provider_attempts, 1);
        server.join().unwrap();
    }

    fn temp_telemetry_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "reason-google-telemetry-{label}-{}-{}.jsonl",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn read_telemetry(path: &Path) -> Vec<Value> {
        fs::read_to_string(path)
            .expect("read telemetry")
            .lines()
            .map(|line| serde_json::from_str(line).expect("parse telemetry line"))
            .collect()
    }

    #[tokio::test]
    async fn attempt_telemetry_records_structured_quota_without_request_content() {
        let daily = r#"{"error":{"status":"RESOURCE_EXHAUSTED","message":"quota exceeded","details":[{"@type":"type.googleapis.com/google.rpc.QuotaFailure","violations":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}]}}"#;
        let (base_url, server) =
            spawn_sequence_server(vec![("429 Too Many Requests", daily.into(), "")]);
        let path = temp_telemetry_path("quota");
        let mut adapter =
            GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        adapter.attempt_telemetry_path = Some(path.clone());
        let error = adapter.generate(test_request()).await.unwrap_err();
        assert_eq!(error.kind, ModelErrorKind::Quota);
        server.join().unwrap();

        let events = read_telemetry(&path);
        assert_eq!(events[0]["event"], "attempt_start");
        let response = events
            .iter()
            .find(|event| event["event"] == "http_response")
            .expect("http response event");
        assert_eq!(response["status_code"], 429);
        assert_eq!(response["error_class"], "quota");
        assert_eq!(response["quota_window"], "daily");
        assert_eq!(response["provider_status"], "RESOURCE_EXHAUSTED");
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("test-key"));
        assert!(!raw.contains("Return exactly one"));
        assert!(!raw.contains("quota exceeded"));
        let _ = fs::remove_file(path);
    }

    #[tokio::test]
    async fn attempt_telemetry_records_503_retry_then_success() {
        let busy = r#"{"error":{"status":"UNAVAILABLE","message":"high demand"}}"#;
        let (base_url, server) = spawn_sequence_server(vec![
            ("503 Service Unavailable", busy.into(), ""),
            ("200 OK", success_body("ok"), ""),
        ]);
        let path = temp_telemetry_path("503");
        let mut adapter =
            GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        adapter.attempt_telemetry_path = Some(path.clone());
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.provider_attempts, 2);
        server.join().unwrap();

        let events = read_telemetry(&path);
        assert!(events.iter().any(|event| {
            event["event"] == "http_response"
                && event["status_code"] == 503
                && event["error_class"] == "provider_unavailable"
        }));
        assert!(events.iter().any(|event| {
            event["event"] == "retry_scheduled" && event["error_class"] == "provider_unavailable"
        }));
        assert!(
            events
                .iter()
                .any(|event| { event["event"] == "http_response" && event["status_code"] == 200 })
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn attempt_telemetry_guard_records_in_flight_cancellation() {
        let path = temp_telemetry_path("cancel");
        {
            let _guard =
                GoogleAttemptTelemetryGuard::start(Some(&path), "test-call", "test-model", 1);
        }
        let events = read_telemetry(&path);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["event"], "attempt_start");
        assert_eq!(events[1]["event"], "cancelled_in_flight");
        assert_eq!(events[1]["error_class"], "cancelled_before_response");
        let _ = fs::remove_file(path);
    }

    #[tokio::test]
    async fn rate_limit_retry_remains_compatible_and_observable() {
        let (base_url, server) = spawn_sequence_server(vec![
            (
                "429 Too Many Requests",
                r#"{"error":{"message":"slow down"}}"#.into(),
                "Retry-After: 1\r\n",
            ),
            ("200 OK", success_body("ok"), ""),
        ]);
        let adapter = GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
        let response = adapter.generate(test_request()).await.unwrap();
        assert_eq!(response.text, "ok");
        assert_eq!(response.provider_attempts, 2);
        server.join().unwrap();
    }
    #[tokio::test]
    async fn token_guard_single_attempt_stops_all_internal_retry_classes() {
        for (status, body, expected) in [
            (
                "429 Too Many Requests",
                r#"{"error":{"message":"busy"}}"#.to_string(),
                ModelErrorKind::RateLimit,
            ),
            (
                "503 Service Unavailable",
                r#"{"error":{"message":"busy"}}"#.to_string(),
                ModelErrorKind::ProviderUnavailable,
            ),
            ("200 OK", empty_text_body(), ModelErrorKind::Protocol),
        ] {
            let (base_url, server) =
                spawn_sequence_server(vec![(status, body, "Retry-After: 1\r\n")]);
            let mut adapter =
                GoogleAdapter::with_base_url("test-key", "test-model", &base_url).unwrap();
            adapter.set_single_attempt(true);
            let error = adapter.generate(test_request()).await.unwrap_err();
            assert_eq!(error.kind, expected);
            assert_eq!(error.provider_attempts, 1);
            assert_eq!(
                adapter
                    .execution_telemetry_snapshot()
                    .unwrap()
                    .provider_attempts_started,
                1
            );
            server.join().unwrap();
        }
    }
    #[tokio::test]
    async fn provider_does_not_follow_redirect_or_resend_post() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
            thread,
        };
        for status in ["307 Temporary Redirect", "308 Permanent Redirect"] {
            for single in [false, true] {
                let listener = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = listener.local_addr().unwrap();
                let server = thread::spawn(move || {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut buffer = [0u8; 8192];
                    let _ = stream.read(&mut buffer);
                    write!(stream, "HTTP/1.1 {status}\r\nLocation: http://{address}/redirected\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                    listener.set_nonblocking(true).unwrap();
                    let deadline = Instant::now() + Duration::from_millis(300);
                    loop {
                        match listener.accept() {
                            Ok((mut redirected, _)) => {
                                let _ = redirected.read(&mut buffer);
                                let _ = redirected.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
                                return 2;
                            }
                            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                if Instant::now() >= deadline {
                                    return 1;
                                }
                                thread::sleep(Duration::from_millis(5));
                            }
                            Err(error) => panic!("listener failed: {error}"),
                        }
                    }
                });
                let mut adapter = GoogleAdapter::with_base_url(
                    "test-key",
                    "test-model",
                    &format!("http://{address}/v1beta/"),
                )
                .unwrap();
                adapter.set_single_attempt(single);
                let error = adapter
                    .generate(ModelRequest {
                        task: "test".into(),
                        system: None,
                        output_format: ModelOutputFormat::Text,
                        max_tokens: Some(8),
                        random_seed: None,
                        reasoning_preference: None,
                    })
                    .await
                    .unwrap_err();
                assert_eq!(error.provider_attempts, 1);
                assert_eq!(
                    server.join().unwrap(),
                    1,
                    "{status} must not resend model POST, single={single}"
                );
            }
        }
    }
}
