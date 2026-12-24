// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { GripVertical, Plus, X } from "lucide-react";
import {
  type CSSProperties,
  memo,
  type ReactNode,
  type RefObject,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Area, DateIn, Num, Text } from "@/components/ui/inputs";
import { Drop } from "@/components/ui/overlay";
import { Pick, Suggest } from "@/components/ui/pick";
import { useBoot, useClients, useItems, useWords } from "@/lib/data";
import { onPaper } from "@/lib/dates";
import { docMoney, docNum, isZero, num } from "@/lib/format";
import { type Doc, fileUrl, type Item, type Line, type Area as Part, type Profile } from "@/lib/ipc";
import { COUNTRIES, country, UNITS } from "@/lib/options";
import { cmd } from "@/lib/platform";
import { useApp } from "@/lib/store";
import type { Draft } from "./useDraft";

export const newLine = (rate: string): Line => ({
  id: crypto.randomUUID(),
  name: "",
  description: "",
  quantity: "1",
  unit: "HUR",
  unitPrice: "0",
  discountPercent: "0",
  vatRate: rate,
  vatExempt: false,
});

type Words = Record<string, string>;

/** The invoice itself. What you see is written on, not a form next to it. */
export function Sheet({ draft, flag }: { draft: Draft; flag: Part | null }) {
  const { doc, change, ev } = draft;
  const profile = useBoot().data?.profile;
  const w = useWords().data?.[doc.language];
  if (!w || !profile) return <div className="paper" />;
  const mark = (p: Part) => (flag === p ? "flag" : "");
  return (
    <article
      className="paper"
      data-template={doc.template}
      style={{ "--accent": profile.accent } as CSSProperties}
      aria-label="Invoice page"
      lang={doc.language}
    >
      <Letterhead profile={profile} template={doc.template} className={mark("seller")} />
      <div className="flex gap-[30px]">
        <div className={`w-[331px] shrink-0 ${mark("buyer")}`}>
          <Buyer draft={draft} profile={profile} />
        </div>
        <div className={`grow ${mark("delivery")}`}>
          <Facts draft={draft} w={w} />
        </div>
      </div>

      <h1
        className="mt-[34px] text-[26.6px] leading-[32px]"
        style={{
          fontFamily: doc.template === "plain" ? "var(--font-sans)" : "var(--font-display)",
          fontWeight: doc.template === "plain" ? 700 : 400,
          color: doc.template === "ledger" ? "inherit" : "var(--accent)",
        }}
      >
        {doc.kind === "quote"
          ? w.Quote
          : doc.kind === "deposit"
            ? w.Deposit
            : doc.kind === "creditNote"
              ? w.CreditNote
              : w.Invoice}
      </h1>
      {doc.preceding.length > 0 && (
        <p className="mt-1 text-[13.3px]" style={{ color: "var(--p-muted)" }}>
          {w.Refers} {doc.preceding.map((p) => `${p.number} (${onPaper(p.date, doc.language)})`).join(", ")}
        </p>
      )}
      <div className="mt-[8px] w-[86%]">
        <Area
          className="w"
          aria-label="Opening text"
          placeholder="Opening text, if you want one"
          value={doc.intro}
          onChange={(intro) => change({ intro }, "intro")}
        />
      </div>

      <Lines draft={draft} w={w} rates={profile.vatRates} className={mark("lines")} />
      <Sums draft={draft} w={w} className={mark("totals") || mark("vat")} />

      <div className={`mt-[14px] flex flex-col gap-[9px] ${mark("payment")}`}>
        {ev?.reason && (
          <p className="font-semibold" style={{ fontWeight: doc.template === "plain" ? 700 : 600 }}>
            {ev.reason}
          </p>
        )}
        {doc.kind !== "creditNote" && (
          <Area
            className="w"
            aria-label="Payment terms"
            placeholder="Payment terms, if they need words"
            value={doc.paymentTerms}
            onChange={(paymentTerms) => change({ paymentTerms }, "terms")}
          />
        )}
        {doc.kind !== "creditNote" && doc.skontoDays > 0 && !isZero(doc.skontoPercent) && (
          <p>
            {docNum(doc.skontoPercent, doc.language, 0)}&nbsp;% {w.Skonto} {doc.skontoDays} {w.Days}.
          </p>
        )}
        <Area
          className="w"
          aria-label="Closing text"
          placeholder="Closing text, if you want one"
          value={doc.notes}
          onChange={(notes) => change({ notes }, "notes")}
        />
      </div>
      {(doc.kind === "invoice" || doc.kind === "deposit") && (
        <PayBlock doc={doc} draft={draft} w={w} profile={profile} />
      )}
      <Foot profile={profile} w={w} ledger={doc.template === "ledger"} />
    </article>
  );
}

