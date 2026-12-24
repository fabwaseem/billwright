// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { FilePlus2, FolderInput, FolderOpen, Pause, Play, Plus, Trash2 } from "lucide-react";
import { useMemo, useState } from "react";
import { Book, type Column } from "@/components/ui/Book";
import { Blank, Bones, Button, Failed } from "@/components/ui/basics";
import type { Act } from "@/components/ui/overlay";
import { addFiles } from "@/features/files/files";
import {
  act,
  remove,
  useBoot,
  useClients,
  useExpenses,
  useItems,
  useLedger,
  useRecurring,
  useWaiting,
} from "@/lib/data";
import { short } from "@/lib/dates";
import { compare, isZero, money, num, sum } from "@/lib/format";
import { api, type Client, type Expense, type Item, message, type Recurring } from "@/lib/ipc";
import { country, label, UNITS } from "@/lib/options";
import { useApp } from "@/lib/store";
import { bringClients } from "./Bring";
import { byText, Filters, Head, matches } from "./kit";
import { Tray } from "./Tray";

const none = (what: string, find: string, clear: () => void) => (
  <Blank title="Nothing matches" action={<Button onClick={clear}>Show all</Button>}>
    No {what} contain “{find}”.
  </Blank>
);

type ClientRow = Client & { owed: { currency: string; amount: string }[]; billed: string; count: number };

export function Clients() {
  const q = useClients();
  const ledger = useLedger().data;
  const home = useBoot().data?.profile.currency ?? "EUR";
  const { open, go } = useApp();
  const [find, setFind] = useState("");
  const rows = useMemo(() => {
    const by = new Map<
      string,
      { owed: { currency: string; amount: string }[]; billed: string[]; count: number }
    >();
    for (const r of ledger ?? []) {
      if (r.kind === "quote" || r.status === "draft") continue;
      const e = by.get(r.clientId) ?? { owed: [], billed: [], count: 0 };
      e.billed.push(r.kind === "creditNote" ? `-${r.homeGross}` : r.homeGross);
      if (r.kind !== "creditNote" && !isZero(r.open)) {
        const same = e.owed.find((o) => o.currency === r.currency);
        if (same) same.amount = sum([same.amount, r.open]);
        else e.owed.push({ currency: r.currency, amount: r.open });
      }
      e.count++;
      by.set(r.clientId, e);
    }
    return (q.data ?? [])
      .filter((c) =>
        matches(find, c.party.name, c.party.contactName, c.party.address.city, c.party.email, c.party.vatId),
      )
      .map((c): ClientRow => {
        const e = by.get(c.id);
        return { ...c, owed: e?.owed ?? [], billed: sum(e?.billed ?? []), count: e?.count ?? 0 };
      });
  }, [q.data, ledger, find]);
  const cols: Column<ClientRow>[] = [
    {
      key: "name",
      title: "Name",
      width: "minmax(180px,1.4fr)",
      cell: (c) => c.party.name,
      sort: (a, b) => byText(a.party.name, b.party.name),
    },
    {
      key: "contact",
      title: "Contact",
      width: "minmax(120px,1fr)",
      minor: true,
      cell: (c) => c.party.contactName || <span className="text-muted">–</span>,
      sort: (a, b) => byText(a.party.contactName, b.party.contactName),
    },
    {
      key: "place",
      title: "Place",
      width: "minmax(130px,1fr)",
      cell: (c) => [c.party.address.city, country(c.party.address.country)].filter(Boolean).join(", "),
      sort: (a, b) => byText(a.party.address.city, b.party.address.city),
    },
    {
      key: "count",
      title: "Documents",
      width: "90px",
      right: true,
      minor: true,
      cell: (c) => c.count || "",
      sort: (a, b) => a.count - b.count,
    },
    {
      key: "owed",
      title: "Open",
      width: "110px",
      right: true,
      cell: (c) => c.owed.map((o) => money(o.amount, o.currency)).join(", "),
      sort: (a, b) => compare(a.owed[0]?.amount ?? "0", b.owed[0]?.amount ?? "0"),
    },
    {
      key: "billed",
      title: "Invoiced",
      width: "120px",
      right: true,
      cell: (c) => (c.count ? money(c.billed, home) : ""),
      sort: (a, b) => compare(a.billed, b.billed),
    },
  ];
  const invoice = (c: Client) =>
    void act(
      () => api.newDocument("invoice", c.id),
      (id) => go({ screen: "invoices", id }),
    );
  const acts = (c: ClientRow): Act[] => [
    { label: "Open", icon: FolderOpen, keys: "Enter", run: () => open({ kind: "client", id: c.id }) },
    { label: "New invoice", icon: FilePlus2, run: () => invoice(c) },
    {
      label: "New quote",
      icon: FilePlus2,
      run: () =>
        void act(
          () => api.newDocument("quote", c.id),
          (id) => go({ screen: "quotes", id }),
        ),
    },
    "line",
    { label: "Delete", icon: Trash2, keys: "Del", run: () => void remove(c.id, c.party.name) },
  ];
  const add = () => open({ kind: "client", id: "" });
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  return (
    <div className="flex h-full flex-col">
      <Head title="Clients" find={find} setFind={setFind}>
        <Button hint="CSV or vCard from another program" onClick={() => void bringClients()}>
          Bring clients
        </Button>
        <Button look="seal" icon={Plus} onClick={add}>
          New client
        </Button>
      </Head>
      <div className="min-h-0 grow border-rule border-t">
        {q.isPending ? (
          <Bones />
        ) : (
          <Book
            name="Clients"
            rows={rows}
            columns={cols}
            id={(c) => c.id}
            label={(c) => c.party.name}
            onOpen={(c) => open({ kind: "client", id: c.id })}
            acts={acts}
            onDelete={(c) => void remove(c.id, c.party.name)}
            start={{ key: "name", down: false }}
            empty={
              find ? (
                none("clients", find, () => setFind(""))
              ) : (
                <Blank
                  title="No clients yet"
                  action={
                    <Button look="seal" icon={Plus} onClick={add}>
                      New client
                    </Button>
                  }
                >
                  Each client remembers their language, currency, VAT treatment and the kind of e-invoice they
                  want.
                </Blank>
              )
            }
          />
        )}
      </div>
    </div>
  );
}

