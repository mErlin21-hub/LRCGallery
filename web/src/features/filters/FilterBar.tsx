import { useEffect, useRef, useState } from 'react';
import {
  ArrowLeft,
  ArrowUpDown,
  FolderKanban,
  Heart,
  LayoutGrid,
  Maximize2,
  Minimize2,
  Play,
  Search,
  Shield,
  SlidersHorizontal,
  Star,
  X,
} from 'lucide-react';
import type { FacetsResponse, PhotoFilters, PhotoSort } from '../../api/types';
import { formatYm } from '../../lib/format';
import { useFullscreen } from '../../lib/useFullscreen';
import type { ViewMode } from './usePhotoFilters';

interface FilterBarProps {
  filters: PhotoFilters;
  viewMode: ViewMode;
  activeFilterCount: number;
  facets?: FacetsResponse;
  totalLoaded: number;
  mobileSearchOpen: boolean;
  onCloseMobileSearch: () => void;
  onSetFilter: <K extends keyof PhotoFilters>(key: K, value: PhotoFilters[K]) => void;
  onSetViewMode: (mode: ViewMode) => void;
  onResetFilters: () => void;
  onOpenDrawer: () => void;
  onStartSlideshow: () => void;
  onOpenAdmin: () => void;
  backSyncEnabled?: boolean;
  pendingOutbox?: number;
  returnLabel?: string;
  onReturn?: () => void;
}

