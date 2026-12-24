// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ArrowRight, ReceiptText, Undo2 } from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import { Button, Field } from "@/components/ui/basics";
import { Text } from "@/components/ui/inputs";
import { Drop } from "@/components/ui/overlay";
import { matches } from "@/features/lists/kit";
import { act, useBank, useExpenses, useLedger, useReceived } from "@/lib/data";
import { short } from "@/lib/dates";
import { compare, isZero, money, num, sum } from "@/lib/format";
import { api, type BankRow, type Booking } from "@/lib/ipc";
import { PURCHASES } from "@/lib/options";
import { useApp } from "@/lib/store";
import { book, Mark } from "./Bank";

const less = (a: string, b: string) =>
  sum([sum([a]), b.startsWith("-") ? sum([b.slice(1)]) : `-${sum([b])}`]);
/** Reasons come with plain dates and amounts. */
const plain = (w: string) =>
  w.replace(/\b\d{4}-\d\d-\d\d\b/g, short).replace(/\b\d+\.\d\d\b/g, (x) => num(x));
const abs = (a: string) => a.replace("-", "");

const REASONS = ["Private", "Transfer between my accounts", "Tax", "Bank fee refund", "Not for the books"];

/** One movement: what it says, what it looks like, and every other way to explain it. */
export function Explain({ r }: { r: BankRow }) {
  const { go, open, say } = useApp();
  const e = r.line.entry;
  const cur = e.currency;
  const out = e.amount.startsWith("-");
  const s = r.suggestion;
  const undo = () => void act(() => api.unbook([r.line.id]));
  const does = (b: Booking, text: string) =>
    act(
      () => api.bookMovement(r.line.id, b),
      () => say(text, { label: "Undo", run: undo }),
    );
  return (
    <div className="px-6 pt-5 pb-10">
      <p className="font-serif text-2xl tabular-nums">{money(e.amount, cur)}</p>
      <p className="mt-1 text-lg" data-copy>
        {e.name || "No name given"}
      </p>
      <p className="text-muted text-sm">
        {short(e.date)}
        {e.iban && (
          <span data-copy className="block break-all">
            {e.iban}
          </span>
        )}
      </p>
      {e.purpose && (
        <p data-copy className="mt-3 break-words border-rule border-t pt-3">
          {e.purpose}
        </p>
      )}
      {r.line.parts.length > 0 && (
        <section className="mt-6" aria-label="Explained by">
          <h2 className="mb-1 font-serif text-lg">Explained by</h2>
          <ul className="border-ink border-t">
            {r.line.parts.map((p) => (
              <li key={p.id} className="flex min-h-[36px] items-center gap-2 border-rule border-b">
                <button
                  type="button"
                  className="min-w-0 grow truncate text-left underline decoration-edge underline-offset-3 hover:decoration-ox"
                  onClick={() => {
                    if (p.documentId) go({ screen: "invoices", id: p.documentId });
                    else open({ kind: "expense", id: p.id });
                  }}
                >
                  {p.label}
                </button>
                <span className="font-serif text-[15px] tabular-nums">{money(p.amount, cur)}</span>
              </li>
            ))}
          </ul>
          {r.state === "open" && (
            <p className="mt-2 text-ochre">{money(abs(r.rest), cur)} of it is not explained yet.</p>
          )}
        </section>
      )}
      {r.state === "aside" && (
        <section className="mt-6" aria-label="Set aside">
          <h2 className="mb-1 font-serif text-lg">Set aside</h2>
          <p>{r.line.aside}</p>
        </section>
      )}
      {(r.state !== "open" || r.line.parts.length > 0) && (
        <Button icon={Undo2} className="mt-4" onClick={undo}>
          Undo
        </Button>
      )}
      {r.state === "open" && s && (
        <section className="mt-6" aria-label="Suggestion">
          <h2 className="mb-1 flex items-center gap-2 font-serif text-lg">
            <Mark sure={s.sure} /> {s.sure ? "This fits" : "This may fit"}
          </h2>
          <What r={r} />
          <ul className="mt-3 list-disc pl-4 marker:text-edge">
            {s.why.map((w) => (
              <li key={w} className="py-0.5">
                {plain(w)}.
              </li>
            ))}
          </ul>
          <Button look="seal" className="mt-4 w-full" onClick={() => void book(r)}>
            {s.action.kind === "aside" ? "Set it aside" : "Book it"}
          </Button>
        </section>
      )}
      {r.state === "open" && (
        <section className="mt-7" aria-label={s ? "Something else" : "What was it?"}>
          <h2 className="mb-2 font-serif text-lg">{s ? "Something else" : "What was it?"}</h2>
          <Others r={r} does={does} />
          <div className="mt-4 flex flex-wrap gap-2">
            {out && (
              <Button icon={ReceiptText} onClick={() => open({ kind: "expense", id: "", line: r.line.id })}>
                New expense
              </Button>
            )}
            <Drop
              trigger={<Button>Set aside</Button>}
              acts={REASONS.map((reason) => ({
                label: reason,
                run: () => void does({ kind: "aside", reason }, `Set aside: ${reason}`),
              }))}
            />
          </div>
        </section>
      )}
    </div>
  );
}