function Letterhead({
  profile,
  template,
  className,
}: {
  profile: Profile;
  template: string;
  className: string;
}) {
  const go = useApp((s) => s.go);
  const s = profile.seller;
  const place = [s.address.line1, s.address.line2, `${s.address.postcode} ${s.address.city}`.trim()].filter(
    Boolean,
  );
  const reach = [s.phone, s.email].filter(Boolean);
  const all = [...place, ...reach];
  const logo = profile.logo && (
    <img src={fileUrl(profile.logo)} alt="" className="max-h-[58px] max-w-[200px] object-contain" />
  );
  let inner: ReactNode;
  if (template === "engraved")
    inner = (
      <>
        {logo && <span className="mb-2 flex justify-center">{logo}</span>}
        <span
          className="block text-center text-[33px] leading-[40px]"
          style={{ fontFamily: "var(--font-display)" }}
        >
          {s.name || "Your letterhead"}
        </span>
        <span
          className="mx-auto mt-[2px] block max-w-[580px] text-center text-[12px] leading-[16px]"
          style={{ color: "var(--p-muted)" }}
        >
          {all.join("  ·  ")}
        </span>
        <span
          className="mt-[9px] block h-[5px] border-t-[1.5px] border-b-[0.5px]"
          style={{ borderColor: "var(--accent)" }}
        />
      </>
    );
  else if (template === "ledger")
    inner = (
      <span className="flex items-start gap-4 border-b pb-[14px]" style={{ borderColor: "var(--p-ink)" }}>
        {logo}
        <span className="grow pt-1 text-[28px] leading-[34px]" style={{ fontFamily: "var(--font-display)" }}>
          {s.name || "Your letterhead"}
        </span>
        <span className="text-right text-[12px] leading-[15.3px]" style={{ color: "var(--p-muted)" }}>
          {all.map((l) => (
            <span key={l} className="block">
              {l}
            </span>
          ))}
        </span>
      </span>
    );
  else
    inner = (
      <span className="flex justify-between pb-[18px]">
        <span>
          <span className="block text-[16px] font-bold">{s.name || "Your letterhead"}</span>
          {all.map((l) => (
            <span key={l} className="block text-[12px] leading-[16px]" style={{ color: "var(--p-muted)" }}>
              {l}
            </span>
          ))}
        </span>
        {logo}
      </span>
    );
  return (
    <button
      type="button"
      className={`w mb-[30px] !block text-left ${className}`}
      title="Change your letterhead"
      onClick={() => go({ screen: "settings", tab: "business" })}
    >
      {inner}
    </button>
  );
}

