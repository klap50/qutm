import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import {
  createEffect,
  createRoot,
  createSignal,
  onSettled,
  untrack,
} from "solid-js";
import { showOverlay } from "./ShowOverlay";
import { store } from "./Store";
import { error } from "@tauri-apps/plugin-log";

const appWindow = getCurrentWindow();
const [passthrough, setPassthrough] = createSignal(false);

/** When true, click-through is restored automatically on outside clicks / hide. */
const [autoPassthrough, setAutoPassthroughSignal] = createSignal(true);

export const hydrateAutoPassthrough = async () => {
  const saved = await store.get<boolean>("autoPassthrough");
  setAutoPassthroughSignal(saved ?? true);
};

export const setAutoPassthrough = async (next: boolean) => {
  setAutoPassthroughSignal(next);
  await store.set("autoPassthrough", next);
  await store.save();
};

/** Re-apply OS click-through (+ Linux layer-shell keyboard / input regions). */
const applyIgnoreCursorEvents = (ignore: boolean) => {
  void appWindow.setIgnoreCursorEvents(ignore).catch((e) => error(String(e)));
  void invoke("set_overlay_passthrough", { enabled: ignore }).catch((e) =>
    error(String(e)),
  );
};

const enablePassthrough = () => {
  setPassthrough(true);
  applyIgnoreCursorEvents(true);
};

const disablePassthrough = () => {
  setPassthrough(false);
  applyIgnoreCursorEvents(false);
};

const togglePassthrough = () =>
  setPassthrough((s) => {
    applyIgnoreCursorEvents(!s);
    return !s;
  });

/**
 * Wayland/GTK: maximize/configure can reset the empty input region that
 * `setIgnoreCursorEvents(true)` installs. Re-assert after geometry settles.
 */
const reassertPassthroughCursor = () => {
  if (untrack(() => passthrough())) applyIgnoreCursorEvents(true);
};

/**
 * Call after `cover_monitor` / maximize: compositor configure is async, so
 * re-apply click-through a few times while the window settles.
 */
const schedulePassthroughReassert = () => {
  for (const ms of [0, 50, 150, 400, 800]) {
    setTimeout(reassertPassthroughCursor, ms);
  }
};

/**
 * Re-enable click-through when the user presses on empty overlay chrome.
 * Prefer pointerdown on `<main>` with `target === currentTarget` so widget
 * drags that end outside do not accidentally restore passthrough.
 * Caller should skip when settings, setup, or a tour is active.
 */
const maybeAutoPassthroughFromBackground = (e: PointerEvent) => {
  if (passthrough() || !autoPassthrough()) return;
  if (e.button !== 0) return;
  if (e.target !== e.currentTarget) return;
  enablePassthrough();
};

createRoot(() => {
  // Overlay hidden (game lost focus / menu) → release the cursor.
  createEffect(
    () => ({ visible: showOverlay(), auto: autoPassthrough() }),
    ({ visible, auto }) => {
      if (!visible && auto && !passthrough()) {
        enablePassthrough();
      }
    },
  );

  onSettled(() => {
    const unsubs: Array<() => void> = [];
    let disposed = false;

    const track = (p: Promise<() => void>) => {
      p.then((fn) => {
        if (disposed) fn();
        else unsubs.push(fn);
      }).catch((e) => error(String(e)));
    };

    // Re-apply empty input region after compositor resize/move/scale.
    track(appWindow.onResized(() => reassertPassthroughCursor()));
    track(appWindow.onMoved(() => reassertPassthroughCursor()));
    track(appWindow.onScaleChanged(() => reassertPassthroughCursor()));

    return () => {
      disposed = true;
      for (const fn of unsubs) fn();
    };
  });
});

export {
  passthrough,
  setPassthrough,
  enablePassthrough,
  disablePassthrough,
  togglePassthrough,
  autoPassthrough,
  maybeAutoPassthroughFromBackground,
  reassertPassthroughCursor,
  schedulePassthroughReassert,
};
