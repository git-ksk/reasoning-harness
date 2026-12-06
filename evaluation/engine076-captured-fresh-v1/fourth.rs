// Injected into the detached fixture module for the fresh cohort only.
struct PinnedFourth {
    scripted: Scripted,
    pins: Vec<Value>,
    google: Option<GoogleAdapter>,
    dispatched: std::sync::atomic::AtomicBool,
    journal: PathBuf,
}

fn pin_error() -> ModelError {
    ModelError::new(ModelErrorKind::Protocol, "fresh captured request gate")
}

impl PinnedFourth {
    fn new(scripted: Scripted, out: &std::path::Path) -> Self {
        let pins: Vec<Value> = serde_json::from_slice(
            &fs::read(std::env::var_os("RH658_FRESH_PINS").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(pins.len(), 4);
        let google = match std::env::var("RH658_FRESH_MODE").as_deref() {
            Ok("offline") => None,
            Ok("live") => {
                assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
                assert_eq!(std::env::var("GITHUB_RUN_ATTEMPT").as_deref(), Ok("1"));
                let mut adapter = GoogleAdapter::from_env("gemini-3.5-flash-lite")
                    .expect("bound Actions credential");
                adapter.set_single_attempt(true);
                Some(adapter)
            }
            _ => panic!("explicit fresh evaluation mode required"),
        };
        Self {
            scripted,
            pins,
            google,
            dispatched: false.into(),
            journal: out.with_extension("fourth.jsonl"),
        }
    }

    fn record(&self, value: &Value) -> Result<(), ModelError> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.journal)
            .map_err(|_| pin_error())?;
        writeln!(file, "{value}").and_then(|_| file.sync_data()).map_err(|_| pin_error())
    }
}

impl ModelAdapter for PinnedFourth {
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
        Box::pin(async move {
            use std::sync::atomic::Ordering::SeqCst;
            let position = self.scripted.observed.lock().unwrap().len();
            let value = serde_json::to_value(&request).map_err(|_| pin_error())?;
            let request_bytes = serde_json::to_vec(&request).map_err(|_| pin_error())?.len();
            if self.dispatched.load(SeqCst)
                || self.pins.get(position) != Some(&value)
                || request_bytes > 16000
                || !request.max_tokens.is_some_and(|tokens| (1..=1024).contains(&tokens))
            {
                self.dispatched.store(true, SeqCst);
                self.record(&json!({"event":"rejected","position":position}))?;
                return Err(pin_error());
            }
            let Some(google) = self.google.as_ref().filter(|_| position == 3) else {
                return self.scripted.generate(request).await;
            };
            if self.dispatched.swap(true, SeqCst) {
                return Err(pin_error());
            }
            self.record(&json!({"event":"dispatch","request":value}))?;
            let response = tokio::time::timeout(
                std::time::Duration::from_secs(90),
                google.generate(request),
            )
            .await
            .map_err(|_| pin_error())??;
            self.record(&json!({"event":"response","response":response}))?;
            let usage = &response.usage;
            let (Some(input), Some(output), Some(total)) =
                (usage.input_tokens, usage.output_tokens, usage.total_tokens)
            else {
                return Err(pin_error());
            };
            if response.model != "gemini-3.5-flash-lite"
                || response.finish_reason.as_deref() != Some("completed")
                || response.provider_attempts != 1
                || total < input.saturating_add(output)
                || total > 32147
                || output > 1024
            {
                return Err(pin_error());
            }
            let body: Value = serde_json::from_str(&response.text).map_err(|_| pin_error())?;
            self.scripted.observed.lock().unwrap().push(
                json!({"request":value,"response":body,"scripted":false}),
            );
            Ok(response)
        })
    }
}
