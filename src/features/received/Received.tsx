// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ArrowLeft, FileInput, FolderOpen, Mail, PenLine, ReceiptText, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { Book, type Column } from "@/components/ui/Book";
import { Blank, Bones, Button, Failed, Scroll } from "@/components/ui/basics";
import { Pages, useFit } from "@/components/ui/Pages";
import { addFiles } from "@/features/files/files";
import { byText, Head, matches } from "@/features/lists/kit";
import { Checks } from "@/features/page/Inspector";
import { act, remove, useBoot, useReceived } from "@/lib/data";
import { short } from "@/lib/dates";
import { money, num } from "@/lib/format";
import { api, type EInvoice, type EParty, message, type Received as R, type View } from "@/lib/ipc";
import { country, label, UNITS } from "@/lib/options";
import { useApp } from "@/lib/store";

export const receive = () => addFiles();

const amount = (v: string | null | undefined, cur: string | null) =>
  v && /^-?\d+(\.\d+)?$/.test(v) ? money(v, cur ?? "") : (v ?? "–");
const date = (v: string | null | undefined) => (v ? short(v) : "–");

export function Received({ id }: { id?: string }) {
  const q = useReceived();
  const go = useApp((s) => s.go);
  const [find, setFind] = useState("");
  if (q.isPending) return <Bones />;
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  const chosen = q.data.find((r) => r.received.id === id);
  if (chosen) return <Reading key={chosen.received.id} r={chosen} />;
  const rows = q.data.filter((r) =>
    matches(
      find,
      r.received.fileName,
      r.received.invoice.seller?.name ?? "",
      r.received.invoice.number ?? "",
    ),
  );
  const cols: Column<R>[] = [
    {
      key: "from",
      title: "From",
      width: "minmax(180px,1.3fr)",
      cell: (r) => r.received.invoice.seller?.name ?? "Unknown",
      sort: (a, b) => byText(a.received.invoice.seller?.name ?? "", b.received.invoice.seller?.name ?? ""),
    },
    {
      key: "no",
      title: "Number",
      width: "minmax(100px,.7fr)",
      cell: (r) => r.received.invoice.number ?? "–",
    },
    {
      key: "date",
      title: "Date",
      width: "100px",
      cell: (r) => date(r.received.invoice.issueDate),
      sort: (a, b) => (a.received.invoice.issueDate ?? "").localeCompare(b.received.invoice.issueDate ?? ""),
    },
    {
      key: "due",
      title: "Due",
      width: "100px",
      minor: true,
      cell: (r) => date(r.received.invoice.dueDate),
      sort: (a, b) => (a.received.invoice.dueDate ?? "").localeCompare(b.received.invoice.dueDate ?? ""),
    },
    {
      key: "check",
      title: "Check",
      width: "120px",
      cell: (r) =>
        r.report.errors ? (
          <span className="text-ox">
            {r.report.errors} problem{r.report.errors > 1 && "s"}
          </span>
        ) : (
          "No problems"
        ),
      sort: (a, b) => a.report.errors - b.report.errors,
    },
    {
      key: "booked",
      title: "Booked",
      width: "80px",
      minor: true,
      cell: (r) => (r.received.expenseId ? "Yes" : <span className="text-muted">No</span>),
    },
    {
      key: "due2",
      title: "Amount",
      width: "116px",
      right: true,
      cell: (r) =>
        amount(
          r.received.invoice.totals?.due ?? r.received.invoice.totals?.gross,
          r.received.invoice.currency,
        ),
    },
  ];
  const choose = (
    <Button
      look="seal"
      icon={FileInput}
      hint="XML, or PDF with e-invoice data"
      keys="Ctrl+O"
      onClick={() => void addFiles()}
    >
      Add files
    </Button>
  );
  return (
    <div className="flex h-full flex-col">
      <Head title="Received" find={find} setFind={setFind}>
        {choose}
      </Head>
      <div className="min-h-0 grow border-rule border-t">
        <Book
          name="Received"
          rows={rows}
          columns={cols}
          id={(r) => r.received.id}
          label={(r) => `${r.received.invoice.seller?.name}, ${r.received.invoice.number}`}
          onOpen={(r) => go({ screen: "received", id: r.received.id })}
          acts={(r) => [
            {
              label: "Open",
              icon: FolderOpen,
              keys: "Enter",
              run: () => go({ screen: "received", id: r.received.id }),
            },
            "line",
            {
              label: "Delete",
              icon: Trash2,
              keys: "Del",
              run: () => void remove(r.received.id, "E-invoice"),
            },
          ]}
          onDelete={(r) => void remove(r.received.id, "E-invoice")}
          start={{ key: "date", down: true }}
          empty={
            find ? (
              <Blank title="Nothing matches" action={<Button onClick={() => setFind("")}>Show all</Button>}>
                No e-invoices contain “{find}”.
              </Blank>
            ) : (
              <Blank title="Open the e-invoices you are sent" action={choose}>
                Drop an XRechnung, ZUGFeRD or Factur-X file on this window. You see it as a readable page,
                with every problem explained, and can book it as an expense. Was one of your own sent back?
                Drop it here too, and write it properly from the same data.
              </Blank>
            )
          }
        />
      </div>
    </div>
  );
}

