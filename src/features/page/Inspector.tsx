// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { AlertTriangle, CircleCheck, Info, OctagonAlert } from "lucide-react";
import type { ReactNode } from "react";
import { Button, Check, Field } from "@/components/ui/basics";
import { Num, Text } from "@/components/ui/inputs";
import { Pick } from "@/components/ui/pick";
import { act, useLedger } from "@/lib/data";
import { short, stamp } from "@/lib/dates";
import { money, num } from "@/lib/format";
import { type Area, api, type Finding, type Full, type Report, type Row } from "@/lib/ipc";
import {
  CURRENCIES,
  FORMATS,
  KINDS,
  LANGS,
  label,
  METHODS,
  STATUS,
  TEMPLATES,
  TREATMENTS,
} from "@/lib/options";
import { screenOf, useApp } from "@/lib/store";
import type { Draft } from "./useDraft";

export function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="border-rule border-b px-4 py-4 last:border-0">
      <h2 className="mb-2.5 font-serif text-lg">{title}</h2>
      {children}
    </section>
  );
}

export function Details({ draft }: { draft: Draft }) {
  const { doc, change } = draft;
  const treatment = TREATMENTS.find((t) => t.value === doc.treatment);
  const byAmount = Number(doc.discountPercent) === 0 && Number(doc.discountAmount) !== 0;
  return (
    <>
      <Part title="Paper">
        <div className="grid grid-cols-2 gap-3">
          <Field label="Design">
            <Pick
              label="Design"
              value={doc.template}
              options={TEMPLATES}
              onChange={(template) => change({ template })}
            />
          </Field>
          <Field label="Language">
            <Pick
              label="Language"
              value={doc.language}
              options={LANGS}
              onChange={(language) => change({ language })}
            />
          </Field>
        </div>
        {doc.kind !== "quote" && (
          <Field
            label="Client receives"
            className="mt-3"
            note={FORMATS.find((f) => f.value === draft.format)?.hint}
          >
            <Pick label="Client receives" value={draft.format} options={FORMATS} onChange={draft.setFormat} />
          </Field>
        )}
        {(doc.kind === "invoice" || doc.kind === "deposit") && (
          <div className="mt-2">
            <Check checked={doc.showEpc} onChange={(showEpc) => change({ showEpc })}>
              Payment QR code
              {!draft.ev?.epcProblem && (
                <span className="block text-muted text-sm">Printed once the invoice has its number</span>
              )}
              {doc.showEpc && draft.ev?.epcProblem && (
                <span className="block text-muted text-sm">{draft.ev.epcProblem}</span>
              )}
            </Check>
          </div>
        )}
      </Part>
      <Part title="VAT and currency">
        <Field label="VAT treatment" note={treatment?.hint}>
          <Pick
            label="VAT treatment"
            value={doc.treatment}
            options={TREATMENTS}
            onChange={(t) => change({ treatment: t, exemptionReason: "" })}
          />
        </Field>
        {draft.ev?.reason && (
          <Field label="Reason printed on the page" className="mt-3">
            <Text
              value={doc.exemptionReason}
              placeholder={draft.ev.reason}
              onChange={(exemptionReason) => change({ exemptionReason }, "reason")}
            />
          </Field>
        )}
        <div className="mt-3 grid grid-cols-2 gap-3">
          <Field label="Currency">
            <Pick
              label="Currency"
              value={doc.currency}
              options={CURRENCIES}
              onChange={(currency) => change({ currency, fxRate: currency === doc.homeCurrency ? "1" : "0" })}
            />
          </Field>
          {doc.currency !== doc.homeCurrency && (
            <Field
              label={`1 ${doc.currency} in ${doc.homeCurrency}`}
              error={Number(doc.fxRate) > 0 ? null : "Enter the rate"}
            >
              <Num value={doc.fxRate} min={2} onChange={(fxRate) => change({ fxRate }, "fx")} />
            </Field>
          )}
        </div>
      </Part>
      <Part title="Discounts">
        <div className="grid grid-cols-2 gap-3">
          <Field label="On the whole">
            <Num
              value={byAmount ? doc.discountAmount : doc.discountPercent}
              min={byAmount ? 2 : 0}
              onChange={(v) =>
                change(
                  byAmount ? { discountAmount: v } : { discountPercent: v, discountAmount: "0" },
                  "discount",
                )
              }
            />
          </Field>
          <Field label="As">
            <Pick
              label="Discount as"
              value={byAmount ? "amount" : "percent"}
              options={[
                { value: "percent", label: "Percent" },
                { value: "amount", label: "Amount" },
              ]}
              onChange={(v) =>
                change(
                  v === "amount"
                    ? {
                        discountAmount: doc.discountPercent === "0" ? "10" : doc.discountPercent,
                        discountPercent: "0",
                      }
                    : {
                        discountPercent: doc.discountAmount.length > 5 ? "5" : doc.discountAmount,
                        discountAmount: "0",
                      },
                )
              }
            />
          </Field>
          {doc.kind !== "creditNote" && (
            <>
              <Field label="Early payment %">
                <Num
                  value={doc.skontoPercent}
                  min={0}
                  onChange={(skontoPercent) => change({ skontoPercent }, "skonto")}
                />
              </Field>
              <Field label="Within days">
                <Num
                  value={String(doc.skontoDays)}
                  min={0}
                  onChange={(v) =>
                    change({ skontoDays: Math.min(365, Math.max(0, Math.trunc(Number(v)))) }, "skonto")
                  }
                />
              </Field>
            </>
          )}
        </div>
      </Part>
      <Part title="References">
        <div className="grid gap-3">
          <Field label="Order number">
            <Text
              value={doc.orderReference}
              onChange={(orderReference) => change({ orderReference }, "order")}
            />
          </Field>
          <Field label="Contract">
            <Text
              value={doc.contractReference}
              onChange={(contractReference) => change({ contractReference }, "contract")}
            />
          </Field>
          {doc.kind !== "quote" && (
            <Check
              checked={doc.periodStart !== "" || doc.periodEnd !== ""}
              onChange={(on) => {
                const day = doc.deliveryDate || doc.issueDate;
                change(
                  on
                    ? { periodStart: day, periodEnd: day, deliveryDate: "" }
                    : { periodStart: "", periodEnd: "", deliveryDate: doc.periodEnd || doc.issueDate },
                );
              }}
            >
              Supplied over a period
            </Check>
          )}
        </div>
      </Part>
    </>
  );
}

