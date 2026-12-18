//! Local IPC so desktop keybindings can toggle the overlay without a portal.
//!
//! On Linux the running instance listens on `$XDG_RUNTIME_DIR/qutm.sock`.
//! A second process started with `--toggle-passthrough` / `--toggle-overlay`
//! writes a one-line command and exits immediately.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_log::log::{info, warn};

pub const EVENT_TOGGLE_PASSTHROUGH: &str = "cli-toggle-passthrough";

const CMD_TOGGLE: &str = "toggle-passthrough";

fn socket_path() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    runtime.join("qutm.sock")
}

pub fn wants_toggle(args: &[String]) -> bool {
    args.iter()
        .any(|a| a == "--toggle-passthrough" || a == "--toggle-overlay")
}

/// If this process was started only to toggle a running instance, send the
/// command and return `true` so the caller can exit without opening a window.
pub fn maybe_handle_cli_and_exit() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if !wants_toggle(&args) {
        return false;
    }

    match send_toggle() {
        Ok(()) => {
            eprintln!("qutm: sent toggle to running instance");
            true
        }
        Err(e) => {
            eprintln!("qutm: could not reach running instance ({e})");
            eprintln!(
                "Start Qutm first, then bind a desktop shortcut to: qutm --toggle-passthrough"
            );
            std::process::exit(1);
        }
    }
}

pub fn send_toggle() -> Result<(), String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok();
    stream
        .write_all(format!("{CMD_TOGGLE}\n").as_bytes())
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn start_listener(app: AppHandle) {
    let path = socket_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }

    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            warn!("ipc: failed to bind {}: {e}", path.display());
            return;
        }
    };

    info!("ipc: listening on {}", path.display());

    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let mut buf = String::new();
                    if stream.read_to_string(&mut buf).is_err() {
                        continue;
                    }
                    let cmd = buf.trim();
                    if cmd == CMD_TOGGLE
                        || cmd == "toggle"
                        || cmd == "toggle-overlay"
                    {
                        info!("ipc: received {cmd}");
                        let _ = app.emit(EVENT_TOGGLE_PASSTHROUGH, ());
                    } else if !cmd.is_empty() {
                        warn!("ipc: unknown command {cmd:?}");
                    }
                }
                Err(e) => {
                    warn!("ipc: accept error: {e}");
                    break;
                }
            }
        }
    });
}

pub fn cleanup_socket() {
    let path = socket_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::wants_toggle;

    #[test]
    fn detects_toggle_flags() {
        assert!(wants_toggle(&[
            "qutm".into(),
            "--toggle-passthrough".into()
        ]));
        assert!(wants_toggle(&["qutm".into(), "--toggle-overlay".into()]));
        assert!(!wants_toggle(&["qutm".into()]));
    }
}
