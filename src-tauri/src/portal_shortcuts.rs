//! Wayland global shortcuts via `xdg-desktop-portal` (GlobalShortcuts).
//!
//! On Wayland, apps cannot grab keyboard input globally. The portal asks the
//! compositor to own the binding and emits activation signals. First bind may
//! show a permission dialog; the DE may remap the preferred trigger.
//!
//! Outside Linux Wayland these commands are no-ops / stubs so the frontend can
//! probe once and fall back to `tauri-plugin-global-shortcut`.

use tauri::{AppHandle, State};

#[cfg(target_os = "linux")]
const EVENT_ACTIVATED: &str = "portal-shortcut-activated";
#[cfg(target_os = "linux")]
const EVENT_UNAVAILABLE: &str = "portal-shortcuts-unavailable";

#[cfg(target_os = "linux")]
mod linux {
    use super::{EVENT_ACTIVATED, EVENT_UNAVAILABLE};
    use crate::linux_session::is_wayland;
    use ashpd::desktop::global_shortcuts::{
        BindShortcutsOptions, GlobalShortcuts, NewShortcut,
    };
    use ashpd::desktop::CreateSessionOptions;
    use futures_util::StreamExt;
    use serde::Serialize;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tauri::{AppHandle, Emitter, State};
    use tauri_plugin_log::log::{info, warn};
    use tokio::sync::Mutex;

    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct ActivatedPayload {
        id: String,
    }

    struct BoundShortcut {
        key: String,
        description: String,
    }

    struct PortalInner {
        desired: HashMap<String, BoundShortcut>,
        generation: u64,
        ready: bool,
        last_error: Option<String>,
    }

    pub struct PortalShortcutsState {
        inner: Arc<Mutex<PortalInner>>,
    }

    impl PortalShortcutsState {
        pub fn new() -> Self {
            Self {
                inner: Arc::new(Mutex::new(PortalInner {
                    desired: HashMap::new(),
                    generation: 0,
                    ready: false,
                    last_error: None,
                })),
            }
        }
    }

    pub fn uses_portal() -> bool {
        is_wayland()
    }

