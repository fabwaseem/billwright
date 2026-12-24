// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useQuery } from "@tanstack/react-query";
import { Download } from "lucide-react";
import { useState } from "react";
import { Blank, Bones, Button, Failed, Scroll } from "@/components/ui/basics";
import { DateIn } from "@/components/ui/inputs";
import { Drop } from "@/components/ui/overlay";
import { Pick } from "@/components/ui/pick";
import { Head } from "@/features/lists/kit";
import { act, useBoot, view } from "@/lib/data";
import { monthEnd, monthName, monthShort, short, today } from "@/lib/dates";
import { isZero, money, num, share } from "@/lib/format";
import { api, type Basis, message, type Sheet, type Summary } from "@/lib/ipc";
import { CATEGORY } from "@/lib/options";
import { useApp } from "@/lib/store";

type Span = "year" | "last" | "q1" | "q2" | "q3" | "q4" | "month" | "own";

function range(s: Span): [string, string] {
  const y = today().slice(0, 4);
  const q = { q1: ["01", "03"], q2: ["04", "06"], q3: ["07", "09"], q4: ["10", "12"] } as const;
  if (s === "last") return [`${Number(y) - 1}-01-01`, `${Number(y) - 1}-12-31`];
  if (s === "month") return [`${today().slice(0, 7)}-01`, monthEnd(today().slice(0, 7))];
  if (s in q) {
    const [a, b] = q[s as keyof typeof q];
    return [`${y}-${a}-01`, monthEnd(`${y}-${b}`)];
  }
  return [`${y}-01-01`, `${y}-12-31`];
}

export function Reports() {
  const boot = useBoot().data;
  const say = useApp((s) => s.say);
  const [span, setSpan] = useState<Span>(() => (view.get("span") as Span) || "year");
  const [own, setOwn] = useState<[string, string]>(() => range("year"));
  const [basis, setBasis] = useState<Basis>(boot?.profile.paidBasis ? "paid" : "issued");
  const [from, to] = span === "own" ? own : range(span);
  const q = useQuery({
    queryKey: ["books", "report", from, to, basis],
    queryFn: () => api.report(from, to, basis),
    placeholderData: (p) => p,
  });
  const cur = boot?.profile.currency ?? "EUR";
  const y = Number(today().slice(0, 4));
  const save = (s: Sheet) => () =>
    void act(
      () => api.exportBooks(s, from, to),
      (p) => p && say(`Saved as ${p}`),
    );
  const s = q.data;
  return (
    <div className="flex h-full flex-col">
      <Head title="Reports">
        <div className="w-[160px]">
          <Pick
            label="Period"
            value={span}
            options={[
              { value: "month", label: "This month" },
              { value: "q1", label: `January to March ${y}` },
              { value: "q2", label: `April to June ${y}` },
              { value: "q3", label: `July to September ${y}` },
              { value: "q4", label: `October to December ${y}` },
              { value: "year", label: String(y) },
              { value: "last", label: String(y - 1) },
              { value: "own", label: "Other dates" },
            ]}
            onChange={(v) => {
              if (v === "own") setOwn([from, to]);
              else view.set("span", v);
              setSpan(v);
            }}
          />
        </div>
        {span === "own" && (
          <>
            <div className="w-[128px]">
              <DateIn label="From" value={own[0]} onChange={(d) => d && setOwn([d, own[1]])} />
            </div>
            <div className="w-[128px]">
              <DateIn label="To" value={own[1]} onChange={(d) => d && setOwn([own[0], d])} />
            </div>
          </>
        )}
        <div className="w-[170px]">
          <Pick
            label="VAT counted"
            value={basis}
            options={[
              { value: "issued", label: "By invoice date", hint: "VAT is due once invoiced" },
              { value: "paid", label: "By payment date", hint: "VAT is due once paid" },
            ]}
            onChange={setBasis}
          />
        </div>
        <Drop
          align="end"
          trigger={
            <Button look="seal" icon={Download}>
              For the accountant
            </Button>
          }
          acts={[
            { label: "Invoices, CSV", run: save("documents") },
            { label: "Payments, CSV", run: save("payments") },
            { label: "Expenses, CSV", run: save("expenses") },
            "line",
            {
              label: "DATEV-style booking batch",
              note: "EXTF layout. Ask your accountant to test-import it first.",
              run: save("datev"),
            },
          ]}
        />
      </Head>
      <Scroll label="Report" className="min-h-0 grow border-rule border-t">
        {q.isError ? (
          <Failed text={message(q.error)} retry={() => void q.refetch()} />
        ) : !s ? (
          <Bones />
        ) : s.documents === 0 && isZero(s.expenses) ? (
          <Blank title="Nothing in this period">
            No invoices, payments or expenses fall between {short(from)} and {short(to)}. Choose another
            period above.
          </Blank>
        ) : (
          <Statement s={s} cur={cur} basis={basis} span={`${short(from)} to ${short(to)}`} />
        )}
      </Scroll>
    </div>
  );
}

