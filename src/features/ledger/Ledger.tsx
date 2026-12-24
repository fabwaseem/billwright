// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Copy, FileMinus2, FilePlus2, FolderOpen, Mail, Trash2, Wallet } from "lucide-react";
import { useMemo, useState } from "react";
import { Book, type Column } from "@/components/ui/Book";
import { Blank, Bones, Button, Failed } from "@/components/ui/basics";
import type { Act } from "@/components/ui/overlay";
import { byText, Filters, Head, matches } from "@/features/lists/kit";
import { StatusText } from "@/features/page/Inspector";
import { act, useBoot, useLedger, view } from "@/lib/data";
import { short } from "@/lib/dates";
import { compare, isZero, money, num, sum } from "@/lib/format";
import { api, message, type Row } from "@/lib/ipc";
import { KINDS } from "@/lib/options";
import { useApp } from "@/lib/store";

const ORDER = ["draft", "overdue", "open", "sent", "accepted", "paid", "settled", "credited", "declined"];

const INVOICE: Column<Row>[] = [
  {
    key: "number",
    title: "Number",
    width: "128px",
    cell: (r) =>
      r.number || (
        <span className="text-muted italic">{r.kind === "creditNote" ? "Draft credit note" : "Draft"}</span>
      ),
    sort: (a, b) => byText(a.number || "\uffff", b.number || "\uffff"),
  },
  {
    key: "client",
    title: "Client",
    width: "minmax(150px,1.2fr)",
    cell: (r) => r.client || <span className="text-muted">No client yet</span>,
    sort: (a, b) => byText(a.client, b.client),
  },
  {
    key: "subject",
    title: "For",
    width: "minmax(110px,1fr)",
    minor: true,
    cell: (r) => (
      <span className="text-muted">
        {(r.kind === "creditNote" || r.kind === "deposit") && `${KINDS[r.kind]}: `}
        {r.subject}
      </span>
    ),
  },
  {
    key: "date",
    title: "Date",
    width: "96px",
    cell: (r) => short(r.issueDate),
    sort: (a, b) => a.issueDate.localeCompare(b.issueDate) || byText(a.number, b.number),
  },
  {
    key: "due",
    title: "Due",
    width: "96px",
    minor: true,
    cell: (r) => (r.dueDate ? short(r.dueDate) : ""),
    sort: (a, b) => a.dueDate.localeCompare(b.dueDate),
  },
  {
    key: "status",
    title: "Status",
    width: "156px",
    cell: (r) => <StatusText row={r} />,
    sort: (a, b) => ORDER.indexOf(a.status) - ORDER.indexOf(b.status),
  },
  {
    key: "open",
    title: "Open",
    width: "104px",
    right: true,
    minor: true,
    cell: (r) => (isZero(r.open) || r.status === "draft" ? "" : money(r.open, r.currency)),
    sort: (a, b) => compare(a.open, b.open),
  },
  {
    key: "gross",
    title: "Total",
    width: "112px",
    right: true,
    cell: (r) => money(r.kind === "creditNote" ? `-${r.gross}` : r.gross, r.currency),
    sort: (a, b) => compare(a.homeGross, b.homeGross),
  },
];
const QUOTE = INVOICE.filter((c) => c.key !== "open").map((c) =>
  c.key === "due" ? { ...c, title: "Valid until" } : c,
);

type Show = "all" | "draft" | "open" | "overdue" | "paid" | "sent" | "accepted" | "declined";
const PASS: Record<Show, (r: Row) => boolean> = {
  all: () => true,
  draft: (r) => r.status === "draft",
  open: (r) => r.status === "open" || r.status === "overdue",
  overdue: (r) => r.status === "overdue",
  paid: (r) => r.status === "paid" || r.status === "settled" || r.status === "credited",
  sent: (r) => r.status === "sent",
  accepted: (r) => r.status === "accepted",
  declined: (r) => r.status === "declined",
};

