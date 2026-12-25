use super::*;
use crate::{
    agent,
    chat::{
        self, ChatCommand, ChatEntry, ChatRole, ChatStatus, ChatThread, ConfigOption,
        PendingPermission, PlanEntry, ToolContent, ToolState, provider as chat_provider,
        summary::{
            self, DiffKind, DiffLine, describe_tool, diff_lines, first_change, format_token_count,
            format_turn_duration, summarize_activity, tool_diff_info,
        },
    },
    domain::Session,
};
use anomaly_rune_ui::{Button, ButtonSize, ButtonTone, Callout, StatusPill, Tone};
use design::{divider_h, icons, provider_glyph};
use rune::{Align, Color, Key, KeyEvent, PopupItem, PopupMenu, TextStyle, Tx, col, el, row, text};
use rune_kit::{Markdown, TextArea};

const THREAD_WIDTH: f32 = 768.0;
const MAX_DIFF_LINES: usize = 300;
const DIFF_COLLAPSED_ROWS: usize = 4;

pub(in crate::ui) fn chat(s: &State, p: Paint, compact: bool) -> El {
    let session = s
        .active_chat
        .as_deref()
        .and_then(|id| s.data.sessions.iter().find(|session| session.id == id));
    let fallback = ChatThread {
        status: ChatStatus::Connecting,
        ..ChatThread::default()
    };
    let thread = s
        .active_chat
        .as_deref()
        .and_then(|id| s.chat_threads.get(id))
        .unwrap_or(&fallback);
    col()
        .key("agent-chat")
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .fill(p.k.c.bg_base)
        .child(chat_header(s, p, session, thread, compact))
        .child(
            col()
                .key("chat-surface")
                .grow(1.0)
                .min_h(0.0)
                .min_w(0.0)
                .w_full()
                .child(match session {
                    Some(session) => conversation(session, thread, s, p),
                    None => chat_empty(s, p),
                }),
        )
}

fn chat_header(
    s: &State,
    p: Paint,
    session: Option<&Session>,
    thread: &ChatThread,
    compact: bool,
) -> El {
    let provider = session
        .map(|session| terminal::provider_name(s, session))
        .unwrap_or("opencode");
    let mut bar = row()
        .key("chat-header")
        .w_full()
        .h(p.m.row_h + 14.0)
        .center_y()
        .gap(10.0)
        .px(16.0)
        .fill(p.k.c.bg_base)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.k.c.border_muted)
        .child(
            el().size(28.0, 28.0)
                .radius(p.m.radii.md)
                .fill(p.k.c.layer_01)
                .border(1.0, p.k.c.border_weak)
                .center()
                .a11y_hidden()
                .child(rune::icon(provider_glyph(provider), 16.0).color(p.accent())),
        );
    let mut copy = col().gap(1.0).min_w(0.0).grow(1.0);
    if let Some(session) = session {
        let title = thread
            .title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(&session.title);
        copy = copy.child(label(title, 15.0, 620.0, p.k.c.text_strong).truncate());
        let mut subtitle = vec![agent::label(provider).to_owned()];
        if let Some(project) = s
            .data
            .projects
            .iter()
            .find(|project| project.id == session.project_id)
        {
            subtitle.push(project.name.clone());
        }
        if let Some(worktree) = session.worktree.as_ref().and_then(|path| path.file_name()) {
            subtitle.push(format!("worktree {}", worktree.to_string_lossy()));
        }
        if !compact && let Some(task) = session.task_id.as_deref() {
            subtitle.push(format!("task {task}"));
        }
        copy = copy.child(
            label(subtitle.join(" · "), 11.0, 460.0, p.faint())
                .truncate()
                .help(session.cwd.display().to_string()),
        );
    } else {
        copy = copy
            .child(label("Agent Chat", 15.0, 620.0, p.k.c.text_strong))
            .child(label(
                "Provider-agnostic coding-agent conversations",
                11.0,
                460.0,
                p.faint(),
            ));
    }
    bar = bar.child(copy).child(status_pill(thread.status, p));
    if let Some(session) = session {
        let preset = provider.to_owned();
        let title = session.title.clone();
        let scope = Scope {
            project: session.project_id.clone(),
            worktree: session.worktree.clone(),
        };
        bar = bar.child(
            Button::new("Terminal")
                .icon(&icons::TERMINAL)
                .tone(ButtonTone::GhostMuted)
                .size(ButtonSize::Small)
                .help("Open this agent in a terminal session")
                .on_press(move |s: &mut State| {
                    s.launch_in(
                        scope.clone(),
                        Launch {
                            preset: preset.clone(),
                            title: Some(title.clone()),
                            ..Launch::default()
                        },
                    );
                })
                .build(p)
                .key("chat-open-terminal"),
        );
    }
    bar.child(
        Button::new("New chat")
            .icon(&icons::PLUS)
            .tone(ButtonTone::Neutral)
            .size(ButtonSize::Small)
            .on_press(|s: &mut State| s.open_new_chat_for(None))
            .build(p)
            .key("chat-new"),
    )
}

fn status_pill(status: ChatStatus, p: Paint) -> El {
    StatusPill::new(status.label())
        .tone(match status {
            ChatStatus::Connecting | ChatStatus::Working => Tone::Accent,
            ChatStatus::Ready => Tone::Muted,
            ChatStatus::Attention => Tone::Warning,
            ChatStatus::Error => Tone::Danger,
            ChatStatus::Stopped => Tone::Muted,
        })
        .dot(true)
        .compact(true)
        .build(p)
        .key("chat-status")
}

fn chat_empty(s: &State, p: Paint) -> El {
    let project = s.data.projects.iter().find(|project| {
        !project.archived
            && s.scope
                .as_ref()
                .is_some_and(|scope| scope.project == project.id)
    });
    let heading = project
        .map(|project| format!("What should we do in {}?", project.name))
        .unwrap_or_else(|| "What should we do?".into());
    let description = if project.is_some() {
        "Choose a coding agent to start a native ACP conversation. Transcripts stay local and link to tasks, sessions, and workspaces."
    } else {
        "Open a project folder before starting an Agent Chat."
    };
    let mut actions = col().items_center().gap(12.0);
    if let Some(project) = project {
        let project_id = project.id.clone();
        let mut providers = row().center_y().gap(8.0).scroll_x();
        for provider in chat_provider::PROVIDERS {
            let available = chat_available(s, provider);
            let scope = s.scope.clone();
            let preset = provider.to_owned();
            providers = providers.child(
                Button::new(format!("Chat with {}", agent::label(provider)))
                    .icon(provider_glyph(provider))
                    .tone(ButtonTone::Neutral)
                    .size(ButtonSize::Small)
                    .disabled(!available)
                    .help(if available {
                        "Start an Agent Chat through ACP"
                    } else {
                        "This agent's ACP launcher is not installed"
                    })
                    .on_press(move |s: &mut State| {
                        if let Some(scope) = scope.clone() {
                            s.launch_in(
                                scope,
                                Launch {
                                    preset: preset.clone(),
                                    transport: "chat".into(),
                                    ..Launch::default()
                                },
                            );
                        }
                    })
                    .build(p)
                    .key(format!("chat-empty-{provider}")),
            );
        }
        actions = actions.child(providers).child(
            Button::new("New chat…")
                .icon(&icons::SPEECH_BUBBLE)
                .tone(ButtonTone::GhostMuted)
                .size(ButtonSize::Small)
                .on_press(move |s: &mut State| s.open_new_chat_for(Some(project_id.clone())))
                .build(p)
                .key("chat-empty-new"),
        );
    } else {
        actions = actions.child(
            Button::new("Open Folder…")
                .icon(&icons::FOLDER)
                .tone(ButtonTone::Primary)
                .size(ButtonSize::Regular)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.dialog = None;
                    super::dialogs::open_folder(s, tx);
                })
                .build(p)
                .key("chat-empty-open-folder"),
        );
    }
    col()
        .key("chat-empty-shell")
        .w_full()
        .h_full()
        .min_h(0.0)
        .center()
        .child(
            col()
                .key("chat-start")
                .items_center()
                .gap(18.0)
                .px(24.0)
                .max_w(p.m.content_max)
                .child(design::brand_logo(p, 56.0))
                .child(
                    text(heading)
                        .key("chat-start-heading")
                        .font(TextStyle::new(22.0, 480.0).lh(28.0))
                        .color(p.text())
                        .align(Align::Center)
                        .wrap(),
                )
                .child(
                    text(description)
                        .key("chat-start-description")
                        .font(p.description())
                        .color(p.muted())
                        .align(Align::Center)
                        .wrap()
                        .max_w(460.0),
                )
                .child(actions),
        )
}

fn chat_available(s: &State, provider: &str) -> bool {
    match chat_provider::command_spec(&s.data.preferences, provider) {
        Ok((binary, _)) => agent::resolve(&binary).is_some(),
        Err(_) => false,
    }
}

fn conversation(session: &Session, thread: &ChatThread, s: &State, p: Paint) -> El {
    let provider = terminal::provider_name(s, session);
    let mut shell = col()
        .key("chat-conversation")
        .w_full()
        .h_full()
        .min_h(0.0)
        .min_w(0.0)
        .child(
            transcript(session, thread, provider, s, p)
                .grow(1.0)
                .min_h(0.0),
        );
    if s.chat_unfollowed {
        shell = shell.child(
            row()
                .key("chat-jump-row")
                .w_full()
                .justify_center()
                .pb(4.0)
                .child(
                    Button::new(if s.chat_unseen {
                        "New activity · Jump to latest"
                    } else {
                        "Jump to latest"
                    })
                    .icon(&icons::ARROW_DOWN_TO_LINE)
                    .tone(ButtonTone::Neutral)
                    .size(ButtonSize::Small)
                    .on_press(|s: &mut State, _: &mut Tx| s.jump_chat_latest())
                    .build(p)
                    .key("chat-jump-latest"),
                ),
        );
    }
    shell.child(composer(session, thread, provider, s, p))
}

