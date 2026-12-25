use serde_json::Value;

use super::model::{
    ChatCommand, ChatEntry, ChatRole, ChatStatus, ChatThread, ChatUsage, ConfigChoice,
    ConfigOption, ModeOption, PendingPermission, PermissionOption, PlanEntry, ToolContent,
    ToolState, entry_id, now,
};

pub fn append_user(thread: &mut ChatThread, text: &str) {
    thread.finalize_streaming();
    thread.error = None;
    thread.turn_error = None;
    thread.cancelling = false;
    thread.status = ChatStatus::Working;
    thread.entries.push(ChatEntry {
        id: entry_id("user"),
        role: ChatRole::User,
        text: text.to_owned(),
        streaming: false,
        timestamp: now(),
        tool: None,
        tone: None,
    });
}

pub fn append_notice(thread: &mut ChatThread, text: impl Into<String>, tone: &str) {
    thread.entries.push(ChatEntry {
        id: entry_id("notice"),
        role: ChatRole::Notice,
        text: text.into(),
        streaming: false,
        timestamp: now(),
        tool: None,
        tone: Some(tone.to_owned()),
    });
}

pub fn signal_cancel(thread: &mut ChatThread) {
    if thread.status == ChatStatus::Working {
        thread.cancelling = true;
    }
}

pub fn apply_session_response(thread: &mut ChatThread, response: &Value, native_id: &str) {
    thread.native_id = Some(native_id.to_owned());
    if let Some(options) = response.get("configOptions").and_then(Value::as_array) {
        let parsed = parse_config_options(options);
        if !parsed.is_empty() {
            thread.config_options = parsed;
        }
    }
    if let Some(models) = response.get("models") {
        apply_legacy_models(thread, models);
    }
    if let Some(modes) = response.get("modes") {
        apply_modes(thread, modes);
    }
    thread.status = ChatStatus::Ready;
    thread.error = None;
    thread.turn_error = None;
    thread.cancelling = false;
}

