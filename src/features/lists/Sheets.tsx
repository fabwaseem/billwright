// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Copy, FileUp, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button, Check, Field, Scroll } from "@/components/ui/basics";
import { Area, DateIn, Num, Text } from "@/components/ui/inputs";
import { Modal } from "@/components/ui/overlay";
import { Pages } from "@/components/ui/Pages";
import { Pick, Suggest } from "@/components/ui/pick";
import { SortedSheet } from "@/features/files/files";
import {
  act,
  reboot,
  remove,
  useBank,
  useBoot,
  useClients,
  useDocument,
  useExpenses,
  useItems,
  useReceived,
  useWaiting,
} from "@/lib/data";
import { short, today } from "@/lib/dates";
import { isZero, money, netOf, num, percentOf, sum } from "@/lib/format";
import {
  api,
  type Client,
  type Every,
  type Expense,
  type Full,
  fileUrl,
  type Handover,
  type Item,
  type Mail,
  type Method,
  message,
  type Purchase,
  type Recurring,
  type Rewritten,
  type View,
} from "@/lib/ipc";
import { CURRENCIES, FORMATS, KINDS, LANGS, METHODS, PURCHASES, TREATMENTS, UNITS } from "@/lib/options";
import { cmd, shown } from "@/lib/platform";
import { type Sheet, useApp } from "@/lib/store";
import { PeopleSheet } from "./Bring";
import { PartyForm } from "./Party";

const PARTY: Client["party"] = {
  name: "",
  address: { line1: "", line2: "", postcode: "", city: "", region: "", country: "" },
  vatId: "",
  taxNumber: "",
  registrationId: "",
  contactName: "",
  phone: "",
  email: "",
  endpointId: "",
  endpointScheme: "",
};

/** Whatever dialog is open. */
export function Sheets() {
  const sheet = useApp((s) => s.sheet);
  const open = useApp((s) => s.open);
  const close = () => open(null);
  if (!sheet) return null;
  switch (sheet.kind) {
    case "mail":
      return <MailSheet s={sheet} close={close} />;
    case "payment":
      return <PaymentSheet id={sheet.id} close={close} />;
    case "deposit":
      return <DepositSheet id={sheet.id} close={close} />;
    case "issue":
      return <IssueSheet id={sheet.id} close={close} />;
    case "client":
      return <ClientSheet s={sheet} close={close} />;
    case "item":
      return <ItemSheet id={sheet.id} close={close} />;
    case "expense":
      return <ExpenseSheet s={sheet} close={close} />;
    case "sorted":
      return <SortedSheet r={sheet.result} close={close} />;
    case "people":
      return <PeopleSheet list={sheet.list} close={close} />;
    case "handed":
      return <HandedSheet r={sheet.result} close={close} />;
    case "rewritten":
      return <RewrittenSheet r={sheet.result} number={sheet.number} close={close} />;
    case "recurring":
      return <RecurringSheet plan={sheet.plan} close={close} />;
    case "shortcuts":
      return <Shortcuts close={close} />;
    case "ask":
      return (
        <Modal
          title={sheet.title}
          onClose={close}
          footer={
            <>
              <Button onClick={close}>Cancel</Button>
              <Button
                look="seal"
                onClick={() => {
                  close();
                  sheet.run();
                }}
              >
                {sheet.yes}
              </Button>
            </>
          }
        >
          <p className="max-w-[56ch]">{sheet.text}</p>
        </Modal>
      );
  }
}

/** Save with Enter in a single-line field or Ctrl+Enter anywhere, one click at a time, errors kept in the dialog. */
function useSave(job: () => Promise<unknown>, done: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const run = async () => {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await job();
      done();
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  const latest = useRef(run);
  latest.current = run;
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || e.shiftKey || e.altKey) return;
      const t = e.target;
      const field = t instanceof HTMLInputElement && t.type !== "checkbox" && t.role !== "combobox";
      if (!cmd(e) && !field) return;
      e.preventDefault();
      // The field takes over what was typed first.
      setTimeout(() => void latest.current());
    };
    addEventListener("keydown", k, true);
    return () => removeEventListener("keydown", k, true);
  });
  return { busy, error, run };
}

