//! Optional `wlr-layer-shell` support via runtime `dlopen` of `libgtk-layer-shell`.
//!
//! No hard link against `libgtk-layer-shell-dev` — missing library or unsupported
//! compositors (GNOME/KDE/X11) fall back to the normal window path.

use crate::linux_session;
use gtk::cairo::{RectangleInt, Region};
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use libloading::Library;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::WebviewWindow;
use tauri_plugin_log::log::{info, warn};

const LAYER_BACKGROUND: i32 = 0;
const LAYER_BOTTOM: i32 = 1;
#[allow(dead_code)]
const LAYER_TOP: i32 = 2;
const LAYER_OVERLAY: i32 = 3;

const EDGE_LEFT: i32 = 0;
const EDGE_RIGHT: i32 = 1;
const EDGE_TOP: i32 = 2;
const EDGE_BOTTOM: i32 = 3;

const KEYBOARD_NONE: i32 = 0;
#[allow(dead_code)]
const KEYBOARD_EXCLUSIVE: i32 = 1;
const KEYBOARD_ON_DEMAND: i32 = 2;

type GtkWindowPtr = *mut gtk::ffi::GtkWindow;

struct Api {
    _lib: Library,
    is_supported: unsafe extern "C" fn() -> i32,
    init_for_window: unsafe extern "C" fn(GtkWindowPtr),
    set_layer: unsafe extern "C" fn(GtkWindowPtr, i32),
    set_namespace: unsafe extern "C" fn(GtkWindowPtr, *const std::ffi::c_char),
    set_exclusive_zone: unsafe extern "C" fn(GtkWindowPtr, i32),
    set_anchor: unsafe extern "C" fn(GtkWindowPtr, i32, i32),
    set_keyboard_mode: unsafe extern "C" fn(GtkWindowPtr, i32),
}

static API: OnceLock<Api> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);
static DESIRED_PASSTHROUGH: AtomicBool = AtomicBool::new(true);

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn try_load_api() -> Result<&'static Api, String> {
    if let Some(api) = API.get() {
        return Ok(api);
    }

    let lib = unsafe {
        Library::new("libgtk-layer-shell.so.0")
            .or_else(|_| Library::new("libgtk-layer-shell.so"))
            .map_err(|e| format!("dlopen failed: {e}"))?
    };

    let api = unsafe {
        let is_supported = *lib
            .get::<unsafe extern "C" fn() -> i32>(b"gtk_layer_is_supported\0")
            .map_err(|e| e.to_string())?;
        let init_for_window = *lib
            .get::<unsafe extern "C" fn(GtkWindowPtr)>(b"gtk_layer_init_for_window\0")
            .map_err(|e| e.to_string())?;
        let set_layer = *lib
            .get::<unsafe extern "C" fn(GtkWindowPtr, i32)>(b"gtk_layer_set_layer\0")
            .map_err(|e| e.to_string())?;
        let set_namespace = *lib
            .get::<unsafe extern "C" fn(GtkWindowPtr, *const std::ffi::c_char)>(
                b"gtk_layer_set_namespace\0",
            )
            .map_err(|e| e.to_string())?;
        let set_exclusive_zone = *lib
            .get::<unsafe extern "C" fn(GtkWindowPtr, i32)>(b"gtk_layer_set_exclusive_zone\0")
            .map_err(|e| e.to_string())?;
        let set_anchor = *lib
            .get::<unsafe extern "C" fn(GtkWindowPtr, i32, i32)>(b"gtk_layer_set_anchor\0")
            .map_err(|e| e.to_string())?;
        let set_keyboard_mode = *lib
            .get::<unsafe extern "C" fn(GtkWindowPtr, i32)>(b"gtk_layer_set_keyboard_mode\0")
            .map_err(|e| e.to_string())?;

        Api {
            _lib: lib,
            is_supported,
            init_for_window,
            set_layer,
            set_namespace,
            set_exclusive_zone,
            set_anchor,
            set_keyboard_mode,
        }
    };

    let _ = API.set(api);
    Ok(API.get().expect("API just set"))
}

fn gtk_window_ptr(window: &gtk::ApplicationWindow) -> GtkWindowPtr {
    window.upcast_ref::<gtk::Window>().to_glib_none().0
}

