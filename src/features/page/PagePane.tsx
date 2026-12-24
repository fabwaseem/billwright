// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import {
  ArrowLeft,
  Copy,
  FileCheck2,
  FileCode2,
  FileDown,
  FileMinus2,
  FileText,
  Mail,
  MoreHorizontal,
  PanelRight,
  PenLine,
  Redo2,
  Repeat,
  Stamp,
  Trash2,
  Undo2,
} from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { Bones, Button, Failed, Scroll } from "@/components/ui/basics";
import { type Act, Drop } from "@/components/ui/overlay";
import { Pages, useFit } from "@/components/ui/Pages";
import { act, useDocument, view } from "@/lib/data";
import { isZero } from "@/lib/format";
import { type Area, api, type Full, message, type Paper, type View } from "@/lib/ipc";
import { KINDS } from "@/lib/options";
import { cmd } from "@/lib/platform";
import { screenOf, useApp } from "@/lib/store";
import { Checks, Details, Story } from "./Inspector";
import { Sheet } from "./Sheet";
import { useDraft } from "./useDraft";

export function PagePane({ id }: { id: string }) {
  const q = useDocument(id);
  if (q.isPending) return <Bones />;
  if (q.isError) return <Failed text={message(q.error)} retry={() => void q.refetch()} />;
  const f = q.data;
  return f.row.status === "draft" ? <Writing key={id} full={f} /> : <Finished key={id} full={f} />;
}

function Bar({ children, title, sub }: { children: ReactNode; title: string; sub?: ReactNode }) {
  const back = useApp((s) => s.goBack);
  return (
    <header className="flex h-[46px] shrink-0 items-center gap-2 border-rule border-b bg-ledger pr-3 pl-2">
      <Button look="quiet" icon={ArrowLeft} hint="Back to the list" keys="Esc" onClick={back} />
      <h1 className="truncate font-serif text-lg">{title}</h1>
      {sub && <span className="truncate text-muted text-sm">{sub}</span>}
      <div className="ml-auto flex shrink-0 items-center gap-1.5">{children}</div>
    </header>
  );
}

/** Desk with the page on it, and the side panel. */
function Desk({
  side,
  children,
  bar,
  ask = 0,
}: {
  /** Counts up when something in the panel must be seen. */ ask?: number;
  side: ReactNode;
  children: ReactNode;
  bar: ReactNode;
}) {
  const [width, setWidth] = useState(() => Number(view.get("inspector")) || 304);
  // On a narrow window the page comes first; the panel waits until it is asked for.
  const [chosen, setChosen] = useState<boolean | null>(null);
  const shown = chosen ?? (view.get("inspector-open") !== "no" && innerWidth >= 1160);
  const toggle = useCallback(() => {
    setChosen(!shown);
    if (innerWidth >= 1160) view.set("inspector-open", shown ? "no" : "yes");
  }, [shown]);
  useEffect(() => {
    if (ask) setChosen(true);
  }, [ask]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (cmd(e) && e.key === "\\") {
        e.preventDefault();
        toggle();
      }
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, [toggle]);
  return (
    <div className="flex h-full flex-col">
      {bar}
      <div className="flex min-h-0 grow">
        <div className="relative min-w-0 grow">
          {children}
          <Button
            look="quiet"
            icon={PanelRight}
            hint={shown ? "Hide the side panel" : "Show the side panel"}
            keys="Ctrl+\"
            aria-pressed={shown}
            className="absolute top-2 right-4 z-[3]"
            onClick={toggle}
          />
        </div>
        {shown && (
          <aside
            className="relative shrink-0 border-rule border-l bg-ledger"
            style={{ width }}
            aria-label="Details"
          >
            {/* biome-ignore lint/a11y/useSemanticElements: a focusable splitter, not a rule */}
            <div
              role="separator"
              aria-label="Resize the side panel"
              aria-orientation="vertical"
              aria-valuenow={width}
              tabIndex={0}
              className="absolute inset-y-0 -left-[3px] z-[2] w-[6px] cursor-col-resize hover:bg-edge/40 focus-visible:bg-ox focus-visible:outline-none"
              onKeyDown={(e) => {
                const d = e.key === "ArrowLeft" ? 16 : e.key === "ArrowRight" ? -16 : 0;
                if (!d) return;
                e.preventDefault();
                const w = Math.max(260, Math.min(460, width + d));
                setWidth(w);
                view.set("inspector", String(w));
              }}
              onPointerDown={(e) => {
                const x = e.clientX;
                let w = width;
                const on = (m: PointerEvent) => {
                  w = Math.max(260, Math.min(460, width + x - m.clientX));
                  setWidth(w);
                };
                const up = () => {
                  removeEventListener("pointermove", on);
                  view.set("inspector", String(Math.round(w)));
                };
                addEventListener("pointermove", on);
                addEventListener("pointerup", up, { once: true });
              }}
            />
            {side}
          </aside>
        )}
      </div>
    </div>
  );
}

