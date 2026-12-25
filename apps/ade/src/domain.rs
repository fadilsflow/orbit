use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[derive(Clone, Debug)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub pinned: bool,
    pub archived: bool,
    pub appearance: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub preset: String,
    pub command: Option<String>,
    pub cwd: PathBuf,
    pub worktree: Option<PathBuf>,
    pub status: String,
    pub exit_code: Option<i64>,
    pub task_id: Option<String>,
    pub native_id: Option<String>,
    pub native_provider: Option<String>,
    pub is_agent_session: bool,
    pub archived: bool,
    pub pinned: bool,
    pub unread: bool,
    pub notes: String,
    pub next_action: String,
    pub error: Option<String>,
    pub last_used: String,
    pub last_cwd: Option<PathBuf>,
    pub resume_pending: bool,
    pub transport: String,
}

impl Session {
    pub fn is_chat(&self) -> bool {
        self.transport == "chat"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    Ready,
    Working,
    Attention,
    Done,
    Paused,
    Stopped,
    Failed,
}

impl AgentState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Working => "Working",
            Self::Attention => "Needs attention",
            Self::Done => "Done",
            Self::Paused => "Paused",
            Self::Stopped => "Stopped",
            Self::Failed => "Failed",
        }
    }
}

impl Session {
    pub fn agent_state(&self, foreground: Option<&(String, Option<String>)>) -> Option<AgentState> {
        if self.resume_pending && self.status != "running" {
            return Some(AgentState::Paused);
        }
        let preset = crate::agent::is_provider(&self.preset);
        if !preset
            && !self.is_agent_session
            && self.native_provider.is_none()
            && foreground.is_none()
        {
            return None;
        }
        Some(match self.status.as_str() {
            "running" => match foreground {
                Some((_, activity)) => match activity.as_deref() {
                    Some("working") => AgentState::Working,
                    Some("waiting") => AgentState::Attention,
                    Some("done") => AgentState::Done,
                    Some("stopped") => AgentState::Stopped,
                    Some("error") => AgentState::Failed,
                    _ => AgentState::Ready,
                },
                None if preset => AgentState::Ready,
                None => AgentState::Stopped,
            },
            "error" => AgentState::Failed,
            "exited" => match self.exit_code {
                Some(0) => AgentState::Done,
                Some(_) => AgentState::Failed,
                None => AgentState::Stopped,
            },
            _ => AgentState::Stopped,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub color: String,
    pub symbol: String,
    pub closed: bool,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assignee: String,
    pub label: String,
    pub due_date: String,
    pub blocked: bool,
    pub block_reason: String,
    pub next_action: String,
}

#[derive(Clone, Debug)]
pub struct ChecklistItem {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug)]
pub struct TaskDetail {
    pub checks: Vec<ChecklistItem>,
    pub notes: Vec<(String, String)>,
    pub activity: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct QuickCommand {
    pub id: String,
    pub project_id: Option<String>,
    pub label: String,
    pub command: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct LaunchConfig {
    pub executable: String,
    pub args: Vec<String>,
}

pub const PRESETS: [(&str, &str); 6] = [
    ("shell", "Shell"),
    ("codex", "Codex"),
    ("claude", "Claude Code"),
    ("antigravity", "Antigravity"),
    ("opencode", "OpenCode"),
    ("custom", "Custom"),
];

pub const SHORTCUTS: [(&str, &str); 31] = [
    ("palette", "Mod+K"),
    ("newSession", "Mod+T"),
    ("search", "Mod+F"),
    ("splitRight", "Mod+D"),
    ("splitDown", "Mod+Shift+D"),
    ("nextPane", "Mod+]"),
    ("previousPane", "Mod+["),
    ("maximize", "Mod+Shift+Enter"),
    ("fullscreen", "Mod+Shift+F"),
    ("closePane", "Mod+W"),
    ("nextTab", "Mod+Shift+]"),
    ("previousTab", "Mod+Shift+["),
    ("selectTab1", "Mod+1"),
    ("selectTab2", "Mod+2"),
    ("selectTab3", "Mod+3"),
    ("selectTab4", "Mod+4"),
    ("selectTab5", "Mod+5"),
    ("selectTab6", "Mod+6"),
    ("selectTab7", "Mod+7"),
    ("selectTab8", "Mod+8"),
    ("selectTab9", "Mod+9"),
    ("workspaceBack", "Mod+Alt+ArrowLeft"),
    ("workspaceForward", "Mod+Alt+ArrowRight"),
    ("recentTab", "Ctrl+Tab"),
    ("renameTab", "Mod+R"),
    ("zoomIn", "Mod+="),
    ("zoomOut", "Mod+-"),
    ("zoomReset", "Mod+0"),
    ("sidebar", "Mod+B"),
    ("git", "Mod+L"),
    ("settings", "Mod+,"),
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub theme: String,
    pub font_family: String,
    pub font_size: f32,
    pub line_height: f32,
    pub scrollback: usize,
    pub sidebar_width: f32,
    pub sidebar_collapsed: bool,
    pub sidebar_group_by_project: bool,
    pub sidebar_project_filter: Option<String>,
    pub sidebar_active_only: bool,
    pub sidebar_sessions_collapsed: bool,
    pub sidebar_expanded_projects: BTreeMap<String, bool>,
    pub git_open: bool,
    pub active_project_id: Option<String>,
    pub active_worktree_path: Option<PathBuf>,
    pub resume_sessions_on_launch: bool,
    pub presets: BTreeMap<String, LaunchConfig>,
    pub chat_agents: BTreeMap<String, LaunchConfig>,
    pub shortcuts: BTreeMap<String, String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            font_family: "JetBrains Mono, Menlo, monospace".into(),
            font_size: 15.0,
            line_height: 1.0,
            scrollback: 5000,
            sidebar_width: 288.0,
            sidebar_collapsed: false,
            sidebar_group_by_project: false,
            sidebar_project_filter: None,
            sidebar_active_only: false,
            sidebar_sessions_collapsed: false,
            sidebar_expanded_projects: BTreeMap::new(),
            git_open: false,
            active_project_id: None,
            active_worktree_path: None,
            resume_sessions_on_launch: true,
            presets: PRESETS
                .into_iter()
                .map(|(id, _)| (id.into(), LaunchConfig::default()))
                .collect(),
            chat_agents: BTreeMap::new(),
            shortcuts: SHORTCUTS
                .into_iter()
                .map(|(key, chord)| (key.into(), chord.into()))
                .collect(),
            extra: BTreeMap::from([("webgl".into(), true.into())]),
        }
    }
}
