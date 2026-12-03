//! Offline wire observation of the actual Google adapter, loopback only.
//! Never reads credentials or accepts an external endpoint.
use reasoning_harness_core::{ModelAdapter, ModelRequest};
use reasoning_harness_providers::GoogleAdapter;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

const MODEL: &str = "gemini-3.5-flash-lite";
const FIXTURE_KEY: &str = "offline-loopback-fixture";
const FAVORABLE: &str = r#"{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"}"#;
const UNFAVORABLE: &str = r#"{"binding_attributions":["not_attributable"],"support":"unsupported","disposition":"strengthened_or_unsupported"}"#;

#[tokio::main]
async fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let rows: Vec<Value> = serde_json::from_str(&input).unwrap();
    assert_eq!(rows.len(), 10);
    let mut output = Vec::new();
    for row in rows {
        let request: ModelRequest = serde_json::from_value(row["request"].clone()).unwrap();
        let fixture = if row["faithful"] == true {
            FAVORABLE
        } else {
            UNFAVORABLE
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, peer) = listener.accept().unwrap();
            assert!(peer.ip().is_loopback());
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(line.trim_end(), "POST /v1beta/interactions HTTP/1.1");
            let mut length = None;
            let mut key_seen = false;
            loop {
                line.clear();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
                let (name, value) = line.split_once(':').unwrap();
                match name.to_ascii_lowercase().as_str() {
                    "content-length" => {
                        assert!(length.is_none());
                        length = Some(value.trim().parse::<usize>().unwrap());
                    }
                    "x-goog-api-key" => {
                        assert!(!key_seen);
                        assert_eq!(value.trim(), FIXTURE_KEY);
                        key_seen = true;
                    }
                    _ => {}
                }
            }
            assert!(key_seen);
            let length = length.unwrap();
            assert!((1..=16000).contains(&length));
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let body = String::from_utf8(body).unwrap();
            let reply = json!({"model":MODEL,"status":"completed",
                "steps":[{"type":"model_output","content":[{"type":"text","text":fixture}]}],
                "usage":{"total_input_tokens":20,"total_output_tokens":10,"total_tokens":30}})
            .to_string();
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",reply.len(),reply).unwrap();
            body
        });
        let mut adapter =
            GoogleAdapter::with_base_url(FIXTURE_KEY, MODEL, &format!("http://{address}/v1beta/"))
                .unwrap();
        adapter.set_single_attempt(true);
        let response = tokio::time::timeout(Duration::from_secs(12), adapter.generate(request))
            .await
            .unwrap()
            .unwrap();
        let body = server.join().unwrap();
        assert_eq!(response.model, MODEL);
        assert_eq!(response.provider_attempts, 1);
        assert_eq!(response.finish_reason.as_deref(), Some("completed"));
        assert_eq!(response.text, fixture);
        assert_eq!(response.usage.total_tokens, Some(30));
        output.push(json!({"case_id":row["case_id"],"arm":row["arm"],
            "wire_body":body,"response":response}));
    }
    println!("{}", serde_json::to_string(&output).unwrap());
}
