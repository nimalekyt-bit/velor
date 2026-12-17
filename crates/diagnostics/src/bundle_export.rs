use std::io::{Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;

use crate::flight_recorder::FlightRecorder;
use crate::handle_leak_watch::sample_process_handles;

pub fn export_diagnostic_bundle(
    logs_dir: &Path,
    config_file: &Path,
    recorder: &FlightRecorder,
    system_report: &str,
    output_zip: &Path,
) -> std::io::Result<()> {
    if let Some(parent) = output_zip.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(output_zip)?;
    let mut writer = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default();

    write_bytes(
        &mut writer,
        "system_report.txt",
        system_report.as_bytes(),
        opts,
    )?;
    if let Ok(handles_json) = serde_json::to_string_pretty(&sample_process_handles()) {
        write_bytes(
            &mut writer,
            "handles_snapshot.json",
            handles_json.as_bytes(),
            opts,
        )?;
    }
    if let Ok(flight_json) = serde_json::to_string_pretty(&recorder.snapshot()) {
        write_bytes(
            &mut writer,
            "flight_recorder.json",
            flight_json.as_bytes(),
            opts,
        )?;
    }
    if config_file.exists()
        && let Ok(raw_cfg) = std::fs::read(config_file)
    {
        write_bytes(&mut writer, "config.toml", &raw_cfg, opts)?;
    }
    if logs_dir.exists()
        && let Ok(entries) = std::fs::read_dir(logs_dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && let Some(name) = p.file_name().and_then(|n| n.to_str())
                && let Ok(mut f) = std::fs::File::open(&p)
            {
                let mut buf = Vec::new();
                if f.read_to_end(&mut buf).is_ok() {
                    let _ = write_bytes(&mut writer, &format!("logs/{name}"), &buf, opts);
                }
            }
        }
    }

    writer.finish().map_err(std::io::Error::other)?;
    Ok(())
}

fn write_bytes(
    writer: &mut zip::ZipWriter<std::fs::File>,
    name: &str,
    data: &[u8],
    opts: SimpleFileOptions,
) -> std::io::Result<()> {
    writer
        .start_file(name, opts)
        .map_err(std::io::Error::other)?;
    writer.write_all(data)
}
