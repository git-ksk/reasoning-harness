    // Test-only child of candidate_json_tests, appended to each exact detached
    // source. Uses the production isolated config parser, captured resolver,
    // natural investigation, finalizer and answer safety, not a fixture resolver.
    mod issue658_captured_l3 {
        use super::*;
        use std::sync::Mutex;
        const MODEL: &str = "gemini-3.5-flash-lite";
        const SEED: u64 = 76101;
        // The three controlled model responses are synthetic preconditions.
        // They are counted as logical budget use, never as physical API use.
        // Exactly the fourth, divergent request may reach the real adapter.
        struct PinnedAdapter {
            stages: Arc<Mutex<Vec<serde_json::Value>>>,
            pins: Vec<serde_json::Value>,
            inner: Option<GoogleAdapter>,
            calls: std::sync::atomic::AtomicUsize,
            failed: std::sync::atomic::AtomicBool,
            journal: PathBuf,
        }
        fn gate_error() -> ModelError {
            ModelError::new(ModelErrorKind::Protocol,"captured-path evaluation closed")
        }
        fn append(path:&PathBuf, value:&serde_json::Value)->Result<(),ModelError> {
            use std::io::Write;
            let mut f=fs::OpenOptions::new().create(true).append(true).open(path).map_err(|_|gate_error())?;
            let mut bytes=serde_json::to_vec(value).map_err(|_|gate_error())?;
            bytes.push(b'\n');
            f.write_all(&bytes).and_then(|_|f.sync_data()).map_err(|_|gate_error())
        }
        impl ModelAdapter for PinnedAdapter {
            fn generate<'a>(&'a self, request: ModelRequest) -> std::pin::Pin<Box<dyn std::future::Future<Output=Result<reasoning_harness_core::ModelResponse,ModelError>>+Send+'a>> {
                Box::pin(async move {
                    use std::sync::atomic::Ordering::SeqCst;
                    let pos=self.calls.fetch_add(1,SeqCst);
                    let value=serde_json::to_value(&request).map_err(|_|gate_error())?;
                    let bytes=serde_json::to_vec(&request).map_err(|_|gate_error())?.len();
                    let ceiling=request.max_tokens.unwrap_or(0);
                    let ok=!self.failed.load(SeqCst) && pos<4 && self.pins.len()==4
                        && matches!(&request.output_format,ModelOutputFormat::JsonSchema{..})
                        && value==self.pins[pos]["request"] && (1..=1024).contains(&ceiling)
                        && bytes<=16000 && 45+bytes as u64+u64::from(ceiling)+1024<=32192;
                    if !ok {
                        self.failed.store(true,SeqCst);
                        append(&self.journal,&serde_json::json!({"event":"rejected","position":pos}))?;
                        return Err(gate_error())
                    }
                    let pin=&self.pins[pos];
                    let scripted=pos<3 || self.inner.is_none();
                    let stage=pin["stage"].as_str().ok_or_else(gate_error)?;
                    append(&self.journal,&serde_json::json!({"event":"dispatch","position":pos,"stage":stage,
                        "scripted":scripted,"request":value,"ceiling":ceiling,"request_bytes":bytes}))?;
                    let result=if scripted {
                        serde_json::from_value(pin["response"].clone()).map_err(|_|gate_error())
                    } else {
                        match tokio::time::timeout(std::time::Duration::from_secs(360),self.inner.as_ref().unwrap().generate(request.clone())).await {
                            Ok(Ok(r))=>Ok(r), _=>Err(gate_error()),
                        }
                    };
                    let response=match result {
                        Ok(r)=>r,
                        Err(e)=>{self.failed.store(true,SeqCst);
                            append(&self.journal,&serde_json::json!({"event":"failure","position":pos,"stage":stage,"scripted":scripted}))?;
                            return Err(e)}
                    };
                    let record=serde_json::json!({"stage":stage,"request":request,"response":response,"scripted":scripted});
                    append(&self.journal,&serde_json::json!({"event":"response","position":pos,"record":record}))?;
                    self.stages.lock().unwrap().push(record);
                    let (Some(input),Some(output),Some(total))=(response.usage.input_tokens,response.usage.output_tokens,response.usage.total_tokens) else {
                        self.failed.store(true,SeqCst);return Err(gate_error())
                    };
                    if response.model!=MODEL || response.provider_attempts!=1 || response.finish_reason.as_deref()!=Some("completed")
                        || output>u64::from(ceiling) || total<input.saturating_add(output)
                        || total>32192-45 || output>2048-15 {
                        self.failed.store(true,SeqCst);return Err(gate_error())
                    }
                    Ok(response)
                })
            }
        }
        #[tokio::test]
        async fn observe_captured_path() {
            let c:serde_json::Value=serde_json::from_slice(&fs::read(std::env::var_os("RH658_CAPTURE_CASE").unwrap()).unwrap()).unwrap();
            let out=PathBuf::from(std::env::var_os("RH658_CAPTURE_OUT").unwrap());
            assert!(!out.exists());
            let (input,_,_)=coverage_fixture(false,true);
            let caps=(0..2).map(|i|{
                let key=if i==0 {"left.value"} else {"right.value"};
                let source=if i==0 {"fixture:left"} else {"fixture:right"};
                let actual=if i==0 {source} else {c["right_source"].as_str().unwrap()};
                serde_json::json!({"kind":"captured_evidence","id":format!("cap{i}"),"read_only":true,
                    "supported_fact_keys":[key],"evidence":[{"id":format!("e{i}"),"source":actual,
                    "observation":format!("{key}={i}"),"facts":{(key):i.to_string()},
                    "acquisition_metadata":{"observed_at_unix_seconds":1000,"retrieved_at_unix_seconds":1000,"claimed_authority_class":"primary"}}],
                    "admission":{"evaluation_time_unix_seconds":1000,"authority_ranks":{"primary":20},"minimum_authority_class":"primary",
                    "sources":{(source):{"authority_class":"primary","max_age_seconds":60}}}})
            }).collect::<Vec<_>>();
            let config=serde_json::json!({"schema_version":"reason-config-v1","resolution":{"investigation":{
                "max_actions":1,"max_rounds":1,"planner_max_tokens":256,"capabilities":caps}}});
            let cfg=out.with_extension("config.json");
            fs::write(&cfg,serde_json::to_vec_pretty(&config).unwrap()).unwrap();
            let stages=Arc::new(Mutex::new(Vec::new()));
            let trace_path=out.with_extension("trace.json");
            let pin:serde_json::Value=serde_json::from_slice(&fs::read(std::env::var_os("RH658_CAPTURE_PIN").unwrap()).unwrap()).unwrap();
            let pins=pin["stages"].as_array().unwrap().clone();
            assert_eq!(pin["id"],c["id"]);
            assert_eq!(pins.len(),4);
            assert_eq!(pins[0]["stage"],"candidate");assert_eq!(pins[1]["stage"],"plan");assert_eq!(pins[2]["stage"],"intent");
            assert!(matches!(pins[3]["stage"].as_str(),Some("regenerate"|"render")));
            for r in &pins[..3] {
                assert_eq!(r["scripted"],true);
                assert_eq!(r["response"]["usage"],serde_json::json!({"input_tokens":10,"output_tokens":5,"total_tokens":15}));
            }
            let mode=std::env::var("RH658_CAPTURE_MODE").unwrap();
            let inner=match mode.as_str() {
                "offline"=>None,
                "live"=>{
                    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(),Ok("true"));
                    assert_eq!(std::env::var("GITHUB_REF_NAME").as_deref(),Ok("fix/658-engine076-target-completeness"));
                    assert_eq!(std::env::var("GITHUB_RUN_ATTEMPT").as_deref(),Ok("1"));
                    assert_eq!(std::env::var("RH658_CAPTURE_ADMITTED").as_deref(),Ok("1"));
                    assert_eq!(std::env::var("REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS").as_deref(),Ok("30000"));
                    assert!(std::env::var_os("REASON_GOOGLE_SHARED_PACER_PATH").is_some());
                    assert!(std::env::var_os("REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH").is_some());
                    let mut a=GoogleAdapter::from_env(MODEL).expect("authorized CI credential");
                    a.set_single_attempt(true);
                    Some(a)
                },
                _=>panic!("invalid mode"),
            };
            let journal=out.with_extension("stages.jsonl");
            assert!(!journal.exists());
            let result=execute_natural_inner(
                NaturalArgs{task:Some(input.task.clone()),provider:Some(Provider::Google),model:Some(MODEL.into()),
                    config:Some(cfg),evaluation_isolated_config:true,format:Some(OutputFormat::Json),
                    max_model_calls:Some(c["max_model_calls"].as_u64().unwrap()),max_tokens:Some(1024),
                    max_output_tokens:Some(2048),max_total_tokens:Some(32192),seed:Some(SEED),
                    max_resolution_attempts:3,diagnostic_trace:Some(trace_path.clone()),..Default::default()},
                Some(NaturalExecutionSeed{input,new_evidence_prefix:"captured-l3".into(),
                    finalization_targets:vec![],candidate_materialization_targets:vec![],answer_context:None,acquisition_coverage:None}),
                SubprocessCancellation::default(),Arc::default(),
                |_,_|Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(PinnedAdapter{
                    stages:stages.clone(),pins,inner,calls:std::sync::atomic::AtomicUsize::new(0),
                    failed:std::sync::atomic::AtomicBool::new(false),journal})))),
            ).await;
            let (output,error,partial)=match result {
                Ok(o)=>(Some(serde_json::to_value(o).unwrap()),None,None),
                Err(e)=>(None,Some(e.failure_class),e.partial_diagnostics.map(|x|serde_json::to_value(x).unwrap()))
            };
            let trace=fs::read(trace_path).ok().map(|x|serde_json::from_slice::<serde_json::Value>(&x).unwrap());
            fs::write(out,serde_json::to_vec_pretty(&serde_json::json!({"id":c["id"],"output":output,"error":error,
                "partial":partial,"trace":trace,"stages":stages.lock().unwrap().clone()})).unwrap()).unwrap();
        }
    }
