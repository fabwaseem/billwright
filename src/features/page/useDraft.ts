// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useCallback, useEffect, useRef, useState } from "react";
import { cache, refresh } from "@/lib/data";
import { api, type Doc, type Evaluation, type Format, type Full, message } from "@/lib/ipc";
import { useApp } from "@/lib/store";
import { onFlush } from "@/shell/books";

type Snap = { doc: Doc; clientId: string; format: Format };
export type Draft = ReturnType<typeof useDraft>;

const SAVE_AFTER = 350;

/** One draft on the page: live edits, undo, autosave, and totals worked out in Rust. */
export function useDraft(full: Full) {
  const id = full.row.id;
  const [now, setNow] = useState<Snap>({
    doc: full.document,
    clientId: full.row.clientId,
    format: full.format,
  });
  const [ev, setEv] = useState<Evaluation | null>(null);
  const [saving, setSaving] = useState<"saved" | "waiting" | "failed">("saved");
  const past = useRef<Snap[]>([]);
  const future = useRef<Snap[]>([]);
  const last = useRef<{ tag: string; at: number }>({ tag: "", at: 0 });
  const latest = useRef(now);
  const dirty = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const turn = useRef(0);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const save = useCallback(async () => {
    if (!dirty.current) return true;
    dirty.current = false;
    const s = latest.current;
    try {
      await api.saveDraft(id, s.doc, s.clientId, s.format);
      if (!dirty.current) setSaving("saved");
      return true;
    } catch (e) {
      dirty.current = true;
      setSaving("failed");
      useApp.getState().warn(`Your last change is not saved yet. ${message(e)}`);
      return false;
    }
  }, [id]);

  /** Saves go one after the other: an older one must never arrive last, and "saved" means the last one is. */
  const flush = useCallback(() => {
    clearTimeout(timer.current);
    const mine = queue.current.then(save);
    queue.current = mine;
    return mine;
  }, [save]);

  const put = useCallback(
    (s: Snap) => {
      latest.current = s;
      setNow(s);
      dirty.current = true;
      setSaving("waiting");
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void flush(), SAVE_AFTER);
    },
    [flush],
  );

  /** Edits with the same tag in quick succession undo together. */
  const change = useCallback(
    (patch: Partial<Doc> | ((d: Doc) => Doc), tag = "") => {
      const t = Date.now();
      if (!tag || last.current.tag !== tag || t - last.current.at > 900) {
        past.current = [...past.current, latest.current].slice(-200);
      }
      last.current = { tag, at: t };
      future.current = [];
      const d = latest.current.doc;
      put({ ...latest.current, doc: typeof patch === "function" ? patch(d) : { ...d, ...patch } });
    },
    [put],
  );

  const setFormat = useCallback(
    (format: Format) => {
      past.current = [...past.current, latest.current];
      put({ ...latest.current, format });
    },
    [put],
  );

  const setClient = useCallback(
    async (clientId: string) => {
      try {
        const sent = latest.current;
        const r = await api.withClient(sent.doc, clientId);
        // Only what the client changes is taken over. What was typed meanwhile stays.
        const news = Object.entries(r.document).filter(
          ([k, v]) => JSON.stringify(v) !== JSON.stringify(sent.doc[k as keyof Doc]),
        );
        past.current = [...past.current, latest.current];
        future.current = [];
        put({
          doc: { ...latest.current.doc, ...Object.fromEntries(news) },
          clientId,
          format: r.format,
        });
      } catch (e) {
        useApp.getState().warn(message(e));
      }
    },
    [put],
  );

  const step = useCallback(
    (from: typeof past, to: typeof past) => {
      const s = from.current.at(-1);
      if (!s) return;
      from.current = from.current.slice(0, -1);
      to.current = [...to.current, latest.current];
      last.current = { tag: "", at: 0 };
      put(s);
    },
    [put],
  );
  const undo = useCallback(() => step(past, future), [step]);
  const redo = useCallback(() => step(future, past), [step]);

  useEffect(() => {
    const mine = ++turn.current;
    api
      .evaluate(now.doc, now.format)
      .then((e) => mine === turn.current && setEv(e))
      .catch((e) => mine === turn.current && useApp.getState().warn(message(e)));
  }, [now.doc, now.format]);

  useEffect(() => onFlush(flush), [flush]);

  // Leaving the page saves what is still waiting.
  useEffect(
    () => () => {
      void flush().then(() => {
        cache.removeQueries({ queryKey: ["books", "document", id], type: "inactive" });
        void refresh();
      });
    },
    [flush, id],
  );

  return {
    ...now,
    latest,
    ev,
    saving,
    change,
    setFormat,
    setClient,
    undo,
    redo,
    canUndo: past.current.length > 0,
    canRedo: future.current.length > 0,
    flush,
  };
}
