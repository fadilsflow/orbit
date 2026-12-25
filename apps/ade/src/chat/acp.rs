use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Component, Path, PathBuf},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde_json::{Value, json};

use super::provider::ChatLaunch;

const CONTROL_TIMEOUT: Duration = Duration::from_secs(25);
const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
const STDERR_BYTES: usize = 8 * 1024;

pub enum ChatEvent {
    Ready {
        session_id: String,
        response: Value,
    },
    Update(Value),
    Permission {
        request_id: Value,
        params: Value,
    },
    PermissionResolved,
    ConfigApplied {
        config_id: String,
        value: Value,
        response: Value,
    },
    ModeApplied {
        mode: String,
        response: Value,
    },
    PromptFinished {
        stop_reason: Option<String>,
        error: Option<String>,
    },
    Error {
        message: String,
    },
    Closed {
        error: Option<String>,
    },
}

impl ChatEvent {
    pub fn is_structural(&self) -> bool {
        !matches!(self, Self::Update(_))
    }
}

pub enum ChatCommand {
    Prompt(String),
    Cancel,
    RespondPermission {
        request_id: Value,
        option_id: Option<String>,
    },
    SetConfigOption {
        config_id: String,
        value: String,
    },
    SetMode {
        mode_id: String,
    },
    Shutdown,
}

pub struct Handle {
    pub commands: Sender<ChatCommand>,
    pub events: Receiver<ChatEvent>,
    pub thread: JoinHandle<()>,
}

impl Handle {
    pub fn shutdown(self) {
        let _ = self.commands.send(ChatCommand::Shutdown);
        drop(self.commands);
        drop(self.events);
        let _ = self.thread.join();
    }
}

enum Loop {
    Incoming(Incoming),
    Command(ChatCommand),
    CommandsClosed,
}

enum Incoming {
    Message(Value),
    Malformed(String),
    Closed,
}

struct Writer {
    out: ChildStdin,
}

impl Writer {
    fn request(&mut self, next_id: &mut u64, method: &str, params: Value) -> Result<u64> {
        let id = *next_id;
        *next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        Ok(id)
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    fn respond_result(&mut self, id: &Value, result: Value) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    fn respond_error(&mut self, id: &Value, code: i64, message: &str) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}))
    }

    fn send(&mut self, value: &Value) -> Result<()> {
        let mut line = serde_json::to_vec(value)?;
        line.push(b'\n');
        self.out.write_all(&line)?;
        self.out.flush()?;
        Ok(())
    }
}

enum Pending {
    Initialize {
        started: Instant,
    },
    SessionNew {
        started: Instant,
    },
    SessionLoad {
        session_id: String,
        started: Instant,
    },
    Prompt,
    SetConfig {
        config_id: String,
        value: String,
    },
    SetMode {
        mode_id: String,
    },
}

impl Pending {
    fn label(&self) -> &'static str {
        match self {
            Self::Initialize { .. } => "initialize",
            Self::SessionNew { .. } => "session/new",
            Self::SessionLoad { .. } => "session/load",
            Self::Prompt => "session/prompt",
            Self::SetConfig { .. } => "session/set_config_option",
            Self::SetMode { .. } => "session/set_mode",
        }
    }

    fn started(&self) -> Option<Instant> {
        match self {
            Self::Initialize { started }
            | Self::SessionNew { started }
            | Self::SessionLoad { started, .. } => Some(*started),
            Self::Prompt | Self::SetConfig { .. } | Self::SetMode { .. } => None,
        }
    }
}

struct State {
    next_id: u64,
    pending: HashMap<u64, Pending>,
    session_id: Option<String>,
    ready: bool,
    open_permissions: Vec<Value>,
    resume: Option<String>,
    cancel_deadline: Option<Instant>,
}

impl State {
    fn new(resume: Option<String>) -> Self {
        Self {
            next_id: 1,
            pending: HashMap::new(),
            session_id: None,
            ready: false,
            open_permissions: Vec::new(),
            resume,
            cancel_deadline: None,
        }
    }
}