function Foot({
  s,
  close,
  yes,
  left,
}: {
  s: ReturnType<typeof useSave>;
  close: () => void;
  yes: string;
  left?: React.ReactNode;
}) {
  return (
    <>
      {left}
      <span role="alert" className="mr-auto self-center text-ox">
        {s.error}
      </span>
      <Button onClick={close}>Cancel</Button>
      <Button look="seal" busy={s.busy} hint="Confirm" keys="Ctrl+Enter" onClick={() => void s.run()}>
        {yes}
      </Button>
    </>
  );
}

/** Nothing can be confirmed, by key or by click, before the saved document and its total are on screen. */
function IssueSheet({ id, close }: { id: string; close: () => void }) {
  const { open, warn } = useApp();
  const [at, setAt] = useState<{ full: Full; no: string } | null>(null);
  useEffect(() => {
    let here = true;
    const load = async () => {
      const full = await api.document(id);
      const { nextNumber } = await api.evaluate(full.document, full.format);
      if (here) setAt({ full, no: nextNumber });
    };
    load().catch((e) => {
      if (!here) return;
      open(null);
      warn(message(e));
    });
    return () => {
      here = false;
    };
  }, [id, open, warn]);
  return at && <IssueAsk id={id} full={at.full} no={at.no} close={close} />;
}

function IssueAsk({ id, full, no, close }: { id: string; full: Full; no: string; close: () => void }) {
  const { say, seal } = useApp();
  const s = useSave(async () => {
    const number = await api.issue(id);
    seal(id);
    await act(
      async () => {},
      () => say(`${number} is issued and locked`),
    );
    await reboot();
  }, close);
  const { row } = full;
  const later = full.document.issueDate > today();
  return (
    <Modal
      title={`Issue as ${no}`}
      onClose={close}
      footer={<Foot s={s} close={close} yes="Issue and lock" />}
    >
      <dl className="mb-4 grid grid-cols-[110px_1fr] gap-y-1">
        <dt className="text-muted">{KINDS[row.kind]} for</dt>
        <dd>{row.client}</dd>
        <dt className="text-muted">Date</dt>
        <dd>
          {short(full.document.issueDate)}
          {later && <span className="text-ochre"> (in the future)</span>}
        </dd>
        <dt className="text-muted">Total</dt>
        <dd>
          <span className="double font-serif text-lg tabular-nums">
            {money(full.totals.gross, row.currency)}
          </span>
        </dd>
      </dl>
      <p className="max-w-[54ch]">
        This cannot be undone. The number is used up, the page is locked, and any mistake is corrected with a
        credit note.
      </p>
    </Modal>
  );
}

function PaymentSheet({ id, close }: { id: string; close: () => void }) {
  const f = useDocument(id).data;
  const { say } = useApp();
  const [amount, setAmount] = useState<string | null>(null);
  const [date, setDate] = useState(today());
  const [method, setMethod] = useState<Method>("transfer");
  const [note, setNote] = useState("");
  const refund = f?.row.kind === "creditNote";
  const open = f?.row.open ?? "0";
  const value = amount ?? open;
  const s = useSave(async () => {
    const p = await api.addPayment({ id: "", documentId: id, date, amount: value, method, note });
    await act(
      async () => {},
      () =>
        say(refund ? "Refund recorded" : "Payment recorded", {
          label: "Undo",
          run: () => void act(() => api.removePayment(p.id)),
        }),
    );
  }, close);
  if (!f) return null;
  const terms = f.document;
  const cut = percentOf(f.row.gross, terms.skontoPercent);
  return (
    <Modal
      title={refund ? `Refund for ${f.row.number}` : `Payment for ${f.row.number}`}
      onClose={close}
      footer={<Foot s={s} close={close} yes="Record" />}
    >
      <p className="mb-4 text-muted">
        {f.row.client}. Open:{" "}
        <span className="font-serif text-[15px] text-ink tabular-nums">{money(open, f.row.currency)}</span>
      </p>
      <div className="grid grid-cols-2 gap-3">
        <Field label={`Amount in ${f.row.currency}`}>
          <Num autoFocus value={value} onChange={setAmount} />
        </Field>
        <Field label="Received on">
          <DateIn label="Received on" value={date} onChange={setDate} />
        </Field>
        <Field label="How" className="col-span-2" note={METHODS.find((m) => m.value === method)?.hint}>
          <Pick
            label="How"
            value={method}
            options={refund ? METHODS.slice(0, 4) : METHODS}
            onChange={setMethod}
          />
        </Field>
        <Field label="Note" className="col-span-2">
          <Text value={note} onChange={setNote} />
        </Field>
      </div>
      {!refund && terms.skontoDays > 0 && !isZero(terms.skontoPercent) && f.payments.length === 0 && (
        <p className="mt-3 text-muted text-sm">
          The terms allow {num(terms.skontoPercent, 0)} % off within {terms.skontoDays} days, which is{" "}
          {money(cut, f.row.currency)}. If the client took it, record that amount as an early payment discount
          after the payment.
        </p>
      )}
    </Modal>
  );
}

