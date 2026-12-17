use crate::schema::{CURRENT_SCHEMA_VERSION, VelorConfig};

pub fn migrate_toml_string(raw: &str) -> Result<VelorConfig, toml::de::Error> {
    let mut cfg: VelorConfig = toml::from_str(raw)?;
    if cfg.schema_version == 0 {
        cfg.schema_version = CURRENT_SCHEMA_VERSION;
    }
    Ok(cfg)
}
