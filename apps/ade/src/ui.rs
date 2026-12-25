mod avatar;
mod chrome;
mod design;
mod dialogs;
mod launch_menu;
mod panels;
mod terminal;

const INSPECTOR_DEFAULT_WIDTH: f32 = 360.0;
const INSPECTOR_MIN_WIDTH: f32 = 220.0;
const INSPECTOR_MAX_WIDTH: f32 = 560.0;
const SIDEBAR_DEFAULT_WIDTH: f32 = 288.0;
const SIDEBAR_MIN_WIDTH: f32 = 220.0;
const SIDEBAR_MAX_WIDTH: f32 = 410.0;

use std::{
    collections::{HashMap, HashSet},
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    time::{Duration, Instant},
};

use anomaly_rune_ui::{
    Callout, CommandPalette, DensityProfile, MenuState, Paint, PaletteItem, PaletteState,
    PickerState, SettingsShell, ShellStyle, ShortcutRecorderState, SidebarState, Tone,
};
use anyhow::Result;
use rune::{
    App, AppHandle, AppSpec, Chrome, Color, Cx, El, KeyEvent, TextEdit, Tx, WindowOptions, col, el,
    row, text,
};
use rune_kit::shell::{PaneMotion, PaneState, SidebarPeek, SidebarToggle, SplitView};

use crate::{
    chat::ChatThread,
    domain::{PRESETS, Preferences},
    git,
    layout::{Direction, Layout},
    terminal::Frame,
    workspace::{Data, Launch, Scope, Update, Workspace},
};

