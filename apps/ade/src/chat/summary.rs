use std::collections::HashMap;

use serde_json::Value;

use super::model::ToolState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Eq(usize, usize),
    Del(usize),
    Ins(usize),
}

/// Line-oriented diff (Myers) with a bounded fallback for huge files.
pub fn diff_lines(old: Option<&str>, new: &str) -> Vec<DiffLine> {
    let old_lines: Vec<&str> = old.unwrap_or("").lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let steps = if old_lines.len() + new_lines.len() > 4000 {
        fallback_steps(old_lines.len(), new_lines.len())
    } else {
        myers(&old_lines, &new_lines)
    };
    let mut result = Vec::with_capacity(steps.len());
    for step in steps {
        match step {
            Step::Eq(a, b) => {
                result.push(DiffLine {
                    kind: DiffKind::Context,
                    text: old_lines.get(a).copied().unwrap_or("").to_owned(),
                    old_line: Some(a + 1),
                    new_line: Some(b + 1),
                });
            }
            Step::Del(a) => {
                result.push(DiffLine {
                    kind: DiffKind::Removed,
                    text: old_lines.get(a).copied().unwrap_or("").to_owned(),
                    old_line: Some(a + 1),
                    new_line: None,
                });
            }
            Step::Ins(b) => {
                result.push(DiffLine {
                    kind: DiffKind::Added,
                    text: new_lines.get(b).copied().unwrap_or("").to_owned(),
                    old_line: None,
                    new_line: Some(b + 1),
                });
            }
        }
    }
    result
}

fn fallback_steps(old: usize, new: usize) -> Vec<Step> {
    (0..old)
        .map(Step::Del)
        .chain((0..new).map(Step::Ins))
        .collect()
}

fn myers(a: &[&str], b: &[&str]) -> Vec<Step> {
    let n = a.len();
    let m = b.len();
    if n == 0 {
        return (0..m).map(Step::Ins).collect();
    }
    if m == 0 {
        return (0..n).map(Step::Del).collect();
    }
    let max = n + m;
    let offset = max as isize;
    let mut v = vec![0isize; 2 * max + 2];
    let mut trace: Vec<Vec<isize>> = Vec::new();
    let mut found = None;
    'outer: for d in 0..=max as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let ki = (k + offset) as usize;
            let mut x = if k == -d || (k != d && v[ki - 1] < v[ki + 1]) {
                v[ki + 1]
            } else {
                v[ki - 1] + 1
            };
            let mut y = x - k;
            while (x as usize) < n && (y as usize) < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[ki] = x;
            if x as usize >= n && y as usize >= m {
                found = Some(d);
                break 'outer;
            }
            k += 2;
        }
    }
    let Some(distance) = found else {
        return fallback_steps(n, m);
    };
    let mut x = n as isize;
    let mut y = m as isize;
    let mut steps = Vec::new();
    for d in (0..=distance).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let ki = (k + offset) as usize;
        let prev_k = if k == -d || (k != d && v[ki - 1] < v[ki + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = if d == 0 {
            0
        } else {
            v[(prev_k + offset) as usize]
        };
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            steps.push(Step::Eq((x - 1) as usize, (y - 1) as usize));
            x -= 1;
            y -= 1;
        }
        if d > 0 {
            if x == prev_x {
                steps.push(Step::Ins((y - 1) as usize));
                y -= 1;
            } else {
                steps.push(Step::Del((x - 1) as usize));
                x -= 1;
            }
        }
    }
    steps.reverse();
    steps
}

pub fn diff_counts(old: Option<&str>, new: &str) -> (usize, usize) {
    diff_lines(old, new)
        .into_iter()
        .fold((0, 0), |(added, removed), line| match line.kind {
            DiffKind::Added => (added + 1, removed),
            DiffKind::Removed => (added, removed + 1),
            DiffKind::Context => (added, removed),
        })
}

