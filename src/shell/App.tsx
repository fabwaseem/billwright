// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useMemo, useState } from "react";
import { Failed } from "@/components/ui/basics";
import { Notes } from "@/components/ui/overlay";
import { Bank } from "@/features/bank/Bank";
import { addFiles, DropHere, dropFiles, Working } from "@/features/files/files";
import { Ledger } from "@/features/ledger/Ledger";
import { Clients, Expenses, Items, RecurringList } from "@/features/lists/Lists";
import { Sheets } from "@/features/lists/Sheets";
import { Logbook } from "@/features/logbook/Logbook";
import { Month } from "@/features/month/Month";
import { PagePane } from "@/features/page/PagePane";
import { Received } from "@/features/received/Received";
import { Reports } from "@/features/reports/Reports";
import { Settings } from "@/features/settings/Settings";
import { Welcome } from "@/features/welcome/Welcome";
import { useBoot, useLedger, view } from "@/lib/data";
import { message, type Theme } from "@/lib/ipc";
import { cmd } from "@/lib/platform";
import { type Screen, useApp } from "@/lib/store";
import { flushAll } from "./books";
import { Palette, start } from "./Palette";
import { GROUPS, SECTIONS } from "./sections";
import { TitleBar } from "./TitleBar";

export function App() {
  const boot = useBoot();
  const b = boot.data;
  const palette = useApp((s) => s.palette);
  const screen = useApp((s) => s.place.screen);
  const ready = b !== undefined && b.profile.seller.name !== "";
  useTheme(b?.prefs.theme);
  useKeys(ready);
  useClosing();
  const over = useDrops(ready);

  // Where the last session ended, and what the recurring plans did meanwhile.
  const [met, setMet] = useState(false);
  useEffect(() => {
    if (!b || met) return;
    setMet(true);
    const last = b.prefs.view.screen as Screen | undefined;
    if (last && ready && SECTIONS.some(([s]) => s === last)) useApp.setState({ place: { screen: last } });
    if (b.made > 0)
      useApp.getState().say(`${b.made} recurring draft${b.made > 1 ? "s are" : " is"} ready to look at`);
  }, [b, met, ready]);
  useEffect(() => {
    if (met) view.set("screen", screen);
  }, [met, screen]);
  useEffect(() => {
    if (b || boot.isError) void getCurrentWindow().show();
  }, [b, boot.isError]);

  return (
    <div className="flex h-full flex-col">
      <TitleBar sample={b?.prefs.sample ?? false} ready={ready} />
      <div className="min-h-0 grow">
        {boot.isError ? (
          <Failed text={message(boot.error)} retry={() => void boot.refetch()} />
        ) : !b ? null : ready ? (
          <Books />
        ) : (
          <Welcome boot={b} />
        )}
      </div>
      {palette && ready && <Palette />}
      <Sheets />
      <Working />
      <Notes />
      {over && <DropHere />}
    </div>
  );
}

function Books() {
  const { place, go } = useApp();
  const ledger = useLedger().data;
  const counts = useMemo<Partial<Record<Screen, number>>>(
    () => ({ invoices: ledger?.filter((r) => r.status === "overdue").length }),
    [ledger],
  );
  return (
    <div className="flex h-full">
      <nav aria-label="Books" className="w-[148px] shrink-0 pt-3 pl-2.5">
        {SECTIONS.map(([s, label]) => (
          <button
            key={s}
            type="button"
            className={`tab font-serif text-[15px] ${GROUPS.includes(s) ? "mt-4" : ""}`}
            aria-current={place.screen === s ? "page" : undefined}
            onClick={() => go({ screen: s })}
          >
            {label}
            {counts[s] ? (
              <span className="font-sans text-ox text-sm" title={`${counts[s]} overdue`}>
                {counts[s]}
                <span className="sr-only"> overdue</span>
              </span>
            ) : null}
          </button>
        ))}
      </nav>
      <main className="min-w-0 grow border-rule border-t border-l bg-ledger">
        <Place />
      </main>
    </div>
  );
}

