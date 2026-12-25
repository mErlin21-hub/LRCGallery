import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
  type InfiniteData,
} from '@tanstack/react-query';
import {
  FolderKanban,
  Heart,
  LayoutGrid,
  RefreshCw,
  Search,
  SlidersHorizontal,
} from 'lucide-react';
import {
  fetchAdminStatus,
  fetchAuthStatus,
  fetchFacets,
  fetchFolders,
  fetchPhotos,
  fetchTimelineBuckets,
  updateCuration,
} from './api/client';
import type {
  CurationUpdateRequest,
  PhotoDetail,
  PhotoFilters,
  PhotoPageResponse,
  PhotoSummary,
} from './api/types';
import { AdminModal } from './features/auth/AdminModal';
import { useLiveEvents } from './features/events/useLiveEvents';
import { FilterBar } from './features/filters/FilterBar';
import { FilterDrawer } from './features/filters/FilterDrawer';
import { usePhotoFilters, type ViewMode } from './features/filters/usePhotoFilters';
import { EventsView } from './features/folders/EventsView';
import { PhotoGrid } from './features/grid/PhotoGrid';
import { TimelineScrubber } from './features/grid/TimelineScrubber';
import { Lightbox } from './features/lightbox/Lightbox';
import { SlideshowModal } from './features/slideshow/SlideshowModal';

