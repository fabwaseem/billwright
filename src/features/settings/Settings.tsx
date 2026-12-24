// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { FolderOpen, ImageUp, Plus, RotateCcw, Save, Upload, X } from "lucide-react";
import { type CSSProperties, type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Button, Check, Field } from "@/components/ui/basics";
import { Area, Num, Text } from "@/components/ui/inputs";
import { Pick } from "@/components/ui/pick";
import { PartyForm } from "@/features/lists/Party";
import { act, reboot, refresh, useBoot } from "@/lib/data";
import { num, readNumber } from "@/lib/format";
import { api, type Boot, fileUrl, message, type Profile, type Theme } from "@/lib/ipc";
import { CURRENCIES, FORMATS, LANGS, TEMPLATES, TREATMENTS } from "@/lib/options";
import { useApp } from "@/lib/store";
import { onFlush, switchBooks } from "@/shell/books";

const TABS = [
  ["business", "Your business"],
  ["documents", "Documents"],
  ["numbers", "Numbers"],
  ["accountant", "Accountant"],
  ["data", "Books and backup"],
  ["about", "Appearance and about"],
] as const;
type Tab = (typeof TABS)[number][0];

export function Settings({ tab = "business" }: { tab?: string }) {
  const boot = useBoot().data;
  const go = useApp((s) => s.go);
  const own = useProfile(boot);
  if (!boot || !own.p) return null;
  const p = own.p;
  const at = tab as Tab;
  return (
    <div className="flex h-full flex-col">
      <header className="flex h-[58px] shrink-0 items-center gap-4 pr-4 pl-[18px]">
        <h1 className="font-serif text-xl">Settings</h1>
        <span role="status" className={own.error ? "text-ox" : "text-muted text-sm"}>
          {own.error || own.state}
        </span>
      </header>
      <div className="flex min-h-0 grow border-rule border-t">
        <nav aria-label="Settings" className="w-[186px] shrink-0 border-rule border-r py-3">
          {TABS.map(([k, l]) => (
            <button
              key={k}
              type="button"
              aria-current={at === k ? "page" : undefined}
              className={`block h-[32px] w-full px-[18px] text-left ${at === k ? "bg-chosen" : "text-muted hover:bg-hover hover:text-ink"}`}
              onClick={() => go({ screen: "settings", tab: k })}
            >
              {l}
            </button>
          ))}
        </nav>
        <div className="min-w-0 grow overflow-y-auto px-8 py-6">
          <div className="max-w-[660px]">
            {at === "business" && <Business p={p} set={own.set} />}
            {at === "documents" && <Documents p={p} set={own.set} />}
            {at === "numbers" && <Numbers p={p} set={own.set} />}
            {at === "accountant" && <Accountant p={p} set={own.set} />}
            {at === "data" && <Data boot={boot} />}
            {at === "about" && <About boot={boot} />}
          </div>
        </div>
      </div>
    </div>
  );
}

/** The profile saves itself a moment after each change, and when leaving. */
function useProfile(boot: Boot | undefined) {
  const [p, setP] = useState<Profile | null>(boot?.profile ?? null);
  const [error, setError] = useState("");
  const [state, setState] = useState("Changes save themselves");
  const waiting = useRef<Profile | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const save = useCallback(async () => {
    clearTimeout(timer.current);
    const next = waiting.current;
    if (!next) return;
    waiting.current = null;
    try {
      await api.saveProfile(next);
      setError("");
      setState("Saved");
      await Promise.all([reboot(), refresh()]);
    } catch (e) {
      setError(message(e));
    }
  }, []);
  useEffect(() => {
    const off = onFlush(save);
    return () => {
      off();
      void save();
    };
  }, [save]);
  const set = useCallback(
    (x: Partial<Profile>) => {
      setP((old) => {
        if (!old) return old;
        const next = { ...old, ...x };
        waiting.current = next;
        return next;
      });
      setState("Saving");
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void save(), 500);
    },
    [save],
  );
  return { p, set, error, state };
}

type Part = { p: Profile; set: (x: Partial<Profile>) => void };

