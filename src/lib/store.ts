// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { create } from "zustand";
import type { DocKind, Handover, Mail, People, Recurring, Rewritten, Sorted } from "./ipc";

export type Screen =
  | "invoices"
  | "quotes"
  | "recurring"
  | "bank"
  | "month"
  | "received"
  | "expenses"
  | "clients"
  | "items"
  | "reports"
  | "logbook"
  | "settings";

export type Place = { screen: Screen; id?: string; tab?: string };

/** Things that open over the page. */
export type Sheet =
  | { kind: "mail"; id: string; level: number; mail: Mail; received?: boolean }
  | { kind: "payment"; id: string }
  | { kind: "deposit"; id: string }
  | { kind: "issue"; id: string }
  | { kind: "client"; id: string; pickFor?: (id: string) => void; name?: string }
  | { kind: "item"; id: string }
  /** `from`: a received e-invoice. `receipt`: one in the tray. `line`: a bank movement. */
  | { kind: "expense"; id: string; from?: string; receipt?: string; line?: string }
  | { kind: "sorted"; result: Sorted }
  | { kind: "people"; list: People }
  | { kind: "handed"; result: Handover }
  | { kind: "rewritten"; result: Rewritten; number: string }
  | { kind: "recurring"; plan: Recurring }
  | { kind: "shortcuts" }
  | { kind: "ask"; title: string; text: string; yes: string; danger?: boolean; run: () => void };

export type Note = { id: number; text: string; bad?: boolean; action?: { label: string; run: () => void } };

type State = {
  place: Place;
  back: Place[];
  palette: boolean;
  sheet: Sheet | null;
  notes: Note[];
  /** Document that was just issued: the seal is pressed once. */
  sealed: string | null;
  go: (p: Place) => void;
  goBack: () => void;
  open: (s: Sheet | null) => void;
  setPalette: (v: boolean) => void;
  say: (text: string, action?: Note["action"]) => void;
  warn: (text: string) => void;
  drop: (id: number) => void;
  seal: (id: string | null) => void;
};

let nextNote = 1;

export const useApp = create<State>((set, get) => {
  const add = (n: Omit<Note, "id">) => {
    const id = nextNote++;
    set((s) => ({ notes: [...s.notes.filter((x) => x.text !== n.text), { ...n, id }].slice(-3) }));
    setTimeout(() => get().drop(id), n.bad ? 12_000 : n.action ? 9_000 : 4_500);
  };
  return {
    place: { screen: "invoices" },
    back: [],
    palette: false,
    sheet: null,
    notes: [],
    sealed: null,
    go: (p) =>
      set((s) =>
        s.place.screen === p.screen && s.place.id === p.id && s.place.tab === p.tab
          ? s
          : {
              place: p,
              back: [...s.back, s.place].slice(-30),
              notes: s.notes.filter((n) => n.bad || n.action),
            },
      ),
    goBack: () =>
      set((s) => {
        const place = s.back.at(-1);
        return place ? { place, back: s.back.slice(0, -1) } : { place: { screen: s.place.screen } };
      }),
    open: (sheet) => set({ sheet }),
    setPalette: (palette) => set({ palette }),
    say: (text, action) => add({ text, action }),
    warn: (text) => add({ text, bad: true }),
    drop: (id) => set((s) => ({ notes: s.notes.filter((n) => n.id !== id) })),
    seal: (sealed) => set({ sealed }),
  };
});

export const screenOf = (k: DocKind): Screen => (k === "quote" ? "quotes" : "invoices");
