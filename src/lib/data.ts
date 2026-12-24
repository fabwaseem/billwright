// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { QueryClient, useQuery } from "@tanstack/react-query";
import { api, message } from "./ipc";
import { useApp } from "./store";

export const cache = new QueryClient({
  defaultOptions: {
    queries: { staleTime: Number.POSITIVE_INFINITY, retry: false, refetchOnWindowFocus: false },
  },
});

export const useBoot = () => useQuery({ queryKey: ["boot"], queryFn: () => api.boot() });
export const useLedger = () => useQuery({ queryKey: ["books", "ledger"], queryFn: () => api.ledger() });
export const useDocument = (id: string) =>
  useQuery({ queryKey: ["books", "document", id], queryFn: () => api.document(id), enabled: id !== "" });
export const useClients = () => useQuery({ queryKey: ["books", "clients"], queryFn: () => api.clients() });
export const useItems = () => useQuery({ queryKey: ["books", "items"], queryFn: () => api.items() });
export const useExpenses = () => useQuery({ queryKey: ["books", "expenses"], queryFn: () => api.expenses() });
export const useRecurring = () =>
  useQuery({ queryKey: ["books", "recurring"], queryFn: () => api.recurring() });
export const useReceived = () => useQuery({ queryKey: ["books", "received"], queryFn: () => api.received() });
export const useBank = () => useQuery({ queryKey: ["books", "bank"], queryFn: () => api.bank() });
export const useWaiting = () => useQuery({ queryKey: ["books", "waiting"], queryFn: () => api.waiting() });
export const useClosing = (period: string) =>
  useQuery({
    queryKey: ["books", "closing", period],
    queryFn: () => api.closing(period),
    placeholderData: (p) => p,
  });
export const useWords = () => useQuery({ queryKey: ["words"], queryFn: () => api.words() });

/** After any change to the books: everything derived from them is read again. */
export const refresh = () => cache.invalidateQueries({ queryKey: ["books"] });
export const reboot = () => cache.invalidateQueries({ queryKey: ["boot"] });

/** Run a change, refresh, and show what went wrong if it did. */
export async function act<T>(job: () => Promise<T>, done?: (v: T) => void): Promise<T | undefined> {
  try {
    const v = await job();
    await refresh();
    done?.(v);
    return v;
  } catch (e) {
    useApp.getState().warn(message(e));
    return undefined;
  }
}

/** Delete something with a way back. */
export const remove = (id: string, what: string) =>
  act(
    () => api.deleteRecord(id),
    () =>
      useApp.getState().say(`${what} deleted`, {
        label: "Undo",
        run: () => void act(() => api.restoreRecord(id)),
      }),
  );

/** Remembered panel sizes, filters and the like. */
export const view = {
  get: (key: string) => cache.getQueryData<Awaited<ReturnType<typeof api.boot>>>(["boot"])?.prefs.view[key],
  set: (key: string, value: string) => {
    const b = cache.getQueryData<Awaited<ReturnType<typeof api.boot>>>(["boot"]);
    if (b) b.prefs.view[key] = value;
    void api.setView(key, value).catch(() => {});
  },
};