pub fn apply_modes(thread: &mut ChatThread, value: &Value) {
    let current = value
        .get("currentModeId")
        .or_else(|| value.get("current_mode_id"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    if let Some(current) = current {
        thread.mode = Some(current);
    }
    let available = value
        .get("availableModes")
        .or_else(|| value.get("available_modes"))
        .and_then(Value::as_array);
    if let Some(modes) = available {
        thread.modes = modes
            .iter()
            .filter_map(|mode| {
                let id = mode.get("id").and_then(Value::as_str)?.to_owned();
                Some(ModeOption {
                    id,
                    name: string_field(mode, &["name"]).unwrap_or_else(|| {
                        mode.get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("Mode")
                            .to_owned()
                    }),
                    description: string_field(mode, &["description"]),
                })
            })
            .collect();
    }
}

fn apply_legacy_models(thread: &mut ChatThread, value: &Value) {
    if thread.config_options.iter().any(ConfigOption::is_model) {
        return;
    }
    let Some(available) = value
        .get("availableModels")
        .or_else(|| value.get("available_models"))
        .and_then(Value::as_array)
    else {
        return;
    };
    let choices = available
        .iter()
        .filter_map(|model| {
            let id = model
                .get("modelId")
                .or_else(|| model.get("model_id"))
                .or_else(|| model.get("id"))
                .and_then(Value::as_str)?
                .to_owned();
            Some(ConfigChoice {
                value: id,
                name: string_field(model, &["name"]).unwrap_or_else(|| "Model".into()),
                description: string_field(model, &["description"]),
            })
        })
        .collect::<Vec<_>>();
    if choices.is_empty() {
        return;
    }
    let current = string_field(value, &["currentModelId", "current_model_id"])
        .or_else(|| choices.first().map(|choice| choice.value.clone()))
        .unwrap_or_default();
    thread.config_options.push(ConfigOption {
        id: "model".into(),
        name: "Model".into(),
        description: None,
        category: Some("model".into()),
        kind: "select".into(),
        current_value: current,
        choices,
    });
}

pub fn apply_update(thread: &mut ChatThread, update: &Value) {
    let Some(kind) = update
        .get("sessionUpdate")
        .or_else(|| update.get("session_update"))
        .and_then(Value::as_str)
    else {
        return;
    };
    match kind {
        "agent_message_chunk" => {
            if let Some(text) = chunk_text(update) {
                append_chunk(thread, ChatRole::Agent, &text);
            }
        }
        "agent_thought_chunk" => {
            if let Some(text) = chunk_text(update) {
                append_chunk(thread, ChatRole::Thought, &text);
            }
        }
        "user_message_chunk" => {}
        "tool_call" => {
            thread.finalize_streaming();
            upsert_tool(thread, update, false);
        }
        "tool_call_update" => upsert_tool(thread, update, true),
        "plan" => {
            let entries = update
                .get("entries")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            Some(PlanEntry {
                                content: string_field(item, &["content"])?,
                                priority: string_field(item, &["priority"]).unwrap_or_default(),
                                status: string_field(item, &["status"]).unwrap_or_default(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            thread.plan = entries;
        }
        "available_commands_update" => {
            let commands = update
                .get("availableCommands")
                .or_else(|| update.get("available_commands"))
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            let name = string_field(item, &["name"])?;
                            let hint = item
                                .get("input")
                                .and_then(|input| string_field(input, &["hint"]))
                                .unwrap_or_default();
                            Some(ChatCommand {
                                name,
                                description: string_field(item, &["description"])
                                    .unwrap_or_default(),
                                hint,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            thread.commands = commands;
        }
        "current_mode_update" => {
            if let Some(mode) =
                string_field(update, &["currentModeId", "current_mode_id", "modeId"])
            {
                thread.mode = Some(mode);
            }
        }
        "config_option_update" => {
            let options = update
                .get("configOptions")
                .or_else(|| update.get("config_options"))
                .and_then(Value::as_array)
                .map(|items| parse_config_options(items))
                .unwrap_or_default();
            if !options.is_empty() {
                thread.config_options = options;
            }
        }
        "session_info_update" => {
            if let Some(title) = update.get("title") {
                match title {
                    Value::String(title) if !title.trim().is_empty() => {
                        thread.title = Some(title.trim().to_owned());
                    }
                    Value::Null => thread.title = None,
                    _ => {}
                }
            }
        }
        "usage_update" => {
            let used = update.get("used").and_then(Value::as_f64).unwrap_or(0.0);
            let size = update.get("size").and_then(Value::as_f64).unwrap_or(0.0);
            let cost = update.get("cost");
            thread.usage = Some(ChatUsage {
                used,
                size,
                cost_amount: cost
                    .and_then(|cost| cost.get("amount"))
                    .and_then(Value::as_f64),
                cost_currency: cost.and_then(|cost| string_field(cost, &["currency"])),
            });
        }
        _ => {}
    }
}

fn append_chunk(thread: &mut ChatThread, role: ChatRole, text: &str) {
    for entry in &mut thread.entries {
        if entry.streaming && entry.role != role {
            entry.streaming = false;
        }
    }
    if let Some(entry) = thread
        .entries
        .iter_mut()
        .rev()
        .find(|entry| entry.role == role && entry.streaming)
    {
        entry.text.push_str(text);
        return;
    }
    thread.entries.push(ChatEntry {
        id: entry_id(match role {
            ChatRole::Agent => "agent",
            ChatRole::Thought => "thought",
            _ => "message",
        }),
        role,
        text: text.to_owned(),
        streaming: true,
        timestamp: now(),
        tool: None,
        tone: None,
    });
}

fn chunk_text(update: &Value) -> Option<String> {
    let content = update.get("content")?;
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Object(_) => content_text(content),
        Value::Array(items) => Some(
            items
                .iter()
                .filter_map(content_text)
                .collect::<Vec<_>>()
                .join(""),
        ),
        _ => None,
    }
}

fn content_text(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_owned());
    }
    let nested = value.get("content");
    if matches!(value.get("type").and_then(Value::as_str), Some("content")) && nested.is_some() {
        return content_text(nested?);
    }
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return Some(text.to_owned());
    }
    nested.and_then(content_text)
}

fn upsert_tool(thread: &mut ChatThread, update: &Value, patch_only: bool) {
    let Some(id) = string_field(update, &["toolCallId", "tool_call_id", "id"]) else {
        return;
    };
    let existing = thread.entries.iter().position(|entry| {
        entry
            .tool
            .as_ref()
            .is_some_and(|tool| tool.tool_call_id == id)
    });
    let parsed = parse_tool(update, &id);
    if let Some(index) = existing {
        let tool = thread.entries[index]
            .tool
            .get_or_insert_with(ToolState::default);
        if !parsed.title.is_empty() {
            tool.title = parsed.title;
        }
        if !parsed.kind.is_empty() {
            tool.kind = parsed.kind;
        }
        if !parsed.status.is_empty() && (tool.status.is_empty() || parsed.status != "pending") {
            tool.status = parsed.status;
        }
        if !parsed.content.is_empty() {
            tool.content = parsed.content;
        }
        if parsed.raw_input.is_some() {
            tool.raw_input = parsed.raw_input;
        }
        if parsed.raw_output.is_some() {
            tool.raw_output = parsed.raw_output;
        }
        if !parsed.locations.is_empty() {
            tool.locations = parsed.locations;
        }
        return;
    }
    let tool = if patch_only && parsed.title.is_empty() && parsed.status.is_empty() {
        ToolState {
            tool_call_id: id.clone(),
            title: "Tool call".into(),
            status: "pending".into(),
            ..ToolState::default()
        }
    } else {
        parsed
    };
    thread.entries.push(ChatEntry {
        id: format!("tool-{id}"),
        role: ChatRole::Tool,
        text: String::new(),
        streaming: false,
        timestamp: now(),
        tool: Some(tool),
        tone: None,
    });
}

fn parse_tool(value: &Value, fallback_id: &str) -> ToolState {
    let id = string_field(value, &["toolCallId", "tool_call_id", "id"])
        .unwrap_or_else(|| fallback_id.to_owned());
    let content = value
        .get("content")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(parse_tool_content).collect())
        .unwrap_or_default();
    let raw_input = value
        .get("rawInput")
        .or_else(|| value.get("raw_input"))
        .and_then(|input| match input {
            Value::String(text) => Some(text.clone()),
            Value::Null => None,
            other => serde_json::to_string_pretty(other).ok(),
        });
    let raw_output = value
        .get("rawOutput")
        .or_else(|| value.get("raw_output"))
        .map(super::summary::readable_output)
        .filter(|text| !text.is_empty());
    let locations = value
        .get("locations")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.as_str()
                        .map(str::to_owned)
                        .or_else(|| string_field(item, &["path"]))
                })
                .collect()
        })
        .unwrap_or_default();
    ToolState {
        title: string_field(value, &["title"]).unwrap_or_else(|| id.clone()),
        kind: string_field(value, &["kind"]).unwrap_or_else(|| "other".into()),
        status: string_field(value, &["status"]).unwrap_or_else(|| "pending".into()),
        tool_call_id: id,
        content,
        raw_input,
        raw_output,
        locations,
    }
}