fn transcript(session: &Session, thread: &ChatThread, provider: &str, s: &State, p: Paint) -> El {
    let project_name = s
        .data
        .projects
        .iter()
        .find(|project| project.id == session.project_id)
        .map(|project| project.name.clone())
        .unwrap_or_else(|| "this folder".into());
    if thread.entries.is_empty() {
        let content = match thread.status {
            ChatStatus::Connecting => col()
                .key("chat-connecting")
                .items_center()
                .gap(14.0)
                .child(design::brand_logo(p, 52.0))
                .child(
                    label(
                        format!("Connecting to {}…", agent::label(provider)),
                        15.0,
                        540.0,
                        p.text(),
                    )
                    .key("chat-connecting-title"),
                )
                .child(label(
                    "Starting the agent's ACP session for this project.",
                    12.0,
                    440.0,
                    p.muted(),
                )),
            _ => col()
                .key("chat-start-hero")
                .items_center()
                .gap(18.0)
                .px(24.0)
                .child(design::brand_logo(p, 56.0))
                .child(
                    text(format!("What should we do in {project_name}?"))
                        .key("chat-start-heading")
                        .font(TextStyle::new(22.0, 480.0).lh(28.0))
                        .color(p.text())
                        .align(Align::Center)
                        .wrap(),
                )
                .child(
                    text(format!("{} is ready over ACP.", agent::label(provider)))
                        .key("chat-start-description")
                        .font(p.meta())
                        .color(p.faint())
                        .align(Align::Center),
                ),
        };
        return col()
            .key("chat-transcript")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .items_center()
            .justify_center()
            .child(content);
    }
    let active = matches!(thread.status, ChatStatus::Working | ChatStatus::Attention);
    let mut inner = col()
        .w(THREAD_WIDTH)
        .max_w_frac(1.0)
        .gap(2.0)
        .py(24.0)
        .px(18.0);
    for item in render_turns(thread, active, s, p) {
        inner = inner.child(item);
    }
    inner = inner.child(el().key("chat-end").w_full().h(1.0).a11y_hidden());
    col()
        .key("chat-transcript")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .on_wheel(|s: &mut State, event, _| {
            if event.dy > 0.0 {
                s.chat_unfollowed = true;
            } else if event.dy < 0.0 {
                s.chat_unfollowed = false;
            }
            false
        })
        .scroll(rune::ScrollSpec::default())
        .child(
            col()
                .key("chat-transcript-inner")
                .w_full()
                .items_center()
                .child(inner),
        )
}

fn render_turns(thread: &ChatThread, active: bool, s: &State, p: Paint) -> Vec<El> {
    let entries: Vec<&ChatEntry> = thread.entries.iter().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < entries.len() {
        let entry = entries[index];
        if entry.role == ChatRole::User {
            out.push(user_entry(entry, p));
            index += 1;
            let start = index;
            while index < entries.len() && entries[index].role != ChatRole::User {
                index += 1;
            }
            let turn = &entries[start..index];
            let is_last = index == entries.len();
            out.extend(flush_turn(
                Some(entry),
                turn,
                active && is_last,
                is_last,
                thread,
                s,
                p,
            ));
        } else if entry.role == ChatRole::Notice {
            out.push(notice_entry(entry, p));
            index += 1;
        } else {
            let start = index;
            while index < entries.len()
                && entries[index].role != ChatRole::User
                && entries[index].role != ChatRole::Notice
            {
                index += 1;
            }
            let turn = &entries[start..index];
            let is_last = index == entries.len();
            out.extend(flush_turn(
                None,
                turn,
                active && is_last,
                is_last,
                thread,
                s,
                p,
            ));
        }
    }
    out
}

fn flush_turn(
    user: Option<&ChatEntry>,
    entries: &[&ChatEntry],
    active: bool,
    is_last_turn: bool,
    thread: &ChatThread,
    s: &State,
    p: Paint,
) -> Vec<El> {
    let mut out = Vec::new();
    let mut final_index = None;
    if !active {
        let mut cursor = entries.len();
        while cursor > 0 {
            cursor -= 1;
            let entry = entries[cursor];
            if entry.role != ChatRole::Agent {
                break;
            }
            if !entry.text.trim().is_empty() {
                final_index = Some(cursor);
                break;
            }
        }
    }
    let activity_entries: Vec<&ChatEntry> = entries
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != final_index)
        .map(|(_, entry)| *entry)
        .collect();
    let has_final = final_index.is_some();
    if !activity_entries.is_empty() || active {
        out.push(turn_activity(
            user,
            &activity_entries,
            active,
            has_final,
            s,
            p,
        ));
    }
    if let Some(index) = final_index {
        out.push(agent_response(entries[index], is_last_turn, thread, p));
    }
    out
}

fn turn_activity(
    user: Option<&ChatEntry>,
    entries: &[&ChatEntry],
    active: bool,
    has_final: bool,
    s: &State,
    p: Paint,
) -> El {
    let id = user
        .map(|entry| entry.id.clone())
        .or_else(|| entries.first().map(|entry| entry.id.clone()))
        .unwrap_or_else(|| "turn".into());
    let section_key = format!("activity:{id}");
    let attention = entries.iter().any(|entry| {
        entry.tool.as_ref().is_some_and(|tool| {
            matches!(
                tool.status.to_ascii_lowercase().as_str(),
                "failed" | "pending" | "in_progress" | "in-progress" | "running"
            )
        })
    });
    let default_open = active || (!attention && !has_final);
    let open = s
        .chat_sections
        .get(&section_key)
        .copied()
        .unwrap_or(default_open);
    let status_label = if active {
        "Working…".to_owned()
    } else {
        let start = user
            .map(|entry| entry.timestamp.as_str())
            .filter(|value| !value.is_empty())
            .or_else(|| {
                entries
                    .first()
                    .map(|entry| entry.timestamp.as_str())
                    .filter(|value| !value.is_empty())
            });
        let end = entries
            .last()
            .map(|entry| entry.timestamp.as_str())
            .filter(|value| !value.is_empty())
            .or_else(|| user.map(|entry| entry.timestamp.as_str()));
        let duration = start
            .zip(end)
            .and_then(|(start, end)| summary::turn_duration_ms(start, end));
        format_turn_duration(duration)
            .map(|duration| format!("Worked for {duration}"))
            .unwrap_or_else(|| "Worked".into())
    };
    let (mut added, mut removed) = (0, 0);
    for entry in entries {
        if let Some(tool) = entry.tool.as_ref() {
            let diff = tool_diff_info(tool);
            added += diff.added;
            removed += diff.removed;
        }
    }
    let toggle_key = section_key.clone();
    let mut header = row()
        .key(format!("chat-activity-{id}-trigger"))
        .w_full()
        .center_y()
        .gap(6.0)
        .py(4.0)
        .role("button")
        .focusable(true)
        .hover_fill(p.k.c.hover)
        .on_press(move |s: &mut State, _: &mut Tx| s.toggle_chat_section(&toggle_key, default_open))
        .child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.5,
            )
            .color(p.faint()),
        );
    if active {
        header = header.child(p.pulsing_dot(Tone::Accent));
    }
    header = header.child(label(status_label, 12.5, 560.0, p.muted()));
    if added > 0 || removed > 0 {
        header = header.child(diff_stat(p, added, removed));
    }
    if attention && !active {
        header = header.child(label("· needs attention", 12.0, 520.0, p.danger()));
    }
    let mut card = col()
        .key(format!("chat-activity-{id}"))
        .w_full()
        .gap(1.0)
        .py(2.0)
        .child(header);
    if open {
        let body = if entries.is_empty() {
            col()
                .key(format!("chat-activity-{id}-body"))
                .w_full()
                .pl(18.0)
                .py(2.0)
                .child(label(
                    if active {
                        "Waiting for the agent…"
                    } else {
                        "No tool activity recorded."
                    },
                    11.5,
                    440.0,
                    p.faint(),
                ))
        } else {
            render_steps(entries, active, s, p)
                .key(format!("chat-activity-{id}-body"))
                .pl(16.0)
        };
        card = card.child(body);
    }
    card
}

fn render_steps(entries: &[&ChatEntry], active: bool, s: &State, p: Paint) -> El {
    let mut steps = Vec::new();
    let mut index = 0;
    while index < entries.len() {
        let entry = entries[index];
        match entry.role {
            ChatRole::Thought | ChatRole::Tool => {
                let start = index;
                while index < entries.len()
                    && matches!(entries[index].role, ChatRole::Thought | ChatRole::Tool)
                {
                    index += 1;
                }
                let run = &entries[start..index];
                let live_tail = active && index == entries.len();
                steps.push(work_run_group(run, live_tail, s, p));
            }
            ChatRole::Agent => {
                steps.push(agent_narration(entry, p));
                index += 1;
            }
            ChatRole::Notice => {
                steps.push(notice_entry(entry, p));
                index += 1;
            }
            ChatRole::User => {
                index += 1;
            }
        }
    }
    col()
        .key("chat-turn-steps")
        .w_full()
        .gap(1.0)
        .children(steps)
}

fn work_run_group(run: &[&ChatEntry], live_tail: bool, s: &State, p: Paint) -> El {
    let tools: Vec<&ToolState> = run.iter().filter_map(|entry| entry.tool.as_ref()).collect();
    let mut thought_groups = 0usize;
    let mut previous_thought = false;
    for entry in run {
        if entry.role == ChatRole::Thought {
            if !previous_thought {
                thought_groups += 1;
            }
            previous_thought = true;
        } else {
            previous_thought = false;
        }
    }
    let summary = summarize_activity(&tools, thought_groups);
    let failed = tools
        .iter()
        .any(|tool| tool.status.eq_ignore_ascii_case("failed"));
    let first_id = run
        .first()
        .map(|entry| entry.id.clone())
        .unwrap_or_default();
    let section_key = format!("run:{first_id}");
    let default_open = false;
    let open = s
        .chat_sections
        .get(&section_key)
        .copied()
        .unwrap_or(default_open);
    let toggle_key = section_key.clone();
    let mut header = row()
        .key(format!("chat-run-{first_id}-trigger"))
        .w_full()
        .center_y()
        .gap(6.0)
        .py(3.0)
        .role("button")
        .focusable(true)
        .hover_fill(p.k.c.hover)
        .on_press(move |s: &mut State, _: &mut Tx| s.toggle_chat_section(&toggle_key, default_open))
        .child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.0,
            )
            .color(p.faint()),
        );
    if let Some(summary) = &summary {
        header = header.child(label(
            summary.label.clone(),
            12.0,
            540.0,
            if failed { p.danger() } else { p.muted() },
        ));
        if summary.added > 0 || summary.removed > 0 {
            header = header.child(diff_stat(p, summary.added, summary.removed));
        }
    } else {
        header = header.child(label("Work", 12.0, 540.0, p.muted()));
    }
    if live_tail {
        header = header.child(p.pulsing_dot(Tone::Accent));
    }
    let mut group = col()
        .key(format!("chat-run-{first_id}"))
        .w_full()
        .gap(1.0)
        .child(header);
    if open {
        let mut body = col()
            .key(format!("chat-run-{first_id}-body"))
            .w_full()
            .gap(1.0)
            .pl(14.0);
        let mut cursor = 0;
        while cursor < run.len() {
            let entry = run[cursor];
            if entry.role == ChatRole::Thought {
                let start = cursor;
                while cursor < run.len() && run[cursor].role == ChatRole::Thought {
                    cursor += 1;
                }
                body = body.child(thought_group(&run[start..cursor], s, p));
            } else {
                body = body.child(tool_card(entry, s, p));
                cursor += 1;
            }
        }
        group = group.child(body);
    }
    group
}