function Buyer({ draft, profile }: { draft: Draft; profile: Profile }) {
  const { doc, change } = draft;
  const clients = useClients().data ?? [];
  const open = useApp((s) => s.open);
  const b = doc.buyer;
  const a = b.address;
  const set = (p: Partial<Doc["buyer"]>, tag: string) =>
    change((d) => ({ ...d, buyer: { ...d.buyer, ...p } }), tag);
  const at = (p: Partial<Doc["buyer"]["address"]>, tag: string) =>
    change((d) => ({ ...d, buyer: { ...d.buyer, address: { ...d.buyer.address, ...p } } }), tag);
  const [editing, setEditing] = useState(false);
  // A new page starts with the question it needs answered first.
  const box = useRef<HTMLDivElement>(null);
  const fresh = useRef(b.name === "");
  useEffect(() => {
    if (fresh.current) box.current?.querySelector("input")?.focus();
  }, []);
  const from = [
    profile.seller.name,
    profile.seller.address.line1,
    `${profile.seller.address.postcode} ${profile.seller.address.city}`.trim(),
  ]
    .filter(Boolean)
    .join(" · ");
  const create = () =>
    open({ kind: "client", id: "", name: b.name, pickFor: (id) => void draft.setClient(id) });
  const known = b.name !== "";
  const lines = [
    b.contactName,
    a.line1,
    a.line2,
    `${a.postcode} ${a.city}`.trim(),
    a.country && a.country !== profile.seller.address.country ? country(a.country) : "",
  ].filter(Boolean);
  return (
    <div ref={box}>
      <p className="mb-[7px] truncate text-[9.3px] leading-[12px]" style={{ color: "var(--p-muted)" }}>
        {from}
      </p>
      <Suggest
        className="w text-[14.7px] font-semibold"
        label="Client"
        placeholder="Who is this for?"
        value={b.name}
        items={clients}
        text={(c) => c.party.name}
        detail={(c) => c.party.address.city}
        onChange={(name) => set({ name }, "buyer")}
        onPick={(c) => void draft.setClient(c.id)}
        onNew={create}
        footer={
          <button
            type="button"
            className="option w-full border-rule border-t text-left hover:bg-chosen"
            onMouseDown={(e) => e.preventDefault()}
            onClick={create}
          >
            <Plus size={14} aria-hidden /> New client
            {b.name && !clients.some((c) => c.party.name === b.name) ? ` “${b.name}”` : ""}
          </button>
        }
      />
      {editing || (known && lines.length === 0) ? (
        <fieldset
          aria-label="Address"
          onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && setEditing(false)}
          className="mt-[1px]"
        >
          <Text
            className="w"
            aria-label="Contact"
            placeholder="Contact"
            value={b.contactName}
            onChange={(contactName) => set({ contactName }, "contact")}
          />
          <Text
            className="w"
            aria-label="Street"
            placeholder="Street and number"
            value={a.line1}
            onChange={(line1) => at({ line1 }, "line1")}
          />
          <Text
            className="w"
            aria-label="More address"
            placeholder="Building, floor"
            value={a.line2}
            onChange={(line2) => at({ line2 }, "line2")}
          />
          <span className="flex gap-3">
            <span className="w-[74px]">
              <Text
                className="w"
                aria-label="Postcode"
                placeholder="Postcode"
                value={a.postcode}
                onChange={(postcode) => at({ postcode }, "postcode")}
              />
            </span>
            <span className="grow">
              <Text
                className="w"
                aria-label="City"
                placeholder="City"
                value={a.city}
                onChange={(city) => at({ city }, "city")}
              />
            </span>
          </span>
          <Pick
            className="w"
            label="Country"
            value={a.country}
            options={COUNTRIES}
            show={(v) => (v ? country(v) : "Country")}
            onChange={(c) => at({ country: c }, "")}
          />
        </fieldset>
      ) : (
        known && (
          <button
            type="button"
            className="w mt-[1px] text-left"
            title="Change the address on this document"
            onClick={() => setEditing(true)}
          >
            {lines.map((l) => (
              <span key={l} className="block">
                {l}
              </span>
            ))}
          </button>
        )
      )}
    </div>
  );
}

function Fact({ label, ruled, children }: { label?: string; ruled: boolean; children: ReactNode }) {
  return (
    <div
      className="flex min-h-[20.6px] items-baseline justify-between gap-3"
      style={ruled ? { borderBottom: "0.5px solid var(--p-hair)" } : undefined}
    >
      <span className="label shrink-0">{label}</span>
      <span className="w-[150px] text-right">{children}</span>
    </div>
  );
}