export function App() {
  const queryClient = useQueryClient();
  const {
    filters,
    viewMode,
    activeFilterCount,
    setFilter,
    patchFilters,
    restoreState,
    setViewMode,
    resetFilters,
  } = usePhotoFilters();

  const [drawerOpen, setDrawerOpen] = useState(false);
  const [adminOpen, setAdminOpen] = useState(false);
  const [mobileSearchOpen, setMobileSearchOpen] = useState(false);
  const [lightboxPhotoId, setLightboxPhotoId] = useState<number | null>(null);
  const [eventsSearch, setEventsSearch] = useState('');
  const [eventsYearFilter, setEventsYearFilter] = useState<number | null>(null);
  const eventsScrollTopRef = useRef(0);
  const timelineScrollTopRef = useRef(0);
  const pendingRestoreScrollRef = useRef<{ key: string; top: number } | null>(null);
  const [returnOrigin, setReturnOrigin] = useState<{
    viewMode: ViewMode;
    label: string;
    filters: PhotoFilters;
    scrollKey: string;
    timelineScrollTop: number;
  } | null>(null);
  const [slideshowState, setSlideshowState] = useState<{
    photos: PhotoSummary[];
    initialIndex: number;
    isSubset: boolean;
  } | null>(null);

  const scrollKey = useMemo(() => JSON.stringify(filters), [filters]);

  const enterAlbum = useCallback(
    (patch: Partial<PhotoFilters>) => {
      if (viewMode === 'events') {
        setReturnOrigin({
          viewMode: 'events',
          label: 'Back to Events',
          filters: { ...filters },
          scrollKey,
          timelineScrollTop: timelineScrollTopRef.current,
        });
      } else if (filters.folder_id === undefined && filters.collection_id === undefined) {
        setReturnOrigin({
          viewMode: 'timeline',
          label: 'Back to Timeline',
          filters: { ...filters },
          scrollKey,
          timelineScrollTop: timelineScrollTopRef.current,
        });
      }
      patchFilters(patch, 'timeline', true);
    },
    [viewMode, filters, scrollKey, patchFilters]
  );

  const returnToOrigin = useCallback(() => {
    if (!returnOrigin) return;
    if (returnOrigin.viewMode === 'timeline') {
      pendingRestoreScrollRef.current = {
        key: returnOrigin.scrollKey,
        top: returnOrigin.timelineScrollTop,
      };
    }
    restoreState(returnOrigin.filters, returnOrigin.viewMode);
    setReturnOrigin(null);
  }, [returnOrigin, restoreState]);

  const handleSetFilter = useCallback(
    <K extends keyof PhotoFilters>(key: K, value: PhotoFilters[K]) => {
      if ((key === 'folder_id' || key === 'collection_id') && value !== undefined) {
        enterAlbum({ [key]: value } as Partial<PhotoFilters>);
        return;
      }
      if ((key === 'folder_id' || key === 'collection_id') && value === undefined && returnOrigin) {
        returnToOrigin();
        return;
      }
      setFilter(key, value);
    },
    [enterAlbum, returnOrigin, returnToOrigin, setFilter]
  );

  const handleResetFilters = useCallback(() => {
    if (returnOrigin) {
      returnToOrigin();
      return;
    }
    resetFilters();
  }, [returnOrigin, returnToOrigin, resetFilters]);

  useEffect(() => {
    if (viewMode === 'events' && returnOrigin?.viewMode === 'events') {
      setReturnOrigin(null);
    }
  }, [viewMode, returnOrigin]);

  const authQuery = useQuery({
    queryKey: ['auth-status'],
    queryFn: fetchAuthStatus,
  });

  const canBrowse = Boolean(
    authQuery.data && (!authQuery.data.auth_enforced || authQuery.data.user)
  );
  const isOwner = Boolean(
    authQuery.data?.setup_required || authQuery.data?.user?.role === 'owner'
  );

  const { pendingNewCount, clearPendingNew } = useLiveEvents(canBrowse);

  const handleRefreshLive = useCallback(() => {
    clearPendingNew();
    void queryClient.invalidateQueries({ queryKey: ['photos'] });
    void queryClient.invalidateQueries({ queryKey: ['facets'] });
    void queryClient.invalidateQueries({ queryKey: ['buckets'] });
    void queryClient.invalidateQueries({ queryKey: ['folders'] });
    void queryClient.invalidateQueries({ queryKey: ['admin-status'] });
  }, [clearPendingNew, queryClient]);

  const adminStatusQuery = useQuery({
    queryKey: ['admin-status'],
    queryFn: fetchAdminStatus,
    enabled: canBrowse && isOwner,
  });

  const photosQuery = useInfiniteQuery({
    queryKey: ['photos', filters],
    queryFn: ({ pageParam }) => fetchPhotos(filters, pageParam, 100),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (lastPage) => lastPage.next_cursor ?? undefined,
    enabled: canBrowse,
  });

  const bucketsQuery = useQuery({
    queryKey: ['buckets', filters],
    queryFn: () => fetchTimelineBuckets(filters),
    enabled: canBrowse,
  });

  const facetsQuery = useQuery({
    queryKey: ['facets', filters],
    queryFn: () => fetchFacets(filters),
    enabled: canBrowse,
  });

  const foldersQuery = useQuery({
    queryKey: ['folders'],
    queryFn: fetchFolders,
    enabled: canBrowse && viewMode === 'events',
  });

  const photos = useMemo(
    () => photosQuery.data?.pages.flatMap((p) => p.items) ?? [],
    [photosQuery.data]
  );

  const lightboxIndex = useMemo(() => {
    if (lightboxPhotoId === null) return -1;
    return photos.findIndex((p) => p.id === lightboxPhotoId);
  }, [photos, lightboxPhotoId]);

  const curateMutation = useMutation({
    mutationFn: ({ id, req }: { id: number; req: CurationUpdateRequest }) =>
      updateCuration(id, req),
    onSuccess: (updated) => {
      queryClient.setQueriesData<InfiniteData<PhotoPageResponse>>(
        { queryKey: ['photos'] },
        (old) => {
          if (!old) return old;
          return {
            ...old,
            pages: old.pages.map((page) => ({
              ...page,
              items: page.items.map((item) =>
                item.id === updated.id
                  ? {
                      ...item,
                      rating: updated.rating,
                      pick_flag: updated.pick_flag,
                      color_label: updated.color_label,
                      family_fav_count: updated.family_fav_count,
                      meta_rev: updated.meta_rev,
                    }
                  : item
              ),
            })),
          };
        }
      );

      queryClient.setQueryData<PhotoDetail>(['photo', updated.id], (old) =>
        old
          ? {
              ...old,
              rating: updated.rating,
              pick_flag: updated.pick_flag,
              color_label: updated.color_label,
              family_fav_count: updated.family_fav_count,
              meta_rev: updated.meta_rev,
            }
          : old
      );

      void queryClient.invalidateQueries({ queryKey: ['facets'] });
      void queryClient.invalidateQueries({ queryKey: ['admin-status'] });
    },
  });

  const handleStartSlideshow = (subsetIds?: number[], startAt = 0) => {
    const isSubset = Boolean(subsetIds && subsetIds.length > 0);
    const list = isSubset
      ? photos.filter((p) => subsetIds!.includes(p.id))
      : photos;
    if (list.length === 0) return;
    setSlideshowState({ photos: list, initialIndex: startAt, isSubset });
  };

  const years = facetsQuery.data?.years ?? [];

  return (
    <div className="app-shell flex flex-col overflow-hidden bg-[#0a0a0c] text-zinc-100">
      <FilterBar
        filters={filters}
        viewMode={viewMode}
        activeFilterCount={activeFilterCount}
        facets={facetsQuery.data}
        totalLoaded={photos.length}
        mobileSearchOpen={mobileSearchOpen}
        onCloseMobileSearch={() => setMobileSearchOpen(false)}
        onSetFilter={handleSetFilter}
        onSetViewMode={(mode) => {
          setMobileSearchOpen(false);
          if (mode === 'events') setReturnOrigin(null);
          setViewMode(mode);
        }}
        onResetFilters={handleResetFilters}
        onOpenDrawer={() => setDrawerOpen(true)}
        onStartSlideshow={() => handleStartSlideshow()}
        onOpenAdmin={() => setAdminOpen(true)}
        backSyncEnabled={adminStatusQuery.data?.back_sync_enabled}
        pendingOutbox={adminStatusQuery.data?.pending_outbox}
        returnLabel={returnOrigin?.label}
        onReturn={returnOrigin ? returnToOrigin : undefined}
      />

      {/* Mobile Year Quick-Jump Strip */}
      {viewMode === 'timeline' && years.length > 1 && (
        <div className="safe-px no-scrollbar flex shrink-0 items-center gap-1.5 overflow-x-auto border-b border-zinc-800/60 bg-[#0a0a0c]/90 px-3 py-1.5 sm:hidden">
          <button
            type="button"
            onClick={() => setFilter('year', undefined)}
            className={`shrink-0 rounded-full border px-3 py-1 text-xs font-medium transition ${
              filters.year === undefined
                ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                : 'border-zinc-800 bg-zinc-900 text-zinc-400'
            }`}
          >
            All
          </button>
          {years.map((yr) => (
            <button
              key={yr.label}
              type="button"
              onClick={() => setFilter('year', filters.year === yr.id ? undefined : (yr.id ?? undefined))}
              className={`shrink-0 rounded-full border px-3 py-1 text-xs font-medium transition ${
                filters.year === yr.id
                  ? 'border-amber-400/70 bg-amber-400/20 text-amber-200'
                  : 'border-zinc-800 bg-zinc-900 text-zinc-400'
              }`}
            >
              {yr.label}
            </button>
          ))}
        </div>
      )}

      {/* Non-intrusive live upload pill (no grid flicker/jumping while browsing) */}
      {pendingNewCount > 0 && lightboxPhotoId === null && (
        <div className="pointer-events-none fixed inset-x-0 top-[calc(env(safe-area-inset-top,0px)+4rem)] z-30 flex justify-center px-3 sm:top-[calc(env(safe-area-inset-top,0px)+4.75rem)]">
          <button
            type="button"
            onClick={handleRefreshLive}
            className="pointer-events-auto flex items-center gap-2 rounded-full border border-amber-400/50 bg-zinc-900/95 px-3.5 py-1.5 text-xs font-medium text-amber-200 shadow-xl backdrop-blur-xl transition hover:border-amber-300 hover:bg-zinc-800"
          >
            <RefreshCw className="h-3.5 w-3.5 text-amber-400" />
            <span>+{pendingNewCount.toLocaleString()} synced · Refresh</span>
          </button>
        </div>
      )}

      {viewMode === 'events' ? (
        <EventsView
          folders={foldersQuery.data ?? []}
          isLoading={foldersQuery.isLoading}
          search={eventsSearch}
          onSearchChange={setEventsSearch}
          yearFilter={eventsYearFilter}
          onYearFilterChange={setEventsYearFilter}
          scrollTopRef={eventsScrollTopRef}
          onSelectFolder={(folderId) => enterAlbum({ folder_id: folderId })}
        />
      ) : (
        <>
          <PhotoGrid
            photos={photos}
            isLoading={photosQuery.isLoading}
            isFetchingNextPage={photosQuery.isFetchingNextPage}
            hasNextPage={Boolean(photosQuery.hasNextPage)}
            scrollKey={scrollKey}
            scrollTopRef={timelineScrollTopRef}
            pendingRestoreScrollRef={pendingRestoreScrollRef}
            onLoadMore={() => void photosQuery.fetchNextPage()}
            onOpenPhoto={(photoId) => setLightboxPhotoId(photoId)}
            onStartSlideshow={(ids) => handleStartSlideshow(ids, 0)}
          />
          <TimelineScrubber
            buckets={bucketsQuery.data?.buckets ?? []}
            activeYm={filters.ym}
            onSelectYm={(ym) => setFilter('ym', ym)}
          />
        </>
      )}

      {/* Mobile Bottom Navigation Bar */}
      <nav className="safe-pb safe-px z-30 grid shrink-0 grid-cols-5 border-t border-zinc-800/90 bg-[#0d0d11]/95 backdrop-blur-xl sm:hidden">
        <button
          type="button"
          onClick={() => {
            setMobileSearchOpen(false);
            setViewMode('timeline');
          }}
          className={`flex flex-col items-center justify-center gap-0.5 py-2 text-[10px] font-medium ${
            viewMode === 'timeline' ? 'text-amber-300' : 'text-zinc-400'
          }`}
        >
          <LayoutGrid className="h-5 w-5" />
          <span>Photos</span>
        </button>

        <button
          type="button"
          onClick={() => {
            setMobileSearchOpen(false);
            setViewMode('events');
          }}
          className={`flex flex-col items-center justify-center gap-0.5 py-2 text-[10px] font-medium ${
            viewMode === 'events' ? 'text-amber-300' : 'text-zinc-400'
          }`}
        >
          <FolderKanban className="h-5 w-5" />
          <span>Events</span>
        </button>

        <button
          type="button"
          onClick={() => {
            if (viewMode !== 'timeline') setViewMode('timeline');
            setMobileSearchOpen((v) => !v);
          }}
          className={`flex flex-col items-center justify-center gap-0.5 py-2 text-[10px] font-medium ${
            mobileSearchOpen || filters.q ? 'text-amber-300' : 'text-zinc-400'
          }`}
        >
          <Search className="h-5 w-5" />
          <span>Search</span>
        </button>

        <button
          type="button"
          onClick={() => setDrawerOpen(true)}
          className={`relative flex flex-col items-center justify-center gap-0.5 py-2 text-[10px] font-medium ${
            activeFilterCount > 0 ? 'text-amber-300' : 'text-zinc-400'
          }`}
        >
          <SlidersHorizontal className="h-5 w-5" />
          <span>Filters</span>
          {activeFilterCount > 0 && (
            <span className="absolute top-1.5 right-3.5 rounded-full bg-amber-400 px-1.5 text-[9px] font-bold text-zinc-950">
              {activeFilterCount}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={() => setFilter('fav_only', filters.fav_only ? undefined : true)}
          className={`flex flex-col items-center justify-center gap-0.5 py-2 text-[10px] font-medium ${
            filters.fav_only ? 'text-rose-400' : 'text-zinc-400'
          }`}
        >
          <Heart className={`h-5 w-5 ${filters.fav_only ? 'fill-rose-500 text-rose-500' : ''}`} />
          <span>Favorites</span>
        </button>
      </nav>

      <FilterDrawer
        open={drawerOpen}
        filters={filters}
        facets={facetsQuery.data}
        onClose={() => setDrawerOpen(false)}
        onSetFilter={handleSetFilter}
        onResetFilters={handleResetFilters}
      />

      {lightboxIndex >= 0 && (
        <Lightbox
          photos={photos}
          index={lightboxIndex}
          canEditRatings={isOwner}
          onChangeIndex={(nextIdx) => {
            const next = photos[nextIdx];
            if (!next) return;
            setLightboxPhotoId(next.id);
            if (
              nextIdx >= photos.length - 12 &&
              photosQuery.hasNextPage &&
              !photosQuery.isFetchingNextPage
            ) {
              void photosQuery.fetchNextPage();
            }
          }}
          onClose={() => setLightboxPhotoId(null)}
          onCurate={(id, req) => curateMutation.mutate({ id, req })}
          onFilterByFolder={(fid) => enterAlbum({ folder_id: fid })}
          onStartSlideshowAt={(idx) => {
            setLightboxPhotoId(null);
            handleStartSlideshow(undefined, idx);
          }}
        />
      )}

      {slideshowState && (
        <SlideshowModal
          photos={slideshowState.photos}
          filters={filters}
          isSubset={slideshowState.isSubset}
          initialIndex={slideshowState.initialIndex}
          onClose={() => setSlideshowState(null)}
        />
      )}

      <AdminModal
        open={adminOpen}
        authStatus={authQuery.data}
        onClose={() => setAdminOpen(false)}
      />
    </div>
  );
}

export default App;
