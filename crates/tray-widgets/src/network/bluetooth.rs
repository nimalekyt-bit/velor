//! Read Windows' cached device properties. No radio discovery, pairing or GATT requests.
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_ContainerId, DEVPKEY_Device_DeviceDesc, DEVPKEY_Device_FriendlyName,
    DEVPROP_TYPE_BYTE, DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING, DEVPROP_TYPE_UINT32, DEVPROPKEY,
    DEVPROPTYPE,
};
use windows::core::{GUID, w};

const BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessory {
    pub name: String,
    pub percent: u8,
}

struct Set(HDEVINFO);
impl Drop for Set {
    fn drop(&mut self) {
        // SAFETY: this wrapper owns a successful SetupDiGetClassDevsW result.
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

impl Set {
    fn property(
        &self,
        info: &SP_DEVINFO_DATA,
        key: &DEVPROPKEY,
        data: &mut [u8],
    ) -> Option<(DEVPROPTYPE, usize)> {
        let mut kind = DEVPROPTYPE::default();
        let mut size = 0;
        // SAFETY: the slice carries its size, and the device belongs to this live set.
        unsafe {
            SetupDiGetDevicePropertyW(self.0, info, key, &mut kind, Some(data), Some(&mut size), 0)
                .ok()?;
        }
        (size as usize <= data.len()).then_some((kind, size as usize))
    }
    fn name(&self, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<String> {
        let mut bytes = [0u8; 1024];
        let (ty, len) = self.property(info, key, &mut bytes)?;
        if ty != DEVPROP_TYPE_STRING || !len.is_multiple_of(2) {
            return None;
        }
        let text: Vec<_> = bytes[..len]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&w| w != 0)
            .collect();
        let s = String::from_utf16_lossy(&text);
        (!s.trim().is_empty()).then_some(s)
    }
}

fn percentage(ty: DEVPROPTYPE, data: &[u8]) -> Option<u8> {
    let value = match ty {
        DEVPROP_TYPE_BYTE if data.len() == 1 => u32::from(data[0]),
        DEVPROP_TYPE_UINT32 => u32::from_le_bytes(data.try_into().ok()?),
        _ => return None,
    };
    (value <= 100).then_some(value as u8)
}

#[must_use]
pub fn bluetooth_batteries() -> Vec<Accessory> {
    let mut devices = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for bus in [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDEVICE")] {
        // SAFETY: read-only query scoped to present devices on Bluetooth buses.
        let Ok(handle) =
            (unsafe { SetupDiGetClassDevsW(None, bus, None, DIGCF_ALLCLASSES | DIGCF_PRESENT) })
        else {
            continue;
        };
        let set = Set(handle);
        for i in 0.. {
            let mut entry = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: cbSize is initialized and the set lives until enumeration finishes.
            if unsafe { SetupDiEnumDeviceInfo(set.0, i, &mut entry) }.is_err() {
                break;
            }
            let mut raw = [0u8; 4];
            let Some(percent) = set
                .property(&entry, &BATTERY, &mut raw)
                .and_then(|(ty, len)| percentage(ty, &raw[..len]))
            else {
                continue;
            };
            let Some(name) = set
                .name(&entry, &DEVPKEY_Device_FriendlyName)
                .or_else(|| set.name(&entry, &DEVPKEY_Device_DeviceDesc))
            else {
                continue;
            };
            let mut container = [0u8; 16];
            if set.property(&entry, &DEVPKEY_Device_ContainerId, &mut container)
                == Some((DEVPROP_TYPE_GUID, 16))
                && container != [0; 16]
                && !seen.insert(container)
            {
                continue;
            }
            devices.push(Accessory { name, percent });
        }
    }
    devices.sort_by_key(|d| d.percent);
    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_values_require_a_known_type_and_range() {
        assert_eq!(percentage(DEVPROP_TYPE_BYTE, &[0]), Some(0));
        assert_eq!(percentage(DEVPROP_TYPE_UINT32, &[100, 0, 0, 0]), Some(100));
        assert_eq!(percentage(DEVPROP_TYPE_BYTE, &[255]), None);
        assert_eq!(percentage(DEVPROP_TYPE_BYTE, &[]), None);
        assert_eq!(percentage(DEVPROP_TYPE_UINT32, &[5, 1, 0, 0]), None);
        assert_eq!(percentage(DEVPROP_TYPE_STRING, &[5]), None);
    }
}