function Facts({ draft, w }: { draft: Draft; w: Words }) {
  const { doc, change, ev } = draft;
  const ruled = doc.template === "ledger";
  const show = (s: string) => onPaper(s, doc.language);
  const period = doc.periodStart !== "" || doc.periodEnd !== "";
  return (
    <div>
      <Fact label={w.Number} ruled={ruled}>
        <span
          title={doc.number ? undefined : "The number is given when you issue"}
          style={doc.number ? undefined : { color: "var(--p-muted)" }}
        >
          {doc.number || ev?.nextNumber || w.Draft}
        </span>
      </Fact>
      <Fact label={w.Date} ruled={ruled}>
        <DateIn
          bare
          className="w text-right"
          label="Date"
          value={doc.issueDate}
          show={show}
          placeholder="Set date"
          onChange={(issueDate) => change({ issueDate })}
        />
      </Fact>
      {doc.kind !== "creditNote" && (
        <Fact label={doc.kind === "quote" ? w.ValidUntil : w.Due} ruled={ruled}>
          <DateIn
            bare
            className="w text-right"
            label="Due"
            value={doc.dueDate}
            show={show}
            placeholder="Set date"
            onChange={(dueDate) => change({ dueDate })}
          />
        </Fact>
      )}
      {doc.kind !== "quote" &&
        (period ? (
          <>
            <Fact label={w.Period} ruled={ruled}>
              <DateIn
                bare
                className="w text-right"
                label="Period from"
                value={doc.periodStart}
                show={show}
                placeholder="From"
                onChange={(periodStart) => change({ periodStart })}
              />
            </Fact>
            <Fact ruled={ruled}>
              <DateIn
                bare
                className="w text-right"
                label="Period to"
                value={doc.periodEnd}
                show={show}
                placeholder="To"
                onChange={(periodEnd) => change({ periodEnd })}
              />
            </Fact>
          </>
        ) : (
          <Fact label={w.Delivered} ruled={ruled}>
            <DateIn
              bare
              className="w text-right"
              label="Supplied on"
              value={doc.deliveryDate}
              show={show}
              placeholder="Set date"
              onChange={(deliveryDate) => change({ deliveryDate })}
            />
          </Fact>
        ))}
      <Fact label={w.YourReference} ruled={ruled}>
        <Text
          className="w text-right"
          aria-label="Their reference"
          placeholder="None"
          value={doc.buyerReference}
          onChange={(buyerReference) => change({ buyerReference }, "ref")}
        />
      </Fact>
      {doc.orderReference && (
        <Fact label={w.Order} ruled={ruled}>
          <Text
            className="w text-right"
            aria-label="Order number"
            value={doc.orderReference}
            onChange={(orderReference) => change({ orderReference }, "order")}
          />
        </Fact>
      )}
      {doc.contractReference && (
        <Fact label={w.Contract} ruled={ruled}>
          <Text
            className="w text-right"
            aria-label="Contract"
            value={doc.contractReference}
            onChange={(contractReference) => change({ contractReference }, "contract")}
          />
        </Fact>
      )}
      {doc.buyer.vatId && (
        <Fact label={w.VatId} ruled={ruled}>
          {doc.buyer.vatId}
        </Fact>
      )}
    </div>
  );
}

const TRACKS = "minmax(0,1fr) 46px 58px 84px 54px 92px";

const NONE: Item[] = [];
type Ops = {
  edit: (i: number, p: Partial<Line>, tag?: string) => void;
  focus: (i: number, field?: number) => void;
  add: (after?: number) => void;
  cut: (i: number) => void;
  move: (i: number, to: number) => void;
  drag: (e: React.PointerEvent, i: number) => void;
  double: (i: number) => void;
};