fn thought_group(entries: &[&ChatEntry], s: &State, p: Paint) -> El {
    let first_id = entries
        .first()
        .map(|entry| entry.id.clone())
        .unwrap_or_default();
    let section_key = format!("thought:{first_id}");
    let streaming = entries.iter().any(|entry| entry.streaming);
    let default_open = streaming;
    let open = s
        .chat_sections
        .get(&section_key)
        .copied()
        .unwrap_or(default_open);
    let text = entries
        .iter()
        .map(|entry| entry.text.as_str())
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    let lines = text.lines().filter(|line| !line.trim().is_empty()).count();
    let toggle_key = section_key.clone();
    let mut header = row()
        .key(format!("chat-thought-{first_id}-trigger"))
        .w_full()
        .center_y()
        .gap(5.0)
        .py(3.0)
        .role("button")
        .focusable(true)
        .hover_fill(p.k.c.hover)
        .on_press(move |s: &mut State, _: &mut Tx| s.toggle_chat_section(&toggle_key, default_open))
        .child(rune::icon(&icons::OUTLINE_BRAIN, 12.5).color(p.muted()))
        .child(label(
            if streaming { "Thinking…" } else { "Thought" },
            12.0,
            560.0,
            p.muted(),
        ));
    if lines > 0 {
        header = header.child(label(
            format!("· {lines} line{}", if lines == 1 { "" } else { "s" }),
            11.5,
            430.0,
            p.faint(),
        ));
    }
    if streaming {
        header = header.child(p.pulsing_dot(Tone::Accent));
    }
    header = header.child(
        rune::icon(
            if open {
                &icons::CHEVRON_DOWN
            } else {
                &icons::CHEVRON_RIGHT
            },
            12.0,
        )
        .color(p.faint()),
    );
    let mut card = col()
        .key(format!("chat-thought-{first_id}"))
        .w_full()
        .gap(1.0)
        .pt(2.0)
        .child(header);
    if open {
        let body = if text.trim().is_empty() {
            row()
                .center_y()
                .gap(6.0)
                .pl(12.0)
                .py(4.0)
                .child(p.pulsing_dot(Tone::Accent))
                .child(label("Thinking…", 11.5, 440.0, p.faint()))
        } else {
            col()
                .key(format!("chat-thought-{first_id}-body"))
                .w_full()
                .max_h(220.0)
                .pl(12.0)
                .pt(4.0)
                .pb(6.0)
                .scroll(rune::ScrollSpec::default())
                .child(Markdown::new(text).selectable(true).build(p.k))
        };
        card = card.child(body);
    }
    card
}

fn tool_card(entry: &ChatEntry, s: &State, p: Paint) -> El {
    let Some(tool) = entry.tool.as_ref() else {
        return el();
    };
    let diffs: Vec<(usize, &ToolContent)> = tool
        .content
        .iter()
        .enumerate()
        .filter(|(_, content)| content.kind == "diff")
        .collect();
    let other: Vec<&ToolContent> = tool
        .content
        .iter()
        .filter(|content| content.kind != "diff")
        .collect();
    let has_other = !other.is_empty()
        || tool
            .raw_output
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty());
    if diffs.is_empty() {
        return col()
            .key(format!("chat-tool-{}", tool.tool_call_id))
            .w_full()
            .child(tool_row(tool, &other, s, p));
    }
    let mut card = col()
        .key(format!("chat-tool-{}", tool.tool_call_id))
        .w_full()
        .gap(2.0);
    for (index, content) in diffs {
        card = card.child(diff_block(tool, index, content, s, p));
    }
    if has_other {
        card = card.child(tool_row(tool, &other, s, p));
    }
    card
}

fn tool_row(tool: &ToolState, other: &[&ToolContent], s: &State, p: Paint) -> El {
    let id = tool.tool_call_id.clone();
    let summary = describe_tool(tool);
    let status = tool.status.to_ascii_lowercase();
    let running = matches!(
        status.as_str(),
        "pending" | "in_progress" | "in-progress" | "running"
    );
    let failed = status == "failed" || status == "error";
    let has_detail = !other.is_empty()
        || tool
            .raw_output
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty());
    let section_key = format!("tool:{id}");
    let default_open = false;
    let open = s
        .chat_sections
        .get(&section_key)
        .copied()
        .unwrap_or(default_open);
    let toggle_key = section_key.clone();
    let mut header = row()
        .key(format!("chat-tool-{id}-trigger"))
        .w_full()
        .center_y()
        .gap(8.0)
        .py(4.0)
        .role("button")
        .focusable(true)
        .hover_fill(p.k.c.hover)
        .on_press(move |s: &mut State, _: &mut Tx| s.toggle_chat_section(&toggle_key, default_open))
        .child(rune::icon(tool_glyph(&tool.kind), 13.0).color(if failed {
            p.danger()
        } else {
            p.muted()
        }));
    let mut text_line = row().min_w(0.0).grow(1.0).gap(4.0);
    if !summary.verb.is_empty() {
        text_line = text_line.child(label(&summary.verb, 12.0, 440.0, p.muted()));
    }
    text_line = text_line.child(
        label(
            &summary.primary,
            12.0,
            560.0,
            if failed { p.danger() } else { p.text() },
        )
        .truncate()
        .grow(1.0),
    );
    header = header.child(text_line);
    if summary.added > 0 || summary.removed > 0 {
        header = header.child(diff_stat(p, summary.added, summary.removed));
    } else if let Some(detail) = summary.detail.as_deref() {
        header = header.child(label(detail, 11.0, 450.0, p.faint()));
    }
    if running {
        header = header.child(p.pulsing_dot(Tone::Accent));
    }
    if failed {
        header = header.child(rune::icon(&icons::CIRCLE_EXCLAMATION, 12.0).color(p.danger()));
    }
    if has_detail {
        header = header.child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.0,
            )
            .color(p.faint()),
        );
    }
    let mut row_card = col()
        .key(format!("chat-tool-row-{id}"))
        .w_full()
        .gap(1.0)
        .child(header);
    if open && has_detail {
        let mut body = col()
            .key(format!("chat-tool-row-{id}-body"))
            .w_full()
            .gap(5.0)
            .pl(20.0)
            .py(4.0)
            .border_sides([0.0, 0.0, 0.0, 1.0], p.k.c.border_weak);
        if !other.is_empty() {
            for content in other {
                if let Some(text) = content.text.as_deref().filter(|text| !text.is_empty()) {
                    body = body.child(code_block(text, p));
                } else if let Some(path) = content.path.as_deref().filter(|path| !path.is_empty()) {
                    body = body.child(label(path, 11.5, 480.0, p.muted()).wrap_anywhere());
                }
            }
        } else if let Some(output) = tool
            .raw_output
            .as_deref()
            .filter(|text| !text.trim().is_empty())
        {
            body = body.child(code_block(output, p));
        }
        row_card = row_card.child(body);
    }
    row_card
}

fn diff_block(tool: &ToolState, index: usize, content: &ToolContent, s: &State, p: Paint) -> El {
    let id = tool.tool_call_id.clone();
    let section_key = format!("diff:{id}:{index}");
    let default_open = false;
    let open = s
        .chat_sections
        .get(&section_key)
        .copied()
        .unwrap_or(default_open);
    let status = tool.status.to_ascii_lowercase();
    let running = matches!(
        status.as_str(),
        "pending" | "in_progress" | "in-progress" | "running"
    );
    let failed = status == "failed" || status == "error";
    let old = content.old_text.as_deref();
    let new = content.new_text.as_deref().unwrap_or("");
    let lines = diff_lines(old, new);
    let added = lines
        .iter()
        .filter(|line| line.kind == DiffKind::Added)
        .count();
    let removed = lines
        .iter()
        .filter(|line| line.kind == DiffKind::Removed)
        .count();
    let change = first_change(&lines).map(|(index, _)| index).unwrap_or(0);
    let start = change.saturating_sub(1);
    let collapsible = lines.len() > DIFF_COLLAPSED_ROWS;
    let visible: Vec<(usize, &DiffLine)> = if open {
        lines.iter().enumerate().take(MAX_DIFF_LINES).collect()
    } else if collapsible {
        lines
            .iter()
            .enumerate()
            .skip(start)
            .take(DIFF_COLLAPSED_ROWS)
            .collect()
    } else {
        lines.iter().enumerate().collect()
    };
    let path = content.path.clone().unwrap_or_default();
    let name = summary::base_name(&path);
    let is_new = content.old_text.is_none();
    let toggle_key = section_key.clone();
    let mut header = row()
        .key(format!("chat-diff-{id}-{index}-header"))
        .w_full()
        .center_y()
        .gap(6.0)
        .px(10.0)
        .py(6.0);
    header = header.child(
        rune::icon(rune_kit::file_icon(&name), 13.0).color(if failed {
            p.danger()
        } else {
            p.muted()
        }),
    );
    header = header.child(
        label(
            &name,
            12.0,
            560.0,
            if failed { p.danger() } else { p.text() },
        )
        .truncate()
        .grow(1.0)
        .help(path),
    );
    if is_new {
        header = header.child(
            StatusPill::new("new")
                .tone(Tone::Success)
                .compact(true)
                .build(p),
        );
    }
    header = header.child(diff_stat(p, added, removed));
    if running {
        header = header.child(p.pulsing_dot(Tone::Accent));
    }
    if failed {
        header = header.child(rune::icon(&icons::CIRCLE_EXCLAMATION, 12.0).color(p.danger()));
    }
    let mut card = col()
        .key(format!("chat-diff-{id}-{index}"))
        .w_full()
        .gap(0.0)
        .my(2.0)
        .radius(p.m.radii.md)
        .fill(p.k.c.layer_01)
        .border(1.0, p.k.c.border_weak)
        .role("button")
        .focusable(true)
        .on_press(move |s: &mut State, _: &mut Tx| s.toggle_chat_section(&toggle_key, default_open))
        .child(header);
    if !lines.is_empty() {
        let mut rows = col()
            .key(format!("chat-diff-{id}-{index}-rows"))
            .w_full()
            .pt(4.0)
            .pb(4.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.k.c.border_weak);
        let mono = TextStyle::new(11.5, 430.0).mono().lh(17.0);
        for (line_index, line) in visible {
            let (background, ink, sign, sign_ink) = match line.kind {
                DiffKind::Added => (p.success().alpha(0.1), p.text(), "+", p.success()),
                DiffKind::Removed => (p.danger().alpha(0.1), p.danger(), "−", p.danger()),
                DiffKind::Context => (Color::TRANSPARENT, p.muted(), " ", p.faint()),
            };
            let number = line
                .new_line
                .or(line.old_line)
                .map(|number| number.to_string())
                .unwrap_or_default();
            rows = rows.child(
                row()
                    .key(format!("chat-diff-line-{id}-{index}-{line_index}"))
                    .w_full()
                    .items_start()
                    .gap(4.0)
                    .px(8.0)
                    .py(1.0)
                    .fill(background)
                    .child(
                        label(number, 10.5, 450.0, p.faint())
                            .font(mono)
                            .w(34.0)
                            .align(Align::End),
                    )
                    .child(label(sign, 11.0, 600.0, sign_ink).font(mono).w(12.0))
                    .child(
                        label(&line.text, 11.5, 430.0, ink)
                            .font(mono)
                            .wrap_anywhere()
                            .grow(1.0),
                    ),
            );
        }
        card = card.child(rows);
    }
    if collapsible {
        let footer = if open {
            if lines.len() > MAX_DIFF_LINES {
                format!(
                    "Showing first {MAX_DIFF_LINES} of {} lines · Collapse diff",
                    lines.len()
                )
            } else {
                "Collapse diff".into()
            }
        } else {
            format!("Show full diff · {} lines", lines.len())
        };
        card = card.child(
            label(footer, 10.5, 480.0, p.faint())
                .key(format!("chat-diff-{id}-{index}-footer"))
                .px(10.0)
                .py(4.0),
        );
    }
    card
}