function DepositSheet({ id, close }: { id: string; close: () => void }) {
  const f = useDocument(id).data;
  const go = useApp((s) => s.go);
  const [by, setBy] = useState<"percent" | "net">("percent");
  const [value, setValue] = useState("30");
  const s = useSave(async () => {
    const n = await api.depositFromQuote(id, { by, value });
    await act(async () => {});
    go({ screen: "invoices", id: n });
  }, close);
  if (!f) return null;
  return (
    <Modal title="Deposit invoice" onClose={close} footer={<Foot s={s} close={close} yes="Make draft" />}>
      <p className="mb-4 text-muted">
        Quote {f.row.number} is {money(f.totals.net, f.row.currency)} without VAT. The deposit keeps the same
        mix of VAT rates and is deducted from the final invoice.
      </p>
      <div className="grid grid-cols-2 gap-3">
        <Field label={by === "percent" ? "Percent" : `Amount without VAT, ${f.row.currency}`}>
          <Num autoFocus value={value} min={by === "percent" ? 0 : 2} onChange={setValue} />
        </Field>
        <Field label="As">
          <Pick
            label="Deposit as"
            value={by}
            options={[
              { value: "percent", label: "Share of the quote" },
              { value: "net", label: "Fixed amount" },
            ]}
            onChange={setBy}
          />
        </Field>
      </div>
      {by === "percent" && (
        <p className="mt-3 text-muted">
          That is {money(percentOf(f.totals.net, value), f.row.currency)} without VAT.
        </p>
      )}
    </Modal>
  );
}

function MailSheet({
  s: { id, level, mail, received },
  close,
}: {
  s: Extract<Sheet, { kind: "mail" }>;
  close: () => void;
}) {
  const [m, setM] = useState<Mail>(mail);
  const french = useBoot().data?.profile.seller.address.country === "FR" && !received && level === 0;
  const say = useApp((s) => s.say);
  const s = useSave(async () => {
    if (received) await api.openReceivedMail(m);
    else await api.openMail(id, level, m);
    await act(async () => {});
  }, close);
  return (
    <Modal
      width={620}
      title={received ? "Tell the sender" : level === 0 ? "Send" : "Reminder"}
      onClose={close}
      footer={
        <Foot
          s={s}
          close={close}
          yes="Open in mail program"
          left={
            <Button
              look="quiet"
              icon={Copy}
              onClick={() => void navigator.clipboard.writeText(m.body).then(() => say("Text copied"))}
            >
              Copy text
            </Button>
          }
        />
      }
    >
      <div className="grid gap-3">
        <Field label="To">
          <Text type="email" value={m.to} onChange={(to) => setM({ ...m, to })} />
        </Field>
        <Field label="Subject">
          <Text value={m.subject} onChange={(subject) => setM({ ...m, subject })} />
        </Field>
        <Field label="Message">
          <Area value={m.body} onChange={(body) => setM({ ...m, body })} />
        </Field>
      </div>
      <p className="mt-3 text-muted">
        {received
          ? "Billwright sends nothing itself. Your mail program opens with this message."
          : "Billwright sends nothing itself. Your mail program opens with this message, and a folder opens with the file. Drag the file into the message."}
      </p>
      {french && (
        <p className="mt-2 text-ochre">
          In France, invoices between businesses are issued through a certified platform once the reform
          applies to you. Billwright makes the file and does not transmit it: give it to your platform.
        </p>
      )}
    </Modal>
  );
}