export function FilterBar({
  filters,
  viewMode,
  activeFilterCount,
  facets,
  totalLoaded,
  mobileSearchOpen,
  onCloseMobileSearch,
  onSetFilter,
  onSetViewMode,
  onResetFilters,
  onOpenDrawer,
  onStartSlideshow,
  onOpenAdmin,
  backSyncEnabled = false,
  pendingOutbox = 0,
  returnLabel,
  onReturn,
}: FilterBarProps) {
  const { isSupported: fsSupported, isFullscreen, toggleFullscreen } = useFullscreen();
  const [searchInput, setSearchInput] = useState(filters.q ?? '');
  const mobileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setSearchInput(filters.q ?? '');
  }, [filters.q]);

  useEffect(() => {
    if (mobileSearchOpen) {
      mobileInputRef.current?.focus();
    }
  }, [mobileSearchOpen]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      const trimmed = searchInput.trim();
      const next = trimmed.length > 0 ? trimmed : undefined;
      if (next !== filters.q) {
        onSetFilter('q', next);
      }
    }, 250);
    return () => window.clearTimeout(timer);
  }, [searchInput, filters.q, onSetFilter]);

  const activeChips: { label: string; onClear: () => void }[] = [];
  if (filters.min_rating !== undefined) {
    activeChips.push({
      label: `${filters.min_rating}★+`,
      onClear: () => onSetFilter('min_rating', undefined),
    });
  }
  if (filters.fav_only) {
    activeChips.push({
      label: 'Favorites',
      onClear: () => onSetFilter('fav_only', undefined),
    });
  }
  if (filters.year !== undefined) {
    activeChips.push({ label: `Year: ${filters.year}`, onClear: () => onSetFilter('year', undefined) });
  }
  if (filters.ym !== undefined) {
    activeChips.push({ label: formatYm(filters.ym), onClear: () => onSetFilter('ym', undefined) });
  }
  if (filters.folder_id !== undefined) {
    const name = facets?.folders.find((f) => f.id === filters.folder_id)?.label ?? `Event #${filters.folder_id}`;
    activeChips.push({ label: name, onClear: () => onSetFilter('folder_id', undefined) });
  }
  if (filters.collection_id !== undefined) {
    const name =
      facets?.collections.find((c) => c.id === filters.collection_id)?.label ??
      `Collection #${filters.collection_id}`;
    activeChips.push({ label: name, onClear: () => onSetFilter('collection_id', undefined) });
  }
  if (filters.camera_id !== undefined) {
    const name = facets?.cameras.find((c) => c.id === filters.camera_id)?.label ?? 'Camera';
    activeChips.push({ label: name, onClear: () => onSetFilter('camera_id', undefined) });
  }
  if (filters.lens_id !== undefined) {
    const name = facets?.lenses.find((l) => l.id === filters.lens_id)?.label ?? 'Lens';
    activeChips.push({ label: name, onClear: () => onSetFilter('lens_id', undefined) });
  }
  if (filters.keyword_id !== undefined) {
    const name = facets?.keywords.find((k) => k.id === filters.keyword_id)?.label ?? 'Keyword';
    activeChips.push({ label: `#${name}`, onClear: () => onSetFilter('keyword_id', undefined) });
  }
  if (filters.color_label) {
    activeChips.push({ label: filters.color_label, onClear: () => onSetFilter('color_label', undefined) });
  }
  if (filters.pick_flag !== undefined) {
    activeChips.push({
      label: filters.pick_flag === 1 ? 'Picked' : filters.pick_flag === -1 ? 'Rejected' : 'Unflagged',
      onClear: () => onSetFilter('pick_flag', undefined),
    });
  }

  const totalCount = (facets?.total ?? totalLoaded).toLocaleString();

  return (
    <header className="safe-pt safe-px relative z-30 shrink-0 border-b border-zinc-800/80 bg-[#0a0a0c]/95 backdrop-blur-xl">
      <div className="mx-auto flex max-w-[1800px] items-center justify-between gap-2 px-3 py-2 sm:justify-start sm:px-4 sm:py-2.5">
        {/* Brand */}
        <div className="flex items-center gap-2 sm:mr-1">
          <img
            src="/apple-touch-icon.png"
            alt="LRCGallery"
            className="h-8 w-8 rounded-xl object-cover ring-1 ring-amber-400/25"
          />
          <div>
            <div className="text-sm font-semibold tracking-tight text-zinc-100">LRCGallery</div>
            <div className="text-[10px] leading-none text-zinc-500">{totalCount} photos</div>
          </div>
        </div>

        {/* Desktop / Tablet View Mode Switch */}
        <div className="hidden rounded-xl border border-zinc-800 bg-zinc-900/90 p-0.5 text-xs sm:flex">
          <button
            type="button"
            onClick={() => onSetViewMode('timeline')}
            className={`flex items-center gap-1 rounded-lg px-2.5 py-1 font-medium transition ${
              viewMode === 'timeline'
                ? 'bg-zinc-800 text-zinc-100 shadow-sm'
                : 'text-zinc-400 hover:text-zinc-200'
            }`}
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            <span>Timeline</span>
          </button>
          <button
            type="button"
            onClick={() => onSetViewMode('events')}
            className={`flex items-center gap-1 rounded-lg px-2.5 py-1 font-medium transition ${
              viewMode === 'events'
                ? 'bg-zinc-800 text-zinc-100 shadow-sm'
                : 'text-zinc-400 hover:text-zinc-200'
            }`}
          >
            <FolderKanban className="h-3.5 w-3.5" />
            <span>Events</span>
          </button>
        </div>

        {/* Desktop Search Input */}
        <div className="relative hidden min-w-[160px] flex-1 sm:block sm:max-w-xs">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
          <input
            type="search"
            value={searchInput}
            onChange={(e) => setSearchInput(e.target.value)}
            placeholder="Search titles, places, tags…"
            className="w-full rounded-xl border border-zinc-800 bg-zinc-900/80 py-1.5 pr-7 pl-8 text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-amber-400/60 focus:outline-none"
          />
          {searchInput && (
            <button
              type="button"
              aria-label="Clear search"
              onClick={() => {
                setSearchInput('');
                onSetFilter('q', undefined);
              }}
              className="absolute top-1/2 right-2 -translate-y-1/2 text-zinc-500 hover:text-zinc-200"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        {/* Desktop Quick Favorites Toggle */}
        <button
          type="button"
          onClick={() => onSetFilter('fav_only', filters.fav_only ? undefined : true)}
          className={`hidden items-center gap-1 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition sm:flex ${
            filters.fav_only
              ? 'border-rose-500/60 bg-rose-500/15 text-rose-300'
              : 'border-zinc-800 bg-zinc-900/80 text-zinc-300 hover:border-zinc-700'
          }`}
        >
          <Heart className={`h-3.5 w-3.5 ${filters.fav_only ? 'fill-rose-500 text-rose-500' : ''}`} />
          <span className="hidden md:inline">Favorites</span>
        </button>

        {/* Desktop Quick Min Stars */}
        <div className="hidden items-center gap-0.5 rounded-xl border border-zinc-800 bg-zinc-900/80 p-0.5 text-xs md:flex">
          {[undefined, 3, 4, 5].map((stars) => {
            const active = filters.min_rating === stars;
            return (
              <button
                key={stars ?? 'all'}
                type="button"
                onClick={() => onSetFilter('min_rating', stars)}
                className={`flex items-center gap-0.5 rounded-lg px-2 py-1 font-medium transition ${
                  active
                    ? 'bg-amber-400/20 text-amber-300'
                    : 'text-zinc-400 hover:text-zinc-200'
                }`}
              >
                {stars ? (
                  <>
                    <Star className="h-3 w-3 fill-amber-400 text-amber-400" />
                    <span>{stars}+</span>
                  </>
                ) : (
                  <span>All</span>
                )}
              </button>
            );
          })}
        </div>

        {/* Desktop Filter Drawer Trigger */}
        <button
          type="button"
          onClick={onOpenDrawer}
          className={`hidden items-center gap-1.5 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition sm:flex ${
            activeFilterCount > 0
              ? 'border-amber-400/50 bg-amber-400/15 text-amber-200'
              : 'border-zinc-800 bg-zinc-900/80 text-zinc-300 hover:border-zinc-700'
          }`}
        >
          <SlidersHorizontal className="h-3.5 w-3.5" />
          <span className="hidden md:inline">Filters</span>
          {activeFilterCount > 0 && (
            <span className="rounded-full bg-amber-400 px-1.5 text-[10px] font-bold text-zinc-950">
              {activeFilterCount}
            </span>
          )}
        </button>

        {/* Desktop Sort Selector */}
        {viewMode === 'timeline' && (
          <label className="hidden items-center gap-1.5 rounded-xl border border-zinc-800 bg-zinc-900/80 px-2.5 py-1.5 text-xs text-zinc-300 transition hover:border-zinc-700 sm:flex">
            <ArrowUpDown className="h-3.5 w-3.5 shrink-0 text-zinc-400" />
            <select
              aria-label="Sort photos"
              value={filters.sort ?? 'date_desc'}
              onChange={(e) => {
                const v = e.target.value as PhotoSort;
                onSetFilter('sort', v === 'date_desc' ? undefined : v);
              }}
              className="bg-transparent text-xs font-medium text-zinc-200 focus:outline-none"
            >
              <option value="date_desc" className="bg-zinc-900 text-zinc-100">
                Date Taken (Newest)
              </option>
              <option value="date_asc" className="bg-zinc-900 text-zinc-100">
                Date Taken (Oldest)
              </option>
              <option value="updated_desc" className="bg-zinc-900 text-zinc-100">
                Recently Updated
              </option>
              <option value="rating_desc" className="bg-zinc-900 text-zinc-100">
                Highest Rated
              </option>
              <option value="random" className="bg-zinc-900 text-zinc-100">
                Random (Shuffle)
              </option>
            </select>
          </label>
        )}

        <div className="flex items-center gap-2 sm:ml-auto">
          {/* Slideshow Present Button */}
          {viewMode === 'timeline' && (
            <button
              type="button"
              aria-label="Start slideshow"
              onClick={onStartSlideshow}
              className="flex h-9 items-center gap-1.5 rounded-xl bg-zinc-100 px-3 text-xs font-semibold text-zinc-950 transition hover:bg-white sm:h-auto sm:px-2.5 sm:py-1.5"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span className="hidden lg:inline">Present</span>
            </button>
          )}

          {/* Fullscreen Toggle Button */}
          {fsSupported && (
            <button
              type="button"
              aria-label={isFullscreen ? 'Exit fullscreen' : 'Enter fullscreen'}
              title={isFullscreen ? 'Exit fullscreen' : 'Enter fullscreen'}
              onClick={() => void toggleFullscreen()}
              className={`flex h-9 w-9 items-center justify-center rounded-xl border transition sm:h-auto sm:w-auto sm:p-1.5 ${
                isFullscreen
                  ? 'border-amber-400/60 bg-amber-400/15 text-amber-300'
                  : 'border-zinc-800 bg-zinc-900/80 text-zinc-300 hover:border-zinc-700'
              }`}
            >
              {isFullscreen ? (
                <Minimize2 className="h-4 w-4" />
              ) : (
                <Maximize2 className="h-4 w-4" />
              )}
            </button>
          )}

          {/* Admin & Safety Switch Button */}
          <button
            type="button"
            aria-label="Admin and back-sync settings"
            onClick={onOpenAdmin}
            title={backSyncEnabled ? 'Back-Sync ON' : 'Back-Sync OFF (Safe Default)'}
            className={`relative flex h-9 w-9 items-center justify-center rounded-xl border transition sm:h-auto sm:w-auto sm:p-1.5 ${
              backSyncEnabled
                ? 'border-amber-400/60 bg-amber-400/15 text-amber-300'
                : 'border-zinc-800 bg-zinc-900/80 text-zinc-300 hover:border-zinc-700'
            }`}
          >
            <Shield className="h-4 w-4" />
            {pendingOutbox > 0 && (
              <span className="absolute -top-1 -right-1 h-2 w-2 rounded-full bg-amber-400" />
            )}
          </button>
        </div>
      </div>

      {/* Expandable Mobile Search Row */}
      {(mobileSearchOpen || Boolean(filters.q)) && (
        <div className="px-3 pb-2 sm:hidden">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-zinc-500" />
            <input
              ref={mobileInputRef}
              type="search"
              value={searchInput}
              onChange={(e) => setSearchInput(e.target.value)}
              placeholder="Search titles, places, tags…"
              className="w-full rounded-xl border border-zinc-800 bg-zinc-900 py-2 pr-9 pl-9 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-amber-400/60 focus:outline-none"
            />
            <button
              type="button"
              aria-label="Clear or close search"
              onClick={() => {
                setSearchInput('');
                onSetFilter('q', undefined);
                onCloseMobileSearch();
              }}
              className="absolute top-1/2 right-2.5 -translate-y-1/2 rounded-lg p-1 text-zinc-400 hover:text-zinc-100"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>
      )}

      {/* Active Filter Chips / Back Navigation Row */}
      {(activeChips.length > 0 || (returnLabel && onReturn)) && (
        <div className="no-scrollbar mx-auto flex max-w-[1800px] items-center gap-1.5 overflow-x-auto px-3 pb-2 sm:px-4">
          {returnLabel && onReturn && (
            <button
              type="button"
              onClick={onReturn}
              className="flex shrink-0 items-center gap-1 rounded-full border border-amber-400/50 bg-amber-400/15 px-2.5 py-1 text-[11px] font-medium text-amber-200 transition hover:border-amber-300 hover:bg-amber-400/25"
            >
              <ArrowLeft className="h-3 w-3" />
              <span>{returnLabel}</span>
            </button>
          )}
          {activeChips.map((chip) => (
            <button
              key={chip.label}
              type="button"
              onClick={chip.onClear}
              className="flex shrink-0 items-center gap-1 rounded-full border border-zinc-700 bg-zinc-800/90 px-2.5 py-1 text-[11px] text-zinc-200 hover:border-zinc-500"
            >
              <span>{chip.label}</span>
              <X className="h-3 w-3 text-zinc-400" />
            </button>
          ))}
          {activeChips.length > 0 && (
            <button
              type="button"
              onClick={onResetFilters}
              className="shrink-0 px-2 py-1 text-[11px] font-medium text-amber-400 hover:text-amber-300"
            >
              {returnLabel ? 'Reset' : 'Clear all'}
            </button>
          )}
        </div>
      )}
    </header>
  );
}