fn user_entry(entry: &ChatEntry, p: Paint) -> El {
    let text = entry.text.clone();
    let copy_text = text.clone();
    let edit_text = text.clone();
    col()
        .key(format!("chat-entry-{}", entry.id))
        .w_full()
        .items_end()
        .py(6.0)
        .gap(2.0)
        .child(
            col()
                .key(format!("chat-user-bubble-{}", entry.id))
                .max_w_frac(0.85)
                .px(14.0)
                .py(10.0)
                .radius(p.m.radii.xl)
                .fill(p.k.c.layer_02)
                .border(1.0, p.k.c.border_weak)
                .child(
                    label(&text, 14.0, 430.0, p.k.c.text_strong)
                        .wrap()
                        .wrap_anywhere(),
                ),
        )
        .child(
            row()
                .key(format!("chat-user-actions-{}", entry.id))
                .center_y()
                .gap(2.0)
                .child(message_action(
                    p,
                    &icons::COPY,
                    "Copy message",
                    format!("chat-copy-{}", entry.id),
                    move |_, tx| {
                        tx.copy(copy_text.clone());
                    },
                ))
                .child(message_action(
                    p,
                    &icons::PENCIL_LINE,
                    "Edit message",
                    format!("chat-edit-{}", entry.id),
                    move |s, tx| {
                        let value = edit_text.clone();
                        s.chat_input = rune::TextEdit::new(&value);
                        s.chat_menu_draft = value;
                        s.chat_menu_index = 0;
                        s.chat_menu_dismissed = None;
                        tx.focus("chat-composer-input", false);
                    },
                )),
        )
}

fn agent_narration(entry: &ChatEntry, p: Paint) -> El {
    col()
        .key(format!("chat-entry-{}", entry.id))
        .w_full()
        .pl(16.0)
        .py(4.0)
        .child(
            Markdown::new(entry.text.clone())
                .selectable(true)
                .build(p.k),
        )
}

fn agent_response(entry: &ChatEntry, is_last_turn: bool, thread: &ChatThread, p: Paint) -> El {
    let streaming = entry.streaming;
    let mut card = col()
        .key(format!("chat-entry-{}", entry.id))
        .w_full()
        .py(8.0)
        .gap(2.0);
    if entry.text.trim().is_empty() && streaming {
        card = card.child(
            row()
                .key("chat-writing")
                .center_y()
                .gap(8.0)
                .child(p.pulsing_dot(Tone::Accent))
                .child(label("Writing…", 12.5, 480.0, p.muted())),
        );
    } else if !entry.text.trim().is_empty() {
        card = card.child(
            Markdown::new(entry.text.clone())
                .selectable(true)
                .build(p.k)
                .key("markdown"),
        );
        if streaming {
            card = card.child(
                row()
                    .key("chat-writing-tail")
                    .center_y()
                    .gap(6.0)
                    .child(p.pulsing_dot(Tone::Accent))
                    .child(label("Writing…", 11.0, 460.0, p.faint())),
            );
        }
    }
    let copy_text = entry.text.clone();
    let mut actions = row()
        .key(format!("chat-actions-{}", entry.id))
        .center_y()
        .gap(2.0)
        .child(message_action(
            p,
            &icons::COPY,
            "Copy message",
            format!("chat-copy-{}", entry.id),
            move |_, tx| {
                tx.copy(copy_text.clone());
            },
        ));
    if is_last_turn
        && !streaming
        && thread.status == ChatStatus::Ready
        && thread.turn_error.is_none()
    {
        actions = actions.child(message_action(
            p,
            &icons::OUTLINE_ROTATE_CLOCKWISE,
            "Retry",
            format!("chat-retry-{}", entry.id),
            move |s, tx| s.retry_chat(tx),
        ));
    }
    card.child(actions)
}

fn notice_entry(entry: &ChatEntry, p: Paint) -> El {
    let key = format!("chat-notice-{}", entry.id);
    let danger = entry.tone.as_deref() == Some("error");
    let callout = if danger {
        Callout::danger(key, "Agent notice")
    } else {
        Callout::info(key, "Agent notice")
    };
    col()
        .key(format!("chat-entry-{}", entry.id))
        .w_full()
        .py(4.0)
        .child(callout.description(entry.text.clone()).build(p))
}

fn message_action(
    p: Paint,
    glyph: &'static rune::Icon,
    name: &str,
    key: String,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    design::icon_control(glyph, name)
        .side(22.0)
        .on_press(action)
        .build(p.k)
        .key(key)
}

fn tool_glyph(kind: &str) -> &'static rune::Icon {
    match kind.to_ascii_lowercase().as_str() {
        "read" | "file" => &icons::OPEN_FILE,
        "edit" | "patch" | "write" => &icons::CODE,
        "delete" | "remove" => &icons::TRASH,
        "move" => &icons::FOLDER,
        "search" | "grep" => &icons::MAGNIFYING_GLASS,
        "execute" | "shell" | "bash" | "terminal" => &icons::TERMINAL,
        "think" | "reason" => &icons::OUTLINE_BRAIN,
        "fetch" | "web" => &icons::GLOBE,
        "switch_mode" => &icons::OUTLINE_STEER,
        _ => &icons::SLIDERS,
    }
}

fn diff_stat(p: Paint, added: usize, removed: usize) -> El {
    let style = TextStyle::new(11.0, 580.0).mono();
    let mut stat = row().center_y().gap(4.0).shrink();
    if added > 0 {
        stat = stat.child(label(format!("+{added}"), 11.0, 580.0, p.success()).font(style));
    }
    if removed > 0 {
        stat = stat.child(label(format!("−{removed}"), 11.0, 580.0, p.danger()).font(style));
    }
    stat
}

fn code_block(content: &str, p: Paint) -> El {
    let text = truncate_text(content, 4000);
    col()
        .w_full()
        .max_h(280.0)
        .padding(9.0)
        .radius(p.m.radii.md)
        .fill(p.k.c.bg_base)
        .border(1.0, p.k.c.border_weak)
        .scroll(rune::ScrollSpec::default())
        .child(
            label(text, 11.5, 420.0, p.muted())
                .font(TextStyle::new(11.5, 420.0).mono().lh(17.0))
                .wrap_anywhere(),
        )
}

fn composer(session: &Session, thread: &ChatThread, provider: &str, s: &State, p: Paint) -> El {
    let mut stack = col()
        .key("chat-dock")
        .w_full()
        .items_center()
        .gap(6.0)
        .px(16.0)
        .pb(16.0)
        .pt(4.0);
    let mut inner = col().w(THREAD_WIDTH).max_w_frac(1.0).gap(6.0);
    if !thread.plan.is_empty() {
        inner = inner.child(plan_panel(thread, s, p));
    }
    if let Some(menu) = composer_menu(s, thread) {
        inner = inner.child(composer_menu_view(s, &menu, p));
    }
    inner = inner.child(composer_tray(session, thread, provider, s, p));
    stack = stack.child(inner);
    stack
}

fn plan_panel(thread: &ChatThread, s: &State, p: Paint) -> El {
    let completed = thread
        .plan
        .iter()
        .filter(|entry| entry.status == "completed")
        .count();
    let in_progress = thread
        .plan
        .iter()
        .any(|entry| entry.status == "in_progress");
    let settled = completed == thread.plan.len();
    let default_open = !settled;
    let open = s.chat_sections.get("plan").copied().unwrap_or(default_open);
    let mut header = row()
        .key("chat-plan-toggle")
        .w_full()
        .center_y()
        .gap(6.0)
        .px(10.0)
        .py(7.0)
        .role("button")
        .focusable(true)
        .hover_fill(p.k.c.hover)
        .on_press(move |s: &mut State, _: &mut Tx| s.toggle_chat_section("plan", default_open))
        .child(rune::icon(&icons::CHECKLIST, 12.5).color(p.muted()))
        .child(label("Plan", 12.0, 620.0, p.muted()));
    if in_progress {
        header = header.child(p.pulsing_dot(Tone::Accent));
    }
    header = header
        .child(el().grow(1.0))
        .child(label(
            format!("{completed}/{}", thread.plan.len()),
            11.5,
            520.0,
            p.muted(),
        ))
        .child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.5,
            )
            .color(p.faint()),
        );
    let mut card = col()
        .key("chat-plan")
        .w_full()
        .gap(0.0)
        .radius(p.m.radii.lg)
        .fill(p.k.c.layer_01)
        .border(1.0, p.k.c.border_weak)
        .child(header);
    if open {
        let mut entries = col()
            .key("chat-plan-body")
            .w_full()
            .gap(1.0)
            .px(8.0)
            .pb(6.0)
            .pt(4.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.k.c.border_weak);
        for (index, entry) in thread.plan.iter().enumerate() {
            entries = entries.child(plan_row(index, entry, p));
        }
        card = card.child(entries);
    }
    card
}

fn plan_row(index: usize, entry: &PlanEntry, p: Paint) -> El {
    let mut heading = row()
        .key(format!("chat-plan-entry-{index}"))
        .w_full()
        .center_y()
        .gap(6.0)
        .px(4.0)
        .py(3.0);
    match entry.status.as_str() {
        "completed" => {
            heading = heading.child(rune::icon(&icons::CHECK, 12.0).color(p.success()));
        }
        "in_progress" => {
            heading = heading.child(p.pulsing_dot(Tone::Accent));
        }
        _ => {
            heading = heading.child(rune::icon(&icons::STATUS, 11.0).color(p.faint()));
        }
    }
    if !entry.priority.is_empty() {
        let tone = match entry.priority.to_lowercase().as_str() {
            "high" => Tone::Danger,
            "medium" => Tone::Warning,
            _ => Tone::Muted,
        };
        heading = heading.child(
            StatusPill::new(title_case(&entry.priority))
                .tone(tone)
                .compact(true)
                .build(p),
        );
    }
    heading.child(
        label(
            &entry.content,
            12.0,
            440.0,
            if entry.status == "completed" {
                p.muted()
            } else {
                p.text()
            },
        )
        .wrap()
        .grow(1.0),
    )
}

