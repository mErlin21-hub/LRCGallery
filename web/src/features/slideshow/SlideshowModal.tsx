import { useEffect, useMemo, useRef, useState } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  Shuffle,
  X,
} from 'lucide-react';
import { fetchPhotos } from '../../api/client';
import type { PhotoFilters, PhotoSummary } from '../../api/types';
import { formatDateShort } from '../../lib/format';
import { useFullscreen } from '../../lib/useFullscreen';

interface SlideshowModalProps {
  photos: PhotoSummary[];
  filters: PhotoFilters;
  isSubset?: boolean;
  initialIndex?: number;
  onClose: () => void;
}

export function SlideshowModal({
  photos,
  filters,
  isSubset = false,
  initialIndex = 0,
  onClose,
}: SlideshowModalProps) {
  const { isSupported: fsSupported, isFullscreen, toggleFullscreen } = useFullscreen();
  const [orderPos, setOrderPos] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [shuffle, setShuffle] = useState(filters.sort === 'random');
  const [randomPhotos, setRandomPhotos] = useState<PhotoSummary[] | null>(null);
  const [loadingShuffle, setLoadingShuffle] = useState(false);
  const [intervalSec, setIntervalSec] = useState(5);
  const [hudVisible, setHudVisible] = useState(true);
  const refillingRef = useRef(false);

  const localOrdered = useMemo(() => {
    const start = Math.max(0, Math.min(initialIndex, Math.max(0, photos.length - 1)));
    const rotated = [...photos.slice(start), ...photos.slice(0, start)];
    if (!shuffle || !isSubset) return rotated;
    const copy = [...rotated];
    for (let i = copy.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      const tmp = copy[i];
      copy[i] = copy[j];
      copy[j] = tmp;
    }
    return copy;
  }, [photos, shuffle, isSubset, initialIndex]);

  const activePhotos = shuffle && !isSubset && randomPhotos ? randomPhotos : localOrdered;

  const toggleShuffle = async () => {
    if (loadingShuffle) return;
    if (shuffle) {
      setShuffle(false);
      setRandomPhotos(null);
      setOrderPos(0);
      return;
    }

    if (isSubset) {
      setShuffle(true);
      setOrderPos(0);
      return;
    }

    const current = activePhotos[orderPos];
    setLoadingShuffle(true);
    try {
      const page = await fetchPhotos({ ...filters, sort: 'random' }, undefined, 300);
      const fresh = page.items.filter(
        (p) => p.pick_flag !== -1 && (!current || p.id !== current.id)
      );
      const combined = current ? [current, ...fresh] : fresh;
      setRandomPhotos(combined.length > 0 ? combined : null);
      setShuffle(true);
      setOrderPos(0);
    } catch {
      setRandomPhotos(null);
      setShuffle(true);
      setOrderPos(0);
    } finally {
      setLoadingShuffle(false);
    }
  };

  // Auto-refill random queue from server when nearing the end of a large filtered slideshow
  useEffect(() => {
    if (
      !shuffle ||
      isSubset ||
      !randomPhotos ||
      randomPhotos.length < 50 ||
      orderPos < randomPhotos.length - 5 ||
      refillingRef.current
    ) {
      return;
    }
    refillingRef.current = true;
    void fetchPhotos({ ...filters, sort: 'random' }, undefined, 200)
      .then((page) => {
        setRandomPhotos((prev) => {
          if (!prev) return prev;
          const seen = new Set(prev.map((p) => p.id));
          const more = page.items.filter((p) => p.pick_flag !== -1 && !seen.has(p.id));
          return more.length > 0 ? [...prev, ...more] : prev;
        });
      })
      .catch(() => {})
      .finally(() => {
        refillingRef.current = false;
      });
  }, [shuffle, isSubset, randomPhotos, orderPos, filters]);

  useEffect(() => {
    if (!playing || activePhotos.length <= 1) return;
    const id = window.setInterval(() => {
      setOrderPos((p) => (p + 1) % activePhotos.length);
    }, intervalSec * 1000);
    return () => window.clearInterval(id);
  }, [playing, intervalSec, activePhotos.length]);

  useEffect(() => {
    let hideTimer = window.setTimeout(() => setHudVisible(false), 2600);
    const wake = () => {
      setHudVisible(true);
      window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(() => setHudVisible(false), 2600);
    };
    window.addEventListener('pointermove', wake);
    window.addEventListener('touchstart', wake);
    return () => {
      window.clearTimeout(hideTimer);
      window.removeEventListener('pointermove', wake);
      window.removeEventListener('touchstart', wake);
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      else if (e.key === ' ') {
        e.preventDefault();
        setPlaying((p) => !p);
      } else if (e.key === 'ArrowRight') {
        setOrderPos((p) => (p + 1) % Math.max(1, activePhotos.length));
      } else if (e.key === 'ArrowLeft') {
        setOrderPos((p) => (p - 1 + activePhotos.length) % Math.max(1, activePhotos.length));
      } else if (e.key === 'f' || e.key === 'F') {
        void toggleFullscreen();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [activePhotos.length, onClose, toggleFullscreen]);

  // Preload next slide for instant transitions
  useEffect(() => {
    if (activePhotos.length <= 1) return;
    const next = activePhotos[(orderPos + 1) % activePhotos.length];
    if (!next) return;
    const img = new Image();
    img.src = isFullscreen && next.full_url ? next.full_url : next.view_url;
  }, [activePhotos, orderPos, isFullscreen]);

  const currentPhoto = activePhotos[orderPos] ?? activePhotos[0];
  if (!currentPhoto) return null;

  const slideSrc = isFullscreen && currentPhoto.full_url ? currentPhoto.full_url : currentPhoto.view_url;

  return (
    <div
      style={{
        background: `radial-gradient(circle at center, ${currentPhoto.dominant_hex}33 0%, #050507 70%)`,
      }}
      className="fixed inset-0 z-50 flex items-center justify-center overflow-hidden bg-black transition-colors duration-700"
    >
      <img
        key={currentPhoto.id}
        src={slideSrc}
        alt=""
        className="max-h-full max-w-full select-none object-contain p-2 transition-opacity duration-500 sm:p-6"
      />

      {/* Minimal Caption Overlay */}
      <div className="safe-pb pointer-events-none absolute bottom-5 left-5 rounded-full bg-black/45 px-3.5 py-1.5 text-xs text-zinc-200 backdrop-blur-md">
        {formatDateShort(currentPhoto.captured_at)}
        <span className="ml-2 text-zinc-400">
          {orderPos + 1} / {activePhotos.length}
        </span>
      </div>

      {/* Auto-Hiding Controls HUD */}
      <div
        className={`safe-pt fixed inset-x-0 top-0 z-20 flex items-center justify-between px-4 py-3 transition-opacity duration-300 ${
          hudVisible ? 'opacity-100' : 'pointer-events-none opacity-0'
        }`}
      >
        <button
          type="button"
          onClick={onClose}
          className="rounded-full bg-black/60 p-2 text-zinc-200 backdrop-blur-md hover:bg-zinc-800"
        >
          <X className="h-5 w-5" />
        </button>

        <div className="flex items-center gap-2 rounded-full border border-zinc-800 bg-black/70 px-3 py-1.5 text-xs text-zinc-200 backdrop-blur-md">
          <button
            type="button"
            aria-label="Previous slide"
            onClick={() =>
              setOrderPos((p) => (p - 1 + activePhotos.length) % Math.max(1, activePhotos.length))
            }
            className="p-1 hover:text-white"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>

          <button
            type="button"
            aria-label={playing ? 'Pause slideshow' : 'Play slideshow'}
            onClick={() => setPlaying((p) => !p)}
            className="rounded-full bg-amber-400 p-1.5 text-zinc-950 hover:bg-amber-300"
          >
            {playing ? <Pause className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5 fill-current" />}
          </button>

          <button
            type="button"
            aria-label="Next slide"
            onClick={() => setOrderPos((p) => (p + 1) % Math.max(1, activePhotos.length))}
            className="p-1 hover:text-white"
          >
            <ChevronRight className="h-4 w-4" />
          </button>

          <div className="mx-1 h-4 w-px bg-zinc-700" />

          <button
            type="button"
            disabled={loadingShuffle}
            onClick={() => void toggleShuffle()}
            className={`flex items-center gap-1 rounded-full px-2 py-1 disabled:opacity-60 ${
              shuffle ? 'bg-amber-400/20 text-amber-300' : 'text-zinc-400 hover:text-zinc-200'
            }`}
          >
            <Shuffle className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">{loadingShuffle ? 'Shuffling…' : 'Shuffle'}</span>
          </button>

          <select
            value={intervalSec}
            onChange={(e) => setIntervalSec(Number(e.target.value))}
            aria-label="Slide duration"
            className="rounded-lg bg-zinc-900 px-1.5 py-1 text-zinc-200 focus:outline-none"
          >
            {[3, 5, 8, 12].map((sec) => (
              <option key={sec} value={sec}>
                {sec}s
              </option>
            ))}
          </select>

          {fsSupported && (
            <button
              type="button"
              aria-label={isFullscreen ? 'Exit fullscreen' : 'Enter fullscreen'}
              title={isFullscreen ? 'Exit fullscreen (F)' : 'Enter fullscreen (F)'}
              onClick={() => void toggleFullscreen()}
              className={`p-1 transition ${
                isFullscreen ? 'text-amber-300 hover:text-amber-200' : 'text-zinc-300 hover:text-white'
              }`}
            >
              {isFullscreen ? <Minimize2 className="h-4 w-4" /> : <Maximize2 className="h-4 w-4" />}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
