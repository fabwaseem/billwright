// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ArrowDownToLine, CheckCheck, FolderInput, ReceiptText, Trash2, Undo2 } from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import { Book, type Column } from "@/components/ui/Book";
import { Blank, Bones, Button, Failed } from "@/components/ui/basics";
import type { Act } from "@/components/ui/overlay";
import { addFiles } from "@/features/files/files";
import { byText, Filters, Head, matches } from "@/features/lists/kit";
import { act, useBank } from "@/lib/data";
import { short } from "@/lib/dates";
import { compare, isZero, money, num } from "@/lib/format";
import { api, type BankRow, message, type StatementFile, type Suggestion } from "@/lib/ipc";
import { useApp } from "@/lib/store";
import { Explain } from "./Explain";

type Show = "open" | "booked" | "aside" | "statements";

/** In a few words, what a movement seems to be. */
export function brief(s: Suggestion): string {
  const a = s.action;
  switch (a.kind) {
    case "payments":
      return a.shares.map((x) => x.number).join(", ");
    case "recorded":
      return `${a.number}, payment recorded`;
    case "aside":
      return a.reason;
    case "again":
      return a.category || a.supplier;
    case "receipt":
      return `Receipt, ${a.supplier || "no name read"}`;
    case "received":
      return `E-invoice, ${a.supplier}`;
    case "expense":
      return `Expense, ${a.supplier}`;
  }
}

const undo = (ids: string[], text: string) =>
  useApp.getState().say(text, { label: "Undo", run: () => void act(() => api.unbook(ids)) });

export const book = (r: BankRow) =>
  act(
    () => api.bookMovement(r.line.id, { kind: "suggested" }),
    () => undo([r.line.id], `Booked: ${r.suggestion ? brief(r.suggestion) : r.line.entry.name}`),
  );

