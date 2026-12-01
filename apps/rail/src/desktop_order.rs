//! Narrow extension of the pinned winvd 0.0.49 private ABI, used only in the worker.
use std::ffi::c_void;
use windows::Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, IServiceProvider};
use windows::core::{GUID, HRESULT, IUnknown, Interface};

#[repr(C)]
struct ManagerVtable {
    base: windows::core::IUnknown_Vtbl,
    // Count, MoveView, CanMoveView, Current, Desktops, Adjacent, Switch,
    // SwitchAndMoveForeground, Create (slots 3 through 11 in winvd).
    preceding: [usize; 9],
    move_desktop: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> HRESULT,
    remove: usize,
    find: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
}

pub fn move_desktop(id: GUID, index: u32) -> windows::core::Result<()> {
    // winvd initializes COM on this worker thread before this call. Query the exact
    // pinned interface; do not guess a vtable for another Windows interface version.
    unsafe {
        let provider: IServiceProvider = CoCreateInstance(
            &GUID::from_u128(0xc2f03a33_21f5_47fa_b4bb_156362a2f239),
            None,
            CLSCTX_LOCAL_SERVER,
        )?;
        let mut raw = std::ptr::null_mut();
        (provider.vtable().QueryService)(
            provider.as_raw(),
            &GUID::from_u128(0xc5e0cdca_7b6e_41b2_9fc4_d93975cc467b),
            &GUID::from_u128(0x53f5ca0b_158f_4124_900c_057158060b27),
            &mut raw,
        )
        .ok()?;
        if raw.is_null() {
            return Err(windows::core::Error::from_hresult(
                windows::Win32::Foundation::E_POINTER,
            ));
        }
        let manager = IUnknown::from_raw(raw);
        let vtable = &**(manager.as_raw() as *const *const ManagerVtable);
        let mut desktop = std::ptr::null_mut();
        (vtable.find)(manager.as_raw(), &id, &mut desktop).ok()?;
        if desktop.is_null() {
            return Err(windows::core::Error::from_hresult(
                windows::Win32::Foundation::E_POINTER,
            ));
        }
        let desktop = IUnknown::from_raw(desktop);
        (vtable.move_desktop)(manager.as_raw(), desktop.as_raw(), index).ok()
    }
}