const Row = memo(function Row({
  x,
  i,
  count,
  net,
  discount,
  l,
  byLine,
  held,
  options,
  items,
  w,
  ops,
}: {
  x: Line;
  i: number;
  count: number;
  net: string | undefined;
  discount: string | undefined;
  l: Doc["language"];
  byLine: boolean;
  held: boolean;
  options: { value: string; label: string }[];
  items: Item[];
  w: Words;
  ops: RefObject<Ops>;
}) {
  return (
    <div
      className="group/line relative grid items-start gap-x-[8px] py-[7px]"
      style={{
        gridTemplateColumns: TRACKS,
        borderBottom: "0.5px solid var(--p-hair)",
        background: held ? "color-mix(in srgb, var(--accent) 9%, transparent)" : undefined,
      }}
      onKeyDownCapture={(e) => {
        if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
          const to = i + (e.key === "ArrowUp" ? -1 : 1);
          if (to < 0 || to >= count) return;
          const field = [...e.currentTarget.querySelectorAll("input,textarea")].indexOf(e.target as Element);
          ops.current.move(i, to);
          ops.current.focus(to, Math.max(0, field));
        } else if (cmd(e) && !e.shiftKey && e.key === "Enter") ops.current.add(i);
        else if (cmd(e) && e.key === "Backspace") ops.current.cut(i);
        else return;
        e.preventDefault();
        e.stopPropagation();
      }}
    >
      <Drop
        trigger={
          <button
            type="button"
            aria-label={`Line ${i + 1}: move or change`}
            title="Drag to move, click for more"
            className="absolute top-[5px] -left-[34px] flex h-[22px] w-[22px] items-center justify-center rounded-sm text-muted opacity-0 hover:bg-hover hover:text-ink focus-visible:opacity-100 group-focus-within/line:opacity-60 group-hover/line:opacity-100 data-[popup-open]:opacity-100"
            onPointerDown={(e) => ops.current.drag(e, i)}
          >
            <GripVertical size={15} aria-hidden />
          </button>
        }
        acts={[
          {
            label: isZero(x.discountPercent) ? "Discount this line" : "Remove line discount",
            run: () => ops.current.edit(i, { discountPercent: isZero(x.discountPercent) ? "10" : "0" }),
          },
          {
            label: x.vatExempt ? "Charge VAT on this line" : "Exempt this line from VAT",
            off: !byLine,
            run: () => ops.current.edit(i, { vatExempt: !x.vatExempt }),
          },
          {
            label: "Duplicate line",
            run: () => ops.current.double(i),
          },
          "line",
          { label: "Move up", keys: "Alt+↑", off: i === 0, run: () => ops.current.move(i, i - 1) },
          {
            label: "Move down",
            keys: "Alt+↓",
            off: i === count - 1,
            run: () => ops.current.move(i, i + 1),
          },
          "line",
          { label: "Delete line", keys: "Ctrl+Backspace", run: () => ops.current.cut(i) },
        ]}
      />
      <div>
        <Suggest
          className="w"
          label={`Line ${i + 1}: description`}
          placeholder="What did you do or supply?"
          value={x.name}
          items={items}
          text={(it) => it.name}
          detail={(it) => `${num(it.unitPrice)}`}
          onChange={(name) => ops.current.edit(i, { name }, "name")}
          onPick={(it) => {
            ops.current.edit(i, {
              name: it.name,
              description: it.description,
              unit: it.unit || "C62",
              unitPrice: it.unitPrice,
              vatRate: it.vatRate,
              vatExempt: it.vatExempt,
            });
            ops.current.focus(i, 2);
          }}
        />
        <Area
          className={`w text-[12px] leading-[15.5px] ${x.description ? "" : "h-0 opacity-0 group-focus-within/line:opacity-100 group-hover/line:opacity-100"}`}
          style={{ color: "var(--p-muted)" }}
          aria-label={`Line ${i + 1}: details`}
          placeholder="Details"
          value={x.description}
          onChange={(description) => ops.current.edit(i, { description }, "more")}
        />
        {!isZero(x.discountPercent) && (
          <span className="label flex items-baseline gap-1 text-[12px]">
            {w.Discount}
            <span className="w-[42px]">
              <Num
                className="w text-right"
                aria-label={`Line ${i + 1}: discount percent`}
                min={0}
                show={(d, m) => docNum(d, l, m)}
                value={x.discountPercent}
                onChange={(discountPercent) => ops.current.edit(i, { discountPercent }, "disc")}
              />
            </span>
            % {discount && `(\u2212${docNum(discount, l)})`}
          </span>
        )}
      </div>
      <Num
        className="w text-right"
        aria-label={`Line ${i + 1}: quantity`}
        min={0}
        show={(d, m) => docNum(d, l, m)}
        value={x.quantity}
        onChange={(quantity) => ops.current.edit(i, { quantity }, "qty")}
      />
      <Pick
        bare
        className="w"
        label={`Line ${i + 1}: unit`}
        value={x.unit}
        options={UNITS.some((u) => u.value === x.unit) ? UNITS : [...UNITS, { value: x.unit, label: x.unit }]}
        show={(v) => w[`${x.quantity === "1" ? "unit" : "units"}:${v}`] ?? v}
        onChange={(unit) => ops.current.edit(i, { unit })}
      />
      <Num
        className="w text-right"
        aria-label={`Line ${i + 1}: unit price`}
        show={(d, m) => docNum(d, l, m)}
        value={x.unitPrice}
        onChange={(unitPrice) => ops.current.edit(i, { unitPrice }, "price")}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !cmd(e) && i === count - 1) {
            e.preventDefault();
            ops.current.add();
          }
        }}
      />
      {byLine && !x.vatExempt ? (
        <Pick
          bare
          className="w !justify-end text-right"
          label={`Line ${i + 1}: VAT rate`}
          value={x.vatRate}
          options={options}
          show={(v) => `${docNum(v, l, 0)}\u00a0%`}
          onChange={(vatRate) => ops.current.edit(i, { vatRate })}
        />
      ) : (
        <span className="text-right" style={{ color: "var(--p-muted)" }}>
          –
        </span>
      )}
      <output className="text-right" aria-label={`Line ${i + 1}: amount`}>
        {net ? docNum(net, l) : ""}
      </output>
      <button
        type="button"
        aria-label={`Delete line ${i + 1}`}
        title="Delete line"
        className="absolute top-[5px] -right-[32px] flex h-[22px] w-[22px] items-center justify-center rounded-sm text-muted opacity-0 hover:bg-hover hover:text-ox focus-visible:opacity-100 group-hover/line:opacity-100"
        onClick={() => ops.current.cut(i)}
      >
        <X size={14} aria-hidden />
      </button>
    </div>
  );
});

