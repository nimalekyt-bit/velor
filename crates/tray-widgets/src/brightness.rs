use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};

struct BrightnessWorker {
    cached: Mutex<Option<f32>>,
    pending_target: Mutex<Option<f32>>,
    refresh_requested: AtomicBool,
    cv: Condvar,
    wake_lock: Mutex<bool>,
}

fn worker() -> &'static Arc<BrightnessWorker> {
    static WORKER: OnceLock<Arc<BrightnessWorker>> = OnceLock::new();
    WORKER.get_or_init(|| {
        let w = Arc::new(BrightnessWorker {
            cached: Mutex::new(None),
            pending_target: Mutex::new(None),
            refresh_requested: AtomicBool::new(true),
            cv: Condvar::new(),
            wake_lock: Mutex::new(false),
        });
        let bg = Arc::clone(&w);
        let _ = std::thread::Builder::new()
            .name("velor-brightness".to_owned())
            .spawn(move || run_worker_loop(&bg));
        w
    })
}

fn run_worker_loop(w: &BrightnessWorker) {
    loop {
        if w.refresh_requested.swap(false, Ordering::AcqRel) {
            let val = read_primary_brightness_blocking();
            if let Ok(mut g) = w.cached.lock() {
                *g = val;
            }
        }
        let target = w.pending_target.lock().ok().and_then(|mut g| g.take());
        if let Some(ratio) = target {
            if let Some(applied) = set_primary_brightness_blocking(ratio)
                && let Ok(mut g) = w.cached.lock()
            {
                *g = Some(applied);
            }
            continue;
        }
        if let Ok(mut guard) = w.wake_lock.lock() {
            while !*guard {
                guard = match w.cv.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            *guard = false;
        }
    }
}

fn wake(w: &BrightnessWorker) {
    if let Ok(mut guard) = w.wake_lock.lock() {
        *guard = true;
    }
    w.cv.notify_one();
}

#[must_use]
pub fn read_primary_brightness() -> Option<f32> {
    let w = worker();
    w.cached.lock().ok().and_then(|g| *g)
}

pub fn request_brightness_refresh() {
    let w = worker();
    w.refresh_requested.store(true, Ordering::Release);
    wake(w);
}

pub fn set_primary_brightness(ratio: f32) -> Option<f32> {
    let clamped = ratio.clamp(0.0, 1.0);
    win_platform::power_monitor::publish_brightness((clamped * 100.).round() as u8);
    let w = worker();
    if let Ok(mut g) = w.cached.lock() {
        *g = Some(clamped);
    }
    if let Ok(mut g) = w.pending_target.lock() {
        *g = Some(clamped);
    }
    wake(w);
    Some(clamped)
}

fn with_primary_monitor<T>(f: impl FnOnce(&PHYSICAL_MONITOR) -> Option<T>) -> Option<T> {
    // SAFETY: Standard DDC/CI physical monitor enumeration and cleanup on dedicated worker thread.
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0_u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count).is_err() || count == 0 {
            return None;
        }
        let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon, &mut monitors).is_err() {
            return None;
        }
        let res = monitors.first().and_then(f);
        let _ = DestroyPhysicalMonitors(&monitors);
        res
    }
}

fn read_primary_brightness_blocking() -> Option<f32> {
    with_primary_monitor(|pm| {
        let (mut min_b, mut cur_b, mut max_b) = (0_u32, 0_u32, 0_u32);
        let ok = unsafe {
            GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) != 0
        };
        if !ok || max_b <= min_b {
            return None;
        }
        Some(((cur_b.saturating_sub(min_b)) as f32 / (max_b - min_b) as f32).clamp(0.0, 1.0))
    })
}

fn set_primary_brightness_blocking(clamped: f32) -> Option<f32> {
    with_primary_monitor(|pm| {
        let (mut min_b, mut cur_b, mut max_b) = (0_u32, 0_u32, 0_u32);
        unsafe {
            if GetMonitorBrightness(pm.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b) == 0
                || max_b <= min_b
            {
                return None;
            }
            let target = min_b + ((max_b - min_b) as f32 * clamped).round() as u32;
            if SetMonitorBrightness(pm.hPhysicalMonitor, target) == 0 {
                return None;
            }
        }
        Some(clamped)
    })
}
