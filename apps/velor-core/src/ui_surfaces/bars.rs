use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn tick_bars(
    smoke_test: bool,
    dt: f32,
    time_sec: f32,
    mon: &MonitorInfo,
    i18n: &I18nService,
    guard: &mut VelorAppState,
    theme: &mut ThemeConfig,
    rctx: &mut RenderContext,
    surfaces: &mut UiSurfaces,
) -> bool {
    let osd_active = surfaces.volume_osd.tick(
        smoke_test,
        surfaces.top_bar.as_mut(),
        dt,
        time_sec,
        mon,
        i18n,
        guard,
        theme,
        rctx,
    );
    if let Some(ref mut bar) = surfaces.top_bar {
        let acts = bar.tick(i18n, dt, time_sec, theme, guard, rctx, smoke_test);
        for act in acts {
            dispatch_top_bar_action(mon, act, i18n, guard, theme, rctx, surfaces);
        }
    }
    let sec_acts = surfaces
        .multi_mon
        .sync_and_tick(smoke_test, i18n, dt, time_sec, guard, theme, rctx);
    for (sec_mon, act) in sec_acts {
        dispatch_top_bar_action(&sec_mon, act, i18n, guard, theme, rctx, surfaces);
    }

    osd_active
}