fn parse_tool_content(value: &Value) -> Option<ToolContent> {
    match string_field(value, &["type", "kind"]).as_deref() {
        Some("diff") => Some(ToolContent {
            kind: "diff".into(),
            text: None,
            path: string_field(value, &["path"]),
            old_text: string_field(value, &["oldText", "old_text"]),
            new_text: string_field(value, &["newText", "new_text"]),
        }),
        Some("content") => {
            let inner = value.get("content").unwrap_or(value);
            content_text(inner).map(|text| ToolContent {
                kind: "text".into(),
                text: Some(text),
                path: None,
                old_text: None,
                new_text: None,
            })
        }
        _ => content_text(value).map(|text| ToolContent {
            kind: "text".into(),
            text: Some(text),
            path: None,
            old_text: None,
            new_text: None,
        }),
    }
}

pub fn apply_permission_request(thread: &mut ChatThread, request_id: Value, params: &Value) {
    let tool_call = params.get("toolCall").or_else(|| params.get("tool_call"));
    let fallback_id = request_id
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| request_id.to_string());
    let tool = tool_call
        .map(|call| {
            let mut tool = parse_tool(call, &fallback_id);
            tool.status = "pending".into();
            tool
        })
        .unwrap_or_else(|| ToolState {
            tool_call_id: fallback_id,
            title: "Permission request".into(),
            kind: "other".into(),
            status: "pending".into(),
            ..ToolState::default()
        });
    let options = params
        .get("options")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|option| {
                    let option_id = string_field(option, &["optionId", "option_id"])?;
                    Some(PermissionOption {
                        name: string_field(option, &["name"]).unwrap_or_else(|| option_id.clone()),
                        kind: string_field(option, &["kind"])
                            .unwrap_or_else(|| "allow_once".into()),
                        option_id,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    thread.pending_permission = Some(PendingPermission {
        request_id,
        tool,
        options,
    });
    thread.status = ChatStatus::Attention;
    thread.cancelling = false;
}

pub fn resolve_permission(thread: &mut ChatThread) {
    thread.pending_permission = None;
    if thread.status == ChatStatus::Attention {
        thread.status = ChatStatus::Working;
    }
}

pub fn apply_config_applied(
    thread: &mut ChatThread,
    config_id: &str,
    value: &Value,
    response: &Value,
) {
    if let Some(options) = response.get("configOptions").and_then(Value::as_array) {
        let parsed = parse_config_options(options);
        if !parsed.is_empty() {
            thread.config_options = parsed;
            return;
        }
    }
    let value = match value {
        Value::String(value) => value.clone(),
        Value::Bool(value) => value.to_string(),
        other => other.to_string(),
    };
    if let Some(option) = thread
        .config_options
        .iter_mut()
        .find(|option| option.id == config_id)
    {
        option.current_value = value;
    }
}

pub fn apply_mode_applied(thread: &mut ChatThread, mode: &str, response: &Value) {
    thread.mode = Some(mode.to_owned());
    if let Some(modes) = response.get("modes") {
        apply_modes(thread, modes);
    }
}

pub fn finish_prompt(thread: &mut ChatThread, error: Option<String>) {
    thread.finalize_streaming();
    thread.cancelling = false;
    thread.pending_permission = None;
    thread.status = ChatStatus::Ready;
    thread.error = None;
    thread.turn_error = error;
}

pub fn clear_turn_error(thread: &mut ChatThread) {
    thread.turn_error = None;
}

pub fn mark_closed(thread: &mut ChatThread, error: Option<String>) {
    thread.finalize_streaming();
    thread.cancelling = false;
    thread.pending_permission = None;
    thread.turn_error = None;
    if let Some(error) = error {
        thread.status = ChatStatus::Error;
        thread.error = Some(error);
    } else {
        thread.status = ChatStatus::Stopped;
    }
}

pub fn parse_config_options(options: &[Value]) -> Vec<ConfigOption> {
    options
        .iter()
        .filter_map(|option| {
            let id = string_field(option, &["id"])?;
            let kind = string_field(option, &["type", "kind"]).unwrap_or_else(|| "select".into());
            let current_value = match option
                .get("currentValue")
                .or_else(|| option.get("current_value"))
            {
                Some(Value::String(value)) => value.clone(),
                Some(Value::Bool(value)) => value.to_string(),
                Some(Value::Number(value)) => value.to_string(),
                Some(other) => other.to_string(),
                None => String::new(),
            };
            let choices = option
                .get("options")
                .and_then(Value::as_array)
                .map(|items| parse_choices(items))
                .unwrap_or_default();
            Some(ConfigOption {
                name: string_field(option, &["name"]).unwrap_or_else(|| id.clone()),
                description: string_field(option, &["description"]),
                category: string_field(option, &["category"]),
                id,
                kind,
                current_value,
                choices,
            })
        })
        .collect()
}

fn parse_choices(items: &[Value]) -> Vec<ConfigChoice> {
    let mut choices = Vec::new();
    for item in items {
        if let Some(nested) = item.get("options").and_then(Value::as_array) {
            choices.extend(parse_choices(nested));
            continue;
        }
        let Some(value) = string_field(item, &["value"]) else {
            continue;
        };
        choices.push(ConfigChoice {
            name: string_field(item, &["name"]).unwrap_or_else(|| value.clone()),
            description: string_field(item, &["description"]),
            value,
        });
    }
    choices
}

fn string_field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn folds_streaming_chunks_tools_and_plan_across_providers() {
        let mut thread = ChatThread::default();
        append_user(&mut thread, "Fix the build");
        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"Inspecting "}}),
        );
        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"logs"}}),
        );
        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Running "}}),
        );
        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"tests."}}),
        );
        assert_eq!(thread.entries.len(), 3);
        assert_eq!(thread.entries[1].text, "Inspecting logs");
        assert_eq!(thread.entries[2].text, "Running tests.");
        assert_eq!(thread.entries[2].role, ChatRole::Agent);

        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"tool_call","toolCallId":"t1","title":"Run tests",
                "kind":"execute","status":"in_progress",
                "rawInput":{"command":"cargo test"},"locations":[{"path":"src/lib.rs"}],
                "content":[{"type":"content","content":{"type":"text","text":"started"}}]}),
        );
        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"completed",
                "rawOutput":{"output":"ok"},"content":[{"type":"content","content":{"type":"text","text":"ok"}}]}),
        );
        let tool = thread
            .entries
            .iter()
            .find(|entry| entry.role == ChatRole::Tool)
            .and_then(|entry| entry.tool.as_ref())
            .unwrap();
        assert_eq!(tool.status, "completed");
        assert_eq!(tool.content[0].text.as_deref(), Some("ok"));
        assert_eq!(tool.raw_output.as_deref(), Some("ok"));
        assert_eq!(tool.locations, ["src/lib.rs"]);
        assert!(!thread.entries[2].streaming);

        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"plan","entries":[
                {"content":"Add tests","priority":"high","status":"completed"},
                {"content":"Ship","priority":"medium","status":"in_progress"}
            ]}),
        );
        assert_eq!(thread.plan.len(), 2);
        finish_prompt(&mut thread, None);
        assert_eq!(thread.status, ChatStatus::Ready);
        assert!(!thread.entries.iter().any(|entry| entry.streaming));
    }

    #[test]
    fn folds_permissions_config_commands_and_legacy_models() {
        let mut thread = ChatThread::default();
        apply_session_response(
            &mut thread,
            &json!({
                "sessionId":"ses_1",
                "configOptions":[{
                    "id":"model","name":"Model","category":"model","type":"select",
                    "currentValue":"a",
                    "options":[{"value":"a","name":"Model A"},{"group":"g","name":"Group",
                        "options":[{"value":"b","name":"Model B"}]}]
                }],
                "modes":{"currentModeId":"build","availableModes":[
                    {"id":"plan","name":"Plan"},{"id":"build","name":"Build"}]}
            }),
            "ses_1",
        );
        let model = thread
            .config_options
            .iter()
            .find(|option| option.is_model())
            .unwrap();
        assert_eq!(model.choices.len(), 2);
        assert_eq!(thread.active_mode_name().as_deref(), Some("Build"));
        assert_eq!(thread.status, ChatStatus::Ready);

        apply_permission_request(
            &mut thread,
            json!(7),
            &json!({
                "sessionId":"ses_1",
                "toolCall":{"toolCallId":"t1","title":"Edit file","kind":"edit","status":"pending"},
                "options":[{"optionId":"once","name":"Allow once","kind":"allow_once"},
                    {"optionId":"reject","name":"Reject","kind":"reject_once"}]
            }),
        );
        assert_eq!(thread.status, ChatStatus::Attention);
        let pending = thread.pending_permission.clone().unwrap();
        assert_eq!(pending.options.len(), 2);
        assert_eq!(pending.tool.title, "Edit file");
        resolve_permission(&mut thread);
        assert!(thread.pending_permission.is_none());
        assert_eq!(thread.status, ChatStatus::Working);

        apply_update(
            &mut thread,
            &json!({"sessionUpdate":"available_commands_update","availableCommands":[
                {"name":"review","description":"Review code","input":{"hint":"path"}}]}),
        );
        assert_eq!(thread.commands[0].name, "review");
        assert_eq!(thread.commands[0].hint, "path");

        let mut legacy = ChatThread::default();
        apply_session_response(
            &mut legacy,
            &json!({"models":{"currentModelId":"m1","availableModels":[
                {"modelId":"m1","name":"One"}]}}),
            "ses_2",
        );
        assert_eq!(
            legacy
                .config_options
                .iter()
                .find(|option| option.is_model())
                .unwrap()
                .current_value,
            "m1"
        );
        apply_config_applied(&mut legacy, "model", &json!("m2"), &json!({}));
        assert_eq!(
            legacy
                .config_options
                .iter()
                .find(|option| option.is_model())
                .unwrap()
                .current_value,
            "m2"
        );
    }
}
