use directories::ProjectDirs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct VelorPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub themes_dir: PathBuf,
    pub locales_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub crashes_dir: PathBuf,
    pub is_portable: bool,
}

impl VelorPaths {
    #[must_use]
    pub fn discover() -> Self {
        if let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
            && exe_dir.join("portable.flag").exists()
        {
            let mut paths = Self::portable_in(&exe_dir.join("data"));
            // Explicit per-user opt-in. Existing independent portable profiles
            // and isolated QA folders retain their own config and IPC files.
            if let Some(proj) = ProjectDirs::from("dev", "Velor", "Velor")
                && proj.config_dir().join("shared-settings.flag").is_file()
                && !exe_dir.join("isolated.flag").exists()
                && !paths.config_file().exists()
            {
                paths.config_dir = proj.config_dir().to_owned();
                paths.themes_dir = paths.config_dir.join("themes");
                paths.locales_dir = paths.config_dir.join("locales");
            }
            return paths;
        }

        if let Some(proj) = ProjectDirs::from("dev", "Velor", "Velor") {
            let config_dir = proj.config_dir().to_path_buf();
            let data_dir = proj.data_local_dir().to_path_buf();
            return Self {
                themes_dir: config_dir.join("themes"),
                locales_dir: config_dir.join("locales"),
                logs_dir: data_dir.join("logs"),
                crashes_dir: data_dir.join("crashes"),
                config_dir,
                data_dir,
                is_portable: false,
            };
        }

        Self::portable_in(Path::new("velor_data"))
    }

    #[must_use]
    pub fn portable_in(root: &Path) -> Self {
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("local"),
            themes_dir: root.join("config").join("themes"),
            locales_dir: root.join("config").join("locales"),
            logs_dir: root.join("local").join("logs"),
            crashes_dir: root.join("local").join("crashes"),
            is_portable: true,
        }
    }

    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.themes_dir,
            &self.locales_dir,
            &self.logs_dir,
            &self.crashes_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}
