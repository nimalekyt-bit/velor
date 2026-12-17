use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginWidgetMeta {
    pub id: String,
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UiNode {
    Text(String),
    Icon {
        name: String,
    },
    ProgressBar {
        value_0_to_1: f32,
    },
    Spacer {
        width_dip: f32,
    },
    Row {
        spacing_dip: f32,
        children: Vec<UiNode>,
    },
}
