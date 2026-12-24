// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { type CSSProperties, useState } from "react";
import { Button, Field } from "@/components/ui/basics";
import { Text } from "@/components/ui/inputs";
import { Pick } from "@/components/ui/pick";
import { BankForm } from "@/features/settings/Settings";
import { reboot } from "@/lib/data";
import { api, type Boot, message, type Profile } from "@/lib/ipc";
import { COUNTRIES, VAT_PRESETS } from "@/lib/options";
import { useApp } from "@/lib/store";
import { switchBooks } from "@/shell/books";

const LANG: Record<string, Profile["language"]> = { DE: "de", AT: "de", CH: "de", FR: "fr" };

const SERIES: Record<string, [string, string, string]> = { de: ["RE", "GS", "AN"], fr: ["F", "AV", "D"] };

/** What a business in this country usually starts with. */
function habits(p: Profile, country: string): Profile {
  const language = LANG[country] ?? "en";
  const [i, c, q] = SERIES[language] ?? ["INV", "CN", "Q"];
  return {
    ...p,
    language,
    vatRates: VAT_PRESETS[country] ?? ["0"],
    numbering: {
      ...p.numbering,
      invoice: `${i}-{YYYY}-{NNNN}`,
      creditNote: `${c}-{YYYY}-{NNNN}`,
      quote: `${q}-{YYYY}-{NNNN}`,
    },
    seller: { ...p.seller, address: { ...p.seller.address, country } },
  };
}

/** First run: the letterhead is written on the sheet it will be printed on. */
export function Welcome({ boot }: { boot: Boot }) {
  const { go, warn } = useApp();
  const [p, setP] = useState<Profile>(() => {
    const guess = navigator.language.slice(-2).toUpperCase();
    const country =
      boot.profile.seller.address.country ||
      (COUNTRIES.slice(0, 28).some((c) => c.value === guess) ? guess : "DE");
    return habits(boot.profile, country);
  });
  const [busy, setBusy] = useState(false);
  const s = p.seller;
  const at = (x: Partial<typeof s.address>) =>
    setP({ ...p, seller: { ...s, address: { ...s.address, ...x } } });
  const start = async () => {
    setBusy(true);
    try {
      await api.saveProfile(p);
      const id = await api.newDocument("invoice", "");
      await reboot();
      go({ screen: "invoices", id });
    } catch (e) {
      warn(message(e));
      setBusy(false);
    }
  };
  const small = p.treatment === "smallBusiness";
  return (
    <main className="h-full overflow-y-auto px-8 py-8">
      <form
        className="paper mx-auto !min-h-0 !w-[720px] !px-[64px] !pt-[46px] !pb-[40px] select-text"
        style={{ "--accent": p.accent, fontFamily: "var(--font-sans)" } as CSSProperties}
        onSubmit={(e) => {
          e.preventDefault();
          void start();
        }}
      >
        <input
          // biome-ignore lint/a11y/noAutofocus: the first question of the first run
          autoFocus
          aria-label="Business name"
          placeholder="Your business name"
          className="w text-center !text-[33px] leading-[44px]"
          style={{ fontFamily: "var(--font-display)" }}
          value={s.name}
          onChange={(e) => setP({ ...p, seller: { ...s, name: e.target.value } })}
        />
        <div className="mt-2 h-[5px] border-t-[1.5px] border-b-[0.5px]" style={{ borderColor: p.accent }} />
        <p className="mt-6 mb-6 max-w-[60ch]">
          This becomes your letterhead. Only the name is needed to begin. The rest is asked for when an
          invoice needs it, and you can change it all in Settings.
        </p>
        <div className="grid grid-cols-6 gap-3">
          <Field label="Street and number" className="col-span-6">
            <Text value={s.address.line1} onChange={(line1) => at({ line1 })} />
          </Field>
          <Field label="Postcode" className="col-span-2">
            <Text value={s.address.postcode} onChange={(postcode) => at({ postcode })} />
          </Field>
          <Field label="City" className="col-span-2">
            <Text value={s.address.city} onChange={(city) => at({ city })} />
          </Field>
          <Field label="Country" className="col-span-2">
            <Pick
              label="Country"
              value={s.address.country}
              options={COUNTRIES}
              onChange={(country) => setP(habits(p, country))}
            />
          </Field>
          <Field label="VAT ID" className="col-span-2">
            <Text
              value={s.vatId}
              onChange={(v) => setP({ ...p, seller: { ...s, vatId: v.replace(/\s/g, "").toUpperCase() } })}
            />
          </Field>
          <Field label="Tax number" className="col-span-2">
            <Text value={s.taxNumber} onChange={(taxNumber) => setP({ ...p, seller: { ...s, taxNumber } })} />
          </Field>
          <Field label="E-mail" className="col-span-2">
            <Text
              type="email"
              value={s.email}
              onChange={(email) => setP({ ...p, seller: { ...s, email } })}
            />
          </Field>
        </div>
        <div className="mt-3">
          <BankForm p={p} set={(x) => setP({ ...p, ...x })} />
        </div>
        <label className="mt-4 flex items-start gap-2">
          <input
            type="checkbox"
            className="mt-[3px] size-[14px]"
            checked={small}
            onChange={(e) => setP({ ...p, treatment: e.target.checked ? "smallBusiness" : "domestic" })}
          />
          <span>
            I charge no VAT as a small business
            <span className="block text-muted text-sm">
              In Germany § 19 UStG, in France art. 293 B du CGI
            </span>
          </span>
        </label>
        <div className="mt-7 flex items-center gap-3">
          <Button type="submit" look="seal" className="!h-[34px] !px-5" busy={busy} disabled={!s.name.trim()}>
            Write the first invoice
          </Button>
          <Button look="quiet" className="!h-[34px]" onClick={() => void switchBooks(true)}>
            Look around with sample books
          </Button>
        </div>
      </form>
      <p className="mx-auto mt-5 w-[720px] text-muted text-sm">
        Everything stays on this computer. Billwright is free, asks for no account and sends nothing. It gives
        no tax advice.
      </p>
    </main>
  );
}