    fn to_xdg_trigger(tauri_key: &str) -> String {
        tauri_key
            .split('+')
            .map(|part| {
                let lower = part.to_ascii_lowercase();
                match lower.as_str() {
                    "commandorcontrol" | "control" | "ctrl" => "CTRL".to_string(),
                    "command" | "super" | "meta" | "logo" => "LOGO".to_string(),
                    "alt" | "option" => "ALT".to_string(),
                    "shift" => "SHIFT".to_string(),
                    key => key.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join("+")
    }

    pub async fn register(
        app: AppHandle,
        state: State<'_, PortalShortcutsState>,
        id: String,
        key: String,
        description: Option<String>,
    ) -> Result<(), String> {
        if !uses_portal() {
            return Err("portal shortcuts are only available on Linux Wayland".into());
        }

        {
            let mut inner = state.inner.lock().await;
            inner.desired.insert(
                id.clone(),
                BoundShortcut {
                    key,
                    description: description.unwrap_or_else(|| format!("Qutm: {id}")),
                },
            );
        }

        rebind(app, state.inner.clone()).await
    }

    pub async fn unregister(
        app: AppHandle,
        state: State<'_, PortalShortcutsState>,
        id: String,
    ) -> Result<(), String> {
        if !uses_portal() {
            return Ok(());
        }

        {
            let mut inner = state.inner.lock().await;
            inner.desired.remove(&id);
        }

        rebind(app, state.inner.clone()).await
    }

    pub async fn is_registered(
        state: State<'_, PortalShortcutsState>,
        id: String,
    ) -> Result<bool, String> {
        if !uses_portal() {
            return Ok(false);
        }
        let inner = state.inner.lock().await;
        Ok(inner.desired.contains_key(&id) && inner.ready)
    }

    async fn rebind(
        app: AppHandle,
        state: Arc<Mutex<PortalInner>>,
    ) -> Result<(), String> {
        let (generation, entries) = {
            let mut inner = state.lock().await;
            inner.generation = inner.generation.wrapping_add(1);
            let generation = inner.generation;
            let entries: Vec<(String, String, String)> = inner
                .desired
                .iter()
                .map(|(id, sc)| (id.clone(), sc.key.clone(), sc.description.clone()))
                .collect();
            (generation, entries)
        };

        if entries.is_empty() {
            let mut inner = state.lock().await;
            if inner.generation == generation {
                inner.ready = true;
                inner.last_error = None;
            }
            info!("portal shortcuts: no bindings (cleared)");
            return Ok(());
        }

        match bind_and_listen(app.clone(), state.clone(), generation, entries).await {
            Ok(()) => Ok(()),
            Err(e) => {
                let msg = e.to_string();
                let hint = if msg.contains("GlobalShortcuts")
                    || msg.contains("No such interface")
                {
                    format!(
                        "{msg} — desktop portal lacks GlobalShortcuts; \
                         falling back to plugin/CLI (bind: qutm --toggle-passthrough)"
                    )
                } else {
                    msg
                };
                warn!("portal shortcuts bind failed: {hint}");
                {
                    let mut inner = state.lock().await;
                    if inner.generation == generation {
                        inner.ready = false;
                        inner.last_error = Some(hint.clone());
                    }
                }
                let _ = app.emit(EVENT_UNAVAILABLE, hint.clone());
                Err(hint)
            }
        }
    }

    async fn bind_and_listen(
        app: AppHandle,
        state: Arc<Mutex<PortalInner>>,
        generation: u64,
        entries: Vec<(String, String, String)>,
    ) -> Result<(), ashpd::Error> {
        let portal = GlobalShortcuts::new().await?;
        let session = portal
            .create_session(CreateSessionOptions::default())
            .await?;

        let mut triggers = Vec::with_capacity(entries.len());
        let mut shortcuts = Vec::with_capacity(entries.len());
        for (id, key, description) in &entries {
            let trigger = to_xdg_trigger(key);
            triggers.push(trigger);
            let preferred = triggers.last().map(|s| s.as_str());
            shortcuts.push(
                NewShortcut::new(id.clone(), description.clone()).preferred_trigger(preferred),
            );
        }

        let request = portal
            .bind_shortcuts(&session, &shortcuts, None, BindShortcutsOptions::default())
            .await?;
        let bound = request.response()?;
        info!(
            "portal shortcuts: bound {} shortcut(s)",
            bound.shortcuts().len()
        );

        {
            let mut inner = state.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            inner.ready = true;
            inner.last_error = None;
        }

        let listen_portal = portal;
        let listen_app = app;
        let listen_state = state;
        tauri::async_runtime::spawn(async move {
            let _session = session;
            let Ok(mut activated) = listen_portal.receive_activated().await else {
                warn!("portal shortcuts: activation stream unavailable");
                return;
            };

            while let Some(event) = activated.next().await {
                {
                    let inner = listen_state.lock().await;
                    if inner.generation != generation {
                        break;
                    }
                }

                let id = event.shortcut_id().to_string();
                info!("portal shortcut activated: {id}");
                let _ = listen_app.emit(EVENT_ACTIVATED, ActivatedPayload { id });
            }
        });

        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::to_xdg_trigger;

        #[test]
        fn converts_tauri_keys_to_xdg() {
            assert_eq!(to_xdg_trigger("Control+Shift+F"), "CTRL+SHIFT+f");
            assert_eq!(to_xdg_trigger("Alt+D"), "ALT+d");
            assert_eq!(to_xdg_trigger("F5"), "f5");
            assert_eq!(to_xdg_trigger("Meta+Alt+A"), "LOGO+ALT+a");
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::PortalShortcutsState;

#[cfg(not(target_os = "linux"))]
pub struct PortalShortcutsState;

#[cfg(not(target_os = "linux"))]
impl PortalShortcutsState {
    pub fn new() -> Self {
        Self
    }
}

#[tauri::command]
pub fn uses_portal_shortcuts() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::uses_portal()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[tauri::command]
pub async fn portal_register_shortcut(
    app: AppHandle,
    state: State<'_, PortalShortcutsState>,
    id: String,
    key: String,
    description: Option<String>,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::register(app, state, id, key, description).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, state, id, key, description);
        Err("portal shortcuts are only available on Linux Wayland".into())
    }
}

#[tauri::command]
pub async fn portal_unregister_shortcut(
    app: AppHandle,
    state: State<'_, PortalShortcutsState>,
    id: String,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::unregister(app, state, id).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, state, id);
        Ok(())
    }
}

#[tauri::command]
pub async fn portal_is_shortcut_registered(
    state: State<'_, PortalShortcutsState>,
    id: String,
) -> Result<bool, String> {
    #[cfg(target_os = "linux")]
    {
        linux::is_registered(state, id).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (state, id);
        Ok(false)
    }
}

