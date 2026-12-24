// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ChevronLeft, ChevronRight, Copy, FileText, FolderArchive, Undo2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Bones, Button, Failed } from "@/components/ui/basics";
import { Notice } from "@/features/bank/Bank";
import { addFiles } from "@/features/files/files";
import { Head } from "@/features/lists/kit";
import { act, useBoot, useClosing, view } from "@/lib/data";
import { daysBetween, short, today } from "@/lib/dates";
import { isZero, money, num } from "@/lib/format";
import { api, type Closing, message, type PointKind, type VatBox } from "@/lib/ipc";
import { lastPeriod, periodName, shiftPeriod } from "@/lib/period";
import { useApp } from "@/lib/store";

const POINT: Record<PointKind, { open: (n: number) => string; done: string }> = {
  statements: { open: () => "The bank statement is not complete", done: "Bank statement complete" },
  movements: {
    open: (n) => (n === 1 ? "1 movement without a document" : `${n} movements without a document`),
    done: "Every movement explained",
  },
  waiting: {
    open: (n) => (n === 1 ? "1 receipt to book" : `${n} receipts to book`),
    done: "Every receipt booked",
  },
  received: {
    open: (n) => (n === 1 ? "1 e-invoice to book" : `${n} e-invoices to book`),
    done: "Every e-invoice booked",
  },
  noReceipt: {
    open: (n) => (n === 1 ? "1 expense without a receipt" : `${n} expenses without a receipt`),
    done: "A receipt for every expense",
  },
  drafts: {
    open: (n) => (n === 1 ? "1 invoice never issued" : `${n} invoices never issued`),
    done: "No drafts left over",
  },
};

/** From a pile of papers to a VAT return and a folder for the adviser. */
export function Month({ tab }: { tab?: string }) {
  const boot = useBoot().data;
  const filing = boot?.profile.filing ?? "month";
  const start = lastPeriod(filing);
  const kept = view.get("period") ?? start;
  const id = tab ?? (kept.includes("Q") === (filing === "quarter") ? kept : start);
  const q = useClosing(id);
  const { go, open, say } = useApp();
  const [busy, setBusy] = useState(false);
  const to = (p: string) => {
    view.set("period", p);
    go({ screen: "month", tab: p });
  };
  const c = q.data;
  const hand = async () => {
    setBusy(true);
    await act(
      () => api.handOver(id),
      (result) => result && open({ kind: "handed", result }),
    );
    setBusy(false);
  };
  return (
    <div className="flex h-full flex-col">
      <Head
        title="Month end"
        side={
          <fieldset aria-label="Period" className="ml-3 flex items-center">
            <Button
              look="quiet"
              icon={ChevronLeft}
              aria-label="Period before"
              onClick={() => to(shiftPeriod(id, -1))}
            />
            <span aria-live="polite" className="min-w-[128px] text-center font-serif text-lg">
              {periodName(id)}
            </span>
            <Button
              look="quiet"
              icon={ChevronRight}
              aria-label="Period after"
              disabled={id >= shiftPeriod(start, 1)}
              onClick={() => to(shiftPeriod(id, 1))}
            />
          </fieldset>
        }
      >
        <Button look="seal" icon={FolderArchive} busy={busy} disabled={!c} onClick={() => void hand()}>
          Hand over
        </Button>
      </Head>
      <div className="min-h-0 grow overflow-y-auto border-rule border-t">
        {q.isError ? (
          <Failed text={message(q.error)} retry={() => void q.refetch()} />
        ) : !c ? (
          <Bones />
        ) : (
          <div className="grid grid-cols-[minmax(0,min(38%,560px))_minmax(0,1fr)] items-start">
            <Missing c={c} />
            <Return
              c={c}
              file={(on) =>
                void act(
                  () => api.markFiled(id, on),
                  () =>
                    say(on ? `${periodName(id)} marked as filed` : "Marked as not filed", {
                      label: "Undo",
                      run: () => void act(() => api.markFiled(id, !on)),
                    }),
                )
              }
            />
          </div>
        )}
      </div>
    </div>
  );
}