const ICON = { error: OctagonAlert, warning: AlertTriangle, info: Info } as const;

/** Findings in plain words. Never says "valid", only what was checked. */
export function Checks({
  report,
  onShow,
  received,
}: {
  report: Report;
  onShow?: (a: Area) => void;
  received?: boolean;
}) {
  const { findings, errors, warnings } = report;
  return (
    <div className="px-4 py-4" data-copy>
      {errors === 0 ? (
        <p className="flex gap-2.5">
          <CircleCheck size={17} strokeWidth={1.6} className="mt-px shrink-0 text-moss" aria-hidden />
          <span>
            No problems in the {report.rulesChecked} rules Billwright checks
            {warnings > 0 && `, ${warnings} thing${warnings > 1 ? "s" : ""} to look at`}.
          </span>
        </p>
      ) : (
        <p className="flex gap-2.5">
          <OctagonAlert size={17} strokeWidth={1.6} className="mt-px shrink-0 text-ox" aria-hidden />
          <span>
            {errors} problem{errors > 1 ? "s" : ""}{" "}
            {received ? "in this file" : "to fix before you can issue"}.
          </span>
        </p>
      )}
      <ul className="mt-3 border-rule border-t">
        {findings.map((f, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the same rule can fail twice
          <li key={i} className="border-rule border-b py-3">
            <One f={f} onShow={onShow} />
          </li>
        ))}
      </ul>
      <p className="mt-3 text-muted text-sm">
        Checked against {report.specification}. This is a check of the file's form, not tax advice and not a
        certificate.
      </p>
    </div>
  );
}

function One({ f, onShow }: { f: Finding; onShow?: (a: Area) => void }) {
  const Icon = ICON[f.severity];
  return (
    <div className="flex gap-2.5">
      <Icon
        size={15}
        strokeWidth={1.7}
        className={`mt-[3px] shrink-0 ${f.severity === "error" ? "text-ox" : f.severity === "warning" ? "text-ochre" : "text-muted"}`}
        aria-label={f.severity}
      />
      <div>
        <p>
          {f.line && !f.problem.startsWith("Line ") && `Line ${f.line}: `}
          {f.problem}
        </p>
        <p className="mt-0.5 text-muted">{f.fix}</p>
        <p className="mt-1 flex items-center gap-2 text-muted text-sm">
          {f.rule}
          {onShow && (
            <button
              type="button"
              className="text-ox underline underline-offset-2"
              onClick={() => onShow(f.area)}
            >
              {f.area === "seller" ? "Open Settings" : "Show me"}
            </button>
          )}
        </p>
      </div>
    </div>
  );
}