function What({ r }: { r: BankRow }) {
  const a = r.suggestion?.action;
  if (!a) return null;
  const cur = r.line.entry.currency;
  if (a.kind === "payments")
    return (
      <ul className="border-ink border-t">
        {a.shares.map((x) => (
          <li key={x.documentId} className="border-rule border-b py-1.5">
            <span className="flex justify-between gap-3">
              <span>{x.number}</span>
              <span className="font-serif text-[15px] tabular-nums">{money(x.amount, cur)}</span>
            </span>
            <span className="block truncate text-muted text-sm">{x.client}</span>
            {!isZero(x.discount) && (
              <span className="flex justify-between text-sm">
                <span>Early payment discount</span>
                <span className="tabular-nums">{money(x.discount, cur)}</span>
              </span>
            )}
          </li>
        ))}
      </ul>
    );
  if (a.kind === "recorded")
    return (
      <div className="border-ink border-t">
        <div className="flex justify-between gap-3 border-rule border-b py-1.5">
          <span>{a.number}</span>
          <span className="truncate text-muted">{a.client}</span>
        </div>
        <p className="border-rule border-b py-1.5 text-muted">
          The payment is in your books already. This only links the two.
        </p>
      </div>
    );
  const line = (k: ReactNode, v: ReactNode) => (
    <div className="flex justify-between gap-3 border-rule border-b py-1.5">
      <span className="shrink-0 text-muted">{k}</span>
      <span className="text-right">{v}</span>
    </div>
  );
  if (a.kind === "aside") return <div className="border-ink border-t">{line("Set aside as", a.reason)}</div>;
  if (a.kind === "again")
    return (
      <div className="border-ink border-t">
        {line("Expense", a.supplier)}
        {a.category && line("Category", a.category)}
        {line("VAT", a.purchase === "normal" ? `${Number(a.vatRate)} %` : PURCHASES[a.purchase])}
      </div>
    );
  const name = { expense: "Expense", received: "E-invoice", receipt: "Receipt" }[a.kind];
  return (
    <div className="border-ink border-t">
      {line(name, a.supplier || "No name read")}
      {a.kind === "receipt" && line("", "Becomes an expense with this receipt")}
      {a.kind === "received" && line("", "Becomes an expense")}
    </div>
  );
}

type Choice = { id: string; title: string; more: string; amount: string; cur: string; booking: Booking };

/** Every open document this movement could belong to, nearest amount first. */
function Others({ r, does }: { r: BankRow; does: (b: Booking, text: string) => Promise<unknown> }) {
  const [find, setFind] = useState("");
  const ledger = useLedger().data;
  const expenses = useExpenses().data;
  const received = useReceived().data;
  const bank = useBank().data;
  const rest = abs(r.rest);
  const out = r.rest.startsWith("-");
  const cur = r.line.entry.currency;
  const all = useMemo(() => {
    const list: Choice[] = [];
    const used = new Set(bank?.rows.flatMap((x) => x.line.parts.map((p) => p.id)));
    for (const x of ledger ?? []) {
      if (x.kind === "quote" || isZero(x.open) || (x.status !== "open" && x.status !== "overdue")) continue;
      if ((x.kind === "creditNote") !== out) continue;
      const amount = x.currency !== cur || compare(x.open, rest) <= 0 ? sum([x.open]) : rest;
      list.push({
        id: x.id,
        title: x.number,
        more: `${x.client}, ${short(x.issueDate)}`,
        amount: x.open,
        cur: x.currency,
        booking: { kind: "payments", shares: [{ documentId: x.id, amount, discount: "0" }] },
      });
    }
    if (out) {
      for (const x of expenses ?? [])
        if (!used.has(x.id))
          list.push({
            id: x.id,
            title: x.supplier,
            more: `Expense, ${short(x.date)}`,
            amount: sum([x.net, x.vat]),
            cur,
            booking: { kind: "expense", id: x.id },
          });
      for (const { received: x } of received ?? [])
        if (!x.expenseId)
          list.push({
            id: x.id,
            title: x.invoice.seller?.name ?? x.fileName,
            more: `E-invoice ${x.invoice.number ?? ""}`,
            amount: x.invoice.totals?.gross ?? "0",
            cur: x.invoice.currency ?? cur,
            booking: { kind: "received", id: x.id },
          });
    }
    // What is suggested above needs no second place.
    const a = r.suggestion?.action;
    const said = !a
      ? []
      : a.kind === "payments"
        ? a.shares.length === 1
          ? [a.shares[0]?.documentId]
          : []
        : "id" in a
          ? [a.id]
          : [];
    const far = (c: Choice) => abs(less(c.amount, rest));
    return list.filter((c) => !said.includes(c.id)).sort((a, b) => compare(far(a), far(b)));
  }, [ledger, expenses, received, bank, rest, out, cur, r.suggestion]);
  const list = all.filter((c) => matches(find, c.title, c.more, c.amount)).slice(0, find ? 12 : 5);
  if (all.length === 0) return <p className="text-muted">No open document could belong to it.</p>;
  return (
    <>
      <Field label={out ? "Expense, e-invoice or credit note" : "Open invoice"}>
        <Text type="search" placeholder="Number, name or amount" value={find} onChange={setFind} />
      </Field>
      <ul className="mt-2 border-rule border-t">
        {list.map((c) => (
          <li key={c.id} className="border-rule border-b">
            <button
              type="button"
              className="flex w-full items-center gap-2 py-1.5 text-left hover:bg-hover"
              onClick={() => void does(c.booking, `Booked: ${c.title}`)}
            >
              <span className="min-w-0 grow">
                <span className="block truncate">{c.title}</span>
                <span className="block truncate text-muted text-sm">{c.more}</span>
              </span>
              <span className="shrink-0 whitespace-nowrap font-serif text-[15px] tabular-nums">
                {money(c.amount, c.cur)}
              </span>
              <ArrowRight size={14} className="shrink-0 text-muted" aria-hidden />
            </button>
          </li>
        ))}
        {list.length === 0 && <li className="py-2 text-muted">Nothing matches “{find}”.</li>}
      </ul>
    </>
  );
}