function Reading({ r }: { r: R }) {
  const { received, report } = r;
  const { goBack, open, warn, go, say } = useApp();
  const [mode, setMode] = useState<"page" | "pdf" | "xml">("page");
  const [pdf, setPdf] = useState<View | null>(null);
  const [xml, setXml] = useState("");
  const me = useBoot().data?.profile.seller;
  const them = received.invoice.seller;
  const same = (a: string | null | undefined, b: string | undefined) =>
    !!a && !!b && a.replace(/\W/g, "").toLowerCase() === b.replace(/\W/g, "").toLowerCase();
  const mine = same(them?.vatId, me?.vatId) || same(them?.taxId, me?.taxNumber) || same(them?.name, me?.name);
  const again = () =>
    act(
      () => api.rewriteReceived(received.id),
      (result) => {
        go({ screen: "invoices", id: result.id });
        open({ kind: "rewritten", result, number: received.invoice.number ?? "" });
      },
    );
  const { ref, scale } = useFit(1.2, 72);
  useEffect(() => {
    const fail = (e: unknown) => {
      warn(message(e));
      setMode("page");
    };
    if (mode === "pdf" && !pdf) api.receivedPdf(received.id).then(setPdf, fail);
    if (mode === "xml" && !xml) api.receivedXml(received.id).then(setXml, fail);
  }, [mode, pdf, xml, received.id, warn]);
  const modes = [["page", "Page"], ...(received.isPdf ? [["pdf", "Their PDF"]] : []), ["xml", "XML"]] as [
    "page" | "pdf" | "xml",
    string,
  ][];
  return (
    <div className="flex h-full flex-col">
      <header className="flex h-[46px] shrink-0 items-center gap-2 border-rule border-b bg-ledger pr-3 pl-2">
        <Button look="quiet" icon={ArrowLeft} onClick={goBack} hint="Back to the list" keys="Esc" />
        <h1 className="truncate font-serif text-lg">{received.invoice.seller?.name ?? received.fileName}</h1>
        <span className="truncate text-muted text-sm">{received.fileName}</span>
        <div className="ml-auto flex shrink-0 gap-1.5">
          {modes.map(([k, l]) => (
            <Button key={k} look="quiet" aria-pressed={mode === k} onClick={() => setMode(k)}>
              {l}
            </Button>
          ))}
          {report.errors > 0 && !mine && (
            <Button
              icon={Mail}
              onClick={() =>
                void act(
                  () => api.receivedMail(received.id),
                  (mail) => open({ kind: "mail", id: received.id, level: 0, mail, received: true }),
                )
              }
            >
              Tell the sender
            </Button>
          )}
          {mine ? (
            <Button look="seal" icon={PenLine} onClick={() => void again()}>
              Write it properly
            </Button>
          ) : received.expenseId ? (
            <Button
              icon={ReceiptText}
              onClick={() => {
                go({ screen: "expenses" });
                open({ kind: "expense", id: received.expenseId });
              }}
            >
              Show expense
            </Button>
          ) : (
            <Button
              look="seal"
              icon={ReceiptText}
              onClick={() => open({ kind: "expense", id: "", from: received.id })}
            >
              Book as expense
            </Button>
          )}
        </div>
      </header>
      <div className="flex min-h-0 grow">
        <Scroll ref={ref} label="The e-invoice" className="min-w-0 grow bg-desk py-8">
          {mode === "xml" ? (
            <div className="mx-8">
              <div className="mb-3 flex justify-end">
                <Button
                  onClick={() =>
                    void act(
                      () => api.saveFile(received.xml),
                      (to) => to && say(`Saved as ${to}`),
                    )
                  }
                >
                  Save XML
                </Button>
              </div>
              <pre
                data-copy
                className="select-text whitespace-pre-wrap break-all bg-sheet p-5 font-mono text-[12px] leading-[17px]"
              >
                {xml}
              </pre>
            </div>
          ) : mode === "pdf" ? (
            pdf && <Pages view={pdf} scale={scale} />
          ) : (
            <div style={{ zoom: scale }} className="mx-auto w-[794px]">
              <Readable e={received.invoice} />
            </div>
          )}
        </Scroll>
        <aside
          className="w-[320px] shrink-0 overflow-y-auto border-rule border-l bg-ledger"
          aria-label="Checks"
        >
          <Checks report={report} received />
        </aside>
      </div>
    </div>
  );
}

