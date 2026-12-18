//! Linux session / display-server helpers shared by overlay and shortcuts.

/// True when the process is in a Wayland session (native Wayland, not XWayland-only).
pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|t| t.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
}

/// True when the session is X11 (or XWayland apps forced via GDK_BACKEND=x11
/// when WAYLAND_DISPLAY is unset for this process).
pub fn is_x11() -> bool {
    if is_wayland() {
        return false;
    }
    std::env::var_os("DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|t| t.eq_ignore_ascii_case("x11"))
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_beats_x11_when_both_hints_present() {
        // SAFETY: tests run single-threaded here; we restore env after.
        unsafe {
            std::env::set_var("WAYLAND_DISPLAY", "wayland-0");
            std::env::set_var("XDG_SESSION_TYPE", "wayland");
            std::env::set_var("DISPLAY", ":0");
        }
        assert!(is_wayland());
        assert!(!is_x11());
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
            std::env::remove_var("XDG_SESSION_TYPE");
            std::env::remove_var("DISPLAY");
        }
    }
}