pub fn spawn(launch: ChatLaunch, resume: Option<String>) -> Result<Handle> {
    let mut command = Command::new(&launch.program);
    command
        .current_dir(&launch.cwd)
        .args(&launch.args)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in crate::agent::environment() {
        command.env(key, value);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("Could not start {}", launch.program.display()))?;
    let stdin = child
        .stdin
        .take()
        .context("Agent input pipe is unavailable")?;
    let stdout = child
        .stdout
        .take()
        .context("Agent output pipe is unavailable")?;
    let stderr = child
        .stderr
        .take()
        .context("Agent error pipe is unavailable")?;
    let stderr_tail = spawn_stderr(stderr);
    let root = launch.cwd.canonicalize().unwrap_or(launch.cwd);
    let (loop_tx, loop_rx) = mpsc::channel::<Loop>();
    let (command_tx, command_rx) = mpsc::channel::<ChatCommand>();
    let (event_tx, event_rx) = mpsc::channel::<ChatEvent>();
    spawn_stdout(stdout, loop_tx.clone());
    let relay_tx = loop_tx.clone();
    let _ = thread::Builder::new()
        .name("Orbit ACP commands".into())
        .spawn(move || {
            for command in command_rx {
                if relay_tx.send(Loop::Command(command)).is_err() {
                    return;
                }
            }
            let _ = relay_tx.send(Loop::CommandsClosed);
        });
    let thread = thread::Builder::new()
        .name("Orbit ACP driver".into())
        .spawn(move || {
            let outcome = run(
                child,
                stdin,
                loop_rx,
                &event_tx,
                &root,
                resume,
                &stderr_tail,
            );
            let _ = event_tx.send(ChatEvent::Closed {
                error: outcome.err().map(|error| format!("{error:#}")),
            });
        })?;
    Ok(Handle {
        commands: command_tx,
        events: event_rx,
        thread,
    })
}

fn spawn_stdout(stdout: ChildStdout, loop_tx: Sender<Loop>) {
    let _ = thread::Builder::new()
        .name("Orbit ACP reader".into())
        .spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let message = match serde_json::from_str::<Value>(trimmed) {
                            Ok(value) => Loop::Incoming(Incoming::Message(value)),
                            Err(_) => Loop::Incoming(Incoming::Malformed(
                                trimmed.chars().take(160).collect(),
                            )),
                        };
                        if loop_tx.send(message).is_err() {
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = loop_tx.send(Loop::Incoming(Incoming::Closed));
        });
}

