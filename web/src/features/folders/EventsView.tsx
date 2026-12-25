import { useEffect, useMemo, useRef, type MutableRefObject } from 'react';
import { FolderOpen, Images, Search, X } from 'lucide-react';
import type { FolderItem } from '../../api/types';
import { decodeThumbHashUrl } from '../../lib/thumbhash';

interface EventsViewProps {
  folders: FolderItem[];
  isLoading: boolean;
  search: string;
  onSearchChange: (value: string) => void;
  yearFilter: number | null;
  onYearFilterChange: (value: number | null) => void;
  scrollTopRef: MutableRefObject<number>;
  onSelectFolder: (folderId: number) => void;
}

export function EventsView({
  folders,
  isLoading,
  search,
  onSearchChange,
  yearFilter,
  onYearFilterChange,
  scrollTopRef,
  onSelectFolder,
}: EventsViewProps) {
  const scrollContainerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const el = scrollContainerRef.current;
    if (!el || isLoading || folders.length === 0) return;
    const targetTop = scrollTopRef.current;
    if (targetTop <= 0) return;
    const raf = window.requestAnimationFrame(() => {
      el.scrollTop = targetTop;
    });
    return () => window.cancelAnimationFrame(raf);
  }, [isLoading, folders.length, scrollTopRef]);

  const years = useMemo(() => {
    const set = new Set<number>();
    for (const f of folders) {
      if (f.year && f.year > 0) set.add(f.year);
    }
    return Array.from(set).sort((a, b) => b - a);
  }, [folders]);

  const filteredFolders = useMemo(() => {
    const q = search.trim().toLowerCase();
    return folders.filter((f) => {
      if (yearFilter !== null && (f.year ?? 0) !== yearFilter) return false;
      if (q && !f.name.toLowerCase().includes(q) && !f.path.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [folders, search, yearFilter]);

  const groupedByYear = useMemo(() => {
    const map = new Map<number, FolderItem[]>();
    for (const f of filteredFolders) {
      const yr = f.year ?? 0;
      const list = map.get(yr);
      if (list) list.push(f);
      else map.set(yr, [f]);
    }
    return Array.from(map.entries()).sort((a, b) => b[0] - a[0]);
  }, [filteredFolders]);

  if (isLoading) {
    return (
      <div className="min-h-0 flex-1 overflow-y-auto px-3 py-3 sm:px-6 sm:py-4">
        <div className="mx-auto grid max-w-7xl grid-cols-2 gap-3 sm:grid-cols-2 sm:gap-4 lg:grid-cols-3 xl:grid-cols-4">
          {Array.from({ length: 8 }).map((_, i) => (
            <div key={i} className="aspect-[16/10] animate-pulse rounded-2xl bg-zinc-900" />
          ))}
        </div>
      </div>
    );
  }

  if (folders.length === 0) {
    return (
      <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
        <FolderOpen className="h-10 w-10 text-zinc-500" />
        <p className="text-sm text-zinc-400">No folders published yet.</p>
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      {/* Docked search + year pill bar (stays locked below top header on iPad) */}
      <div className="safe-px shrink-0 border-b border-zinc-800/70 bg-[#0a0a0c]/95 px-3 py-2.5 backdrop-blur-xl sm:px-6">
        <div className="mx-auto flex max-w-7xl flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
          <div className="relative flex-1 sm:max-w-xs">
            <Search className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
            <input
              type="search"
              value={search}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder={`Filter ${folders.length} events or folders…`}
              className="w-full rounded-xl border border-zinc-800 bg-zinc-900/90 py-2 pr-8 pl-8 text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-amber-400/60 focus:outline-none sm:py-1.5"
            />
            {search && (
              <button
                type="button"
                aria-label="Clear event filter"
                onClick={() => onSearchChange('')}
                className="absolute top-1/2 right-2.5 -translate-y-1/2 text-zinc-500 hover:text-zinc-200"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          {years.length > 1 && (
            <div className="no-scrollbar flex items-center gap-1.5 overflow-x-auto pb-0.5">
              <button
                type="button"
                onClick={() => onYearFilterChange(null)}
                className={`shrink-0 rounded-full border px-3 py-1 text-xs font-medium transition ${
                  yearFilter === null
                    ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                    : 'border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200'
                }`}
              >
                All ({folders.length})
              </button>
              {years.map((yr) => (
                <button
                  key={yr}
                  type="button"
                  onClick={() => onYearFilterChange(yearFilter === yr ? null : yr)}
                  className={`shrink-0 rounded-full border px-3 py-1 text-xs font-medium transition ${
                    yearFilter === yr
                      ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                      : 'border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200'
                  }`}
                >
                  {yr}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      <div
        ref={scrollContainerRef}
        onScroll={(e) => {
          scrollTopRef.current = e.currentTarget.scrollTop;
        }}
        className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-3 pt-4 pb-24 sm:px-6 sm:pb-16"
      >
        <div className="mx-auto max-w-7xl space-y-6">
          {groupedByYear.length === 0 ? (
          <div className="py-12 text-center text-sm text-zinc-400">
            No matching folders for "{search}".
          </div>
        ) : (
          groupedByYear.map(([year, items]) => (
            <section key={year}>
              <div className="mb-2.5 flex items-baseline gap-2 sm:mb-3">
                <h2 className="text-lg font-semibold tracking-tight text-zinc-100 sm:text-xl">
                  {year > 0 ? year : 'Other'}
                </h2>
                <span className="text-xs text-zinc-500">
                  {items.length} {items.length === 1 ? 'event' : 'events'}
                </span>
              </div>

              <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-2 sm:gap-4 lg:grid-cols-3 xl:grid-cols-4">
                {items.map((folder) => {
                  const placeholder = decodeThumbHashUrl(folder.cover_thumbhash);
                  return (
                    <button
                      key={folder.id}
                      type="button"
                      onClick={() => onSelectFolder(folder.id)}
                      className="group relative overflow-hidden rounded-xl border border-zinc-800/80 bg-zinc-900/70 text-left transition hover:border-amber-400/50 hover:shadow-xl sm:rounded-2xl"
                    >
                      <div className="relative aspect-[16/10] w-full overflow-hidden bg-zinc-900">
                        {placeholder && (
                          <img
                            src={placeholder}
                            alt=""
                            aria-hidden="true"
                            className="absolute inset-0 h-full w-full object-cover"
                          />
                        )}
                        {folder.cover_thumb_url ? (
                          <img
                            src={folder.cover_thumb_url}
                            alt={folder.name}
                            loading="lazy"
                            className="relative h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                          />
                        ) : (
                          <div className="flex h-full items-center justify-center text-zinc-600">
                            <Images className="h-8 w-8" />
                          </div>
                        )}
                        <div className="absolute inset-0 bg-gradient-to-t from-black/85 via-black/20 to-transparent" />
                        <div className="absolute inset-x-2 bottom-2 flex items-end justify-between gap-1.5 sm:inset-x-3 sm:bottom-2.5 sm:gap-2">
                          <div className="min-w-0">
                            <div className="truncate text-xs font-semibold text-white sm:text-sm">
                              {folder.name}
                            </div>
                            <div className="hidden truncate text-[11px] text-zinc-300/80 sm:block">
                              {folder.path}
                            </div>
                          </div>
                          <span className="shrink-0 rounded-full bg-black/60 px-1.5 py-0.5 text-[10px] font-medium text-zinc-200 backdrop-blur-sm sm:px-2 sm:text-[11px]">
                            {folder.photo_count.toLocaleString()}
                          </span>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </section>
          ))
        )}
        </div>
      </div>
    </div>
  );
}