/// Initialize layer-shell on the main window **before** it is realized/shown.
/// Returns true when the overlay layer is active.
pub fn try_init(window: &WebviewWindow) -> bool {
    if !linux_session::is_wayland() {
        info!("layer-shell: skipped (not native Wayland GTK backend)");
        return false;
    }

    let api = match try_load_api() {
        Ok(api) => api,
        Err(e) => {
            info!("layer-shell: unavailable ({e}), using standard window");
            return false;
        }
    };

    if unsafe { (api.is_supported)() } == 0 {
        info!(
            "layer-shell: compositor lacks zwlr_layer_shell_v1, using standard window"
        );
        return false;
    }

    let gtk_win = match window.gtk_window() {
        Ok(w) => w,
        Err(e) => {
            warn!("layer-shell: gtk_window() failed: {e}");
            return false;
        }
    };

    if gtk_win.is_realized() {
        warn!(
            "layer-shell: window already realized — init may be ignored; \
             ensure visible=false until after setup"
        );
    }

    let ptr = gtk_window_ptr(&gtk_win);
    unsafe {
        (api.init_for_window)(ptr);
        (api.set_layer)(ptr, LAYER_OVERLAY);
        (api.set_namespace)(ptr, c"qutm".as_ptr());
        (api.set_exclusive_zone)(ptr, -1);
        for edge in [EDGE_LEFT, EDGE_RIGHT, EDGE_TOP, EDGE_BOTTOM] {
            (api.set_anchor)(ptr, edge, 1);
        }
        (api.set_keyboard_mode)(ptr, KEYBOARD_NONE);
    }

    // Keep input region in sync when the surface is mapped / resized.
    let win_for_handlers = gtk_win.clone();
    gtk_win.connect_map(move |_| {
        if DESIRED_PASSTHROUGH.load(Ordering::Relaxed) {
            apply_input_shape_tree(win_for_handlers.upcast_ref(), true);
        }
    });
    let win_for_alloc = gtk_win.clone();
    gtk_win.connect_size_allocate(move |_, _| {
        if DESIRED_PASSTHROUGH.load(Ordering::Relaxed) {
            apply_input_shape_tree(win_for_alloc.upcast_ref(), true);
        }
    });

    ACTIVE.store(true, Ordering::Relaxed);
    let _ = (LAYER_BACKGROUND, LAYER_BOTTOM); // keep enum docs honest for readers
    info!("layer-shell: active (layer=OVERLAY, namespace=qutm, exclusive_zone=-1)");
    true
}

fn apply_input_shape_tree(widget: &gtk::Widget, passthrough: bool) {
    apply_input_shape_one(widget, passthrough);
    if let Ok(container) = widget.clone().downcast::<gtk::Container>() {
        container.forall(|child| apply_input_shape_tree(child, passthrough));
    }
}

fn apply_input_shape_one(widget: &gtk::Widget, passthrough: bool) {
    if passthrough {
        // Empty region → no hit testing (better than tao's 1×1 stub).
        let empty = Region::create();
        widget.input_shape_combine_region(Some(&empty));
        if let Some(gdk_win) = widget.window() {
            gdk_win.input_shape_combine_region(&empty, 0, 0);
        }
    } else {
        widget.input_shape_combine_region(None);
        // Restore a full input region on the GdkWindow if present.
        if let Some(gdk_win) = widget.window() {
            let (w, h) = (gdk_win.width(), gdk_win.height());
            if w > 0 && h > 0 {
                let full = Region::create_rectangle(&RectangleInt::new(0, 0, w, h));
                gdk_win.input_shape_combine_region(&full, 0, 0);
            }
        }
    }
}

/// Sync keyboard mode + input regions with the UI passthrough flag.
/// `enabled == true` means clicks/keys go to the game (passthrough on).
pub fn set_passthrough(window: &WebviewWindow, enabled: bool) -> Result<(), String> {
    DESIRED_PASSTHROUGH.store(enabled, Ordering::Relaxed);

    let gtk_win = window.gtk_window().map_err(|e| e.to_string())?;

    if is_active() {
        if let Some(api) = API.get() {
            let mode = if enabled {
                KEYBOARD_NONE
            } else {
                KEYBOARD_ON_DEMAND
            };
            unsafe {
                (api.set_keyboard_mode)(gtk_window_ptr(&gtk_win), mode);
            }
        }
    }

    apply_input_shape_tree(gtk_win.upcast_ref(), enabled);
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn layer_shell_enum_values_match_c_abi() {
        assert_eq!(super::LAYER_BACKGROUND, 0);
        assert_eq!(super::LAYER_BOTTOM, 1);
        assert_eq!(super::LAYER_TOP, 2);
        assert_eq!(super::LAYER_OVERLAY, 3);
        assert_eq!(super::EDGE_LEFT, 0);
        assert_eq!(super::EDGE_RIGHT, 1);
        assert_eq!(super::EDGE_TOP, 2);
        assert_eq!(super::EDGE_BOTTOM, 3);
        assert_eq!(super::KEYBOARD_NONE, 0);
        assert_eq!(super::KEYBOARD_EXCLUSIVE, 1);
        assert_eq!(super::KEYBOARD_ON_DEMAND, 2);
    }
}