function ClientSheet({
  s: { id, name, pickFor },
  close,
}: {
  s: Extract<Sheet, { kind: "client" }>;
  close: () => void;
}) {
  const p = useBoot().data?.profile;
  const known = useClients().data?.find((c) => c.id === id);
  const { say } = useApp();
  const [c, setC] = useState<Client>(
    () =>
      known ?? {
        id: "",
        party: {
          ...PARTY,
          name: name ?? "",
          address: { ...PARTY.address, country: p?.seller.address.country ?? "" },
        },
        language: p?.language ?? "en",
        currency: p?.currency ?? "EUR",
        treatment: "domestic",
        format: p?.format ?? "hybrid",
        paymentDays: p?.paymentDays ?? 14,
        buyerReference: "",
        notes: "",
      },
  );
  const s = useSave(async () => {
    const saved = await api.saveClient(c);
    await act(
      async () => {},
      () => say(id ? "Client saved" : `${saved.party.name} added`),
    );
    pickFor?.(saved.id);
  }, close);
  return (
    <Modal
      width={640}
      title={id ? c.party.name || "Client" : "New client"}
      onClose={close}
      footer={
        <Foot
          s={s}
          close={close}
          yes="Save client"
          left={
            id && (
              <Button
                look="quiet"
                icon={Trash2}
                hint="Delete client"
                onClick={() => {
                  close();
                  void remove(id, c.party.name);
                }}
              />
            )
          }
        />
      }
    >
      <PartyForm value={c.party} onChange={(party) => setC({ ...c, party })} />
      <h3 className="mt-6 mb-2 border-rule border-t pt-4 font-serif text-lg">How you invoice them</h3>
      <div className="grid grid-cols-6 gap-3">
        <Field label="Language" className="col-span-2">
          <Pick
            label="Language"
            value={c.language}
            options={LANGS}
            onChange={(language) => setC({ ...c, language })}
          />
        </Field>
        <Field label="Currency" className="col-span-2">
          <Pick
            label="Currency"
            value={c.currency}
            options={CURRENCIES}
            onChange={(currency) => setC({ ...c, currency })}
          />
        </Field>
        <Field label="Days to pay" className="col-span-2">
          <Num
            value={String(c.paymentDays)}
            min={0}
            onChange={(v) => setC({ ...c, paymentDays: Math.min(365, Math.max(0, Math.trunc(Number(v)))) })}
          />
        </Field>
        <Field
          label="VAT treatment"
          className="col-span-3"
          note={TREATMENTS.find((t) => t.value === c.treatment)?.hint}
        >
          <Pick
            label="VAT treatment"
            value={c.treatment}
            options={TREATMENTS}
            onChange={(treatment) => setC({ ...c, treatment })}
          />
        </Field>
        <Field
          label="They receive"
          className="col-span-3"
          note={FORMATS.find((f) => f.value === c.format)?.hint}
        >
          <Pick
            label="They receive"
            value={c.format}
            options={FORMATS}
            onChange={(format) => setC({ ...c, format })}
          />
        </Field>
        <Field
          label="Their reference"
          className="col-span-3"
          note="Public clients in Germany give you a Leitweg-ID."
        >
          <Text value={c.buyerReference} onChange={(buyerReference) => setC({ ...c, buyerReference })} />
        </Field>
        <Field label="Your notes" className="col-span-3" note="Never printed.">
          <Area value={c.notes} onChange={(notes) => setC({ ...c, notes })} />
        </Field>
      </div>
    </Modal>
  );
}

function ItemSheet({ id, close }: { id: string; close: () => void }) {
  const p = useBoot().data?.profile;
  const known = useItems().data?.find((i) => i.id === id);
  const say = useApp((s) => s.say);
  const rates = p?.vatRates.length ? p.vatRates : ["0"];
  const [i, setI] = useState<Item>(
    () =>
      known ?? {
        id: "",
        name: "",
        description: "",
        unit: "HUR",
        unitPrice: "0",
        vatRate: rates[0] ?? "0",
        vatExempt: false,
      },
  );
  const s = useSave(async () => {
    await api.saveItem(i);
    await act(
      async () => {},
      () => say("Item saved"),
    );
  }, close);
  return (
    <Modal
      title={id ? "Item" : "New item"}
      onClose={close}
      footer={
        <Foot
          s={s}
          close={close}
          yes="Save item"
          left={
            id && (
              <Button
                look="quiet"
                icon={Trash2}
                hint="Delete item"
                onClick={() => {
                  close();
                  void remove(id, i.name);
                }}
              />
            )
          }
        />
      }
    >
      <div className="grid grid-cols-3 gap-3">
        <Field label="Name" className="col-span-3">
          <Text autoFocus value={i.name} onChange={(name) => setI({ ...i, name })} />
        </Field>
        <Field label="Details" className="col-span-3">
          <Area value={i.description} onChange={(description) => setI({ ...i, description })} />
        </Field>
        <Field label="Unit price">
          <Num value={i.unitPrice} onChange={(unitPrice) => setI({ ...i, unitPrice })} />
        </Field>
        <Field label="Per">
          <Pick label="Unit" value={i.unit} options={UNITS} onChange={(unit) => setI({ ...i, unit })} />
        </Field>
        <Field label="VAT">
          <Pick
            label="VAT rate"
            value={i.vatExempt ? "exempt" : i.vatRate}
            options={[...new Set([...rates, i.vatRate])]
              .map((r) => ({ value: r, label: `${num(r, 0)} %` }))
              .concat({ value: "exempt", label: "Exempt" })}
            onChange={(v) =>
              setI(v === "exempt" ? { ...i, vatExempt: true } : { ...i, vatExempt: false, vatRate: v })
            }
          />
        </Field>
      </div>
    </Modal>
  );
}

