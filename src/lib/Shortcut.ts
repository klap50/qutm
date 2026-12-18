import {
  isRegistered,
  register,
  unregister,
} from "@tauri-apps/plugin-global-shortcut";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  createEffect,
  createRoot,
  createStore,
  onSettled,
  snapshot,
  untrack,
} from "solid-js";
import { showOverlay } from "./ShowOverlay";
import { error, info, warn } from "@tauri-apps/plugin-log";
import { store } from "./Store";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface Shortcut {
  key: string;
  global: boolean;
  action: () => void;
}

export const [shortcuts, setShortcuts] = createStore<Record<string, Shortcut>>(
  {},
);
export const [errors, setErrors] = createStore<Record<string, boolean>>({});
const users = new Map<string, number>();

/** Linux Wayland: try portal first; fall back to plugin if unavailable. */
let usePortal: boolean | undefined;
let portalFailed = false;
const portalActions = new Map<string, () => void>();
let portalListener: Promise<() => void> | undefined;
let unavailableListener: Promise<() => void> | undefined;

const ensurePortalBackend = async () => {
  if (portalFailed) return false;
  if (usePortal !== undefined) return usePortal;

  try {
    usePortal = await invoke<boolean>("uses_portal_shortcuts");
  } catch {
    usePortal = false;
  }

  if (usePortal) {
    info("shortcuts: trying xdg-desktop-portal GlobalShortcuts (Wayland)");
    portalListener ??= listen<{ id: string }>(
      "portal-shortcut-activated",
      (e) => {
        portalActions.get(e.payload.id)?.();
      },
    ).catch((e) => {
      error(`portal shortcut listener failed: ${e}`);
      portalListener = undefined;
      return () => {};
    });

    unavailableListener ??= listen<string>(
      "portal-shortcuts-unavailable",
      (e) => {
        warn(`portal shortcuts unavailable: ${e.payload}`);
        portalFailed = true;
        usePortal = false;
      },
    ).catch((e) => {
      error(String(e));
      return () => {};
    });
  }
  return usePortal;
};

const registerWithPlugin = async (name: string, sc: Shortcut) => {
  await register(sc.key, (e) => {
    if (e.state !== "Released") return;
    sc.action();
  });
  setErrors((s) => {
    s[name] = false;
  });
};

const registerShortcut = async (name: string, sc: Shortcut) => {
  if (!sc.action) return;

  try {
    if (await ensurePortalBackend()) {
      portalActions.set(name, sc.action);
      try {
        await invoke("portal_register_shortcut", {
          id: name,
          key: sc.key,
          description: `Qutm: ${name}`,
        });
        setErrors((s) => {
          s[name] = false;
        });
        return;
      } catch (e) {
        warn(
          `portal register failed for ${name}, falling back to global-shortcut plugin: ${e}`,
        );
        portalFailed = true;
        usePortal = false;
        portalActions.delete(name);
      }
    }

    await registerWithPlugin(name, sc);
  } catch (e) {
    setErrors((s) => {
      s[name] = true;
    });

    error(`failed to register ${name}: ${e}`);
  }
};

const unregisterShortcut = async (name: string, key: string) => {
  try {
    if ((await ensurePortalBackend()) && !portalFailed) {
      portalActions.delete(name);
      await invoke("portal_unregister_shortcut", { id: name });
      return;
    }

    const isReg = await isRegistered(key);
    if (isReg) {
      await unregister(key);
    }
  } catch (e) {
    error(`failed to unregister ${key}: ${e}`);
  }
};

const cleanUp = async (name: string) => {
  await store.set(`${name}Sc`, shortcuts[name]);
  info(`saved sc: ${shortcuts[name].key}`);
  await store.save();
  await unregisterShortcut(name, shortcuts[name].key);
  users.delete(name);
};

createRoot(() => {
  createEffect(
    () => {
      const visible = showOverlay();
      const list = untrack(() =>
        Object.entries(shortcuts).map(([name, sc]) => ({
          name,
          key: sc.key,
          global: sc.global,
          action: sc.action,
        })),
      );
      return { visible, list };
    },
    ({ visible, list }) => {
      for (const sc of list) {
        if (sc.global) continue;
        if (visible) registerShortcut(sc.name, sc);
        else unregisterShortcut(sc.name, sc.key);
      }
    },
  );

  onSettled(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    getCurrentWindow()
      .onCloseRequested(async () => {
        const names = untrack(() => Object.keys(snapshot(shortcuts)));
        for (const name of names) {
          await cleanUp(name);
        }
        const p = portalListener;
        portalListener = undefined;
        p?.then((fn) => fn());
        const u = unavailableListener;
        unavailableListener = undefined;
        u?.then((fn) => fn());
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch((e) => error(String(e)));
    return () => {
      disposed = true;
      unlisten?.();
    };
  });
});

export const updateShortcut = async (
  name: string,
  shortcut: string,
  global?: boolean,
) => {
  const prev = shortcuts[name];
  if (!prev) return;

  if ((await ensurePortalBackend()) && !portalFailed) {
    const wasActive = await invoke<boolean>("portal_is_shortcut_registered", {
      id: name,
    }).catch(() => false);
    if (wasActive) await unregisterShortcut(name, prev.key);
  } else {
    const isReg = await isRegistered(prev.key).catch(() => false);
    if (isReg) await unregisterShortcut(name, prev.key);
  }

  const nextGlobal = global !== undefined ? global : prev.global;

  if (nextGlobal === true) {
    await registerShortcut(name, {
      key: shortcut,
      global: nextGlobal,
      action: prev.action,
    });
  }

  setShortcuts((s) => {
    s[name].key = shortcut;
    s[name].global = nextGlobal;
  });
};

export const createShortcut = (
  name: string,
  shortcut: string,
  global: boolean,
  action: () => void,
) => {
  onSettled(() => {
    const count = users.get(name) ?? 0;
    users.set(name, count + 1);
    if (count > 0) return;

    (async () => {
      const saved = await store.get<Shortcut>(`${name}Sc`);
      const oldSc = await store.get<string>(name);

      if (saved?.global ? saved.global : global)
        registerShortcut(name, {
          key: saved?.key ? saved.key : shortcut,
          global: saved?.global != undefined ? saved.global : global,
          action: action,
        });

      setShortcuts((s) => {
        s[name] = {
          key: saved?.key ? saved.key : shortcut,
          global: saved?.global != undefined ? saved.global : global,
          action: action,
        };
      });

      if (oldSc) {
        await new Promise((r) => setTimeout(r, 1000));
        updateShortcut(name, oldSc);
        await store.delete(name);
        await store.save();
      }
    })();

    return () => {
      const count = users.get(name) ?? 0;
      users.set(name, count - 1);
      if (count > 1) return;

      (async () => cleanUp(name))();
    };
  });
};