fn permission_dock(session: &Session, pending: &PendingPermission, p: Paint) -> El {
    let tool = &pending.tool;
    let title = if tool.title.trim().is_empty() {
        describe_tool(tool).label()
    } else {
        tool.title.clone()
    };
    let allows: Vec<_> = pending
        .options
        .iter()
        .filter(|option| option.kind.starts_with("allow"))
        .collect();
    let rejects: Vec<_> = pending
        .options
        .iter()
        .filter(|option| option.kind.starts_with("reject"))
        .collect();
    let others: Vec<_> = pending
        .options
        .iter()
        .filter(|option| !option.kind.starts_with("allow") && !option.kind.starts_with("reject"))
        .collect();
    let primary_allow = allows
        .iter()
        .find(|option| option.kind == "allow_once")
        .or_else(|| allows.first())
        .map(|option| option.option_id.clone());
    let mut card = col()
        .key("chat-permission")
        .w_full()
        .gap(8.0)
        .px(14.0)
        .py(12.0)
        .fill(p.warning().alpha(0.05))
        .border_sides([0.0, 0.0, 1.0, 0.0], p.warning().alpha(0.2))
        .child(
            row()
                .w_full()
                .items_start()
                .gap(10.0)
                .child(
                    el().size(24.0, 24.0)
                        .radius(p.m.radii.md)
                        .fill(p.warning().alpha(0.15))
                        .border(1.0, p.warning().alpha(0.3))
                        .center()
                        .a11y_hidden()
                        .child(rune::icon(&icons::SHIELD, 13.0).color(p.warning())),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .child(label("Approval needed", 12.5, 650.0, p.text()))
                        .child(label(
                            "The agent is waiting for permission to run:",
                            12.0,
                            440.0,
                            p.muted(),
                        ))
                        .child(
                            label(&title, 12.0, 560.0, p.text())
                                .font(TextStyle::new(12.0, 560.0).mono())
                                .wrap_anywhere()
                                .px(7.0)
                                .py(3.0)
                                .radius(p.m.radii.sm)
                                .fill(p.k.c.bg_base)
                                .border(1.0, p.k.c.border_weak),
                        ),
                ),
        );
    if pending.options.is_empty() {
        card = card.child(
            label(
                "The agent provided no choices. Cancel the request to keep this action blocked.",
                11.5,
                440.0,
                p.muted(),
            )
            .wrap()
            .pl(34.0),
        );
    }
    let mut options = row().w_full().center_y().gap(8.0).pl(34.0);
    for option in allows
        .iter()
        .copied()
        .chain(others.iter().copied())
        .chain(rejects.iter().copied())
    {
        let allow = option.kind.starts_with("allow");
        let reject = option.kind.starts_with("reject");
        let primary = allow && primary_allow.as_deref() == Some(option.option_id.as_str());
        let session_id = session.id.clone();
        let request_id = pending.request_id.clone();
        let option_id = option.option_id.clone();
        let glyph = if reject {
            &icons::CIRCLE_BAN_SIGN
        } else {
            &icons::SHIELD
        };
        options = options.child(
            Button::new(option.name.clone())
                .icon(glyph)
                .tone(if primary {
                    ButtonTone::Primary
                } else if reject {
                    ButtonTone::GhostMuted
                } else {
                    ButtonTone::Neutral
                })
                .size(ButtonSize::Small)
                .on_press(move |s: &mut State, _: &mut Tx| {
                    s.respond_chat_permission(
                        session_id.clone(),
                        request_id.clone(),
                        Some(option_id.clone()),
                    )
                })
                .build(p)
                .key(format!("chat-permission-{}", option.option_id)),
        );
    }
    if rejects.is_empty() {
        let session_id = session.id.clone();
        let request_id = pending.request_id.clone();
        options = options.child(
            Button::new("Cancel request")
                .icon(&icons::CIRCLE_BAN_SIGN)
                .tone(ButtonTone::GhostMuted)
                .size(ButtonSize::Small)
                .on_press(move |s: &mut State, _: &mut Tx| {
                    s.respond_chat_permission(session_id.clone(), request_id.clone(), None)
                })
                .build(p)
                .key("chat-permission-cancel-request"),
        );
    }
    card.child(options).child(
        label(
            "Choose an option to resume the agent. This request stays here until you respond.",
            10.5,
            440.0,
            p.faint(),
        )
        .pl(34.0),
    )
}

fn turn_error_dock(thread: &ChatThread, p: Paint) -> Option<El> {
    let message = thread.turn_error.as_ref()?;
    Some(
        col()
            .key("chat-error-dock")
            .w_full()
            .px(14.0)
            .py(10.0)
            .fill(p.danger().alpha(0.06))
            .border_sides([0.0, 0.0, 1.0, 0.0], p.danger().alpha(0.2))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.0)
                    .child(
                        el().size(7.0, 7.0)
                            .radius(4.0)
                            .fill(p.danger())
                            .a11y_hidden(),
                    )
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(label(
                                "The last turn did not finish.",
                                12.5,
                                600.0,
                                p.text(),
                            ))
                            .child(label(message, 11.5, 440.0, p.muted()).wrap()),
                    )
                    .child(
                        Button::new("Retry")
                            .icon(&icons::OUTLINE_ROTATE_CLOCKWISE)
                            .tone(ButtonTone::Primary)
                            .size(ButtonSize::Small)
                            .on_press(|s: &mut State, tx: &mut Tx| s.retry_chat(tx))
                            .build(p)
                            .key("chat-retry"),
                    )
                    .child(
                        design::icon_control(&icons::CLOSE, "Dismiss error")
                            .side(22.0)
                            .on_press(|s: &mut State, _: &mut Tx| s.dismiss_chat_turn_error())
                            .build(p.k)
                            .key("chat-dismiss-error"),
                    ),
            ),
    )
}

fn stopped_dock(session: &Session, thread: &ChatThread, p: Paint) -> Option<El> {
    if !matches!(thread.status, ChatStatus::Error | ChatStatus::Stopped) {
        return None;
    }
    let error = thread.status == ChatStatus::Error;
    let tone = if error { p.danger() } else { p.warning() };
    let reason = thread
        .error
        .clone()
        .unwrap_or_else(|| "Resume it to go on where it left off.".into());
    let session_id = session.id.clone();
    let project_id = session.project_id.clone();
    Some(
        col()
            .key("chat-stopped-dock")
            .w_full()
            .px(14.0)
            .py(10.0)
            .fill(tone.alpha(0.06))
            .border_sides([0.0, 0.0, 1.0, 0.0], tone.alpha(0.2))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.0)
                    .child(el().size(7.0, 7.0).radius(4.0).fill(tone).a11y_hidden())
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(label("This chat stopped.", 12.5, 600.0, p.text()))
                            .child(label(reason, 11.5, 440.0, p.muted()).wrap()),
                    )
                    .child(
                        Button::new("New chat")
                            .tone(ButtonTone::GhostMuted)
                            .size(ButtonSize::Small)
                            .on_press(move |s: &mut State| {
                                s.open_new_chat_for(Some(project_id.clone()))
                            })
                            .build(p)
                            .key("chat-stopped-new"),
                    )
                    .child(
                        Button::new("Resume chat")
                            .icon(&icons::OUTLINE_ROTATE_CLOCKWISE)
                            .tone(ButtonTone::Neutral)
                            .size(ButtonSize::Small)
                            .on_press(move |s: &mut State, _: &mut Tx| {
                                s.show_session(session_id.clone());
                            })
                            .build(p)
                            .key("chat-stopped-resume"),
                    ),
            ),
    )
}

fn queue_panel(s: &State, p: Paint) -> Option<El> {
    if s.chat_queue.is_empty() {
        return None;
    }
    let count = s.chat_queue.len();
    let mut panel = col()
        .key("chat-queue")
        .w_full()
        .gap(4.0)
        .px(14.0)
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.k.c.border_weak)
        .child(label(
            format!(
                "{count} queued message{}",
                if count == 1 { "" } else { "s" }
            ),
            11.0,
            600.0,
            p.muted(),
        ));
    for (index, prompt) in s.chat_queue.iter().enumerate() {
        panel = panel.child(
            row()
                .key(format!("chat-queue-{index}"))
                .w_full()
                .center_y()
                .gap(8.0)
                .px(8.0)
                .py(4.0)
                .radius(p.m.radii.md)
                .fill(p.k.c.layer_01)
                .border(1.0, p.k.c.border_weak)
                .child(
                    label("Queued", 10.0, 640.0, p.faint())
                        .font(TextStyle::new(10.0, 640.0).mono()),
                )
                .child(
                    label(truncate_text(prompt, 140), 12.0, 440.0, p.text())
                        .truncate()
                        .grow(1.0),
                )
                .child(
                    design::icon_control(&icons::CLOSE, "Remove queued message")
                        .side(20.0)
                        .on_press(move |s: &mut State, _: &mut Tx| s.remove_queued_chat(index))
                        .build(p.k)
                        .key(format!("chat-queue-remove-{index}")),
                ),
        );
    }
    Some(panel)
}

fn composer_tray(
    session: &Session,
    thread: &ChatThread,
    provider: &str,
    s: &State,
    p: Paint,
) -> El {
    let connecting = thread.status == ChatStatus::Connecting;
    let waiting = thread.pending_permission.is_some();
    let stopped = matches!(thread.status, ChatStatus::Error | ChatStatus::Stopped);
    let working = thread.status == ChatStatus::Working;
    let show_stop = working || (thread.status == ChatStatus::Attention && waiting);
    let usable = !connecting && !working && !waiting && !stopped;
    let placeholder = if connecting {
        "Connecting to the agent…".to_owned()
    } else if waiting {
        "Resolve the approval above…".to_owned()
    } else if stopped {
        "Resume this chat to continue…".to_owned()
    } else if working {
        "Queue a message for the next turn…".to_owned()
    } else {
        "Ask anything… (/ for commands, @ for files)".to_owned()
    };
    let mut trailing = row().key("chat-composer-trailing").center_y().gap(6.0);
    if let Some(button) = context_usage_button(thread, p) {
        trailing = trailing.child(button);
    }
    let action = if show_stop {
        Button::new(if thread.cancelling {
            "Stopping…"
        } else {
            "Stop"
        })
        .icon(&icons::STOP)
        .tone(ButtonTone::Neutral)
        .size(ButtonSize::Small)
        .disabled(thread.cancelling)
        .on_press(|s: &mut State, _: &mut Tx| s.cancel_chat())
        .build(p)
        .key("chat-stop")
    } else {
        let can_send = usable && !s.chat_input.text.trim().is_empty();
        Button::new("Send")
            .icon(&icons::ARROW_UP)
            .tone(ButtonTone::Primary)
            .size(ButtonSize::Small)
            .disabled(!can_send)
            .on_press(|s: &mut State, tx: &mut Tx| s.send_chat_message(tx))
            .build(p)
            .key("chat-send")
    };
    trailing = trailing.child(action);
    let input = TextArea::new(&s.chat_input)
        .label("Message")
        .placeholder(placeholder)
        .plain()
        .auto_grow(1, 8)
        .width(None)
        .disabled(connecting || waiting || stopped)
        .on_edit(|s: &mut State| &mut s.chat_input)
        .on_change(|s: &mut State, _: &mut Tx| {
            let draft = s.chat_input.text.clone();
            if s.chat_menu_draft != draft {
                s.chat_menu_draft = draft;
                s.chat_menu_index = 0;
                s.chat_menu_dismissed = None;
            }
        })
        .on_key_preview(|s: &mut State, event: &KeyEvent, tx: &mut Tx| composer_key(s, event, tx))
        .on_submit(|s: &mut State, tx: &mut Tx| s.send_chat_message(tx))
        .trailing(trailing)
        .build(p.k)
        .key("chat-composer-input");
    let mut raised = col()
        .key("chat-composer-card")
        .w_full()
        .gap(0.0)
        .radius(p.m.radii.xl)
        .fill(p.k.c.layer_02)
        .border(1.0, p.k.c.border_strong);
    if let Some(queue) = queue_panel(s, p) {
        raised = raised.child(queue);
    }
    let dock = if let Some(pending) = &thread.pending_permission {
        Some(permission_dock(session, pending, p))
    } else if thread.turn_error.is_some() {
        turn_error_dock(thread, p)
    } else {
        stopped_dock(session, thread, p)
    };
    if let Some(dock) = dock {
        raised = raised.child(dock);
    }
    raised = raised.child(input);
    if let Some(toolbar) = composer_toolbar(thread, p) {
        raised = raised
            .child(divider_h(p).key("chat-composer-toolbar-divider"))
            .child(toolbar);
    }
    col()
        .key("chat-composer-tray")
        .w_full()
        .gap(4.0)
        .child(raised)
        .child(composer_foot(session, provider, s, p))
}

