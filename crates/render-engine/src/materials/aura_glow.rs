use std::path::Path;

use super::compile_or_embedded;

pub fn compile_ps(shader_dir: Option<&Path>) -> Result<Vec<u8>, String> {
    compile_or_embedded(
        shader_dir,
        "aura_glow.hlsl",
        include_str!("../../../../assets/shaders/aura_glow.hlsl"),
        "main",
        "ps_5_0",
    )
}
