use std::path::Path;

use super::compile_or_embedded;

pub fn compile_ps(shader_dir: Option<&Path>) -> Result<Vec<u8>, String> {
    compile_or_embedded(
        shader_dir,
        "aura_glow.hlsl",
        include_bytes!(concat!(env!("OUT_DIR"), "/aura_glow.main.cso")),
        "main",
        "ps_5_0",
    )
}