fn composer_toolbar(thread: &ChatThread, p: Paint) -> Option<El> {
    let mut chips = Vec::new();
    for option in thread
        .config_options
        .iter()
        .filter(|option| !option.choices.is_empty())
    {
        chips.push(config_chip(option, p));
    }
    if !thread.modes.is_empty() {
        chips.push(mode_chip(thread, p));
    }
    if chips.is_empty() {
        return None;
    }
    Some(
        row()
            .key("chat-composer-toolbar")
            .w_full()
            .center_y()
            .gap(2.0)
            .px(6.0)
            .pt(2.0)
            .pb(4.0)
            .child(
                row()
                    .key("chat-composer-chips")
                    .min_w(0.0)
                    .grow(1.0)
                    .center_y()
                    .gap(2.0)
                    .scroll_x()
                    .children(chips),
            ),
    )
}

fn composer_pill(
    key: String,
    glyph: &'static rune::Icon,
    value: String,
    help: String,
    p: Paint,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .h(30.0)
        .center_y()
        .gap(5.0)
        .px(8.0)
        .radius(p.m.radii.md)
        .hover_fill(p.k.c.hover)
        .role("button")
        .focusable(true)
        .help(help)
        .on_press(action)
        .child(rune::icon(glyph, 13.0).color(p.muted()))
        .child(label(value, 12.0, 480.0, p.muted()).truncate().max_w(180.0))
        .child(rune::icon(&icons::CHEVRON_DOWN, 11.0).color(p.faint()))
}

fn config_chip(option: &ConfigOption, p: Paint) -> El {
    let current_label = option
        .choices
        .iter()
        .find(|choice| choice.value == option.current_value)
        .map(|choice| choice.name.clone())
        .unwrap_or_else(|| {
            if option.current_value.is_empty() {
                option.name.clone()
            } else {
                option.current_value.clone()
            }
        });
    let anchor = format!("chat-config-picker-{}", option.id);
    let entries: Vec<(String, String)> = option
        .choices
        .iter()
        .map(|choice| (choice.value.clone(), choice.name.clone()))
        .collect();
    let current = option.current_value.clone();
    let config_id = option.id.clone();
    let help = option
        .description
        .clone()
        .unwrap_or_else(|| format!("Change {}", option.name));
    composer_pill(
        anchor.clone(),
        if option.is_model() {
            &icons::MODELS
        } else {
            &icons::SLIDERS
        },
        truncate_text(&current_label, 40),
        help,
        p,
        move |s, tx| {
            let entries = entries.clone();
            let current = current.clone();
            let config_id = config_id.clone();
            super::dialogs::picker(s, tx, &anchor, &current, entries, move |s, value, _| {
                s.set_chat_config(config_id.clone(), value);
            });
        },
    )
}

fn mode_chip(thread: &ChatThread, p: Paint) -> El {
    let label_text = thread.active_mode_name().unwrap_or_else(|| "Mode".into());
    let anchor = "chat-mode-picker".to_owned();
    let current = thread.mode.clone().unwrap_or_default();
    let entries: Vec<(String, String)> = thread
        .modes
        .iter()
        .map(|mode| (mode.id.clone(), mode.name.clone()))
        .collect();
    composer_pill(
        anchor.clone(),
        &icons::OUTLINE_STEER,
        label_text,
        "Switch agent mode".into(),
        p,
        move |s, tx| {
            let entries = entries.clone();
            let current = current.clone();
            super::dialogs::picker(s, tx, &anchor, &current, entries, move |s, value, _| {
                s.set_chat_mode(value);
            });
        },
    )
}

fn context_usage_button(thread: &ChatThread, p: Paint) -> Option<El> {
    let usage = thread.usage.as_ref()?;
    if usage.size <= 0.0 {
        return None;
    }
    let used = usage.used.clamp(0.0, usage.size);
    let percent = (used / usage.size * 100.0).clamp(0.0, 100.0);
    let left = (usage.size - usage.used).max(0.0);
    let warning = percent >= 80.0;
    let used_label = format_token_count(used);
    let size_label = format_token_count(usage.size);
    let left_label = format_token_count(left);
    let mut help = format!(
        "Context window: {:.0}% used · {used_label} of {size_label} tokens · {left_label} left",
        percent
    );
    let cost = usage
        .cost_amount
        .zip(usage.cost_currency.clone())
        .map(|(amount, currency)| format!("{amount:.4} {currency}"));
    if let Some(cost) = &cost {
        help.push_str(&format!(" · reported cost {cost}"));
    }
    let can_compact = thread
        .commands
        .iter()
        .any(|command| command.name == "compact")
        && thread.status == ChatStatus::Ready
        && thread.pending_permission.is_none();
    Some(
        Button::new(format!("{percent:.0}%"))
            .icon(&icons::WINDOW_ANALYTICS)
            .tone(if warning {
                ButtonTone::Neutral
            } else {
                ButtonTone::GhostMuted
            })
            .size(ButtonSize::Small)
            .help(help)
            .on_press(move |_s: &mut State, tx: &mut Tx| {
                let percent_label = format!("{percent:.0}% of context used");
                let tokens_label = format!("{used_label} of {size_label} tokens");
                let left_label = format!("{left_label} left");
                let cost = cost.clone();
                let compact = can_compact;
                tx.popup_menu(
                    PopupMenu::new()
                        .item(PopupItem::new("context-percent", percent_label).enabled(false))
                        .item(PopupItem::new("context-tokens", tokens_label).enabled(false))
                        .item(PopupItem::new("context-left", left_label).enabled(false))
                        .items(cost.into_iter().map(|cost| {
                            PopupItem::new("context-cost", format!("Reported cost · {cost}"))
                                .enabled(false)
                        }))
                        .items(compact.then(|| {
                            PopupItem::new("context-compact", "Compact conversation")
                                .symbol("arrow.triangle.2.circlepath")
                        })),
                    "chat-context-usage",
                    move |s: &mut State, picked, _: &mut Tx| {
                        if picked == Some("context-compact")
                            && let Some(id) = s.active_chat.clone()
                        {
                            s.request(move |core| core.send_chat(&id, "/compact"));
                        }
                    },
                );
            })
            .build(p)
            .key("chat-context-usage"),
    )
}

fn composer_foot(session: &Session, provider: &str, s: &State, p: Paint) -> El {
    let worktree = session
        .worktree
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let branch = if s
        .scope
        .as_ref()
        .is_some_and(|scope| scope.project == session.project_id)
    {
        s.git.as_ref().and_then(|git| git.branch.clone())
    } else {
        None
    };
    let checkout = worktree.as_deref().unwrap_or("Current checkout");
    let label_text = branch
        .as_deref()
        .map(|branch| format!("{checkout} · {branch}"))
        .unwrap_or_else(|| checkout.to_owned());
    row()
        .key("chat-composer-foot")
        .w_full()
        .h(32.0)
        .center_y()
        .gap(6.0)
        .px(4.0)
        .child(
            rune::icon(
                if worktree.is_some() {
                    &icons::WORKSPACE_ISOLATED
                } else {
                    &icons::FOLDER
                },
                13.0,
            )
            .color(p.faint()),
        )
        .child(
            label(label_text, 11.5, 460.0, p.muted())
                .truncate()
                .grow(1.0)
                .help(session.cwd.display().to_string()),
        )
        .child(label(
            format!("{} · ACP", agent::label(provider)),
            10.5,
            440.0,
            p.faint(),
        ))
}

enum ComposerMenu {
    Commands {
        items: Vec<ChatCommand>,
    },
    Mentions {
        replace_start: usize,
        items: Vec<(String, bool)>,
    },
}

impl ComposerMenu {
    fn len(&self) -> usize {
        match self {
            Self::Commands { items, .. } => items.len(),
            Self::Mentions { items, .. } => items.len(),
        }
    }

    fn section_label(&self) -> &'static str {
        match self {
            Self::Commands { .. } => "Commands",
            Self::Mentions { .. } => "Files",
        }
    }

    fn empty_label(&self) -> &'static str {
        match self {
            Self::Commands { .. } => "No commands match. Try another name.",
            Self::Mentions { .. } => "No files or folders match. Try another name.",
        }
    }
}

fn parse_mention_draft(draft: &str) -> Option<(usize, String)> {
    let token = draft
        .rsplit(|c: char| c.is_whitespace())
        .next()
        .unwrap_or("");
    let token_start = draft.len().saturating_sub(token.len());
    let (offset, _) = token.char_indices().rev().find(|(_, c)| *c == '@')?;
    let query = token[offset + 1..].to_lowercase();
    Some((token_start + offset, query))
}

