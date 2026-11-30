#![allow(non_snake_case, dead_code)]
use std::ffi::c_void;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, Result, interface};

pub struct Device {
    pub id: String,
    pub name: String,
}

// Undocumented, but it's what every audio switcher uses (EarTrumpet, SoundSwitch...).
// Only SetDefaultEndpoint is called; the rest just pads the vtable.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn GetMixFormat(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
    fn GetDeviceFormat(&self, a: PCWSTR, b: i32, c: *mut c_void) -> HRESULT;
    fn ResetDeviceFormat(&self, a: PCWSTR) -> HRESULT;
    fn SetDeviceFormat(&self, a: PCWSTR, b: *mut c_void, c: *mut c_void) -> HRESULT;
    fn GetProcessingPeriod(&self, a: PCWSTR, b: i32, c: *mut i64, d: *mut i64) -> HRESULT;
    fn SetProcessingPeriod(&self, a: PCWSTR, b: *mut i64) -> HRESULT;
    fn GetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
    fn SetShareMode(&self, a: PCWSTR, b: *mut c_void) -> HRESULT;
    fn GetPropertyValue(&self, a: PCWSTR, b: *const c_void, c: *mut c_void) -> HRESULT;
    fn SetPropertyValue(&self, a: PCWSTR, b: *const c_void, c: *const c_void) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

unsafe fn id_of(d: &IMMDevice) -> Result<String> {
    unsafe {
        let p = d.GetId()?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s)
    }
}

pub fn list(flow: EDataFlow) -> Vec<Device> {
    unsafe {
        let Ok(col) = enumerator().and_then(|e| e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE))
        else {
            return vec![];
        };
        (0..col.GetCount().unwrap_or(0))
            .filter_map(|i| {
                let d = col.Item(i).ok()?;
                let name = d
                    .OpenPropertyStore(STGM_READ)
                    .and_then(|s| s.GetValue(&PKEY_Device_FriendlyName))
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                Some(Device {
                    id: id_of(&d).ok()?,
                    name,
                })
            })
            .collect()
    }
}

pub fn default_id(flow: EDataFlow) -> Option<String> {
    unsafe {
        id_of(
            &enumerator()
                .ok()?
                .GetDefaultAudioEndpoint(flow, eMultimedia)
                .ok()?,
        )
        .ok()
    }
}

pub fn set_default(id: &str) -> Result<()> {
    let w: Vec<u16> = id.encode_utf16().chain([0]).collect();
    unsafe {
        let pc: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            pc.SetDefaultEndpoint(PCWSTR(w.as_ptr()), role).ok()?;
        }
    }
    Ok(())
}

#[test]
fn default_is_listed() {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
    let outs = list(eRender);
    assert!(!outs.is_empty() && outs.iter().all(|d| !d.name.is_empty()));
    assert!(
        outs.iter()
            .any(|d| Some(&d.id) == default_id(eRender).as_ref())
    );
    for d in &outs {
        println!("{}  {}", d.name, d.id);
    }
}
