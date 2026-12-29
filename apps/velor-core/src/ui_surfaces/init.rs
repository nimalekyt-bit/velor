use super::*;
pub fn init_render_context(
    gpu: GpuDevice,
    host: &HostWindow,
    monitor: &MonitorInfo,
    bounds: PhysicalRect,
    use_capture: bool,
) -> Result<RenderContext, String> {
    let shader_dir = PathBuf::from("assets/shaders");
    let shader_dir_opt = shader_dir.exists().then_some(shader_dir.as_path());
    let render_engine = PanelRenderEngine::new(&gpu.device, shader_dir_opt)?;
    let overlay = D2DOverlayRenderer::new(&gpu.device).ok();
    let dcomp = DCompSurface::create(&gpu.device, host.hwnd(), bounds)?;
    let capture = DesktopCaptureRoi::new(
        &gpu.device,
        bounds.width().max(1) as u32,
        bounds.height().max(1) as u32,
    )
    .ok();
    let hdr_info = render_engine::hdr_tonemap::query_primary_hdr_info(&gpu.device);
    Ok(RenderContext {
        sound: [0.; 4],
        sound_glass: [0.; 4],
        wallpapers: Default::default(),
        gpu,
        dcomp,
        render_engine,
        overlay,
        capture,
        icon_cache: IconGpuCache::new(256),
        scheduler: RenderScheduler::new(monitor.refresh_hz),
        hdr_info,
        use_capture,
        capture_allowed: false,
    })
}