use design::icons;
use dialogs::{Dialog, Form};
use terminal::Painted;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum View {
    #[default]
    Terminal,
    Chat,
    Tasks,
    Settings,
    Control,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum InspectorPanel {
    Explorer,
    #[default]
    Git,
    Tasks,
}

#[derive(Clone)]
struct FileTab {
    id: String,
    title: String,
    content: String,
    language: String,
    diff: bool,
}

type Operation = Box<dyn FnOnce(&mut Workspace) -> Result<Update> + Send>;

enum Request {
    Run(Operation),
    Quit(rune::QuitCleanup),
}

struct ShortcutRecorders {
    states: [ShortcutRecorderState; crate::domain::SHORTCUTS.len()],
}

impl Default for ShortcutRecorders {
    fn default() -> Self {
        Self {
            states: std::array::from_fn(|_| ShortcutRecorderState::new(None)),
        }
    }
}

#[derive(Default)]
struct State {
    service: Option<Sender<Request>>,
    handle: Option<AppHandle<State>>,
    avatars: HashMap<String, avatar::Avatar>,
    avatar_cache: Option<rune::ImageCache>,
    split_extent: HashMap<String, f32>,
    sidebar_pane: PaneState,
    git_pane: PaneState,
    inspector_panel: InspectorPanel,
    explorer_expanded: HashSet<PathBuf>,
    explorer_search: TextEdit,
    file_tabs: Vec<FileTab>,
    active_file_tab: Option<String>,
    git_commit_message: TextEdit,
    panes_initialized: bool,

    data: Data,
    chat_threads: HashMap<String, ChatThread>,
    active_chat: Option<String>,
    chat_input: TextEdit,
    chat_sections: HashMap<String, bool>,
    chat_unfollowed: bool,
    chat_unseen: bool,
    chat_menu_index: usize,
    chat_menu_draft: String,
    chat_menu_dismissed: Option<String>,
    chat_file_root: Option<PathBuf>,
    chat_files: Vec<(String, bool)>,
    chat_queue: Vec<String>,
    chat_scroll: bool,
    scope: Option<Scope>,
    layout: Layout,
    frames: HashMap<String, Frame>,
    painted: std::cell::RefCell<HashMap<String, Painted>>,
    agents: HashMap<String, (String, Option<String>)>,
    git: Option<git::Status>,
    git_busy: bool,
    hovered_git_file: Option<String>,
    diff: Option<(String, String)>,
    diff_model: rune_kit::diff::DiffState,
    detail: Option<(String, crate::domain::TaskDetail)>,
    view: View,
    previous_view: View,
    task_search: TextEdit,
    task_filter: String,
    task_priority: String,
    task_board: bool,
    current_task: Option<String>,
    show_archived_sessions: bool,
    dialog: Option<Dialog>,
    palette: PaletteState,
    palette_origin: Option<String>,
    picker_project: PickerState,
    picker_agent: PickerState,
    quick_launch: HashMap<String, MenuState>,
    settings_pane: panels::SettingsPane,
    settings_sidebar: SidebarState,
    shortcut_recorders: ShortcutRecorders,
    notification_permission: Option<rune_notify::Permission>,
    notification_checking: bool,
    maximized: Option<String>,
    previous_tab: Option<String>,
    workspace_history: Vec<Scope>,
    workspace_index: usize,
    notice: Option<String>,
    dimensions: HashMap<String, (u16, u16)>,
    selection: Option<terminal::Selection>,
    resize_origin: Option<(String, f32)>,
    page_zoom: f32,
    tab_zoom: HashMap<String, f32>,
    pane_zoom: HashMap<String, f32>,
    ready: bool,
    expanded_task: bool,
    show_task_notes: bool,
    show_task_activity: bool,
}

impl State {
    fn apply(&mut self, update: Update, automatic: bool, tx: &mut Tx) {
        if let Some(data) = update.data {
            let old_theme = self.data.preferences.theme.clone();
            let old_preferences = self.data.preferences.clone();
            let preferences = &data.preferences;
            if !self.panes_initialized {
                self.sidebar_pane = PaneState::new(preferences.sidebar_width)
                    .range(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
                self.sidebar_pane.set_open(!preferences.sidebar_collapsed);
                self.git_pane = PaneState::new(INSPECTOR_DEFAULT_WIDTH)
                    .range(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
                    .collapsed();
                self.panes_initialized = true;
            }
            if old_preferences.sidebar_collapsed != preferences.sidebar_collapsed {
                self.sidebar_pane.set_open(!preferences.sidebar_collapsed);
            }
            if old_preferences.sidebar_width != preferences.sidebar_width {
                self.sidebar_pane.set_width(preferences.sidebar_width);
            }
            if old_preferences.git_open != preferences.git_open {
                self.git_pane.set_open(preferences.git_open);
            }
            self.data = data;
            self.sync_shortcut_recorders();
            self.ready = true;
            avatar::refresh(self);
            self.chat_threads
                .retain(|id, _| self.data.sessions.iter().any(|session| &session.id == id));
            if self.active_chat.as_ref().is_some_and(|id| {
                !self
                    .data
                    .sessions
                    .iter()
                    .any(|session| &session.id == id && !session.archived)
            }) {
                self.active_chat = None;
                self.chat_input = TextEdit::new("");
                self.chat_sections.clear();
            }
            if old_theme != self.data.preferences.theme {
                tx.set_color_scheme(color_scheme(&self.data.preferences.theme));
            }
        }
        for (id, thread) in update.chats {
            if self.active_chat.as_deref() == Some(id.as_str()) {
                if self.chat_unfollowed {
                    self.chat_unseen = true;
                } else {
                    self.chat_scroll = true;
                }
            }
            self.chat_threads.insert(id, thread);
        }
        self.flush_chat_queue();
        if let Some((scope, layout)) = update.workspace
            && (!automatic || self.scope.as_ref() == Some(&scope))
        {
            if self.scope.as_ref() != Some(&scope) {
                if !automatic && self.workspace_history.get(self.workspace_index) != Some(&scope) {
                    self.workspace_history.truncate(self.workspace_index + 1);
                    self.workspace_history.push(scope.clone());
                    self.workspace_index = self.workspace_history.len() - 1;
                }
                self.git = None;
                self.git_busy = false;
                self.hovered_git_file = None;
                self.git_commit_message = TextEdit::new("");
                self.diff = None;
                self.maximized = None;
                self.scope = Some(scope.clone());
                self.request(move |core| core.git(scope));
            }
            self.layout = layout;
            if self.maximized.as_ref().is_some_and(|id| {
                !self
                    .layout
                    .root
                    .as_ref()
                    .is_some_and(|root| root.ids().any(|item| item == id))
            }) {
                self.maximized = None;
            }
        }
        if let Some((scope, git)) = update.git
            && self.scope.as_ref() == Some(&scope)
        {
            self.git_busy = false;
            if !git.files.iter().any(git::GitFile::has_staged_changes) {
                self.git_commit_message = TextEdit::new("");
            }
            self.git = Some(git);
        }
        if !update.exits.is_empty() {
            self.layout
                .retain(|id| !update.exits.iter().any(|closed| closed == id));
            if self
                .maximized
                .as_ref()
                .is_some_and(|id| update.exits.contains(id))
            {
                self.maximized = None;
            }
        }
        for (id, frame) in update.frames {
            self.frames.insert(id, frame);
        }
        self.frames
            .retain(|id, _| self.data.sessions.iter().any(|session| &session.id == id));
        self.painted
            .get_mut()
            .retain(|id, _| self.frames.contains_key(id));
        if let Some(agents) = update.agents {
            self.notify_agent_changes(&agents);
            self.agents = agents;
        }
        if let Some(task) = update.selected_task {
            self.current_task = Some(task);
        }
        if let Some(detail) = update.detail {
            if self.view == View::Tasks && self.current_task.is_none() {
                self.current_task = Some(detail.0.clone());
            }
            self.detail = Some(detail);
        }
        if let Some(diff) = update.diff {
            self.diff_model.set_files(rune_kit::diff::parse(&diff.1));
            self.diff = Some(diff);
        }
        if let Some((id, title, content, language, diff)) = update.preview {
            self.open_preview(id, title, content, language, diff);
        }
        if update.committed {
            self.git_commit_message = TextEdit::new("");
        }
        if let Some(message) = update.message {
            self.notice = Some(message);
        }
        if let Some(id) = update.focus {
            let chat = self
                .data
                .sessions
                .iter()
                .find(|session| session.id == id)
                .is_some_and(|session| session.is_chat());
            if chat {
                if self.active_chat.as_deref() != Some(id.as_str()) {
                    self.chat_input = TextEdit::new("");
                    self.chat_sections.clear();
                    self.chat_menu_draft.clear();
                    self.chat_menu_dismissed = None;
                    self.chat_queue.clear();
                    self.chat_unfollowed = false;
                    self.chat_unseen = false;
                }
                self.active_chat = Some(id.clone());
                self.set_view(View::Chat);
                self.chat_unfollowed = false;
                self.chat_unseen = false;
                self.chat_scroll = true;
                tx.focus("chat-composer-input", false);
            } else if self.view == View::Terminal {
                tx.focus(format!("terminal-{id}"), false);
            }
        }
        if self.view == View::Chat || self.active_chat.is_some() {
            self.refresh_chat_files();
        }
    }

    /// Keeps the shortcut recorder state in sync with persisted preferences without interrupting
    /// a recorder that is actively listening for a new chord.
    fn sync_shortcut_recorders(&mut self) {
        for (index, (action, _)) in crate::domain::SHORTCUTS.iter().enumerate() {
            let desired = self
                .data
                .preferences
                .shortcuts
                .get(*action)
                .and_then(|spec| design::parse_shortcut(spec));
            let replace = !self.shortcut_recorders.states[index].is_recording()
                && self.shortcut_recorders.states[index].shortcut() != desired.as_ref();
            if replace {
                self.shortcut_recorders.states[index] = ShortcutRecorderState::new(desired);
            }
        }
    }

    fn refresh_notification_permission(&mut self) {
        if self.notification_checking {
            return;
        }
        let Some(handle) = self.handle.clone() else {
            return;
        };
        self.notification_checking = true;
        rune_notify::permission(move |permission| {
            handle.update(move |state, _| {
                state.notification_permission = Some(permission);
                state.notification_checking = false;
            });
        });
    }

    fn request_notification_permission(&mut self) {
        if self.notification_checking {
            return;
        }
        let Some(handle) = self.handle.clone() else {
            return;
        };
        self.notification_checking = true;
        rune_notify::request_permission(move |permission| {
            handle.update(move |state, _| {
                state.notification_permission = Some(permission);
                state.notification_checking = false;
            });
        });
    }

    fn notify_agent_changes(&self, next: &HashMap<String, (String, Option<String>)>) {
        if self
            .notification_permission
            .is_none_or(|permission| !permission.is_allowed())
            || !rune_notify::available()
            || rune_notify::app_focused()
        {
            return;
        }
        for (id, (_, activity)) in next {
            let previous = self.agents.get(id).and_then(|(_, prior)| prior.as_deref());
            let current = activity.as_deref();
            if previous == current || !matches!(current, Some("done" | "waiting" | "error")) {
                continue;
            }
            let Some(session) = self.data.sessions.iter().find(|session| &session.id == id) else {
                continue;
            };
            let title = match current {
                Some("done") => "Agent finished",
                Some("waiting") => "Agent needs attention",
                _ => "Agent reported an error",
            };
            rune_notify::post(
                &rune_notify::Notification::new(format!("orbit-session-{id}"), title)
                    .body(session.title.clone())
                    .info("session", id.as_str()),
            );
        }
    }

    fn request(
        &mut self,
        operation: impl FnOnce(&mut Workspace) -> Result<Update> + Send + 'static,
    ) {
        if self
            .service
            .as_ref()
            .is_none_or(|service| service.send(Request::Run(Box::new(operation))).is_err())
        {
            self.notice = Some("The local Orbit workspace is unavailable".into());
        }
    }

    fn request_git(
        &mut self,
        operation: impl FnOnce(&mut Workspace) -> Result<Update> + Send + 'static,
    ) {
        if self.git_busy {
            return;
        }
        self.git_busy = true;
        if self
            .service
            .as_ref()
            .is_none_or(|service| service.send(Request::Run(Box::new(operation))).is_err())
        {
            self.git_busy = false;
            self.notice = Some("The local Orbit workspace is unavailable".into());
        }
    }

    fn change(&mut self, operation: impl FnOnce(&mut Workspace) -> Result<()> + Send + 'static) {
        self.request(move |core| {
            operation(core)?;
            Ok(Update {
                data: Some(core.data()?),
                ..Update::default()
            })
        });
    }

    fn open_palette(&mut self, tx: &mut Tx) {
        self.open_palette_from(tx, None);
    }

    fn open_palette_from(&mut self, tx: &mut Tx, origin: Option<&str>) {
        self.close_menus();
        self.palette_origin = origin.map(str::to_owned);
        self.palette.open();
        tx.instant();
    }

    fn open_new_session(&mut self) {
        self.open_new_session_for(None);
    }

    fn open_new_session_for(&mut self, project: Option<String>) {
        self.close_menus();
        self.picker_project.close();
        self.picker_agent.close();
        self.dialog = Some(dialogs::new_session(self, project));
    }

    fn open_new_chat_for(&mut self, project: Option<String>) {
        self.close_menus();
        self.picker_project.close();
        self.picker_agent.close();
        self.dialog = Some(dialogs::new_chat(self, project));
    }

    fn close_menus(&mut self) {
        for menu in self.quick_launch.values_mut() {
            menu.close();
        }
    }

    fn set_view(&mut self, view: View) {
        if view == View::Settings && self.view != View::Settings {
            self.previous_view = self.view;
        }
        if view != View::Settings {
            self.settings_sidebar = SidebarState::new(self.settings_sidebar.width);
        }
        self.view = view;
        self.close_menus();
    }

    fn set_settings_pane(&mut self, pane: panels::SettingsPane) {
        self.settings_pane = pane;
        if pane == panels::SettingsPane::Permissions {
            self.refresh_notification_permission();
        }
    }

    fn select(&mut self, scope: Scope) {
        self.request(move |core| core.select(scope));
    }

    fn navigate(&mut self, direction: isize) {
        let index = self.workspace_index.saturating_add_signed(direction);
        if index != self.workspace_index
            && let Some(scope) = self.workspace_history.get(index).cloned()
        {
            self.workspace_index = index;
            self.select(scope);
        }
    }

    fn preferences(&mut self, mutate: impl FnOnce(&mut Preferences) + Send + 'static) {
        self.change(move |core| {
            let mut preferences = core.store.preferences()?;
            mutate(&mut preferences);
            core.store.save_preferences(&preferences)
        });
    }

    fn sidebar_is_open(&self) -> bool {
        if self.panes_initialized {
            self.sidebar_pane.is_open()
        } else {
            !self.data.preferences.sidebar_collapsed
        }
    }

    fn git_is_open(&self) -> bool {
        if self.panes_initialized {
            self.git_pane.is_open()
        } else {
            self.data.preferences.git_open
        }
    }

    fn set_sidebar_open(&mut self, open: bool) {
        self.sidebar_pane.set_open(open);
        self.data.preferences.sidebar_collapsed = !open;
        self.preferences(move |prefs| prefs.sidebar_collapsed = !open);
    }

    fn set_sidebar_width(&mut self, width: f32) {
        let width = width.round().clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        self.sidebar_pane.set_width(width);
        self.data.preferences.sidebar_width = width;
        self.preferences(move |prefs| prefs.sidebar_width = width);
    }

    fn set_git_open(&mut self, open: bool) {
        self.git_pane.set_open(open);
        self.data.preferences.git_open = open;
        self.preferences(move |prefs| prefs.git_open = open);
    }

    fn save_layout(&mut self) {
        if let Some(scope) = self.scope.clone() {
            let layout = self.layout.clone();
            self.request(move |core| core.save_layout(scope, layout));
        }
    }

    fn launch(&mut self, options: Launch) {
        if let Some(scope) = self.scope.clone() {
            self.launch_in(scope, options);
        } else {
            self.dialog = Some(Dialog::new(Form::Project, &[""]));
        }
    }

    fn launch_in(&mut self, scope: Scope, mut options: Launch) {
        let same_scope = self.scope.as_ref() == Some(&scope);
        if options.task.is_none() && options.parent.is_none() && same_scope {
            options.parent = self.layout.focus.clone();
        }
        self.scope = Some(scope.clone());
        if !options.is_chat() {
            self.set_view(View::Terminal);
        } else {
            self.set_view(View::Chat);
        }
        let retry_scope = scope.clone();
        self.request(move |core| {
            match core.start(
                scope,
                Launch {
                    preset: options.preset.clone(),
                    transport: options.transport.clone(),
                    title: options.title.clone(),
                    custom: options.custom.clone(),
                    task: options.task.clone(),
                    prompt: options.prompt.clone(),
                    parent: options.parent.clone(),
                    direction: options.direction,
                    concurrent: options.concurrent,
                    picker: options.picker,
                },
            ) {
                Err(error) if error.to_string().starts_with("Another Agent Session") => {
                    options.concurrent = true;
                    Err(dialogs::ConfirmLaunch {
                        scope: retry_scope,
                        options,
                    }
                    .into())
                }
                result => result,
            }
        });
    }

    fn open_session(&mut self, id: String) {
        let Some(session) = self
            .data
            .sessions
            .iter()
            .find(|session| session.id == id)
            .cloned()
        else {
            return;
        };
        if session.is_chat() {
            self.show_session(id);
            return;
        }
        if session.resume_pending
            || (session.status == "exited"
                && matches!(
                    session.agent_state(self.agents.get(&id)),
                    Some(crate::domain::AgentState::Done | crate::domain::AgentState::Stopped)
                )
                && session.native_id.is_some())
        {
            self.request(move |core| core.restart(&id, true, false));
        } else {
            self.show_session(id);
        }
    }

    fn show_session(&mut self, id: String) {
        self.active_file_tab = None;
        let chat = self
            .data
            .sessions
            .iter()
            .find(|session| session.id == id)
            .is_some_and(|session| session.is_chat());
        if chat {
            if self.active_chat.as_deref() != Some(id.as_str()) {
                self.chat_input = TextEdit::new("");
                self.chat_sections.clear();
                self.chat_menu_draft.clear();
                self.chat_menu_dismissed = None;
                self.chat_queue.clear();
                self.chat_unfollowed = false;
                self.chat_unseen = false;
            }
            self.active_chat = Some(id.clone());
            self.set_view(View::Chat);
            self.chat_unfollowed = false;
            self.chat_unseen = false;
            self.chat_scroll = true;
            self.request(move |core| core.show_session(&id));
            return;
        }
        self.set_view(View::Terminal);
        self.request(move |core| core.show_session(&id));
    }

    fn send_chat_message(&mut self, tx: &mut Tx) {
        let Some(id) = self.active_chat.clone() else {
            self.notice = Some("Start a chat before sending a message".into());
            return;
        };
        let text = self.chat_input.text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.chat_input = TextEdit::new("");
        self.chat_menu_draft.clear();
        self.chat_menu_dismissed = None;
        self.chat_menu_index = 0;
        self.chat_unfollowed = false;
        self.chat_unseen = false;
        self.chat_scroll = true;
        let queue = self.chat_threads.get(&id).is_some_and(|thread| {
            thread.status == crate::chat::ChatStatus::Working || thread.pending_permission.is_some()
        });
        if queue {
            self.chat_queue.push(text);
        } else {
            self.request(move |core| core.send_chat(&id, &text));
        }
        tx.focus("chat-composer-input", false);
    }

    fn flush_chat_queue(&mut self) {
        let Some(id) = self.active_chat.clone() else {
            return;
        };
        let ready = self.chat_threads.get(&id).is_some_and(|thread| {
            thread.status == crate::chat::ChatStatus::Ready && thread.pending_permission.is_none()
        });
        if !ready || self.chat_queue.is_empty() {
            return;
        }
        let text = self.chat_queue.remove(0);
        self.chat_unfollowed = false;
        self.chat_unseen = false;
        self.chat_scroll = true;
        self.request(move |core| core.send_chat(&id, &text));
    }

    fn remove_queued_chat(&mut self, index: usize) {
        if index < self.chat_queue.len() {
            self.chat_queue.remove(index);
        }
    }

    fn retry_chat(&mut self, tx: &mut Tx) {
        let Some(id) = self.active_chat.clone() else {
            return;
        };
        self.chat_unfollowed = false;
        self.chat_unseen = false;
        self.chat_scroll = true;
        self.chat_sections.clear();
        self.request(move |core| core.retry_chat(&id));
        tx.focus("chat-composer-input", false);
    }

    fn dismiss_chat_turn_error(&mut self) {
        let Some(id) = self.active_chat.clone() else {
            return;
        };
        self.request(move |core| core.clear_chat_turn_error(&id));
    }

    fn jump_chat_latest(&mut self) {
        self.chat_unfollowed = false;
        self.chat_unseen = false;
        self.chat_scroll = true;
    }

    fn toggle_chat_section(&mut self, key: &str, default_open: bool) {
        let entry = self
            .chat_sections
            .entry(key.to_owned())
            .or_insert(default_open);
        *entry = !*entry;
    }

    fn refresh_chat_files(&mut self) {
        let session = self
            .active_chat
            .as_ref()
            .and_then(|id| self.data.sessions.iter().find(|session| &session.id == id));
        let project_id = session
            .map(|session| session.project_id.clone())
            .or_else(|| self.scope.as_ref().map(|scope| scope.project.clone()));
        let worktree = session
            .and_then(|session| session.worktree.clone())
            .or_else(|| self.scope.as_ref().and_then(|scope| scope.worktree.clone()));
        let Some(project) = project_id
            .as_deref()
            .and_then(|id| self.data.projects.iter().find(|project| project.id == id))
        else {
            return;
        };
        let root = worktree.unwrap_or_else(|| project.path.clone());
        if self.chat_file_root.as_ref() == Some(&root) {
            return;
        }
        self.chat_files = collect_mention_paths(&root);
        self.chat_file_root = Some(root);
    }

    fn cancel_chat(&mut self) {
        let Some(id) = self.active_chat.clone() else {
            return;
        };
        self.request(move |core| core.cancel_chat(&id));
    }

    fn respond_chat_permission(
        &mut self,
        session: String,
        request_id: serde_json::Value,
        option_id: Option<String>,
    ) {
        self.request(move |core| {
            core.respond_chat_permission(&session, request_id.clone(), option_id.clone())
        });
    }

    fn set_chat_config(&mut self, config_id: String, value: String) {
        let Some(id) = self.active_chat.clone() else {
            return;
        };
        self.request(move |core| core.set_chat_config(&id, &config_id, &value));
    }

    fn set_chat_mode(&mut self, mode_id: String) {
        let Some(id) = self.active_chat.clone() else {
            return;
        };
        self.request(move |core| core.set_chat_mode(&id, &mode_id));
    }

    fn choose_tab(&mut self, id: &str, tx: &mut Tx) {
        self.active_file_tab = None;
        self.previous_tab = self.layout.tabs.as_ref().map(|tabs| tabs.active_id.clone());
        self.maximized = None;
        self.layout.activate(id);
        self.save_layout();
        tx.scroll_into_view(format!("tab-{id}"));
        if let Some(id) = &self.layout.focus {
            tx.focus(format!("terminal-{id}"), false);
        }
    }

    fn open_preview(
        &mut self,
        id: String,
        title: String,
        content: String,
        language: String,
        diff: bool,
    ) {
        if diff {
            self.diff_model.set_files(rune_kit::diff::parse(&content));
        }
        if let Some(tab) = self.file_tabs.iter_mut().find(|tab| tab.id == id) {
            tab.title = title;
            tab.content = content;
            tab.language = language;
            tab.diff = diff;
        } else {
            self.file_tabs.push(FileTab {
                id: id.clone(),
                title,
                content,
                language,
                diff,
            });
        }
        self.active_file_tab = Some(id);
        self.notice = None;
        self.set_view(View::Terminal);
    }

    fn open_file(&mut self, path: PathBuf) {
        let Some(scope) = self.scope.as_ref() else {
            self.notice = Some("Select a project before opening files".into());
            return;
        };
        let Some(project) = self
            .data
            .projects
            .iter()
            .find(|project| project.id == scope.project)
        else {
            self.notice = Some("The selected project is unavailable".into());
            return;
        };
        let root = scope.worktree.as_deref().unwrap_or(&project.path);
        let root = match root.canonicalize() {
            Ok(root) => root,
            Err(error) => {
                self.notice = Some(format!("Cannot open project folder: {error}"));
                return;
            }
        };
        let path = match path.canonicalize() {
            Ok(path) if path.starts_with(&root) => path,
            Ok(_) => {
                self.notice = Some("This path is outside the selected project".into());
                return;
            }
            Err(error) => {
                self.notice = Some(format!("Cannot open file: {error}"));
                return;
            }
        };
        match std::fs::metadata(&path) {
            Ok(metadata) if !metadata.is_file() => {
                self.notice = Some("Select a regular file to preview".into());
                return;
            }
            Ok(metadata) if metadata.len() > 1024 * 1024 => {
                self.notice = Some("File preview is limited to 1 MiB".into());
                return;
            }
            Ok(_) => {}
            Err(error) => {
                self.notice = Some(format!("Cannot inspect file: {error}"));
                return;
            }
        }
        let file = match std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) => {
                self.notice = Some(format!("Cannot open file: {error}"));
                return;
            }
        };
        let mut bytes = Vec::new();
        if let Err(error) = file.take(1024 * 1024 + 1).read_to_end(&mut bytes) {
            self.notice = Some(format!("Cannot read file: {error}"));
            return;
        }
        if bytes.len() > 1024 * 1024 {
            self.notice = Some("File preview is limited to 1 MiB".into());
            return;
        }
        if bytes.contains(&0) {
            self.notice = Some("This file is binary".into());
            return;
        }
        let content = match String::from_utf8(bytes) {
            Ok(content) => content,
            Err(_) => {
                self.notice = Some("This file is not UTF-8 text".into());
                return;
            }
        };
        let title = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("File")
            .to_owned();
        let language = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_owned();
        self.open_preview(
            format!("file:{}", path.display()),
            title,
            content,
            language,
            false,
        );
    }

    fn close_file_tab(&mut self, id: &str) {
        self.file_tabs.retain(|tab| tab.id != id);
        if self.active_file_tab.as_deref() == Some(id) {
            self.active_file_tab = None;
        }
    }

    fn shift_tab(&mut self, direction: isize, tx: &mut Tx) {
        let session_tabs = self.layout.all_tabs();
        let tab_count = session_tabs.len() + self.file_tabs.len();
        if tab_count == 0 {
            return;
        }
        let active_index = self
            .active_file_tab
            .as_ref()
            .and_then(|active| {
                self.file_tabs
                    .iter()
                    .position(|tab| &tab.id == active)
                    .map(|index| session_tabs.len() + index)
            })
            .or_else(|| {
                let active = self
                    .layout
                    .tabs
                    .as_ref()
                    .map(|tabs| tabs.active_id.as_str())
                    .or_else(|| session_tabs.first().map(|tab| tab.id.as_str()))?;
                session_tabs.iter().position(|tab| tab.id == active)
            })
            .unwrap_or(0);
        let index = (active_index as isize + direction).rem_euclid(tab_count as isize) as usize;
        self.activate_workspace_tab(index, &session_tabs, tx);
    }

    fn select_tab(&mut self, index: usize, tx: &mut Tx) {
        let session_tabs = self.layout.all_tabs();
        self.activate_workspace_tab(index, &session_tabs, tx);
    }

    fn activate_workspace_tab(
        &mut self,
        index: usize,
        session_tabs: &[crate::layout::Tab],
        tx: &mut Tx,
    ) {
        if let Some(tab) = session_tabs.get(index) {
            if self
                .layout
                .tabs
                .as_ref()
                .is_some_and(|tabs| tabs.active_id == tab.id)
                && self.active_file_tab.is_none()
            {
                return;
            }
            self.choose_tab(&tab.id, tx);
            return;
        }
        let Some(tab) = self.file_tabs.get(index.saturating_sub(session_tabs.len())) else {
            return;
        };
        let id = tab.id.clone();
        let diff_content = tab.diff.then(|| tab.content.clone());
        if self.active_file_tab.as_deref() == Some(&id) {
            return;
        }
        self.active_file_tab = Some(id);
        self.maximized = None;
        self.set_view(View::Terminal);
        if let Some(content) = diff_content {
            self.diff_model.set_files(rune_kit::diff::parse(&content));
        }
    }

    fn shift_tab_or_pane(&mut self, direction: isize, tx: &mut Tx) {
        if self.file_tabs.is_empty() {
            self.shift_pane(direction, tx);
        } else {
            self.shift_tab(direction, tx);
        }
    }

    fn zoom(&mut self, step: i32) {
        if step == 0 {
            self.page_zoom = 0.0;
            self.tab_zoom.clear();
            self.pane_zoom.clear();
            return;
        }
        if self.view == View::Terminal
            && let Some(id) = self.focused()
        {
            *self.pane_zoom.entry(id).or_default() += step as f32;
        } else {
            self.page_zoom += step as f32;
        }
    }

    fn shift_pane(&mut self, direction: isize, tx: &mut Tx) {
        let Some(root) = &self.layout.root else {
            return;
        };
        let ids: Vec<_> = root.ids().map(str::to_owned).collect();
        let current = ids
            .iter()
            .position(|id| Some(id) == self.layout.focus.as_ref())
            .unwrap_or(0);
        let id =
            ids[(current as isize + direction).rem_euclid(ids.len() as isize) as usize].clone();
        self.layout.focus = Some(id.clone());
        self.save_layout();
        tx.focus(format!("terminal-{id}"), false);
    }

    fn resize(&mut self, id: String, rows: u16, cols: u16) {
        if self.dimensions.insert(id.clone(), (rows, cols)) != Some((rows, cols)) {
            self.request(move |core| core.resize(&id, rows, cols));
        }
    }

    fn close_pane(&mut self, id: String) {
        if self
            .data
            .sessions
            .iter()
            .any(|session| session.id == id && session.status == "running")
        {
            self.dialog = Some(Dialog::new(Form::Stop(id), &[]));
        } else {
            self.layout.retain(|session| session != id);
            self.save_layout();
        }
    }

    fn close_tab(&mut self, id: &str) {
        let Some(tab) = self.layout.all_tabs().into_iter().find(|tab| tab.id == id) else {
            return;
        };
        let sessions: Vec<String> = tab.root.ids().map(str::to_owned).collect();
        if sessions.is_empty() {
            return;
        }
        let running = sessions.iter().any(|id| {
            self.data
                .sessions
                .iter()
                .any(|session| &session.id == id && session.status == "running")
        });
        if running {
            self.dialog = Some(Dialog::new(Form::CloseTab(sessions), &[]));
        } else {
            self.close_tab_sessions(&sessions);
        }
    }

    fn close_tab_sessions(&mut self, sessions: &[String]) {
        let keep = |id: &str| !sessions.iter().any(|session| session == id);
        self.layout.retain(keep);
        if self.maximized.as_ref().is_some_and(|id| {
            !self
                .layout
                .root
                .as_ref()
                .is_some_and(|root| root.ids().any(|item| item == id))
        }) {
            self.maximized = None;
        }
        self.save_layout();
    }

    fn focused(&self) -> Option<String> {
        self.layout.focus.clone()
    }

    fn refresh_git(&mut self) {
        if let Some(scope) = self.scope.clone() {
            if self.git_busy {
                return;
            }
            self.git_busy = true;
            let sent = self.service.as_ref().is_some_and(|service| {
                service
                    .send(Request::Run(Box::new(move |core| core.git(scope))))
                    .is_ok()
            });
            if !sent {
                self.git_busy = false;
                self.notice = Some("The local Orbit workspace is unavailable".into());
            }
        }
    }

    fn error(&mut self, error: anyhow::Error) {
        self.git_busy = false;
        if let Some(value) = error.downcast_ref::<dialogs::ConfirmLaunch>() {
            self.dialog = Some(Dialog::new(Form::Concurrent(value.clone()), &[]));
        } else {
            self.ready = true;
            self.notice = Some(format!("{error:#}"));
        }
    }
}

fn service(root: PathBuf, handle: AppHandle<State>) -> Result<Sender<Request>> {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("Orbit workspace".into())
        .spawn(move || {
            let mut core = match Workspace::open(&root) {
                Ok(core) => core,
                Err(error) => {
                    handle.update(move |state, _| state.error(error));
                    return;
                }
            };
            let startup = core.startup();
            let scope = startup
                .as_ref()
                .ok()
                .and_then(|update| update.workspace.as_ref().map(|(scope, _)| scope.clone()));
            handle.update(move |state, tx| match startup {
                Ok(update) => {
                    tx.instant();
                    state.apply(update, false, tx);
                }
                Err(error) => state.error(error),
            });
            if let Some(scope) = scope {
                match core.continue_pending(&scope) {
                    Ok(update) if is_empty(&update) => {}
                    Ok(update) => handle.update(move |state, tx| state.apply(update, false, tx)),
                    Err(error) => handle.update(move |state, _| state.error(error)),
                }
            }
            let mut last_tick = Instant::now();
            loop {
                let wait = if core.has_live_work() {
                    Duration::from_millis(12).saturating_sub(last_tick.elapsed())
                } else {
                    Duration::from_secs(10)
                };
                match receive.recv_timeout(wait) {
                    Ok(Request::Run(operation)) => {
                        let result = operation(&mut core);
                        match result {
                            Ok(update) if is_empty(&update) => {}
                            Ok(update) => {
                                handle.update(move |state, tx| state.apply(update, false, tx))
                            }
                            Err(error) => handle.update(move |state, _| state.error(error)),
                        }
                    }
                    Ok(Request::Quit(cleanup)) => {
                        if let Err(error) = core.shutdown() {
                            eprintln!("Orbit shutdown: {error:#}");
                        }
                        cleanup.finish();
                        return;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        if let Err(error) = core.shutdown() {
                            eprintln!("Orbit shutdown: {error:#}");
                        }
                        return;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if core.has_live_work() && last_tick.elapsed() >= Duration::from_millis(12) {
                    last_tick = Instant::now();
                    match core.tick() {
                        Ok(update) if is_empty(&update) => {}
                        Ok(update) => handle.update(move |state, tx| state.apply(update, true, tx)),
                        Err(error) => {
                            handle.update(move |state, _| state.error(error));
                            std::thread::sleep(Duration::from_millis(200));
                        }
                    }
                }
            }
        })?;
    Ok(send)
}

fn is_empty(update: &Update) -> bool {
    update.data.is_none()
        && update.workspace.is_none()
        && update.git.is_none()
        && update.frames.is_empty()
        && update.agents.is_none()
        && update.detail.is_none()
        && update.selected_task.is_none()
        && update.diff.is_none()
        && update.preview.is_none()
        && update.chats.is_empty()
        && !update.committed
        && update.exits.is_empty()
        && !update.cleared_history
        && !update.reset_scope
        && update.focus.is_none()
        && update.message.is_none()
}

fn collect_mention_paths(root: &Path) -> Vec<(String, bool)> {
    let mut entries = Vec::new();
    collect_mention_dir(root, root, 0, &mut entries);
    entries.sort_by_key(|(path, _)| path.to_lowercase());
    entries.truncate(600);
    entries
}

fn collect_mention_dir(
    root: &Path,
    directory: &Path,
    depth: usize,
    entries: &mut Vec<(String, bool)>,
) {
    if depth > 4 || entries.len() >= 600 {
        return;
    }
    let Ok(children) = std::fs::read_dir(directory) else {
        return;
    };
    let mut children: Vec<_> = children.flatten().collect();
    children.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
    for child in children {
        if entries.len() >= 600 {
            break;
        }
        let name = child.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.')
            || matches!(
                name.as_ref(),
                "node_modules" | "target" | "dist" | "build" | "vendor" | "coverage"
            )
        {
            continue;
        }
        let Ok(kind) = child.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        let path = child.path();
        let Some(relative) = path.strip_prefix(root).ok().and_then(|path| path.to_str()) else {
            continue;
        };
        if kind.is_dir() {
            entries.push((relative.to_owned(), true));
            collect_mention_dir(root, &path, depth + 1, entries);
        } else if kind.is_file() {
            entries.push((relative.to_owned(), false));
        }
    }
}

fn color_scheme(theme: &str) -> rune::ColorScheme {
    match theme {
        "dark" => rune::ColorScheme::Dark,
        "light" => rune::ColorScheme::Light,
        _ => rune::ColorScheme::System,
    }
}

fn poll(s: &mut State, _now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.chat_scroll {
        s.chat_scroll = false;
        if !s.chat_unfollowed {
            tx.scroll_into_view("chat-end");
        }
    }
    if s.panes_initialized && s.sidebar_pane.is_open() == s.data.preferences.sidebar_collapsed {
        let collapsed = !s.sidebar_pane.is_open();
        s.data.preferences.sidebar_collapsed = collapsed;
        s.preferences(move |prefs| prefs.sidebar_collapsed = collapsed);
        changed = true;
    }
    changed
}

fn focus_changed(s: &mut State, focused: bool, _: &mut Tx) {
    if focused && s.view == View::Settings && s.settings_pane == panels::SettingsPane::Permissions {
        s.refresh_notification_permission();
    }
}

pub fn run(root: PathBuf) {
    rune::set_app_id("com.raxza.orbit.ade");
    let app = App::new(AppSpec::<State> {
        min_size: Some(anomaly_rune_ui::WINDOW.min),
        fonts: design::fonts(),
        families: design::families(),
        scenes: &[
            ("settings", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::Appearance;
                s.sync_shortcut_recorders();
            }),
            ("settings-agents", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::Executables;
            }),
            ("settings-commands", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::QuickCommands;
            }),
            ("settings-shortcuts", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::Shortcuts;
                s.sync_shortcut_recorders();
            }),
            ("settings-history", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::History;
            }),
            ("settings-permissions", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::Permissions;
            }),
            ("settings-about", |s| {
                s.view = View::Settings;
                s.settings_pane = panels::SettingsPane::About;
            }),
            ("tasks", |s| s.view = View::Tasks),
            ("control", |s| s.view = View::Control),
            ("tabs", |s| {
                s.layout.root = Some(crate::layout::Node::Pane {
                    pane_id: "pane-1".into(),
                    session_id: "session-1".into(),
                });
                s.layout.focus = Some("session-1".into());
                s.layout.tabs = Some(crate::layout::Tabs {
                    active_id: "tab-1".into(),
                    active_title: Some("Shell 1".into()),
                    active_custom_title: Some(true),
                    active_index: 0,
                    parked: vec![crate::layout::Tab {
                        id: "tab-2".into(),
                        custom_title: Some(true),
                        title: Some("Build logs".into()),
                        root: crate::layout::Node::Pane {
                            pane_id: "pane-2".into(),
                            session_id: "session-2".into(),
                        },
                        focus: Some("session-2".into()),
                    }],
                });
            }),
            ("new-session", |s| {
                s.dialog = Some(dialogs::new_session(s, None))
            }),
            ("new-session-picker", |s| {
                s.dialog = Some(dialogs::new_session(s, None));
                let options = launch_menu::LAUNCH_PRESETS
                    .iter()
                    .map(|preset| {
                        anomaly_rune_ui::PickerOption::new(*preset, crate::agent::label(preset))
                            .icon(design::provider_glyph(preset))
                    })
                    .collect::<Vec<_>>();
                s.picker_agent.open(&options, Some("codex"));
            }),
            ("project-dialog", |s| {
                s.dialog = Some(Dialog::new(Form::Project, &[""]))
            }),
            ("palette", |s| s.palette.open()),
        ],
        poll: Some(poll),
        ..AppSpec::new("Orbit", (1310.0, 820.0), State::default, view)
    })
    .chrome(Chrome {
        full_size_content: true,
        traffic_lights: Some((25.0, 25.0)),
        drag_regions: true,
    })
    .window_options(
        WindowOptions::default()
            .min_size(anomaly_rune_ui::WINDOW.min)
            .resizable(true),
    )
    .maximized(true)
    .on_focus(focus_changed)
    .on_key_capture(shortcut)
    .on_ime(terminal::ime)
    .on_quit_cleanup(Duration::from_secs(4), |state, cleanup, _| {
        if let Some(service) = state.service.take() {
            if let Err(mpsc::SendError(Request::Quit(cleanup))) =
                service.send(Request::Quit(cleanup))
            {
                cleanup.finish();
            }
        } else {
            cleanup.finish();
        }
    })
    .menu_item(rune::MenuItem::about("About Orbit", |s, _| {
        s.set_view(View::Settings);
        s.settings_pane = panels::SettingsPane::About;
    }))
    .color_scheme(rune::ColorScheme::Dark)
    .settle_ready(Duration::from_secs(3), |state| {
        state.ready || state.notice.is_some()
    });
    let handle = app.handle();
    app.init(move || {
        let mut state = State {
            handle: Some(handle.clone()),
            sidebar_pane: PaneState::new(SIDEBAR_DEFAULT_WIDTH)
                .range(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH),
            git_pane: PaneState::new(INSPECTOR_DEFAULT_WIDTH)
                .range(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
                .collapsed(),
            settings_sidebar: SidebarState::new(DensityProfile::Workspace.metrics().sidebar_w),
            ..State::default()
        };
        match service(root, handle) {
            Ok(worker) => state.service = Some(worker),
            Err(error) => state.error(error),
        }
        state.refresh_notification_permission();
        state
    })
    .run();
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    text(value.into())
        .font(rune::TextStyle::new(size, weight))
        .color(color)
}

