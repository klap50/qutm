//! Linux session / display-server helpers shared by overlay and shortcuts.
//!
//! Distinguish two things:
//! - **GTK / WebKit backend** (`is_wayland` / `is_x11`): honors `GDK_BACKEND=x11`
//!   so shortcuts and X11-specific APIs follow the process backend (incl. XWayland).
//! - **Host compositor** (`has_wayland_compositor`): true whenever the desktop
//!   session is Wayland, even if this process runs under XWayland. Window
//!   placement (`set_position`) is ignored by Wayland compositors for both.

/// True when `GDK_BACKEND` forces the X11 backend (e.g. `x11` or `x11,wayland`).
///
/// WebKitGTK / GDK honor the first listed backend, so `GDK_BACKEND=x11` runs the
/// app under XWayland even inside a Wayland session.
pub fn gdk_forces_x11() -> bool {
    gdk_forces_x11_value(std::env::var("GDK_BACKEND").ok().as_deref())
}

pub(crate) fn gdk_forces_x11_value(gdk_backend: Option<&str>) -> bool {
    let Some(backend) = gdk_backend else {
        return false;
    };
    backend
        .split(',')
        .map(str::trim)
        .find(|s| !s.is_empty())
        .is_some_and(|first| first.eq_ignore_ascii_case("x11"))
}

/// True when the host desktop session is a Wayland compositor (independent of
/// whether this process itself uses the Wayland or X11 GDK backend).
pub fn has_wayland_compositor() -> bool {
    has_wayland_compositor_with(
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
    )
}

pub(crate) fn has_wayland_compositor_with(
    wayland_display: bool,
    session_type: Option<&str>,
) -> bool {
    wayland_display || session_type.is_some_and(|t| t.eq_ignore_ascii_case("wayland"))
}

/// True when this process should behave as native Wayland (not XWayland).
pub fn is_wayland() -> bool {
    is_wayland_with(
        std::env::var("GDK_BACKEND").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
    )
}

pub(crate) fn is_wayland_with(
    gdk_backend: Option<&str>,
    wayland_display: bool,
    session_type: Option<&str>,
) -> bool {
    if gdk_forces_x11_value(gdk_backend) {
        return false;
    }
    has_wayland_compositor_with(wayland_display, session_type)
}

/// True when this process should use X11 / XWayland shortcut and GDK paths.
pub fn is_x11() -> bool {
    is_x11_with(
        std::env::var("GDK_BACKEND").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var_os("DISPLAY").is_some(),
    )
}

pub(crate) fn is_x11_with(
    gdk_backend: Option<&str>,
    wayland_display: bool,
    session_type: Option<&str>,
    display: bool,
) -> bool {
    if gdk_forces_x11_value(gdk_backend) {
        return true;
    }
    if is_wayland_with(gdk_backend, wayland_display, session_type) {
        return false;
    }
    display || session_type.is_some_and(|t| t.eq_ignore_ascii_case("x11"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_when_session_hints_say_so() {
        assert!(is_wayland_with(None, true, Some("wayland")));
        assert!(!is_x11_with(None, true, Some("wayland"), true));
        assert!(has_wayland_compositor_with(true, Some("wayland")));
    }

    #[test]
    fn gdk_backend_x11_forces_xwayland_path() {
        assert!(gdk_forces_x11_value(Some("x11")));
        assert!(gdk_forces_x11_value(Some("x11,wayland")));
        assert!(gdk_forces_x11_value(Some(" X11 ")));
        assert!(!gdk_forces_x11_value(Some("wayland")));
        assert!(!gdk_forces_x11_value(Some("wayland,x11")));
        assert!(!gdk_forces_x11_value(None));

        assert!(!is_wayland_with(Some("x11"), true, Some("wayland")));
        assert!(is_x11_with(Some("x11"), true, Some("wayland"), true));
        assert!(is_x11_with(
            Some("x11,wayland"),
            true,
            Some("wayland"),
            false,
        ));
        // Host is still a Wayland compositor (placement must maximize).
        assert!(has_wayland_compositor_with(true, Some("wayland")));
    }

    #[test]
    fn pure_x11_session_has_no_wayland_compositor() {
        assert!(!is_wayland_with(None, false, Some("x11")));
        assert!(is_x11_with(None, false, Some("x11"), true));
        assert!(!has_wayland_compositor_with(false, Some("x11")));
        assert!(!has_wayland_compositor_with(false, None));
    }
}
