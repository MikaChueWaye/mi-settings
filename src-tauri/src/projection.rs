//! Projection ("Watch on TV"): switch the display topology between
//! Duplicate and external-only — the native equivalent of Win+P.
//! Never touches brightness; the curtain never touches topology.

use windows::Win32::Devices::Display::{
    SetDisplayConfig, SDC_APPLY, SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTERNAL,
};

pub fn set_external_only(external: bool) -> Result<(), String> {
    let topology = if external {
        SDC_TOPOLOGY_EXTERNAL
    } else {
        SDC_TOPOLOGY_CLONE
    };
    let rc = unsafe { SetDisplayConfig(None, None, topology | SDC_APPLY) };
    if rc == 0 {
        Ok(())
    } else if external {
        Err(format!(
            "switching to the external display failed (code {rc}) — is one connected?"
        ))
    } else {
        Err(format!("switching back to Duplicate failed (code {rc})"))
    }
}
