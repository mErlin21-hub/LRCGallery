import { useMemo, useRef, useState } from 'react';
import type { TimelineBucket } from '../../api/types';
import { formatYm } from '../../lib/format';

interface TimelineScrubberProps {
  buckets: TimelineBucket[];
  activeYm?: number;
  onSelectYm: (ym: number | undefined) => void;
}

export function TimelineScrubber({ buckets, activeYm, onSelectYm }: TimelineScrubberProps) {
  const trackRef = useRef<HTMLDivElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [previewIdx, setPreviewIdx] = useState<number | null>(null);

  const yearMarkers = useMemo(() => {
    const seen = new Set<number>();
    const markers: { year: number; index: number }[] = [];
    buckets.forEach((b, i) => {
      const yr = Math.floor(b.ym / 100);
      if (!seen.has(yr)) {
        seen.add(yr);
        markers.push({ year: yr, index: i });
      }
    });
    return markers;
  }, [buckets]);

  if (buckets.length <= 1) return null;

  const indexFromClientY = (clientY: number) => {
    const el = trackRef.current;
    if (!el) return 0;
    const rect = el.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientY - rect.top) / Math.max(1, rect.height)));
    return Math.round(ratio * (buckets.length - 1));
  };

  const previewBucket = previewIdx !== null ? buckets[previewIdx] : null;
  const previewPct =
    previewIdx !== null && buckets.length > 1
      ? (previewIdx / (buckets.length - 1)) * 100
      : 0;

  return (
    <div
      ref={trackRef}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        setDragging(true);
        setPreviewIdx(indexFromClientY(e.clientY));
      }}
      onPointerMove={(e) => {
        if (dragging || e.pointerType === 'mouse') {
          setPreviewIdx(indexFromClientY(e.clientY));
        }
      }}
      onPointerUp={(e) => {
        const idx = indexFromClientY(e.clientY);
        const target = buckets[idx];
        setDragging(false);
        setPreviewIdx(null);
        if (target) {
          onSelectYm(activeYm === target.ym ? undefined : target.ym);
        }
      }}
      onPointerLeave={() => {
        if (!dragging) setPreviewIdx(null);
      }}
      className="fixed top-[calc(env(safe-area-inset-top,0px)+5rem)] right-1 bottom-6 z-20 hidden w-7 touch-none select-none flex-col items-end justify-between py-2 sm:right-2 sm:flex"
      title="Drag to jump to any month"
    >
      {/* Track line */}
      <div className="pointer-events-none absolute top-2 right-1.5 bottom-2 w-0.5 rounded-full bg-zinc-800/80" />

      {/* Year ticks */}
      {yearMarkers.map((m) => {
        const pct = (m.index / Math.max(1, buckets.length - 1)) * 100;
        const isActiveYear = activeYm !== undefined && Math.floor(activeYm / 100) === m.year;
        return (
          <div
            key={m.year}
            style={{ top: `${pct}%` }}
            className={`pointer-events-none absolute right-2.5 -translate-y-1/2 rounded px-1 text-[10px] font-medium transition-colors ${
              isActiveYear
                ? 'bg-amber-400/20 text-amber-300'
                : 'text-zinc-500 hover:text-zinc-300'
            }`}
          >
            {String(m.year).slice(-2)}
          </div>
        );
      })}

      {/* Floating pill while dragging / hovering */}
      {previewBucket && (
        <div
          style={{ top: `${previewPct}%` }}
          className="pointer-events-none absolute right-9 -translate-y-1/2 whitespace-nowrap rounded-xl border border-zinc-700 bg-zinc-900/95 px-3 py-1.5 text-xs shadow-xl backdrop-blur-md"
        >
          <span className="font-semibold text-zinc-100">{formatYm(previewBucket.ym)}</span>
          <span className="ml-2 text-zinc-400">{previewBucket.count.toLocaleString()}</span>
        </div>
      )}
    </div>
  );
}
