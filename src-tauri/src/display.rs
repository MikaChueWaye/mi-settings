//! Counting physical external display targets (works in Duplicate mode,
//! because it enumerates display *targets*, not logical monitors).

use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};

/// Count active display targets whose output technology is not an internal
/// (embedded laptop panel) connection.
pub fn count_external() -> Result<u32, String> {
    // The topology can change between sizing and querying; retry a few times.
    for _ in 0..3 {
        let mut num_paths: u32 = 0;
        let mut num_modes: u32 = 0;
        let err = unsafe {
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut num_paths, &mut num_modes)
        };
        if err != ERROR_SUCCESS {
            return Err(format!(
                "GetDisplayConfigBufferSizes failed (Win32 error {})",
                err.0
            ));
        }

        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> =
            vec![unsafe { std::mem::zeroed() }; num_paths as usize];
        let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> =
            vec![unsafe { std::mem::zeroed() }; num_modes as usize];

        let err = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut num_paths,
                paths.as_mut_ptr(),
                &mut num_modes,
                modes.as_mut_ptr(),
                None,
            )
        };
        if err == ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        if err != ERROR_SUCCESS {
            return Err(format!("QueryDisplayConfig failed (Win32 error {})", err.0));
        }
        paths.truncate(num_paths as usize);

        let mut external: u32 = 0;
        for path in &paths {
            let mut name: DISPLAYCONFIG_TARGET_DEVICE_NAME = unsafe { std::mem::zeroed() };
            name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            name.header.size = std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            name.header.adapterId = path.targetInfo.adapterId;
            name.header.id = path.targetInfo.id;

            let rc = unsafe { DisplayConfigGetDeviceInfo(&mut name.header) };
            if rc != 0 {
                // Cannot identify this target; do not count it as external.
                continue;
            }

            let tech = name.outputTechnology;
            let internal = tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS;
            if !internal {
                external += 1;
            }
        }
        return Ok(external);
    }
    Err("QueryDisplayConfig kept reporting ERROR_INSUFFICIENT_BUFFER".to_string())
}
