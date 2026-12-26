//! `--ai`: a second opinion from a language model the user configured.
//!
//! The payload is anonymized, printed in full, and sent only after a yes. The request itself is
//! made by the system's `curl`, so whyslow contains no networking code at all.

use crate::act::confirm;
use crate::config::Ai;
use crate::report;
use crate::score::Diagnosis;
use crate::snapshot::unprintable;
use crate::style::{Color, Style, wrap};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

const PROMPT: &str = "You explain to a non-technical person why their computer is slow. You get a JSON report from a diagnostic tool. \
Answer in at most 150 words of plain text without markdown: the most likely root cause, how the causes are connected, and what to do first. \
Only use facts from the report. If the computer is not slow, say so.";

/// Expects an anonymized diagnosis.
pub fn payload(d: &Diagnosis, ai: &Ai) -> Value {
    let mut facts = report::json(d);
    if let Some(map) = facts.as_object_mut() {
        // The model does not need these, and less is better.
        map.retain(|k, _| !matches!(k.as_str(), "taken_at" | "whyslow" | "schema" | "verdict"));
    }
    for c in facts["causes"].as_array_mut().into_iter().flatten() {
        if let Some(c) = c.as_object_mut() {
            c.retain(|k, _| matches!(k.as_str(), "id" | "headline" | "severity" | "confidence" | "evidence"));
        }
    }
    json!({
        "model": ai.model,
        "messages": [{ "role": "system", "content": PROMPT }, { "role": "user", "content": facts.to_string() }],
    })
}

pub fn ask(d: &Diagnosis, ai: Option<&Ai>, st: &Style) -> Result<()> {
    let Some(ai) = ai else {
        bail!("--ai needs an [ai] section with a url and a model in your config file. `whyslow config` prints an example.");
    };
    ensure!(ai.url.starts_with("https://") || is_local(&ai.url), "the ai url must use https, unless it points to this computer");
    let key = match &ai.api_key_env {
        Some(name) => Some(std::env::var(name).with_context(|| format!("the environment variable {name} from your config is not set"))?),
        None => None,
    };
    let payload = payload(d, ai);
    println!("\n  {}", st.bold(Color::Cream, "This is everything that would be sent:"));
    println!("{}", serde_json::to_string_pretty(&payload)?);
    println!("\n  {} {}", st.dim("To:"), ai.url);
    if !confirm("Send it?", st) {
        println!("  {}", st.dim("Nothing was sent."));
        return Ok(());
    }
    // The answer comes from outside, so it must not control the terminal either.
    let answer = post(&ai.url, key.as_deref(), &payload)?.replace(|c| c != '\n' && unprintable(c), "");
    println!();
    for paragraph in answer.lines() {
        for l in wrap(paragraph, st.width - 4) {
            println!("  {l}");
        }
    }
    println!("\n  {}", st.dim(format!("Written by {}, not by whyslow. It can be wrong.", ai.model)));
    Ok(())
}

fn is_local(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host =
        if authority.starts_with('[') { authority.split(']').next().unwrap_or("") } else { authority.split(':').next().unwrap_or("") };
    !authority.contains('@') && matches!(host, "localhost" | "127.0.0.1" | "[::1")
}

fn post(url: &str, key: Option<&str>, payload: &Value) -> Result<String> {
    // The configuration goes through stdin, so the key never shows up in the process list.
    let mut config = format!(
        "url = {}\nheader = \"Content-Type: application/json\"\ndata-raw = {}\nmax-time = 90\nsilent\nshow-error\n",
        quote(url),
        quote(&payload.to_string())
    );
    if let Some(key) = key {
        ensure!(!key.contains(['\n', '\r']), "the API key contains a line break");
        config += &format!("header = {}\n", quote(&format!("Authorization: Bearer {key}")));
    }
    let mut curl = Command::new("curl")
        .args(["-q", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("--ai uses curl to send the request, and curl is not installed")?;
    curl.stdin.take().context("could not talk to curl")?.write_all(config.as_bytes())?;
    let out = curl.wait_with_output()?;
    ensure!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr).trim());
    let body: Value = serde_json::from_slice(&out.stdout).context("the ai endpoint did not answer with JSON")?;
    if let Some(text) = body["choices"][0]["message"]["content"].as_str() {
        return Ok(text.trim().to_string());
    }
    let error = body["error"]["message"].as_str().or(body["error"].as_str()).unwrap_or("no answer in the response");
    bail!("the ai endpoint said: {}", error.replace(unprintable, " "))
}

/// Quotes a value for a curl config file.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::{demo, share};
    use std::io::Read;

    #[test]
    fn plain_http_only_reaches_this_computer() {
        for ok in ["http://localhost:11434/v1", "http://127.0.0.1/x", "http://[::1]:80/x"] {
            assert!(is_local(ok), "{ok}");
        }
        for bad in ["http://localhost.evil.com/", "http://localhost@evil.com/", "http://10.0.0.1/", "ftp://localhost/"] {
            assert!(!is_local(bad), "{bad}");
        }
    }

    #[test]
    fn talks_to_an_openai_compatible_server() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let ai =
            Ai { url: format!("http://{}/v1/chat/completions", server.local_addr().unwrap()), model: "test".into(), api_key_env: None };
        let d = Diagnosis::new(share::anonymize(&demo::tired()), &Config::default());
        let sent = payload(&d, &ai);
        let expected = sent.clone();
        let thread = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let n = socket.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&request);
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse::<usize>().ok()).unwrap();
                if body.len() >= length {
                    assert!(head.contains("Authorization: Bearer se\"cret"));
                    assert_eq!(serde_json::from_str::<Value>(body).unwrap(), expected);
                    break;
                }
            }
            let answer = r#"{"choices":[{"message":{"content":" Close some tabs. "}}]}"#;
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
        });
        assert_eq!(post(&ai.url, Some("se\"cret"), &sent).unwrap(), "Close some tabs.");
        thread.join().unwrap();
    }
}