const CATEGORIES = [
  "Material",
  "Subcontractors",
  "Rent",
  "Office",
  "Software and fonts",
  "Travel",
  "Insurance",
  "Marketing",
  "Training",
  "Fees",
];

function ExpenseSheet({
  s: { id, from, receipt, line },
  close,
}: {
  s: Extract<Sheet, { kind: "expense" }>;
  close: () => void;
}) {
  const p = useBoot().data?.profile;
  const all = useExpenses().data ?? [];
  const known = all.find((e) => e.id === id);
  const src = useReceived().data?.find((r) => r.received.id === from)?.received;
  const paper = useWaiting().data?.find((w) => w.receipt.id === receipt)?.receipt;
  const moved = useBank().data?.rows.find((r) => r.line.id === line);
  const say = useApp((s) => s.say);
  const home = p?.currency ?? "EUR";
  const foreign = src && src.invoice.currency !== home;
  const [e, setE] = useState<Expense>(() => {
    if (known) return known;
    const blank = {
      id: "",
      reference: "",
      category: "",
      description: "",
      vatRate: p?.vatRates[0] ?? "0",
      receipt: "",
      receiptName: "",
      receivedId: "",
      purchase: "normal" as const,
    };
    if (paper) {
      const g = paper.guess;
      const last = all.find((e) => e.supplier === g.supplier);
      return {
        ...blank,
        date: g.date || today(),
        supplier: g.supplier,
        reference: g.reference,
        category: last?.category ?? "",
        purchase: last?.purchase ?? "normal",
        net: isZero(g.net) ? sum([g.gross, `-${g.vat}`]) : g.net,
        vatRate: g.vatRate,
        vat: g.vat,
        receipt: paper.file,
        receiptName: paper.fileName,
      };
    }
    if (moved) {
      const gross = moved.rest.replace("-", "");
      const net = netOf(gross, blank.vatRate);
      return {
        ...blank,
        date: moved.line.entry.date,
        supplier: moved.line.entry.name,
        description: moved.line.entry.purpose,
        net,
        vat: sum([gross, `-${net}`]),
      };
    }
    const x = src?.invoice;
    const plain = (v: string | null | undefined) => (v && /^-?\d+(\.\d+)?$/.test(v) ? sum([v]) : "0");
    return {
      id: "",
      date: x?.issueDate || today(),
      supplier: x?.seller?.name ?? "",
      reference: x?.number ?? "",
      category: "",
      description: x?.lines[0]?.name ?? "",
      net: foreign ? "0" : plain(x?.totals?.net),
      vatRate: x?.breakdown.length === 1 ? (x.breakdown[0]?.rate ?? "0") : (p?.vatRates[0] ?? "0"),
      vat: foreign ? "0" : plain(x?.totals?.tax),
      receipt: src?.isPdf ? src.file : "",
      receiptName: src?.isPdf ? src.fileName : "",
      receivedId: from ?? "",
      purchase: x?.breakdown.every((b) => b.category === "AE") && x.breakdown.length ? "euService" : "normal",
    };
  });
  const [shown, setShown] = useState<View | "picture" | null>(null);
  useEffect(() => {
    if (!e.receipt) return setShown(null);
    let live = true;
    api.viewFile(e.receipt).then(
      (v) => live && setShown(v ?? "picture"),
      (x) => live && useApp.getState().warn(message(x)),
    );
    return () => {
      live = false;
    };
  }, [e.receipt]);
  const gross = sum([sum([e.net]), sum([e.vat])]);
  const s = useSave(async () => {
    if (moved) await api.bookMovement(moved.line.id, { kind: "new", expense: e });
    else await api.saveExpense(e);
    await act(
      async () => {},
      () =>
        moved
          ? say("Booked with its movement", {
              label: "Undo",
              run: () => void act(() => api.unbook([moved.line.id])),
            })
          : say("Expense saved"),
    );
  }, close);
  const self = e.purchase !== "normal" && e.purchase !== "import";
  const suppliers = [...new Set(all.map((x) => x.supplier))];
  const categories = [...new Set([...all.map((x) => x.category), ...CATEGORIES])].filter(Boolean);
  return (
    <Modal
      width={880}
      title={id ? "Expense" : "New expense"}
      onClose={close}
      footer={
        <Foot
          s={s}
          close={close}
          yes="Save expense"
          left={
            id && (
              <Button
                look="quiet"
                icon={Trash2}
                hint="Delete expense"
                onClick={() => {
                  close();
                  void remove(id, "Expense");
                }}
              />
            )
          }
        />
      }
    >
      <div className="grid grid-cols-[1fr_360px] gap-6">
        <div className="grid h-fit grid-cols-2 gap-3">
          <Field label="Paid to" className="col-span-2">
            <Suggest
              label="Paid to"
              value={e.supplier}
              items={suppliers}
              text={(x) => x}
              onChange={(supplier) => setE({ ...e, supplier })}
              onPick={(supplier) => setE({ ...e, supplier })}
            />
          </Field>
          <Field label="Date">
            <DateIn label="Date" value={e.date} onChange={(date) => setE({ ...e, date })} />
          </Field>
          <Field label="Their number">
            <Text value={e.reference} onChange={(reference) => setE({ ...e, reference })} />
          </Field>
          <Field
            label={`Total paid, ${home}`}
            note={
              foreign
                ? `The invoice is in ${src.invoice.currency}. Enter what it cost you in ${home}.`
                : undefined
            }
          >
            <Num
              value={gross}
              onChange={(g) => {
                if (self) return setE({ ...e, net: g, vat: "0" });
                const net = netOf(g, e.vatRate);
                setE({ ...e, net, vat: sum([sum([g]), `-${net}`.replace("--", "")]) });
              }}
            />
          </Field>
          <Field
            label={self ? "VAT rate you owe, %" : "VAT rate %"}
            note={
              self
                ? `You owe ${num(percentOf(e.net, e.vatRate))} and usually take the same off again. Both go into the return.`
                : undefined
            }
          >
            <Num
              value={e.vatRate}
              min={0}
              onChange={(vatRate) => {
                if (self) return setE({ ...e, vatRate });
                const net = netOf(gross, vatRate);
                setE({
                  ...e,
                  vatRate,
                  net,
                  vat:
                    percentOf(net, vatRate) === sum([gross, `-${net}`])
                      ? percentOf(net, vatRate)
                      : sum([gross, `-${net}`]),
                });
              }}
            />
          </Field>
          <Field label="VAT is" className="col-span-2">
            <Pick
              label="VAT is"
              value={e.purchase}
              options={(Object.keys(PURCHASES) as Purchase[]).map((value) => ({
                value,
                label: PURCHASES[value],
              }))}
              onChange={(purchase) => {
                // Without VAT on the paper, all that was paid is net.
                const owed = purchase !== "normal" && purchase !== "import";
                const rate = owed && isZero(e.vatRate) ? (p?.vatRates[0] ?? "19") : e.vatRate;
                setE(
                  owed
                    ? { ...e, purchase, vatRate: rate, net: gross, vat: "0" }
                    : {
                        ...e,
                        purchase,
                        net: netOf(gross, rate),
                        vat: sum([gross, `-${netOf(gross, rate)}`]),
                      },
                );
              }}
            />
          </Field>
          {!self && (
            <>
              <Field label="Without VAT">
                <Num value={e.net} onChange={(net) => setE({ ...e, net, vat: percentOf(net, e.vatRate) })} />
              </Field>
              <Field label="VAT" note="Change it if the receipt says otherwise.">
                <Num value={e.vat} onChange={(vat) => setE({ ...e, vat })} />
              </Field>
            </>
          )}
          <Field label="Category" className="col-span-2">
            <Suggest
              label="Category"
              value={e.category}
              items={categories}
              text={(x) => x}
              onChange={(category) => setE({ ...e, category })}
              onPick={(category) => setE({ ...e, category })}
            />
          </Field>
          <Field label="What it was for" className="col-span-2">
            <Area value={e.description} onChange={(description) => setE({ ...e, description })} />
          </Field>
        </div>
        <div className="flex min-h-[380px] flex-col border-rule border-l pl-6">
          <div className="mb-2 flex items-center gap-2">
            <span className="mr-auto truncate text-muted text-sm" title={e.receiptName}>
              {e.receiptName || "No receipt yet"}
            </span>
            {e.receipt && (
              <Button
                look="quiet"
                onClick={() =>
                  void act(
                    () => api.saveFile(e.receipt),
                    (to) => to && say(`Saved as ${to}`),
                  )
                }
              >
                Save copy
              </Button>
            )}
            <Button
              icon={FileUp}
              onClick={() =>
                void act(
                  () => api.chooseReceipt(),
                  (r) => r && setE((x) => ({ ...x, receipt: r.file, receiptName: r.name })),
                )
              }
            >
              {e.receipt ? "Replace" : "Attach receipt"}
            </Button>
          </div>
          <Scroll label="Receipt" className="max-h-[430px] grow">
            {shown === "picture" ? (
              <img src={fileUrl(e.receipt)} alt="Receipt" className="w-full" />
            ) : shown ? (
              <Pages view={shown} scale={0.4} />
            ) : (
              <p className="pt-10 text-center text-muted">PDF, PNG or JPEG. It is copied into your books.</p>
            )}
          </Scroll>
        </div>
      </div>
    </Modal>
  );
}

