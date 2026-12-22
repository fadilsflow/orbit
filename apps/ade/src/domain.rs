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
    pub task_id: Option<String>,
    pub native_id: Option<String>,
    pub native_provider: Option<String>,
    pub archived: bool,
    pub pinned: bool,
    pub notes: String,
    pub next_action: String,
    pub error: Option<String>,
    pub last_used: String,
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

pub const SHORTCUTS: [(&str, &str); 18] = [
    ("palette", "Mod+K"),
    ("newSession", "Mod+T"),
    ("search", "Mod+F"),
    ("splitRight", "Mod+D"),
    ("splitDown", "Mod+Shift+D"),
    ("nextPane", "Mod+]"),
    ("previousPane", "Mod+["),
    ("maximize", "Mod+Shift+Enter"),
    ("closePane", "Mod+W"),
    ("nextTab", "Mod+Shift+]"),
    ("previousTab", "Mod+Shift+["),
    ("workspaceBack", "Mod+Alt+ArrowLeft"),
    ("workspaceForward", "Mod+Alt+ArrowRight"),
    ("recentTab", "Ctrl+Tab"),
    ("renameTab", "Mod+R"),
    ("sidebar", "Mod+B"),
    ("git", "Mod+Shift+G"),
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
    pub git_open: bool,
    pub active_project_id: Option<String>,
    pub active_worktree_path: Option<PathBuf>,
    pub presets: BTreeMap<String, LaunchConfig>,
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
            git_open: false,
            active_project_id: None,
            active_worktree_path: None,
            presets: PRESETS
                .into_iter()
                .map(|(id, _)| (id.into(), LaunchConfig::default()))
                .collect(),
            shortcuts: SHORTCUTS
                .into_iter()
                .map(|(key, chord)| (key.into(), chord.into()))
                .collect(),
            extra: BTreeMap::from([("webgl".into(), true.into())]),
        }
    }
}
