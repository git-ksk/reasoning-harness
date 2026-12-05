    // Only inside the evaluation fixture. The outer original guard still
    // accounts for both logical stages, including the historical response.
    // The inner adapter receives at most ONE actual assessment request.
    struct ResumePrefixAdapter {
        inner: Box<dyn ModelAdapter>,
        prefix: serde_json::Value,
        assessment: serde_json::Value,
        rehearsal: Option<reasoning_harness_core::ModelResponse>,
        replay_log: PathBuf,
        stage: std::sync::atomic::AtomicUsize,
    }
    impl ModelAdapter for ResumePrefixAdapter {
        fn generate<'a>(&'a self, request: ModelRequest) -> std::pin::Pin<Box<dyn std::future::Future<Output=Result<reasoning_harness_core::ModelResponse,ModelError>>+Send+'a>> {
            Box::pin(async move {
                use std::sync::atomic::Ordering;
                let value=serde_json::to_value(&request).map_err(|_|gate_error())?;
                let position=self.stage.fetch_add(1,Ordering::SeqCst);
                match position {
                    0 if native_stage(&request)==Some("candidate") && value==self.prefix["request"] => {
                        let response:reasoning_harness_core::ModelResponse=serde_json::from_value(self.prefix["response"].clone()).map_err(|_|gate_error())?;
                        append_record(&self.replay_log,&serde_json::json!({"event":"replay","record":self.prefix}))?;
                        Ok(response)
                    }
                    1 if native_stage(&request)==Some("assessment") && value==self.assessment => {
                        match &self.rehearsal {
                            Some(response)=>Ok(response.clone()),
                            None=>self.inner.generate(request).await,
                        }
                    }
                    _ => {self.stage.store(usize::MAX/2,Ordering::SeqCst);Err(gate_error())}
                }
            })
        }
    }
    fn wrap_resume_prefix(inner: Box<dyn ModelAdapter>, c: &serde_json::Value, mode: &str, first: &serde_json::Value) -> Box<dyn ModelAdapter> {
        let Some(path)=std::env::var_os("RH658_RESUME_PIN") else {return inner;};
        assert_eq!(c["id"],"B03");
        assert_eq!(c["max_model_calls"],2);
        let pin:serde_json::Value=serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(pin["prefix"]["stage"],"candidate");
        assert_eq!(&pin["prefix"]["request"],first);
        assert_eq!(native_stage(&serde_json::from_value(pin["assessment"].clone()).unwrap()),Some("assessment"));
        let rehearsal=match mode {
            "offline"=>Some(serde_json::from_value(pin["rehearsal_response"].clone()).unwrap()),
            "live"=>{assert!(pin.get("rehearsal_response").is_none());None},
            _=>panic!("unsupported resume mode"),
        };
        let replay_log=PathBuf::from(std::env::var_os("RH658_RESUME_LOG").unwrap());
        assert!(!replay_log.exists());
        Box::new(ResumePrefixAdapter{inner,prefix:pin["prefix"].clone(),assessment:pin["assessment"].clone(),
            rehearsal,replay_log,stage:std::sync::atomic::AtomicUsize::new(0)})
    }
