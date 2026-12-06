    // Appended only inside the test fixture module by the bounded runner.
    // The existing provider adapter owns the native HTTP implementation.
    struct GuardState {
        dispatched: u64,
        total: u64,
        output: u64,
        failed: bool,
        busy: bool,
    }
    struct BoundedAdapter {
        inner: Box<dyn ModelAdapter>,
        first: serde_json::Value,
        max_calls: u64,
        state: Mutex<GuardState>,
        journal: PathBuf,
        stages: Arc<Mutex<Vec<serde_json::Value>>>,
    }
    fn gate_error() -> ModelError {
        ModelError::new(ModelErrorKind::Protocol, "budget evaluation transport closed")
    }
    fn append_record(path: &PathBuf, record: &serde_json::Value) -> Result<(), ModelError> {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|_| gate_error())?;
        let mut bytes = serde_json::to_vec(record).map_err(|_| gate_error())?;
        bytes.push(b'\n');
        f.write_all(&bytes).and_then(|_| f.sync_data()).map_err(|_| gate_error())
    }
    fn native_stage(request: &ModelRequest) -> Option<&'static str> {
        let ModelOutputFormat::JsonSchema { schema, .. } = &request.output_format else { return None; };
        if schema["additionalProperties"] != false { return None; }
        let fields = schema["properties"].as_object()?;
        if fields.contains_key("decision") { Some("assessment") }
        else if fields.contains_key("factual_claims") { Some("render") }
        else if fields.contains_key("claims") { Some("candidate") }
        else { None }
    }
    impl ModelAdapter for BoundedAdapter {
        fn generate<'a>(&'a self, request: ModelRequest) -> std::pin::Pin<Box<dyn std::future::Future<Output=Result<reasoning_harness_core::ModelResponse,ModelError>>+Send+'a>> {
            Box::pin(async move {
                let bytes = serde_json::to_vec(&request).map_err(|_| gate_error())?;
                let value = serde_json::to_value(&request).map_err(|_| gate_error())?;
                let ceiling = u64::from(request.max_tokens.unwrap_or(0));
                let stage = native_stage(&request).unwrap_or("invalid");
                {
                    let mut s = self.state.lock().unwrap();
                    if s.failed || s.busy || s.dispatched >= self.max_calls
                        || !(1..=1024).contains(&ceiling) || bytes.len()>16000
                        || s.total + bytes.len() as u64 + ceiling + 1024 > 32192
                        || s.output + ceiling > 3072 || stage=="invalid"
                        || (s.dispatched==0 && (stage!="candidate" || value!=self.first))
                        || (s.dispatched>0 && stage=="candidate")
                    {
                        s.failed=true;
                        append_record(&self.journal,&serde_json::json!({"event":"rejected","stage":stage}))?;
                        return Err(gate_error());
                    }
                    s.busy=true;
                    s.dispatched+=1;
                    if append_record(&self.journal,&serde_json::json!({"event":"dispatch","stage":stage,"request":value,"request_bytes":bytes.len(),"ceiling":ceiling})).is_err() {
                        s.failed=true;
                        return Err(gate_error());
                    }
                }
                let result=tokio::time::timeout(std::time::Duration::from_secs(360),self.inner.generate(request.clone())).await;
                let mut s=self.state.lock().unwrap();
                s.busy=false;
                let response=match result {
                    Ok(Ok(r))=>r,
                    _=>{
                        s.failed=true;
                        append_record(&self.journal,&serde_json::json!({"event":"failure","stage":stage}))?;
                        return Err(gate_error());
                    }
                };
                let record=serde_json::json!({"stage":stage,"request":request,"response":response});
                if append_record(&self.journal,&serde_json::json!({"event":"response","record":record})).is_err() {
                    s.failed=true;
                    return Err(gate_error());
                }
                self.stages.lock().unwrap().push(record);
                let (Some(input),Some(output),Some(total))=(response.usage.input_tokens,response.usage.output_tokens,response.usage.total_tokens) else {
                    s.failed=true;
                    return Err(gate_error());
                };
                if response.provider_attempts!=1 || response.model!=MODEL || response.finish_reason.as_deref()!=Some("completed")
                    || output>ceiling || total<input.saturating_add(output)
                    || s.total.checked_add(total).is_none_or(|n|n>32192)
                    || s.output.checked_add(output).is_none_or(|n|n>3072)
                {
                    s.failed=true;
                    return Err(gate_error());
                }
                s.total+=total;
                s.output+=output;
                Ok(response)
            })
        }
    }
    fn make_bounded(c: &serde_json::Value, stages: Arc<Mutex<Vec<serde_json::Value>>>) -> BoundedAdapter {
        let mode=std::env::var("RH658_BUDGET_MODE").unwrap();
        let first:serde_json::Value=serde_json::from_slice(&fs::read(std::env::var_os("RH658_BUDGET_FIRST").unwrap()).unwrap()).unwrap();
        let journal=PathBuf::from(std::env::var_os("RH658_BUDGET_JOURNAL").unwrap());
        assert!(!journal.exists());
        let inner: Box<dyn ModelAdapter>=match mode.as_str() {
            "offline"=>Box::new(FixtureAdapter {stages:Arc::new(Mutex::new(Vec::new()))}),
            "live"=>{
                assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(),Ok("true"));
                assert_eq!(std::env::var("GITHUB_REF_NAME").as_deref(),Ok("fix/658-engine076-target-completeness"));
                assert_eq!(std::env::var("GITHUB_RUN_ATTEMPT").as_deref(),Ok("1"));
                assert_eq!(std::env::var("RH658_BUDGET_ADMITTED").as_deref(),Ok("1"));
                assert_eq!(std::env::var("REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS").as_deref(),Ok("30000"));
                assert!(std::env::var_os("REASON_GOOGLE_SHARED_PACER_PATH").is_some());
                assert!(std::env::var_os("REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH").is_some());
                let mut a=GoogleAdapter::from_env(MODEL).expect("authorized CI credential");
                a.set_single_attempt(true);
                Box::new(a)
            }
            _=>panic!("unknown evaluation mode"),
        };
        BoundedAdapter {inner,first,max_calls:c["max_model_calls"].as_u64().unwrap(),
            state:Mutex::new(GuardState {dispatched:0,total:0,output:0,failed:false,busy:false}),
            journal,stages}
    }

    #[tokio::test]
    async fn issue658_guard_rejects_before_dispatch_and_latches_failed_usage() {
        struct Probe {
            calls: Arc<std::sync::atomic::AtomicUsize>,
            response: Option<reasoning_harness_core::ModelResponse>,
        }
        impl ModelAdapter for Probe {
            fn generate<'a>(&'a self, _:ModelRequest) -> std::pin::Pin<Box<dyn std::future::Future<Output=Result<reasoning_harness_core::ModelResponse,ModelError>>+Send+'a>> {
                self.calls.fetch_add(1,std::sync::atomic::Ordering::SeqCst);
                let response=self.response.clone();
                Box::pin(async move { response.ok_or_else(gate_error) })
            }
        }
        let first:serde_json::Value=serde_json::from_slice(&fs::read(std::env::var_os("RH658_BUDGET_FIRST").unwrap()).unwrap()).unwrap();
        let original:ModelRequest=serde_json::from_value(first.clone()).unwrap();
        let base=PathBuf::from(std::env::var_os("RH658_BUDGET_GUARD_TEST_DIR").unwrap());
        for scenario in ["pin","over_request","unknown_usage","over_output","wrong_model","provider_failure","cap"] {
            let calls=Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let mut response=reasoning_harness_core::ModelResponse {
                text:r#"{"claims":[],"inferences":[]}"#.into(),model:MODEL.into(),provider_attempts:1,
                usage:ModelUsage{input_tokens:Some(6),output_tokens:Some(5),total_tokens:Some(11)},
                finish_reason:Some("completed".into())
            };
            if scenario=="unknown_usage" {response.usage.total_tokens=None;}
            if scenario=="over_output" {response.usage.output_tokens=Some(1025);response.usage.total_tokens=Some(1031);}
            if scenario=="wrong_model" {response.model="wrong".into();}
            let path=base.join(format!("{scenario}.jsonl"));
            assert!(!path.exists());
            let adapter=BoundedAdapter {
                inner:Box::new(Probe{calls:calls.clone(),response:if scenario=="provider_failure" {None}else{Some(response)}}),
                first:first.clone(),max_calls:1,state:Mutex::new(GuardState{dispatched:0,total:0,output:0,failed:false,busy:false}),
                journal:path,stages:Arc::new(Mutex::new(Vec::new()))
            };
            let mut request=original.clone();
            if scenario=="pin" {request.task.push_str(" changed");}
            if scenario=="over_request" {request.task.push_str(&"x".repeat(16001));}
            let result=adapter.generate(request).await;
            assert_eq!(result.is_ok(),scenario=="cap");
            assert!(adapter.generate(original.clone()).await.is_err());
            assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst),if ["pin","over_request"].contains(&scenario){0}else{1});
        }
    }
