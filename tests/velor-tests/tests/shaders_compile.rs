use render_engine::shader_compiler::compile_hlsl_file;
use std::path::PathBuf;

#[test]
fn all_project_hlsl_shaders_compile_cleanly() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("shaders");

    let vs = compile_hlsl_file(&root.join("fullscreen_vs.hlsl"), "main", "vs_5_0");
    assert!(vs.is_ok(), "fullscreen_vs failed: {vs:?}");

    let icon_vs = compile_hlsl_file(&root.join("icon_quad.hlsl"), "vs_main", "vs_5_0");
    assert!(icon_vs.is_ok(), "icon_quad vs failed: {icon_vs:?}");
    let icon_ps = compile_hlsl_file(&root.join("icon_quad.hlsl"), "ps_main", "ps_5_0");
    assert!(icon_ps.is_ok(), "icon_quad ps failed: {icon_ps:?}");

    let ind_vs = compile_hlsl_file(&root.join("indicator.hlsl"), "vs_main", "vs_5_0");
    assert!(ind_vs.is_ok(), "indicator vs failed: {ind_vs:?}");
    let ind_ps = compile_hlsl_file(&root.join("indicator.hlsl"), "ps_main", "ps_5_0");
    assert!(ind_ps.is_ok(), "indicator ps failed: {ind_ps:?}");

    for ps_file in [
        "kawase_down.hlsl",
        "kawase_up.hlsl",
        "flat_minimal.hlsl",
        "frosted_glass.hlsl",
        "liquid_glass.hlsl",
        "liquid_bubbles.hlsl",
        "live_wallpaper.hlsl",
        "live_pill.hlsl",
        "contrast_map.hlsl",
        "aura_glow.hlsl",
    ] {
        let res = compile_hlsl_file(&root.join(ps_file), "main", "ps_5_0");
        assert!(res.is_ok(), "{ps_file} failed: {res:?}");
    }
}
