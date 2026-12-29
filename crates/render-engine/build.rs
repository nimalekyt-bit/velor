//! Compile the exact same shader model, flags and include expansion as custom materials.
#[path = "src/shader_compiler.rs"]
mod shader_compiler;
use std::{env, fs, path::PathBuf};

fn main() {
    let shaders = PathBuf::from("../../assets/shaders");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    println!("cargo:rerun-if-changed={}", shaders.display());
    println!("cargo:rerun-if-changed=src/shader_compiler.rs");

    for stem in [
        "fullscreen_vs",
        "icon_quad",
        "indicator",
        "flat_minimal",
        "frosted_glass",
        "liquid_glass",
        "aura_glow",
        "liquid_bubbles",
        "kawase_down",
        "kawase_up",
        "live_wallpaper",
        "live_pill",
        "contrast_map",
    ] {
        let entries: &[(&str, &str)] = match stem {
            "fullscreen_vs" => &[("main", "vs_5_0")],
            "indicator" | "icon_quad" => &[("vs_main", "vs_5_0"), ("ps_main", "ps_5_0")],
            _ => &[("main", "ps_5_0")],
        };
        let source = shaders.join(format!("{stem}.hlsl"));
        for &(entry, profile) in entries {
            let bytes =
                shader_compiler::compile_hlsl_file(&source, entry, profile).unwrap_or_else(|err| {
                    panic!("{} {entry} {profile}: {}", err.shader_name, err.message)
                });
            assert!(
                bytes.starts_with(b"DXBC"),
                "invalid bytecode for {stem}:{entry}"
            );
            fs::write(out.join(format!("{stem}.{entry}.cso")), bytes).expect("write shader object");
        }
    }
}