export function Items() {
  const q = useItems();
  const { open } = useApp();
  const [find, setFind] = useState("");
  const rows = (q.data ?? []).filter((i) => matches(find, i.name, i.description));
  const cols: Column<Item>[] = [
    {
      key: "name",
      title: "Name",
      width: "minmax(180px,1.2fr)",
      cell: (i) => i.name,
      sort: (a, b) => byText(a.name, b.name),
    },
    {
      key: "more",
      title: "Details",
      width: "minmax(140px,1.4fr)",
      minor: true,
      cell: (i) => <span className="text-muted">{i.description}</span>,
    },
    {
      key: "unit",
      title: "Per",
      width: "110px",
      cell: (i) => label(UNITS, i.unit),
      sort: (a, b) => byText(a.unit, b.unit),
    },
    {
      key: "vat",
      title: "VAT",
      width: "70px",
      right: true,
      cell: (i) => (i.vatExempt ? "–" : `${num(i.vatRate, 0)} %`),
      sort: (a, b) => compare(a.vatRate, b.vatRate),
    },
    {
      key: "price",
      title: "Unit price",
      width: "120px",
      right: true,
      cell: (i) => num(i.unitPrice),
      sort: (a, b) => compare(a.unitPrice, b.unitPrice),
    },
  ];
  const add = () => open({ kind: "item", id: "" });
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  return (
    <div className="flex h-full flex-col">
      <Head title="Items" find={find} setFind={setFind}>
        <Button look="seal" icon={Plus} onClick={add}>
          New item
        </Button>
      </Head>
      <div className="min-h-0 grow border-rule border-t">
        {q.isPending ? (
          <Bones />
        ) : (
          <Book
            name="Items"
            rows={rows}
            columns={cols}
            id={(i) => i.id}
            label={(i) => i.name}
            onOpen={(i) => open({ kind: "item", id: i.id })}
            acts={(i) => [
              { label: "Open", icon: FolderOpen, keys: "Enter", run: () => open({ kind: "item", id: i.id }) },
              "line",
              { label: "Delete", icon: Trash2, keys: "Del", run: () => void remove(i.id, i.name) },
            ]}
            onDelete={(i) => void remove(i.id, i.name)}
            start={{ key: "name", down: false }}
            empty={
              find ? (
                none("items", find, () => setFind(""))
              ) : (
                <Blank
                  title="No items yet"
                  action={
                    <Button look="seal" icon={Plus} onClick={add}>
                      New item
                    </Button>
                  }
                >
                  Keep what you sell often here. On an invoice, start typing its name and the price, unit and
                  VAT rate come with it.
                </Blank>
              )
            }
          />
        )}
      </div>
    </div>
  );
}