function Tabs<T extends string>({
  value,
  onChange,
  tabs,
}: {
  value: T;
  onChange: (v: T) => void;
  tabs: [T, ReactNode][];
}) {
  return (
    <div role="tablist" className="flex h-[38px] shrink-0 gap-5 border-rule border-b px-4">
      {tabs.map(([k, l]) => (
        <button
          key={k}
          type="button"
          role="tab"
          aria-selected={value === k}
          className={`-mb-px border-b-2 px-0.5 ${value === k ? "border-ox" : "border-transparent text-muted hover:text-ink"}`}
          onClick={() => onChange(k)}
        >
          {l}
        </button>
      ))}
    </div>
  );
}

const usePapers = (id: string, full: Full): Act[] => {
  const say = useApp((s) => s.say);
  const save = (p: Paper) => () =>
    void act(
      () => api.saveDocument(id, p),
      (to) => to && say(`Saved as ${to}`),
    );
  return [
    {
      label: "Save PDF",
      icon: FileDown,
      keys: "Ctrl+S",
      run: save("pdf"),
      note: full.row.kind === "quote" ? undefined : "With the e-invoice data inside",
    },
    ...(full.row.kind === "quote"
      ? []
      : ([
          { label: "Save XRechnung, CII", icon: FileCode2, run: save("xrechnungCii") },
          { label: "Save XRechnung, UBL", icon: FileCode2, run: save("xrechnungUbl") },
        ] satisfies Act[])),
    { label: "Open in PDF viewer", icon: FileText, run: () => void act(() => api.openPdf(id)) },
  ];
};

