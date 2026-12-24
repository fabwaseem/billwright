// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { getCurrentWindow } from "@tauri-apps/api/window";
import { Search } from "lucide-react";
import { useEffect, useState } from "react";
import { MAC, shown, WINDOWS } from "@/lib/platform";
import { useApp } from "@/lib/store";
import { switchBooks } from "./books";

const win = getCurrentWindow();
const BUTTON = "flex h-[36px] w-[44px] items-center justify-center text-ink";

/** Drawn title bar. The maximise button lies under a native area that offers snap layouts. */
export function TitleBar({ sample, ready }: { sample: boolean; ready: boolean }) {
  const setPalette = useApp((s) => s.setPalette);
  const [max, setMax] = useState(false);
  const [over, setOver] = useState(false);
  useEffect(() => {
    const read = () => void win.isMaximized().then(setMax);
    read();
    const a = win.onResized(read);
    const b = win.listen<boolean>("maximise-hover", (e) => setOver(e.payload));
    return () => {
      void a.then((f) => f());
      void b.then((f) => f());
    };
  }, []);
  return (
    <div data-tauri-drag-region className="flex h-[36px] shrink-0 items-center bg-desk">
      <img
        src="/icon.svg"
        alt=""
        className={`pointer-events-none ${MAC ? "ml-[84px]" : "ml-3"} size-[18px]`}
      />
      <span className="pointer-events-none ml-2 font-serif text-[15px]">Billwright</span>
      {sample && (
        <span className="ml-4 flex items-center gap-2 text-sm">
          <span className="text-ox">Sample books</span>
          <button
            type="button"
            className="underline underline-offset-2 hover:text-ox"
            onClick={() => void switchBooks(false)}
          >
            Go to mine
          </button>
        </span>
      )}
      <span className="pointer-events-none ml-auto" />
      <button
        type="button"
        className={`${ready ? "flex" : "hidden"} mr-3 h-[26px] w-[250px] items-center gap-2 rounded-md border border-edge/60 px-2.5 text-muted text-sm hover:border-edge hover:bg-ledger hover:text-ink`}
        onClick={() => setPalette(true)}
      >
        <Search size={13} aria-hidden />
        Find or do something
        <kbd className="ml-auto font-sans text-xs">{shown("Ctrl+K")}</kbd>
      </button>
      {/* Linux and macOS draw their own window buttons. */}
      {WINDOWS && (
        <>
          <button
            type="button"
            tabIndex={-1}
            aria-label="Minimise"
            className={`${BUTTON} hover:bg-hover`}
            onClick={() => void win.minimize()}
          >
            <svg width="10" height="10" aria-hidden>
              <path d="M0 5.5h10" stroke="currentColor" />
            </svg>
          </button>
          <button
            type="button"
            tabIndex={-1}
            aria-label={max ? "Restore" : "Maximise"}
            className={`${BUTTON} ${over ? "bg-hover" : ""}`}
            onClick={() => void win.toggleMaximize()}
          >
            <svg width="10" height="10" fill="none" stroke="currentColor" aria-hidden>
              {max ? <path d="M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2" /> : <path d="M.5.5h9v9h-9z" />}
            </svg>
          </button>
          <button
            type="button"
            tabIndex={-1}
            aria-label="Close"
            className={`${BUTTON} hover:bg-[#b3261e] hover:text-[#fff]`}
            onClick={() => void win.close()}
          >
            <svg width="10" height="10" stroke="currentColor" aria-hidden>
              <path d="M0 0l10 10M10 0L0 10" />
            </svg>
          </button>
        </>
      )}
    </div>
  );
}
