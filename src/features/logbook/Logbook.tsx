// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { CircleCheck, Copy, OctagonAlert, ShieldCheck } from "lucide-react";
import { useRef, useState } from "react";
import { Blank, Bones, Button, Failed } from "@/components/ui/basics";
import { Head } from "@/features/lists/kit";
import { stamp } from "@/lib/dates";
import { money } from "@/lib/format";
import { api, type Entry, message, type Verification } from "@/lib/ipc";
import { useApp } from "@/lib/store";

const EVENT: Record<string, string> = {
  issued: "Issued",
  payment: "Payment",
  "payment removed": "Payment removed",
};

export function Logbook() {
  const q = useQuery({ queryKey: ["books", "log"], queryFn: () => api.logbook() });
  const { say, warn } = useApp();
  const [v, setV] = useState<Verification | null>(null);
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const rows = (q.data ?? []).toReversed();
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => 36,
    overscan: 10,
  });
  const check = () => {
    setBusy(true);
    api
      .verify()
      .then(setV, (e) => warn(message(e)))
      .finally(() => setBusy(false));
  };
  if (q.isPending) return <Bones />;
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  const head = q.data.at(-1)?.hash;
  return (
    <div className="flex h-full flex-col">
      <Head title="Logbook">
        <Button look="seal" icon={ShieldCheck} busy={busy} disabled={rows.length === 0} onClick={check}>
          Check everything
        </Button>
      </Head>
      <div className="shrink-0 border-rule border-t px-[18px] py-4">
        {v ? (
          <div className="flex gap-3" role="status" data-copy>
            {v.problems.length === 0 ? (
              <CircleCheck size={18} strokeWidth={1.6} className="mt-px shrink-0 text-moss" aria-hidden />
            ) : (
              <OctagonAlert size={18} strokeWidth={1.6} className="mt-px shrink-0 text-ox" aria-hidden />
            )}
            <div className="max-h-[200px] overflow-y-auto">
              {v.problems.length === 0 ? (
                <p>
                  Nothing was changed. {v.entries} entries, {v.documents} issued documents and {v.files} files
                  match, and no number is missing.
                </p>
              ) : (
                <>
                  <p>
                    {v.problems.length} thing{v.problems.length > 1 && "s"} do not match. Compare with a
                    backup and keep this list for your accountant.
                  </p>
                  <ul className="mt-2">
                    {v.problems.map((p) => (
                      <li key={p.subject + p.text}>
                        <b>{p.subject}</b> {p.text}
                      </li>
                    ))}
                  </ul>
                </>
              )}
            </div>
          </div>
        ) : (
          <p className="max-w-[86ch] text-muted">
            Every issued document and payment is written here. Each entry seals the one before, so a later
            change shows. The log makes tampering visible. It cannot prevent it.
          </p>
        )}
        {head && (
          <p className="mt-3 flex items-center gap-2 text-muted text-sm" data-copy>
            Latest seal
            <code className="truncate font-mono text-[12px] text-ink">{head}</code>
            <Button
              look="quiet"
              icon={Copy}
              hint="Copy. Kept outside this computer, it proves what the log said today."
              onClick={() => void navigator.clipboard.writeText(head).then(() => say("Seal copied"))}
            />
          </p>
        )}
      </div>
      <div
        ref={box}
        className="min-h-0 grow overflow-y-auto border-ink border-t -outline-offset-2"
        role="log"
        // biome-ignore lint/a11y/noNoninteractiveTabindex: arrow keys must be able to scroll it
        tabIndex={0}
        aria-label="Log entries"
      >
        {rows.length === 0 ? (
          <Blank title="The logbook is empty">
            The first entry appears when you issue your first invoice.
          </Blank>
        ) : (
          <ol className="relative" style={{ height: list.getTotalSize() }}>
            {list.getVirtualItems().map((it) => {
              const e = rows[it.index];
              return e && <Line key={e.seq} e={e} top={it.start} />;
            })}
          </ol>
        )}
      </div>
    </div>
  );
}

function Line({ e, top }: { e: Entry; top: number }) {
  const amount = e.facts.gross ?? e.facts.amount;
  return (
    <li
      className="row absolute inset-x-0 h-[36px] grid-cols-[44px_170px_130px_140px_minmax(80px,1fr)_110px_96px]"
      style={{ top }}
    >
      <span className="num text-muted text-sm">{e.seq}</span>
      <span>{stamp(e.at)}</span>
      <span>{EVENT[e.event] ?? e.event}</span>
      <span>{e.subject}</span>
      <span className="truncate text-muted">{e.facts.client ?? ""}</span>
      <span className="num font-serif text-[15px]">{amount && money(amount, e.facts.currency ?? "")}</span>
      <code className="text-right font-mono text-[11.5px] text-muted" title={e.hash}>
        {e.hash.slice(0, 10)}
      </code>
    </li>
  );
}