function Writing({ full }: { full: Full }) {
  const id = full.row.id;
  const d = useDraft(full);
  const { open, say, go } = useApp();
  const [mode, setMode] = useState<"write" | "proof">("write");
  const [tab, setTab] = useState<"details" | "checks">("details");
  const [ask, setAsk] = useState(0);
  const [flag, setFlag] = useState<Area | null>(null);
  const [proof, setProof] = useState<View | null>(null);
  const { ref, scale } = useFit(1.2, 84);
  const kind = d.doc.kind;
  const quote = kind === "quote";
  const errors = d.ev?.report.errors ?? 0;

  const showProof = useCallback(async () => {
    if (mode === "proof") {
      setMode("write");
      return;
    }
    if (!(await d.flush())) return;
    try {
      setProof(await api.proof(id));
      setMode("proof");
    } catch (e) {
      useApp.getState().warn(message(e));
    }
  }, [mode, d.flush, id]);

  const finish = useCallback(async () => {
    // Lines begun but never written on do not belong on the document.
    const lines = d.latest.current.doc.lines;
    const written = lines.filter((l) => l.name.trim() || l.description.trim() || !isZero(l.unitPrice));
    const some = written.length > 0 && written.length < lines.length;
    if (some) d.change({ lines: written });
    if (!(await d.flush())) return;
    if (quote) {
      await act(
        () => api.sendQuote(id),
        (no) => say(`Quote ${no} is ready to send`),
      );
      return;
    }
    // The checks beside the page run a moment behind the typing, so ask again.
    const now = d.latest.current;
    const checked = await act(() => api.evaluate(now.doc, now.format));
    if (!checked) return;
    if (checked.report.errors > 0) {
      setTab("checks");
      setAsk((n) => n + 1);
      return;
    }
    if (await d.flush()) open({ kind: "issue", id });
  }, [d.flush, d.change, d.latest, quote, id, open, say]);

  const discard = () =>
    void act(
      async () => {
        await d.flush();
        await api.deleteDraft(id);
        go({ screen: screenOf(kind) });
      },
      () => say("Draft deleted", { label: "Undo", run: () => void act(() => api.restoreDraft(id)) }),
    );

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!cmd(e) || e.altKey || useApp.getState().sheet || useApp.getState().palette) return;
      const key = e.key.toLowerCase();
      if (key === "z" && !e.shiftKey) d.undo();
      else if (key === "y" || (key === "z" && e.shiftKey)) d.redo();
      else if (key === "p") void showProof();
      else if (key === "enter" && e.shiftKey) void finish();
      else if (key === "s")
        void d.flush().then((ok) => ok && say("Saved. Drafts save themselves as you write."));
      else return;
      e.preventDefault();
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  }, [d.undo, d.redo, d.flush, showProof, finish, say]);

  useEffect(() => {
    if (!flag) return;
    document.querySelector(".paper .flag")?.scrollIntoView({ block: "center", behavior: "smooth" });
    const t = setTimeout(() => setFlag(null), 2600);
    return () => clearTimeout(t);
  }, [flag]);

  return (
    <Desk
      ask={ask}
      bar={
        <Bar
          title={`${KINDS[kind]} ${d.doc.number}`}
          sub={
            d.saving === "saved"
              ? "Draft, saved"
              : d.saving === "failed"
                ? "Draft, not saved"
                : "Draft, saving"
          }
        >
          <Button
            look="quiet"
            icon={Undo2}
            hint="Undo"
            keys="Ctrl+Z"
            disabled={!d.canUndo}
            onClick={d.undo}
          />
          <Button
            look="quiet"
            icon={Redo2}
            hint="Redo"
            keys="Ctrl+Y"
            disabled={!d.canRedo}
            onClick={d.redo}
          />
          <Button
            look="quiet"
            icon={mode === "proof" ? PenLine : FileText}
            hint={mode === "proof" ? "Go back to writing" : "See the real PDF"}
            keys="Ctrl+P"
            onClick={() => void showProof()}
          >
            {mode === "proof" ? "Write" : "Proof"}
          </Button>
          <Drop
            align="end"
            trigger={<Button look="quiet" icon={MoreHorizontal} aria-label="More" />}
            acts={[
              {
                label: "Duplicate",
                icon: Copy,
                run: () =>
                  void act(
                    async () => {
                      await d.flush();
                      return api.duplicate(id);
                    },
                    (n) => go({ screen: screenOf(kind), id: n }),
                  ),
              },
              {
                label: "Repeat regularly",
                icon: Repeat,
                off: kind === "creditNote" || kind === "deposit",
                run: () =>
                  void act(
                    async () => {
                      await d.flush();
                      return api.planFrom(id);
                    },
                    (plan) => open({ kind: "recurring", plan }),
                  ),
              },
              "line",
              { label: "Delete draft", icon: Trash2, off: d.doc.number !== "", run: discard },
            ]}
          />
          <Button
            look="seal"
            icon={quote ? FileCheck2 : Stamp}
            hint={quote ? "Gives it a number and closes it for editing" : "Gives it its number and locks it"}
            keys="Ctrl+Shift+Enter"
            onClick={() => void finish()}
          >
            {quote ? "Finish quote" : kind === "creditNote" ? "Issue credit note" : "Issue invoice"}
          </Button>
        </Bar>
      }
      side={
        <div className="flex h-full flex-col">
          {!quote && (
            <Tabs
              value={tab}
              onChange={setTab}
              tabs={[
                ["details", "Details"],
                [
                  "checks",
                  errors > 0 ? (
                    <>
                      Checks <b className="text-ox">{errors}</b>
                    </>
                  ) : (
                    "Checks"
                  ),
                ],
              ]}
            />
          )}
          <div className="min-h-0 grow overflow-y-auto">
            {tab === "details" || quote ? (
              <Details draft={d} />
            ) : (
              d.ev && (
                <Checks
                  report={d.ev.report}
                  onShow={(a) => {
                    if (a === "seller") {
                      go({ screen: "settings", tab: "business" });
                      return;
                    }
                    setMode("write");
                    setFlag(a);
                  }}
                />
              )
            )}
          </div>
        </div>
      }
    >
      <Scroll ref={ref} label="The page" className="h-full py-8">
        {mode === "proof" && proof ? (
          <Pages view={proof} scale={scale} />
        ) : (
          <div style={{ zoom: scale }} className="mx-auto w-[794px]">
            <Sheet draft={d} flag={flag} />
          </div>
        )}
      </Scroll>
    </Desk>
  );
}