fn composer_menu(s: &State, thread: &ChatThread) -> Option<ComposerMenu> {
    let draft = s.chat_input.text.as_str();
    if s.chat_menu_dismissed.as_deref() == Some(draft) {
        return None;
    }
    if let Some(query) = chat::parse_slash_draft(draft) {
        if thread.commands.is_empty() {
            return None;
        }
        let mut items: Vec<ChatCommand> = thread
            .commands
            .iter()
            .filter(|command| command.name.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();
        items.sort_by_key(|command| !command.name.to_ascii_lowercase().starts_with(&query));
        return Some(ComposerMenu::Commands { items });
    }
    if let Some((replace_start, query)) = parse_mention_draft(draft) {
        if s.chat_files.is_empty() {
            return None;
        }
        let mut items: Vec<(String, bool)> = s
            .chat_files
            .iter()
            .filter(|(path, _)| path.to_lowercase().contains(&query))
            .cloned()
            .collect();
        items.sort_by_key(|(path, _)| {
            let lower = path.to_lowercase();
            let name = summary::base_name(&lower);
            let rank = if name.starts_with(&query) {
                0
            } else if lower.starts_with(&query) {
                1
            } else {
                2
            };
            (rank, lower)
        });
        items.truncate(8);
        return Some(ComposerMenu::Mentions {
            replace_start,
            items,
        });
    }
    None
}

fn composer_menu_view(s: &State, menu: &ComposerMenu, p: Paint) -> El {
    let len = menu.len();
    let selected = s.chat_menu_index.min(len.saturating_sub(1));
    let mut card = col()
        .key("chat-composer-menu")
        .w_full()
        .gap(1.0)
        .padding(6.0)
        .radius(p.m.radii.lg)
        .fill(p.k.c.layer_02)
        .border(1.0, p.k.c.border_strong)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .px(8.0)
                .py(3.0)
                .child(label(menu.section_label(), 10.5, 640.0, p.faint())),
        );
    if len == 0 {
        return card.child(
            label(menu.empty_label(), 12.0, 440.0, p.muted())
                .px(8.0)
                .py(8.0),
        );
    }
    match menu {
        ComposerMenu::Commands { items, .. } => {
            for (index, command) in items.iter().enumerate() {
                let value = command.name.clone();
                let item_key = format!("chat-command-{}", command.name);
                let mut item = menu_row(index == selected, p)
                    .key(item_key)
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        let value = format!("/{} ", value);
                        s.chat_input = rune::TextEdit::new(&value);
                        s.chat_menu_draft = value;
                        s.chat_menu_index = 0;
                        s.chat_menu_dismissed = None;
                        tx.focus("chat-composer-input", false);
                    })
                    .child(rune::icon(&icons::PROMPT, 13.0).color(p.muted()))
                    .child(
                        label(format!("/{}", command.name), 12.5, 580.0, p.text())
                            .font(TextStyle::new(12.5, 580.0).mono()),
                    )
                    .child(
                        label(
                            if command.description.is_empty() {
                                " "
                            } else {
                                command.description.as_str()
                            },
                            11.5,
                            440.0,
                            p.muted(),
                        )
                        .truncate()
                        .grow(1.0),
                    );
                if !command.hint.is_empty() {
                    item = item.child(label(&command.hint, 11.0, 440.0, p.faint()));
                }
                card = card.child(item);
            }
        }
        ComposerMenu::Mentions {
            replace_start,
            items,
            ..
        } => {
            let start = *replace_start;
            for (index, (path, is_dir)) in items.iter().enumerate() {
                let path_value = path.clone();
                let dir = *is_dir;
                let name = summary::base_name(path);
                let icon = if dir {
                    &icons::FOLDER
                } else {
                    rune_kit::file_icon(&name)
                };
                let item_key = format!("chat-mention-{index}");
                card = card.child(
                    menu_row(index == selected, p)
                        .key(item_key)
                        .on_press(move |s: &mut State, tx: &mut Tx| {
                            let draft = s.chat_input.text.clone();
                            let cut = start.min(draft.len());
                            let prefix = &draft[..draft.floor_char_boundary(cut)];
                            let mut inserted = format!("@{path_value}");
                            if dir {
                                inserted.push('/');
                            }
                            let value = format!("{prefix}{inserted} ");
                            s.chat_input = rune::TextEdit::new(&value);
                            s.chat_menu_draft = value;
                            s.chat_menu_index = 0;
                            s.chat_menu_dismissed = None;
                            tx.focus("chat-composer-input", false);
                        })
                        .child(rune::icon(icon, 13.0).color(p.muted()))
                        .child(label(&name, 12.5, 560.0, p.text()).truncate().max_w(200.0))
                        .child(label(path, 11.5, 440.0, p.muted()).truncate().grow(1.0)),
                );
            }
        }
    }
    card
}

