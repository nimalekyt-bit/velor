use super::store::Record;
use super::{Usage, handle};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{FILETIME, HANDLE, WAIT_TIMEOUT};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::core::PWSTR;

// Windows can leave an open interval behind after a crash. Reject entries
// without a matching, still-running instance already alive at LastUsedTimeStart.
// Hold one representative handle per sensor. Its exit triggers a new snapshot.
pub(super) fn live(records: &[Vec<Record>; 2]) -> (Usage, Vec<OwnedHandle>) {
    if records.iter().all(Vec::is_empty) {
        return (Usage::default(), Vec::new());
    }
    let mut found = [false; 2];
    let mut waits = Vec::new();
    let mut name = [0u16; 1024];
    for pid in process_ids() {
        if (0..2).all(|i| found[i] || records[i].is_empty()) {
            break;
        }
        let Some((owner, birth)) = open(pid) else {
            continue;
        };
        let mut used = false;
        for desktop in [true, false] {
            if !(0..2).any(|i| {
                !found[i]
                    && records[i]
                        .iter()
                        .any(|r| r.desktop == desktop && birth <= r.start)
            }) {
                continue;
            }
            let Some(key) = identity(handle(&owner), desktop, &mut name) else {
                continue;
            };
            for (active, candidates) in found.iter_mut().zip(records) {
                if !*active && matches_record(candidates, desktop, &key, birth) {
                    *active = true;
                    used = true;
                }
            }
        }
        if used {
            waits.push(owner);
        }
    }
    (
        Usage {
            microphone: found[0],
            camera: found[1],
        },
        waits,
    )
}

fn matches_record(records: &[Record], desktop: bool, key: &str, birth: u64) -> bool {
    records
        .iter()
        .any(|r| r.desktop == desktop && birth <= r.start && r.name == key)
}

fn process_ids() -> Vec<u32> {
    let mut ids = vec![0u32; 4096];
    let mut bytes = 0;
    // SAFETY: capacity is passed in bytes as required by EnumProcesses.
    if unsafe {
        EnumProcesses(
            ids.as_mut_ptr(),
            std::mem::size_of_val(&ids[..]) as u32,
            &mut bytes,
        )
    }
    .is_err()
    {
        return Vec::new();
    }
    ids.truncate(bytes as usize / size_of::<u32>());
    ids
}

fn open(pid: u32) -> Option<(OwnedHandle, u64)> {
    // SAFETY: query and wait access only. Keep the handle alive through all
    // queries and move it to the wait array only if an active record matches.
    unsafe {
        let h = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )
        .ok()?;
        let owner = OwnedHandle::from_raw_handle(h.0);
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user).ok()?;
        let birth = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
        (WaitForSingleObject(h, 0) == WAIT_TIMEOUT).then_some((owner, birth))
    }
}

fn identity(h: HANDLE, desktop: bool, buf: &mut [u16]) -> Option<String> {
    let mut len = buf.len() as u32;
    let ptr = PWSTR(buf.as_mut_ptr());
    // SAFETY: both APIs take the buffer capacity in UTF-16 code units.
    // Package family length includes NUL, unlike QueryFullProcessImageNameW.
    unsafe {
        if desktop {
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, ptr, &mut len).ok()?;
        } else {
            GetPackageFamilyName(h, &mut len, ptr).ok().ok()?;
            len = len.checked_sub(1)?;
        }
    }
    let name = String::from_utf16_lossy(buf.get(..len as usize)?).to_lowercase();
    Some(if desktop {
        name.replace('\\', "#")
    } else {
        name
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_open_records_do_not_follow_a_restarted_app() {
        let entries = [
            Record {
                name: "c:#apps#capture.exe".into(),
                desktop: true,
                start: 42,
            },
            Record {
                name: "capture_x64".into(),
                desktop: false,
                start: 71,
            },
        ];
        assert!(matches_record(&entries, true, "c:#apps#capture.exe", 39));
        assert!(!matches_record(&entries, true, "c:#apps#capture.exe", 43));
        assert!(!matches_record(&entries, true, "capture.exe", 39));
        assert!(matches_record(&entries, false, "capture_x64", 71));
        assert!(!matches_record(&entries, true, "capture_x64", 39));
    }
}
