"""Generate the same evaluation-only bridge for both Engine source trees."""
import hashlib
from pathlib import Path
import sys

SOURCE='2535a4697e6079344e38f2f626bd733764c2b98f50a6958fde1a75bc05e80951'

def make(root):
    path=root/'crates/reasoning-harness-cli/examples/engine074_reference_client_v2.rs';raw=path.read_bytes();assert hashlib.sha256(raw).hexdigest()==SOURCE
    s=raw.decode().replace('    ModelAdapter, ModelOutputFormat,','    ModelOutputFormat,').replace('use reasoning_harness_providers::GoogleAdapter;\n','').replace('    fs::OpenOptions,\n','').replace('    io::{self, Read, Write},','    io::{self, Write},').replace('const MODEL: &str = "gemini-3.5-flash-lite";\n','').replace('    live: Option<GoogleAdapter>,\n    scripted_translation: Option<String>,','    model: String,')
    a=s.index('    fn journal(');b=s.index('    async fn stage(',a);s=s[:a]+s[b:]
    a=s.index('        if self.live.is_some() && index < 2');b=s.index('        self.records.push(',a);s=s[:a]+s[b:]
    a=s.index('        self.journal("dispatch", index)?;');b=s.index('        let (Some(input)',a)
    s=s[:a]+'''        let started = Instant::now();
        println!("{}", json!({"event":"request","record":self.records[index]}));
        io::stdout().flush().map_err(|_| "bridge_flush")?;
        let mut line = String::new();
        io::stdin().read_line(&mut line).map_err(|_| "bridge_read")?;
        let response: ModelResponse = serde_json::from_str(&line).map_err(|_| "provider_or_bridge_failure")?;
        self.records[index]["response"] = json!(response);
        self.records[index]["elapsed_ms"] = json!(started.elapsed().as_millis());
'''+s[b:]
    s=s.replace('response.model != MODEL','response.model != self.model')
    a=s.index('    let args = env::args()');b=s.index('    let started = Instant::now();\n    let result',a)
    s=s[:a]+'''    let args = env::args().skip(1).collect::<Vec<_>>();
    if args.len()!=1 || !matches!(args[0].as_str(), "gemini-3.5-flash-lite" | "openai/gpt-oss-120b") {
        return ExitCode::FAILURE;
    }
    let mut input=String::new();
    if io::stdin().read_line(&mut input).is_err() || input.len()>64000 {return ExitCode::FAILURE;}
    let Ok(case)=serde_json::from_str::<Case>(&input) else {return ExitCode::FAILURE;};
    let mut client=Client {model:args[0].clone(),records:vec![],total_tokens:0,output_tokens:0};
    let mode="paired_bridge";
'''+s[b:]
    out=root/'crates/reasoning-harness-cli/examples/engine080_paired_bridge.rs';out.write_text(s)

if __name__=='__main__':make(Path(sys.argv[1]))
