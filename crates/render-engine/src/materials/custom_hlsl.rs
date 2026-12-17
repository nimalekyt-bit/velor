use std::path::Path;

use crate::shader_compiler::compile_hlsl_file;

pub fn compile_custom_shader(path: &Path) -> Result<Vec<u8>, String> {
    compile_hlsl_file(path, "main", "ps_5_0")
        .map_err(|e| format!("{}: {}", e.shader_name, e.message))
}
