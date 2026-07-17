//! Rule trigger evaluators: external display, battery, running process,
//! time window. The watcher batches expensive probes through `EvalContext`
//! so a tick only snapshots processes / reads the clock when an armed rule
//! actually needs it.

use std::collections::HashSet;

use windows::Win32::Foundation::{CloseHandle, SYSTEMTIME};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
    TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::display;
use crate::tweaks::Trigger;

// `GetLocalTime` lives in Win32_System_SystemInformation, a windows-crate
// feature this project does not enable (Cargo.toml is frozen). It is a
// trivial kernel32 export with no error path, so link it directly.
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lpsystemtime: *mut SYSTEMTIME);
}

/// One-off evaluation (used when arming a rule): probes exactly what the
/// trigger needs, right now.
pub fn evaluate(trigger: &Trigger) -> Result<bool, String> {
    match trigger {
        Trigger::ExternalDisplay => Ok(display::count_external()? > 0),
        Trigger::OnBattery => on_battery(),
        Trigger::ProcessRunning { process } => {
            Ok(running_process_names()?.contains(&normalize_process(process)))
        }
        Trigger::TimeWindow { start, end } => Ok(in_window(
            local_minutes(),
            parse_hhmm(start)?,
            parse_hhmm(end)?,
        )),
    }
}

/// Shared probe results for one watcher tick. `None` = not gathered
/// (not needed, or the probe failed this tick).
pub struct EvalContext {
    pub external: Option<u32>,
    pub processes: Option<HashSet<String>>,
    pub minutes: Option<u32>,
    pub on_battery: Option<bool>,
}

/// Batched evaluation against pre-gathered probes. `None` = cannot be
/// evaluated this tick (skip, keep the previous rule state).
pub fn evaluate_with(trigger: &Trigger, ctx: &EvalContext) -> Option<bool> {
    match trigger {
        Trigger::ExternalDisplay => ctx.external.map(|count| count > 0),
        Trigger::OnBattery => ctx.on_battery,
        Trigger::ProcessRunning { process } => ctx
            .processes
            .as_ref()
            .map(|set| set.contains(&normalize_process(process))),
        Trigger::TimeWindow { start, end } => {
            let now = ctx.minutes?;
            let start = parse_hhmm(start).ok()?;
            let end = parse_hhmm(end).ok()?;
            Some(in_window(now, start, end))
        }
    }
}

/// ACLineStatus == 0 means running on battery.
pub fn on_battery() -> Result<bool, String> {
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut status) }
        .map_err(|e| format!("GetSystemPowerStatus failed: {e}"))?;
    Ok(status.ACLineStatus == 0)
}

/// Snapshot every running process exe name, lowercased, via Toolhelp32.
pub fn running_process_names() -> Result<HashSet<String>, String> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
            .map_err(|e| format!("CreateToolhelp32Snapshot failed: {e}"))?;
        let mut names = HashSet::new();
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            // szExeFile is a fixed [u16; 260]; trim at the first NUL.
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            names.insert(String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase());
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        Ok(names)
    }
}

fn normalize_process(name: &str) -> String {
    name.trim().to_ascii_lowercase()
}

/// Local wall-clock time as minutes since midnight.
pub fn local_minutes() -> u32 {
    let mut time: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut time) };
    u32::from(time.wHour) * 60 + u32::from(time.wMinute)
}

/// Parse "HH:MM" into minutes since midnight.
pub fn parse_hhmm(text: &str) -> Result<u32, String> {
    let invalid = || format!("'{text}' is not a valid HH:MM time");
    let (hours, minutes) = text.trim().split_once(':').ok_or_else(invalid)?;
    let hours: u32 = hours.trim().parse().map_err(|_| invalid())?;
    let minutes: u32 = minutes.trim().parse().map_err(|_| invalid())?;
    if hours > 23 || minutes > 59 {
        return Err(invalid());
    }
    Ok(hours * 60 + minutes)
}

/// Half-open window [start, end); wraps midnight when start > end.
/// start == end is an empty window (never true).
fn in_window(now: u32, start: u32, end: u32) -> bool {
    if start == end {
        false
    } else if start < end {
        now >= start && now < end
    } else {
        now >= start || now < end
    }
}