fn scroll(key: &str, body: El) -> El {
    col()
        .key(key)
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .scroll(rune::ScrollSpec::default())
        .child(body)
}

fn notice_banner(s: &State, p: Paint) -> Option<El> {
    let notice = s.notice.as_ref()?;
    let lower = notice.to_ascii_lowercase();
    let is_error = lower.contains("error")
        || lower.contains("unavailable")
        || lower.contains("failed")
        || lower.contains("cannot");
    let (tone, title) = if is_error {
        (Tone::Danger, "Orbit could not complete that action")
    } else {
        (Tone::Accent, "Notice")
    };
    Some(
        row()
            .key("status-notice")
            .w_full()
            .px(p.m.row_px)
            .pb(8.0)
            .center_y()
            .gap(6.0)
            .child(
                Callout::new("orbit-notice-callout", tone, title)
                    .description(notice.clone())
                    .role("status")
                    .build(p)
                    .grow(1.0),
            )
            .child(
                design::icon_control(&icons::CLOSE, "Dismiss notice")
                    .on_press(|s: &mut State| s.notice = None)
                    .build(p.k),
            ),
    )
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    cx.keyboard_focus_only();
    let dark = match state.data.preferences.theme.as_str() {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    };
    let p = Paint::from_cx(cx, dark, DensityProfile::Workspace);
    let mut layer = Vec::new();
    let shell = if state.view == View::Settings {
        settings_shell(state, &p, cx)
    } else {
        workspace_shell(state, &p, cx, &mut layer)
    };
    dialogs::mount(state, &p, &mut layer);
    if state.palette.is_open() {
        let mut palette = CommandPalette::new(
            &state.palette,
            palette_items(state),
            |s: &mut State| &mut s.palette,
            run_palette_item,
        )
        .placeholder("Jump to a session, task, or command…")
        .clear_query_on_escape(true);
        if let Some(origin) = &state.palette_origin {
            palette = palette.focus_return(origin.clone());
        }
        palette.mount(p, &mut layer);
    }
    rune_kit::root(shell, layer)
}

