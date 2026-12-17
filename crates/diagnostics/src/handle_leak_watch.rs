use serde::{Deserialize, Serialize};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HandleSnapshot {
    pub gdi_objects: u32,
    pub user_objects: u32,
    pub os_handles: u32,
    pub working_set_mb: f32,
}

#[must_use]
pub fn sample_process_handles() -> HandleSnapshot {
    // SAFETY: Querying resource counters for the current process handle only.
    unsafe {
        let proc_handle = GetCurrentProcess();
        let gdi_objects = GetGuiResources(proc_handle, GR_GDIOBJECTS);
        let user_objects = GetGuiResources(proc_handle, GR_USEROBJECTS);
        let mut os_handles = 0_u32;
        let _ = GetProcessHandleCount(proc_handle, &mut os_handles);

        let mut mem = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        let working_set_mb = if GetProcessMemoryInfo(
            proc_handle,
            &mut mem,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .is_ok()
        {
            mem.WorkingSetSize as f32 / (1024.0 * 1024.0)
        } else {
            0.0
        };

        HandleSnapshot {
            gdi_objects,
            user_objects,
            os_handles,
            working_set_mb,
        }
    }
}