const EVERY = {
  week: "Weekly",
  month: "Monthly",
  quarter: "Quarterly",
  halfYear: "Twice a year",
  year: "Yearly",
} as const;

export function RecurringList() {
  const q = useRecurring();
  const { open, go } = useApp();
  const cols: Column<Recurring>[] = [
    {
      key: "name",
      title: "Name",
      width: "minmax(180px,1.2fr)",
      cell: (r) => r.name,
      sort: (a, b) => byText(a.name, b.name),
    },
    {
      key: "client",
      title: "Client",
      width: "minmax(150px,1fr)",
      cell: (r) => r.document.buyer.name,
      sort: (a, b) => byText(a.document.buyer.name, b.document.buyer.name),
    },
    { key: "every", title: "How often", width: "110px", cell: (r) => EVERY[r.every] },
    {
      key: "next",
      title: "Next draft",
      width: "120px",
      cell: (r) =>
        r.paused ? (
          <span className="text-muted">Paused</span>
        ) : r.next ? (
          short(r.next)
        ) : (
          <span className="text-muted">Ended</span>
        ),
      sort: (a, b) => a.next.localeCompare(b.next),
    },
    {
      key: "runs",
      title: "Made",
      width: "70px",
      right: true,
      cell: (r) => r.runs,
      sort: (a, b) => a.runs - b.runs,
    },
  ];
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  return (
    <div className="flex h-full flex-col">
      <Head title="Recurring">
        <span className="text-muted">Start another from the menu of any invoice</span>
      </Head>
      <div className="min-h-0 grow border-rule border-t">
        {q.isPending ? (
          <Bones />
        ) : (
          <Book
            name="Recurring"
            rows={q.data}
            columns={cols}
            id={(r) => r.id}
            label={(r) => r.name}
            onOpen={(plan) => open({ kind: "recurring", plan })}
            acts={(r) => [
              {
                label: "Open",
                icon: FolderOpen,
                keys: "Enter",
                run: () => open({ kind: "recurring", plan: r }),
              },
              {
                label: r.paused ? "Go on" : "Pause",
                icon: r.paused ? Play : Pause,
                run: () => void act(() => api.saveRecurring({ ...r, paused: !r.paused })),
              },
              "line",
              { label: "Delete", icon: Trash2, keys: "Del", run: () => void remove(r.id, r.name) },
            ]}
            onDelete={(r) => void remove(r.id, r.name)}
            start={{ key: "next", down: false }}
            empty={
              <Blank
                title="Nothing repeats yet"
                action={<Button onClick={() => go({ screen: "invoices" })}>Go to invoices</Button>}
              >
                Open an invoice you send again and again, then choose Repeat regularly from its menu. A fresh
                draft appears at the start of each period.
              </Blank>
            }
          />
        )}
      </div>
    </div>
  );
}

