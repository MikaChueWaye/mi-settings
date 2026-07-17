//! Screen curtain: darken the internal laptop panel via WMI brightness,
//! leaving the display topology untouched — the TV never notices.
//!
//! WMI monitor brightness only exists for internal panels, so external
//! displays are unaffected by construction. On machines without an
//! internal panel the WMI class is missing and both calls fail with a
//! clear message.

use std::time::Duration;

use crate::script;

/// These are tiny known-good scripts, not user code: a short timeout
/// keeps a hung WMI provider from blocking the toggle for 30 s.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Restore target when the pre-curtain brightness is unknown.
pub const DEFAULT_RESTORE: u32 = 70;

const READ_SCRIPT: &str = "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object -First 1).CurrentBrightness";

pub fn read_brightness() -> Result<u32, String> {
    let out = script::run_raw(READ_SCRIPT, TIMEOUT)
        .map_err(|e| format!("cannot read panel brightness (no internal panel?): {e}"))?;
    out.trim()
        .parse()
        .map_err(|_| format!("unexpected brightness value '{}'", out.trim()))
}

pub fn set_brightness(level: u32) -> Result<(), String> {
    let cmd = format!(
        "Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Select-Object -First 1 | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=0; Brightness={level}}} | Out-Null"
    );
    script::run_raw(&cmd, TIMEOUT)
        .map(|_| ())
        .map_err(|e| format!("cannot set panel brightness (no internal panel?): {e}"))
}
