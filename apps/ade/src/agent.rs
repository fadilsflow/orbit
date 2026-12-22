use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    domain::{PRESETS, Preferences},
    process::bounded,
};

pub fn is_provider(preset: &str) -> bool {
    matches!(preset, "codex" | "claude" | "antigravity" | "opencode")
}

pub fn label(preset: &str) -> &str {
    PRESETS
        .iter()
        .find(|(id, _)| *id == preset)
        .map_or(preset, |(_, name)| *name)
}

pub fn path_entries() -> Vec<PathBuf> {
    let mut dirs: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|path| path.is_absolute())
        .collect();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        dirs.extend([
            home.join(".local/bin"),
            home.join(".bun/bin"),
            home.join(".cargo/bin"),
        ]);
    }
    dirs.extend(
        [
            "/opt/homebrew/bin",
            "/usr/local/bin",
            "/usr/bin",
            "/bin",
            "/usr/sbin",
            "/sbin",
        ]
        .map(PathBuf::from),
    );
    let mut seen = HashSet::new();
    dirs.retain(|path| seen.insert(path.clone()));
    dirs
}

pub fn environment() -> impl Iterator<Item = (OsString, OsString)> {
    let path =
        std::env::join_paths(path_entries()).unwrap_or_else(|_| OsString::from("/usr/bin:/bin"));
    std::env::vars_os()
        .filter(|(key, _)| {
            let key = key.to_string_lossy();
            matches!(
                key.as_ref(),
                "HOME"
                    | "USER"
                    | "LOGNAME"
                    | "SHELL"
                    | "LANG"
                    | "TZ"
                    | "TMPDIR"
                    | "TMP"
                    | "TEMP"
                    | "SSH_AUTH_SOCK"
            ) || key.starts_with("LC_")
                || key.starts_with("XDG_")
        })
        .chain([
            ("PATH".into(), path),
            ("TERM".into(), "xterm-256color".into()),
            ("COLORTERM".into(), "truecolor".into()),
            ("TERM_PROGRAM".into(), "Orbit".into()),
        ])
}

pub fn executable(preferences: &Preferences, preset: &str) -> String {
    let config = preferences
        .presets
        .get(preset)
        .map(|entry| entry.executable.trim())
        .unwrap_or_default();
    if !config.is_empty() {
        return config.into();
    }
    match preset {
        "shell" | "custom" => std::env::var("SHELL")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/bin/zsh".into()),
        "antigravity" => "agy".into(),
        name => name.into(),
    }
}

pub fn resolve(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let paths = if path.is_absolute() {
        vec![path.to_owned()]
    } else if !name.contains('/') {
        path_entries()
            .into_iter()
            .map(|dir| dir.join(name))
            .collect()
    } else {
        return None;
    };
    paths.into_iter().find(|path| {
        fs::metadata(path)
            .is_ok_and(|stat| stat.is_file() && stat.permissions().mode() & 0o111 != 0)
    })
}

pub enum Mode<'a> {
    Fresh {
        assigned: Option<&'a str>,
        prompt: Option<&'a str>,
    },
    Resume(&'a str),
    Picker,
}

pub fn launch(
    preferences: &Preferences,
    preset: &str,
    cwd: &Path,
    custom: Option<&str>,
    mode: Mode<'_>,
) -> Result<portable_pty::CommandBuilder> {
    ensure!(
        PRESETS.iter().any(|(id, _)| *id == preset),
        "Unknown terminal preset"
    );
    let binary = executable(preferences, preset);
    let resolved = resolve(&binary)
        .with_context(|| format!("{binary} was not found. Set its executable in Settings."))?;
    let mut args = preferences
        .presets
        .get(preset)
        .map(|entry| entry.args.clone())
        .unwrap_or_default();
    match mode {
        Mode::Resume(id) => {
            validate_id(preset, id)?;
            ensure!(
                !args.iter().any(|arg| is_session_flag(arg)),
                "Remove session-selection arguments from this preset before resuming"
            );
            match preset {
                "codex" => args.extend(["resume".into(), id.into()]),
                "claude" => args.extend(["--resume".into(), id.into()]),
                "antigravity" => args.extend(["--conversation".into(), id.into()]),
                "opencode" => {
                    let ids = opencode_ids(&resolved, cwd)?;
                    ensure!(
                        ids.contains(id),
                        "OpenCode could not verify that conversation. Resume was cancelled."
                    );
                    args.extend(["--session".into(), id.into()]);
                }
                _ => unreachable!(),
            }
        }
        Mode::Picker => match preset {
            "codex" => args.push("resume".into()),
            "claude" => args.push("--resume".into()),
            _ => anyhow::bail!("This provider has no native resume picker"),
        },
        Mode::Fresh { assigned, prompt } => {
            if let Some(id) = assigned {
                ensure!(
                    !args.iter().any(|arg| is_session_flag(arg)),
                    "Remove session-selection arguments from the Claude preset"
                );
                args.extend(["--session-id".into(), id.into()]);
            }
            if let Some(prompt) = prompt.filter(|text| !text.trim().is_empty()) {
                match preset {
                    "antigravity" => args.push("--prompt-interactive".into()),
                    "opencode" => args.push("--prompt".into()),
                    "codex" | "claude" => args.push("--".into()),
                    _ => anyhow::bail!("Task context requires a provider CLI"),
                }
                args.push(prompt.trim().to_owned());
            }
            if let Some(command) = custom.filter(|_| preset == "custom") {
                ensure!(!command.trim().is_empty(), "Enter a command");
                args.extend(["-c".into(), command.into()]);
            } else if preset == "custom" {
                anyhow::bail!("Enter a command");
            }
        }
    }
    let mut command = portable_pty::CommandBuilder::new(resolved);
    command.cwd(cwd);
    command.env_clear();
    for (key, value) in environment() {
        command.env(key, value);
    }
    command.args(args);
    Ok(command)
}

