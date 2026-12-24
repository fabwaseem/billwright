// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Autocomplete } from "@base-ui/react/autocomplete";
import { Select } from "@base-ui/react/select";
import { Check, ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import type { Option } from "@/lib/options";

export function Pick<T extends string>({
  value,
  options,
  onChange,
  label,
  className = "field",
  disabled,
  show,
  bare,
}: {
  value: T;
  options: Option<T>[];
  onChange: (v: T) => void;
  label: string;
  className?: string;
  disabled?: boolean;
  show?: (v: T) => ReactNode;
  bare?: boolean;
}) {
  return (
    <Select.Root value={value} onValueChange={(v) => v != null && onChange(v as T)} disabled={disabled}>
      <Select.Trigger
        aria-label={label}
        className={`${className} flex items-center justify-between gap-2 text-left`}
      >
        <span className="truncate">
          {show ? show(value) : (options.find((o) => o.value === value)?.label ?? value)}
        </span>
        {!bare && <ChevronDown size={13} className="shrink-0 text-muted" aria-hidden />}
      </Select.Trigger>
      <Select.Portal>
        <Select.Positioner sideOffset={3} alignItemWithTrigger={false} className="z-50">
          <Select.Popup className="popup max-h-[min(340px,var(--available-height))] min-w-[var(--anchor-width)] max-w-[360px] overflow-y-auto py-1">
            {options.map((o) => (
              <Select.Item key={o.value} value={o.value} className="option justify-between">
                <span>
                  <Select.ItemText>{o.label}</Select.ItemText>
                  {o.hint && <span className="block text-muted text-sm">{o.hint}</span>}
                </span>
                <Select.ItemIndicator>
                  <Check size={14} aria-hidden />
                </Select.ItemIndicator>
              </Select.Item>
            ))}
          </Select.Popup>
        </Select.Positioner>
      </Select.Portal>
    </Select.Root>
  );
}

/** A text field that suggests known entries but accepts anything. */
export function Suggest<T>({
  value,
  items,
  text,
  detail,
  onChange,
  onPick,
  label,
  placeholder,
  className = "field",
  footer,
  onNew,
}: {
  value: string;
  items: T[];
  text: (i: T) => string;
  detail?: (i: T) => string;
  onChange: (v: string) => void;
  onPick: (i: T) => void;
  label: string;
  placeholder?: string;
  className?: string;
  footer?: ReactNode;
  /** Enter on a name that matches nothing. */
  onNew?: () => void;
}) {
  return (
    <Autocomplete.Root
      items={items}
      value={value}
      itemToStringValue={text}
      openOnInputClick
      limit={40}
      onValueChange={(v, d) => {
        if (d.reason === "item-press") {
          const hit = items.find((i) => text(i) === v);
          if (hit) onPick(hit);
        } else onChange(v);
      }}
    >
      <Autocomplete.Input
        aria-label={label}
        placeholder={placeholder}
        className={className}
        spellCheck={false}
        onKeyDown={(e) => {
          const v = value.trim().toLowerCase();
          if (e.key === "Enter" && onNew && v && !items.some((i) => text(i).toLowerCase().includes(v))) {
            e.preventDefault();
            onNew();
          }
        }}
      />
      <Autocomplete.Portal>
        <Autocomplete.Positioner sideOffset={4} align="start" className="z-50">
          <Autocomplete.Popup
            className={`popup w-[max(var(--anchor-width),280px)] max-w-[420px]${footer ? "" : " data-[empty]:hidden"}`}
          >
            <Autocomplete.List className="max-h-[260px] overflow-y-auto py-1 data-[empty]:hidden">
              {(i: T) => (
                <Autocomplete.Item
                  key={text(i) + (detail?.(i) ?? "")}
                  value={i}
                  className="option justify-between"
                >
                  <span className="truncate">{text(i)}</span>
                  {detail && <span className="num shrink-0 text-muted text-sm">{detail(i)}</span>}
                </Autocomplete.Item>
              )}
            </Autocomplete.List>
            {footer}
          </Autocomplete.Popup>
        </Autocomplete.Positioner>
      </Autocomplete.Portal>
    </Autocomplete.Root>
  );
}