pub fn first_change(lines: &[DiffLine]) -> Option<(usize, usize)> {
    lines
        .iter()
        .enumerate()
        .find(|(_, line)| line.kind != DiffKind::Context)
        .map(|(index, line)| (index, line.new_line.or(line.old_line).unwrap_or(1)))
}

#[derive(Clone, Debug, Default)]
pub struct DiffInfo {
    pub added: usize,
    pub removed: usize,
    pub path: Option<String>,
    pub has_diff: bool,
}

pub fn tool_diff_info(tool: &ToolState) -> DiffInfo {
    let mut info = DiffInfo::default();
    for content in &tool.content {
        if content.kind != "diff" {
            continue;
        }
        info.has_diff = true;
        if info.path.is_none() {
            info.path = content.path.clone();
        }
        let (added, removed) = diff_counts(
            content.old_text.as_deref(),
            content.new_text.as_deref().unwrap_or(""),
        );
        info.added += added;
        info.removed += removed;
    }
    info
}

#[derive(Clone, Debug, Default)]
pub struct ToolSummary {
    pub verb: String,
    pub primary: String,
    pub detail: Option<String>,
    pub added: usize,
    pub removed: usize,
}

impl ToolSummary {
    pub fn label(&self) -> String {
        match (self.verb.is_empty(), self.primary.is_empty()) {
            (true, _) => self.primary.clone(),
            (false, true) => self.verb.clone(),
            (false, false) => format!("{} {}", self.verb, self.primary),
        }
    }
}

pub fn tool_input(tool: &ToolState) -> Option<Value> {
    let raw = tool.raw_input.as_deref()?;
    serde_json::from_str::<Value>(raw).ok()
}

pub fn first_string(value: Option<&Value>, keys: &[&str]) -> Option<String> {
    let value = value?;
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    })
}

fn first_number(value: Option<&Value>, keys: &[&str]) -> Option<i64> {
    let value = value?;
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_i64))
}

pub fn base_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(trimmed)
        .to_owned()
}

pub fn tool_path(tool: &ToolState, input: Option<&Value>) -> Option<String> {
    if let Some(location) = tool
        .locations
        .first()
        .filter(|path| !path.trim().is_empty())
    {
        return Some(location.clone());
    }
    if let Some(path) = first_string(
        input,
        &[
            "path",
            "filePath",
            "file_path",
            "file",
            "target_file",
            "targetFile",
            "abspath",
            "absPath",
            "filename",
            "fileName",
        ],
    ) {
        return Some(path);
    }
    tool.content
        .iter()
        .find_map(|content| content.path.clone().filter(|path| !path.is_empty()))
}

fn line_range(input: Option<&Value>) -> Option<String> {
    let start = first_number(
        input,
        &["startLine", "start_line", "start", "line", "lineStart"],
    );
    let end = first_number(input, &["endLine", "end_line", "end", "lineEnd"]);
    if let (Some(start), Some(end)) = (start, end) {
        return Some(format!("L{start}-{end}"));
    }
    let offset = first_number(input, &["offset"]);
    let limit = first_number(input, &["limit", "count", "lines"])
        .or_else(|| first_number(input, &["lines"]));
    match (offset, limit) {
        (Some(offset), Some(limit)) if limit > 0 => Some(format!("L{offset}-{}", offset + limit)),
        _ => None,
    }
}

fn running_verb(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "read" => "Reading",
        "edit" => "Editing",
        "delete" => "Deleting",
        "move" => "Moving",
        "search" => "Searching",
        "execute" => "Running",
        "think" => "Thinking",
        "fetch" => "Fetching",
        "switch_mode" => "Switching mode",
        _ => return None,
    })
}

fn done_verb(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "read" => "Read",
        "edit" => "Edited",
        "delete" => "Deleted",
        "move" => "Moved",
        "search" => "Searched",
        "execute" => "Ran",
        "think" => "Thinking",
        "fetch" => "Fetched",
        "switch_mode" => "Switched mode",
        _ => return None,
    })
}

