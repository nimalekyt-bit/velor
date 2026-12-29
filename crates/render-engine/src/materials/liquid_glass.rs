use std::path::Path;

use super::compile_or_embedded;

pub fn compile_ps(shader_dir: Option<&Path>) -> Result<Vec<u8>, String> {
    compile_or_embedded(
        shader_dir,
        "liquid_glass.hlsl",
        include_bytes!(concat!(env!("OUT_DIR"), "/liquid_glass.main.cso")),
        "main",
        "ps_5_0",
    )
}
