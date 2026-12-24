// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { FolderInput, Trash2 } from "lucide-react";
import { Blank, Bones, Button, Failed } from "@/components/ui/basics";
import { addFiles } from "@/features/files/files";
import { act, remove, useWaiting } from "@/lib/data";
import { short } from "@/lib/dates";
import { isZero, num } from "@/lib/format";
import { api, message } from "@/lib/ipc";
import { WINDOWS } from "@/lib/platform";
import { useApp } from "@/lib/store";

/** Receipts that were read and wait to be booked. */
export function Tray() {
  const q = useWaiting();
  const { open, say } = useApp();
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  if (q.isPending) return <Bones />;
  if (q.data.length === 0)
    return (
      <Blank
        title="No receipts waiting"
        action={
          <Button look="seal" icon={FolderInput} onClick={() => void addFiles()}>
            Add files
          </Button>
        }
      >
        Drop receipts as PDF, photo or scan on this window. Billwright reads the shop, date and amounts on
        this computer, and finds the bank movement that paid them.
        {!WINDOWS && " Photos and scans can only be read on Windows so far. Here you type their amounts."}
      </Blank>
    );
  return (
    <ul className="h-full overflow-y-auto">
      {q.data.map(({ receipt: r, expenseId, expense }) => {
        const g = r.guess;
        const name = g.supplier || r.fileName;
        const book = () => open({ kind: "expense", id: "", receipt: r.id });
        return (
          <li
            key={r.id}
            className="flex min-h-[58px] items-center gap-4 border-rule border-b px-[18px] py-2 hover:bg-hover"
          >
            <button type="button" className="min-w-0 grow text-left" onClick={book}>
              <span className="block truncate">{name}</span>
              <span className="block truncate text-muted text-sm">
                {r.readable
                  ? [
                      g.date && short(g.date),
                      g.reference && `No. ${g.reference}`,
                      !isZero(g.vat) && `VAT ${num(g.vat)}`,
                      g.supplier && r.fileName,
                    ]
                      .filter(Boolean)
                      .join(", ") || "Nothing certain could be read. Open it to fill in the rest."
                  : WINDOWS
                    ? "No text could be read. Open it to type the amounts."
                    : "Photos and scans cannot be read on this system yet. Open it to type the amounts."}
              </span>
            </button>
            <span className="shrink-0 tabular-nums">{!isZero(g.gross) && num(g.gross)}</span>
            {expenseId ? (
              <Button
                onClick={() =>
                  void act(
                    () => api.attachReceipt(r.id, expenseId),
                    () =>
                      say(`Added to the expense from ${expense}`, {
                        label: "Undo",
                        run: () => void act(() => api.detachReceipt(r.id)),
                      }),
                  )
                }
              >
                Add to {expense.length > 22 ? "its expense" : expense}
              </Button>
            ) : (
              <Button onClick={book}>Book</Button>
            )}
            <Button
              look="quiet"
              icon={Trash2}
              hint="Delete this receipt"
              aria-label={`Delete ${name}`}
              onClick={() => void remove(r.id, "Receipt")}
            />
          </li>
        );
      })}
    </ul>
  );
}