fn sentence(value: &str) -> String {
    let words = value.replace(['_', '-'], " ");
    let words = words.trim().to_lowercase();
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => words,
    }
}

pub fn describe_tool(tool: &ToolState) -> ToolSummary {
    let input = tool_input(tool);
    let status = tool.status.to_ascii_lowercase();
    let running = matches!(
        status.as_str(),
        "pending" | "in_progress" | "in-progress" | "running"
    );
    let kind = tool.kind.as_str();
    let verb = if running {
        running_verb(kind)
    } else {
        done_verb(kind)
    }
    .unwrap_or("")
    .to_owned();
    let title = tool.title.trim();
    let diff = tool_diff_info(tool);
    match kind {
        "read" | "delete" | "move" => {
            let path = tool_path(tool, input.as_ref());
            let primary = path
                .as_deref()
                .map(base_name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    if title.is_empty() {
                        "file".into()
                    } else {
                        title.to_owned()
                    }
                });
            ToolSummary {
                verb,
                primary,
                detail: if kind == "read" {
                    line_range(input.as_ref())
                } else {
                    None
                },
                added: 0,
                removed: 0,
            }
        }
        "edit" => {
            let path = tool_path(tool, input.as_ref());
            let primary = path
                .as_deref()
                .map(base_name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| {
                    if title.is_empty() {
                        "file".into()
                    } else {
                        title.to_owned()
                    }
                });
            ToolSummary {
                verb,
                primary,
                detail: None,
                added: diff.added,
                removed: diff.removed,
            }
        }
        "execute" => {
            let command =
                first_string(input.as_ref(), &["command", "cmd", "script", "commandLine"])
                    .unwrap_or_else(|| {
                        if title.is_empty() {
                            "command".into()
                        } else {
                            title.to_owned()
                        }
                    });
            ToolSummary {
                verb,
                primary: command,
                detail: None,
                added: 0,
                removed: 0,
            }
        }
        "search" => {
            let query = first_string(
                input.as_ref(),
                &["query", "pattern", "q", "search", "searchTerm", "regex"],
            )
            .unwrap_or_else(|| title.to_owned());
            ToolSummary {
                verb,
                primary: query,
                detail: None,
                added: 0,
                removed: 0,
            }
        }
        "fetch" => {
            let url = first_string(input.as_ref(), &["url", "uri", "href", "link"])
                .unwrap_or_else(|| title.to_owned());
            ToolSummary {
                verb,
                primary: url,
                detail: None,
                added: 0,
                removed: 0,
            }
        }
        "think" => {
            let thought = first_string(input.as_ref(), &["thought", "text", "message"])
                .unwrap_or_else(|| {
                    if title.is_empty() {
                        "Thinking".into()
                    } else {
                        title.to_owned()
                    }
                });
            ToolSummary {
                verb,
                primary: thought,
                detail: None,
                added: 0,
                removed: 0,
            }
        }
        "switch_mode" => ToolSummary {
            verb,
            primary: if title.is_empty() {
                "mode".into()
            } else {
                title.to_owned()
            },
            detail: None,
            added: 0,
            removed: 0,
        },
        _ => {
            let primary = if title.is_empty() {
                sentence(kind)
            } else {
                title.to_owned()
            };
            ToolSummary {
                verb,
                primary,
                detail: None,
                added: diff.added,
                removed: diff.removed,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Category {
    Command,
    Read,
    Created,
    Edited,
    Deleted,
    Moved,
    Search,
    Fetch,
    Agent,
    Mode,
    Other,
}

fn category(tool: &ToolState) -> Category {
    match tool.kind.as_str() {
        "execute" => Category::Command,
        "read" => Category::Read,
        "edit" => {
            let diffs: Vec<_> = tool
                .content
                .iter()
                .filter(|content| content.kind == "diff")
                .collect();
            if !diffs.is_empty() && diffs.iter().all(|diff| diff.old_text.is_none()) {
                Category::Created
            } else {
                Category::Edited
            }
        }
        "delete" => Category::Deleted,
        "move" => Category::Moved,
        "search" => Category::Search,
        "fetch" => Category::Fetch,
        "agent" => Category::Agent,
        "switch_mode" => Category::Mode,
        _ => Category::Other,
    }
}

fn phrase(category: Category, count: usize) -> String {
    let (one, many) = match category {
        Category::Command => ("ran 1 command", format!("ran {count} commands")),
        Category::Read => ("read 1 file", format!("read {count} files")),
        Category::Created => ("created 1 file", format!("created {count} files")),
        Category::Edited => ("edited 1 file", format!("edited {count} files")),
        Category::Deleted => ("deleted 1 file", format!("deleted {count} files")),
        Category::Moved => ("moved 1 file", format!("moved {count} files")),
        Category::Search => ("ran 1 search", format!("ran {count} searches")),
        Category::Fetch => ("fetched 1 page", format!("fetched {count} pages")),
        Category::Agent => ("ran 1 agent", format!("ran {count} agents")),
        Category::Mode => ("switched mode", format!("switched mode {count} times")),
        Category::Other => ("used 1 tool", format!("used {count} tools")),
    };
    if count == 1 { one.to_owned() } else { many }
}

const MAX_ACTIVITY_PHRASES: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActivitySummary {
    pub label: String,
    pub added: usize,
    pub removed: usize,
}

pub fn summarize_activity(tools: &[&ToolState], thoughts: usize) -> Option<ActivitySummary> {
    if tools.is_empty() && thoughts == 0 {
        return None;
    }
    let mut order = Vec::new();
    let mut counts: HashMap<Category, usize> = HashMap::new();
    let mut added = 0;
    let mut removed = 0;
    for tool in tools {
        let category = category(tool);
        if !counts.contains_key(&category) {
            order.push(category);
        }
        *counts.entry(category).or_default() += 1;
        let diff = tool_diff_info(tool);
        added += diff.added;
        removed += diff.removed;
    }
    let mut entries: Vec<(String, usize)> = Vec::new();
    if thoughts > 0 {
        entries.push((
            if thoughts == 1 {
                "thought".into()
            } else {
                format!("thought {thoughts} times")
            },
            thoughts,
        ));
    }
    for category in order {
        let count = counts[&category];
        entries.push((phrase(category, count), count));
    }
    let phrases: Vec<String> = entries
        .iter()
        .take(MAX_ACTIVITY_PHRASES)
        .map(|(text, _)| text.clone())
        .collect();
    let hidden: usize = entries
        .iter()
        .skip(MAX_ACTIVITY_PHRASES)
        .map(|(_, count)| *count)
        .sum();
    let mut label = phrases.join(", ");
    if hidden > 0 {
        label.push_str(&format!(", and {hidden} more"));
    }
    if let Some(first) = label.chars().next() {
        let upper: String = first.to_uppercase().collect();
        label = format!("{upper}{}", &label[first.len_utf8()..]);
    }
    Some(ActivitySummary {
        label,
        added,
        removed,
    })
}

pub fn readable_output(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Object(_) => {
            if let Some(text) = first_string(
                Some(value),
                &["output", "stdout", "result", "text", "content", "message"],
            ) {
                return text;
            }
            let metadata = value.get("metadata");
            if let Some(diff) = first_string(metadata, &["diff"]) {
                return diff;
            }
            let file_diff = metadata
                .and_then(|metadata| metadata.get("fileDiff"))
                .or_else(|| value.get("fileDiff"));
            first_string(file_diff, &["patch", "diff"]).unwrap_or_default()
        }
        _ => String::new(),
    }
}

pub fn parse_timestamp(value: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::parse_from_rfc3339(value).ok()
}

pub fn turn_duration_ms(start: &str, end: &str) -> Option<i64> {
    let start = parse_timestamp(start)?;
    let end = parse_timestamp(end)?;
    let ms = (end - start).num_milliseconds();
    (ms >= 0).then_some(ms)
}

pub fn format_turn_duration(duration_ms: Option<i64>) -> Option<String> {
    let duration_ms = duration_ms?;
    let total_seconds = ((duration_ms as f64 / 1000.0).round() as i64).max(1);
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    Some(if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    })
}

pub fn format_token_count(value: f64) -> String {
    if !value.is_finite() || value <= 0.0 {
        return "0".into();
    }
    if value >= 1_000_000.0 {
        let value = value / 1_000_000.0;
        format!("{value:.1}M").replace(".0M", "M")
    } else if value >= 1_000.0 {
        let value = value / 1_000.0;
        format!("{value:.1}k").replace(".0k", "k")
    } else {
        format!("{value:.0}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ToolContent;
    use serde_json::json;

    fn tool(kind: &str, title: &str, status: &str, input: Option<Value>) -> ToolState {
        ToolState {
            tool_call_id: "t1".into(),
            title: title.into(),
            kind: kind.into(),
            status: status.into(),
            raw_input: input.map(|value| serde_json::to_string_pretty(&value).unwrap()),
            ..ToolState::default()
        }
    }

    #[test]
    fn diffs_and_counts_cover_add_remove_and_context() {
        let lines = diff_lines(Some("one\ntwo\nthree\n"), "one\nchanged\nthree\nfour\n");
        assert_eq!(
            lines.iter().filter(|l| l.kind == DiffKind::Added).count(),
            2
        );
        assert_eq!(
            lines.iter().filter(|l| l.kind == DiffKind::Removed).count(),
            1
        );
        assert!(
            lines
                .iter()
                .any(|line| line.kind == DiffKind::Context && line.text == "one")
        );
        assert_eq!(diff_counts(Some("a\nb"), "a\nb"), (0, 0));
        assert_eq!(diff_counts(None, "a\nb\nc"), (3, 0));
        let (index, line) = first_change(&lines).unwrap();
        assert!(index > 0 && line == 2);
    }

    #[test]
    fn describes_tool_calls_like_troupe() {
        let execute = tool(
            "execute",
            "Run check",
            "in_progress",
            Some(json!({"command":"cargo test"})),
        );
        let summary = describe_tool(&execute);
        assert_eq!(summary.label(), "Running cargo test");
        let edit = ToolState {
            content: vec![ToolContent {
                kind: "diff".into(),
                path: Some("/repo/src/lib.rs".into()),
                old_text: Some("a\nb\n".into()),
                new_text: Some("a\nc\nd\n".into()),
                ..ToolContent::default()
            }],
            ..tool("edit", "Edit", "completed", None)
        };
        let summary = describe_tool(&edit);
        assert_eq!(summary.label(), "Edited lib.rs");
        assert_eq!((summary.added, summary.removed), (2, 1));
        let read = tool(
            "read",
            "Read",
            "completed",
            Some(json!({"filePath":"/repo/src/app.rs","startLine":10,"endLine":20})),
        );
        let summary = describe_tool(&read);
        assert_eq!(summary.label(), "Read app.rs");
        assert_eq!(summary.detail.as_deref(), Some("L10-20"));
    }

    #[test]
    fn summarizes_tool_activity_and_duration() {
        let tool_a = tool(
            "execute",
            "Run",
            "completed",
            Some(json!({"command":"cargo test"})),
        );
        let tool_b = tool("read", "Read", "completed", None);
        let summary = summarize_activity(&[&tool_a, &tool_b], 2).unwrap();
        assert!(
            summary
                .label
                .starts_with("Thought 2 times, ran 1 command, read 1 file")
        );
        assert_eq!(
            format_turn_duration(turn_duration_ms(
                "2026-01-01T00:00:00.000Z",
                "2026-01-01T00:00:03.400Z"
            ))
            .as_deref(),
            Some("3s")
        );
        assert_eq!(format_token_count(1500.0), "1.5k");
    }
}
