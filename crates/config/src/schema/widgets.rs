use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteSettings {
    pub enabled: bool,
    pub text: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    pub note: NoteSettings,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widgets_are_opt_in_and_keep_unicode_notes() {
        let default: WidgetSettings = toml::from_str("").unwrap();
        assert!(!default.note.enabled);
        let w = WidgetSettings {
            note: NoteSettings {
                enabled: true,
                text: "Заметка".into(),
            },
        };
        assert_eq!(
            toml::from_str::<WidgetSettings>(&toml::to_string(&w).unwrap()).unwrap(),
            w
        );
    }
}