fn spawn_stderr(mut stderr: ChildStderr) -> Arc<Mutex<String>> {
    let tail = Arc::new(Mutex::new(String::new()));
    let shared = tail.clone();
    let _ = thread::Builder::new()
        .name("Orbit ACP stderr".into())
        .spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                match stderr.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(count) => {
                        let text = String::from_utf8_lossy(&buffer[..count]);
                        if let Ok(mut tail) = shared.lock() {
                            tail.push_str(&text);
                            if tail.len() > STDERR_BYTES {
                                let excess = tail.len() - STDERR_BYTES;
                                let cut = tail.floor_char_boundary(excess);
                                tail.drain(..cut);
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    tail
}

fn run(
    mut child: Child,
    stdin: ChildStdin,
    messages: Receiver<Loop>,
    events: &Sender<ChatEvent>,
    root: &Path,
    resume: Option<String>,
    stderr: &Arc<Mutex<String>>,
) -> Result<()> {
    let mut writer = Writer { out: stdin };
    let result = drive(
        &mut child,
        &mut writer,
        messages,
        events,
        root,
        resume,
        stderr,
    );
    let _ = writer.out.flush();
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn drive(
    child: &mut Child,
    writer: &mut Writer,
    messages: Receiver<Loop>,
    events: &Sender<ChatEvent>,
    root: &Path,
    resume: Option<String>,
    stderr_tail: &Arc<Mutex<String>>,
) -> Result<()> {
    let mut state = State::new(resume);
    let id = writer.request(
        &mut state.next_id,
        "initialize",
        json!({
            "protocolVersion": 1,
            "clientCapabilities": {
                "fs": {"readTextFile": true, "writeTextFile": true},
                "terminal": false
            }
        }),
    )?;
    state.pending.insert(
        id,
        Pending::Initialize {
            started: Instant::now(),
        },
    );
    loop {
        match messages.recv_timeout(Duration::from_millis(100)) {
            Ok(Loop::Command(ChatCommand::Shutdown)) | Ok(Loop::CommandsClosed) => return Ok(()),
            Ok(Loop::Command(command)) => {
                handle_command(command, &mut state, writer, events)?;
            }
            Ok(Loop::Incoming(Incoming::Message(value))) => {
                handle_message(value, &mut state, writer, events, root, stderr_tail)?;
            }
            Ok(Loop::Incoming(Incoming::Malformed(line))) => {
                let _ = events.send(ChatEvent::Error {
                    message: format!("Ignored unrecognized agent output: {line}"),
                });
            }
            Ok(Loop::Incoming(Incoming::Closed)) => {
                return Err(disconnect_error(child, stderr_tail));
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(pending) = state.pending.values().find(|pending| {
                    pending
                        .started()
                        .is_some_and(|started| started.elapsed() > CONTROL_TIMEOUT)
                }) {
                    bail!(
                        "Timed out waiting for {} from the agent{}",
                        pending.label(),
                        stderr_suffix(stderr_tail)
                    );
                }
                if state
                    .cancel_deadline
                    .is_some_and(|deadline| Instant::now() >= deadline)
                {
                    state.cancel_deadline = None;
                    if let Some((id, _)) = state
                        .pending
                        .iter()
                        .find(|(_, pending)| matches!(pending, Pending::Prompt))
                        .map(|(id, pending)| (*id, pending.label()))
                    {
                        state.pending.remove(&id);
                        cancel_permissions(&mut state, writer, events)?;
                        let _ = events.send(ChatEvent::PromptFinished {
                            stop_reason: Some("cancelled".into()),
                            error: None,
                        });
                    }
                }
                if let Ok(Some(status)) = child.try_wait() {
                    bail!("Agent exited with {status}{}", stderr_suffix(stderr_tail));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

fn handle_command(
    command: ChatCommand,
    state: &mut State,
    writer: &mut Writer,
    events: &Sender<ChatEvent>,
) -> Result<()> {
    match command {
        ChatCommand::Shutdown => {}
        ChatCommand::Cancel => {
            if let Some(session) = &state.session_id {
                writer.notify("session/cancel", json!({"sessionId": session}))?;
            }
            if state
                .pending
                .values()
                .any(|pending| matches!(pending, Pending::Prompt))
            {
                state.cancel_deadline = Some(Instant::now() + Duration::from_secs(6));
            }
            cancel_permissions(state, writer, events)?;
        }
        ChatCommand::Prompt(text) => {
            let Some(session) = state.session_id.clone() else {
                let _ = events.send(ChatEvent::Error {
                    message: "The chat agent is not connected yet".into(),
                });
                return Ok(());
            };
            if state
                .pending
                .values()
                .any(|pending| matches!(pending, Pending::Prompt))
            {
                let _ = events.send(ChatEvent::Error {
                    message: "The agent is still working on the previous prompt".into(),
                });
                return Ok(());
            }
            let id = writer.request(
                &mut state.next_id,
                "session/prompt",
                json!({
                    "sessionId": session,
                    "prompt": [{"type": "text", "text": text}]
                }),
            )?;
            state.pending.insert(id, Pending::Prompt);
            state.cancel_deadline = None;
        }
        ChatCommand::RespondPermission {
            request_id,
            option_id,
        } => {
            let key = canonical(&request_id);
            let Some(position) = state
                .open_permissions
                .iter()
                .position(|id| canonical(id) == key)
            else {
                return Ok(());
            };
            let result = match option_id {
                Some(option) => json!({"outcome": {"outcome": "selected", "optionId": option}}),
                None => json!({"outcome": {"outcome": "cancelled"}}),
            };
            writer.respond_result(&request_id, result)?;
            state.open_permissions.remove(position);
            let _ = events.send(ChatEvent::PermissionResolved);
        }
        ChatCommand::SetConfigOption { config_id, value } => {
            let Some(session) = state.session_id.clone() else {
                let _ = events.send(ChatEvent::Error {
                    message: "The chat agent is not connected yet".into(),
                });
                return Ok(());
            };
            let id = writer.request(
                &mut state.next_id,
                "session/set_config_option",
                json!({"sessionId": session, "configId": config_id, "value": value}),
            )?;
            state
                .pending
                .insert(id, Pending::SetConfig { config_id, value });
        }
        ChatCommand::SetMode { mode_id } => {
            let Some(session) = state.session_id.clone() else {
                let _ = events.send(ChatEvent::Error {
                    message: "The chat agent is not connected yet".into(),
                });
                return Ok(());
            };
            let id = writer.request(
                &mut state.next_id,
                "session/set_mode",
                json!({"sessionId": session, "modeId": mode_id}),
            )?;
            state.pending.insert(id, Pending::SetMode { mode_id });
        }
    }
    Ok(())
}

fn handle_message(
    value: Value,
    state: &mut State,
    writer: &mut Writer,
    events: &Sender<ChatEvent>,
    root: &Path,
    stderr_tail: &Arc<Mutex<String>>,
) -> Result<()> {
    let method = value.get("method").and_then(Value::as_str);
    let id = value.get("id");
    if method.is_none() {
        let Some(numeric) = id.and_then(Value::as_u64) else {
            return Ok(());
        };
        let Some(pending) = state.pending.remove(&numeric) else {
            return Ok(());
        };
        if let Some(error) = value.get("error") {
            let message = rpc_error(error);
            match pending {
                Pending::Initialize { .. } => {
                    bail!(
                        "Agent initialization failed: {message}{}",
                        stderr_suffix(stderr_tail)
                    )
                }
                Pending::SessionNew { .. } => {
                    bail!(
                        "Could not start a chat session: {message}{}",
                        stderr_suffix(stderr_tail)
                    )
                }
                Pending::SessionLoad { .. } => {
                    bail!(
                        "Could not resume this chat: {message}{}",
                        stderr_suffix(stderr_tail)
                    )
                }
                Pending::Prompt => {
                    state.cancel_deadline = None;
                    cancel_permissions(state, writer, events)?;
                    let _ = events.send(ChatEvent::PromptFinished {
                        stop_reason: None,
                        error: Some(message),
                    });
                }
                Pending::SetConfig { config_id, .. } => {
                    let _ = events.send(ChatEvent::Error {
                        message: format!("Could not update {config_id}: {message}"),
                    });
                }
                Pending::SetMode { .. } => {
                    let _ = events.send(ChatEvent::Error {
                        message: format!("Could not switch mode: {message}"),
                    });
                }
            }
            return Ok(());
        }
        let result = value.get("result").cloned().unwrap_or(Value::Null);
        match pending {
            Pending::Initialize { .. } => {
                let load_supported = result
                    .pointer("/agentCapabilities/loadSession")
                    .or_else(|| result.pointer("/agentCapabilities/load_session"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if state.resume.is_some() && !load_supported {
                    bail!(
                        "This agent does not support exact session resume{}",
                        stderr_suffix(stderr_tail)
                    );
                }
                let cwd = root
                    .to_str()
                    .context("The project path is not UTF-8")?
                    .to_owned();
                let (method, params, pending) = match state.resume.clone() {
                    Some(session_id) => (
                        "session/load",
                        json!({"sessionId": session_id, "cwd": cwd, "mcpServers": []}),
                        Pending::SessionLoad {
                            session_id,
                            started: Instant::now(),
                        },
                    ),
                    None => (
                        "session/new",
                        json!({"cwd": cwd, "mcpServers": []}),
                        Pending::SessionNew {
                            started: Instant::now(),
                        },
                    ),
                };
                let id = writer.request(&mut state.next_id, method, params)?;
                state.pending.insert(id, pending);
            }
            Pending::SessionNew { .. } => {
                let Some(session_id) = result
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                else {
                    bail!("The agent did not return a session identifier");
                };
                state.session_id = Some(session_id.clone());
                state.ready = true;
                let _ = events.send(ChatEvent::Ready {
                    session_id,
                    response: result,
                });
            }
            Pending::SessionLoad { session_id, .. } => {
                let session = result
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or(session_id);
                state.session_id = Some(session.clone());
                state.ready = true;
                let _ = events.send(ChatEvent::Ready {
                    session_id: session,
                    response: result,
                });
            }
            Pending::Prompt => {
                let stop_reason = result
                    .get("stopReason")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                state.cancel_deadline = None;
                cancel_permissions(state, writer, events)?;
                let _ = events.send(ChatEvent::PromptFinished {
                    stop_reason,
                    error: None,
                });
            }
            Pending::SetConfig { config_id, value } => {
                let _ = events.send(ChatEvent::ConfigApplied {
                    config_id,
                    value: Value::String(value),
                    response: result,
                });
            }
            Pending::SetMode { mode_id } => {
                let _ = events.send(ChatEvent::ModeApplied {
                    mode: mode_id,
                    response: result,
                });
            }
        }
        return Ok(());
    }
    let method = method.unwrap_or_default();
    if id.is_some() {
        let request_id = id.cloned().unwrap_or(Value::Null);
        let params = value.get("params").cloned().unwrap_or(Value::Null);
        match method {
            "session/request_permission" => {
                state.open_permissions.push(request_id.clone());
                let _ = events.send(ChatEvent::Permission { request_id, params });
            }
            "fs/read_text_file" => match read_text_file(&params, root, state.session_id.as_deref())
            {
                Ok(result) => writer.respond_result(&request_id, result)?,
                Err(error) => writer.respond_error(&request_id, -32602, &format!("{error:#}"))?,
            },
            "fs/write_text_file" => {
                match write_text_file(&params, root, state.session_id.as_deref()) {
                    Ok(result) => writer.respond_result(&request_id, result)?,
                    Err(error) => {
                        writer.respond_error(&request_id, -32602, &format!("{error:#}"))?
                    }
                }
            }
            _ => writer.respond_error(
                &request_id,
                -32601,
                &format!("Method is not supported: {method}"),
            )?,
        }
        return Ok(());
    }
    if method == "session/update" && state.ready {
        let Some(params) = value.get("params") else {
            return Ok(());
        };
        let session = params.get("sessionId").and_then(Value::as_str);
        if session.is_some() && session != state.session_id.as_deref() {
            return Ok(());
        }
        if let Some(update) = params.get("update").cloned() {
            let _ = events.send(ChatEvent::Update(update));
        }
    }
    Ok(())
}

fn cancel_permissions(
    state: &mut State,
    writer: &mut Writer,
    events: &Sender<ChatEvent>,
) -> Result<()> {
    for request_id in std::mem::take(&mut state.open_permissions) {
        writer.respond_result(&request_id, json!({"outcome": {"outcome": "cancelled"}}))?;
        let _ = events.send(ChatEvent::PermissionResolved);
    }
    Ok(())
}

fn read_text_file(params: &Value, root: &Path, session: Option<&str>) -> Result<Value> {
    check_session(params, session)?;
    let requested = params
        .get("path")
        .and_then(Value::as_str)
        .context("path is required")?;
    let path = scoped_path(requested, root)?;
    let metadata = fs::metadata(&path)?;
    ensure!(metadata.is_file(), "path must be a regular file");
    ensure!(
        metadata.len() <= MAX_FILE_BYTES as u64,
        "The file is larger than the 8 MiB reading limit"
    );
    let content = fs::read_to_string(&path).context("The file is not readable UTF-8 text")?;
    if params.get("line").is_none() && params.get("limit").is_none() {
        return Ok(json!({"content": content}));
    }
    let start = params
        .get("line")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .saturating_sub(1) as usize;
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| v as usize);
    let selected: String = match limit {
        Some(limit) => content
            .split_inclusive('\n')
            .skip(start)
            .take(limit)
            .collect(),
        None => content.split_inclusive('\n').skip(start).collect(),
    };
    Ok(json!({"content": selected}))
}

fn write_text_file(params: &Value, root: &Path, session: Option<&str>) -> Result<Value> {
    check_session(params, session)?;
    let requested = params
        .get("path")
        .and_then(Value::as_str)
        .context("path is required")?;
    let content = params
        .get("content")
        .and_then(Value::as_str)
        .context("content is required")?;
    ensure!(
        content.len() <= MAX_FILE_BYTES,
        "The file exceeds the 8 MiB writing limit"
    );
    let path = scoped_path(requested, root)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, content)?;
    Ok(Value::Object(Default::default()))
}

fn check_session(params: &Value, session: Option<&str>) -> Result<()> {
    let requested = params.get("sessionId").and_then(Value::as_str);
    if let (Some(requested), Some(current)) = (requested, session) {
        ensure!(requested == current, "Session does not match this chat");
    }
    Ok(())
}

fn scoped_path(requested: &str, root: &Path) -> Result<PathBuf> {
    ensure!(requested.len() <= 4096, "path is too long");
    let candidate = Path::new(requested);
    ensure!(candidate.is_absolute(), "path must be absolute");
    ensure!(
        !candidate
            .components()
            .any(|component| matches!(component, Component::ParentDir)),
        "path must not contain .."
    );
    let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut ancestor = candidate;
    while !ancestor.exists() {
        ancestor = ancestor.parent().context("path has no existing parent")?;
    }
    let canonical = ancestor.canonicalize()?;
    ensure!(
        canonical.starts_with(&canonical_root),
        "path is outside the selected project"
    );
    if candidate.exists() {
        let canonical = candidate.canonicalize()?;
        ensure!(
            canonical.starts_with(&canonical_root),
            "path is outside the selected project"
        );
    }
    Ok(candidate.to_path_buf())
}

fn disconnect_error(child: &mut Child, stderr: &Arc<Mutex<String>>) -> anyhow::Error {
    let status = child.try_wait().ok().flatten();
    let detail = match status {
        Some(status) => format!("Agent process disconnected ({status})"),
        None => "Agent process closed its protocol stream".into(),
    };
    anyhow!("{detail}{}", stderr_suffix(stderr))
}

fn stderr_suffix(stderr: &Arc<Mutex<String>>) -> String {
    let Ok(tail) = stderr.lock() else {
        return String::new();
    };
    let trimmed = tail.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!(" · {trimmed}")
    }
}

fn rpc_error(error: &Value) -> String {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("Unknown agent error");
    match error.get("data") {
        Some(Value::Null) | None => message.to_owned(),
        Some(data) => format!("{message} ({data})"),
    }
}

fn canonical(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}