fn workspace_shell(state: &State, p: &Paint, cx: &Cx<State>, layer: &mut Vec<El>) -> El {
    let mut sidebar_pane = if state.panes_initialized {
        state.sidebar_pane
    } else {
        PaneState::new(state.data.preferences.sidebar_width)
            .range(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
    };
    if !state.panes_initialized {
        sidebar_pane.set_open(!state.data.preferences.sidebar_collapsed);
    }
    let mut inspector_pane = if state.panes_initialized {
        state.git_pane
    } else {
        PaneState::new(INSPECTOR_DEFAULT_WIDTH)
            .range(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
            .collapsed()
    };
    if !state.panes_initialized {
        inspector_pane.set_open(state.data.preferences.git_open);
    }
    let mut main = col()
        .key("workspace-main")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(p.k.c.bg_base);
    if let Some(notice) = notice_banner(state, *p) {
        main = main.child(notice);
    }
    main = main.child(
        match state.view {
            View::Terminal => terminal::workspace(state, *p),
            View::Chat => panels::chat(state, *p, cx.window_width() < 900.0),
            View::Tasks => panels::tasks(state, *p, cx.window_width() < 980.0),
            View::Control => panels::control(state, *p),
            View::Settings => unreachable!("settings uses its own shell"),
        }
        .key("active-surface")
        .grow(1.0)
        .min_h(0.0),
    );
    let sidebar_visible = sidebar_pane.is_open();
    let sidebar_width = sidebar_pane.width();
    let sidebar_resizing = sidebar_pane.is_resizing();
    let sidebar = panels::sidebar(state, *p, layer);
    let toolbar = chrome::toolbar(state, *p, layer);
    let split = SplitView::new(main)
        .key("orbit-shell")
        .pane_keys(
            "orbit-sidebar-pane",
            "orbit-main-pane",
            "orbit-inspector-pane",
        )
        .grip_keys("orbit-sidebar-grip", "orbit-inspector-grip")
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        .sidebar_padding(8.0, 8.0)
        .region_labels("Orbit navigation", "Orbit inspector")
        .sidebar_toggle(
            SidebarToggle::new()
                .labels("Show sidebar", "Hide sidebar")
                .shortcut("⌘B"),
        )
        .sidebar_peek(
            SidebarPeek::new()
                .edge(16.0, Duration::from_millis(40))
                .toggle_delay(Duration::from_millis(80))
                .below(56.0)
                .hold(15.0, Duration::from_millis(100)),
        )
        .toolbar(toolbar)
        .sidebar(&sidebar_pane, |s: &mut State| &mut s.sidebar_pane, sidebar)
        .on_sidebar_width_change(|s: &mut State, width| s.set_sidebar_width(width))
        .inspector(
            &inspector_pane,
            |s: &mut State| &mut s.git_pane,
            panels::inspector::inspector(state, *p),
        )
        .on_inspector_width_change(|s: &mut State, width| s.git_pane.set_width(width))
        .reduced_motion(cx.is_reduced_motion())
        .grip_tab_stop(true)
        .pane_motion(
            PaneMotion::new()
                .spring(rune::Spring::new(0.3, 0.0))
                .scale_with_width(480.0, 0.15, 0.3)
                .fade_tail(0.15),
        )
        .main_min_width(240.0)
        .build(p.k);
    let rail = panels::inspector::activity_rail(state, *p);
    let fixed = chrome::fixed_controls(
        state,
        *p,
        cx,
        sidebar_visible,
        sidebar_width,
        sidebar_resizing,
    );
    el().key("workspace-window")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(p.k.c.bg_deep)
        .child(
            row()
                .key("workspace-shell-row")
                .w_full()
                .h_full()
                .min_w(0.0)
                .min_h(0.0)
                .child(
                    col()
                        .key("workspace-shell-slot")
                        .grow(1.0)
                        .min_w(0.0)
                        .min_h(0.0)
                        .h_full()
                        .child(split),
                )
                .child(rail),
        )
        .children(fixed)
}

fn settings_shell(state: &State, p: &Paint, _cx: &Cx<State>) -> El {
    let style = ShellStyle::FloatingPanel;
    let pane = state.settings_pane;
    let mut content = col().key("settings-page").w_full().gap(p.m.section_gap);
    if let Some(notice) = notice_banner(state, *p) {
        content = content.child(notice);
    }
    content = content.child(panels::settings_page(state, *p));
    let body = content;
    let mut nav = vec![
        anomaly_rune_ui::NavItem::new("settings-back", &icons::CHEVRON_LEFT, "Back to workspace")
            .shell(style)
            .on_press(|s: &mut State| s.set_view(s.previous_view))
            .build(*p),
        anomaly_rune_ui::nav_group(*p, "settings-group", "Settings"),
    ];
    for item in panels::SettingsPane::ALL {
        nav.push(
            anomaly_rune_ui::NavItem::new(
                format!("settings-nav-{}", item.key()),
                item.icon(),
                item.title(),
            )
            .selected(state.settings_pane == item)
            .shell(style)
            .on_press(move |s: &mut State| s.set_settings_pane(item))
            .build(*p),
        );
    }
    let footer = text(format!(
        "Version {} · native ADE",
        env!("CARGO_PKG_VERSION")
    ))
    .key("settings-version")
    .font(p.tabular(p.meta()))
    .color(p.faint())
    .px(p.m.sidebar_px);
    SettingsShell::new(pane.title(), body)
        .style(style)
        .compact_head(
            el().key("compact-settings-clear")
                .w(0.0)
                .h(0.0)
                .a11y_hidden(),
        )
        .nav(nav)
        .foot(footer)
        .sidebar(&state.settings_sidebar, |s: &mut State| {
            &mut s.settings_sidebar
        })
        .build(*p)
}

fn palette_items(state: &State) -> Vec<PaletteItem> {
    let mut items = Vec::new();
    for (preset, name) in PRESETS {
        let keys = if preset == "shell" {
            shortcut_legends(state, "newSession")
        } else {
            Vec::new()
        };
        let missing = preset != "shell"
            && preset != "custom"
            && state
                .data
                .providers
                .get(preset)
                .is_some_and(Option::is_none);
        let title = if preset == "custom" {
            "Run a command…".to_owned()
        } else {
            format!("Run {name}")
        };
        let mut item = PaletteItem::new(format!("launch:{preset}"), title, "Agents")
            .icon(if preset == "custom" {
                &icons::CODE
            } else {
                design::provider_glyph(preset)
            })
            .aliases(&["launch", "new", "start"]);
        if !keys.is_empty() {
            let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            item = item.keys(&refs);
        }
        if missing {
            item = item.subtitle("Configure executable");
        }
        items.push(item);
        if matches!(preset, "codex" | "claude") {
            items.push(
                PaletteItem::new(
                    format!("resume:{preset}"),
                    format!("{name} resume picker"),
                    "Agents",
                )
                .icon(&icons::RESET)
                .aliases(&["continue", "conversation"]),
            );
        }
    }
    items.push(
        PaletteItem::new("workspace:new-session", "New session…", "Workspace")
            .icon(&icons::PLUS)
            .aliases(&["terminal", "shell", "agent"]),
    );
    items.push(
        PaletteItem::new("workspace:new-chat", "New Agent Chat…", "Chat")
            .icon(&icons::SPEECH_BUBBLE)
            .aliases(&["agent", "chat", "acp"]),
    );
    for (preset, name) in PRESETS {
        if !crate::agent::is_provider(preset) {
            continue;
        }
        items.push(
            PaletteItem::new(
                format!("chat:{preset}"),
                format!("Chat with {name}"),
                "Chat",
            )
            .icon(design::provider_glyph(preset))
            .aliases(&["agent", "chat", "acp", "launch"]),
        );
    }
    for command in &state.data.commands {
        if command.project_id.as_ref().is_none_or(|project| {
            state
                .scope
                .as_ref()
                .is_some_and(|scope| &scope.project == project)
        }) {
            items.push(
                PaletteItem::new(
                    format!("command:{}", command.id),
                    command.label.clone(),
                    "Quick commands",
                )
                .subtitle("Quick command")
                .icon(&icons::CODE),
            );
        }
    }
    items.push(
        PaletteItem::new(
            "workspace:open-project",
            "Open project folder…",
            "Workspace",
        )
        .icon(&icons::FOLDER)
        .aliases(&["add", "project", "folder"]),
    );
    if state.scope.is_some() {
        items.push(
            PaletteItem::new("workspace:new-worktree", "New worktree…", "Workspace")
                .icon(&icons::BRANCH)
                .aliases(&["branch", "git"]),
        );
    }
    for (id, title, icon, action) in [
        ("view:terminal", "Terminal", &icons::TERMINAL, "Terminal"),
        ("view:chat", "Agent Chat", &icons::SPEECH_BUBBLE, "Chat"),
        ("view:tasks", "Tasks", &icons::CHECKLIST, "Tasks"),
        ("view:control", "Control Center", &icons::STATUS, "Control"),
        (
            "view:settings",
            "Settings",
            &icons::SETTINGS_GEAR,
            "Settings",
        ),
    ] {
        let keys = shortcut_legends(state, action);
        let mut item = PaletteItem::new(id, title, "Navigation").icon(icon);
        if !keys.is_empty() {
            let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            item = item.keys(&refs);
        }
        items.push(item);
    }
    items
}

fn shortcut_legends(state: &State, action: &str) -> Vec<String> {
    state
        .data
        .preferences
        .shortcuts
        .get(action)
        .filter(|spec| !spec.trim().is_empty())
        .map(|spec| design::chord_legends(spec))
        .unwrap_or_default()
}

fn run_palette_item(s: &mut State, id: &str, tx: &mut Tx) {
    if let Some(preset) = id.strip_prefix("launch:") {
        if preset == "custom" {
            s.dialog = Some(Dialog::new(Form::Custom, &[""]));
        } else {
            s.launch(Launch {
                preset: preset.into(),
                ..Launch::default()
            });
        }
    } else if let Some(preset) = id.strip_prefix("resume:") {
        s.launch(Launch {
            preset: preset.into(),
            picker: true,
            ..Launch::default()
        });
    } else if let Some(command_id) = id.strip_prefix("command:") {
        if let Some(command) = s
            .data
            .commands
            .iter()
            .find(|command| command.id == command_id)
        {
            s.launch(Launch {
                preset: "custom".into(),
                custom: Some(command.command.clone()),
                ..Launch::default()
            });
        }
    } else if id == "workspace:open-project" {
        dialogs::open_folder(s, tx);
    } else if id == "workspace:new-worktree" {
        s.dialog = Some(Dialog::new(Form::Worktree, &["", "HEAD"]));
    } else if id == "workspace:new-session" {
        s.open_new_session_for(None);
    } else if id == "workspace:new-chat" {
        s.open_new_chat_for(None);
    } else if let Some(preset) = id.strip_prefix("chat:") {
        s.launch(Launch {
            preset: preset.into(),
            transport: "chat".into(),
            ..Launch::default()
        });
    } else if id == "view:terminal" {
        s.set_view(View::Terminal);
    } else if id == "view:chat" {
        s.set_view(View::Chat);
    } else if id == "view:tasks" {
        s.set_view(View::Tasks);
    } else if id == "view:control" {
        s.set_view(View::Control);
    } else if id == "view:settings" {
        s.set_view(View::Settings);
    }
}

fn shortcut(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let palette_toggle = s
        .data
        .preferences
        .shortcuts
        .get("palette")
        .and_then(|spec| design::parse_chord(spec))
        .is_some_and(|chord| chord.matches_tx(event, tx));
    if s.palette.is_open() {
        if palette_toggle {
            s.palette.toggle();
            tx.instant();
            return true;
        }
        return false;
    }
    if s.dialog.is_some() {
        return false;
    }
    let action = s
        .data
        .preferences
        .shortcuts
        .iter()
        .find_map(|(action, binding)| {
            let chord = design::parse_chord(binding)?;
            chord.matches_tx(event, tx).then(|| action.clone())
        });
    let Some(action) = action else {
        return false;
    };
    match action.as_str() {
        "palette" => s.open_palette(tx),
        "newSession" => s.open_new_session(),
        "search" if s.view == View::Terminal => {
            if let Some(id) = s.focused() {
                s.dialog = Some(Dialog::new(Form::Find(id), &[""]));
            }
        }
        "splitRight" | "splitDown" if s.view == View::Terminal => s.launch(Launch {
            preset: "shell".into(),
            direction: Some(if action == "splitRight" {
                Direction::Horizontal
            } else {
                Direction::Vertical
            }),
            ..Launch::default()
        }),
        "nextPane" => s.shift_tab_or_pane(1, tx),
        "previousPane" => s.shift_tab_or_pane(-1, tx),
        "nextTab" => s.shift_tab(1, tx),
        "previousTab" => s.shift_tab(-1, tx),
        "selectTab1" => s.select_tab(0, tx),
        "selectTab2" => s.select_tab(1, tx),
        "selectTab3" => s.select_tab(2, tx),
        "selectTab4" => s.select_tab(3, tx),
        "selectTab5" => s.select_tab(4, tx),
        "selectTab6" => s.select_tab(5, tx),
        "selectTab7" => s.select_tab(6, tx),
        "selectTab8" => s.select_tab(7, tx),
        "selectTab9" => s.select_tab(8, tx),
        "recentTab" => {
            if let Some(tab) = s.previous_tab.clone() {
                s.choose_tab(&tab, tx);
            }
        }
        "workspaceBack" => s.navigate(-1),
        "workspaceForward" => s.navigate(1),
        "maximize" => {
            s.maximized = if s.maximized.is_some() {
                None
            } else {
                s.focused()
            }
        }
        "fullscreen" => tx.toggle_full_screen(),
        "closePane" => {
            if let Some(id) = s.focused() {
                s.close_pane(id);
            }
        }
        "renameTab" => {
            let title = terminal::tab_title(s);
            s.dialog = Some(Dialog::new(Form::RenameTab, &[&title]));
        }
        "zoomIn" => s.zoom(1),
        "zoomOut" => s.zoom(-1),
        "zoomReset" => s.zoom(0),
        "sidebar" => s.set_sidebar_open(!s.sidebar_is_open()),
        "git" => {
            s.refresh_git();
            s.set_git_open(!s.git_is_open());
        }
        "settings" => s.set_view(if s.view == View::Settings {
            s.previous_view
        } else {
            View::Settings
        }),
        _ => return false,
    }
    true
}
