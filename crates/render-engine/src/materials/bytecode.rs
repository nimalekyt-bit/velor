//! Only explicitly provided material directories may override built-in objects.
//! Both packaged and development builds can have assets/shaders next to the executable.
use crate::shader_compiler::compile_hlsl_file;
use std::path::Path;

pub(crate) fn load(
    shader_dir: Option<&Path>,
    filename: &str,
    embedded: &'static [u8],
    entry: &str,
    profile: &str,
) -> Result<Vec<u8>, String> {
    if let Some(dir) = shader_dir.filter(|path| !path.ends_with("assets/shaders")) {
        let path = dir.join(filename);
        if path.is_file() {
            return compile_hlsl_file(&path, entry, profile).map_err(|err| err.message);
        }
    }
    Ok(embedded.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_asset_path_uses_embedded_object_even_in_source_tree() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/shaders");
        let bytes = load(
            Some(&dir),
            "liquid_glass.hlsl",
            b"DXBC-test",
            "unused",
            "unused",
        )
        .unwrap();
        assert_eq!(bytes, b"DXBC-test");
    }
}
