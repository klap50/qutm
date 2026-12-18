import { getCurrentWindow } from "@tauri-apps/api/window";
import { createEffect, createRoot, createSignal } from "solid-js";
import { showOverlay } from "./ShowOverlay";
import { store } from "./Store";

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

const enablePassthrough = () => {
  setPassthrough(true);
  appWindow.setIgnoreCursorEvents(true);
};

const disablePassthrough = () => {
  setPassthrough(false);
  appWindow.setIgnoreCursorEvents(false);
};

const togglePassthrough = () =>
  setPassthrough((s) => {
    appWindow.setIgnoreCursorEvents(!s);
    return !s;
  });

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
});

export {
  passthrough,
  setPassthrough,
  enablePassthrough,
  disablePassthrough,
  togglePassthrough,
  autoPassthrough,
  maybeAutoPassthroughFromBackground,
};