fn menu_row(selected: bool, p: Paint) -> El {
    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .px(8.0)
        .py(6.0)
        .radius(p.m.radii.md)
        .fill(if selected {
            p.k.c.layer_03
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(p.k.c.hover)
        .role("button")
        .focusable(true)
}

fn composer_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let menu = {
        let thread = s.active_chat.as_ref().and_then(|id| s.chat_threads.get(id));
        thread.and_then(|thread| composer_menu(s, thread))
    };
    if let Some(menu) = menu {
        let len = menu.len();
        match &event.key {
            Key::Up => {
                if len > 0 {
                    s.chat_menu_index = if s.chat_menu_index == 0 {
                        len - 1
                    } else {
                        s.chat_menu_index.saturating_sub(1)
                    };
                }
                return true;
            }
            Key::Down => {
                if len > 0 {
                    s.chat_menu_index = (s.chat_menu_index + 1) % len;
                }
                return true;
            }
            Key::Escape => {
                s.chat_menu_dismissed = Some(s.chat_input.text.clone());
                return true;
            }
            Key::Tab => {
                if len > 0 {
                    select_menu_item(s, &menu, s.chat_menu_index.min(len - 1), tx);
                    return true;
                }
                return false;
            }
            Key::Enter if !event.mods.shift && !event.mods.alt => {
                if len > 0 {
                    select_menu_item(s, &menu, s.chat_menu_index.min(len - 1), tx);
                    return true;
                }
                return false;
            }
            _ => return false,
        }
    }
    if matches!(&event.key, Key::Up) && s.chat_input.text.trim().is_empty() {
        let last_user = {
            let thread = s.active_chat.as_ref().and_then(|id| s.chat_threads.get(id));
            thread
                .and_then(|thread| {
                    thread
                        .entries
                        .iter()
                        .rev()
                        .find(|entry| entry.role == ChatRole::User)
                        .map(|entry| entry.text.clone())
                })
                .filter(|text| !text.trim().is_empty())
        };
        if let Some(text) = last_user {
            s.chat_input = rune::TextEdit::new(&text);
            s.chat_menu_draft = text;
            s.chat_menu_index = 0;
            s.chat_menu_dismissed = None;
            return true;
        }
    }
    false
}

fn select_menu_item(s: &mut State, menu: &ComposerMenu, index: usize, tx: &mut Tx) {
    match menu {
        ComposerMenu::Commands { items, .. } => {
            let Some(command) = items.get(index) else {
                return;
            };
            let value = format!("/{} ", command.name);
            s.chat_input = rune::TextEdit::new(&value);
            s.chat_menu_draft = value;
            s.chat_menu_index = 0;
            s.chat_menu_dismissed = None;
            tx.focus("chat-composer-input", false);
        }
        ComposerMenu::Mentions {
            replace_start,
            items,
            ..
        } => {
            let Some((path, is_dir)) = items.get(index) else {
                return;
            };
            let start = (*replace_start).min(s.chat_input.text.len());
            let start = s.chat_input.text.floor_char_boundary(start);
            let prefix = s.chat_input.text[..start].to_owned();
            let mut inserted = format!("@{path}");
            if *is_dir {
                inserted.push('/');
            }
            let value = format!("{prefix}{inserted} ");
            s.chat_input = rune::TextEdit::new(&value);
            s.chat_menu_draft = value;
            s.chat_menu_index = 0;
            s.chat_menu_dismissed = None;
            tx.focus("chat-composer-input", false);
        }
    }
}

fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn truncate_text(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut result: String = text.chars().take(max.saturating_sub(1)).collect();
    result.push('…');
    result
}

#[cfg(all(test, feature = "diagnostics"))]
mod tests {
    use super::*;
    use crate::chat::{
        ChatCommand, ChatEntry, ChatRole, ChatStatus, ChatThread, ChatUsage, ConfigChoice,
        ConfigOption, ModeOption, PendingPermission, PermissionOption, PlanEntry, ToolContent,
        ToolState,
    };
    use crate::domain::{Project, Session, Task, Workflow};
    use crate::workspace::{Data, Scope};
    use rune::{Env, Runtime};
    use std::path::PathBuf;

    fn has_key(rt: &Runtime<State>, key: &str) -> bool {
        rt.elements()
            .iter()
            .any(|item| !item.exiting && item.key.as_deref() == Some(key))
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        let item = rt
            .elements()
            .into_iter()
            .find(|item| !item.exiting && item.key.as_deref() == Some(key))
            .unwrap_or_else(|| {
                panic!(
                    "Missing element {key}; present: {:?}",
                    rt.elements()
                        .iter()
                        .filter_map(|item| item.key.as_deref())
                        .collect::<Vec<_>>()
                )
            });
        let (x, y) = (
            item.rect[0] + item.rect[2] / 2.0,
            item.rect[1] + item.rect[3] / 2.0,
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    fn thread(status: ChatStatus) -> ChatThread {
        let pending = if status == ChatStatus::Attention {
            Some(PendingPermission {
                request_id: serde_json::json!(7),
                tool: ToolState {
                    tool_call_id: "t1".into(),
                    title: "Run tests".into(),
                    kind: "execute".into(),
                    status: "pending".into(),
                    ..ToolState::default()
                },
                options: vec![
                    PermissionOption {
                        option_id: "once".into(),
                        name: "Allow once".into(),
                        kind: "allow_once".into(),
                    },
                    PermissionOption {
                        option_id: "reject".into(),
                        name: "Reject".into(),
                        kind: "reject_once".into(),
                    },
                ],
            })
        } else {
            None
        };
        ChatThread {
            entries: vec![
                ChatEntry {
                    id: "u1".into(),
                    role: ChatRole::User,
                    text: "Fix the failing test".into(),
                    streaming: false,
                    timestamp: "2026-01-01T00:00:00.000Z".into(),
                    tool: None,
                    tone: None,
                },
                ChatEntry {
                    id: "th1".into(),
                    role: ChatRole::Thought,
                    text: "Checking logs".into(),
                    streaming: false,
                    timestamp: "2026-01-01T00:00:01.000Z".into(),
                    tool: None,
                    tone: None,
                },
                ChatEntry {
                    id: "th2".into(),
                    role: ChatRole::Thought,
                    text: "Comparing output".into(),
                    streaming: false,
                    timestamp: "2026-01-01T00:00:02.000Z".into(),
                    tool: None,
                    tone: None,
                },
                ChatEntry {
                    id: "t1".into(),
                    role: ChatRole::Tool,
                    text: String::new(),
                    streaming: false,
                    timestamp: "2026-01-01T00:00:03.000Z".into(),
                    tool: Some(ToolState {
                        tool_call_id: "t1".into(),
                        title: "Run tests".into(),
                        kind: "execute".into(),
                        status: "completed".into(),
                        content: vec![ToolContent {
                            kind: "text".into(),
                            text: Some("all tests passed".into()),
                            path: None,
                            old_text: None,
                            new_text: None,
                        }],
                        raw_input: Some("{\"command\":\"cargo test\"}".into()),
                        raw_output: None,
                        locations: vec!["src/lib.rs".into()],
                    }),
                    tone: None,
                },
                ChatEntry {
                    id: "t2".into(),
                    role: ChatRole::Tool,
                    text: String::new(),
                    streaming: false,
                    timestamp: "2026-01-01T00:00:04.000Z".into(),
                    tool: Some(ToolState {
                        tool_call_id: "t2".into(),
                        title: "Edit file".into(),
                        kind: "edit".into(),
                        status: "completed".into(),
                        content: vec![ToolContent {
                            kind: "diff".into(),
                            text: None,
                            path: Some("/repo/src/lib.rs".into()),
                            old_text: Some("one\ntwo\n".into()),
                            new_text: Some("one\nchanged\ntwo\n".into()),
                        }],
                        raw_input: None,
                        raw_output: None,
                        locations: vec!["/repo/src/lib.rs".into()],
                    }),
                    tone: None,
                },
                ChatEntry {
                    id: "a1".into(),
                    role: ChatRole::Agent,
                    text: "**Done** with the change.".into(),
                    streaming: false,
                    timestamp: "2026-01-01T00:00:05.000Z".into(),
                    tool: None,
                    tone: None,
                },
            ],
            plan: vec![
                PlanEntry {
                    content: "Inspect".into(),
                    priority: "high".into(),
                    status: "completed".into(),
                },
                PlanEntry {
                    content: "Apply".into(),
                    priority: "medium".into(),
                    status: "in_progress".into(),
                },
            ],
            commands: vec![
                ChatCommand {
                    name: "review".into(),
                    description: "Review changes".into(),
                    hint: "path".into(),
                },
                ChatCommand {
                    name: "compact".into(),
                    description: "Compact conversation".into(),
                    hint: String::new(),
                },
            ],
            config_options: vec![ConfigOption {
                id: "model".into(),
                name: "Model".into(),
                description: None,
                category: Some("model".into()),
                kind: "select".into(),
                current_value: "m1".into(),
                choices: vec![
                    ConfigChoice {
                        value: "m1".into(),
                        name: "Model One".into(),
                        description: None,
                    },
                    ConfigChoice {
                        value: "m2".into(),
                        name: "Model Two".into(),
                        description: None,
                    },
                ],
            }],
            modes: vec![ModeOption {
                id: "build".into(),
                name: "Build".into(),
                description: None,
            }],
            mode: Some("build".into()),
            pending_permission: pending,
            status,
            error: None,
            turn_error: None,
            title: Some("Native chat".into()),
            usage: Some(ChatUsage {
                used: 4200.0,
                size: 10000.0,
                cost_amount: None,
                cost_currency: None,
            }),
            native_id: Some("ses_ui".into()),
            cancelling: false,
        }
    }

    fn state(thread: Option<ChatThread>) -> State {
        let session = Session {
            id: "chat-1".into(),
            project_id: "p1".into(),
            title: "Native chat".into(),
            preset: "opencode".into(),
            command: None,
            cwd: PathBuf::from("/repo"),
            worktree: None,
            status: "running".into(),
            exit_code: None,
            task_id: None,
            native_id: Some("ses_ui".into()),
            native_provider: None,
            is_agent_session: true,
            archived: false,
            pinned: false,
            unread: false,
            notes: String::new(),
            next_action: String::new(),
            error: None,
            last_used: String::new(),
            last_cwd: None,
            resume_pending: false,
            transport: "chat".into(),
        };
        let mut chat_threads = HashMap::new();
        let active_chat = if let Some(thread) = thread {
            chat_threads.insert("chat-1".into(), thread);
            Some("chat-1".into())
        } else {
            None
        };
        State {
            data: Data {
                projects: vec![Project {
                    id: "p1".into(),
                    name: "Orbit".into(),
                    path: PathBuf::from("/repo"),
                    pinned: false,
                    archived: false,
                    appearance: None,
                }],
                sessions: vec![session],
                tasks: Vec::<Task>::new(),
                workflows: Vec::<Workflow>::new(),
                preferences: Preferences::default(),
                ..Data::default()
            },
            scope: Some(Scope {
                project: "p1".into(),
                worktree: None,
            }),
            active_chat,
            chat_threads,
            ready: true,
            ..State::default()
        }
    }

    fn run(state: State) -> Runtime<State> {
        let mut rt = Runtime::new(
            state,
            |s: &State, cx: &mut rune::Cx<State>| {
                let p = Paint::from_cx(cx, Some(true), DensityProfile::Workspace);
                chat(s, p, false)
            },
            (1310.0, 820.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt
    }

    #[test]
    fn chat_surface_renders_troupe_turns_tools_diffs_plan_and_actions() {
        let mut state = state(Some(thread(ChatStatus::Ready)));
        for key in [
            "activity:u1",
            "run:th1",
            "thought:th1",
            "tool:t1",
            "diff:t2:0",
        ] {
            state.chat_sections.insert(key.into(), true);
        }
        let mut rt = run(state);
        for key in [
            "chat-header",
            "chat-transcript",
            "chat-entry-u1",
            "chat-copy-u1",
            "chat-edit-u1",
            "chat-activity-u1",
            "chat-activity-u1-trigger",
            "chat-run-th1",
            "chat-run-th1-trigger",
            "chat-thought-th1",
            "chat-thought-th1-trigger",
            "chat-thought-th1-body",
            "chat-tool-t1",
            "chat-tool-t1-trigger",
            "chat-tool-row-t1-body",
            "chat-tool-t2",
            "chat-diff-t2-0",
            "chat-diff-t2-0-header",
            "chat-diff-line-t2-0-0",
            "chat-entry-a1",
            "chat-copy-a1",
            "chat-retry-a1",
            "chat-plan",
            "chat-plan-toggle",
            "chat-plan-entry-0",
            "chat-plan-entry-1",
            "chat-config-picker-model",
            "chat-mode-picker",
            "chat-context-usage",
            "chat-composer-input",
            "chat-composer-foot",
            "chat-send",
        ] {
            assert!(has_key(&rt, key), "missing {key}");
        }
        assert_eq!(rt.state.chat_threads["chat-1"].entries.len(), 6);
        click(&mut rt, "chat-edit-u1");
        assert_eq!(rt.state.chat_input.text, "Fix the failing test");
        click(&mut rt, "chat-context-usage");
        assert!(
            rt.popup_menu().is_some(),
            "context usage popup did not open"
        );
        click(&mut rt, "chat-retry-a1");
        assert!(
            rt.state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("unavailable")),
            "{:?}",
            rt.state.notice
        );
    }

    #[test]
    fn chat_turn_activity_collapses_after_final_response() {
        let rt = run(state(Some(thread(ChatStatus::Ready))));
        assert!(has_key(&rt, "chat-activity-u1"));
        assert!(has_key(&rt, "chat-activity-u1-trigger"));
        assert!(!has_key(&rt, "chat-activity-u1-body"));
        assert!(has_key(&rt, "chat-entry-a1"));
        assert!(has_key(&rt, "chat-retry-a1"));
    }

    #[test]
    fn chat_permission_dock_and_working_state() {
        let mut rt = run(state(Some(thread(ChatStatus::Attention))));
        for key in [
            "chat-permission",
            "chat-permission-once",
            "chat-permission-reject",
            "chat-stop",
            "chat-entry-u1",
        ] {
            assert!(has_key(&rt, key), "missing {key}");
        }
        click(&mut rt, "chat-permission-once");
        assert!(
            rt.state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("unavailable")),
            "{:?}",
            rt.state.notice
        );
    }

    #[test]
    fn chat_turn_error_and_stopped_docks() {
        let mut error_thread = thread(ChatStatus::Ready);
        error_thread.turn_error = Some("simulated turn failure".into());
        let mut rt = run(state(Some(error_thread)));
        for key in ["chat-error-dock", "chat-retry", "chat-dismiss-error"] {
            assert!(has_key(&rt, key), "missing {key}");
        }
        assert!(!has_key(&rt, "chat-retry-a1"));
        click(&mut rt, "chat-dismiss-error");
        assert!(
            rt.state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("unavailable")),
            "{:?}",
            rt.state.notice
        );

        let mut stopped = thread(ChatStatus::Error);
        stopped.error = Some("agent crashed".into());
        let rt = run(state(Some(stopped)));
        for key in [
            "chat-stopped-dock",
            "chat-stopped-new",
            "chat-stopped-resume",
        ] {
            assert!(has_key(&rt, key), "missing {key}");
        }
    }

    #[test]
    fn chat_composer_handles_slash_mentions_send_queue_and_jump() {
        let mut slash_state = state(Some(thread(ChatStatus::Ready)));
        slash_state.chat_input = rune::TextEdit::new("/re");
        let mut rt = run(slash_state);
        assert!(has_key(&rt, "chat-composer-menu"));
        assert!(has_key(&rt, "chat-command-review"));
        click(&mut rt, "chat-command-review");
        assert_eq!(rt.state.chat_input.text, "/review ");

        let mut mention_state = state(Some(thread(ChatStatus::Ready)));
        mention_state.chat_input = rune::TextEdit::new("look at @li");
        mention_state.chat_files = vec![
            ("src/lib.rs".into(), false),
            ("src".into(), true),
            ("README.md".into(), false),
        ];
        let mut mention_rt = run(mention_state);
        assert!(has_key(&mention_rt, "chat-composer-menu"));
        assert!(has_key(&mention_rt, "chat-mention-0"));
        click(&mut mention_rt, "chat-mention-0");
        assert_eq!(mention_rt.state.chat_input.text, "look at @src/lib.rs ");

        let mut send_state = state(Some(thread(ChatStatus::Ready)));
        send_state.chat_input = rune::TextEdit::new("hello agent");
        let mut rt = run(send_state);
        click(&mut rt, "chat-send");
        assert_eq!(rt.state.chat_input.text, "");
        assert!(
            rt.state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("unavailable")),
            "{:?}",
            rt.state.notice
        );

        let mut queue_state = state(Some(thread(ChatStatus::Ready)));
        queue_state.chat_queue = vec!["queued one".into(), "queued two".into()];
        queue_state.chat_unfollowed = true;
        queue_state.chat_unseen = true;
        let mut queue_rt = run(queue_state);
        for key in [
            "chat-queue",
            "chat-queue-0",
            "chat-queue-remove-0",
            "chat-jump-latest",
        ] {
            assert!(has_key(&queue_rt, key), "missing {key}");
        }
        click(&mut queue_rt, "chat-queue-remove-0");
        assert_eq!(queue_rt.state.chat_queue, ["queued two"]);
        click(&mut queue_rt, "chat-jump-latest");
        assert!(!queue_rt.state.chat_unfollowed);
        assert!(!queue_rt.state.chat_unseen);

        click(&mut queue_rt, "chat-new");
        assert!(
            crate::ui::dialogs::new_session_draft(&queue_rt.state)
                .is_some_and(|draft| draft.is_chat()),
            "new chat did not open a chat draft"
        );
    }

    #[test]
    fn chat_empty_state_matches_start_screen_and_offers_every_provider() {
        let mut rt = run(state(None));
        for key in [
            "chat-empty-shell",
            "chat-start-heading",
            "chat-start-description",
            "chat-empty-new",
            "chat-empty-codex",
            "chat-empty-claude",
            "chat-empty-antigravity",
            "chat-empty-opencode",
        ] {
            assert!(has_key(&rt, key), "missing {key}");
        }
        click(&mut rt, "chat-empty-new");
        assert!(
            crate::ui::dialogs::new_session_draft(&rt.state).is_some_and(|draft| draft.is_chat()),
            "empty state did not open a chat draft"
        );
    }

    #[test]
    fn mention_drafts_and_working_thread_group_activity() {
        assert_eq!(
            parse_mention_draft("look at @src/li"),
            Some((8, "src/li".into()))
        );
        assert_eq!(parse_mention_draft("hello"), None);
        let mut working = thread(ChatStatus::Working);
        working.entries.retain(|entry| entry.id != "a1");
        let rt = run(state(Some(working)));
        assert!(has_key(&rt, "chat-activity-u1-trigger"));
        assert!(has_key(&rt, "chat-activity-u1-body"));
        assert!(has_key(&rt, "chat-run-th1"));
        assert!(has_key(&rt, "chat-stop"));
        assert!(!has_key(&rt, "chat-send"));
    }
}