const TYPES: Record<string, string> = {
  "380": "Invoice",
  "381": "Credit note",
  "384": "Corrected invoice",
  "386": "Deposit invoice",
  "326": "Partial invoice",
  "389": "Self-billed invoice",
};

/** Data of an e-invoice as a page. Fields show exactly what the file says. */
function Readable({ e }: { e: EInvoice }) {
  const cur = e.currency;
  const t = e.totals;
  const facts: [string, ReactNode][] = [
    ["Number", e.number],
    ["Date", e.issueDate && short(e.issueDate)],
    ["Due", e.dueDate && short(e.dueDate)],
    ["Supplied on", e.delivery?.date && short(e.delivery.date)],
    ["Period", e.period?.start && `${short(e.period.start)} – ${short(e.period.end ?? "")}`],
    ["Your reference", e.buyerReference],
    ["Order", e.orderReference],
    ["Contract", e.contractReference],
    ["Corrects", e.preceding.map((p) => p.number).join(", ")],
  ];
  return (
    <article
      className="paper"
      data-template="plain"
      style={{ "--accent": "#241e1a" } as React.CSSProperties}
      aria-label="E-invoice as a page"
      data-copy
    >
      <div className="flex justify-between gap-8">
        <Who p={e.seller} title="From" />
        <Who p={e.buyer} title="To" />
        <dl className="grid w-[210px] shrink-0 grid-cols-[auto_1fr] content-start gap-x-3">
          {facts
            .filter((f) => f[1])
            .map(([k, v]) => (
              <div key={k} className="contents">
                <dt className="label">{k}</dt>
                <dd className="break-words text-right">{v}</dd>
              </div>
            ))}
        </dl>
      </div>
      <h2 className="mt-9 mb-4 text-[24px] leading-[30px]" style={{ fontFamily: "var(--font-display)" }}>
        {TYPES[e.typeCode ?? ""] ?? `Document type ${e.typeCode ?? "missing"}`}
      </h2>
      {e.notes.map((n) => (
        <p key={n.text} className="mb-3 whitespace-pre-line">
          {n.text}
        </p>
      ))}
      <table className="w-full border-collapse [&_td]:py-[6px] [&_td]:align-top [&_th]:pb-1 [&_th]:font-normal">
        <thead className="label border-b text-left" style={{ borderColor: "var(--p-ink)" }}>
          <tr>
            <th>Description</th>
            <th className="text-right">Quantity</th>
            <th className="text-right">Price</th>
            <th className="text-right">VAT</th>
            <th className="text-right">Amount</th>
          </tr>
        </thead>
        <tbody>
          {e.lines.map((l, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: files may repeat line numbers
            <tr key={i} className="border-b" style={{ borderColor: "var(--p-hair)" }}>
              <td className="max-w-[280px] pr-3">
                {l.name ?? "–"}
                {l.description && (
                  <span className="block text-[12px]" style={{ color: "var(--p-muted)" }}>
                    {l.description}
                  </span>
                )}
              </td>
              <td className="text-right">
                {l.quantity && /^-?[\d.]+$/.test(l.quantity) ? num(l.quantity, 0) : l.quantity}{" "}
                {label(UNITS, l.unit ?? "").toLowerCase()}
              </td>
              <td className="text-right">{l.price && /^-?[\d.]+$/.test(l.price) ? num(l.price) : l.price}</td>
              <td className="text-right">
                {l.rate && /^[\d.]+$/.test(l.rate) ? `${num(l.rate, 0)} %` : l.category}
              </td>
              <td className="text-right">{l.net && /^-?[\d.]+$/.test(l.net) ? num(l.net) : l.net}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <dl className="mt-4 ml-auto grid w-[320px] grid-cols-[1fr_auto] gap-y-1">
        <dt className="label">Total without VAT</dt>
        <dd className="text-right">{amount(t?.net, cur)}</dd>
        {e.breakdown.map((b, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: files may repeat a rate
          <div key={i} className="contents">
            <dt className="label">
              VAT {b.rate && /^[\d.]+$/.test(b.rate) ? `${num(b.rate, 0)} %` : b.category} on{" "}
              {amount(b.taxable, "")}
              {b.reason && <span className="block">{b.reason}</span>}
            </dt>
            <dd className="text-right">{amount(b.tax, cur)}</dd>
          </div>
        ))}
        <dt className="label">Total</dt>
        <dd className="text-right">{amount(t?.gross, cur)}</dd>
        {t?.prepaid && (
          <>
            <dt className="label">Already paid</dt>
            <dd className="text-right">{amount(t.prepaid, cur)}</dd>
          </>
        )}
        <dt className="mt-1 border-t pt-2 text-[16px]" style={{ borderColor: "var(--p-ink)" }}>
          Amount due
        </dt>
        <dd className="mt-1 border-t pt-2 text-right text-[18px]" style={{ borderColor: "var(--p-ink)" }}>
          <span className="double">{amount(t?.due, cur)}</span>
        </dd>
      </dl>
      {(e.terms || e.payments.some((p) => p.iban)) && (
        <div className="mt-8 border-t pt-3" style={{ borderColor: "var(--p-hair)" }}>
          {e.terms && <p className="mb-2 whitespace-pre-line">{e.terms}</p>}
          {e.payments.map((p, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: no identity in the file
            <p key={i}>
              {p.accountName && `${p.accountName}, `}
              {p.iban && `IBAN ${p.iban.replace(/(.{4})(?=.)/g, "$1 ")}`}
              {p.bic && `, BIC ${p.bic}`}
            </p>
          ))}
        </div>
      )}
      {e.attachments.length > 0 && (
        <p className="mt-4" style={{ color: "var(--p-muted)" }}>
          Attachments named in the file: {e.attachments.map((a) => a.filename ?? a.url ?? a.id).join(", ")}
        </p>
      )}
    </article>
  );
}

function Who({ p, title }: { p: EParty | null; title: string }) {
  const a = p?.address;
  return (
    <div className="min-w-0 grow">
      <p className="label">{title}</p>
      <p className="font-bold">{p?.name ?? "Missing"}</p>
      {[
        a?.line1,
        a?.line2,
        a?.line3,
        `${a?.postcode ?? ""} ${a?.city ?? ""}`.trim(),
        a?.country && country(a.country),
      ]
        .filter(Boolean)
        .map((l) => (
          <p key={l}>{l}</p>
        ))}
      {p?.vatId && <p style={{ color: "var(--p-muted)" }}>VAT ID {p.vatId}</p>}
    </div>
  );
}
