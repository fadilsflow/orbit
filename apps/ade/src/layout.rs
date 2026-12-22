//! The version 4+ layout representation shared with the Electron release.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Node {
    #[serde(rename = "leaf")]
    Pane { pane_id: String, session_id: String },
    Split {
        split_id: String,
        direction: Direction,
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    pub fn ids(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        match self {
            Self::Pane { session_id, .. } => Box::new(std::iter::once(session_id.as_str())),
            Self::Split { first, second, .. } => Box::new(first.ids().chain(second.ids())),
        }
    }

    pub fn retain(self, keep: &impl Fn(&str) -> bool) -> Option<Self> {
        match self {
            Self::Pane { ref session_id, .. } => keep(session_id).then_some(self),
            Self::Split {
                split_id,
                direction,
                ratio,
                first,
                second,
            } => match (first.retain(keep), second.retain(keep)) {
                (Some(first), Some(second)) => Some(Self::Split {
                    split_id,
                    direction,
                    ratio,
                    first: Box::new(first),
                    second: Box::new(second),
                }),
                (remaining, None) | (None, remaining) => remaining,
            },
        }
    }

    fn replace(&mut self, target: &str, replacement: &Node) -> bool {
        match self {
            Self::Pane { session_id, .. } if session_id == target => {
                *self = replacement.clone();
                true
            }
            Self::Split { first, second, .. } => {
                first.replace(target, replacement) || second.replace(target, replacement)
            }
            _ => false,
        }
    }

    fn leaf(&self, target: &str) -> Option<Self> {
        match self {
            Self::Pane { session_id, .. } if session_id == target => Some(self.clone()),
            Self::Split { first, second, .. } => first.leaf(target).or_else(|| second.leaf(target)),
            _ => None,
        }
    }

    fn insert(&mut self, target: &str, incoming: Self, direction: Direction, before: bool) -> bool {
        let Some(leaf) = self.leaf(target) else {
            return false;
        };
        let (first, second) = if before {
            (incoming, leaf)
        } else {
            (leaf, incoming)
        };
        self.replace(
            target,
            &Self::Split {
                split_id: Uuid::new_v4().to_string(),
                direction,
                ratio: 0.5,
                first: Box::new(first),
                second: Box::new(second),
            },
        )
    }

    fn new_pane(id: &str) -> Self {
        Self::Pane {
            pane_id: Uuid::new_v4().to_string(),
            session_id: id.into(),
        }
    }

    pub fn resize(&mut self, id: &str, new_ratio: f32) {
        if let Self::Split {
            split_id,
            ratio,
            first,
            second,
            ..
        } = self
        {
            if split_id == id {
                *ratio = new_ratio.clamp(0.1, 0.9);
            } else {
                first.resize(id, new_ratio);
                second.resize(id, new_ratio);
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_title: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub root: Node,
    pub focus: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tabs {
    pub active_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_custom_title: Option<bool>,
    pub active_index: usize,
    pub parked: Vec<Tab>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Layout {
    pub root: Option<Node>,
    pub focus: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Tabs>,
}

impl Layout {
    pub fn all_tabs(&self) -> Vec<Tab> {
        let Some(root) = &self.root else {
            return Vec::new();
        };
        let mut all = self
            .tabs
            .as_ref()
            .map(|tabs| tabs.parked.clone())
            .unwrap_or_default();
        let active = Tab {
            id: self
                .tabs
                .as_ref()
                .map(|tabs| tabs.active_id.clone())
                .unwrap_or_else(|| root.ids().next().unwrap_or("tab").to_owned()),
            custom_title: self.tabs.as_ref().and_then(|tabs| tabs.active_custom_title),
            title: self
                .tabs
                .as_ref()
                .and_then(|tabs| tabs.active_title.clone()),
            root: root.clone(),
            focus: self.focus.clone(),
        };
        let index = self
            .tabs
            .as_ref()
            .map_or(0, |tabs| tabs.active_index)
            .min(all.len());
        all.insert(index, active);
        all
    }

    pub fn activate(&mut self, id: &str) {
        self.apply_tabs(self.all_tabs(), id);
    }

    fn apply_tabs(&mut self, mut all: Vec<Tab>, id: &str) {
        if all.is_empty() {
            *self = Self::default();
            return;
        }
        let index = all.iter().position(|tab| tab.id == id).unwrap_or(0);
        let tab = all.remove(index);
        self.root = Some(tab.root);
        self.focus = tab.focus;
        self.tabs = Some(Tabs {
            active_id: tab.id,
            active_title: tab.title,
            active_custom_title: tab.custom_title,
            active_index: index,
            parked: all,
        });
    }

    pub fn add(&mut self, id: &str, direction: Option<Direction>) {
        if self.open(id) {
            return;
        }
        if let (Some(direction), Some(root), Some(focus)) = (direction, &mut self.root, &self.focus)
            && root.insert(focus, Node::new_pane(id), direction, false)
        {
            self.focus = Some(id.into());
            return;
        }
        let mut all = self.all_tabs();
        all.push(Tab {
            id: Uuid::new_v4().to_string(),
            custom_title: None,
            title: None,
            root: Node::new_pane(id),
            focus: Some(id.into()),
        });
        let active = all.last().unwrap().id.clone();
        self.apply_tabs(all, &active);
    }

    pub fn open(&mut self, session: &str) -> bool {
        let all = self.all_tabs();
        let Some(tab) = all
            .iter()
            .find(|tab| tab.root.ids().any(|id| id == session))
        else {
            return false;
        };
        let active = tab.id.clone();
        self.apply_tabs(all, &active);
        self.focus = Some(session.into());
        true
    }

    pub fn rename(&mut self, name: &str) {
        let Some(active) = self.all_tabs().into_iter().find(|tab| {
            self.tabs
                .as_ref()
                .is_none_or(|tabs| tab.id == tabs.active_id)
        }) else {
            return;
        };
        if self.tabs.is_none() {
            self.activate(&active.id);
        }
        if let Some(tabs) = &mut self.tabs {
            tabs.active_title = (!name.trim().is_empty()).then(|| name.trim().into());
            tabs.active_custom_title = tabs.active_title.as_ref().map(|_| true);
        }
    }

    pub fn reorder_tab(&mut self, source: &str, target: &str) {
        let mut all = self.all_tabs();
        let Some(from) = all.iter().position(|tab| tab.id == source) else {
            return;
        };
        let Some(to) = all.iter().position(|tab| tab.id == target) else {
            return;
        };
        let Some(active) = self.tabs.as_ref().map(|tabs| tabs.active_id.clone()) else {
            return;
        };
        let tab = all.remove(from);
        all.insert(to, tab);
        self.apply_tabs(all, &active);
    }

    pub fn move_pane(&mut self, source: &str, target: &str, placement: Option<(Direction, bool)>) {
        if source == target {
            return;
        }
        let mut tabs = self.all_tabs();
        let Some(from) = tabs.iter().position(|tab| tab.root.leaf(source).is_some()) else {
            return;
        };
        let Some(to) = tabs.iter().position(|tab| tab.root.leaf(target).is_some()) else {
            return;
        };
        let active = tabs[to].id.clone();
        let incoming = tabs[from].root.leaf(source).unwrap();
        if let Some((direction, before)) = placement {
            let remaining = tabs[from].root.clone().retain(&|id| id != source);
            if let Some(root) = remaining {
                tabs[from].root = root;
                if tabs[from].focus.as_deref() == Some(source) {
                    let focus = tabs[from].root.ids().next().map(str::to_owned);
                    tabs[from].focus = focus;
                }
                tabs[to].root.insert(target, incoming, direction, before);
                tabs[to].focus = Some(source.into());
            } else {
                tabs[to].root.insert(target, incoming, direction, before);
                tabs[to].focus = Some(source.into());
                tabs.remove(from);
            }
        } else {
            let outgoing = tabs[to].root.leaf(target).unwrap();
            if from == to {
                let placeholder = Node::new_pane("");
                tabs[from].root.replace(source, &placeholder);
                tabs[to].root.replace(target, &incoming);
                tabs[from].root.replace("", &outgoing);
            } else {
                tabs[from].root.replace(source, &outgoing);
                if tabs[from].focus.as_deref() == Some(source) {
                    tabs[from].focus = Some(target.into());
                }
                tabs[to].root.replace(target, &incoming);
            }
            tabs[to].focus = Some(source.into());
        }
        self.apply_tabs(tabs, &active);
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        let selected = self
            .tabs
            .as_ref()
            .map(|tabs| tabs.active_id.clone())
            .unwrap_or_default();
        let remaining = self
            .all_tabs()
            .into_iter()
            .filter_map(|mut tab| {
                tab.root = tab.root.retain(&keep)?;
                if !tab
                    .focus
                    .as_ref()
                    .is_some_and(|focus| tab.root.ids().any(|id| id == focus))
                {
                    tab.focus = tab.root.ids().next().map(str::to_owned);
                }
                Some(tab)
            })
            .collect();
        self.apply_tabs(remaining, &selected);
    }
}