export function Bank({ tab, id }: { tab?: string; id?: string }) {
  const q = useBank();
  const { go, say } = useApp();
  const [find, setFind] = useState("");
  const [chosen, setChosen] = useState<string | null>(id ?? null);
  const show = (["booked", "aside", "statements"].includes(tab ?? "") ? tab : "open") as Show;
  const rows = q.data?.rows ?? [];
  const count = useMemo(() => {
    const n = { open: 0, booked: 0, aside: 0, sure: 0 };
    for (const r of rows) {
      n[r.state]++;
      if (r.state === "open" && r.suggestion?.sure) n.sure++;
    }
    return n;
  }, [rows]);
  const list = useMemo(
    () =>
      rows.filter(
        (r) =>
          r.state === show &&
          matches(
            find,
            r.line.entry.name,
            r.line.entry.purpose,
            r.line.entry.amount,
            num(r.line.entry.amount),
            r.line.parts.map((p) => p.label).join(" "),
            r.line.aside,
          ),
      ),
    [rows, show, find],
  );
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  const picked = list.find((r) => r.line.id === chosen) ?? null;
  const all = () =>
    void act(
      () => api.bookSure(),
      (ids) =>
        say(`${ids.length} movement${ids.length === 1 ? "" : "s"} booked`, {
          label: "Undo",
          run: () => void act(() => api.unbook(ids)),
        }),
    );
  const add = (seal: boolean) => (
    <Button
      look={seal ? "seal" : undefined}
      icon={FolderInput}
      hint="Statements, e-invoices and receipts, in any mix"
      keys="Ctrl+O"
      onClick={() => void addFiles()}
    >
      Add files
    </Button>
  );
  const cols: Column<BankRow>[] = [
    {
      key: "date",
      title: "Date",
      width: "92px",
      cell: (r) => short(r.line.entry.date),
      sort: (a, b) => a.line.entry.date.localeCompare(b.line.entry.date),
    },
    {
      key: "who",
      title: "Name",
      width: "minmax(150px,1fr)",
      cell: (r) => r.line.entry.name || <span className="text-muted">No name</span>,
      sort: (a, b) => byText(a.line.entry.name, b.line.entry.name),
    },
    {
      key: "why",
      title: "Purpose",
      width: "minmax(130px,1.1fr)",
      minor: true,
      cell: (r) => <span className="text-muted">{r.line.entry.purpose}</span>,
    },
    {
      key: "what",
      title: show === "open" ? "Looks like" : show === "booked" ? "Explained by" : "Reason",
      width: "minmax(150px,1fr)",
      cell: (r) =>
        r.state === "aside" ? (
          r.line.aside
        ) : r.state === "booked" ? (
          r.line.parts.map((p) => p.label).join(", ")
        ) : r.suggestion ? (
          <span className="flex items-center gap-2">
            <Mark sure={r.suggestion.sure} />
            <span className="truncate">{brief(r.suggestion)}</span>
          </span>
        ) : (
          <span className="text-muted">Unknown</span>
        ),
      sort: (a, b) =>
        Number(b.suggestion?.sure ?? 0) - Number(a.suggestion?.sure ?? 0) ||
        Number(!!b.suggestion) - Number(!!a.suggestion),
    },
    {
      key: "amount",
      title: "Amount",
      width: "112px",
      right: true,
      cell: (r) => <Signed row={r} />,
      sort: (a, b) => compare(a.line.entry.amount, b.line.entry.amount),
    },
  ];
  const acts = (r: BankRow): Act[] =>
    r.state === "open"
      ? [
          {
            label: r.suggestion ? `Book: ${brief(r.suggestion)}` : "Nothing suggested",
            off: !r.suggestion,
            keys: "Enter",
            icon: CheckCheck,
            run: () => void book(r),
          },
          {
            label: "New expense",
            icon: ReceiptText,
            off: !r.line.entry.amount.startsWith("-"),
            run: () => useApp.getState().open({ kind: "expense", id: "", line: r.line.id }),
          },
        ]
      : [{ label: "Undo", icon: Undo2, run: () => void act(() => api.unbook([r.line.id])) }];
  const nothing = rows.length === 0 && (q.data?.statements.length ?? 0) === 0;
  return (
    <div className="flex h-full flex-col">
      <Head title="Bank" find={nothing ? undefined : find} setFind={nothing ? undefined : setFind}>
        {!nothing && add(false)}
        {count.sure > 0 && (
          <Button look="seal" icon={CheckCheck} hint="Those that two facts agree on" onClick={all}>
            Book {count.sure} sure {count.sure === 1 ? "one" : "ones"}
          </Button>
        )}
      </Head>
      {!nothing && (
        <Filters
          value={show}
          onChange={(v) => {
            setChosen(null);
            go({ screen: "bank", tab: v });
          }}
          options={[
            { value: "open", label: "To explain", count: count.open },
            { value: "booked", label: "Explained", count: count.booked },
            { value: "aside", label: "Set aside", count: count.aside },
            { value: "statements", label: "Statements", count: q.data?.statements.length },
          ]}
        />
      )}
      <div className="flex min-h-0 grow border-rule border-t">
        {q.isPending ? (
          <div className="grow">
            <Bones />
          </div>
        ) : nothing ? (
          <Blank title="See who has paid" action={add(true)}>
            Download a statement from your bank as CAMT, MT940 or CSV and drop it on this window. Billwright
            finds the invoice, receipt or e-invoice behind each movement and tells you why. The file stays on
            this computer, and no bank login is needed.
          </Blank>
        ) : show === "statements" ? (
          <Statements list={q.data.statements} gaps={q.data.gaps} />
        ) : (
          <>
            <div className="min-w-0 grow">
              <Book
                key={show}
                name="Movements"
                rows={list}
                columns={cols}
                id={(r) => r.line.id}
                label={(r) =>
                  `${short(r.line.entry.date)}, ${r.line.entry.name}, ${num(r.line.entry.amount)}${
                    r.suggestion ? `, looks like ${brief(r.suggestion)}` : ""
                  }`
                }
                first={chosen}
                onPick={(r) => setChosen(r?.line.id ?? null)}
                onOpen={(r) => {
                  if (r.state === "open" && r.suggestion) void book(r);
                }}
                acts={acts}
                start={{ key: "date", down: true }}
                empty={
                  find ? (
                    <Blank
                      title="Nothing matches"
                      action={<Button onClick={() => setFind("")}>Show all</Button>}
                    >
                      No movements contain “{find}”.
                    </Blank>
                  ) : show === "open" ? (
                    <Blank
                      title="Every movement is explained"
                      action={<Button onClick={() => go({ screen: "month" })}>Go to month end</Button>}
                    >
                      Each one has its document or was set aside. The next step is the VAT return.
                    </Blank>
                  ) : (
                    <Blank title="Nothing here yet">
                      {show === "booked"
                        ? "Movements you book appear here with the document that explains them."
                        : "Movements that need no document, such as private withdrawals, appear here with the reason."}
                    </Blank>
                  )
                }
              />
            </div>
            <aside
              aria-label="The chosen movement"
              className="w-[336px] shrink-0 overflow-y-auto border-rule border-l max-[1080px]:w-[300px]"
            >
              {picked ? (
                <Explain key={picked.line.id + picked.state + picked.rest} r={picked} />
              ) : (
                <p className="px-6 pt-10 text-muted">
                  Choose a movement to see why it looks the way it does.
                  <span className="mt-3 block">
                    Arrow keys move through the list, and Enter books what is suggested.
                  </span>
                </p>
              )}
            </aside>
          </>
        )}
      </div>
    </div>
  );
}

