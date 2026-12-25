import { useEffect, useMemo, useRef, useState, type MutableRefObject } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import { CheckSquare, Download, ImageOff, Play, X } from 'lucide-react';
import type { PhotoSummary } from '../../api/types';
import { downloadZipArchive } from '../export/exportActions';
import { computeJustifiedRows, type JustifiedRow } from './justifiedLayout';
import { PhotoTile } from './PhotoTile';

interface PhotoGridProps {
  photos: PhotoSummary[];
  isLoading: boolean;
  isFetchingNextPage: boolean;
  hasNextPage: boolean;
  scrollKey: string;
  scrollTopRef: MutableRefObject<number>;
  pendingRestoreScrollRef: MutableRefObject<{ key: string; top: number } | null>;
  onLoadMore: () => void;
  onOpenPhoto: (photoId: number) => void;
  onStartSlideshow: (subsetIds?: number[]) => void;
}

export function PhotoGrid({
  photos,
  isLoading,
  isFetchingNextPage,
  hasNextPage,
  scrollKey,
  scrollTopRef,
  pendingRestoreScrollRef,
  onLoadMore,
  onOpenPhoto,
  onStartSlideshow,
}: PhotoGridProps) {
  const [scrollEl, setScrollEl] = useState<HTMLDivElement | null>(null);
  const [viewportWidth, setViewportWidth] = useState(0);
  const prevScrollKeyRef = useRef<string>(scrollKey);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(() => new Set());
  const [zipBusy, setZipBusy] = useState<'full' | 'view' | null>(null);
  const [zipError, setZipError] = useState<string | null>(null);

  useEffect(() => {
    if (!scrollEl) return;
    const measure = (rawWidth: number) => {
      setViewportWidth(Math.max(260, Math.floor(rawWidth)));
    };
    measure(scrollEl.clientWidth);
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? scrollEl.clientWidth;
      measure(w);
    });
    ro.observe(scrollEl);
    return () => ro.disconnect();
  }, [scrollEl]);

  const isMobile = viewportWidth > 0 && viewportWidth < 640;
  const containerWidth = useMemo(() => {
    if (viewportWidth <= 0) return 0;
    // Mobile hides the right timeline scrubber, so use nearly full width
    return isMobile
      ? Math.max(260, viewportWidth - 8)
      : Math.max(260, viewportWidth - 36);
  }, [viewportWidth, isMobile]);

  const gap = isMobile ? 2 : 6;
  const targetRowHeight = isMobile ? 120 : containerWidth < 1024 ? 185 : 225;

  const rows: JustifiedRow[] = useMemo(() => {
    if (containerWidth <= 0 || photos.length === 0) return [];
    if (isMobile) {
      const cols = 3;
      const tileSize = Math.floor((containerWidth - gap * (cols - 1)) / cols);
      const out: JustifiedRow[] = [];
      let rowIndex = 0;
      for (let i = 0; i < photos.length; i += cols) {
        const tiles = [];
        for (let c = 0; c < cols && i + c < photos.length; c++) {
          tiles.push({
            photo: photos[i + c],
            index: i + c,
            width: tileSize,
            height: tileSize,
          });
        }
        out.push({ rowIndex: rowIndex++, height: tileSize, tiles });
      }
      return out;
    }
    return computeJustifiedRows(photos, containerWidth, targetRowHeight, gap);
  }, [photos, containerWidth, isMobile, targetRowHeight, gap]);

  const rowVirtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollEl,
    estimateSize: (idx) => (rows[idx]?.height ?? targetRowHeight) + gap,
    overscan: 6,
  });

  const virtualItems = rowVirtualizer.getVirtualItems();

  useEffect(() => {
    if (!scrollEl) return;
    const onScroll = () => {
      scrollTopRef.current = scrollEl.scrollTop;
    };
    scrollEl.addEventListener('scroll', onScroll, { passive: true });
    return () => scrollEl.removeEventListener('scroll', onScroll);
  }, [scrollEl, scrollTopRef]);

  useEffect(() => {
    if (!scrollEl) return;
    const pending = pendingRestoreScrollRef.current;
    if (pending && pending.key === scrollKey) {
      if (rows.length === 0) return;
      const raf = window.requestAnimationFrame(() => {
        scrollEl.scrollTop = pending.top;
        scrollTopRef.current = pending.top;
        pendingRestoreScrollRef.current = null;
        prevScrollKeyRef.current = scrollKey;
      });
      return () => window.cancelAnimationFrame(raf);
    }
    if (prevScrollKeyRef.current !== scrollKey) {
      prevScrollKeyRef.current = scrollKey;
      scrollEl.scrollTop = 0;
      scrollTopRef.current = 0;
    }
  }, [scrollEl, scrollKey, rows.length, pendingRestoreScrollRef, scrollTopRef]);

  useEffect(() => {
    if (!hasNextPage || isFetchingNextPage || rows.length === 0) return;
    const last = virtualItems[virtualItems.length - 1];
    if (last && last.index >= rows.length - 8) {
      onLoadMore();
    }
  }, [virtualItems, rows.length, hasNextPage, isFetchingNextPage, onLoadMore]);

  const toggleSelect = (id: number) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleZipExport = async (size: 'full' | 'view') => {
    if (selectedIds.size === 0 || zipBusy) return;
    setZipBusy(size);
    setZipError(null);
    try {
      await downloadZipArchive(
        { photo_ids: Array.from(selectedIds), size },
        `lrcgallery-${selectedIds.size}-${size}.zip`
      );
    } catch (err) {
      setZipError(err instanceof Error ? err.message : 'ZIP export failed');
    } finally {
      setZipBusy(null);
    }
  };

  if (isLoading && photos.length === 0) {
    return (
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="grid grid-cols-3 gap-0.5 p-1 sm:grid-cols-3 sm:gap-2 sm:p-3 md:grid-cols-4 lg:grid-cols-5">
          {Array.from({ length: 15 }).map((_, idx) => (
            <div
              key={idx}
              className="aspect-square animate-pulse rounded bg-zinc-900/90 sm:aspect-[3/2]"
            />
          ))}
        </div>
      </div>
    );
  }

  if (!isLoading && photos.length === 0) {
    return (
      <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
        <div className="rounded-2xl border border-zinc-800 bg-zinc-900/60 p-4 text-zinc-400">
          <ImageOff className="h-8 w-8" />
        </div>
        <h2 className="text-lg font-medium text-zinc-200">No photos match these filters</h2>
        <p className="max-w-md text-sm text-zinc-400">
          Publish photos from Lightroom Classic or clear one of your active filters.
        </p>
      </div>
    );
  }

  return (
    <div className="relative min-h-0 flex-1 overflow-hidden">
      <div
        ref={setScrollEl}
        className="h-full overflow-y-auto overscroll-contain px-1 pt-1 pb-24 sm:px-3 sm:pt-2"
      >
        <div
          style={{
            height: `${rowVirtualizer.getTotalSize()}px`,
            width: `${containerWidth}px`,
            position: 'relative',
          }}
        >
          {virtualItems.map((vRow) => {
            const row = rows[vRow.index];
            if (!row) return null;
            return (
              <div
                key={vRow.key}
                style={{
                  position: 'absolute',
                  top: 0,
                  left: 0,
                  width: `${containerWidth}px`,
                  height: `${row.height}px`,
                  transform: `translateY(${vRow.start}px)`,
                  display: 'flex',
                  gap: `${gap}px`,
                }}
              >
                {row.tiles.map((tile) => (
                  <PhotoTile
                    key={tile.photo.id}
                    photo={tile.photo}
                    width={tile.width}
                    height={tile.height}
                    selected={selectedIds.has(tile.photo.id)}
                    selectionActive={selectedIds.size > 0}
                    square={isMobile}
                    onOpen={onOpenPhoto}
                    onToggleSelect={toggleSelect}
                  />
                ))}
              </div>
            );
          })}
        </div>

        {isFetchingNextPage && (
          <div className="py-6 text-center text-xs text-zinc-400">Loading more photos…</div>
        )}
      </div>

      {/* Floating Multi-Select Action Bar */}
      {selectedIds.size > 0 && (
        <div className="safe-pb pointer-events-none fixed inset-x-0 bottom-20 z-30 flex justify-center px-3 sm:bottom-3">
          <div className="pointer-events-auto flex flex-wrap items-center gap-2 rounded-2xl border border-zinc-700/80 bg-zinc-900/95 px-3.5 py-2.5 shadow-2xl backdrop-blur-xl">
            <span className="mr-1 text-sm font-semibold text-amber-300">
              {selectedIds.size} selected
            </span>

            <button
              type="button"
              onClick={() => handleZipExport('full')}
              disabled={zipBusy !== null}
              className="flex items-center gap-1.5 rounded-xl bg-amber-400 px-3 py-1.5 text-xs font-semibold text-zinc-950 transition hover:bg-amber-300 disabled:opacity-60"
            >
              <Download className="h-3.5 w-3.5" />
              {zipBusy === 'full' ? 'Building ZIP…' : 'ZIP Full'}
            </button>

            <button
              type="button"
              onClick={() => handleZipExport('view')}
              disabled={zipBusy !== null}
              className="flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-700 disabled:opacity-60"
            >
              <Download className="h-3.5 w-3.5" />
              {zipBusy === 'view' ? 'Building ZIP…' : 'ZIP 2K'}
            </button>

            <button
              type="button"
              onClick={() => onStartSlideshow(Array.from(selectedIds))}
              className="flex items-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-700"
            >
              <Play className="h-3.5 w-3.5" />
              Present
            </button>

            <button
              type="button"
              onClick={() => setSelectedIds(new Set(photos.map((p) => p.id)))}
              title="Select all loaded photos"
              className="flex items-center gap-1 rounded-xl border border-zinc-700 bg-zinc-800 px-2.5 py-1.5 text-xs text-zinc-300 hover:bg-zinc-700"
            >
              <CheckSquare className="h-3.5 w-3.5" />
              All ({photos.length})
            </button>

            <button
              type="button"
              aria-label="Clear selection"
              onClick={() => {
                setSelectedIds(new Set());
                setZipError(null);
              }}
              className="rounded-xl p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <X className="h-4 w-4" />
            </button>

            {zipError && <span className="w-full text-xs text-rose-400">{zipError}</span>}
          </div>
        </div>
      )}
    </div>
  );
}
