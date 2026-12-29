//! Declarative display data only. No paths, commands, callbacks or timers.
use crate::{PluginWidgetMeta, UiNode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const API_VERSION: u16 = 1;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostEvent {
    ConfigurationChanged,
    SessionChanged,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Updates {
    Static,
    OnEvent(HostEvent),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    pub api_version: u16,
    pub meta: PluginWidgetMeta,
    pub updates: Updates,
    pub width_dip: f32,
    pub root: UiNode,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
    Version,
    Identity,
    Dimensions,
    TooManyNodes,
    TooDeep,
    Text,
    Icon,
    Number,
    Capacity,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedWidget(Widget);
impl ValidatedWidget {
    pub fn root(&self) -> &UiNode {
        &self.0.root
    }
    pub fn width_dip(&self) -> f32 {
        self.0.width_dip
    }
}
impl Widget {
    pub fn validate(self) -> Result<ValidatedWidget, Rejected> {
        if self.api_version != API_VERSION {
            return Err(Rejected::Version);
        }
        if self.meta.id.is_empty()
            || self.meta.id.len() > 64
            || !self
                .meta
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
            || self.meta.name.chars().count() > 80
            || self.meta.version.len() > 32
        {
            return Err(Rejected::Identity);
        }
        if !self.width_dip.is_finite() || !(32.0..=240.).contains(&self.width_dip) {
            return Err(Rejected::Dimensions);
        }
        let mut pending = vec![(&self.root, 0)];
        let mut nodes = 0;
        let mut characters = 0;
        while let Some((node, depth)) = pending.pop() {
            nodes += 1;
            if nodes > 32 {
                return Err(Rejected::TooManyNodes);
            }
            if depth > 4 {
                return Err(Rejected::TooDeep);
            }
            match node {
                UiNode::Text(s) => {
                    characters += s.chars().count();
                    if characters > 512 || s.chars().any(unsafe_character) {
                        return Err(Rejected::Text);
                    }
                }
                UiNode::Icon { name } => {
                    if !["note", "clock", "check", "info"].contains(&name.as_str()) {
                        return Err(Rejected::Icon);
                    }
                }
                UiNode::ProgressBar { value_0_to_1 } => {
                    if !value_0_to_1.is_finite() || !(0.0..=1.).contains(value_0_to_1) {
                        return Err(Rejected::Number);
                    }
                }
                UiNode::Spacer { width_dip } => {
                    if !width_dip.is_finite() || !(0.0..=64.).contains(width_dip) {
                        return Err(Rejected::Number);
                    }
                }
                UiNode::Row {
                    spacing_dip,
                    children,
                } => {
                    if !spacing_dip.is_finite() || !(0.0..=16.).contains(spacing_dip) {
                        return Err(Rejected::Number);
                    }
                    if children.len() > 32 {
                        return Err(Rejected::TooManyNodes);
                    }
                    pending.extend(children.iter().map(|n| (n, depth + 1)));
                }
            }
        }
        Ok(ValidatedWidget(self))
    }
}
fn unsafe_character(c: char) -> bool {
    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
}
pub fn note(text: &str) -> Widget {
    let text: String = text
        .chars()
        .filter(|c| !unsafe_character(*c))
        .take(80)
        .collect();
    Widget {
        api_version: API_VERSION,
        meta: PluginWidgetMeta {
            id: "builtin.note".into(),
            name: "Note".into(),
            version: "1".into(),
        },
        updates: Updates::OnEvent(HostEvent::ConfigurationChanged),
        width_dip: ((text.chars().count() as f32 * 6.5) + 30.).clamp(64., 200.),
        root: UiNode::Row {
            spacing_dip: 6.,
            children: vec![
                UiNode::Icon {
                    name: "note".into(),
                },
                UiNode::Text(text),
            ],
        },
    }
}
#[derive(Default)]
pub struct WidgetHost {
    widgets: BTreeMap<String, ValidatedWidget>,
}
impl WidgetHost {
    pub fn publish(&mut self, widget: Widget) -> Result<bool, Rejected> {
        let id = widget.meta.id.clone();
        let widget = widget.validate()?;
        if self.widgets.get(&id) == Some(&widget) {
            return Ok(false);
        }
        if self.widgets.len() >= 4 && !self.widgets.contains_key(&id) {
            return Err(Rejected::Capacity);
        }
        self.widgets.insert(id, widget);
        Ok(true)
    }
    pub fn get(&self, id: &str) -> Option<&ValidatedWidget> {
        self.widgets.get(id)
    }
    pub fn remove(&mut self, id: &str) -> bool {
        self.widgets.remove(id).is_some()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_external_execution_names_and_non_finite_geometry() {
        let mut w = note("Work");
        w.root = UiNode::Icon {
            name: "https://example.com/code".into(),
        };
        assert_eq!(w.validate(), Err(Rejected::Icon));
        let mut w = note("Work");
        w.width_dip = f32::NAN;
        assert_eq!(w.validate(), Err(Rejected::Dimensions));
        let mut w = note("Work");
        w.root = UiNode::ProgressBar {
            value_0_to_1: f32::INFINITY,
        };
        assert_eq!(w.validate(), Err(Rejected::Number));
    }
    #[test]
    fn bounded_tree_and_text_cannot_exhaust_the_header() {
        let mut w = note("Work");
        for _ in 0..8 {
            w.root = UiNode::Row {
                spacing_dip: 0.,
                children: vec![w.root],
            };
        }
        assert_eq!(w.validate(), Err(Rejected::TooDeep));
        assert!(note(&"а".repeat(1000)).validate().is_ok());
    }
    #[test]
    fn unchanged_event_output_never_requests_another_frame() {
        let mut host = WidgetHost::default();
        assert_eq!(host.publish(note("Read")), Ok(true));
        for _ in 0..100 {
            assert_eq!(host.publish(note("Read")), Ok(false));
        }
        assert!(host.remove("builtin.note"));
        assert!(!host.remove("builtin.note"));
    }
}
