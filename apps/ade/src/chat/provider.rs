use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::{agent, domain::Preferences};

pub const PROVIDERS: [&str; 4] = ["codex", "claude", "antigravity", "opencode"];

pub struct ChatLaunch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

pub fn is_provider(provider: &str) -> bool {
    PROVIDERS.contains(&provider)
}

/// Provider-agnostic launch recipes. Any provider can override both executable and arguments
/// through `preferences.chat_agents`, while defaults target each official ACP entrypoint.
pub fn command_spec(preferences: &Preferences, provider: &str) -> Result<(String, Vec<String>)> {
    ensure!(is_provider(provider), "This agent has no ACP chat launcher");
    if let Some(config) = preferences.chat_agents.get(provider)
        && !config.executable.trim().is_empty()
    {
        return Ok((config.executable.trim().to_owned(), config.args.clone()));
    }
    Ok(match provider {
        "opencode" => (
            preset_executable(preferences, provider, "opencode"),
            vec!["acp".into()],
        ),
        "antigravity" => (
            preset_executable(preferences, provider, "agy"),
            vec!["acp".into()],
        ),
        "claude" => {
            if let Some(binary) = ["claude-agent-acp", "claude-code-acp"]
                .into_iter()
                .find(|binary| agent::resolve(binary).is_some())
            {
                (binary.into(), Vec::new())
            } else {
                (
                    "npx".into(),
                    vec!["-y".into(), "@agentclientprotocol/claude-agent-acp".into()],
                )
            }
        }
        "codex" => {
            if agent::resolve("codex-acp").is_some() {
                ("codex-acp".into(), Vec::new())
            } else {
                (
                    "npx".into(),
                    vec!["-y".into(), "@agentclientprotocol/codex-acp".into()],
                )
            }
        }
        _ => unreachable!(),
    })
}

fn preset_executable(preferences: &Preferences, provider: &str, fallback: &str) -> String {
    let configured = preferences
        .presets
        .get(provider)
        .map(|entry| entry.executable.trim())
        .unwrap_or_default();
    if configured.is_empty() {
        fallback.to_owned()
    } else {
        configured.to_owned()
    }
}

pub fn resolve(preferences: &Preferences, provider: &str, cwd: &Path) -> Result<ChatLaunch> {
    let (binary, args) = command_spec(preferences, provider)?;
    let program = agent::resolve(&binary).with_context(|| {
        format!(
            "{binary} was not found. Install the {} CLI or configure its ACP chat launcher.",
            agent::label(provider)
        )
    })?;
    Ok(ChatLaunch {
        program,
        args,
        cwd: cwd.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use std::{fs, os::unix::fs::PermissionsExt};

    use super::*;
    use crate::domain::{LaunchConfig, Preferences};

    #[test]
    fn default_launchers_cover_every_existing_provider_and_accept_overrides() -> Result<()> {
        let preferences = Preferences::default();
        assert_eq!(
            command_spec(&preferences, "opencode")?,
            ("opencode".into(), vec!["acp".into()])
        );
        assert_eq!(
            command_spec(&preferences, "antigravity")?,
            ("agy".into(), vec!["acp".into()])
        );
        for provider in ["claude", "codex"] {
            let (binary, args) = command_spec(&preferences, provider)?;
            assert!(
                !binary.is_empty() && (args.is_empty() || args.first().is_some_and(|a| a == "-y")),
                "{provider}: {binary} {args:?}"
            );
        }
        let mut preferences = Preferences::default();
        preferences.chat_agents.insert(
            "codex".into(),
            LaunchConfig {
                executable: "custom-acp".into(),
                args: vec!["serve".into(), "--stdio".into()],
            },
        );
        assert_eq!(
            command_spec(&preferences, "codex")?,
            ("custom-acp".into(), vec!["serve".into(), "--stdio".into()])
        );
        assert!(command_spec(&preferences, "shell").is_err());
        Ok(())
    }

    #[test]
    fn resolve_uses_configured_override() -> Result<()> {
        let root = tempfile::tempdir()?;
        let program = root.path().join("fake-acp");
        fs::write(&program, "#!/bin/sh\n")?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
        let mut preferences = Preferences::default();
        preferences.chat_agents.insert(
            "opencode".into(),
            LaunchConfig {
                executable: program.display().to_string(),
                args: vec!["acp".into()],
            },
        );
        let launch = resolve(&preferences, "opencode", root.path())?;
        assert_eq!(launch.program, program);
        assert_eq!(launch.args, ["acp"]);
        assert_eq!(launch.cwd, root.path());
        Ok(())
    }
}
