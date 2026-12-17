use std::path::Path;

use super::compile_or_embedded;

pub fn compile_ps(shader_dir: Option<&Path>) -> Result<Vec<u8>, String> {
    compile_or_embedded(
        shader_dir,
        "flat_minimal.hlsl",
        include_str!("../../../../assets/shaders/flat_minimal.hlsl"),
        "main",
        "ps_5_0",
    )
}
