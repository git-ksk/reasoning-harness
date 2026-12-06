// Test-only instrumentation appended to each exact detached CLI source.
// Does not alter production runtime or grant live-provider authority.
#[cfg(all(test, unix))]
mod issue658_budget_pair_fixture {
    use super::*;
    use std::sync::Mutex;

    const MODEL: &str = "gemini-3.5-flash-lite";

    struct FixtureAdapter {
        stages: Arc<Mutex<Vec<serde_json::Value>>>,
    }

    impl ModelAdapter for FixtureAdapter {
        fn generate<'a>(
            &'a self,
            request: ModelRequest,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<reasoning_harness_core::ModelResponse, ModelError>> + Send + 'a>> {
            let ModelOutputFormat::JsonSchema { schema, .. } = &request.output_format else {
                panic!("unexpected fallback request");
            };
            let fields = schema["properties"].as_object().unwrap();
            let (stage, text, input, output) = if fields.contains_key("decision") {
                ("assessment", r#"{"decision":"sufficient"}"#, 8u64, 4u64)
            } else if fields.contains_key("factual_claims") {
                ("render", r#"{"text":"relay.enabled = true","factual_claims":[{"proposition":{"key":"relay.enabled","value":"true"},"mode":"grounded"}]}"#, 8, 4)
            } else {
                assert!(fields.contains_key("claims"));
                ("candidate", r#"{"claims":[],"inferences":[]}"#, 6, 5)
            };
            let response = reasoning_harness_core::ModelResponse {
                text: text.into(), model: MODEL.into(), provider_attempts: 1,
                usage: ModelUsage { input_tokens: Some(input), output_tokens: Some(output), total_tokens: Some(input+output) },
                finish_reason: Some("completed".into()),
            };
            self.stages.lock().unwrap().push(serde_json::json!({"stage":stage,"request":request,"response":response}));
            Box::pin(async move { Ok(response) })
        }
    }

    #[tokio::test]
    async fn observe_issue658_budget_pair() {
        let file = PathBuf::from(std::env::var_os("RH658_BUDGET_CASES").unwrap());
        let cases: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        let out = PathBuf::from(std::env::var_os("RH658_BUDGET_OUT").unwrap());
        assert!(!out.exists());
        let mut rows = Vec::new();
        for c in cases {
            let id = c["id"].as_str().unwrap();
            let target = Proposition { key:"relay.enabled".into(),value:"true".into() };
            let input = HarnessInput {
                task:c["question"].as_str().unwrap().into(),
                hypotheses:vec![target.clone()],
                evidence:c["evidence"].as_str().map(|s| Evidence {
                    id:"e1".into(),source:"synthetic-fixture".into(),observation:s.into(),
                    facts:if c["structured_fact"] == true { [(target.key.clone(),target.value.clone())].into_iter().collect() } else { Default::default() },
                    metadata:Default::default(),
                }).into_iter().collect(),
                ..Default::default()
            };
            let config_path=out.with_extension(format!("{id}.config.json"));
            let mut config=serde_json::json!({"schema_version":"reason-config-v1"});
            if let Some(oracle)=c["oracle"].as_str() {
                let result=match oracle {
                    "supported"=>r#"{"schema_version":"reason-trusted-verifier-response-v1","result":{"conclusion":"supported","evidence_ids":["e1"]}}"#,
                    "no_result"=>r#"{"schema_version":"reason-trusted-verifier-response-v1","result":{"conclusion":"no_result","evidence_ids":[]}}"#,
                    _=>panic!("unknown fixture oracle"),
                };
                config["resolution"]=serde_json::json!({"trusted_command":{"trusted":true,"verifier_id":"fixture-oracle","program":"/bin/sh",
                    "args":["-c",format!("cat >/dev/null; printf '%s' '{result}'")]}});
            }
            fs::write(&config_path,serde_json::to_vec(&config).unwrap()).unwrap();
            let stages=Arc::new(Mutex::new(Vec::new()));
            let trace_path=out.with_extension(format!("{id}.trace.json"));
            let result=execute_natural_inner(
                NaturalArgs {
                    task:Some(input.task.clone()),provider:Some(Provider::Google),model:Some(MODEL.into()),
                    config:Some(config_path.clone()),evaluation_isolated_config:true,
                    format:Some(OutputFormat::Json),max_model_calls:c["max_model_calls"].as_u64(),
                    max_tokens:Some(1024),max_output_tokens:Some(3072),max_total_tokens:Some(32192),
                    seed:Some(76001),max_resolution_attempts:3,diagnostic_trace:Some(trace_path.clone()),..Default::default()
                },
                Some(NaturalExecutionSeed {input,new_evidence_prefix:"budget-pair".into(),finalization_targets:vec![target],
                    candidate_materialization_targets:vec![],answer_context:None,acquisition_coverage:None}),
                SubprocessCancellation::default(),Arc::default(),
                |_,_|Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(FixtureAdapter {stages:stages.clone()})))),
            ).await;
            fs::remove_file(config_path).unwrap();
            let stages=stages.lock().unwrap().clone();
            assert!(stages.len() as u64<=c["max_model_calls"].as_u64().unwrap());
            let (output,error)=match result {Ok(o)=>(Some(serde_json::to_value(o).unwrap()),None),Err(e)=>(None,Some(e.failure_class))};
            // The trace is diagnostic-only, and never substitutes for an output.
            let trace: Option<serde_json::Value>=fs::read(&trace_path).ok().map(|raw|serde_json::from_slice(&raw).unwrap());
            if trace_path.exists() {fs::remove_file(trace_path).unwrap();}
            rows.push(serde_json::json!({"id":id,"output":output,"error":error,"stages":stages,"trace":trace}));
        }
        fs::write(out,serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
    }
}