function Group({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  return (
    <section className="mb-8">
      <h2 className="font-serif text-lg">{title}</h2>
      {note && <p className="mt-0.5 max-w-[64ch] text-muted">{note}</p>}
      <div className="mt-3">{children}</div>
    </section>
  );
}

function Business({ p, set }: Part) {
  return (
    <>
      <Group title="Letterhead" note="Printed at the top of every document and written into each e-invoice.">
        <PartyForm own value={p.seller} onChange={(seller) => set({ seller })} />
      </Group>
      <Group title="Bank account" note="Printed with the payment details and used for the payment QR code.">
        <BankForm p={p} set={set} />
      </Group>
      <Group title="Logo">
        <div className="flex items-center gap-4">
          {p.logo && (
            <span className="flex h-[74px] min-w-[74px] items-center justify-center border border-rule bg-[#fff] p-2">
              <img src={fileUrl(p.logo)} alt="Your logo" className="max-h-full max-w-[220px]" />
            </span>
          )}
          <Button
            icon={ImageUp}
            onClick={() =>
              void act(
                () => api.chooseLogo(),
                (logo) => logo && set({ logo }),
              )
            }
          >
            {p.logo ? "Replace logo" : "Choose logo"}
          </Button>
          {p.logo && (
            <Button look="quiet" icon={X} onClick={() => set({ logo: "" })}>
              Remove
            </Button>
          )}
          <span className="text-muted text-sm">PNG or JPEG, up to 4 MB</span>
        </div>
      </Group>
    </>
  );
}

export function BankForm({ p, set }: Part) {
  const b = p.bank;
  const iban = b.iban.replace(/\s/g, "");
  const bad = iban.length > 14 && !ibanOk(iban);
  return (
    <div className="grid grid-cols-6 gap-3">
      <Field
        label="IBAN"
        className="col-span-4"
        error={bad ? "This IBAN has a typing mistake. Compare it with your bank card." : null}
      >
        <Text
          className="field tabular-nums"
          value={iban.replace(/(.{4})(?=.)/g, "$1 ")}
          aria-invalid={bad || undefined}
          onChange={(v) => set({ bank: { ...b, iban: v.replace(/\s/g, "").toUpperCase() } })}
        />
      </Field>
      <Field label="BIC" className="col-span-2">
        <Text
          value={b.bic}
          onChange={(v) => set({ bank: { ...b, bic: v.replace(/\s/g, "").toUpperCase() } })}
        />
      </Field>
      <Field label="Account holder" className="col-span-3">
        <Text
          value={b.accountName}
          placeholder={p.seller.name}
          onChange={(accountName) => set({ bank: { ...b, accountName } })}
        />
      </Field>
      <Field label="Bank" className="col-span-3">
        <Text value={b.bankName} onChange={(bankName) => set({ bank: { ...b, bankName } })} />
      </Field>
    </div>
  );
}

function ibanOk(s: string): boolean {
  if (!/^[A-Z]{2}\d{2}[A-Z0-9]{11,30}$/.test(s)) return false;
  let r = 0;
  for (const c of s.slice(4) + s.slice(0, 4)) {
    for (const d of Number.parseInt(c, 36).toString()) r = (r * 10 + Number(d)) % 97;
  }
  return r === 1;
}

const ACCENTS = [
  ["#6B1E28", "Oxblood"],
  ["#1F3A34", "Bottle green"],
  ["#22324F", "Ink blue"],
  ["#5A4320", "Walnut"],
  ["#4A2E4F", "Aubergine"],
  ["#241E1A", "Black"],
];

function Documents({ p, set }: Part) {
  const [rate, setRate] = useState("");
  const add = () => {
    const r = readNumber(rate);
    if (r === null || Number(r) < 0 || Number(r) > 100) return;
    if (!p.vatRates.some((x) => Number(x) === Number(r))) set({ vatRates: [...p.vatRates, r] });
    setRate("");
  };
  return (
    <>
      <Group title="Design">
        <div role="radiogroup" aria-label="Design" className="flex gap-4">
          {TEMPLATES.map((t) => (
            <label key={t.value} className="w-[150px]">
              <input
                type="radio"
                name="design"
                className="peer sr-only"
                checked={p.template === t.value}
                onChange={() => set({ template: t.value })}
              />
              <span className="block border border-rule p-[3px] outline-offset-2 peer-checked:border-ox peer-checked:shadow-[0_0_0_1px_var(--ox)] peer-focus-visible:outline-2 peer-focus-visible:outline-ox">
                <Specimen kind={t.value} accent={p.accent} />
              </span>
              <span className="mt-1.5 block">{t.label}</span>
              <span className="block text-muted text-sm">{t.hint}</span>
            </label>
          ))}
        </div>
        <div className="mt-5 flex items-center gap-2.5" role="radiogroup" aria-label="Colour">
          {ACCENTS.map(([c = "", n]) => (
            <label key={c} title={n}>
              <input
                type="radio"
                name="accent"
                className="peer sr-only"
                checked={p.accent.toUpperCase() === c}
                onChange={() => set({ accent: c })}
              />
              <span
                className="block size-[24px] rounded-full border-2 border-ledger outline-1 outline-muted peer-checked:outline-2 peer-checked:outline-ox peer-focus-visible:outline-[3px] peer-focus-visible:outline-ox"
                style={{ background: c }}
              />
              <span className="sr-only">{n}</span>
            </label>
          ))}
          <label className="ml-2 flex items-center gap-2 text-muted">
            <input
              type="color"
              className="h-[28px] w-[36px] rounded-md border border-edge bg-sheet p-[2px]"
              value={p.accent}
              onChange={(e) => set({ accent: e.target.value.toUpperCase() })}
            />
            Your own colour
          </label>
        </div>
      </Group>
      <Group
        title="How new documents start"
        note="Each client can have their own settings, and every document can be changed."
      >
        <div className="grid grid-cols-3 gap-3">
          <Field label="Language">
            <Pick
              label="Language"
              value={p.language}
              options={LANGS}
              onChange={(language) => set({ language })}
            />
          </Field>
          <Field label="Your currency">
            <Pick
              label="Your currency"
              value={p.currency}
              options={CURRENCIES}
              onChange={(currency) => set({ currency })}
            />
          </Field>
          <Field label="Days to pay">
            <Num
              value={String(p.paymentDays)}
              min={0}
              onChange={(v) => set({ paymentDays: Math.min(365, Math.max(0, Math.trunc(Number(v)))) })}
            />
          </Field>
          <Field label="VAT treatment" note={TREATMENTS.find((t) => t.value === p.treatment)?.hint}>
            <Pick
              label="VAT treatment"
              value={p.treatment}
              options={TREATMENTS}
              onChange={(treatment) => set({ treatment })}
            />
          </Field>
          <Field
            label="Clients receive"
            className="col-span-2"
            note={FORMATS.find((f) => f.value === p.format)?.hint}
          >
            <Pick
              label="Clients receive"
              value={p.format}
              options={FORMATS}
              onChange={(format) => set({ format })}
            />
          </Field>
          <Field label="Early payment %">
            <Num value={p.skontoPercent} min={0} onChange={(skontoPercent) => set({ skontoPercent })} />
          </Field>
          <Field label="Within days">
            <Num
              value={String(p.skontoDays)}
              min={0}
              onChange={(v) => set({ skontoDays: Math.min(365, Math.max(0, Math.trunc(Number(v)))) })}
            />
          </Field>
        </div>
      </Group>
      <Group title="VAT rates" note="The first one is used for new lines.">
        <div className="flex flex-wrap items-center gap-2">
          {p.vatRates.map((r) => (
            <span
              key={r}
              className="flex h-[30px] items-center rounded-md border border-edge bg-sheet pl-2.5"
            >
              {num(r, 0)} %
              <button
                type="button"
                aria-label={`Remove ${num(r, 0)} %`}
                className="flex h-full w-[26px] items-center justify-center text-muted hover:text-ox"
                onClick={() => set({ vatRates: p.vatRates.filter((x) => x !== r) })}
              >
                <X size={13} aria-hidden />
              </button>
            </span>
          ))}
          <Text
            className="field num !w-[70px]"
            aria-label="New VAT rate"
            placeholder="Rate"
            value={rate}
            onChange={setRate}
            onKeyDown={(e) => e.key === "Enter" && add()}
          />
          <Button icon={Plus} hint="Add rate" onClick={add} />
        </div>
      </Group>
      <Group
        title="Closing text"
        note="Printed under the totals of new invoices, in the document’s language."
      >
        <div className="grid gap-3">
          <Field label="English">
            <Area value={p.closingEn} onChange={(closingEn) => set({ closingEn })} />
          </Field>
          <Field label="German">
            <Area lang="de" value={p.closingDe} onChange={(closingDe) => set({ closingDe })} />
          </Field>
          <Field label="French">
            <Area lang="fr" value={p.closingFr} onChange={(closingFr) => set({ closingFr })} />
          </Field>
        </div>
      </Group>
    </>
  );
}

/** A small drawing of each design, in the chosen colour. */
function Specimen({ kind, accent }: { kind: Profile["template"]; accent: string }) {
  const line = "#a99c86";
  return (
    <svg
      viewBox="0 0 142 128"
      className="block w-full bg-[#fffdf8] [[data-theme=dark]_&]:bg-[#efe6d3]"
      aria-hidden
      style={{ "--a": accent } as CSSProperties}
    >
      {kind === "engraved" && (
        <>
          <rect x="41" y="12" width="60" height="6" fill={accent} />
          <path d="M14 27h114M14 29.5h114" stroke={accent} strokeWidth="1" />
          <rect x="14" y="52" width="34" height="5" fill={accent} />
        </>
      )}
      {kind === "ledger" && (
        <>
          <rect x="14" y="12" width="52" height="6" fill="#241e1a" />
          <path d="M100 13h28M106 17h22M14 26h114" stroke={line} />
          <path d="M14 62h114M14 70h114" stroke="#241e1a" />
          <path d="M80 70v32M98 70v32" stroke={line} strokeWidth=".6" />
        </>
      )}
      {kind === "plain" && (
        <>
          <rect x="14" y="12" width="30" height="4" fill="#241e1a" />
          <path d="M14 21h22M14 25h26" stroke={line} />
          <rect x="14" y="52" width="26" height="5" fill={accent} />
        </>
      )}
      <path d="M14 37h30M14 41h24M96 37h32M96 41h32" stroke={line} />
      {[76, 84, 92, 100].map((y) => (
        <g key={y}>
          <path d={`M14 ${y}h48M112 ${y}h16`} stroke={line} />
          <path d={`M14 ${y + 4}h114`} stroke="#ddd2bf" strokeWidth=".5" />
        </g>
      ))}
      <path d="M102 112h26" stroke={accent} strokeWidth="2.4" />
      <path d="M102 115.5h26M102 117.5h26" stroke={accent} strokeWidth=".7" />
    </svg>
  );
}

const example = (pattern: string, n: number) => {
  const d = new Date();
  const y = String(d.getFullYear());
  return pattern
    .replaceAll("{YYYY}", y)
    .replaceAll("{YY}", y.slice(2))
    .replaceAll("{MM}", String(d.getMonth() + 1).padStart(2, "0"))
    .replace(/\{(N+)\}/, (_, z: string) => String(n || 1).padStart(z.length, "0"));
};

function Numbers({ p, set }: Part) {
  const n = p.numbering;
  const rows = [
    ["Invoices", "invoice", "invoiceStart"],
    ["Credit notes", "creditNote", "creditNoteStart"],
    ["Quotes", "quote", "quoteStart"],
  ] as const;
  return (
    <Group
      title="Numbers"
      note="Each number is given at the moment you issue, one after the other, and never reused. Write the year as {YYYY} or {YY}, the month as {MM}, and the counter as {NNNN}, one N per digit."
    >
      <table className="w-full border-collapse [&_td]:py-2 [&_td]:pr-3">
        <thead className="border-ink border-b text-left text-muted text-sm [&_th]:pb-1.5 [&_th]:font-normal">
          <tr>
            <th className="w-[110px]">Series</th>
            <th>Pattern</th>
            <th className="w-[110px]">First number</th>
            <th className="w-[170px]">Looks like</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(([title, key, start]) => (
            <tr key={key} className="border-rule border-b">
              <td>{title}</td>
              <td>
                <Text
                  aria-label={`${title}: pattern`}
                  value={n[key]}
                  onChange={(v) => set({ numbering: { ...n, [key]: v } })}
                />
              </td>
              <td>
                <Num
                  aria-label={`${title}: first number`}
                  value={String(n[start])}
                  min={0}
                  onChange={(v) => set({ numbering: { ...n, [start]: Math.max(1, Math.trunc(Number(v))) } })}
                />
              </td>
              <td className="font-serif text-[15px]">{example(n[key], n[start])}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="mt-3 text-muted">
        The first number only counts for a series that has not been used yet. Set it when you switch from
        another program in the middle of a year.
      </p>
    </Group>
  );
}

function Accountant({ p, set }: Part) {
  const d = p.datev;
  const f = (key: keyof typeof d, label: string) => (
    <Field label={label} key={key}>
      <Text
        inputMode="numeric"
        className="field tabular-nums"
        value={d[key]}
        onChange={(v) => set({ datev: { ...d, [key]: v.replace(/\D/g, "") } })}
      />
    </Field>
  );
  return (
    <>
      <Group title="VAT counted">
        <Check checked={p.paidBasis} onChange={(paidBasis) => set({ paidBasis })}>
          I owe VAT when I am paid, not when I invoice
          <span className="block text-muted text-sm">
            In Germany “Ist-Versteuerung”, in France “TVA sur les encaissements”. Reports start with this
            view.
          </span>
        </Check>
        <div className="mt-3 w-[260px]">
          <Field label="I file the VAT return">
            <Pick
              label="I file the VAT return"
              value={p.filing}
              options={[
                { value: "month", label: "Every month" },
                { value: "quarter", label: "Every three months" },
              ]}
              onChange={(filing) => set({ filing })}
            />
          </Field>
        </div>
        <Check checked={p.extended} onChange={(extended) => set({ extended })}>
          I have a standing extension of one month
          <span className="block text-muted text-sm">
            In Germany “Dauerfristverlängerung”. It moves the due date shown under Month end.
          </span>
        </Check>
      </Group>
      <Group
        title="DATEV-style export"
        note="Account numbers for the booking batch. They start with common SKR03 accounts. Your accountant knows which ones you need. The file follows the published EXTF layout and has not been tested in DATEV software."
      >
        <div className="grid grid-cols-4 gap-3">
          {f("consultant", "Consultant number")}
          {f("client", "Client number")}
          {f("bank", "Bank account")}
          {f("expense", "Expenses")}
          {f("debtors", "Clients, collective")}
          {f("creditors", "Suppliers, collective")}
          {f("revenue19", "Revenue 19 %")}
          {f("revenue7", "Revenue 7 %")}
          {f("revenueOther", "Revenue, other rates")}
          {f("smallBusiness", "Small business")}
          {f("reverseCharge", "Reverse charge")}
          {f("intraEu", "Goods to the EU")}
          {f("export", "Export")}
          {f("exempt", "Exempt")}
        </div>
      </Group>
    </>
  );
}

function Data({ boot }: { boot: Boot }) {
  const { say, open } = useApp();
  const sample = boot.prefs.sample;
  return (
    <>
      <Group title="Where your books are" note="Everything stays on this computer. Nothing is uploaded.">
        <p className="flex items-center gap-3">
          <code
            data-copy
            className="min-w-0 grow truncate border border-rule bg-sheet px-2.5 py-[5px] font-mono text-[12px]"
          >
            {boot.dataDir}
          </code>
          <Button icon={FolderOpen} onClick={() => void act(() => api.openDataFolder())}>
            Open folder
          </Button>
        </p>
      </Group>
      <Group
        title="Backup"
        note="One ZIP with the books, every issued PDF and XML, your receipts, and CSV lists that open without Billwright. Keep a copy on another drive."
      >
        <div className="flex gap-2">
          <Button
            look="seal"
            icon={Save}
            onClick={() =>
              void act(
                () => api.exportAll(),
                (to) => to && say(`Backup saved as ${to}`),
              )
            }
          >
            Export everything
          </Button>
          <Button
            icon={Upload}
            onClick={() =>
              open({
                kind: "ask",
                title: "Open a backup",
                text: "Billwright continues with the books in the backup. Your current books are not deleted; they stay in the data folder.",
                yes: "Choose backup",
                run: () =>
                  void act(
                    () => api.restoreAll(),
                    async (done) => {
                      if (!done) return;
                      await reboot();
                      say("Backup opened");
                    },
                  ),
              })
            }
          >
            Restore a backup
          </Button>
        </div>
      </Group>
      <Group
        title="Sample books"
        note="An invented studio with clients, invoices and expenses, kept apart from your own books."
      >
        <div className="flex gap-2">
          <Button onClick={() => void switchBooks(!sample)}>
            {sample ? "Go to my own books" : "Open the sample books"}
          </Button>
          {sample && (
            <Button
              look="quiet"
              icon={RotateCcw}
              onClick={() =>
                open({
                  kind: "ask",
                  title: "Start the sample again",
                  text: "Everything you changed in the sample books is deleted. Your own books are not touched.",
                  yes: "Reset sample",
                  run: () =>
                    void act(
                      () => api.resetSample(),
                      () => void reboot().then(() => say("The sample is as it was")),
                    ),
                })
              }
            >
              Reset sample
            </Button>
          )}
        </div>
      </Group>
    </>
  );
}

function About({ boot }: { boot: Boot }) {
  const open = useApp((s) => s.open);
  return (
    <>
      <Group title="Appearance">
        <div className="w-[220px]">
          <Pick
            label="Appearance"
            value={boot.prefs.theme}
            options={[
              { value: "system", label: "As the system" },
              { value: "light", label: "Light" },
              { value: "dark", label: "Dark" },
            ]}
            onChange={(t: Theme) =>
              void act(
                () => api.setTheme(t),
                () => void reboot(),
              )
            }
          />
        </div>
      </Group>
      <Group title={`Billwright ${boot.version}`}>
        <div className="max-w-[66ch] space-y-2.5">
          <p>
            Billwright makes e-invoices after EN 16931 as XRechnung and ZUGFeRD / Factur-X, and checks them
            against the rules listed in its documentation. It is not certified by anyone.{" "}
            <b>It is not tax advice</b>, and not legal advice either.
          </p>
          <p>
            It creates files and does not transmit them. Where the law asks for a platform, as France does for
            invoices between businesses, hand the file to your certified platform.
          </p>
          <p className="text-muted">
            Set in Libertinus, by the Libertinus Project, under the SIL Open Font License.
          </p>
          <p className="text-muted">
            Made by Waseem Anjum,{" "}
            <button
              type="button"
              className="underline underline-offset-2 hover:text-ox"
              onClick={() => void act(() => api.openWebsite())}
            >
              fabwaseem.com
            </button>
            . Copyright © 2026 Waseem Anjum. Free software under the GNU Affero General Public License,
            version 3, without any warranty.{" "}
            <button
              type="button"
              className="underline underline-offset-2 hover:text-ox"
              onClick={() => void act(() => api.openSource())}
            >
              Source code
            </button>
          </p>
        </div>
        <div className="mt-4 flex gap-2">
          <Button onClick={() => open({ kind: "shortcuts" })}>Keyboard shortcuts</Button>
          <Button onClick={() => void act(() => api.openLegal(true))}>Licence</Button>
          <Button onClick={() => void act(() => api.openLegal(false))}>Licences of others</Button>
        </div>
      </Group>
    </>
  );
}
