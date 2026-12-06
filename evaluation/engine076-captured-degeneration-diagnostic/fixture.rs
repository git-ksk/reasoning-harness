    // Test-only, provider-isolated diagnosis: no harness answer is produced.
    mod issue658_degen {
        use super::*;
        #[tokio::test]
        async fn observe() {
            let path = PathBuf::from(env::var_os("RH658_DIAG_REQUEST").unwrap());
            let out = PathBuf::from(env::var_os("RH658_DIAG_OUT").unwrap());
            assert!(!out.exists());
            let v: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            let request: ModelRequest = serde_json::from_value(v.clone()).unwrap();
            assert_eq!(serde_json::to_value(&request).unwrap(), v);
            assert_eq!(request.max_tokens, Some(1024));
            assert!(matches!(&request.output_format, ModelOutputFormat::JsonSchema { name, .. } if name=="reasoning_candidate"));
            if env::var("RH658_DIAG_MODE").as_deref()==Ok("offline") {
                assert!(env::var_os("GEMINI_API_KEY").is_none());
                fs::write(out,serde_json::to_vec(&serde_json::json!({"request":v,"offline":true})).unwrap()).unwrap();
                return
            }
            assert_eq!(env::var("RH658_DIAG_MODE").as_deref(),Ok("live"));
            assert_eq!(env::var("GITHUB_ACTIONS").as_deref(),Ok("true"));
            assert_eq!(env::var("GITHUB_REF_NAME").as_deref(),Ok("fix/658-engine076-target-completeness"));
            assert_eq!(env::var("GITHUB_RUN_ATTEMPT").as_deref(),Ok("1"));
            assert_eq!(env::var("RH658_DIAG_ADMITTED").as_deref(),Ok("1"));
            assert_eq!(env::var("REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS").as_deref(),Ok("30000"));
            assert!(env::var_os("REASON_GOOGLE_SHARED_PACER_PATH").is_some());
            assert!(env::var_os("REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH").is_some());
            let mut a=GoogleAdapter::from_env("gemini-3.5-flash-lite").expect("authorized CI credential");
            a.set_single_attempt(true);
            let result=match tokio::time::timeout(std::time::Duration::from_secs(360),a.generate(request)).await {
                Ok(Ok(r))=>serde_json::json!({"request":v,"response":r}),
                Ok(Err(e))=>serde_json::json!({"request":v,"error_kind":format!("{:?}",e.kind),"provider_attempts":e.provider_attempts}),
                Err(_)=>serde_json::json!({"request":v,"error_kind":"Timeout"}),
            };
            let mut file=fs::OpenOptions::new().write(true).create_new(true).open(out).unwrap();
            file.write_all(&serde_json::to_vec_pretty(&result).unwrap()).unwrap();
            file.sync_all().unwrap();
        }
    }