const EVERY: { value: Every; label: string }[] = [
  { value: "week", label: "Every week" },
  { value: "month", label: "Every month" },
  { value: "quarter", label: "Every three months" },
  { value: "halfYear", label: "Every six months" },
  { value: "year", label: "Every year" },
];

function RecurringSheet({ plan, close }: { plan: Recurring; close: () => void }) {
  const [r, setR] = useState(plan);
  const say = useApp((s) => s.say);
  const s = useSave(async () => {
    await api.saveRecurring(r);
    const made = await api.runRecurring();
    await act(
      async () => {},
      () =>
        say(made ? `Saved, and ${made} draft${made > 1 ? "s" : ""} made for periods already begun` : "Saved"),
    );
  }, close);
  const first = r.document.lines;
  return (
    <Modal
      width={540}
      title={r.id ? "Recurring invoice" : "Repeat regularly"}
      onClose={close}
      footer={
        <Foot
          s={s}
          close={close}
          yes={r.id ? "Save" : "Start"}
          left={
            r.id && (
              <Button
                look="quiet"
                icon={Trash2}
                hint="Delete"
                onClick={() => {
                  close();
                  void remove(r.id, r.name);
                }}
              />
            )
          }
        />
      }
    >
      <div className="grid grid-cols-2 gap-3">
        <Field label="Name" className="col-span-2">
          <Text autoFocus value={r.name} onChange={(name) => setR({ ...r, name })} />
        </Field>
        <Field label="How often">
          <Pick
            label="How often"
            value={r.every}
            options={EVERY}
            disabled={r.runs > 0}
            onChange={(every) => setR({ ...r, every })}
          />
        </Field>
        <Field label="First period starts">
          {r.runs > 0 ? (
            <p className="flex h-[30px] items-center">{short(r.start)}</p>
          ) : (
            <DateIn label="First period starts" value={r.start} onChange={(start) => setR({ ...r, start })} />
          )}
        </Field>
        <Field label="Last draft no later than">
          <DateIn
            label="Last draft no later than"
            placeholder="No end"
            value={r.until}
            onChange={(until) => setR({ ...r, until })}
          />
        </Field>
        <div className="self-end">
          <Check checked={r.paused} onChange={(paused) => setR({ ...r, paused })}>
            Paused
          </Check>
        </div>
      </div>
      <div className="mt-4 border-rule border-t pt-3">
        <p className="text-muted">
          {r.document.buyer.name || "No client"}:{" "}
          {first
            .map((l) => l.name)
            .slice(0, 3)
            .join(", ")}
          {first.length > 3 && ` and ${first.length - 3} more`}
        </p>
        <p className="mt-2 text-muted">
          On the first day of each period a draft appears among your invoices. Nothing is issued or sent until
          you look at it.
        </p>
      </div>
    </Modal>
  );
}

