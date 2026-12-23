use std::{
    collections::{HashMap, HashSet},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::{
    Process, descendants,
    hooks::{Event, open_owned, title},
};
use crate::process::bounded;

pub fn codex_events(
    processes: &[Process],
    targets: Vec<(String, u32, PathBuf)>,
) -> Result<Vec<(String, Event)>> {
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is missing")?);
    let root = match home.join(".codex/sessions").canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let writers: Vec<_> = targets
        .into_iter()
        .map(|(id, pid, cwd)| (id, cwd, descendants(processes, pid)))
        .collect();
    let pids: HashSet<_> = writers
        .iter()
        .flat_map(|(_, _, pids)| pids.iter().copied())
        .collect();
    let candidates = open_rollouts(&root, &pids)?;
    let mut events = Vec::new();
    for (id, cwd, owned) in writers {
        let files: HashSet<_> = owned
            .iter()
            .flat_map(|pid| candidates.get(pid).into_iter().flatten())
            .collect();
        if files.len() != 1 {
            continue;
        }
        let path = files.into_iter().next().unwrap();
        if let Some(event) = read_rollout(path, &cwd)? {
            events.push((id, event));
        }
    }
    Ok(events)
}

#[cfg(target_os = "macos")]
fn open_rollouts(root: &Path, pids: &HashSet<u32>) -> Result<HashMap<u32, Vec<PathBuf>>> {
    let pids = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let output = bounded(
        Command::new("/usr/sbin/lsof").args(["-nP", "-w", "-a", "-p", &pids, "-F0pfan"]),
        Duration::from_millis(1000),
        512 * 1024,
    )?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(HashMap::new());
    }
    ensure!(
        output.status.success(),
        "Could not inspect Codex rollout files"
    );
    let source = String::from_utf8(output.stdout)?;
    let mut result: HashMap<u32, Vec<PathBuf>> = HashMap::new();
    let (mut pid, mut writable) = (None, false);
    for field in source.split('\0').map(|v| v.trim_start_matches('\n')) {
        if let Some(value) = field.strip_prefix('p') {
            pid = value.parse().ok();
            writable = false;
        } else if field.starts_with('f') {
            writable = false;
        } else if field.starts_with('a') {
            writable = matches!(field, "aw" | "au");
        } else if writable
            && let (Some(pid), Some(path)) = (pid, field.strip_prefix('n'))
            && rollout_id(root, Path::new(path)).is_some()
        {
            result.entry(pid).or_default().push(path.into());
        }
    }
    Ok(result)
}

#[cfg(target_os = "linux")]
fn open_rollouts(root: &Path, pids: &HashSet<u32>) -> Result<HashMap<u32, Vec<PathBuf>>> {
    let mut paths = HashMap::new();
    for pid in pids {
        let Ok(descriptors) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
            continue;
        };
        for entry in descriptors.take(256).flatten() {
            let Ok(path) = std::fs::read_link(entry.path()) else {
                continue;
            };
            if rollout_id(root, &path).is_none() {
                continue;
            }
            let Ok(info) = std::fs::read_to_string(format!(
                "/proc/{pid}/fdinfo/{}",
                entry.file_name().to_string_lossy()
            )) else {
                continue;
            };
            let flags = info.lines().find_map(|line| {
                line.strip_prefix("flags:")
                    .and_then(|raw| u32::from_str_radix(raw.trim(), 8).ok())
            });
            if flags.is_some_and(|flags| flags & 3 != 0) {
                paths.entry(*pid).or_insert_with(Vec::new).push(path);
            }
        }
    }
    Ok(paths)
}

fn rollout_id(root: &Path, path: &Path) -> Option<String> {
    let parts: Vec<_> = path
        .strip_prefix(root)
        .ok()?
        .iter()
        .map(|s| s.to_str())
        .collect::<Option<_>>()?;
    let [year, month, day, filename] = parts.as_slice() else {
        return None;
    };
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || ![year, month, day]
            .into_iter()
            .all(|s| s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let name = filename.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let start = name.len().checked_sub(36)?;
    let id = name.get(start..)?;
    super::validate_id("codex", id).ok()?;
    Some(id.into())
}

fn read_rollout(path: &Path, cwd: &Path) -> Result<Option<Event>> {
    if path.canonicalize()? != path {
        return Ok(None);
    }
    let mut file = open_owned(path)?;
    let len = file.metadata()?.len();
    let mut head = Vec::new();
    (&mut file).take(512 * 1024).read_to_end(&mut head)?;
    let first = head.split(|byte| *byte == b'\n').next().unwrap_or_default();
    let Ok(metadata) = serde_json::from_slice::<Value>(first) else {
        return Ok(None);
    };
    let payload = &metadata["payload"];
    if metadata["type"] != "session_meta"
        || !matches!(
            payload["source"].as_str(),
            Some("cli" | "exec" | "vscode" | "tui")
        )
        || payload["cwd"]
            .as_str()
            .is_none_or(|path| Path::new(path) != cwd)
    {
        return Ok(None);
    }
    let Some(id) = payload["id"]
        .as_str()
        .filter(|id| super::validate_id("codex", id).is_ok())
    else {
        return Ok(None);
    };
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_none_or(|name| !name.ends_with(&format!("{id}.jsonl")))
    {
        return Ok(None);
    }
    let parsed = head
        .split(|byte| *byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok());
    let first_title = parsed
        .filter(|row| row["type"] == "event_msg")
        .find_map(|row| {
            let event = &row["payload"];
            if event["type"] == "user_message" {
                return event["message"].as_str().and_then(title);
            }
            if event["type"] == "item_completed" && event["item"]["type"] == "UserMessage" {
                let text = event["item"]["content"]
                    .as_array()?
                    .iter()
                    .filter_map(|value| value["text"].as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                return title(&text);
            }
            None
        });
    let mut tail = head;
    if len > tail.len() as u64 {
        file.seek(SeekFrom::Start(len.saturating_sub(128 * 1024)))?;
        tail.clear();
        file.take(128 * 1024).read_to_end(&mut tail)?;
    }
    let mut activity = None;
    let mut turn = None;
    for line in tail.split(|byte| *byte == b'\n') {
        let Ok(record) = serde_json::from_slice::<Value>(line) else {
            continue;
        };
        if record["type"] != "event_msg" {
            continue;
        }
        let payload = &record["payload"];
        let id = payload["turn_id"].as_str();
        match payload["type"].as_str() {
            Some("task_started" | "turn_started") => {
                turn = id.map(str::to_owned);
                activity = Some("working");
            }
            Some("task_complete" | "turn_complete" | "turn_aborted")
                if turn.is_none() || id.is_none() || turn.as_deref() == id =>
            {
                activity = Some(
                    if !payload["error"].is_null() && payload["error"] != false {
                        "error"
                    } else if payload["type"] == "turn_aborted" {
                        "stopped"
                    } else {
                        "done"
                    },
                );
            }
            _ => {}
        }
    }
    Ok(Some(Event {
        provider: "codex".into(),
        cwd: Some(cwd.to_owned()),
        id: Some(id.into()),
        title: first_title,
        activity: activity.map(str::to_owned),
    }))
}
