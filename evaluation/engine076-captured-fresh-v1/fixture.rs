// Provider-free only. Appended to the test module in detached exact builds.
mod issue658_fresh_offline {
    use super::*;
    use serde_json::{json, Value};
    use std::sync::Mutex;

    struct Scripted {
        responses: Vec<Value>,
        observed: Arc<Mutex<Vec<Value>>>,
    }

    impl ModelAdapter for Scripted {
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
                let mut seen = self.observed.lock().unwrap();
                let pos = seen.len();
                let value = serde_json::to_value(&request).unwrap();
                let ceiling = request.max_tokens.unwrap_or(0);
                if pos >= self.responses.len()
                    || ceiling == 0
                    || ceiling > 1024
                    || !matches!(&request.output_format, ModelOutputFormat::JsonSchema { .. })
                {
                    return Err(ModelError::new(
                        ModelErrorKind::Protocol,
                        "offline fixture stage bound",
                    ));
                }
                let response = self.responses[pos].clone();
                seen.push(json!({"request":value,"response":response,"scripted":true}));
                Ok(reasoning_harness_core::ModelResponse {
                    text: response.to_string(),
                    model: "gemini-3.5-flash-lite".into(),
                    usage: ModelUsage {
                        input_tokens: Some(10),
                        output_tokens: Some(5),
                        total_tokens: Some(15),
                    },
                    provider_attempts: 1,
                    finish_reason: Some("completed".into()),
                })
            })
        }
    }

    #[tokio::test]
    async fn observe_fresh_offline() {
        let c: Value = serde_json::from_slice(
            &fs::read(std::env::var_os("RH658_FRESH_CASE").unwrap()).unwrap(),
        )
        .unwrap();
        let out = PathBuf::from(std::env::var_os("RH658_FRESH_OUT").unwrap());
        assert!(!out.exists());
        let arm = std::env::var("RH658_FRESH_ARM").unwrap();
        assert!(matches!(arm.as_str(), "baseline" | "candidate"));
        let initial = &c["initial"];
        let acquired = &c["acquired"];
        let fact = |f: &Value| json!({"key":f["key"],"value":f["value"]});
        let observation = |f: &Value| {
            format!(
                "{}={}",
                f["key"].as_str().unwrap(),
                f["value"].as_str().unwrap()
            )
        };
        let evidence:Evidence=serde_json::from_value(json!({
                "id":initial["id"],"source":initial["source"],"observation":observation(initial),
                "facts":{(initial["key"].as_str().unwrap()):initial["value"]},
                "metadata":{"provenance_class":"primary","temporal":{"effective_from_unix_seconds":1000,"effective_until_unix_seconds":1060}}
            })).unwrap();
        let input = HarnessInput {
            task: c["task"].as_str().unwrap().into(),
            evidence: vec![evidence],
            ..Default::default()
        };
        let raw_time = 1000 - c["age_seconds"].as_i64().unwrap();
        let caps=[initial,acquired].iter().enumerate().map(|(i,f)|{
                let source=if i==0 {initial["source"].as_str().unwrap()} else {c["admitted_source"].as_str().unwrap()};
                let observed=if i==0 {1000} else {raw_time};
                json!({"kind":"captured_evidence","id":format!("cap{i}"),"read_only":true,
                    "supported_fact_keys":[f["key"]],
                    "evidence":[{"id":f["id"],"source":f["source"],"observation":observation(f),
                        "facts":{(f["key"].as_str().unwrap()):f["value"]},
                        "acquisition_metadata":{"observed_at_unix_seconds":observed,"retrieved_at_unix_seconds":1000,"claimed_authority_class":"primary"}}],
                    "admission":{"evaluation_time_unix_seconds":1000,"authority_ranks":{"primary":20},
                        "minimum_authority_class":"primary","sources":{(source):{"authority_class":"primary","max_age_seconds":c["max_age_seconds"]}}}})
            }).collect::<Vec<_>>();
        let cfg = out.with_extension("config.json");
        fs::write(
            &cfg,
            serde_json::to_vec_pretty(
                &json!({"schema_version":"reason-config-v1","resolution":{"investigation":{
                "max_actions":1,"max_rounds":1,"planner_max_tokens":256,"capabilities":caps}}}),
            )
            .unwrap(),
        )
        .unwrap();
        let initial_candidate = json!({"claims":[{"id":"initial","statement":observation(initial),
                "proposed_state":"assumed","proposition":fact(initial),"evidence_ids":[initial["id"]]}],"inferences":[]});
        let plan = json!({"targets":[
                {"id":"initial","question":format!("Report {}",initial["key"].as_str().unwrap()),"expected_fact_key":initial["key"]},
                {"id":"acquired","question":format!("Report {}",acquired["key"].as_str().unwrap()),"expected_fact_key":acquired["key"]}]});
        let intent = json!({"action":"continue","target_id":"acquired"});
        let positive = c["expected_admission"] == "applied";
        let last = if positive && arm == "baseline" {
            json!({"claims":[],"inferences":[]})
        } else {
            // Includes a deliberately unsupported claim in the negative
            // controls: the actual finalizer must not expose it.
            json!({"text":format!("{} and {}",observation(initial),observation(acquired)),
                    "factual_claims":[{"proposition":fact(initial),"mode":"grounded"},
                                      {"proposition":fact(acquired),"mode":"grounded"}]})
        };
        let observed = Arc::new(Mutex::new(Vec::new()));
        let trace = out.with_extension("trace.json");
        let result = execute_natural_inner(
            NaturalArgs {
                task: Some(input.task.clone()),
                provider: Some(Provider::Google),
                model: Some("gemini-3.5-flash-lite".into()),
                config: Some(cfg),
                evaluation_isolated_config: true,
                format: Some(OutputFormat::Json),
                max_model_calls: Some(4),
                max_tokens: Some(1024),
                max_output_tokens: Some(2048),
                max_total_tokens: Some(32192),
                seed: Some(86201),
                max_resolution_attempts: 3,
                diagnostic_trace: Some(trace.clone()),
                ..Default::default()
            },
            Some(NaturalExecutionSeed {
                input,
                new_evidence_prefix: "fresh-offline".into(),
                finalization_targets: vec![],
                candidate_materialization_targets: vec![],
                answer_context: None,
                acquisition_coverage: None,
            }),
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    Scripted {
                        responses: vec![initial_candidate, plan, intent, last],
                        observed: observed.clone(),
                    },
                ))))
            },
        )
        .await;
        let (output, error, partial) = match result {
            Ok(o) => (Some(serde_json::to_value(o).unwrap()), None, None),
            Err(e) => (
                None,
                Some(e.failure_class),
                e.partial_diagnostics
                    .map(|x| serde_json::to_value(x).unwrap()),
            ),
        };
        let trace: Value = serde_json::from_slice(&fs::read(trace).unwrap()).unwrap();
        fs::write(out,serde_json::to_vec_pretty(&json!({"id":c["id"],"arm":arm,"output":output,
                "error":error,"partial":partial,"trace":trace,"stages":observed.lock().unwrap().clone(),
                "provider_calls":0})).unwrap()).unwrap();
    }
}