export function Expenses({ tab }: { tab?: string }) {
  const q = useExpenses();
  const waiting = useWaiting().data;
  const { open, go } = useApp();
  const tray = tab === "tray";
  const [find, setFind] = useState("");
  const rows = (q.data ?? []).filter((e) =>
    matches(find, e.supplier, e.reference, e.category, e.description, e.net, short(e.date)),
  );
  const cols: Column<Expense>[] = [
    {
      key: "date",
      title: "Date",
      width: "100px",
      cell: (e) => short(e.date),
      sort: (a, b) => a.date.localeCompare(b.date),
    },
    {
      key: "supplier",
      title: "Paid to",
      width: "minmax(170px,1.2fr)",
      cell: (e) => e.supplier,
      sort: (a, b) => byText(a.supplier, b.supplier),
    },
    {
      key: "what",
      title: "For",
      width: "minmax(130px,1.2fr)",
      minor: true,
      cell: (e) => <span className="text-muted">{e.description}</span>,
    },
    {
      key: "category",
      title: "Category",
      width: "minmax(110px,.8fr)",
      cell: (e) => e.category,
      sort: (a, b) => byText(a.category, b.category),
    },
    {
      key: "receipt",
      title: "Receipt",
      width: "72px",
      minor: true,
      cell: (e) => (e.receipt ? "Yes" : <span className="text-muted">No</span>),
      sort: (a, b) => a.receipt.length - b.receipt.length,
    },
    {
      key: "vat",
      title: "VAT",
      width: "92px",
      right: true,
      cell: (e) => num(e.vat),
      sort: (a, b) => compare(a.vat, b.vat),
    },
    {
      key: "total",
      title: "Total",
      width: "108px",
      right: true,
      cell: (e) => num(sum([e.net, e.vat])),
      sort: (a, b) => compare(sum([a.net, a.vat]), sum([b.net, b.vat])),
    },
  ];
  const add = () => open({ kind: "expense", id: "" });
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  return (
    <div className="flex h-full flex-col">
      <Head title="Expenses" find={tray ? undefined : find} setFind={tray ? undefined : setFind}>
        {tray && (
          <Button icon={FolderInput} onClick={() => void addFiles()}>
            Add files
          </Button>
        )}
        <Button look="seal" icon={Plus} onClick={add}>
          New expense
        </Button>
      </Head>
      <Filters
        value={tray ? "tray" : "booked"}
        onChange={(v) => go({ screen: "expenses", tab: v })}
        options={[
          { value: "booked", label: "Booked", count: q.data?.length },
          { value: "tray", label: "Receipts to book", count: waiting?.length },
        ]}
      />
      <div className="min-h-0 grow border-rule border-t">
        {tray ? (
          <Tray />
        ) : q.isPending ? (
          <Bones />
        ) : (
          <Book
            name="Expenses"
            rows={rows}
            columns={cols}
            id={(e) => e.id}
            label={(e) => `${e.supplier}, ${short(e.date)}`}
            onOpen={(e) => open({ kind: "expense", id: e.id })}
            acts={(e) => [
              {
                label: "Open",
                icon: FolderOpen,
                keys: "Enter",
                run: () => open({ kind: "expense", id: e.id }),
              },
              "line",
              { label: "Delete", icon: Trash2, keys: "Del", run: () => void remove(e.id, "Expense") },
            ]}
            onDelete={(e) => void remove(e.id, "Expense")}
            start={{ key: "date", down: true }}
            empty={
              find ? (
                none("expenses", find, () => setFind(""))
              ) : (
                <Blank
                  title="No expenses yet"
                  action={
                    <Button look="seal" icon={Plus} onClick={add}>
                      New expense
                    </Button>
                  }
                >
                  Record what you spend and attach the receipt. The VAT you paid is set against the VAT you
                  charged under Reports.
                </Blank>
              )
            }
          />
        )}
      </div>
      {!tray && rows.length > 0 && (
        <footer className="flex h-[40px] shrink-0 items-center border-ink border-t px-[18px]">
          <span className="text-muted">{rows.length} shown</span>
          <span className="mr-4 ml-auto text-muted">Together</span>
          <span className="double font-serif text-lg tabular-nums">
            {num(sum(rows.flatMap((e) => [e.net, e.vat])))}
          </span>
        </footer>
      )}
    </div>
  );
}
