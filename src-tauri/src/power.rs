//! Lid-close action read/write via the native Power Management API.

use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL, WIN32_ERROR};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerSetActiveScheme,
    PowerWriteACValueIndex, PowerWriteDCValueIndex,
};

/// Power buttons & lid subgroup: 4f971e89-eebd-4455-a8de-9e59040e7347
static SUB_BUTTONS: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
/// Lid close action setting: 5ca83367-6e45-459f-a27b-476b1d01c936
static LID_ACTION: GUID = GUID::from_u128(0x5ca83367_6e45_459f_a27b_476b1d01c936);

fn check(err: WIN32_ERROR, what: &str) -> Result<(), String> {
    if err == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("{what} failed (Win32 error {})", err.0))
    }
}

/// RAII wrapper around the `LocalAlloc`-owned GUID returned by `PowerGetActiveScheme`.
struct ActiveScheme(*mut GUID);

impl ActiveScheme {
    fn get() -> Result<Self, String> {
        let mut guid: *mut GUID = std::ptr::null_mut();
        check(
            unsafe { PowerGetActiveScheme(None, &mut guid) },
            "PowerGetActiveScheme",
        )?;
        if guid.is_null() {
            return Err("PowerGetActiveScheme returned a null scheme GUID".to_string());
        }
        Ok(Self(guid))
    }

    fn as_ptr(&self) -> *const GUID {
        self.0 as *const GUID
    }
}

impl Drop for ActiveScheme {
    fn drop(&mut self) {
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0.cast())));
        }
    }
}

/// Read the current lid-close action for (AC, DC).
/// 0 = do nothing, 1 = sleep, 2 = hibernate, 3 = shut down.
pub fn read_lid_actions() -> Result<(u32, u32), String> {
    let scheme = ActiveScheme::get()?;
    let sub: *const GUID = &SUB_BUTTONS;
    let setting: *const GUID = &LID_ACTION;
    let mut ac: u32 = 0;
    let mut dc: u32 = 0;
    unsafe {
        check(
            PowerReadACValueIndex(None, Some(scheme.as_ptr()), Some(sub), Some(setting), &mut ac),
            "PowerReadACValueIndex",
        )?;
        // Unlike the AC variant, the DC variant returns a raw u32 in windows 0.61.
        check(
            WIN32_ERROR(PowerReadDCValueIndex(
                None,
                Some(scheme.as_ptr()),
                Some(sub),
                Some(setting),
                &mut dc,
            )),
            "PowerReadDCValueIndex",
        )?;
    }
    Ok((ac, dc))
}

/// Write `action` as the lid-close action for both AC and DC, then re-apply
/// the active scheme so the change takes effect immediately.
pub fn write_lid_action(action: u32) -> Result<(), String> {
    let scheme = ActiveScheme::get()?;
    let sub: *const GUID = &SUB_BUTTONS;
    let setting: *const GUID = &LID_ACTION;
    unsafe {
        check(
            PowerWriteACValueIndex(None, scheme.as_ptr(), Some(sub), Some(setting), action),
            "PowerWriteACValueIndex",
        )?;
        // Unlike the AC variant, the DC variant returns a raw u32 in windows 0.61.
        check(
            WIN32_ERROR(PowerWriteDCValueIndex(
                None,
                scheme.as_ptr(),
                Some(sub),
                Some(setting),
                action,
            )),
            "PowerWriteDCValueIndex",
        )?;
        check(
            PowerSetActiveScheme(None, Some(scheme.as_ptr())),
            "PowerSetActiveScheme",
        )?;
    }
    Ok(())
}
