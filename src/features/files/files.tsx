// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { listen } from "@tauri-apps/api/event";
import { FolderInput } from "lucide-react";
import { useEffect } from "react";
import { create } from "zustand";
import { Button } from "@/components/ui/basics";
import { Modal } from "@/components/ui/overlay";
import { act } from "@/lib/data";
import { api, type Sorted } from "@/lib/ipc";
import { useApp } from "@/lib/store";

/** How far the sorting of a pile of files has come. */
type Work = { on: boolean; done: number; total: number; name: string };
export const useWork = create<Work>(() => ({ on: false, done: 0, total: 0, name: "" }));

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

async function sort(job: () => Promise<Sorted | null>) {
  if (useWork.getState().on) {
    useApp.getState().warn("The last files are still being sorted. Wait for them or stop them first.");
    return;
  }
  useWork.setState({ on: true, done: 0, total: 0, name: "" });
  const r = await act(job);
  useWork.setState({ on: false });
  if (r) finish(r);
}

function finish(r: Sorted) {
  const { go, open, say, warn } = useApp.getState();
  // One file needs no summary: it simply opens where it belongs.
  if (r.files === 1 && r.leftOut[0]) return warn(`${r.leftOut[0].name}: ${r.leftOut[0].why}`);
  if (r.opened) return go({ screen: "received", id: r.opened });
  if (r.files === 1 && r.statements) {
    go({ screen: "bank" });
    return say(
      r.movements
        ? `${plural(r.movements, "movement")} added${r.known ? `, ${r.known} were here already` : ""}`
        : "All movements in this file were here already",
    );
  }
  if (r.files === 1 && r.receipts) {
    go({ screen: "expenses", tab: "tray" });
    return say("Receipt read. Check it and book it");
  }
  if (r.files === 1 && r.again) return say("This receipt is here already");
  open({ kind: "sorted", result: r });
}

export const addFiles = () => sort(() => api.chooseFiles());
export const dropFiles = (paths: string[]) => sort(() => api.sortFiles(paths));

/** Shown over everything while files are read. It never takes the keyboard. */
export function Working() {
  const w = useWork();
  useEffect(() => {
    const off = listen<Omit<Work, "on">>("sorting", (e) => useWork.setState(e.payload));
    return () => void off.then((f) => f());
  }, []);
  if (!w.on || w.total < 2) return null;
  return (
    <div className="popup enter fixed bottom-5 left-1/2 z-50 w-[420px] -translate-x-1/2 px-4 py-3">
      <div className="flex items-center gap-3">
        <span className="min-w-0 grow">
          <span className="block tabular-nums" role="status">
            Reading {Math.min(w.done + 1, w.total)} of {w.total}
          </span>
          <span className="block truncate text-muted text-sm">{w.name}</span>
        </span>
        <Button onClick={() => void api.stopSorting()}>Stop</Button>
      </div>
      <progress
        className="mt-2 block h-[3px] w-full"
        aria-label="Files read"
        value={w.done}
        max={Math.max(w.total, 1)}
      />
    </div>
  );
}

export function DropHere() {
  return (
    <div className="pointer-events-none fixed inset-3 top-[44px] z-50 flex flex-col items-center justify-center border-2 border-ox border-dashed bg-ledger/95">
      <FolderInput size={26} strokeWidth={1.4} aria-hidden />
      <p className="mt-3 font-serif text-xl">Drop everything here</p>
      <p className="mt-1 max-w-[52ch] text-center text-muted">
        Bank statements, e-invoices, receipts and photos, or a whole folder of them. Billwright tells them
        apart.
      </p>
    </div>
  );
}

/** What a pile turned out to be, and where to go on. */
export function SortedSheet({ r, close }: { r: Sorted; close: () => void }) {
  const go = useApp((s) => s.go);
  const to = (screen: "bank" | "received" | "expenses" | "month", tab?: string) => () => {
    close();
    go({ screen, tab });
  };
  const rows = [
    r.statements > 0 && {
      what: plural(r.statements, "bank statement"),
      more: `${plural(r.movements, "new movement")}${r.known ? `, ${r.known} here already` : ""}`,
      go: to("bank"),
      where: "Bank",
    },
    r.invoices > 0 && {
      what: plural(r.invoices, "e-invoice"),
      more: "Read and checked",
      go: to("received"),
      where: "Received",
    },
    r.receipts > 0 && {
      what: plural(r.receipts, "receipt"),
      more: "Read, waiting to be booked",
      go: to("expenses", "tray"),
      where: "Expenses",
    },
    r.again > 0 && {
      what: plural(r.again, "receipt"),
      more: r.again === 1 ? "Here already, left out" : "Here already, left out",
    },
  ].filter((x) => x !== false);
  const useful = r.statements + r.invoices + r.receipts > 0;
  return (
    <Modal
      title={r.stopped ? "Stopped" : `${plural(r.files, "file")} sorted`}
      width={540}
      onClose={close}
      footer={
        <>
          <Button look="quiet" onClick={close}>
            Close
          </Button>
          {useful && (
            <Button look="seal" onClick={to(r.statements > 0 ? "bank" : "month")}>
              {r.statements > 0 ? "Match the movements" : "See what is missing"}
            </Button>
          )}
        </>
      }
    >
      {r.stopped && <p className="mb-3">What was read before you stopped is kept.</p>}
      <ul className="border-ink border-t">
        {rows.map((x) => (
          <li key={x.what + x.more} className="flex min-h-[40px] items-center gap-3 border-rule border-b">
            <span className="w-[150px] font-serif text-lg">{x.what}</span>
            <span className="grow text-muted">{x.more}</span>
            {x.go && (
              <Button look="quiet" className="underline underline-offset-2" onClick={x.go}>
                {x.where}
              </Button>
            )}
          </li>
        ))}
      </ul>
      {r.leftOut.length > 0 && (
        <section className="mt-5" aria-label="Left out">
          <h3 className="mb-1 text-ox">{plural(r.leftOut.length, "file")} left out</h3>
          <ul className="max-h-[220px] overflow-y-auto border-rule border-t" data-copy>
            {r.leftOut.map((x, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: two files may share a name
              <li key={i} className="border-rule border-b py-1.5">
                <span className="block break-all">{x.name}</span>
                <span className="block text-muted text-sm">{x.why}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Modal>
  );
}
