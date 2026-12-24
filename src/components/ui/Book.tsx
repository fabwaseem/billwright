// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { view } from "@/lib/data";
import { cmd } from "@/lib/platform";
import { type Act, RightClick } from "./overlay";

export type Column<T> = {
  key: string;
  title: string;
  /** CSS grid track. */
  width: string;
  right?: boolean;
  /** Dropped first when the window is narrow. */
  minor?: boolean;
  cell: (row: T) => ReactNode;
  sort?: (a: T, b: T) => number;
};

const ROW = 36;

/**
 * The account book: ruled rows, sortable heads, full keyboard use. Only the visible
 * rows exist in the page, so length does not matter.
 */
export function Book<T>({
  name,
  rows,
  columns,
  id,
  label,
  onOpen,
  onPick,
  first,
  acts,
  onDelete,
  start,
  empty,
}: {
  name: string;
  rows: T[];
  columns: Column<T>[];
  id: (r: T) => string;
  label: (r: T) => string;
  onOpen: (r: T) => void;
  /** With this, choosing a row only shows it beside the list; Enter or a double click opens it. */
  onPick?: (r: T | null) => void;
  /** The row chosen at the start. */
  first?: string | null;
  acts: (r: T) => Act[];
  onDelete?: (r: T) => void;
  start: { key: string; down: boolean };
  empty: ReactNode;
}) {
  const [sort, setSort] = useState(() => {
    const [key, dir] = (view.get(`sort:${name}`) ?? "").split(" ");
    return key && columns.some((c) => c.key === key) ? { key, down: dir === "down" } : start;
  });
  const [chosen, setChosen] = useState<string | null>(first ?? null);
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState(1200);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(([e]) => e && setRoom(e.contentRect.width));
    o.observe(el);
    return () => o.disconnect();
  }, []);

  // Minor columns leave, one by one, until the rest fits.
  const shown = [...columns];
  const least = () => shown.reduce((n, c) => n + 14 + (Number(/\d+/.exec(c.width)?.[0]) || 100), 22);
  while (least() > room) {
    const i = shown.findIndex((c) => c.minor);
    if (i < 0) break;
    shown.splice(i, 1);
  }
  const sorted = useMemo(() => {
    const by = columns.find((c) => c.key === sort.key)?.sort;
    return by ? [...rows].sort((a, b) => (sort.down ? -by(a, b) : by(a, b))) : rows;
  }, [rows, sort, columns]);
  const at = sorted.findIndex((r) => id(r) === chosen);

  const v = useVirtualizer({
    count: sorted.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
    paddingStart: 32,
    scrollPaddingStart: 32,
  });
  const grid = { gridTemplateColumns: shown.map((c) => c.width).join(" ") };

  const move = (to: number) => {
    const i = Math.max(0, Math.min(sorted.length - 1, to));
    const r = sorted[i];
    if (!r) return;
    setChosen(id(r));
    onPick?.(r);
    v.scrollToIndex(i);
  };

  return (
    // biome-ignore lint/a11y/useSemanticElements: a virtual list cannot be a <table>
    <div
      ref={box}
      role="grid"
      aria-label={name}
      aria-rowcount={sorted.length + 1}
      tabIndex={0}
      data-book
      aria-activedescendant={at >= 0 && chosen ? `row-${chosen}` : undefined}
      className="relative h-full overflow-auto focus-visible:outline-none [&:focus-visible_.row[aria-selected=true]]:outline-2 [&:focus-visible_.row[aria-selected=true]]:outline-ox [&:focus-visible_.row[aria-selected=true]]:-outline-offset-2"
      onFocus={() =>
        at < 0 && sorted[0] && box.current?.matches(":focus-visible") && setChosen(id(sorted[0]))
      }
      onKeyDown={(e) => {
        if (e.target !== box.current || cmd(e) || e.altKey) return;
        const page = Math.floor((box.current?.clientHeight ?? 400) / ROW) - 2;
        const row = sorted[at];
        if (e.key === "ArrowDown") move(at + 1);
        else if (e.key === "ArrowUp") move(at - 1);
        else if (e.key === "PageDown") move(at + page);
        else if (e.key === "PageUp") move(at - page);
        else if (e.key === "Home") move(0);
        else if (e.key === "End") move(sorted.length - 1);
        else if (e.key === "Enter" && row) onOpen(row);
        else if (e.key === "Delete" && row && onDelete) onDelete(row);
        else return;
        e.preventDefault();
      }}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: see above */}
      {/* biome-ignore lint/a11y/useFocusableInteractive: the grid itself holds focus */}
      <div
        role="row"
        className="sticky top-0 z-[2] -mb-[32px] grid h-[32px] items-center gap-x-[14px] border-ink border-b bg-ledger px-[18px]"
        style={grid}
      >
        {shown.map((c) => (
          // biome-ignore lint/a11y/useSemanticElements: see above
          // biome-ignore lint/a11y/useFocusableInteractive: the button inside takes focus
          <div
            key={c.key}
            role="columnheader"
            aria-sort={sort.key === c.key ? (sort.down ? "descending" : "ascending") : undefined}
            className={c.right ? "text-right" : ""}
          >
            {c.sort ? (
              <button
                type="button"
                className="inline-flex max-w-full items-center gap-1 text-muted text-sm hover:text-ink"
                onClick={() => {
                  const next = { key: c.key, down: sort.key === c.key ? !sort.down : !!c.right };
                  setSort(next);
                  view.set(`sort:${name}`, `${next.key} ${next.down ? "down" : "up"}`);
                }}
              >
                {c.title}
                {sort.key === c.key &&
                  (sort.down ? <ArrowDown size={12} aria-hidden /> : <ArrowUp size={12} aria-hidden />)}
              </button>
            ) : (
              <span className="text-muted text-sm">{c.title}</span>
            )}
          </div>
        ))}
      </div>
      {sorted.length === 0 ? (
        <div className="absolute inset-x-0 top-[32px] bottom-0">{empty}</div>
      ) : (
        <div className="relative" style={{ height: v.getTotalSize() }}>
          {v.getVirtualItems().map((it) => {
            const r = sorted[it.index];
            if (!r) return null;
            const key = id(r);
            return (
              <RightClick key={key} acts={acts(r)}>
                {/* biome-ignore lint/a11y/useSemanticElements: see above */}
                {/* biome-ignore lint/a11y/useFocusableInteractive: the grid itself holds focus */}
                {/* biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled on the grid */}
                <div
                  role="row"
                  id={`row-${key}`}
                  aria-label={label(r)}
                  aria-rowindex={it.index + 2}
                  aria-selected={key === chosen}
                  className="row absolute inset-x-0"
                  style={{ ...grid, height: ROW, top: it.start }}
                  onClick={() => {
                    setChosen(key);
                    if (onPick) onPick(r);
                    else onOpen(r);
                  }}
                  onDoubleClick={onPick && (() => onOpen(r))}
                  onContextMenu={() => setChosen(key)}
                >
                  {shown.map((c) => (
                    // biome-ignore lint/a11y/useSemanticElements: see above
                    // biome-ignore lint/a11y/useFocusableInteractive: read-only cells
                    <div
                      key={c.key}
                      role="gridcell"
                      className={`truncate ${c.right ? "num font-serif text-[15px]" : ""}`}
                    >
                      {c.cell(r)}
                    </div>
                  ))}
                </div>
              </RightClick>
            );
          })}
        </div>
      )}
    </div>
  );
}