export const KEYS: [string, [string, string][]][] = [
  [
    "Anywhere",
    [
      ["Search and commands", "Ctrl+K"],
      ["New invoice", "Ctrl+N"],
      ["New quote", "Ctrl+Shift+N"],
      ["Add files", "Ctrl+O"],
      ["Search this list", "Ctrl+F"],
      ["Go to a section", "Ctrl+1 to 9"],
      ["Settings", "Ctrl+,"],
      ["Back", "Esc"],
      ["These shortcuts", "F1"],
    ],
  ],
  [
    "On the page",
    [
      ["Next line, from the last price", "Enter"],
      ["Add a line below", "Ctrl+Enter"],
      ["Delete this line", "Ctrl+Backspace"],
      ["Move a line", "Alt+↑ ↓"],
      ["Change a date by a day", "↑ ↓"],
      ["Undo, redo", "Ctrl+Z, Ctrl+Y"],
      ["Proof or write", "Ctrl+P"],
      ["Side panel", "Ctrl+\\"],
      ["Issue", "Ctrl+Shift+Enter"],
    ],
  ],
  [
    "On an issued document",
    [
      ["Save the PDF", "Ctrl+S"],
      ["Send", "Ctrl+E"],
    ],
  ],
  [
    "In a list",
    [
      ["Move, open", "↑ ↓, Enter"],
      ["Delete a draft", "Del"],
    ],
  ],
];

