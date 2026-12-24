// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useEffect, useRef, useState } from "react";
import { pageUrl, type View } from "@/lib/ipc";

/** Width a page may take, following the window. */
export function useFit(max: number, margin: number) {
  const ref = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(1);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const o = new ResizeObserver(
      ([e]) => e && setScale(Math.max(0.6, Math.min(max, (e.contentRect.width - margin) / 794))),
    );
    o.observe(el);
    return () => o.disconnect();
  }, [max, margin]);
  return { ref, scale };
}

/** Real PDF pages, drawn by the same file the client gets. */
export function Pages({ view, scale, stamp }: { view: View; scale: number; stamp?: boolean }) {
  const px = scale * 1.3334 * Math.min(3, window.devicePixelRatio || 1);
  return (
    <div className="flex flex-col items-center gap-6">
      {Array.from({ length: view.pages }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: pages keep their order
        <div key={i} className="relative bg-[#fff]" style={{ width: 794 * scale, height: 1123 * scale }}>
          <span className="absolute top-10 left-10 text-[#6b6055]">Drawing page {i + 1}</span>
          <img
            src={pageUrl(view.token, i, Math.ceil(px * 4) / 4)}
            alt={`Page ${i + 1} of ${view.pages}`}
            width={794 * scale}
            height={1123 * scale}
            className="relative shadow-[var(--paper-lift)]"
            style={{ width: 794 * scale, height: 1123 * scale }}
            draggable={false}
          />
          {stamp && i === 0 && <Seal />}
        </div>
      ))}
    </div>
  );
}

function Seal() {
  return (
    <div className="seal pointer-events-none absolute top-[27%] right-[9%] size-[120px]" aria-hidden>
      <img src="/icon.svg" alt="" className="size-full" />
    </div>
  );
}