function Missing({ c }: { c: Closing }) {
  const { go, open } = useApp();
  const left = c.points.filter((p) => p.items.length > 0);
  // Without a single movement there is nothing to praise.
  const done = c.points.filter((p) => p.items.length === 0 && (p.kind !== "movements" || c.movements > 0));
  // An untouched period deserves no praise.
  const idle = c.movements === 0 && c.sheet.boxes.length === 0 && isZero(c.sheet.payable);
  const show = (kind: PointKind, id: string) => () => {
    if (kind === "movements") go({ screen: "bank", tab: "open", id });
    else if (kind === "waiting") {
      go({ screen: "expenses", tab: "tray" });
      open({ kind: "expense", id: "", receipt: id });
    } else if (kind === "received") go({ screen: "received", id });
    else if (kind === "noReceipt") open({ kind: "expense", id });
    else go({ screen: "invoices", id });
  };
  return (
    <section aria-label="What is missing" className="px-[18px] pt-5 pb-10">
      <h2 className="font-serif text-lg">{left.length === 0 ? "Nothing is missing" : "What is missing"}</h2>
      {c.movements > 0 && (
        <p className="mt-1 text-muted">
          {c.explained} of {c.movements} bank movements explained
        </p>
      )}
      {left.map((p) => (
        <div key={p.kind} className="mt-5">
          <h3 className="border-ink border-b pb-1">{POINT[p.kind].open(p.items.length)}</h3>
          {p.kind === "statements" ? (
            <div className="border-rule border-b py-2">
              <p className="text-muted">
                {p.items[0]?.id === "start"
                  ? `The first one begins on ${short(p.items[0].date)}, later than this period.`
                  : p.items[0]?.label
                    ? `Something is missing between ${short(p.items[0].label)} and ${short(p.items[0].date)}.`
                    : p.note
                      ? `The last one ends on ${short(p.note)}.`
                      : "None has been added yet."}
              </p>
              <Button className="mt-2" onClick={() => void addFiles()}>
                Add files
              </Button>
            </div>
          ) : (
            <Few
              items={p.items.map((x) => (
                <li key={x.id} className="border-rule border-b">
                  <button
                    type="button"
                    className="flex w-full items-baseline gap-3 py-1.5 text-left hover:bg-hover"
                    onClick={show(p.kind, x.id)}
                  >
                    <span className="min-w-0 grow truncate">{x.label || "No name"}</span>
                    <span className="shrink-0 text-muted text-sm">{x.date && short(x.date)}</span>
                    <span className="w-[74px] shrink-0 text-right tabular-nums">{num(x.amount)}</span>
                  </button>
                </li>
              ))}
            />
          )}
        </div>
      ))}
      {done.length > 0 && !idle && (
        <ul className="mt-6 text-muted">
          {done.map((p) => (
            <li key={p.kind} className="flex items-baseline gap-2 py-[3px]">
              <svg width="11" height="9" aria-hidden className="shrink-0">
                <path d="M1 4.5l3 3L10 1" fill="none" stroke="var(--moss)" strokeWidth="1.7" />
              </svg>
              {POINT[p.kind].done}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Few({ items }: { items: ReactNode[] }) {
  const [all, setAll] = useState(false);
  return (
    <>
      <ul>{all ? items : items.slice(0, 5)}</ul>
      {items.length > 5 && (
        <button
          type="button"
          className="mt-1.5 underline underline-offset-2 hover:text-ox"
          onClick={() => setAll(!all)}
        >
          {all ? "Show fewer" : `Show all ${items.length}`}
        </button>
      )}
    </>
  );
}

function Return({ c, file }: { c: Closing; file: (on: boolean) => void }) {
  const [busy, setBusy] = useState(false);
  const back = c.sheet.payable.startsWith("-");
  const days = daysBetween(today(), c.sheet.due);
  const pdf = async () => {
    setBusy(true);
    await act(
      () => api.vatPdf(c.id),
      (to) => to && useApp.getState().say(`Saved as ${to}`),
    );
    setBusy(false);
  };
  return (
    <section
      aria-label="VAT return"
      className="min-h-[calc(100vh-96px)] border-rule border-l bg-sheet px-7 pt-5 pb-10 max-[1080px]:px-5"
    >
      <div className="max-w-[900px]">
        <div className="flex items-end gap-4">
          <div className="grow">
            <h2 className="text-muted">
              {back ? "VAT you get back" : "VAT to pay"}
              {c.german && ", box 83"}
            </h2>
            <p className="mt-1 -ml-1 font-serif text-2xl tabular-nums">
              <Copyable value={c.sheet.payable} what="Amount">
                {money(c.sheet.payable.replace("-", ""), "EUR")}
              </Copyable>
            </p>
          </div>
          <div className="text-right">
            {c.filed ? (
              <>
                <p>Filed on {short(c.filed.at.slice(0, 10))}</p>
                <Button look="quiet" icon={Undo2} className="mt-1 -mr-2" onClick={() => file(false)}>
                  Not filed after all
                </Button>
              </>
            ) : (
              <>
                {c.german && (
                  <p className={days > 7 ? "text-muted" : "text-ochre"}>
                    {days < 0 ? "Was due" : "Due"} {short(c.sheet.due)}
                    {days >= 0 &&
                      days <= 31 &&
                      (days === 0 ? ", today" : `, in ${days} day${days === 1 ? "" : "s"}`)}
                  </p>
                )}
                <Button className="mt-2" disabled={!c.over} onClick={() => file(true)}>
                  {c.over ? "Mark as filed" : "Period still running"}
                </Button>
              </>
            )}
          </div>
        </div>
        {c.changes.length > 0 && (
          <div className="mt-5">
            <Notice>
              These numbers changed after you filed:{" "}
              {c.changes.map((x) => `box ${x.code} was ${num(x.filed)} and is now ${num(x.now)}`).join("; ")}.
              Ask your adviser whether a corrected return is needed.
            </Notice>
          </div>
        )}
        {c.sheet.boxes.length === 0 ? (
          <p className="mt-7 border-ink border-t pt-4 text-muted">
            No invoices or expenses with VAT fall into this period.
          </p>
        ) : (
          <table className="mt-6 w-full table-fixed border-collapse">
            <caption className="sr-only">VAT return by box</caption>
            <thead>
              <tr className="border-ink border-b text-left text-muted text-sm">
                <th className="pb-1 font-normal">Open a row to see its documents</th>
                <th className="w-[96px] pr-1 pb-1 text-right font-normal">Net</th>
                <th className="w-[104px] pr-1 pb-1 text-right font-normal">VAT</th>
              </tr>
            </thead>
            {c.sheet.boxes.map((b) => (
              <BoxRow key={b.label} b={b} german={c.german} />
            ))}
            <tbody>
              <tr className="border-ink border-t">
                <th className="py-2 text-left font-normal">{back ? "You get back" : "To pay"}</th>
                <td />
                <td className="py-2 text-right">
                  <span className="double font-serif text-lg tabular-nums">{num(c.sheet.payable)}</span>
                </td>
              </tr>
            </tbody>
          </table>
        )}
        {c.sheet.euSales.length > 0 && (
          <div className="mt-8">
            <h3 className="font-serif text-lg">EU sales list</h3>
            <p className="mt-0.5 text-muted text-sm">
              {c.german && "Zusammenfassende Meldung. "}It is filed apart from the VAT return.
            </p>
            <ul className="mt-2 border-ink border-t">
              {c.sheet.euSales.map((x) => (
                <li
                  key={`${x.vatId}${x.goods}`}
                  className="flex items-baseline gap-4 border-rule border-b py-1.5"
                >
                  <span className="w-[130px] shrink-0">
                    <Copyable value={x.vatId} what="VAT ID">
                      {x.vatId}
                    </Copyable>
                  </span>
                  <span className="min-w-0 grow truncate">{x.client}</span>
                  <span className="text-muted">{x.goods ? "Goods" : "Services"}</span>
                  <span className="w-[80px] text-right tabular-nums">
                    <Copyable value={x.amount} what="Amount">
                      {num(x.amount, 0)}
                    </Copyable>
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}
        <div className="mt-6 flex items-start justify-between gap-5">
          <div className="max-w-[60ch] text-muted text-sm">
            {c.sheet.notes.map((n) => (
              <p key={n} className="mb-1.5">
                {n}
              </p>
            ))}
            <p>
              {c.german
                ? "Click a number to copy it into ELSTER. Billwright does not send the return, and does not decide how a sale is taxed. If you are unsure, ask your adviser."
                : "Box numbers exist only for the German return. In other countries use the amounts and ask your adviser which box they belong to."}
            </p>
          </div>
          <Button icon={FileText} busy={busy} onClick={() => void pdf()}>
            Save as PDF
          </Button>
        </div>
      </div>
    </section>
  );
}

function BoxRow({ b, german }: { b: VatBox; german: boolean }) {
  const [on, setOn] = useState(false);
  const { go, open } = useApp();
  const code = [b.baseBox, b.taxBox].filter(Boolean).join(" / ");
  return (
    <tbody>
      <tr className={on ? "" : "border-rule border-b"}>
        <th scope="row" className="py-1.5 pr-3 text-left font-normal">
          <button
            type="button"
            aria-expanded={on}
            className="flex w-full items-baseline gap-2 text-left hover:text-ox"
            onClick={() => setOn(!on)}
          >
            {german && <span className="w-[56px] shrink-0 font-serif text-lg tabular-nums">{code}</span>}
            <span>
              {b.label}
              <span className="ml-1.5 text-muted text-sm">({b.proofs.length})</span>
            </span>
          </button>
        </th>
        <td className="whitespace-nowrap py-1.5 pl-3 text-right tabular-nums">
          {b.base !== null && (
            <Copyable value={b.base} what={german ? `Box ${b.baseBox}` : "Net"}>
              {num(b.base, 0)}
            </Copyable>
          )}
        </td>
        <td className="whitespace-nowrap py-1.5 pl-4 text-right tabular-nums">
          {b.tax !== null &&
            !(isZero(b.tax) && !b.taxBox) &&
            (b.taxBox ? (
              <Copyable value={b.tax} what={german ? `Box ${b.taxBox}` : "VAT"}>
                {b.deduct ? "−" : ""}
                {num(b.tax)}
              </Copyable>
            ) : (
              <span className="px-1 text-muted" title="ELSTER works this out itself">
                {num(b.tax)}
              </span>
            ))}
        </td>
      </tr>
      {on &&
        b.proofs.map((p, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: one document may stand here twice
          <tr key={p.id + i} className="text-sm last:border-rule last:border-b">
            <th scope="row" className="pb-1.5 text-left font-normal">
              <button
                type="button"
                className={`grid w-full grid-cols-[84px_minmax(0,1fr)] gap-2 text-left hover:text-ox ${german ? "pl-[64px]" : "pl-4"}`}
                onClick={() =>
                  p.expense ? open({ kind: "expense", id: p.id }) : go({ screen: "invoices", id: p.id })
                }
              >
                <span className="text-muted">{short(p.date)}</span>
                <span className="truncate underline decoration-edge underline-offset-3">
                  {[p.number, p.party].filter(Boolean).join(", ")}
                </span>
              </button>
            </th>
            <td className="pr-1 pb-1.5 text-right tabular-nums">{num(p.base)}</td>
            <td className="pr-1 pb-1.5 text-right tabular-nums">{num(p.tax)}</td>
          </tr>
        ))}
    </tbody>
  );
}

/** A number that goes to the clipboard the way ELSTER takes it: comma, no points. */
function Copyable({ value, what, children }: { value: string; what: string; children: ReactNode }) {
  const { say, warn } = useApp();
  const text = /^-?\d+(\.\d+)?$/.test(value) ? value.replace(".", ",") : value;
  return (
    <button
      type="button"
      title="Copy"
      className="group relative rounded-sm px-1 hover:bg-hover"
      onClick={() =>
        navigator.clipboard.writeText(text).then(
          () => say(`Copied: ${text}`),
          () => warn("The system did not allow copying. Select the number in the PDF instead."),
        )
      }
    >
      <span className="sr-only">Copy {what}: </span>
      {children}
      <Copy
        size={12}
        aria-hidden
        className="absolute top-1/2 -left-3.5 -translate-y-1/2 text-muted opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100"
      />
    </button>
  );
}