function Finished({ full }: { full: Full }) {
  const { row } = full;
  const id = row.id;
  const { open, go, warn, sealed, seal } = useApp();
  const [v, setV] = useState<View | null>(null);
  const [error, setError] = useState("");
  const { ref, scale } = useFit(1.2, 84);
  const papers = usePapers(id, full);
  const quote = row.kind === "quote";
  const screen = screenOf(row.kind);

  const load = useCallback(() => {
    setError("");
    api.proof(id).then(setV, (e) => setError(message(e)));
  }, [id]);
  useEffect(load, [load]);
  useEffect(() => {
    if (sealed !== id) return;
    const t = setTimeout(() => seal(null), 3200);
    return () => clearTimeout(t);
  }, [sealed, id, seal]);

  const mail = useCallback(
    (level: number) =>
      void api.draftMail(id, level).then(
        (m) => open({ kind: "mail", id, level, mail: m }),
        (e) => warn(message(e)),
      ),
    [id, open, warn],
  );
  const credit = () =>
    void act(
      () => api.creditNote(id),
      (n) => go({ screen, id: n }),
    );
  const state = (s: string) => () => void act(() => api.setQuote(id, s));

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!cmd(e) || e.altKey || e.shiftKey || useApp.getState().sheet) return;
      const first = papers[0];
      if (e.key === "s" && first && first !== "line") first.run();
      else if (e.key === "e") mail(0);
      else return;
      e.preventDefault();
    };
    addEventListener("keydown", k);
    return () => removeEventListener("keydown", k);
  });

  const next = Math.min(3, row.reminders + 1);
  return (
    <Desk
      bar={
        <Bar title={`${KINDS[row.kind]} ${row.number}`} sub={row.client}>
          {quote && row.status !== "declined" && (
            <Drop
              align="end"
              trigger={<Button>Turn into…</Button>}
              acts={[
                {
                  label: "Invoice",
                  note: "Deposits already invoiced are deducted",
                  run: () =>
                    void act(
                      () => api.invoiceFromQuote(id),
                      (n) => go({ screen: "invoices", id: n }),
                    ),
                },
                {
                  label: "Deposit invoice…",
                  note: "A share of the quote, paid up front",
                  run: () => open({ kind: "deposit", id }),
                },
              ]}
            />
          )}
          {row.status === "overdue" && (
            <Button icon={Mail} onClick={() => mail(next)}>
              {next === 1 ? "Remind" : next === 2 ? "Second reminder" : "Final reminder"}
            </Button>
          )}
          <Drop align="end" trigger={<Button icon={FileDown}>Save</Button>} acts={papers} />
          <Drop
            align="end"
            trigger={<Button look="quiet" icon={MoreHorizontal} aria-label="More" />}
            acts={
              quote
                ? [
                    { label: "Mark as accepted", off: row.status === "accepted", run: state("accepted") },
                    { label: "Mark as declined", off: row.status === "declined", run: state("declined") },
                    { label: "Mark as sent", off: row.status === "sent", run: state("sent") },
                    "line",
                    {
                      label: "Revise",
                      icon: PenLine,
                      note: "Opens it for editing under the same number",
                      run: state("draft"),
                    },
                    {
                      label: "Duplicate",
                      icon: Copy,
                      run: () =>
                        void act(
                          () => api.duplicate(id),
                          (n) => go({ screen, id: n }),
                        ),
                    },
                  ]
                : [
                    ...(row.kind === "creditNote"
                      ? []
                      : ([
                          {
                            label: "Correct with a credit note",
                            icon: FileMinus2,
                            off: row.status === "credited",
                            run: credit,
                          },
                        ] satisfies Act[])),
                    {
                      label: "Duplicate",
                      icon: Copy,
                      run: () =>
                        void act(
                          () => api.duplicate(id),
                          (n) => go({ screen, id: n }),
                        ),
                    },
                    {
                      label: "Repeat regularly",
                      icon: Repeat,
                      off: row.kind !== "invoice",
                      run: () =>
                        void act(
                          () => api.planFrom(id),
                          (plan) => open({ kind: "recurring", plan }),
                        ),
                    },
                  ]
            }
          />
          <Button
            look="seal"
            icon={Mail}
            hint="Write a message in your mail program"
            keys="Ctrl+E"
            onClick={() => mail(0)}
          >
            {row.sent ? "Send again" : "Send"}
          </Button>
        </Bar>
      }
      side={
        <div className="h-full overflow-y-auto">
          <Story full={full} />
        </div>
      }
    >
      <Scroll ref={ref} label="The page" className="h-full py-8">
        {error ? (
          <Failed text={error} retry={load} />
        ) : v ? (
          <Pages view={v} scale={scale} stamp={sealed === id} />
        ) : (
          <div
            className="mx-auto bg-[#fff] shadow-[var(--paper-lift)]"
            style={{ width: 794 * scale, height: 1123 * scale }}
            role="status"
            aria-label="Drawing the page"
          />
        )}
      </Scroll>
    </Desk>
  );
}
