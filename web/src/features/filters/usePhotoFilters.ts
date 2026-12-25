import { useCallback, useEffect, useMemo, useState } from 'react';
import type { PhotoFilters, PhotoSort } from '../../api/types';

export type ViewMode = 'timeline' | 'events';

function parseSort(raw: string | null): PhotoSort | undefined {
  if (
    raw === 'date_asc' ||
    raw === 'updated_desc' ||
    raw === 'rating_desc' ||
    raw === 'random'
  ) {
    return raw;
  }
  return undefined;
}

function parseNum(raw: string | null): number | undefined {
  if (!raw) return undefined;
  const n = Number(raw);
  return Number.isFinite(n) ? n : undefined;
}

function readFiltersFromLocation(): { filters: PhotoFilters; viewMode: ViewMode } {
  const sp = new URLSearchParams(window.location.search);
  const viewMode: ViewMode = sp.get('view') === 'events' ? 'events' : 'timeline';

  const filters: PhotoFilters = {
    q: sp.get('q') || undefined,
    year: parseNum(sp.get('year')),
    ym: parseNum(sp.get('ym')),
    folder_id: parseNum(sp.get('folder_id')),
    collection_id: parseNum(sp.get('collection_id')),
    camera_id: parseNum(sp.get('camera_id')),
    lens_id: parseNum(sp.get('lens_id')),
    keyword_id: parseNum(sp.get('keyword_id')),
    min_rating: parseNum(sp.get('min_rating')),
    max_rating: parseNum(sp.get('max_rating')),
    pick_flag: parseNum(sp.get('pick_flag')),
    color_label: sp.get('color_label') || undefined,
    fav_only: sp.get('fav_only') === 'true' ? true : undefined,
    focal_min: parseNum(sp.get('focal_min')),
    focal_max: parseNum(sp.get('focal_max')),
    iso_min: parseNum(sp.get('iso_min')),
    iso_max: parseNum(sp.get('iso_max')),
    sort: parseSort(sp.get('sort')),
  };

  return { filters, viewMode };
}

function writeUrlState(filters: PhotoFilters, viewMode: ViewMode, push = false) {
  const sp = new URLSearchParams();
  if (viewMode === 'events') sp.set('view', 'events');
  for (const [k, v] of Object.entries(filters)) {
    if (v !== undefined && v !== null && v !== '' && v !== false) {
      sp.set(k, String(v));
    }
  }
  const qs = sp.toString();
  const nextUrl = qs ? `${window.location.pathname}?${qs}` : window.location.pathname;
  if (push) {
    window.history.pushState(null, '', nextUrl);
  } else {
    window.history.replaceState(null, '', nextUrl);
  }
}

export function usePhotoFilters() {
  const initial = useMemo(() => readFiltersFromLocation(), []);
  const [filters, setFiltersState] = useState<PhotoFilters>(initial.filters);
  const [viewMode, setViewModeState] = useState<ViewMode>(initial.viewMode);

  useEffect(() => {
    const onPopState = () => {
      const next = readFiltersFromLocation();
      setFiltersState(next.filters);
      setViewModeState(next.viewMode);
    };
    window.addEventListener('popstate', onPopState);
    return () => window.removeEventListener('popstate', onPopState);
  }, []);

  const setFilter = useCallback(
    <K extends keyof PhotoFilters>(key: K, value: PhotoFilters[K]) => {
      setFiltersState((prev) => {
        const next = { ...prev, [key]: value };
        // Selecting a specific year clears ym unless ym belongs to that year
        if (key === 'year' && value === undefined) {
          next.ym = undefined;
        }
        if (key === 'ym' && value !== undefined) {
          next.year = undefined;
        }
        writeUrlState(next, viewMode);
        return next;
      });
    },
    [viewMode]
  );

  const patchFilters = useCallback(
    (patch: Partial<PhotoFilters>, nextViewMode?: ViewMode, push = false) => {
      const targetMode = nextViewMode ?? viewMode;
      setFiltersState((prev) => {
        const next = { ...prev, ...patch };
        if (nextViewMode) setViewModeState(nextViewMode);
        writeUrlState(next, targetMode, push);
        return next;
      });
    },
    [viewMode]
  );

  const restoreState = useCallback((nextFilters: PhotoFilters, nextViewMode: ViewMode) => {
    setFiltersState(nextFilters);
    setViewModeState(nextViewMode);
    writeUrlState(nextFilters, nextViewMode, false);
  }, []);

  const setViewMode = useCallback(
    (mode: ViewMode) => {
      setViewModeState(mode);
      writeUrlState(filters, mode);
    },
    [filters]
  );

  const resetFilters = useCallback(() => {
    const empty: PhotoFilters = {};
    setFiltersState(empty);
    writeUrlState(empty, viewMode);
  }, [viewMode]);

  const activeFilterCount = useMemo(() => {
    return Object.entries(filters).filter(
      ([k, v]) => k !== 'sort' && v !== undefined && v !== null && v !== '' && v !== false
    ).length;
  }, [filters]);

  return {
    filters,
    viewMode,
    activeFilterCount,
    setFilter,
    patchFilters,
    restoreState,
    setViewMode,
    resetFilters,
  };
}