export function StatusText({ row }: { row: Row }) {
  const tone =
    row.status === "overdue"
      ? "text-ox"
      : row.status === "paid" || row.status === "accepted"
        ? "text-moss"
        : row.status === "draft"
          ? "text-muted italic"
          : "";
  const partly =
    (row.status === "open" || row.status === "overdue") &&
    row.kind !== "creditNote" &&
    row.open !== row.gross;
  return (
    <span className={tone}>
      {row.kind === "creditNote" && row.status === "open" ? "To refund" : STATUS[row.status]}
      {row.status === "overdue" && ` ${row.daysLate} d`}
      {partly && ", part paid"}
    </span>
  );
}

const LETTER = ["Sent", "Reminder", "Second reminder", "Final reminder"];

/** What happened to an issued document since. */
export function Story({ full }: { full: Full }) {
  const { row, payments, letters, related } = full;
  const { open, go, say } = useApp();
  const refund = row.kind === "creditNote";
  const quote = row.kind === "quote";
  return (
    <>
      <Part title={quote ? "Quote" : "Balance"}>
        <dl className="grid grid-cols-[1fr_auto] gap-y-1">
          <dt className="text-muted">Status</dt>
          <dd className="text-right">
            <StatusText row={row} />
          </dd>
          <dt className="text-muted">{quote ? "Valid until" : "Due"}</dt>
          <dd className="text-right">{row.dueDate ? short(row.dueDate) : "–"}</dd>
          <dt className="text-muted">Total</dt>
          <dd className="num font-serif text-[15px]">{money(row.gross, row.currency)}</dd>
          {payments.map((p) => (
            <div key={p.id} className="group contents">
              <dt className="text-muted">
                {short(p.date)},{" "}
                {p.method === "discount" || p.method === "writeOff"
                  ? label(METHODS, p.method).toLowerCase()
                  : refund
                    ? "refunded"
                    : label(METHODS, p.method).toLowerCase()}
                <button
                  type="button"
                  className="ml-2 text-ox text-sm underline underline-offset-2 opacity-0 focus-visible:opacity-100 group-hover:opacity-100"
                  onClick={() =>
                    void act(
                      () => api.removePayment(p.id),
                      () =>
                        say("Payment removed", {
                          label: "Undo",
                          run: () => void act(() => api.addPayment(p)),
                        }),
                    )
                  }
                >
                  Remove
                </button>
                {p.note && <span className="block text-sm">{p.note}</span>}
              </dt>
              <dd className="num font-serif text-[15px]">{`\u2212${num(p.amount)}`}</dd>
            </div>
          ))}
        </dl>
        {!quote && (
          <div className="mt-2 flex items-baseline justify-between border-ink border-t pt-2">
            <span>{refund ? "To refund" : "Still open"}</span>
            <span className="double font-serif text-lg tabular-nums">{money(row.open, row.currency)}</span>
          </div>
        )}
        {(row.status === "open" || row.status === "overdue") && (
          <Button className="mt-3 w-full" onClick={() => open({ kind: "payment", id: row.id })}>
            {refund ? "Record refund" : "Record payment"}
          </Button>
        )}
      </Part>
      {related.length > 0 && (
        <Part title="Belongs with">
          <ul>
            {related.map((r) => (
              <li key={r.id}>
                <button
                  type="button"
                  className="option -mx-2 w-[calc(100%+16px)] rounded-sm !px-2 text-left hover:bg-hover"
                  onClick={() => go({ screen: screenOf(r.kind), id: r.id })}
                >
                  <span className="grow">
                    {r.number || "Draft"}
                    <span className="block text-muted text-sm">
                      {KINDS[r.kind]}, <StatusText row={r} />
                    </span>
                  </span>
                  <span className="num font-serif">{money(r.gross, r.currency)}</span>
                </button>
              </li>
            ))}
          </ul>
        </Part>
      )}
      <Part title="History">
        <ul className="space-y-1">
          {full.issuedAt && (
            <li className="flex justify-between gap-2">
              Issued and locked <span className="text-muted">{stamp(full.issuedAt)}</span>
            </li>
          )}
          {letters.map((l) => (
            <li key={l.at + l.level} className="flex justify-between gap-2">
              {LETTER[l.level]} <span className="text-muted">{stamp(l.at)}</span>
            </li>
          ))}
          {!full.issuedAt && letters.length === 0 && <li className="text-muted">Nothing yet</li>}
        </ul>
        {letters.length > 0 && (
          <p className="mt-2 text-muted text-sm">Handed to your mail program at these times.</p>
        )}
        {full.bodySha && (
          <p className="mt-3 text-muted text-sm" data-copy>
            Content fingerprint
            <span className="block break-all font-mono text-[11px] leading-4">{full.bodySha}</span>
          </p>
        )}
      </Part>
    </>
  );
}

export const useRow = (id: string) => useLedger().data?.find((r) => r.id === id);
