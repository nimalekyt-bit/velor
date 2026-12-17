use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

use crate::paths::VelorPaths;

pub fn export_profile_zip(paths: &VelorPaths, output_zip: &Path) -> std::io::Result<()> {
    if let Some(parent) = output_zip.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(output_zip)?;
    let mut writer = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default();

    let cfg = paths.config_file();
    if cfg.exists() {
        append_file(&mut writer, &cfg, "config.toml", opts)?;
    }

    append_dir_files(&mut writer, &paths.themes_dir, "themes", opts)?;
    append_dir_files(&mut writer, &paths.locales_dir, "locales", opts)?;
    writer.finish().map_err(std::io::Error::other)?;
    Ok(())
}

fn append_dir_files(
    writer: &mut zip::ZipWriter<std::fs::File>,
    dir: &Path,
    prefix: &str,
    opts: SimpleFileOptions,
) -> std::io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_file()
            && let Some(name) = p.file_name().and_then(|n| n.to_str())
        {
            append_file(writer, &p, &format!("{prefix}/{name}"), opts)?;
        }
    }
    Ok(())
}

fn append_file(
    writer: &mut zip::ZipWriter<std::fs::File>,
    src: &Path,
    archive_name: &str,
    opts: SimpleFileOptions,
) -> std::io::Result<()> {
    let mut f = std::fs::File::open(src)?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    writer
        .start_file(archive_name, opts)
        .map_err(std::io::Error::other)?;
    writer.write_all(&buf)?;
    Ok(())
}
