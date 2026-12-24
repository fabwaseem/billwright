// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Field } from "@/components/ui/basics";
import { Text } from "@/components/ui/inputs";
import { Pick } from "@/components/ui/pick";
import type { Party } from "@/lib/ipc";
import { COUNTRIES, SCHEMES } from "@/lib/options";

/** Name, address and tax details, for clients and for the user's own business. */
export function PartyForm({
  value: p,
  onChange,
  own,
}: {
  value: Party;
  onChange: (p: Party) => void;
  own?: boolean;
}) {
  const set = (x: Partial<Party>) => onChange({ ...p, ...x });
  const at = (x: Partial<Party["address"]>) => set({ address: { ...p.address, ...x } });
  return (
    <div className="grid grid-cols-6 gap-x-3 gap-y-3">
      <Field label={own ? "Business name" : "Name"} className="col-span-6">
        <Text value={p.name} onChange={(name) => set({ name })} autoFocus />
      </Field>
      <Field label="Street and number" className="col-span-4">
        <Text value={p.address.line1} onChange={(line1) => at({ line1 })} />
      </Field>
      <Field label="Building, floor" className="col-span-2">
        <Text value={p.address.line2} onChange={(line2) => at({ line2 })} />
      </Field>
      <Field label="Postcode" className="col-span-2">
        <Text value={p.address.postcode} onChange={(postcode) => at({ postcode })} />
      </Field>
      <Field label="City" className="col-span-2">
        <Text value={p.address.city} onChange={(city) => at({ city })} />
      </Field>
      <Field label="Country" className="col-span-2">
        <Pick
          label="Country"
          value={p.address.country}
          options={COUNTRIES}
          onChange={(country) => at({ country })}
        />
      </Field>
      <Field label="Contact" className="col-span-3">
        <Text value={p.contactName} onChange={(contactName) => set({ contactName })} />
      </Field>
      <Field label="Phone" className="col-span-3">
        <Text value={p.phone} onChange={(phone) => set({ phone })} />
      </Field>
      <Field label="E-mail" className="col-span-3">
        <Text type="email" value={p.email} onChange={(email) => set({ email })} />
      </Field>
      <Field label="VAT ID" className="col-span-3">
        <Text
          value={p.vatId}
          placeholder={p.address.country === "DE" ? "DE999000001" : ""}
          onChange={(v) => set({ vatId: v.replace(/\s/g, "").toUpperCase() })}
        />
      </Field>
      {own && (
        <Field label="Tax number" className="col-span-3">
          <Text value={p.taxNumber} onChange={(taxNumber) => set({ taxNumber })} />
        </Field>
      )}
      <Field label={p.address.country === "FR" ? "SIREN" : "Register number"} className="col-span-3">
        <Text value={p.registrationId} onChange={(registrationId) => set({ registrationId })} />
      </Field>
      <details className="col-span-6" open={p.endpointId !== ""}>
        <summary className="w-fit text-muted hover:text-ink">Electronic address</summary>
        <div className="mt-2 grid grid-cols-6 gap-3">
          <Field label="Kind" className="col-span-2">
            <Pick
              label="Kind of electronic address"
              value={p.endpointScheme || "EM"}
              options={SCHEMES}
              onChange={(endpointScheme) => set({ endpointScheme })}
            />
          </Field>
          <Field
            label="Address"
            className="col-span-4"
            note="Where e-invoices are delivered. Without one, the e-mail address is used."
          >
            <Text value={p.endpointId} onChange={(endpointId) => set({ endpointId })} />
          </Field>
        </div>
      </details>
    </div>
  );
}