function Place() {
  const { screen, id, tab } = useApp((s) => s.place);
  switch (screen) {
    case "invoices":
    case "quotes":
      return id ? (
        <div className="h-full bg-desk">
          <PagePane key={id} id={id} />
        </div>
      ) : (
        <Ledger key={screen} quotes={screen === "quotes"} />
      );
    case "recurring":
      return <RecurringList />;
    case "bank":
      return <Bank tab={tab} id={id} />;
    case "month":
      return <Month tab={tab} />;
    case "received":
      return <Received id={id} />;
    case "expenses":
      return <Expenses tab={tab} />;
    case "clients":
      return <Clients />;
    case "items":
      return <Items />;
    case "reports":
      return <Reports />;
    case "logbook":
      return <Logbook />;
    case "settings":
      return <Settings tab={tab} />;
  }
}

function useTheme(theme: Theme | undefined) {
  useEffect(() => {
    const dark = matchMedia("(prefers-color-scheme: dark)");
    const set = () => {
      const on = theme === "dark" || (theme !== "light" && dark.matches);
      document.documentElement.dataset.theme = on ? "dark" : "light";
    };
    set();
    dark.addEventListener("change", set);
    return () => dark.removeEventListener("change", set);
  }, [theme]);
}

function useKeys(ready: boolean) {
  useEffect(() => {
    if (!ready) return;
    const typing = (t: EventTarget | null) =>
      t instanceof HTMLElement && t.matches("input,textarea,[contenteditable]");
    const k = (e: KeyboardEvent) => {
      const s = useApp.getState();
      const key = e.key.toLowerCase();
      if (cmd(e) && !e.altKey && key === "k") !s.sheet && s.setPalette(!s.palette);
      else if (s.sheet || s.palette) return;
      else if (e.key === "F1") s.open({ kind: "shortcuts" });
      else if (cmd(e) && !e.altKey && key === "n") void start(e.shiftKey ? "quote" : "invoice");
      else if (cmd(e) && !e.altKey && key === "o") void addFiles();
      else if (cmd(e) && e.key === ",") s.go({ screen: "settings" });
      else if (cmd(e) && !e.altKey && !e.shiftKey && /^[1-9]$/.test(e.key)) {
        const to = SECTIONS[Number(e.key) - 1];
        if (to) s.go({ screen: to[0] });
      } else if ((cmd(e) && key === "f") || (e.key === "/" && !typing(e.target))) {
        const f = document.querySelector<HTMLInputElement>("[data-find]");
        if (f) f.focus();
        else if (!cmd(e)) return;
      } else if (e.key === "Escape" && !e.defaultPrevented) {
        if (typing(e.target)) (e.target as HTMLElement).blur();
        else if (s.place.id) s.goBack();
        else return;
      } else if (e.key === "F5" || (cmd(e) && key === "r")) {
        // A browser reload would drop the place in the book.
      } else return;
      e.preventDefault();
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, [ready]);
  useEffect(() => {
    // The browser's own menu has nothing to offer outside text fields.
    const m = (e: MouseEvent) => {
      if (!(e.target instanceof HTMLElement && e.target.closest("input,textarea,[data-copy]")))
        e.preventDefault();
    };
    addEventListener("contextmenu", m);
    return () => removeEventListener("contextmenu", m);
  }, []);
}

function useClosing() {
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested(async () => {
      await flushAll();
    });
    return () => void off.then((f) => f());
  }, []);
}

/** Papers dropped anywhere on the window. */
function useDrops(ready: boolean) {
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (!ready) return;
    const off = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === "enter") setOver(p.paths.length > 0);
      else if (p.type === "leave") setOver(false);
      else if (p.type === "drop") {
        setOver(false);
        if (p.paths.length === 0) return;
        // A dialog may hold words that are not saved yet.
        if (useApp.getState().sheet)
          return useApp.getState().warn("Close the open dialog first, then drop the files again.");
        void dropFiles(p.paths);
      }
    });
    return () => void off.then((f) => f());
  }, [ready]);
  return over;
}
