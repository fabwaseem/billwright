// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ContextMenu } from "@base-ui/react/context-menu";
import { Dialog } from "@base-ui/react/dialog";
import { Menu } from "@base-ui/react/menu";
import { type LucideIcon, X } from "lucide-react";
import { type ReactElement, type ReactNode, useEffect, useRef, useState } from "react";
import { useApp } from "@/lib/store";
import { Button, Keys } from "./basics";

export function Modal({
  title,
  onClose,
  children,
  footer,
  width = 460,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  width?: number;
}) {
  const popup = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  // Dialogs here leave the page at once, so the focus is given back by hand.
  const [from] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(
    () => () => {
      setTimeout(() => {
        const at = document.activeElement;
        if (at && at !== document.body) return;
        if (from?.isConnected && from !== document.body) from.focus();
        else document.querySelector<HTMLElement>("[data-book]")?.focus();
      });
    },
    [from],
  );
  return (
    <Dialog.Root open onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Backdrop className="fixed inset-0 z-40 bg-[#1a120a]/35 transition-opacity duration-150 data-[ending-style]:opacity-0 data-[starting-style]:opacity-0" />
        <Dialog.Popup
          ref={popup}
          initialFocus={() =>
            body.current?.querySelector<HTMLElement>("[autofocus],input,textarea,[role=combobox]") ??
            popup.current
          }
          style={{ width }}
          className="popup fixed top-1/2 left-1/2 z-40 flex max-h-[86vh] max-w-[calc(100vw-48px)] -translate-x-1/2 -translate-y-1/2 flex-col !translate-none [transform:translate(-50%,-50%)]"
        >
          <div className="flex items-center justify-between py-3 pr-3 pl-6">
            <Dialog.Title className="font-serif text-xl">{title}</Dialog.Title>
            <Button look="quiet" icon={X} aria-label="Close" onClick={onClose} />
          </div>
          <div ref={body} className="min-h-0 overflow-y-auto px-6 pt-1 pb-5">
            {children}
          </div>
          {footer && <div className="flex justify-end gap-2 border-rule border-t px-6 py-3">{footer}</div>}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export type Act =
  { label: string; run: () => void; icon?: LucideIcon; keys?: string; off?: boolean; note?: string } | "line";

function Entries({ acts, kit: K }: { acts: Act[]; kit: typeof Menu | typeof ContextMenu }) {
  return acts.map((a, i) =>
    a === "line" ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: separators have no identity
      <K.Separator key={i} className="my-1 h-px bg-rule" />
    ) : (
      <K.Item key={a.label} className="option" disabled={a.off} onClick={a.run}>
        {a.icon ? (
          <a.icon size={15} strokeWidth={1.6} className="shrink-0 text-muted" aria-hidden />
        ) : (
          <span className="w-[15px]" />
        )}
        <span className="grow">
          {a.label}
          {a.note && <span className="block text-muted text-sm">{a.note}</span>}
        </span>
        {a.keys && <Keys text={a.keys} />}
      </K.Item>
    ),
  );
}

export function Drop({
  trigger,
  acts,
  align = "start",
}: {
  trigger: ReactElement;
  acts: Act[];
  align?: "start" | "end";
}) {
  return (
    <Menu.Root>
      <Menu.Trigger render={trigger} />
      <Menu.Portal>
        <Menu.Positioner sideOffset={4} align={align} className="z-50">
          <Menu.Popup className="popup min-w-[210px] max-w-[340px] py-1">
            <Entries acts={acts} kit={Menu} />
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}

export function RightClick({ acts, children }: { acts: Act[]; children: ReactElement }) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger render={children} />
      <ContextMenu.Portal>
        <ContextMenu.Positioner className="z-50">
          <ContextMenu.Popup className="popup min-w-[210px] py-1">
            <Entries acts={acts} kit={ContextMenu} />
          </ContextMenu.Popup>
        </ContextMenu.Positioner>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}

export function Notes() {
  const { notes, drop } = useApp();
  return (
    <div
      aria-live="polite"
      className="pointer-events-none fixed right-5 bottom-5 z-50 flex w-[380px] flex-col gap-2"
    >
      {notes.map((n) => (
        <div
          key={n.id}
          role={n.bad ? "alert" : "status"}
          className="popup enter pointer-events-auto flex items-start gap-3 py-2 pr-2 pl-4"
        >
          <span className={`grow py-[5px] ${n.bad ? "text-ox" : ""}`}>{n.text}</span>
          {n.action && (
            <Button
              look="quiet"
              className="underline underline-offset-2"
              onClick={() => {
                n.action?.run();
                drop(n.id);
              }}
            >
              {n.action.label}
            </Button>
          )}
          <Button look="quiet" icon={X} aria-label="Dismiss" onClick={() => drop(n.id)} />
        </div>
      ))}
    </div>
  );
}
