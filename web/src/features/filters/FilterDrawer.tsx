import { useMemo, useState } from 'react';
import { ChevronDown, ChevronUp, RotateCcw, Search, X } from 'lucide-react';
import type { FacetBucket, FacetsResponse, PhotoFilters, PhotoSort } from '../../api/types';

interface FilterDrawerProps {
  open: boolean;
  filters: PhotoFilters;
  facets?: FacetsResponse;
  onClose: () => void;
  onSetFilter: <K extends keyof PhotoFilters>(key: K, value: PhotoFilters[K]) => void;
  onResetFilters: () => void;
}

function FacetSection({
  title,
  items,
  isSelected,
  onSelect,
  defaultVisible = 8,
  searchable = false,
  searchPlaceholder = 'Filter…',
}: {
  title: string;
  items: FacetBucket[];
  isSelected: (item: FacetBucket) => boolean;
  onSelect: (item: FacetBucket) => void;
  defaultVisible?: number;
  searchable?: boolean;
  searchPlaceholder?: string;
}) {
  const [query, setQuery] = useState('');
  const [expanded, setExpanded] = useState(false);

  const filtered = useMemo(() => {
    if (!items || items.length === 0) return [];
    const q = query.trim().toLowerCase();
    const base = q
      ? items.filter(
          (it) =>
            it.label.toLowerCase().includes(q) ||
            (it.value && it.value.toLowerCase().includes(q))
        )
      : items;

    // Pin selected item first so active filter is always visible
    const selectedItems = base.filter(isSelected);
    if (selectedItems.length === 0) return base;
    const unselected = base.filter((it) => !isSelected(it));
    return [...selectedItems, ...unselected];
  }, [items, query, isSelected]);

  if (!items || items.length === 0) return null;

  const showSearch = searchable && items.length > defaultVisible;
  const isSearching = query.trim().length > 0;
  const visibleItems =
    expanded || isSearching ? filtered : filtered.slice(0, defaultVisible);
  const hiddenCount = Math.max(0, filtered.length - visibleItems.length);

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
          {title}{' '}
          {items.length > defaultVisible && (
            <span className="font-normal text-zinc-500">({items.length})</span>
          )}
        </h3>
        {!isSearching && items.length > defaultVisible && (
          <button
            type="button"
            onClick={() => setExpanded((v) => !v)}
            className="flex items-center gap-0.5 text-[11px] font-medium text-amber-300 hover:text-amber-200"
          >
            {expanded ? (
              <>
                <span>Show less</span>
                <ChevronUp className="h-3.5 w-3.5" />
              </>
            ) : (
              <>
                <span>Show all ({filtered.length})</span>
                <ChevronDown className="h-3.5 w-3.5" />
              </>
            )}
          </button>
        )}
      </div>

      {showSearch && (
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={searchPlaceholder}
            className="w-full rounded-xl border border-zinc-800 bg-zinc-900/90 py-1.5 pr-7 pl-8 text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-amber-400/60 focus:outline-none"
          />
          {query && (
            <button
              type="button"
              aria-label={`Clear ${title} search`}
              onClick={() => setQuery('')}
              className="absolute top-1/2 right-2 -translate-y-1/2 text-zinc-500 hover:text-zinc-200"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      )}

      {visibleItems.length === 0 ? (
        <p className="text-xs text-zinc-500">No matches for "{query}"</p>
      ) : (
        <div className="flex flex-wrap gap-1.5">
          {visibleItems.map((item) => {
            const active = isSelected(item);
            return (
              <button
                key={`${title}-${item.id ?? item.value}`}
                type="button"
                onClick={() => onSelect(item)}
                className={`flex items-center gap-1.5 rounded-xl border px-3 py-2 text-xs transition sm:rounded-lg sm:px-2.5 sm:py-1 ${
                  active
                    ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                    : 'border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-700'
                }`}
              >
                <span className="max-w-[180px] truncate">{item.label}</span>
                <span className="text-[10px] text-zinc-500">{item.count.toLocaleString()}</span>
              </button>
            );
          })}
          {!expanded && !isSearching && hiddenCount > 0 && (
            <button
              type="button"
              onClick={() => setExpanded(true)}
              className="rounded-xl border border-dashed border-zinc-700 bg-zinc-900/50 px-3 py-2 text-xs text-zinc-400 hover:border-zinc-500 hover:text-zinc-200 sm:rounded-lg sm:px-2.5 sm:py-1"
            >
              +{hiddenCount} more
            </button>
          )}
        </div>
      )}
    </div>
  );
}

export function FilterDrawer({
  open,
  filters,
  facets,
  onClose,
  onSetFilter,
  onResetFilters,
}: FilterDrawerProps) {
  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs" onClick={onClose}>
      <aside
        onClick={(e) => e.stopPropagation()}
        className="fixed inset-x-0 bottom-0 flex max-h-[88dvh] flex-col rounded-t-3xl border-t border-zinc-800 bg-[#111115] shadow-2xl md:static md:h-full md:max-h-none md:w-[400px] md:rounded-none md:border-t-0 md:border-l"
      >
        <div className="flex items-center justify-between border-b border-zinc-800 px-5 py-4">
          <div>
            <h2 className="text-base font-semibold text-zinc-100">Filter Catalog</h2>
            {facets && (
              <p className="text-xs text-zinc-400">{facets.total.toLocaleString()} matching photos</p>
            )}
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onResetFilters}
              className="flex items-center gap-1 rounded-xl px-3 py-2 text-xs text-zinc-300 hover:bg-zinc-800 sm:py-1.5"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Reset
            </button>
            <button
              type="button"
              aria-label="Close filters"
              onClick={onClose}
              className="rounded-xl p-2 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
            >
              <X className="h-5 w-5" />
            </button>
          </div>
        </div>

        <div className="flex-1 space-y-6 overflow-y-auto p-5">
          {/* Sort Order */}
          <div className="space-y-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              Sort By
            </h3>
            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  { value: 'date_desc', label: 'Date Taken (Newest)' },
                  { value: 'date_asc', label: 'Date Taken (Oldest)' },
                  { value: 'updated_desc', label: 'Recently Updated' },
                  { value: 'rating_desc', label: 'Highest Rated' },
                  { value: 'random', label: 'Random (Shuffle)' },
                ] as { value: PhotoSort; label: string }[]
              ).map((opt) => {
                const active = (filters.sort ?? 'date_desc') === opt.value;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() =>
                      onSetFilter('sort', opt.value === 'date_desc' ? undefined : opt.value)
                    }
                    className={`rounded-xl border px-2.5 py-2 text-xs font-medium transition sm:rounded-lg sm:py-1.5 ${
                      opt.value === 'random' ? 'col-span-2 ' : ''
                    }${
                      active
                        ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                        : 'border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-700'
                    }`}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Min Stars */}
          <div className="space-y-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              Minimum Rating
            </h3>
            <div className="flex gap-1.5">
              {[undefined, 1, 2, 3, 4, 5].map((s) => (
                <button
                  key={s ?? 'any'}
                  type="button"
                  onClick={() => onSetFilter('min_rating', s)}
                  className={`flex-1 rounded-xl border py-2 text-xs font-medium transition sm:rounded-lg sm:py-1.5 ${
                    filters.min_rating === s
                      ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                      : 'border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-700'
                  }`}
                >
                  {s ? `${s}★+` : 'Any'}
                </button>
              ))}
            </div>
          </div>

          {facets && (
            <>
              <FacetSection
                title="Years"
                items={facets.years}
                defaultVisible={12}
                isSelected={(it) => filters.year === it.id}
                onSelect={(it) =>
                  onSetFilter('year', filters.year === it.id ? undefined : (it.id ?? undefined))
                }
              />

              <FacetSection
                title="Events & Folders"
                items={facets.folders}
                defaultVisible={8}
                searchable
                searchPlaceholder="Search folders…"
                isSelected={(it) => filters.folder_id === it.id}
                onSelect={(it) =>
                  onSetFilter(
                    'folder_id',
                    filters.folder_id === it.id ? undefined : (it.id ?? undefined)
                  )
                }
              />

              <FacetSection
                title="Cameras"
                items={facets.cameras}
                defaultVisible={8}
                isSelected={(it) => filters.camera_id === it.id}
                onSelect={(it) =>
                  onSetFilter(
                    'camera_id',
                    filters.camera_id === it.id ? undefined : (it.id ?? undefined)
                  )
                }
              />

              <FacetSection
                title="Lenses"
                items={facets.lenses}
                defaultVisible={8}
                searchable
                searchPlaceholder="Search lenses…"
                isSelected={(it) => filters.lens_id === it.id}
                onSelect={(it) =>
                  onSetFilter(
                    'lens_id',
                    filters.lens_id === it.id ? undefined : (it.id ?? undefined)
                  )
                }
              />
            </>
          )}

          {/* Pick Flag */}
          <div className="space-y-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
              Pick Flag
            </h3>
            <div className="flex gap-1.5">
              {[
                { label: 'Any', val: undefined },
                { label: 'Picked', val: 1 },
                { label: 'Unflagged', val: 0 },
                { label: 'Rejected', val: -1 },
              ].map((opt) => (
                <button
                  key={opt.label}
                  type="button"
                  onClick={() => onSetFilter('pick_flag', opt.val)}
                  className={`flex-1 rounded-xl border py-2 text-xs font-medium transition sm:rounded-lg sm:py-1.5 ${
                    filters.pick_flag === opt.val
                      ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                      : 'border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-700'
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>

          {facets && (
            <>
              <FacetSection
                title="Collections"
                items={facets.collections}
                defaultVisible={8}
                searchable
                searchPlaceholder="Search collections…"
                isSelected={(it) => filters.collection_id === it.id}
                onSelect={(it) =>
                  onSetFilter(
                    'collection_id',
                    filters.collection_id === it.id ? undefined : (it.id ?? undefined)
                  )
                }
              />

              <FacetSection
                title="Color Labels"
                items={facets.color_labels}
                defaultVisible={8}
                isSelected={(it) => filters.color_label === it.value}
                onSelect={(it) =>
                  onSetFilter(
                    'color_label',
                    filters.color_label === it.value ? undefined : it.value
                  )
                }
              />

              <FacetSection
                title="Keywords"
                items={facets.keywords}
                defaultVisible={10}
                searchable
                searchPlaceholder="Search keywords…"
                isSelected={(it) => filters.keyword_id === it.id}
                onSelect={(it) =>
                  onSetFilter(
                    'keyword_id',
                    filters.keyword_id === it.id ? undefined : (it.id ?? undefined)
                  )
                }
              />
            </>
          )}

          {/* Focal Length & ISO Ranges */}
          <div className="grid grid-cols-2 gap-3">
            <label className="space-y-1 text-xs">
              <span className="text-[11px] font-medium text-zinc-400">Focal Min (mm)</span>
              <input
                type="number"
                value={filters.focal_min ?? ''}
                onChange={(e) =>
                  onSetFilter('focal_min', e.target.value ? Number(e.target.value) : undefined)
                }
                placeholder="14"
                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none sm:rounded-lg sm:px-2.5 sm:py-1.5"
              />
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-[11px] font-medium text-zinc-400">Focal Max (mm)</span>
              <input
                type="number"
                value={filters.focal_max ?? ''}
                onChange={(e) =>
                  onSetFilter('focal_max', e.target.value ? Number(e.target.value) : undefined)
                }
                placeholder="600"
                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none sm:rounded-lg sm:px-2.5 sm:py-1.5"
              />
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-[11px] font-medium text-zinc-400">ISO Min</span>
              <input
                type="number"
                value={filters.iso_min ?? ''}
                onChange={(e) =>
                  onSetFilter('iso_min', e.target.value ? Number(e.target.value) : undefined)
                }
                placeholder="100"
                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none sm:rounded-lg sm:px-2.5 sm:py-1.5"
              />
            </label>
            <label className="space-y-1 text-xs">
              <span className="text-[11px] font-medium text-zinc-400">ISO Max</span>
              <input
                type="number"
                value={filters.iso_max ?? ''}
                onChange={(e) =>
                  onSetFilter('iso_max', e.target.value ? Number(e.target.value) : undefined)
                }
                placeholder="12800"
                className="w-full rounded-xl border border-zinc-800 bg-zinc-900 px-3 py-2 text-zinc-100 focus:border-amber-400/60 focus:outline-none sm:rounded-lg sm:px-2.5 sm:py-1.5"
              />
            </label>
          </div>
        </div>

        {/* Sticky Done button on mobile */}
        <div className="safe-pb border-t border-zinc-800 bg-[#111115] px-5 pt-3 md:hidden">
          <button
            type="button"
            onClick={onClose}
            className="w-full rounded-2xl bg-amber-400 py-3 text-sm font-semibold text-zinc-950 transition hover:bg-amber-300"
          >
            {facets ? `Show ${facets.total.toLocaleString()} photos` : 'Apply Filters'}
          </button>
        </div>
      </aside>
    </div>
  );
}
