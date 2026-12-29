//! Core Audio endpoint IDs are opaque. Never match a device by its display name.
use super::{Apartment, allocated_string};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    eCapture, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Input,
    Output,
}

impl Flow {
    const fn native(self) -> EDataFlow {
        match self {
            Self::Input => eCapture,
            Self::Output => eRender,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

fn device_id(device: &IMMDevice) -> Option<String> {
    // SAFETY: GetId transfers a CoTaskMem string to the caller.
    unsafe { allocated_string(device.GetId().ok()?) }
}

fn label(device: &IMMDevice) -> Option<String> {
    // SAFETY: the property store and PROPVARIANT live through the conversion.
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let value = store.GetValue(&FRIENDLY_NAME).ok()?;
        allocated_string(PropVariantToStringAlloc(&value).ok()?)
    }
}

fn default_id(devices: &IMMDeviceEnumerator, flow: Flow, role: ERole) -> Option<String> {
    // SAFETY: the enumerator is used only in its apartment.
    let device = unsafe { devices.GetDefaultAudioEndpoint(flow.native(), role) }.ok()?;
    device_id(&device)
}

#[must_use]
pub fn endpoints(flow: Flow) -> Vec<Endpoint> {
    let _com = Apartment::enter();
    // SAFETY: all COM objects are local. Never activate an input or open a capture stream.
    unsafe {
        let Ok(devices) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return vec![];
        };
        let Ok(active) = devices.EnumAudioEndpoints(flow.native(), DEVICE_STATE_ACTIVE) else {
            return vec![];
        };
        let default = default_id(&devices, flow, eConsole);
        (0..active.GetCount().unwrap_or(0))
            .filter_map(|idx| {
                let device = active.Item(idx).ok()?;
                let id = device_id(&device)?;
                let name = label(&device).filter(|s| !s.trim().is_empty())?;
                Some(Endpoint {
                    selected: default.as_ref() == Some(&id),
                    id,
                    name,
                })
            })
            .collect()
    }
}

// Windows has no public default endpoint setter for Win32 desktop apps. Use
// only this exact IPolicyConfig IID, with its ten methods before SetDefaultEndpoint.
// Unsupported versions, denied calls and failed readback go to Settings.
#[derive(Clone)]
#[repr(transparent)]
struct Policy(IUnknown);

#[repr(C)]
struct PolicyVtbl {
    base: IUnknown_Vtbl,
    format_period_share_and_properties: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT,
}

// SAFETY: repr(transparent) COM pointer, exact IID and matching vtable prefix.
unsafe impl Interface for Policy {
    type Vtable = PolicyVtbl;
    const IID: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
}

impl Policy {
    fn set(&self, id: &str, role: ERole) -> bool {
        let id = HSTRING::from(id);
        // SAFETY: the endpoint ID remains NUL terminated until the synchronous call returns.
        unsafe { (self.vtable().set_default)(self.as_raw(), PCWSTR(id.as_ptr()), role).is_ok() }
    }
}

#[must_use]
pub fn select_endpoint(flow: Flow, id: &str) -> bool {
    if id.is_empty() || !endpoints(flow).iter().any(|d| d.id == id) {
        return false;
    }
    let _com = Apartment::enter();
    let class = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    // SAFETY: CoCreateInstance checks the requested interface IDs before returning.
    let (Ok(devices), Ok(policy)) = (unsafe {
        (
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL),
            CoCreateInstance::<_, Policy>(&class, None, CLSCTX_ALL),
        )
    }) else {
        return false;
    };
    // Preserve the user's independent communications role.
    let roles = [eConsole, eMultimedia];
    let old = roles.map(|role| default_id(&devices, flow, role));
    if roles.iter().all(|&role| policy.set(id, role))
        && roles
            .iter()
            .all(|&role| default_id(&devices, flow, role).as_deref() == Some(id))
    {
        return true;
    }
    for (role, previous) in roles.into_iter().zip(old) {
        if let Some(old) = previous
            && old != id
            && default_id(&devices, flow, role).as_deref() == Some(id)
        {
            let _ = policy.set(&old, role);
        }
    }
    false
}