function Lines({
  draft,
  w,
  rates,
  className,
}: {
  draft: Draft;
  w: Words;
  rates: string[];
  className: string;
}) {
  const { doc, change, ev } = draft;
  const items = useItems().data ?? NONE;
  const l = doc.language;
  const byLine = doc.treatment === "domestic";
  const ledger = doc.template === "ledger";
  const list = useRef<HTMLDivElement>(null);
  const [held, setHeld] = useState<number | null>(null);
  const rate = doc.lines.at(-1)?.vatRate ?? rates[0] ?? "0";

  const edit = (i: number, p: Partial<Line>, tag = "") =>
    change(
      (d) => ({ ...d, lines: d.lines.map((x, n) => (n === i ? { ...x, ...p } : x)) }),
      tag && `${tag}${i}`,
    );
  const focus = (i: number, field = 0) =>
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const row = list.current?.children[i];
        row?.querySelectorAll<HTMLElement>("input,textarea")[field]?.focus();
      }),
    );
  const add = (after = doc.lines.length - 1) => {
    change((d) => ({ ...d, lines: d.lines.toSpliced(after + 1, 0, newLine(rate)) }));
    focus(after + 1);
  };
  const cut = (i: number) => {
    change((d) => ({ ...d, lines: d.lines.toSpliced(i, 1) }));
    if (doc.lines.length > 1) focus(Math.max(0, i - 1));
  };
  const move = (i: number, to: number) => {
    if (to < 0 || to >= doc.lines.length || to === i) return;
    change((d) => {
      const lines = [...d.lines];
      const [x] = lines.splice(i, 1);
      if (x) lines.splice(to, 0, x);
      return { ...d, lines };
    }, "move");
  };
  const drag = (e: React.PointerEvent, i: number) => {
    if (e.button !== 0) return;
    let at = i;
    const y0 = e.clientY;
    const onMove = (m: PointerEvent) => {
      if (Math.abs(m.clientY - y0) < 5 && at === i) return;
      setHeld(at);
      const rows = [...(list.current?.children ?? [])];
      const to = rows.findIndex((r) => {
        const b = r.getBoundingClientRect();
        return m.clientY >= b.top && m.clientY <= b.bottom;
      });
      if (to >= 0 && to !== at) {
        move(at, to);
        at = to;
        setHeld(to);
      }
    };
    const up = () => {
      setHeld(null);
      removeEventListener("pointermove", onMove);
      removeEventListener("pointerup", up);
    };
    addEventListener("pointermove", onMove);
    addEventListener("pointerup", up);
  };
  const used = [...new Set([...rates, ...doc.lines.map((x) => x.vatRate)])].join(" ");
  const options = useMemo(() => used.split(" ").map((r) => ({ value: r, label: `${num(r, 0)} %` })), [used]);
  const double = (i: number) =>
    change((d) => {
      const x = d.lines[i];
      return x ? { ...d, lines: d.lines.toSpliced(i + 1, 0, { ...x, id: crypto.randomUUID() }) } : d;
    });
  // Rows reach these through a ref, so that typing in one line redraws only that line.
  const ops = useRef<Ops>({ edit, focus, add, cut, move, drag, double });
  ops.current = { edit, focus, add, cut, move, drag, double };

  return (
    <section className={`mt-[20px] ${className}`} aria-label="Lines">
      <div
        className="label grid items-baseline gap-x-[8px] pb-[5px]"
        style={{
          gridTemplateColumns: TRACKS,
          borderBottom: `${ledger ? 0.5 : 1}px solid var(--p-ink)`,
          borderTop: ledger ? "1.2px solid var(--p-ink)" : undefined,
          paddingTop: ledger ? 5 : 0,
          color: ledger ? "var(--p-ink)" : undefined,
        }}
      >
        <span>{w.Description}</span>
        <span className="col-span-2 pr-[3px] text-right">{w.Quantity}</span>
        <span className="text-right">{w.Price}</span>
        <span className="text-right">{w.Vat}</span>
        <span className="text-right">
          {w.Amount} {doc.currency}
        </span>
      </div>
      <div ref={list}>
        {doc.lines.map((x, i) => {
          const t = ev?.totals.lines[i];
          return (
            <Row
              key={x.id || i}
              x={x}
              i={i}
              count={doc.lines.length}
              net={t?.net}
              discount={t?.discount}
              l={l}
              byLine={byLine}
              held={held === i}
              options={options}
              items={items}
              w={w}
              ops={ops}
            />
          );
        })}
      </div>
      <button
        type="button"
        className="w mt-[5px] !flex !w-auto items-center gap-1.5 !pr-2 italic"
        style={{ color: "var(--p-muted)" }}
        onClick={() => add()}
      >
        <Plus size={13} aria-hidden /> Add a line
      </button>
    </section>
  );
}