/** Set like an annual statement: words left, figures right, sums under rules. */
function Statement({ s, cur, basis, span }: { s: Summary; cur: string; basis: Basis; span: string }) {
  const m = (d: string) => money(d, cur);
  const top = s.months.reduce((a, x) => (share(x.net, a) >= 1 ? x.net : a), "1");
  const peak = s.months.reduce((a, x) => (share(x.expenses, a) >= 1 ? x.expenses : a), top);
  return (
    <div className="grid max-w-[1180px] grid-cols-2 gap-x-14 gap-y-9 px-[18px] pt-6 pb-10 max-[1100px]:grid-cols-1">
      <section aria-label="Result">
        <h2 className="mb-1 font-serif text-lg">Result</h2>
        <p className="mb-2 text-muted text-sm">
          {span}, without VAT, {basis === "issued" ? "by invoice date" : "by payment date"}
        </p>
        <Figure k="Revenue" v={m(s.net)} />
        <Figure k="Expenses" v={m(`-${s.expenses}`)} />
        <Figure k="Left over" v={m(sub(s.net, s.expenses))} sum />
      </section>
      <section aria-label="VAT">
        <h2 className="mb-1 font-serif text-lg">VAT</h2>
        <p className="mb-2 text-muted text-sm">A summary for your return, not the return itself</p>
        <Figure k="VAT you charged" v={m(s.outputVat)} />
        <Figure k="VAT you paid on expenses" v={m(`-${s.inputVat}`)} />
        <Figure
          k={s.vatDue.startsWith("-") ? "To get back" : "To pay"}
          v={m(s.vatDue.replace("-", ""))}
          sum
        />
      </section>
      <section className="col-span-full" aria-label="Months">
        <h2 className="mb-3 font-serif text-lg">Month by month</h2>
        <table className="w-full border-collapse">
          <thead className="border-ink border-b text-left text-muted text-sm [&_th]:pb-1.5 [&_th]:font-normal">
            <tr>
              <th className="w-[150px]">Month</th>
              <th>
                <span className="mr-4 inline-flex items-center gap-1.5">
                  <i className="inline-block h-[7px] w-3 bg-seal" />
                  Revenue
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <i className="inline-block h-[7px] w-3 bg-edge" />
                  Expenses
                </span>
              </th>
              <th className="w-[112px] text-right">Revenue</th>
              <th className="w-[100px] text-right">VAT</th>
              <th className="w-[112px] text-right">Expenses</th>
            </tr>
          </thead>
          <tbody className="font-serif text-[15px] tabular-nums">
            {s.months.map((x) => (
              <tr key={x.month} className="h-[30px] border-rule border-b">
                <td className="font-sans text-base" title={monthName(x.month)}>
                  {monthShort(x.month)} {x.month.slice(0, 4)}
                </td>
                <td className="pr-6">
                  <div className="h-[7px] bg-seal" style={{ width: `${share(x.net, peak) * 100}%` }} />
                  <div
                    className="mt-[2px] h-[7px] bg-edge"
                    style={{ width: `${share(x.expenses, peak) * 100}%` }}
                  />
                </td>
                <td className="text-right">{isZero(x.net) ? "–" : num(x.net)}</td>
                <td className="text-right">{isZero(x.vat) ? "–" : num(x.vat)}</td>
                <td className="text-right">{isZero(x.expenses) ? "–" : num(x.expenses)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <section aria-label="Revenue by VAT rate">
        <h2 className="mb-2 font-serif text-lg">Revenue by VAT rate</h2>
        <table className="w-full border-collapse [&_td]:h-[30px]">
          <thead className="border-ink border-b text-left text-muted text-sm [&_th]:pb-1.5 [&_th]:font-normal">
            <tr>
              <th>Kind</th>
              <th className="text-right">Rate</th>
              <th className="text-right">Revenue</th>
              <th className="text-right">VAT</th>
            </tr>
          </thead>
          <tbody>
            {s.vat.map((v) => (
              <tr key={v.category + v.rate} className="border-rule border-b">
                <td>{CATEGORY[v.category]}</td>
                <td className="num font-serif text-[15px]">{num(v.rate, 0)} %</td>
                <td className="num font-serif text-[15px]">{num(v.taxable)}</td>
                <td className="num font-serif text-[15px]">{num(v.tax)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <div className="grid content-start gap-9">
        <Names title="Best clients" list={s.clients} cur={cur} />
        {s.categories.length > 0 && <Names title="Where the money went" list={s.categories} cur={cur} />}
      </div>
    </div>
  );
}

const sub = (a: string, b: string) => {
  const c = (d: string) => BigInt(d.replace(".", ""));
  const r = c(a) - c(b);
  const t = (r < 0n ? -r : r).toString().padStart(3, "0");
  return `${r < 0n ? "-" : ""}${t.slice(0, -2)}.${t.slice(-2)}`;
};

function Figure({ k, v, sum }: { k: string; v: string; sum?: boolean }) {
  return (
    <div
      className={`flex h-[32px] items-baseline justify-between ${sum ? "border-ink border-t pt-1.5" : "border-rule"}`}
    >
      <span>{k}</span>
      <span className={`font-serif tabular-nums ${sum ? "double text-xl" : "text-[16px]"}`}>{v}</span>
    </div>
  );
}

function Names({ title, list, cur }: { title: string; list: Summary["clients"]; cur: string }) {
  const rest = list.length - 6;
  return (
    <section aria-label={title}>
      <h2 className="mb-2 border-ink border-b pb-1.5 font-serif text-lg">{title}</h2>
      <ul>
        {list.slice(0, 6).map((n) => (
          <li key={n.name} className="flex h-[30px] items-center justify-between gap-4 border-rule border-b">
            <span className="truncate">{n.name || "Without a category"}</span>
            <span className="font-serif text-[15px] tabular-nums">{money(n.amount, cur)}</span>
          </li>
        ))}
      </ul>
      {rest > 0 && <p className="mt-1.5 text-muted text-sm">and {rest} more in the CSV</p>}
    </section>
  );
}