export function Ledger({ quotes }: { quotes: boolean }) {
  const q = useLedger();
  const boot = useBoot().data;
  const { go, say, open } = useApp();
  const name = quotes ? "Quotes" : "Invoices";
  const [find, setFind] = useState("");
  const [show, setShow] = useState<Show>(() => (view.get(`show:${name}`) as Show) || "all");
  const all = useMemo(() => (q.data ?? []).filter((r) => (r.kind === "quote") === quotes), [q.data, quotes]);
  const rows = useMemo(
    () =>
      all.filter(
        (r) => PASS[show]?.(r) && matches(find, r.number, r.client, r.subject, r.gross, short(r.issueDate)),
      ),
    [all, show, find],
  );
  const home = boot?.profile.currency ?? "EUR";
  const owed = all.filter((r) => PASS.open(r) && r.kind !== "creditNote");
  const other = owed.some((r) => r.currency !== home);
  const screen = quotes ? "quotes" : "invoices";
  const start = () =>
    void act(
      () => api.newDocument(quotes ? "quote" : "invoice", ""),
      (id) => go({ screen, id }),
    );

  const remove = (r: Row) => {
    if (r.status !== "draft" || r.number) {
      say(
        r.kind === "quote"
          ? "Numbered quotes stay. Mark it as declined instead."
          : "Issued documents cannot be deleted. Correct them with a credit note.",
      );
      return;
    }
    void act(
      () => api.deleteDraft(r.id),
      () => say("Draft deleted", { label: "Undo", run: () => void act(() => api.restoreDraft(r.id)) }),
    );
  };
  const acts = (r: Row): Act[] => [
    { label: "Open", icon: FolderOpen, keys: "Enter", run: () => go({ screen, id: r.id }) },
    {
      label: "Duplicate",
      icon: Copy,
      run: () =>
        void act(
          () => api.duplicate(r.id),
          (id) => go({ screen, id }),
        ),
    },
    ...(quotes
      ? []
      : ([
          {
            label: "Record payment",
            icon: Wallet,
            off: !PASS.open(r),
            run: () => open({ kind: "payment", id: r.id }),
          },
          {
            label: "Send a reminder",
            icon: Mail,
            off: r.status !== "overdue",
            run: () => {
              const level = Math.min(3, r.reminders + 1);
              void act(
                () => api.draftMail(r.id, level),
                (mail) => open({ kind: "mail", id: r.id, level, mail }),
              );
            },
          },
          {
            label: "Correct with a credit note",
            icon: FileMinus2,
            off: r.status === "draft" || r.status === "credited" || r.kind === "creditNote",
            run: () =>
              void act(
                () => api.creditNote(r.id),
                (id) => go({ screen, id }),
              ),
          },
        ] satisfies Act[])),
    "line",
    {
      label: "Delete draft",
      icon: Trash2,
      keys: "Del",
      off: r.status !== "draft" || r.number !== "",
      run: () => remove(r),
    },
  ];

  const count = (s: Show) => all.filter(PASS[s]).length;
  const options: { value: Show; label: string; count: number }[] = (
    quotes
      ? ([
          ["all", "All"],
          ["draft", "Drafts"],
          ["sent", "Sent"],
          ["accepted", "Accepted"],
          ["declined", "Declined"],
        ] as const)
      : ([
          ["all", "All"],
          ["draft", "Drafts"],
          ["open", "Open"],
          ["overdue", "Overdue"],
          ["paid", "Closed"],
        ] as const)
  ).map(([value, label]) => ({ value, label, count: count(value) }));

  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  return (
    <div className="flex h-full flex-col">
      <Head title={name} find={find} setFind={setFind}>
        <Button
          look="seal"
          icon={FilePlus2}
          keys={quotes ? "Ctrl+Shift+N" : "Ctrl+N"}
          hint={quotes ? "Start a quote" : "Start an invoice"}
          onClick={start}
        >
          {quotes ? "New quote" : "New invoice"}
        </Button>
      </Head>
      <Filters
        value={show}
        onChange={(v) => {
          setShow(v);
          view.set(`show:${name}`, v);
        }}
        options={options}
      />
      <div className="min-h-0 grow border-rule border-t">
        {q.isPending ? (
          <Bones />
        ) : (
          <Book
            name={name}
            rows={rows}
            columns={quotes ? QUOTE : INVOICE}
            id={(r) => r.id}
            label={(r) => `${r.number || "Draft"}, ${r.client}, ${money(r.gross, r.currency)}`}
            onOpen={(r) => go({ screen, id: r.id })}
            acts={acts}
            onDelete={remove}
            start={{ key: "date", down: true }}
            empty={
              find || show !== "all" ? (
                <Blank
                  title="Nothing matches"
                  action={
                    <Button
                      onClick={() => {
                        setFind("");
                        setShow("all");
                      }}
                    >
                      Show all
                    </Button>
                  }
                >
                  {find ? `No ${name.toLowerCase()} contain “${find}”.` : "There are none in this group."}
                </Blank>
              ) : (
                <Blank
                  title={quotes ? "No quotes yet" : "Your first invoice starts here"}
                  action={
                    <Button look="seal" icon={FilePlus2} onClick={start}>
                      {quotes ? "New quote" : "New invoice"}
                    </Button>
                  }
                >
                  {quotes
                    ? "Write a quote on the page. When the client agrees, turn it into an invoice or ask for a deposit first."
                    : "You write directly on the page. Billwright works out the VAT, gives it the next number when you issue it, and builds the e-invoice into the PDF."}
                </Blank>
              )
            }
          />
        )}
      </div>
      {!quotes && all.length > 0 && (
        <footer className="flex h-[40px] shrink-0 items-center gap-7 border-ink border-t px-[18px]">
          <span className="text-muted">{rows.length} shown</span>
          <span className="ml-auto text-muted">Clients owe you</span>
          <span className="double font-serif text-lg tabular-nums">
            {money(sum(owed.filter((r) => r.currency === home).map((r) => r.open)), home)}
          </span>
          {other && (
            <span className="font-serif text-muted tabular-nums">
              {[...new Set(owed.map((r) => r.currency))]
                .filter((c) => c !== home)
                .map((c) => `and ${num(sum(owed.filter((r) => r.currency === c).map((r) => r.open)))} ${c}`)
                .join(", ")}
            </span>
          )}
        </footer>
      )}
    </div>
  );
}