function Sums({ draft, w, className }: { draft: Draft; w: Words; className: string }) {
  const { doc, change, ev } = draft;
  const l = doc.language;
  const [adding, setAdding] = useState(false);
  const t = ev?.totals;
  if (!t) return <div className="h-[120px]" />;
  const percent = !isZero(doc.discountPercent);
  const discounted = percent || !isZero(doc.discountAmount) || adding;
  const vat = t.groups.some((g) => g.category === "S" || g.category === "Z");
  const m = (d: string) => docNum(d, l);
  const row = (k: ReactNode, v: ReactNode, key?: string) => (
    <div key={key} className="flex min-h-[20px] items-baseline justify-between gap-3">
      <span style={{ color: "var(--p-muted)" }}>{k}</span>
      <span>{v}</span>
    </div>
  );
  const byAmount = !percent && !isZero(doc.discountAmount);
  return (
    <section className={`mt-[2px] ml-auto w-[301px] ${className}`} aria-label="Totals">
      {discounted ? (
        <>
          {row(w.Subtotal, m(t.lineTotal))}
          <div className="flex min-h-[20px] items-baseline justify-between gap-3">
            <span className="flex items-baseline gap-1" style={{ color: "var(--p-muted)" }}>
              {w.Discount}
              {!byAmount && (
                <>
                  <span className="w-[44px]">
                    <Num
                      autoFocus={adding}
                      className="w text-right"
                      aria-label="Discount percent"
                      min={0}
                      show={(d, n) => docNum(d, l, n)}
                      value={doc.discountPercent}
                      onChange={(discountPercent) =>
                        change({ discountPercent, discountAmount: "0" }, "discount")
                      }
                      onBlurCapture={() => setAdding(false)}
                    />
                  </span>
                  %
                </>
              )}
            </span>
            {byAmount ? (
              <span className="w-[90px]">
                <Num
                  className="w text-right"
                  aria-label="Discount amount"
                  show={(d, n) => docNum(d, l, n)}
                  value={doc.discountAmount}
                  onChange={(discountAmount) => change({ discountAmount }, "discount")}
                />
              </span>
            ) : (
              <span>{m(`-${t.discount}`)}</span>
            )}
          </div>
        </>
      ) : (
        <button
          type="button"
          className="w text-left italic opacity-0 hover:opacity-100 focus-visible:opacity-100"
          style={{ color: "var(--p-muted)" }}
          onClick={() => setAdding(true)}
        >
          Add a discount
        </button>
      )}
      {(vat || t.groups.length > 1) && row(w.Net, m(t.net))}
      {t.groups.map((g) =>
        g.category === "S" || g.category === "Z" || t.groups.length > 1
          ? row(
              `${w.Vat} ${docNum(g.rate, l, 0)}\u00a0% ${w.VatOn} ${m(g.taxable)}`,
              m(g.tax),
              g.category + g.rate,
            )
          : null,
      )}
      <div
        className="mt-[7px] flex items-baseline justify-between border-t pt-[9px]"
        style={{ borderColor: "var(--p-ink)", fontWeight: doc.template === "plain" ? 700 : 600 }}
      >
        <span className="text-[16px]">
          {doc.kind === "creditNote" ? w.CreditTotal : doc.kind === "quote" ? w.Total : w.TotalDue}
        </span>
        <output
          className="double text-[20px] leading-[24px]"
          style={{ color: "var(--accent)" }}
          aria-label="Total"
        >
          {docMoney(t.gross, doc.currency, l)}
        </output>
      </div>
      {doc.currency !== doc.homeCurrency && vat && (
        <p className="mt-2 text-right text-[12px]" style={{ color: "var(--p-muted)" }}>
          {w.HomeVat} {doc.homeCurrency}: {m(t.homeTax)} (1 {doc.currency} = {docNum(doc.fxRate, l)}{" "}
          {doc.homeCurrency})
        </p>
      )}
    </section>
  );
}

