//! Runs Claude Code headless (`claude -p --output-format stream-json`) and turns
//! its event stream into a few simple events for the UI.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex, mpsc};

use serde_json::Value;

pub enum Ev {
    Session(String),
    Text(String),
    ToolUse { id: String, name: String, summary: String },
    ToolResult { id: String, text: String, is_error: bool },
    Done { cost: Option<f64>, error: Option<String> },
}

pub struct Running {
    pub rx: mpsc::Receiver<Ev>,
    child: Arc<Mutex<Child>>,
}

impl Running {
    pub fn stop(&self) {
        let _ = self.child.lock().unwrap().kill();
    }
}

pub struct Opts<'a> {
    pub cwd: &'a Path,
    pub prompt: &'a str,
    pub session: Option<&'a str>,
    pub model: &'a str,
    pub mode: &'a str,
    /// One-off run that is not saved as a resumable session.
    pub ephemeral: bool,
    /// Extra environment, e.g. the profile's commit identity.
    pub env: Vec<(String, String)>,
}

pub fn start(o: Opts, repaint: impl Fn() + Send + 'static) -> Result<Running, String> {
    let mut cmd = crate::platform::command(binary());
    cmd.current_dir(o.cwd)
        .args(["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"])
        .args(["--permission-mode", o.mode, "--permission-prompts", "none"])
        .env_remove("CLAUDECODE") // allow launching the app from inside a Claude Code shell
        .envs(o.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(s) = o.session {
        cmd.args(["--resume", s]);
    }
    if !o.model.is_empty() {
        cmd.args(["--model", o.model]);
    }
    if o.ephemeral {
        cmd.arg("--no-session-persistence");
    }

    let mut child = cmd.spawn().map_err(|e| format!("could not start claude: {e}"))?;
    // Prompt goes over stdin: no argument-length limits, no flag parsing of the text.
    let mut stdin = child.stdin.take().unwrap();
    let prompt = o.prompt.to_string();
    std::thread::spawn(move || {
        let _ = stdin.write_all(prompt.as_bytes());
    });
    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let stderr_thread = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });

    let child = Arc::new(Mutex::new(child));
    let (tx, rx) = mpsc::channel();
    let ch = child.clone();
    std::thread::spawn(move || {
        let mut done = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            for ev in parse(&v) {
                done |= matches!(ev, Ev::Done { .. });
                let _ = tx.send(ev);
            }
            repaint();
        }
        let status = ch.lock().unwrap().wait();
        if !done {
            let err = stderr_thread.join().unwrap_or_default();
            let msg = match status {
                Ok(s) if s.success() => "Claude exited without a result".to_string(),
                Ok(s) => format!("Claude exited ({s})"),
                Err(e) => e.to_string(),
            };
            let error = if err.trim().is_empty() { msg } else { format!("{msg}: {}", err.trim()) };
            let _ = tx.send(Ev::Done { cost: None, error: Some(error) });
            repaint();
        }
    });
    Ok(Running { rx, child })
}

fn parse(v: &Value) -> Vec<Ev> {
    let s = |x: &Value| x.as_str().unwrap_or_default().to_string();
    let blocks = |m: &Value| m["message"]["content"].as_array().cloned().unwrap_or_default();
    let mut out = vec![];
    match v["type"].as_str() {
        Some("system") if v["subtype"] == "init" => out.push(Ev::Session(s(&v["session_id"]))),
        // Text arrives as deltas; skip subagent output so only the main thread shows.
        Some("stream_event") if v["parent_tool_use_id"].is_null() => {
            let e = &v["event"];
            if e["type"] == "content_block_delta" && e["delta"]["type"] == "text_delta" {
                out.push(Ev::Text(s(&e["delta"]["text"])));
            }
        }
        Some("assistant") if v["parent_tool_use_id"].is_null() => {
            for b in blocks(v).iter().filter(|b| b["type"] == "tool_use") {
                out.push(Ev::ToolUse { id: s(&b["id"]), name: s(&b["name"]), summary: summarize(&b["input"]) });
            }
        }
        Some("user") => {
            for b in blocks(v).iter().filter(|b| b["type"] == "tool_result") {
                out.push(Ev::ToolResult {
                    id: s(&b["tool_use_id"]),
                    text: result_text(&b["content"]),
                    is_error: b["is_error"].as_bool().unwrap_or(false),
                });
            }
        }
        Some("result") => {
            let error = v["is_error"].as_bool().unwrap_or(false).then(|| {
                v["result"].as_str().map(String::from).unwrap_or_else(|| s(&v["subtype"]))
            });
            out.push(Ev::Done { cost: v["total_cost_usd"].as_f64(), error });
        }
        _ => {}
    }
    out
}

fn summarize(input: &Value) -> String {
    let keys = ["file_path", "command", "pattern", "path", "url", "query", "description", "prompt"];
    let text = keys.iter().find_map(|k| input[*k].as_str()).unwrap_or_default();
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() > 90 { format!("{}…", line.chars().take(90).collect::<String>()) } else { line.to_string() }
}

fn result_text(content: &Value) -> String {
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    if text.len() > 4000 {
        let mut end = 4000;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}\n… (truncated)", &text[..end])
    } else {
        text
    }
}

/// Who `claude` is signed in as with this environment (e.g. a profile's CLAUDE_CONFIG_DIR).
/// Ok(None) means not signed in.
pub fn auth_status(env: &[(String, String)]) -> Result<Option<String>, String> {
    let out = crate::platform::command(binary())
        .args(["auth", "status", "--json"])
        .env_remove("CLAUDECODE")
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not start claude: {e}"))?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "Unexpected output from claude auth status".to_string())?;
    if !v["loggedIn"].as_bool().unwrap_or(false) {
        return Ok(None);
    }
    let who = ["email", "orgName", "authMethod"].iter().find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()));
    Ok(Some(who.unwrap_or("signed in").to_string()))
}

/// Opens a terminal on `claude auth login` for the given config folder (login is interactive).
pub fn sign_in(config_dir: Option<&str>) -> Result<(), String> {
    let env: Vec<(&str, &str)> = config_dir.map(|d| ("CLAUDE_CONFIG_DIR", d)).into_iter().collect();
    crate::platform::run_in_terminal(binary().as_os_str(), &["auth", "login"], &env)
}

/// GUI apps started from Finder / the Start menu don't get the shell PATH, so look in the usual places too.
fn binary() -> PathBuf {
    if let Some(p) = std::env::var_os("CLAUDE_BIN") {
        return p.into();
    }
    let home = crate::platform::home();
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let mut candidates: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).flat_map(|d| names.iter().map(move |n| d.join(n))).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        candidates.push(home.join(".local").join("bin").join("claude.exe"));
        if let Some(appdata) = std::env::var_os("APPDATA") {
            candidates.push(PathBuf::from(appdata).join("npm").join("claude.cmd"));
        }
    } else {
        candidates.extend([
            home.join(".local/bin/claude"),
            home.join(".claude/local/claude"),
            "/opt/homebrew/bin/claude".into(),
            "/usr/local/bin/claude".into(),
            "/usr/bin/claude".into(),
        ]);
    }
    candidates.into_iter().find(|p| p.is_file()).unwrap_or_else(|| "claude".into())
}