fn is_session_flag(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    matches!(
        name,
        "resume"
            | "--resume"
            | "-r"
            | "--continue"
            | "-c"
            | "--session"
            | "-s"
            | "--session-id"
            | "--conversation"
            | "--last"
            | "--fork"
    )
}

pub fn validate_id(preset: &str, id: &str) -> Result<()> {
    let valid = match preset {
        "codex" | "claude" | "antigravity" => id.len() == 36 && Uuid::parse_str(id).is_ok(),
        "opencode" => {
            (8..=128).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        }
        _ => false,
    };
    ensure!(
        valid,
        "Enter a valid native {} conversation ID",
        label(preset)
    );
    Ok(())
}

pub fn opencode_ids(executable: &Path, cwd: &Path) -> Result<HashSet<String>> {
    let output = bounded(
        Command::new(executable)
            .current_dir(cwd)
            .env_clear()
            .envs(environment())
            .args(["session", "list", "--format", "json", "-n", "100"]),
        Duration::from_secs(3),
        512 * 1024,
    )?;
    ensure!(
        output.status.success(),
        "OpenCode could not verify the conversation list"
    );
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout)?;
    Ok(rows
        .iter()
        .filter_map(|row| row["id"].as_str())
        .map(str::to_owned)
        .collect())
}

#[derive(Clone)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub group: u32,
    pub foreground: i64,
    pub name: String,
}

pub fn processes() -> Result<Vec<Process>> {
    let output = bounded(
        Command::new("/bin/ps").args(["-axo", "pid=,ppid=,pgid=,tpgid=,comm="]),
        Duration::from_secs(1),
        512 * 1024,
    )?;
    ensure!(
        output.status.success(),
        "Could not inspect terminal processes"
    );
    let source = String::from_utf8_lossy(&output.stdout);
    Ok(source
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some(Process {
                pid: words.next()?.parse().ok()?,
                parent: words.next()?.parse().ok()?,
                group: words.next()?.parse().ok()?,
                foreground: words.next()?.parse().ok()?,
                name: words.collect::<Vec<_>>().join(" "),
            })
        })
        .collect())
}

pub fn descendants(rows: &[Process], pid: u32) -> HashSet<u32> {
    let mut found = HashSet::from([pid]);
    loop {
        let count = found.len();
        for row in rows {
            if found.contains(&row.parent) {
                found.insert(row.pid);
            }
        }
        if count == found.len() {
            return found;
        }
    }
}

pub fn foreground(rows: &[Process], pid: u32) -> Option<(&'static str, u32)> {
    let pids: HashMap<_, _> = rows.iter().map(|row| (row.pid, row)).collect();
    rows.iter()
        .filter_map(|item| {
            if i64::from(item.group) != item.foreground {
                return None;
            }
            let name = Path::new(&item.name).file_name()?.to_str()?;
            let provider = match name {
                "codex" => "codex",
                "claude" | "claude-code" => "claude",
                "agy" | "antigravity" => "antigravity",
                "opencode" => "opencode",
                _ => return None,
            };
            let mut current = item.pid;
            for depth in 0..64 {
                if current == pid {
                    return Some((depth, provider, item.pid));
                }
                current = pids.get(&current)?.parent;
            }
            None
        })
        .min_by_key(|(depth, _, _)| *depth)
        .map(|(_, provider, pid)| (provider, pid))
}

pub fn directory(pid: u32) -> Result<Option<PathBuf>> {
    #[cfg(target_os = "linux")]
    {
        return Ok(fs::read_link(format!("/proc/{pid}/cwd")).ok());
    }
    #[cfg(not(target_os = "linux"))]
    {
        let output = bounded(
            Command::new("/usr/sbin/lsof").args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"]),
            Duration::from_millis(650),
            8192,
        )?;
        Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .find_map(|line| line.strip_prefix('n'))
            .map(PathBuf::from))
    }
}

pub mod hooks;
mod observe;
pub use observe::codex_events;
