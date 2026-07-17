//! Registry write helpers for custom tweaks (winreg). HKLM writes fail
//! without elevation — the error message says so and the caller rolls the
//! toggle state back.

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

use crate::tweaks::{RegRoot, RegType};

/// Write one value (creating the key path if needed).
/// Returns a human-readable success message for `lastResult` / Test.
pub fn write_value(
    root: RegRoot,
    path: &str,
    value_name: &str,
    reg_type: RegType,
    data: &str,
) -> Result<String, String> {
    let (hive, root_name) = match root {
        RegRoot::Hkcu => (RegKey::predef(HKEY_CURRENT_USER), "HKCU"),
        RegRoot::Hklm => (RegKey::predef(HKEY_LOCAL_MACHINE), "HKLM"),
    };
    let hint = if root == RegRoot::Hklm {
        " — HKLM writes usually need the app to run elevated"
    } else {
        ""
    };

    let (key, _disposition) = hive
        .create_subkey(path)
        .map_err(|e| format!("cannot open {root_name}\\{path}: {e}{hint}"))?;

    match reg_type {
        RegType::Dword => {
            let value = parse_dword(data)?;
            key.set_value(value_name, &value).map_err(|e| {
                format!("cannot write {root_name}\\{path}\\{value_name}: {e}{hint}")
            })?;
        }
        RegType::String => {
            key.set_value(value_name, &data).map_err(|e| {
                format!("cannot write {root_name}\\{path}\\{value_name}: {e}{hint}")
            })?;
        }
    }
    Ok(format!("{root_name}\\{path}\\{value_name} = {data}"))
}

/// Parse DWORD data as u32 (decimal, or hex with a 0x prefix).
pub fn parse_dword(data: &str) -> Result<u32, String> {
    let text = data.trim();
    let parsed = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16)
    } else {
        text.parse::<u32>()
    };
    parsed.map_err(|_| format!("'{data}' is not a valid DWORD (expected a u32)"))
}
