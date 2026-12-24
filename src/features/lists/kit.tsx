// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Search } from "lucide-react";
import type { ReactNode } from "react";
import { Text } from "@/components/ui/inputs";

/** Head of a list screen: name, search, actions. */
export function Head({
  title,
  find,
  setFind,
  children,
  side,
}: {
  title: string;
  find?: string;
  setFind?: (v: string) => void;
  children?: ReactNode;
  side?: ReactNode;
}) {
  return (
    <header className="flex h-[58px] shrink-0 items-center gap-3 pr-4 pl-[18px]">
      <h1 className="shrink-0 font-serif text-xl">{title}</h1>
      {side}
      <div className="ml-auto flex items-center gap-2">
        {setFind && (
          <div className="relative w-[210px]">
            <Search
              size={14}
              className="pointer-events-none absolute top-[8px] left-2.5 text-muted"
              aria-hidden
            />
            <Text
              type="search"
              data-find
              className="field !pl-8"
              aria-label={`Search ${title.toLowerCase()}`}
              placeholder="Search"
              value={find ?? ""}
              onChange={setFind}
              onKeyDown={(e) => {
                if (e.key === "Escape" && find) {
                  e.stopPropagation();
                  setFind("");
                } else if (e.key === "ArrowDown" || e.key === "Enter") {
                  e.preventDefault();
                  document.querySelector<HTMLElement>("[data-book]")?.focus();
                }
              }}
            />
          </div>
        )}
        {children}
      </div>
    </header>
  );
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
/** Every word must appear somewhere, accents ignored. */
export const matches = (find: string, ...fields: string[]) => {
  const hay = fold(fields.join(" "));
  return fold(find)
    .split(/\s+/)
    .every((w) => hay.includes(w));
};
export const byText = (a: string, b: string) =>
  a.localeCompare(b, undefined, { sensitivity: "base", numeric: true });

export function Filters<T extends string>({
  value,
  onChange,
  options,
}: {
  value: T;
  onChange: (v: T) => void;
  options: { value: T; label: string; count?: number }[];
}) {
  return (
    <fieldset className="flex h-[34px] shrink-0 items-stretch gap-5 px-[18px]" aria-label="Show">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          aria-pressed={value === o.value}
          className={`border-b-2 ${value === o.value ? "border-ox text-ink" : "border-transparent text-muted hover:text-ink"}`}
          onClick={() => onChange(o.value)}
        >
          {o.label}{" "}
          {o.count !== undefined && <span className="ml-1 text-muted text-sm tabular-nums">{o.count}</span>}
        </button>
      ))}
    </fieldset>
  );
}
