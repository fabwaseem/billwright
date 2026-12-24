// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { cache } from "@/lib/data";
import { api, message } from "@/lib/ipc";
import { useApp } from "@/lib/store";

/** Close one set of books and open the other. Nothing of the first stays on screen. */
export async function switchBooks(sample: boolean) {
  const { go, warn } = useApp.getState();
  try {
    go({ screen: "invoices" });
    // The page being left saves first.
    await new Promise((r) => setTimeout(r, 60));
    await flushAll();
    await api.openWorkspace(sample);
    cache.removeQueries({ queryKey: ["books"] });
    await cache.refetchQueries({ queryKey: ["boot"] });
    useApp.setState({ back: [] });
  } catch (e) {
    warn(message(e));
  }
}

const flushers = new Set<() => Promise<unknown>>();
/** Open pages register here so that closing the window never loses the last words. */
export const onFlush = (f: () => Promise<unknown>) => {
  flushers.add(f);
  return () => {
    flushers.delete(f);
  };
};
export const flushAll = () => Promise.all([...flushers].map((f) => f()));
