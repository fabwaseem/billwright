// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Tooltip } from "@base-ui/react/tooltip";
import type { LucideIcon } from "lucide-react";
import type { ButtonHTMLAttributes, ReactElement, ReactNode, Ref } from "react";
import { shown } from "@/lib/platform";

/** A hint on hover or focus, with its shortcut if it has one. */
export function Hint({ text, keys, children }: { text: string; keys?: string; children: ReactElement }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner sideOffset={6} className="z-50">
          <Tooltip.Popup className="popup max-w-64 px-2 py-1 text-xs">
            {text}
            {keys && <Keys text={keys} />}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export function Keys({ text }: { text: string }) {
  return <kbd className="ml-2 font-sans text-xs text-muted">{shown(text)}</kbd>;
}

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  look?: "plain" | "seal" | "quiet";
  icon?: LucideIcon;
  hint?: string;
  keys?: string;
  busy?: boolean;
};

export function Button({
  look = "plain",
  icon: Icon,
  hint,
  keys,
  busy,
  className = "",
  children,
  disabled,
  ...rest
}: ButtonProps) {
  const b = (
    <button
      type="button"
      aria-label={children ? undefined : hint}
      aria-busy={busy || undefined}
      disabled={disabled || busy}
      className={`btn ${look === "seal" ? "btn-seal" : look === "quiet" ? "btn-quiet" : ""} ${
        children ? "" : "!w-[30px] !px-0"
      } ${className}`}
      {...rest}
    >
      {Icon && <Icon size={15} strokeWidth={1.6} aria-hidden />}
      {children}
    </button>
  );
  return hint ? (
    <Hint text={hint} keys={keys}>
      {b}
    </Hint>
  ) : (
    b
  );
}

export function Field({
  label,
  note,
  error,
  children,
  className = "",
}: {
  label: string;
  note?: ReactNode;
  error?: string | null;
  children: ReactNode;
  className?: string;
}) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the control is passed in as a child
    <label className={`block ${className}`}>
      <span className="mb-1 block text-sm text-muted">{label}</span>
      {children}
      {error ? (
        <span role="alert" className="mt-1 block text-sm text-ox">
          {error}
        </span>
      ) : (
        note && <span className="mt-1 block text-sm text-muted">{note}</span>
      )}
    </label>
  );
}

export function Check({
  checked,
  onChange,
  children,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  children: ReactNode;
}) {
  return (
    <label className="flex min-h-[28px] items-start gap-2 py-1">
      <input
        type="checkbox"
        className="mt-[3px] size-[14px]"
        checked={checked}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span>{children}</span>
    </label>
  );
}

/** Nothing here yet: says what belongs here and offers the way to start. */
export function Blank({
  title,
  children,
  action,
}: {
  title: string;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="flex h-full flex-col items-start justify-start px-[12%] pt-[13vh]">
      <h2 className="font-serif text-xl">{title}</h2>
      <p className="mt-2 max-w-[52ch] text-muted">{children}</p>
      {action && <div className="mt-5 flex gap-2">{action}</div>}
    </div>
  );
}

export function Failed({ text, retry }: { text: string; retry: () => void }) {
  return (
    <Blank title="This could not be opened" action={<Button onClick={retry}>Try again</Button>}>
      {text}
    </Blank>
  );
}

export function Bones({ rows = 9 }: { rows?: number }) {
  return (
    <div role="status" aria-label="Loading">
      {Array.from({ length: rows }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: placeholders never move
        <div key={i} className="flex h-[36px] items-center gap-6 border-rule border-b px-[18px]">
          <div className="bone h-[10px] w-24" />
          <div className="bone h-[10px]" style={{ width: `${22 + ((i * 37) % 30)}%` }} />
          <div className="bone ml-auto h-[10px] w-20" />
        </div>
      ))}
    </div>
  );
}

/** An area that scrolls and can be reached with Tab, so the arrow keys move it too. */
export function Scroll({
  label,
  className = "",
  children,
  ref,
}: {
  label: string;
  className?: string;
  children: ReactNode;
  ref?: Ref<HTMLElement>;
}) {
  return (
    <section
      ref={ref}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: arrow keys must be able to scroll it
      tabIndex={0}
      aria-label={label}
      className={`overflow-y-auto -outline-offset-2 ${className}`}
    >
      {children}
    </section>
  );
}
