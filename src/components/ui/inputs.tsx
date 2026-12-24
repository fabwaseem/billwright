// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Popover } from "@base-ui/react/popover";
import { CalendarDays, ChevronLeft, ChevronRight } from "lucide-react";
import {
  type InputHTMLAttributes,
  type TextareaHTMLAttributes,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { addDays, calendar, monthName, readDate, shiftMonth, short, today, valid } from "@/lib/dates";
import { num, readNumber } from "@/lib/format";

type Base = Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange">;

export function Text({
  value,
  onChange,
  className = "field",
  ...rest
}: Base & { value: string; onChange: (v: string) => void }) {
  return (
    <input
      type="text"
      className={className}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      autoComplete="off"
      {...rest}
    />
  );
}

/** Grows with what is written in it. */
export function Area({
  value,
  onChange,
  className = "field",
  ...rest
}: Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "value" | "onChange"> & {
  value: string;
  onChange: (v: string) => void;
}) {
  const ref = useRef<HTMLTextAreaElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the height follows the text
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.height = "0";
    el.style.height = `${el.scrollHeight + (el.offsetHeight - el.clientHeight)}px`;
  }, [value]);
  return (
    <textarea
      ref={ref}
      rows={1}
      className={className}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      {...rest}
    />
  );
}

/**
 * A decimal, kept as text while typing and as an exact decimal string once read.
 * A value that is no number stays visible and marked; the last good one is kept.
 */
export function Num({
  value,
  onChange,
  className = "field num",
  show = num,
  min = 2,
  blankZero,
  ...rest
}: Base & {
  value: string;
  onChange: (v: string) => void;
  show?: (dec: string, min: number) => string;
  min?: number;
  blankZero?: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const typed = useRef(false);
  const read = draft === null ? value : readNumber(draft);
  const idle = blankZero && /^0*(\.0*)?$/.test(value) ? "" : show(value, min);
  return (
    <input
      type="text"
      inputMode="decimal"
      className={className}
      value={draft ?? idle}
      aria-invalid={read === null || undefined}
      autoComplete="off"
      onFocus={(e) => {
        setDraft(idle.replace(/[\u00a0\u202f]/g, ""));
        const el = e.target;
        typed.current = false;
        // Digits typed before the next frame must not be selected, or the one after would replace them.
        requestAnimationFrame(() => !typed.current && el.select());
      }}
      onChange={(e) => {
        typed.current = true;
        setDraft(e.target.value);
        const n = readNumber(e.target.value);
        if (n !== null) onChange(n);
      }}
      onBlur={() => setDraft(null)}
      {...rest}
    />
  );
}

/** Typed or picked. Shows the date as `show` prints it. */
export function DateIn({
  value,
  onChange,
  label,
  className = "field",
  show = short,
  placeholder = "None",
  bare,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
  className?: string;
  show?: (s: string) => string;
  placeholder?: string;
  bare?: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [month, setMonth] = useState((valid(value) ? value : today()).slice(0, 7));
  const ref = useRef<HTMLInputElement>(null);
  const commit = () => {
    if (draft === null) return;
    const d = readDate(draft);
    if (d !== null) onChange(d);
    setDraft(null);
  };
  const step = (n: number) => {
    const d = addDays(valid(value) ? value : today(), n);
    setMonth(d.slice(0, 7));
    setDraft(null);
    onChange(d);
  };
  return (
    <Popover.Root
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) setMonth((valid(value) ? value : today()).slice(0, 7));
      }}
    >
      <span className="relative block">
        <input
          ref={ref}
          type="text"
          aria-label={label}
          className={className}
          value={draft ?? (value ? show(value) : "")}
          placeholder={placeholder}
          autoComplete="off"
          aria-invalid={(draft !== null && readDate(draft) === null) || undefined}
          onFocus={(e) => e.target.select()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            else if (e.key === "ArrowUp") step(1);
            else if (e.key === "ArrowDown") {
              if (e.altKey) setOpen(true);
              else step(-1);
            } else return;
            e.preventDefault();
          }}
        />
        <Popover.Trigger
          tabIndex={-1}
          aria-label={`${label}: open calendar`}
          className={`absolute inset-y-0 flex items-center text-muted hover:text-ink ${bare ? "-right-[22px] opacity-0 [span:hover>&]:opacity-100" : "right-2"}`}
        >
          <CalendarDays size={14} strokeWidth={1.6} aria-hidden />
        </Popover.Trigger>
      </span>
      <Popover.Portal>
        <Popover.Positioner sideOffset={5} align="end" className="z-50">
          <Popover.Popup className="popup w-[248px] p-3" finalFocus={ref}>
            <div className="mb-2 flex items-center justify-between">
              <button
                type="button"
                className="btn btn-quiet !w-7 !px-0"
                aria-label="Month before"
                onClick={() => setMonth(shiftMonth(month, -1))}
              >
                <ChevronLeft size={15} aria-hidden />
              </button>
              <span className="font-serif">{monthName(month)}</span>
              <button
                type="button"
                className="btn btn-quiet !w-7 !px-0"
                aria-label="Month after"
                onClick={() => setMonth(shiftMonth(month, 1))}
              >
                <ChevronRight size={15} aria-hidden />
              </button>
            </div>
            <div className="grid grid-cols-7 text-center text-muted text-xs">
              {["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map((d) => (
                <span key={d}>{d}</span>
              ))}
            </div>
            <div className="mt-1 grid grid-cols-7">
              {calendar(month).map((d) => (
                <button
                  type="button"
                  key={d}
                  aria-label={short(d)}
                  aria-pressed={d === value}
                  className={`h-7 rounded-sm text-sm tabular-nums hover:bg-hover ${
                    d === value ? "!bg-seal text-on-seal" : d.startsWith(month) ? "" : "text-muted opacity-60"
                  } ${d === today() && d !== value ? "font-bold text-ox" : ""}`}
                  onClick={() => {
                    setDraft(null);
                    onChange(d);
                    setOpen(false);
                  }}
                >
                  {Number(d.slice(8))}
                </button>
              ))}
            </div>
            <div className="mt-2 flex justify-between border-rule border-t pt-2">
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => {
                  onChange(today());
                  setOpen(false);
                }}
              >
                Today
              </button>
              <button
                type="button"
                className="btn btn-quiet"
                onClick={() => {
                  onChange("");
                  setOpen(false);
                }}
              >
                Clear
              </button>
            </div>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
