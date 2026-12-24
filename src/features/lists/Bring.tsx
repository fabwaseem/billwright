// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useMemo, useState } from "react";
import { Button } from "@/components/ui/basics";
import { Text } from "@/components/ui/inputs";
import { Modal } from "@/components/ui/overlay";
import { act } from "@/lib/data";
import { api, type People } from "@/lib/ipc";
import { country } from "@/lib/options";
import { useApp } from "@/lib/store";
import { matches } from "./kit";

export const bringClients = () =>
  act(
    () => api.choosePeople(),
    (list) => list && useApp.getState().open({ kind: "people", list }),
  );

const MANY = 200;

/** Clients read from a file: a look before anything is added. */
export function PeopleSheet({ list, close }: { list: People; close: () => void }) {
  const [on, setOn] = useState(() => new Set(list.people.flatMap((p, i) => (p.known ? [] : [i]))));
  const [find, setFind] = useState("");
  const [busy, setBusy] = useState(false);
  const say = useApp((s) => s.say);
  const known = list.people.filter((p) => p.known).length;
  const shown = useMemo(
    () =>
      list.people
        .map((p, i) => ({ ...p, i }))
        .filter((p) => matches(find, p.party.name, p.party.contactName, p.party.address.city, p.party.email)),
    [list, find],
  );
  const set = (i: number, yes: boolean) =>
    setOn((s) => {
      const n = new Set(s);
      if (yes) n.add(i);
      else n.delete(i);
      return n;
    });
  const add = async () => {
    setBusy(true);
    await act(
      () => api.addPeople(list.people.filter((_, i) => on.has(i)).map((p) => p.party)),
      (ids) => {
        close();
        say(`${ids.length} client${ids.length === 1 ? "" : "s"} added`, {
          label: "Undo",
          run: () => void act(() => api.deleteRecords(ids)),
        });
      },
    );
    setBusy(false);
  };
  return (
    <Modal
      width={820}
      title={`${list.people.length} contact${list.people.length === 1 ? "" : "s"} found`}
      onClose={close}
      footer={
        <>
          <Button look="quiet" onClick={close}>
            Cancel
          </Button>
          <Button look="seal" busy={busy} disabled={on.size === 0} onClick={() => void add()}>
            Add {on.size} client{on.size === 1 ? "" : "s"}
          </Button>
        </>
      }
    >
      <p className="mb-3 text-muted">
        From {list.fileName}.
        {known > 0 && ` ${known} of them ${known === 1 ? "is" : "are"} here already and left out.`} Where the
        file names no country, yours is used. Anything missing can be added when an invoice needs it.
      </p>
      <div className="mb-2 flex items-center gap-2">
        <div className="w-[260px]">
          <Text
            type="search"
            aria-label="Search contacts"
            placeholder="Search"
            value={find}
            onChange={setFind}
          />
        </div>
        <Button look="quiet" onClick={() => setOn((s) => new Set([...s, ...shown.map((p) => p.i)]))}>
          Choose all
        </Button>
        <Button
          look="quiet"
          onClick={() => setOn((s) => new Set([...s].filter((i) => !shown.some((p) => p.i === i))))}
        >
          Choose none
        </Button>
      </div>
      <ul className="max-h-[46vh] overflow-y-auto border-ink border-t">
        {shown.slice(0, MANY).map((p) => (
          <li key={p.i} className="border-rule border-b">
            <label className="grid min-h-[36px] grid-cols-[20px_minmax(0,1.3fr)_minmax(0,1.1fr)_minmax(0,1fr)] items-center gap-3 py-1 hover:bg-hover">
              <input
                type="checkbox"
                className="size-[14px]"
                checked={on.has(p.i)}
                onChange={(e) => set(p.i, e.target.checked)}
              />
              <span className="truncate">
                {p.party.name}
                {p.known && <span className="ml-2 text-muted text-sm">here already</span>}
              </span>
              <span className="truncate text-muted">
                {[p.party.address.postcode, p.party.address.city].filter(Boolean).join(" ")}
                {p.party.address.country && `, ${country(p.party.address.country)}`}
              </span>
              <span className="truncate text-muted">{p.party.vatId || p.party.email}</span>
            </label>
          </li>
        ))}
        {shown.length === 0 && <li className="py-3 text-muted">Nobody matches “{find}”.</li>}
      </ul>
      {shown.length > MANY && (
        <p className="mt-2 text-muted text-sm">
          The first {MANY} are shown. Search to see others. Everyone chosen is added.
        </p>
      )}
    </Modal>
  );
}
