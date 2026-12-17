use std::path::Path;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{ID3DBlob, ID3DInclude};
use windows::core::{PCSTR, PSTR};

#[derive(Debug, Clone)]
pub struct ShaderCompileError {
    pub shader_name: String,
    pub message: String,
}

pub fn compile_hlsl_file(
    path: &Path,
    entry_point: &str,
    target_profile: &str,
) -> Result<Vec<u8>, ShaderCompileError> {
    let source = std::fs::read_to_string(path).map_err(|e| ShaderCompileError {
        shader_name: path.display().to_string(),
        message: e.to_string(),
    })?;
    compile_hlsl_source(
        &source,
        &path.to_string_lossy(),
        path.parent(),
        entry_point,
        target_profile,
    )
}

pub fn compile_hlsl_source(
    source: &str,
    source_name: &str,
    include_dir: Option<&Path>,
    entry_point: &str,
    target_profile: &str,
) -> Result<Vec<u8>, ShaderCompileError> {
    // Inline local `#include "common/..."` directives cleanly without custom COM callbacks.
    let expanded = expand_local_includes(source, include_dir);

    let mut code: Option<ID3DBlob> = None;
    let mut err_blob: Option<ID3DBlob> = None;
    let entry_c = std::ffi::CString::new(entry_point).unwrap_or_default();
    let target_c = std::ffi::CString::new(target_profile).unwrap_or_default();
    let name_c = std::ffi::CString::new(source_name).unwrap_or_default();

    // SAFETY: Calling D3DCompile with valid source byte slice and null-terminated entry/profile strings.
    let res = unsafe {
        D3DCompile(
            expanded.as_ptr().cast(),
            expanded.len(),
            PCSTR(name_c.as_ptr().cast()),
            None,
            None::<&ID3DInclude>,
            PCSTR(entry_c.as_ptr().cast()),
            PCSTR(target_c.as_ptr().cast()),
            0,
            0,
            &mut code,
            Some(&mut err_blob),
        )
    };

    if let Err(err) = res {
        let msg = err_blob
            .map(|b| unsafe {
                let ptr = b.GetBufferPointer().cast::<u8>();
                let len = b.GetBufferSize();
                String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
            })
            .unwrap_or_else(|| err.to_string());
        return Err(ShaderCompileError {
            shader_name: source_name.to_owned(),
            message: msg,
        });
    }

    let blob = code.ok_or_else(|| ShaderCompileError {
        shader_name: source_name.to_owned(),
        message: "empty D3DCompile blob".to_owned(),
    })?;

    // SAFETY: Reading compiled DXBC bytecode slice from ID3DBlob.
    let bytes = unsafe {
        let ptr = blob.GetBufferPointer().cast::<u8>();
        let len = blob.GetBufferSize();
        std::slice::from_raw_parts(ptr, len).to_vec()
    };
    let _ = PSTR::null();
    Ok(bytes)
}

fn expand_local_includes(source: &str, base_dir: Option<&Path>) -> String {
    let Some(dir) = base_dir else {
        return source.to_owned();
    };
    let mut out = String::with_capacity(source.len());
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#include \"")
            && let Some(rel) = rest.strip_suffix('"')
        {
            let candidate = dir.join(rel);
            if let Ok(inc) = std::fs::read_to_string(&candidate) {
                out.push_str(&inc);
                out.push('\n');
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}
