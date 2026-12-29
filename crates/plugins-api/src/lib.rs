#![forbid(unsafe_code)]

pub mod contract;
pub mod ui_tree;
pub use contract::{
    API_VERSION, HostEvent, Rejected, Updates, ValidatedWidget, Widget, WidgetHost, note,
};

pub use ui_tree::{PluginWidgetMeta, UiNode};
