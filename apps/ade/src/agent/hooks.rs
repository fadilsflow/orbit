//! Provider hooks reduce private input to a session identifier, short title and activity before
//! returning it to the owning PTY through a private local file.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::NamedTempFile;

const MAX_PAYLOAD: usize = 256 * 1024;
const CLAUDE: &[&str] = &[
    "UserPromptSubmit",
    "Stop",
    "PermissionRequest",
    "PostToolUse",
    "PostToolUseFailure",
    "SessionEnd",
];
const GUARD: &str = "ORBIT_NATIVE_AGENT_EVENTS";

static CONFIG_EDIT: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Event {
    pub provider: String,
    pub cwd: Option<PathBuf>,
    pub id: Option<String>,
    pub title: Option<String>,
    pub activity: Option<String>,
}

pub struct Events {
    file: NamedTempFile,
    offset: u64,
}

impl Events {
    pub fn prepare(
        root: &Path,
        command: &mut portable_pty::CommandBuilder,
        preset: &str,
    ) -> Result<(Self, Option<String>)> {
        let dir = root.join("agent-events");
        DirBuilder::new().mode(0o700).recursive(true).create(&dir)?;
        ensure!(
            dir.canonicalize()? == dir && fs::metadata(&dir)?.mode() & 0o077 == 0,
            "Agent hook storage is not private"
        );
        let file = tempfile::Builder::new()
            .prefix("events-")
            .tempfile_in(&dir)?;
        command.env(GUARD, file.path());
        let executable = std::env::current_exe()?.canonicalize()?;
        let mut notes = Vec::new();
        if preset == "claude"
            && !command
                .get_argv()
                .iter()
                .any(|arg| arg.to_string_lossy().split('=').next() == Some("--settings"))
        {
            let settings = json!({ "hooks": nested_hooks(&executable,"claude",CLAUDE) });
            command
                .get_argv_mut()
                .splice(1..1, ["--settings".into(), settings.to_string().into()]);
        }
        if matches!(preset, "antigravity" | "shell")
            && let Err(error) = install(&executable, "antigravity")
        {
            notes.push(format!("Antigravity hook setup: {error:#}"));
        }
        if preset == "shell"
            && let Err(error) = install(&executable, "claude")
        {
            notes.push(format!("Claude Code hook setup: {error:#}"));
        }
        Ok((
            Self { file, offset: 0 },
            (!notes.is_empty()).then(|| notes.join(" · ")),
        ))
    }

