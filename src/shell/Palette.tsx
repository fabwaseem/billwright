// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Dialog } from "@base-ui/react/dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import { addFiles } from "@/features/files/files";
import { bringClients } from "@/features/lists/Bring";
import { matches } from "@/features/lists/kit";
import { act, reboot, useBoot, useClients, useLedger } from "@/lib/data";
import { money } from "@/lib/format";
import { api } from "@/lib/ipc";
import { KINDS } from "@/lib/options";
import { shown } from "@/lib/platform";
import { type Screen, screenOf, useApp } from "@/lib/store";
import { switchBooks } from "./books";
import { SECTIONS } from "./sections";

type Cmd = { id: string; label: string; side?: string; words?: string; run: () => void };

export const start = (kind: "invoice" | "quote", client = "") =>
  act(
    () => api.newDocument(kind, client),
    (id) => useApp.getState().go({ screen: screenOf(kind), id }),
  );

/** Every command, document and client from one field. */
export function Palette() {
  const { setPalette, go, open } = useApp();
  const ledger = useLedger().data;
  const clients = useClients().data;
  const boot = useBoot().data;
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const close = () => setPalette(false);

  const cmds = useMemo<Cmd[]>(() => {
    const sample = boot?.prefs.sample ?? false;
    const theme = (t: "light" | "dark" | "system") => () =>
      void act(
        () => api.setTheme(t),
        () => void reboot(),
      );
    return [
      { id: "ni", label: "New invoice", side: "Ctrl+N", run: () => void start("invoice") },
      { id: "nq", label: "New quote", side: "Ctrl+Shift+N", run: () => void start("quote") },
      {
        id: "ro",
        label: "Add statements, e-invoices or receipts",
        side: "Ctrl+O",
        words: "open received xrechnung zugferd import bank camt mt940 csv photo",
        run: () => void addFiles(),
      },
      { id: "nc", label: "New client", run: () => open({ kind: "client", id: "" }) },
      {
        id: "ip",
        label: "Bring clients from another program",
        words: "import csv vcard contacts",
        run: () => void bringClients(),
      },
      { id: "ne", label: "New expense", words: "receipt", run: () => open({ kind: "expense", id: "" }) },
      { id: "nt", label: "New item", words: "product service", run: () => open({ kind: "item", id: "" }) },
      ...SECTIONS.map(([s, l], i) => ({
        id: `go${s}`,
        label: `Go to ${l}`,
        side: s === "settings" ? "Ctrl+," : i < 9 ? `Ctrl+${i + 1}` : "",
        run: () => go({ screen: s as Screen }),
      })),
      {
        id: "bk",
        label: "Export everything",
        words: "backup zip",
        run: () =>
          void act(
            () => api.exportAll(),
            (p) => p && useApp.getState().say(`Backup saved as ${p}`),
          ),
      },
      { id: "tl", label: "Light appearance", words: "theme", run: theme("light") },
      { id: "td", label: "Dark appearance", words: "theme", run: theme("dark") },
      { id: "ts", label: "Appearance as the system", words: "theme system", run: theme("system") },
      {
        id: "sb",
        label: sample ? "Go to my own books" : "Open the sample books",
        run: () => void switchBooks(!sample),
      },
      { id: "ks", label: "Keyboard shortcuts", side: "F1", run: () => open({ kind: "shortcuts" }) },
    ];
  }, [boot, go, open]);

  const found = useMemo<Cmd[]>(() => {
    const c = cmds.filter((x) => matches(q, x.label, x.words ?? ""));
    if (!q.trim()) return c;
    const d = (ledger ?? [])
      .filter((r) => matches(q, r.number, r.client, r.subject, KINDS[r.kind]))
      .slice(0, 12)
      .map((r) => ({
        id: r.id,
        label: `${KINDS[r.kind]} ${r.number || "draft"}, ${r.client || "no client"}`,
        side: money(r.gross, r.currency),
        run: () => go({ screen: screenOf(r.kind), id: r.id }),
      }));
    const p = (clients ?? [])
      .filter((x) => matches(q, x.party.name, x.party.address.city, x.party.contactName))
      .slice(0, 6)
      .flatMap((x) => [
        {
          id: `c${x.id}`,
          label: x.party.name,
          side: "Client",
          run: () => {
            go({ screen: "clients" });
            open({ kind: "client", id: x.id });
          },
        },
        { id: `i${x.id}`, label: `New invoice for ${x.party.name}`, run: () => void start("invoice", x.id) },
      ]);
    return [...c.slice(0, 6), ...d, ...p];
  }, [q, cmds, ledger, clients, go, open]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new search starts at the top
  useEffect(() => setAt(0), [q]);
  useEffect(() => {
    list.current?.children[at]?.scrollIntoView({ block: "nearest" });
  }, [at]);
  const run = (c: Cmd | undefined) => {
    if (!c) return;
    close();
    c.run();
  };
  return (
    <Dialog.Root open onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-40 bg-[#1a120a]/25" />
        <Dialog.Popup
          aria-label="Search and commands"
          className="popup fixed top-[72px] left-1/2 z-40 w-[600px] max-w-[calc(100vw-48px)] !transition-none [transform:translateX(-50%)]"
        >
          <input
            role="combobox"
            aria-expanded
            aria-controls="found"
            aria-activedescendant={found[at] ? `cmd-${found[at].id}` : undefined}
            aria-label="Search and commands"
            className="h-[48px] w-full border-rule border-b bg-transparent px-5 text-lg outline-none"
            placeholder="Find an invoice, a client or a command"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") setAt((i) => (i + 1) % Math.max(1, found.length));
              else if (e.key === "ArrowUp") setAt((i) => (i - 1 + found.length) % Math.max(1, found.length));
              else if (e.key === "Enter") run(found[at]);
              else return;
              e.preventDefault();
            }}
          />
          <div
            ref={list}
            id="found"
            role="listbox"
            aria-label="Results"
            className="max-h-[min(420px,60vh)] overflow-y-auto py-1.5"
          >
            {found.map((c, i) => (
              // biome-ignore lint/a11y/useFocusableInteractive: focus stays in the field
              // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled on the field
              <div
                key={c.id}
                id={`cmd-${c.id}`}
                role="option"
                aria-selected={i === at}
                data-highlighted={i === at ? "" : undefined}
                className="option !px-5"
                onMouseMove={() => i !== at && setAt(i)}
                onClick={() => run(c)}
              >
                <span className="grow truncate">{c.label}</span>
                <span className="shrink-0 text-muted text-sm tabular-nums">{shown(c.side ?? "")}</span>
              </div>
            ))}
            {found.length === 0 && <p className="px-5 py-4 text-muted">Nothing found for “{q}”.</p>}
          </div>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
