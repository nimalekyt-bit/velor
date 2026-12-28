//! A named object in the logon session survives until the last handle closes.
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

pub struct ShellOwner(HANDLE);
impl ShellOwner {
    pub fn claim() -> windows::core::Result<Option<Self>> {
        Self::named(r"Local\Velor.DesktopOwner.v1")
    }
    fn named(name: &str) -> windows::core::Result<Option<Self>> {
        let name = HSTRING::from(name);
        // SAFETY: handle lifetime defines ownership. No thread acquires the mutex.
        unsafe {
            let owner = Self(CreateMutexW(None, false, &name)?);
            let existing = GetLastError() == ERROR_ALREADY_EXISTS;
            Ok((!existing).then_some(owner))
        }
    }
}
impl Drop for ShellOwner {
    fn drop(&mut self) {
        // SAFETY: unique owned kernel handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_owner_per_session() {
        let name = format!(r"Local\Velor.Test.{}", std::process::id());
        let owner = ShellOwner::named(&name).unwrap().unwrap();
        assert!(ShellOwner::named(&name).unwrap().is_none());
        drop(owner);
        assert!(ShellOwner::named(&name).unwrap().is_some());
    }
}
