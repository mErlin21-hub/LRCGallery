import { useEffect, useRef, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  ChevronLeft,
  ChevronRight,
  Download,
  Flag,
  FlagOff,
  Heart,
  Info,
  Maximize2,
  Minimize2,
  Play,
  Share2,
  Star,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';
import { fetchPhotoDetail } from '../../api/client';
import type { CurationUpdateRequest, PhotoSummary } from '../../api/types';
import { useFullscreen } from '../../lib/useFullscreen';
import { shareOrDownloadPhoto } from '../export/exportActions';
import { AttributesSheet } from './AttributesSheet';

interface LightboxProps {
  photos: PhotoSummary[];
  index: number;
  canEditRatings: boolean;
  onChangeIndex: (nextIndex: number) => void;
  onClose: () => void;
  onCurate: (photoId: number, req: CurationUpdateRequest) => void;
  onFilterByFolder: (folderId: number) => void;
  onStartSlideshowAt: (index: number) => void;
}

export function Lightbox({
  photos,
  index,
  canEditRatings,
  onChangeIndex,
  onClose,
  onCurate,
  onFilterByFolder,
  onStartSlideshowAt,
}: LightboxProps) {
  const photo = photos[index];
  const { isSupported: fsSupported, isFullscreen, toggleFullscreen } = useFullscreen();
  const [showInfo, setShowInfo] = useState(false);
  const [chromeVisible, setChromeVisible] = useState(true);
  const [scale, setScale] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [swipeX, setSwipeX] = useState(0);

  const pinchRef = useRef<{ dist: number; startScale: number } | null>(null);
  const singleTouchRef = useRef<{
    x: number;
    y: number;
    px: number;
    py: number;
    moved: boolean;
  } | null>(null);
  const lastTapRef = useRef<number>(0);
  const dragStart = useRef<{ x: number; y: number; px: number; py: number } | null>(null);

  const zoomed = scale > 1.05;

  const { data: detail } = useQuery({
    queryKey: ['photo', photo?.id],
    queryFn: () => fetchPhotoDetail(photo!.id),
    enabled: Boolean(photo),
  });

  useEffect(() => {
    setScale(1);
    setPan({ x: 0, y: 0 });
    setSwipeX(0);
  }, [photo?.id]);

  // Preload adjacent view-resolution images for instant swiping
  useEffect(() => {
    const prev = photos[index - 1];
    const next = photos[index + 1];
    if (prev?.view_url) {
      const img = new Image();
      img.src = prev.view_url;
    }
    if (next?.view_url) {
      const img = new Image();
      img.src = next.view_url;
    }
  }, [index, photos]);

  useEffect(() => {
    if (!photo) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) {
        return;
      }
      if (e.key === 'Escape') {
        onClose();
      } else if (e.key === 'ArrowRight' && index < photos.length - 1) {
        onChangeIndex(index + 1);
      } else if (e.key === 'ArrowLeft' && index > 0) {
        onChangeIndex(index - 1);
      } else if (e.key === 'i' || e.key === 'I') {
        setShowInfo((v) => !v);
      } else if (e.key === ' ') {
        e.preventDefault();
        onStartSlideshowAt(index);
      } else if (e.key === 'F' && e.shiftKey) {
        void toggleFullscreen();
      } else if (e.key === 'f' || e.key === 'F') {
        onCurate(photo.id, { toggle_favorite: true });
      } else if (canEditRatings && e.key >= '0' && e.key <= '5') {
        onCurate(photo.id, { rating: Number(e.key) });
      } else if (canEditRatings && (e.key === 'p' || e.key === 'P')) {
        const curPick = detail?.pick_flag ?? photo.pick_flag;
        onCurate(photo.id, { pick_flag: curPick === 1 ? 0 : 1 });
      } else if (canEditRatings && (e.key === 'x' || e.key === 'X')) {
        const curPick = detail?.pick_flag ?? photo.pick_flag;
        onCurate(photo.id, { pick_flag: curPick === -1 ? 0 : -1 });
      } else if (canEditRatings && (e.key === 'u' || e.key === 'U')) {
        onCurate(photo.id, { pick_flag: 0 });
      } else if (e.key === 'd' || e.key === 'D') {
        void shareOrDownloadPhoto(
          { ...photo, filename: detail?.filename },
          'full',
          false
        );
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [photo, index, photos.length, canEditRatings, detail?.filename, detail?.pick_flag, onChangeIndex, onClose, onCurate, onStartSlideshowAt, toggleFullscreen]);

  if (!photo) return null;

  const isFav = (detail?.family_fav_count ?? photo.family_fav_count) > 0;
  const rating = detail?.rating ?? photo.rating;
  const pickFlag = detail?.pick_flag ?? photo.pick_flag;
  const imgSrc = zoomed && detail?.full_url ? detail.full_url : photo.view_url;

  const toggleZoom = () => {
    setScale((prev) => (prev > 1.05 ? 1 : 2.3));
    setPan({ x: 0, y: 0 });
  };

  return (
    <div
      className="app-overlay fixed inset-0 z-50 flex flex-col bg-black/95 backdrop-blur-md md:flex-row"
      onClick={onClose}
    >
      {/* Main Canvas */}
      <div
        className="relative flex flex-1 flex-col overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Top Overlay Toolbar */}
        <div
          className={`safe-pt pointer-events-none absolute inset-x-0 top-0 z-20 flex items-center justify-between bg-gradient-to-b from-black/80 via-black/40 to-transparent px-3 py-3 transition-opacity duration-200 sm:px-5 ${
            chromeVisible ? 'opacity-100' : 'opacity-0'
          }`}
        >
          <div className="pointer-events-auto flex items-center gap-2">
            <button
              type="button"
              aria-label="Close lightbox"
              onClick={onClose}
              className="rounded-full bg-black/55 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800"
            >
              <X className="h-5 w-5" />
            </button>
            <span className="rounded-full bg-black/50 px-3 py-1.5 text-xs font-medium text-zinc-300 backdrop-blur-md">
              {index + 1} / {photos.length}
            </span>
            {pickFlag === -1 && (
              <span className="flex items-center gap-1 rounded-full bg-rose-500/25 px-2.5 py-1 text-xs font-medium text-rose-200 ring-1 ring-rose-400/50 backdrop-blur-md">
                <FlagOff className="h-3 w-3" />
                Rejected
              </span>
            )}
            {pickFlag === 1 && (
              <span className="flex items-center gap-1 rounded-full bg-emerald-500/20 px-2.5 py-1 text-xs font-medium text-emerald-200 ring-1 ring-emerald-400/40 backdrop-blur-md">
                <Flag className="h-3 w-3" />
                Picked
              </span>
            )}
          </div>

          <div className="pointer-events-auto flex items-center gap-1.5">
            <button
              type="button"
              aria-label="Toggle favorite"
              onClick={() => onCurate(photo.id, { toggle_favorite: true })}
              className="rounded-full bg-black/55 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800"
            >
              <Heart className={`h-5 w-5 ${isFav ? 'fill-rose-500 text-rose-500' : ''}`} />
            </button>

            <button
              type="button"
              aria-label="Toggle zoom"
              onClick={toggleZoom}
              className="hidden rounded-full bg-black/55 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800 sm:flex"
            >
              {zoomed ? <ZoomOut className="h-5 w-5" /> : <ZoomIn className="h-5 w-5" />}
            </button>

            <button
              type="button"
              aria-label="Start slideshow from here"
              onClick={() => onStartSlideshowAt(index)}
              className="hidden rounded-full bg-black/55 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800 sm:flex"
            >
              <Play className="h-5 w-5" />
            </button>

            {fsSupported && (
              <button
                type="button"
                aria-label={isFullscreen ? 'Exit fullscreen' : 'Enter fullscreen'}
                title={isFullscreen ? 'Exit fullscreen (Shift+F)' : 'Enter fullscreen (Shift+F)'}
                onClick={() => void toggleFullscreen()}
                className={`rounded-full p-2.5 backdrop-blur-md transition ${
                  isFullscreen
                    ? 'bg-amber-400/20 text-amber-300 ring-1 ring-amber-400/40'
                    : 'bg-black/55 text-zinc-200 hover:bg-zinc-800'
                }`}
              >
                {isFullscreen ? (
                  <Minimize2 className="h-5 w-5" />
                ) : (
                  <Maximize2 className="h-5 w-5" />
                )}
              </button>
            )}

            <button
              type="button"
              aria-label="Share photo"
              onClick={() =>
                void shareOrDownloadPhoto({ ...photo, filename: detail?.filename }, 'full', true)
              }
              className="rounded-full bg-black/55 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800"
            >
              <Share2 className="h-5 w-5" />
            </button>

            <button
              type="button"
              aria-label="Download full JPEG"
              onClick={() =>
                void shareOrDownloadPhoto({ ...photo, filename: detail?.filename }, 'full', false)
              }
              className="hidden rounded-full bg-black/55 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800 sm:flex"
            >
              <Download className="h-5 w-5" />
            </button>

            <button
              type="button"
              aria-label="Toggle photo details"
              onClick={() => setShowInfo((v) => !v)}
              className={`rounded-full p-2.5 backdrop-blur-md transition ${
                showInfo
                  ? 'bg-amber-400 text-zinc-950'
                  : 'bg-black/55 text-zinc-200 hover:bg-zinc-800'
              }`}
            >
              <Info className="h-5 w-5" />
            </button>
          </div>
        </div>

        {/* Image Stage */}
        <div
          className="relative flex flex-1 touch-none items-center justify-center overflow-hidden p-1 sm:p-6"
          onDoubleClick={(e) => {
            e.stopPropagation();
            toggleZoom();
          }}
          onTouchStart={(e) => {
            if (e.touches.length === 2) {
              const dx = e.touches[0].clientX - e.touches[1].clientX;
              const dy = e.touches[0].clientY - e.touches[1].clientY;
              pinchRef.current = {
                dist: Math.max(10, Math.hypot(dx, dy)),
                startScale: scale,
              };
              singleTouchRef.current = null;
              setSwipeX(0);
              return;
            }
            if (e.touches.length === 1) {
              singleTouchRef.current = {
                x: e.touches[0].clientX,
                y: e.touches[0].clientY,
                px: pan.x,
                py: pan.y,
                moved: false,
              };
            }
          }}
          onTouchMove={(e) => {
            if (e.touches.length === 2 && pinchRef.current) {
              const dx = e.touches[0].clientX - e.touches[1].clientX;
              const dy = e.touches[0].clientY - e.touches[1].clientY;
              const dist = Math.hypot(dx, dy);
              const nextScale = Math.max(
                1,
                Math.min(3.5, pinchRef.current.startScale * (dist / pinchRef.current.dist))
              );
              setScale(nextScale);
              if (nextScale <= 1.02) {
                setPan({ x: 0, y: 0 });
              }
              return;
            }
            if (e.touches.length === 1 && singleTouchRef.current) {
              const dx = e.touches[0].clientX - singleTouchRef.current.x;
              const dy = e.touches[0].clientY - singleTouchRef.current.y;
              if (Math.hypot(dx, dy) > 8) {
                singleTouchRef.current.moved = true;
              }
              if (scale > 1.05) {
                setPan({
                  x: singleTouchRef.current.px + dx,
                  y: singleTouchRef.current.py + dy,
                });
              } else if (Math.abs(dx) > Math.abs(dy)) {
                setSwipeX(dx * 0.6);
              }
            }
          }}
          onTouchEnd={(e) => {
            if (e.touches.length < 2) {
              pinchRef.current = null;
            }
            if (!singleTouchRef.current || e.touches.length > 0 || e.changedTouches.length !== 1) {
              return;
            }
            const dx = e.changedTouches[0].clientX - singleTouchRef.current.x;
            const dy = e.changedTouches[0].clientY - singleTouchRef.current.y;
            const moved = singleTouchRef.current.moved;
            singleTouchRef.current = null;
            setSwipeX(0);

            if (!moved) {
              const now = Date.now();
              if (now - lastTapRef.current < 280) {
                lastTapRef.current = 0;
                toggleZoom();
              } else {
                lastTapRef.current = now;
                setChromeVisible((v) => !v);
              }
              return;
            }

            if (scale <= 1.05) {
              if (Math.abs(dx) > Math.abs(dy) && Math.abs(dx) > 55) {
                if (dx < 0 && index < photos.length - 1) onChangeIndex(index + 1);
                if (dx > 0 && index > 0) onChangeIndex(index - 1);
              } else if (dy < -70) {
                setShowInfo(true);
              } else if (dy > 85) {
                onClose();
              }
            }
          }}
          onPointerDown={(e) => {
            if (e.pointerType !== 'mouse' || !zoomed) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            dragStart.current = { x: e.clientX, y: e.clientY, px: pan.x, py: pan.y };
          }}
          onPointerMove={(e) => {
            if (e.pointerType !== 'mouse' || !zoomed || !dragStart.current) return;
            setPan({
              x: dragStart.current.px + (e.clientX - dragStart.current.x),
              y: dragStart.current.py + (e.clientY - dragStart.current.y),
            });
          }}
          onPointerUp={(e) => {
            if (e.pointerType === 'mouse') {
              dragStart.current = null;
            }
          }}
        >
          <img
            src={imgSrc}
            alt={detail?.title || detail?.filename || ''}
            draggable={false}
            style={{
              transform: zoomed
                ? `translate(${pan.x}px, ${pan.y}px) scale(${scale})`
                : swipeX !== 0
                  ? `translateX(${swipeX}px)`
                  : 'none',
            }}
            className={`max-h-full max-w-full select-none object-contain ${
              swipeX !== 0 || zoomed ? '' : 'transition-transform duration-200'
            } ${zoomed ? 'cursor-grab active:cursor-grabbing' : 'cursor-zoom-in'}`}
          />

          {/* Prev / Next Desktop Arrows */}
          {index > 0 && (
            <button
              type="button"
              aria-label="Previous photo"
              onClick={() => onChangeIndex(index - 1)}
              className="absolute left-3 hidden rounded-full bg-black/50 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800 sm:flex"
            >
              <ChevronLeft className="h-6 w-6" />
            </button>
          )}
          {index < photos.length - 1 && (
            <button
              type="button"
              aria-label="Next photo"
              onClick={() => onChangeIndex(index + 1)}
              className="absolute right-3 hidden rounded-full bg-black/50 p-2.5 text-zinc-200 backdrop-blur-md transition hover:bg-zinc-800 sm:flex"
            >
              <ChevronRight className="h-6 w-6" />
            </button>
          )}
        </div>

        {/* Bottom Quick-Rate Bar (interactive for Owner, read-only stars for Family) */}
        <div
          className={`safe-pb pointer-events-none absolute inset-x-0 bottom-0 z-20 flex items-center justify-center bg-gradient-to-t from-black/80 via-black/30 to-transparent px-4 py-3 transition-opacity duration-200 ${
            chromeVisible ? 'opacity-100' : 'opacity-0'
          }`}
        >
          <div className="pointer-events-auto flex items-center gap-1.5 rounded-full border border-zinc-800/80 bg-black/65 px-3.5 py-2 backdrop-blur-md">
            {[1, 2, 3, 4, 5].map((s) => (
              <button
                key={s}
                type="button"
                disabled={!canEditRatings}
                aria-label={`Rate ${s} stars`}
                onClick={() => onCurate(photo.id, { rating: rating === s ? 0 : s })}
                className="p-1 transition hover:scale-110 disabled:cursor-default disabled:hover:scale-100"
              >
                <Star
                  className={`h-5 w-5 ${
                    s <= rating ? 'fill-amber-400 text-amber-400' : 'text-zinc-500'
                  }`}
                />
              </button>
            ))}

            {canEditRatings && (
              <>
                <div className="mx-1 h-5 w-px bg-zinc-700/80" />
                <button
                  type="button"
                  aria-label="Toggle pick flag"
                  title="Pick (P)"
                  onClick={() => onCurate(photo.id, { pick_flag: pickFlag === 1 ? 0 : 1 })}
                  className={`flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium transition ${
                    pickFlag === 1
                      ? 'bg-emerald-500/25 text-emerald-200 ring-1 ring-emerald-400/50'
                      : 'text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200'
                  }`}
                >
                  <Flag className="h-3.5 w-3.5" />
                  <span className="hidden sm:inline">Pick</span>
                </button>
                <button
                  type="button"
                  aria-label="Toggle reject flag"
                  title="Reject (X)"
                  onClick={() => onCurate(photo.id, { pick_flag: pickFlag === -1 ? 0 : -1 })}
                  className={`flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium transition ${
                    pickFlag === -1
                      ? 'bg-rose-500/25 text-rose-200 ring-1 ring-rose-400/50'
                      : 'text-zinc-400 hover:bg-zinc-800 hover:text-rose-300'
                  }`}
                >
                  <FlagOff className="h-3.5 w-3.5" />
                  <span>Reject</span>
                </button>
              </>
            )}
          </div>
        </div>
      </div>

      {/* Attributes Side / Bottom Sheet */}
      <AttributesSheet
        open={showInfo}
        summary={photo}
        detail={detail}
        canEditRatings={canEditRatings}
        onClose={() => setShowInfo(false)}
        onCurate={(req) => onCurate(photo.id, req)}
        onFilterByFolder={(fid) => {
          onFilterByFolder(fid);
          onClose();
        }}
      />
    </div>
  );
}
