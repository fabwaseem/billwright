// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

const agent = navigator.userAgent;
export const WINDOWS = agent.includes("Windows");
export const MAC = !WINDOWS && /Mac OS X|Macintosh/.test(agent);

/** The key that starts a shortcut: Ctrl, or Cmd on a Mac. */
export const cmd = (e: { ctrlKey: boolean; metaKey: boolean }) => (MAC ? e.metaKey : e.ctrlKey);

/** Shortcuts are written the Windows way and shown the way this system writes them. */
export const shown = (keys: string, mac = MAC) =>
  mac ? keys.replaceAll("Ctrl+", "⌘").replaceAll("Shift+", "⇧").replaceAll("Alt+", "⌥") : keys;