function Shortcuts({ close }: { close: () => void }) {
  return (
    <Modal title="Keyboard shortcuts" width={700} onClose={close}>
      <div className="columns-2 gap-10">
        {KEYS.map(([title, keys]) => (
          <section key={title} className="mb-5 break-inside-avoid">
            <h3 className="mb-1 font-serif text-lg">{title}</h3>
            <dl>
              {keys.map(([what, key]) => (
                <div key={what} className="flex justify-between gap-4 border-rule border-b py-[5px]">
                  <dt>{what}</dt>
                  <dd className="shrink-0 text-muted">{shown(key)}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Modal>
  );
}

/** The folder is made: what is in it and where it lies. */
function HandedSheet({ r, close }: { r: Handover; close: () => void }) {
  const rows: [string, string][] = [
    ["Overview", "VAT return by box, with the documents behind it, and what is still open"],
    ["Invoices", `${r.invoices} issued in this period, as PDF and e-invoice`],
    ["Receipts", `${r.receipts} receipts and received e-invoices`],
    ["Bank", `${r.statements} statement${r.statements === 1 ? "" : "s"} as downloaded`],
    [
      "Lists",
      "Movements with their documents, invoices, payments and expenses as CSV, and a DATEV-style batch",
    ],
  ];
  return (
    <Modal
      title="The folder is ready"
      width={540}
      onClose={close}
      footer={
        <>
          <Button look="quiet" onClick={close}>
            Close
          </Button>
          <Button look="seal" onClick={() => void act(() => api.showHanded())}>
            Show the file
          </Button>
        </>
      }
    >
      <p data-copy className="break-all">
        {r.path}
      </p>
      <dl className="mt-4 border-ink border-t">
        {rows.map(([k, v]) => (
          <div key={k} className="grid grid-cols-[84px_1fr] gap-3 border-rule border-b py-1.5">
            <dt>{k}</dt>
            <dd className="text-muted">{v}</dd>
          </div>
        ))}
      </dl>
      <p className="mt-4 text-muted">
        Nothing was sent. Attach the file to an e-mail or upload it where your adviser asks for it.
      </p>
    </Modal>
  );
}

function RewrittenSheet({ r, number, close }: { r: Rewritten; number: string; close: () => void }) {
  return (
    <Modal
      title={number ? `A new draft from ${number}` : "A new draft from the file"}
      width={540}
      onClose={close}
      footer={
        <Button look="seal" onClick={close}>
          Look at the draft
        </Button>
      }
    >
      <p>
        The client, {r.lines} line{r.lines === 1 ? "" : "s"}, dates and references are carried over. Your own
        details come from your letterhead. Anything that still stands in the way is listed beside the page.
      </p>
      {r.look.length > 0 && (
        <>
          <h3 className="mt-4 mb-1 font-serif text-lg">Check these</h3>
          <ul className="border-ink border-t">
            {r.look.map((x) => (
              <li key={x} className="border-rule border-b py-1.5">
                {x}
              </li>
            ))}
          </ul>
        </>
      )}
      <p className="mt-4 text-muted">
        It gets the next number of your series when you issue it.
        {number && ` If ${number} was already booked, cancel it in the program that wrote it.`}
      </p>
    </Modal>
  );
}
