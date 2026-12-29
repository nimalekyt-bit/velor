use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StackView {
    #[default]
    Fan,
    Grid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "path", rename_all = "snake_case")]
pub enum StackFolder {
    Downloads,
    Screenshots,
    Desktop,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StackSettings {
    pub folders: Vec<StackFolder>,
    pub view: StackView,
}

impl Default for StackSettings {
    fn default() -> Self {
        Self {
            folders: vec![
                StackFolder::Downloads,
                StackFolder::Screenshots,
                StackFolder::Desktop,
            ],
            view: StackView::Fan,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_and_view_roundtrip_without_shell_commands() {
        let settings = StackSettings {
            folders: vec![
                StackFolder::Desktop,
                StackFolder::Custom("E:/My files".into()),
            ],
            view: StackView::Grid,
        };
        assert_eq!(
            toml::from_str::<StackSettings>(&toml::to_string(&settings).unwrap()).unwrap(),
            settings
        );
    }
    #[test]
    fn older_profiles_receive_all_three_known_folders() {
        let mut value = toml::Value::try_from(super::super::VelorConfig::default()).unwrap();
        value.as_table_mut().unwrap().remove("stacks");
        let cfg: super::super::VelorConfig = value.try_into().unwrap();
        assert_eq!(cfg.stacks, StackSettings::default());
    }
}
