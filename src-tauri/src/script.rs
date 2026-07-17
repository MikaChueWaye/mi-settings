//! PowerShell runner for custom tweaks: hidden window (CREATE_NO_WINDOW),
//! 30 s timeout with kill, exit code + stderr captured for `lastResult`.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TIMEOUT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(100);
const MAX_MESSAGE: usize = 400;

/// Run a PowerShell script and wait for it (max 30 s).
/// Ok = human-readable success message, Err = failure message
/// (nonzero exit code + stderr, timeout, or launch error).
pub fn run(script: &str) -> Result<String, String> {
    if script.trim().is_empty() {
        return Ok("nothing to run (empty script)".to_string());
    }

    let mut child = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("failed to launch PowerShell: {e}"))?;

    // Drain the pipes from their own threads so a chatty script can never
    // fill a pipe buffer and deadlock against our wait loop.
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdout_thread = thread::spawn(move || drain(stdout));
    let stderr_thread = thread::spawn(move || drain(stderr));

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("script timed out after 30 s and was killed".to_string());
                }
                thread::sleep(POLL);
            }
            Err(e) => return Err(format!("failed while waiting for PowerShell: {e}")),
        }
    };

    let stdout_text = stdout_thread.join().unwrap_or_default();
    let stderr_text = stderr_thread.join().unwrap_or_default();

    if status.success() {
        let out = stdout_text.trim();
        if out.is_empty() {
            Ok("OK (exit code 0)".to_string())
        } else {
            Ok(format!("OK: {}", truncate(out)))
        }
    } else {
        let code = status
            .code()
            .map(|c| c.to_string())
            .unwrap_or_else(|| "unknown".to_string());
        let err = stderr_text.trim();
        if err.is_empty() {
            Err(format!("script failed (exit code {code})"))
        } else {
            Err(format!("exit code {code}: {}", truncate(err)))
        }
    }
}

fn drain(pipe: Option<impl Read>) -> String {
    let mut buf = Vec::new();
    if let Some(mut pipe) = pipe {
        let _ = pipe.read_to_end(&mut buf);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn truncate(text: &str) -> String {
    if text.len() <= MAX_MESSAGE {
        return text.to_string();
    }
    let mut end = MAX_MESSAGE;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}