/** Filled when two facts agree, open when it is a guess. The words say it too. */
export function Mark({ sure }: { sure: boolean }) {
  return (
    <svg width="9" height="9" className="shrink-0" role="img" aria-label={sure ? "Sure" : "A guess"}>
      <circle
        cx="4.5"
        cy="4.5"
        r="3.75"
        stroke="var(--moss)"
        strokeWidth="1.5"
        fill={sure ? "var(--moss)" : "none"}
      />
    </svg>
  );
}

function Signed({ row }: { row: BankRow }) {
  const a = row.line.entry.amount;
  return (
    <span className={a.startsWith("-") ? "" : "text-moss"}>
      {a.startsWith("-") ? "" : "+"}
      {num(a)}
    </span>
  );
}

function Statements({
  list,
  gaps,
}: {
  list: StatementFile[];
  gaps: { after: string; before: string; account: string }[];
}) {
  const { say } = useApp();
  const drop = (s: StatementFile) =>
    void act(
      () => api.removeStatement(s.id),
      (ids) =>
        say("Statement removed", { label: "Undo", run: () => void act(() => api.restoreRecords(ids)) }),
    );
  if (list.length === 0) return <Blank title="No statements">Add one with the button above.</Blank>;
  return (
    <div className="grow overflow-y-auto px-[18px] pt-5 pb-10">
      {gaps.map((g) => (
        <Notice key={g.after + g.account}>
          The balance after {short(g.after)} and the one before {short(g.before)} differ. A statement between
          them is missing.
        </Notice>
      ))}
      <ul className="max-w-[900px] border-ink border-t">
        {list.map((s) => (
          <li key={s.id} className="flex items-start gap-6 border-rule border-b py-3">
            <div className="min-w-0 grow">
              <p className="truncate" title={s.fileName}>
                {s.fileName}
              </p>
              <p className="text-muted text-sm">
                {s.format}
                {s.account && `, ${s.account}`}
                {s.from && `, ${short(s.from)} to ${short(s.to)}`}
              </p>
              <p className="mt-1 text-sm">
                {s.added} added{s.known > 0 && `, ${s.known} here already`}.{" "}
                {s.addsUp === true ? (
                  <span className="text-moss">Opening balance and movements give the closing balance.</span>
                ) : s.addsUp === false ? (
                  <span className="text-ox">
                    The movements do not add up to the closing balance. Download this statement again.
                  </span>
                ) : (
                  <span className="text-muted">The file names no balances to check against.</span>
                )}
              </p>
              {s.skipped.length > 0 && (
                <details className="mt-1 text-sm">
                  <summary className="text-ochre">{s.skipped.length} left out</summary>
                  <ul className="mt-1 text-muted">
                    {s.skipped.map((x) => (
                      <li key={x.place}>
                        {x.place}: {x.why}
                      </li>
                    ))}
                  </ul>
                </details>
              )}
            </div>
            {s.closing && !isZero(s.closing) && (
              <span className="shrink-0 text-right">
                <span className="block text-muted text-sm">Closing balance</span>
                <span className="font-serif text-lg tabular-nums">{money(s.closing, s.currency)}</span>
              </span>
            )}
            <Button
              look="quiet"
              icon={ArrowDownToLine}
              hint="Save the original file"
              aria-label={`Save ${s.fileName}`}
              onClick={() =>
                void act(
                  () => api.saveFile(s.file),
                  (to) => to && say(`Saved as ${to}`),
                )
              }
            />
            <Button
              look="quiet"
              icon={Trash2}
              hint="Remove this statement"
              aria-label={`Remove ${s.fileName}`}
              onClick={() => drop(s)}
            />
          </li>
        ))}
      </ul>
    </div>
  );
}

export function Notice({ children }: { children: ReactNode }) {
  return <p className="mb-4 max-w-[900px] border border-ochre px-3 py-2 text-ochre">{children}</p>;
}