    pub fn read(&mut self) -> Result<Vec<Event>> {
        let file = self.file.as_file_mut();
        let limit = file.metadata()?.len();
        if limit <= self.offset {
            return Ok(Vec::new());
        }
        if limit > 8 * 1024 * 1024 {
            bail!("Agent hook event log exceeded its size limit");
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut bytes = Vec::new();
        file.take(64 * 1024).read_to_end(&mut bytes)?;
        let Some(end) = bytes.iter().rposition(|byte| *byte == b'\n') else {
            return Ok(Vec::new());
        };
        self.offset += end as u64 + 1;
        bytes[..end]
            .split(|byte| *byte == b'\n')
            .map(|line| serde_json::from_slice(line).context("Invalid agent hook event"))
            .collect()
    }
}

fn nested_hooks(executable: &Path, provider: &str, events: &[&str]) -> Value {
    let events = events
        .iter()
        .map(|event| {
            (
                (*event).into(),
                json!([{"hooks":[handler(executable,provider,event)]}]),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    Value::Object(events)
}

fn handler(executable: &Path, provider: &str, event: &str) -> Value {
    let executable = executable.to_string_lossy().replace('\'', "'\\''");
    json!({"type":"command","command":format!("'{executable}' --agent-hook {provider} {event}"),"timeout":5})
}

fn install(executable: &Path, provider: &str) -> Result<()> {
    if super::resolve(if provider == "claude" {
        "claude"
    } else {
        "agy"
    })
    .is_none()
    {
        return Ok(());
    }
    let _lock = CONFIG_EDIT
        .lock()
        .map_err(|_| anyhow::anyhow!("Provider hook setup lock failed"))?;
    let home =
        PathBuf::from(std::env::var_os("HOME").context("HOME is missing")?).canonicalize()?;
    let components: &[&str] = if provider == "claude" {
        &[".claude"]
    } else {
        &[".gemini", "config"]
    };
    let mut dir = home;
    for component in components {
        dir.push(component);
        match DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
        ensure!(
            dir.canonicalize()? == dir && dir.is_dir(),
            "Provider settings directory changed on disk"
        );
    }
    let path = dir.join(if provider == "claude" {
        "settings.json"
    } else {
        "hooks.json"
    });
    let existing = open_owned(&path);
    let (mut config, original) = match existing {
        Ok(mut file) => {
            let meta = file.metadata()?;
            ensure!(
                meta.len() <= MAX_PAYLOAD as u64 && meta.nlink() == 1,
                "Provider settings file exceeds its limit or has multiple links"
            );
            let mut bytes = Vec::new();
            Read::by_ref(&mut file)
                .take(MAX_PAYLOAD as u64 + 1)
                .read_to_end(&mut bytes)?;
            let data: Value =
                serde_json::from_slice(&bytes).context("Read provider hook configuration")?;
            (data, Some(meta))
        }
        Err(error)
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) =>
        {
            (json!({}), None)
        }
        Err(error) => return Err(error),
    };
    let object = config
        .as_object_mut()
        .context("Provider settings must be a JSON object")?;
    if object.get("disableAllHooks") == Some(&Value::Bool(true)) {
        return Ok(());
    }
    let changes = if provider == "claude" || object.contains_key("hooks") {
        let hooks = object
            .entry("hooks")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .context("Provider hooks must be an object")?;
        let events = if provider == "claude" {
            CLAUDE
        } else {
            &["UserPromptSubmit", "Stop"]
        };
        let mut changes = false;
        for event in events {
            let entries = hooks
                .entry(*event)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .context("Provider hook group must be an array")?;
            let entry = handler(executable, provider, event);
            let present = entries.iter().any(|group| {
                group["hooks"].as_array().is_some_and(|hooks| {
                    hooks.iter().any(|hook| hook["command"] == entry["command"])
                })
            });
            if !present {
                entries.push(json!({"hooks":[entry]}));
                changes = true;
            }
        }
        changes
    } else {
        let bundle = object
            .entry("orbit-prompt-title")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .context("Provider hook bundle must be an object")?;
        if bundle.get("enabled") == Some(&Value::Bool(false)) {
            return Ok(());
        }
        let mut changes = false;
        for event in ["PreInvocation", "PostInvocation", "Stop"] {
            let entries = bundle
                .entry(event)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .context("Provider hook list must be an array")?;
            let entry = handler(executable, provider, event);
            if !entries
                .iter()
                .any(|hook| hook["command"] == entry["command"])
            {
                entries.push(entry);
                changes = true;
            }
        }
        changes
    };
    if !changes {
        return Ok(());
    }
    let mut temporary = NamedTempFile::new_in(&dir)?;
    serde_json::to_writer_pretty(&mut temporary, &config)?;
    temporary.write_all(b"\n")?;
    temporary.as_file().sync_all()?;
    if let Some(before) = original {
        let after = fs::symlink_metadata(&path)?;
        ensure!(
            before.ino() == after.ino()
                && before.dev() == after.dev()
                && before.len() == after.len()
                && before.mtime() == after.mtime()
                && before.mtime_nsec() == after.mtime_nsec(),
            "Provider hooks changed during setup"
        );
        temporary.persist(&path)?;
    } else {
        temporary.persist_noclobber(&path)?;
    }
    Ok(())
}

pub(super) fn open_owned(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    // getuid has no arguments and returns the user's POSIX UID.
    let uid = unsafe { libc::getuid() };
    ensure!(
        meta.is_file() && meta.uid() == uid,
        "Provider data must be a regular file owned by the current user"
    );
    Ok(file)
}

pub fn entry(provider: &str, fallback: &str) -> Result<()> {
    let Some(path) = std::env::var_os(GUARD).map(PathBuf::from) else {
        return Ok(());
    };
    ensure!(
        matches!(provider, "claude" | "antigravity"),
        "Unknown provider hook"
    );
    let Some(data) = read_payload()? else {
        return Ok(());
    };
    let Some(event) = decode(provider, fallback, &data)? else {
        return Ok(());
    };
    let mut line = serde_json::to_vec(&event)?;
    line.push(b'\n');
    ensure!(line.len() <= 8192, "Agent hook metadata exceeds its limit");
    let file = OpenOptions::new()
        .append(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?;
    let meta = file.metadata()?;
    let uid = unsafe { libc::getuid() };
    ensure!(
        meta.is_file() && meta.uid() == uid && meta.nlink() == 1 && meta.mode() & 0o077 == 0,
        "Agent event file is not private"
    );
    ensure!(
        meta.len() < 8 * 1024 * 1024,
        "Agent event log exceeded its limit"
    );
    (&file).write_all(&line)?;
    Ok(())
}

fn read_payload() -> Result<Option<Value>> {
    let stdin = io::stdin().lock();
    let deadline = Instant::now() + Duration::from_millis(1400);
    let mut collected = Vec::new();
    let mut buffer = [0u8; 4096];
    while Instant::now() < deadline && collected.len() <= MAX_PAYLOAD {
        let mut descriptor = libc::pollfd {
            fd: stdin.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let remaining = deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .max(1) as i32;
        // poll receives one initialized descriptor and never retains its borrowed pointer.
        let ready = unsafe { libc::poll(&mut descriptor, 1, remaining) };
        if ready == 0 {
            break;
        }
        if ready < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error.into());
        }
        // Reading the polled descriptor directly avoids leaving unread bytes in a Rust
        // stdin buffer while a provider waits for the hook process to finish.
        let count =
            unsafe { libc::read(stdin.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) };
        if count < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error.into());
        }
        let count = count as usize;
        if count == 0 {
            break;
        }
        collected.extend_from_slice(&buffer[..count]);
        if let Ok(value) = serde_json::from_slice(&collected) {
            return Ok(Some(value));
        }
    }
    ensure!(
        collected.len() <= MAX_PAYLOAD,
        "Agent hook input exceeds its limit"
    );
    Ok(None)
}

pub fn title(input: &str) -> Option<String> {
    let normalized:String=input.chars().map(|c|if c.is_whitespace()||c.is_control()
        || matches!(c,'\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}'){' '}else{c}).collect();
    let normalized = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() || normalized.starts_with('/') {
        return None;
    }
    if normalized.chars().count() <= 64 {
        return Some(normalized);
    }
    let mut fragment: String = normalized.chars().take(63).collect();
    if let Some(end) = fragment.rfind(' ')
        && fragment[..end].chars().count() > 36
    {
        fragment.truncate(end);
    }
    fragment.push('…');
    Some(fragment)
}

fn decode(provider: &str, fallback: &str, data: &Value) -> Result<Option<Event>> {
    let get = |keys: &[&str]| keys.iter().find_map(|key| data[*key].as_str());
    let event = get(&["hook_event_name", "hookEventName"]).unwrap_or(fallback);
    let conversation = get(&["conversationId", "conversation_id"]);
    if let Some(root) = get(&["rootConversationId", "root_conversation_id"])
        && Some(root) != conversation
    {
        return Ok(None);
    }
    let id = conversation
        .or_else(|| get(&["session_id", "sessionId"]))
        .filter(|id| super::validate_id(provider, id).is_ok());
    let mut title = get(&["prompt", "lastUserInput", "last_user_input"]).and_then(title);
    if title.is_none()
        && provider == "antigravity"
        && matches!(event, "PreInvocation" | "PostInvocation")
        && let (Some(id), Some(path)) = (id, get(&["transcriptPath", "transcript_path"]))
    {
        title = antigravity_title(id, path)?;
    }
    let activity = match event {
        "UserPromptSubmit" | "PreInvocation" | "PostToolUse" | "PostToolUseFailure" => {
            Some("working")
        }
        "PermissionRequest" => Some("waiting"),
        "Stop" if data["fullyIdle"] == false || data["fully_idle"] == false => Some("working"),
        "Stop"
            if data["error"].as_bool() == Some(true)
                || get(&["terminationReason", "termination_reason"])
                    .is_some_and(|reason| reason.eq_ignore_ascii_case("error")) =>
        {
            Some("error")
        }
        "Stop" => Some("done"),
        "SessionEnd" => Some("stopped"),
        "PostInvocation" => None,
        _ => return Ok(None),
    };
    Ok(Some(Event {
        provider: provider.into(),
        cwd: get(&["cwd"]).map(PathBuf::from),
        id: id.map(str::to_owned),
        title,
        activity: activity.map(str::to_owned),
    }))
}

fn antigravity_title(id: &str, path: &str) -> Result<Option<String>> {
    let home =
        PathBuf::from(std::env::var_os("HOME").context("HOME is missing")?).canonicalize()?;
    for application in ["antigravity-cli", "antigravity"] {
        let tail = Path::new(".gemini")
            .join(application)
            .join("brain")
            .join(id)
            .join(".system_generated/logs/transcript.jsonl");
        let expected = home.join(&tail);
        let alternate = Path::new("~").join(tail);
        if Path::new(path) != expected && Path::new(path) != alternate {
            continue;
        }
        let canonical = match expected.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        ensure!(canonical == expected, "Antigravity transcript changed path");
        let mut bytes = Vec::new();
        open_owned(&expected)?
            .take(512 * 1024)
            .read_to_end(&mut bytes)?;
        for line in bytes.split(|byte| *byte == b'\n') {
            let Ok(value) = serde_json::from_slice::<Value>(line) else {
                continue;
            };
            if matches!(value["source"].as_str(), Some("USER_EXPLICIT" | "USER"))
                && matches!(value["type"].as_str(), Some("USER_INPUT" | "REQUEST"))
                && let Some(text) = value["content"].as_str()
            {
                let text = text
                    .split_once("<USER_REQUEST>")
                    .and_then(|(_, rest)| rest.split_once("</USER_REQUEST>"))
                    .map_or(text, |(text, _)| text);
                if let Some(title) = title(text) {
                    return Ok(Some(title));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::{decode, title};
    use serde_json::json;

    #[test]
    fn hook_events_keep_native_ids_and_reject_agent_child_events() {
        let id = "00000000-0000-4000-8000-000000000001";
        let data = json!({"hook_event_name":"UserPromptSubmit","prompt":" Write\n a local test ",
            "session_id":id,"cwd":"/repo"});
        let event = decode("claude", "UserPromptSubmit", &data)
            .unwrap()
            .unwrap();
        assert_eq!(event.id.as_deref(), Some(id));
        assert_eq!(event.title.as_deref(), Some("Write a local test"));
        let child = json!({"conversationId":id,"rootConversationId":"00000000-0000-4000-8000-000000000002"});
        assert!(decode("antigravity", "Stop", &child).unwrap().is_none());
        assert!(title("/exit").is_none());
    }
}
