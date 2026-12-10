export const isMac = navigator.userAgent.includes("Mac");

export const sidebarShortcut = isMac ? "⌘B" : "Ctrl+B";

/** Ctrl on Windows and Linux, ⌘ on macOS, plus `key`. */
export const isShortcut = (event: KeyboardEvent, key: string) =>
  event.key.toLowerCase() === key && (isMac ? event.metaKey : event.ctrlKey) && !event.altKey && !event.shiftKey;

/**
 * Width the window buttons need when the sidebar is hidden and they sit
 * over the toolbar instead (`trafficLightPosition` in tauri.conf.json).
 */
export const TRAFFIC_LIGHT_INSET = 68;