function PayBlock({ doc, draft, w, profile }: { doc: Doc; draft: Draft; w: Words; profile: Profile }) {
  const go = useApp((s) => s.go);
  const b = profile.bank;
  const code = doc.showEpc ? draft.ev?.epc : null;
  if (!b.iban)
    return (
      <button
        type="button"
        className="w mt-[18px] text-left italic"
        style={{ color: "var(--p-muted)" }}
        onClick={() => go({ screen: "settings", tab: "business" })}
      >
        Add your IBAN so clients know where to pay
      </button>
    );
  const rows = [
    [w.Account, b.accountName || profile.seller.name],
    ["IBAN", b.iban.replace(/\s/g, "").replace(/(.{4})(?=.)/g, "$1 ")],
    ["BIC", b.bic],
    [w.Bank, b.bankName],
  ].filter((r) => r[1]);
  return (
    <div className="mt-[16px] flex gap-[24px]">
      {code && (
        <figure>
          <svg
            viewBox={`0 0 ${code.size} ${code.size}`}
            className="size-[104px]"
            role="img"
            aria-label="Payment QR code"
            shapeRendering="crispEdges"
          >
            <path d={code.path} fill="#000" />
          </svg>
          <figcaption className="label mt-[5px] text-[10.7px]">{w.ScanToPay}</figcaption>
        </figure>
      )}
      <dl className="grid h-fit grid-cols-[77px_1fr]">
        {rows.map(([k, v]) => (
          <div key={k} className="contents">
            <dt className="label">{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function Foot({ profile, w, ledger }: { profile: Profile; w: Words; ledger: boolean }) {
  const s = profile.seller;
  const parts = [
    s.name,
    s.registrationId && `${w.Registration} ${s.registrationId}`,
    s.taxNumber && `${w.TaxNumber} ${s.taxNumber}`,
    s.vatId && `${w.VatId} ${s.vatId}`,
  ].filter(Boolean);
  return (
    <footer
      className="absolute right-[69px] bottom-[42px] left-[77px] border-t pt-[7px] text-[11.3px]"
      style={{ borderColor: ledger ? "var(--p-ink)" : "var(--p-hair)", color: "var(--p-muted)" }}
    >
      {parts.join("  ·  ")}
    </footer>
  );
}
