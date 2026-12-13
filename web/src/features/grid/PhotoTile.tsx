import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { Check, Flag, FlagOff, Heart, Star } from 'lucide-react';
import type { PhotoSummary } from '../../api/types';
import { decodeThumbHashUrl } from '../../lib/thumbhash';

interface PhotoTileProps {
  photo: PhotoSummary;
  width: number;
  height: number;
  selected: boolean;
  selectionActive: boolean;
  square?: boolean;
  onOpen: (photoId: number) => void;
  onToggleSelect: (photoId: number) => void;
}

export const PhotoTile = memo(function PhotoTile({
  photo,
  width,
  height,
  selected,
  selectionActive,
  square = false,
  onOpen,
  onToggleSelect,
}: PhotoTileProps) {
  const imgRef = useRef<HTMLImageElement | null>(null);
  const [loaded, setLoaded] = useState(false);
  const longPressTimer = useRef<number | null>(null);
  const pressOrigin = useRef<{ x: number; y: number } | null>(null);
  const longPressed = useRef(false);

  useEffect(() => {
    const el = imgRef.current;
    if (el && el.complete && el.naturalWidth > 0) {
      setLoaded(true);
    } else {
      setLoaded(false);
    }
  }, [photo.thumb_url]);

  const placeholderUrl = useMemo(
    () => decodeThumbHashUrl(photo.thumbhash),
    [photo.thumbhash]
  );

  const clearLongPress = () => {
    pressOrigin.current = null;
    if (longPressTimer.current !== null) {
      window.clearTimeout(longPressTimer.current);
      longPressTimer.current = null;
    }
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    longPressed.current = false;
    pressOrigin.current = { x: e.clientX, y: e.clientY };
    longPressTimer.current = window.setTimeout(() => {
      longPressed.current = true;
      onToggleSelect(photo.id);
    }, 450);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!pressOrigin.current) return;
    const dist = Math.hypot(e.clientX - pressOrigin.current.x, e.clientY - pressOrigin.current.y);
    if (dist > 8) {
      clearLongPress();
    }
  };

  const handleClick = () => {
    if (longPressed.current) return;
    if (selectionActive) {
      onToggleSelect(photo.id);
    } else {
      onOpen(photo.id);
    }
  };

  const isRejected = photo.pick_flag === -1;
  const isPicked = photo.pick_flag === 1;

  return (
    <div
      style={{
        width,
        height,
        backgroundColor: photo.dominant_hex || '#18181b',
      }}
      onClick={handleClick}
      onPointerDown={handlePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={clearLongPress}
      onPointerCancel={clearLongPress}
      onPointerLeave={clearLongPress}
      className={`group relative shrink-0 cursor-pointer overflow-hidden select-none transition-transform duration-150 ${
        square ? 'rounded-[2px]' : 'rounded-[4px]'
      } ${
        selected ? 'scale-[0.96] ring-2 ring-amber-400 ring-offset-2 ring-offset-[#0a0a0c]' : ''
      }`}
    >
      {placeholderUrl && !loaded && (
        <img
          src={placeholderUrl}
          alt=""
          aria-hidden="true"
          className="absolute inset-0 h-full w-full scale-105 object-cover blur-[1px]"
        />
      )}

      <img
        ref={imgRef}
        src={photo.thumb_url}
        alt=""
        loading="lazy"
        decoding="async"
        onLoad={() => setLoaded(true)}
        className={`relative h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02] ${
          loaded ? (isRejected ? 'opacity-45' : 'opacity-100') : 'opacity-0'
        }`}
      />

      {/* Subtle hover gradient */}
      <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/50 via-transparent to-black/25 opacity-0 transition-opacity duration-200 group-hover:opacity-100" />

      {/* Selection checkbox */}
      <button
        type="button"
        aria-label={selected ? 'Deselect photo' : 'Select photo'}
        onClick={(e) => {
          e.stopPropagation();
          onToggleSelect(photo.id);
        }}
        className={`absolute top-1.5 left-1.5 flex h-6 w-6 items-center justify-center rounded-full border transition-all sm:top-2 sm:left-2 ${
          selected
            ? 'border-amber-400 bg-amber-400 text-zinc-950 opacity-100 shadow-md'
            : selectionActive
              ? 'border-white/70 bg-black/45 text-transparent opacity-100'
              : 'border-white/60 bg-black/40 text-transparent opacity-0 group-hover:opacity-100'
        }`}
      >
        <Check className="h-3.5 w-3.5 stroke-[3]" />
      </button>

      {/* Badges: Reject / Pick Flag, Family Heart & Star Rating */}
      {(photo.family_fav_count > 0 || photo.rating > 0 || isRejected || isPicked) && (
        <div className="pointer-events-none absolute right-1 bottom-1 flex items-center gap-1 rounded-full bg-black/55 px-1.5 py-0.5 text-[10px] font-medium text-white backdrop-blur-sm sm:right-1.5 sm:bottom-1.5 sm:text-[11px]">
          {isRejected && (
            <FlagOff className="h-2.5 w-2.5 text-rose-400 sm:h-3 sm:w-3" />
          )}
          {isPicked && (
            <Flag className="h-2.5 w-2.5 text-emerald-400 sm:h-3 sm:w-3" />
          )}
          {photo.family_fav_count > 0 && (
            <Heart className="h-2.5 w-2.5 fill-rose-500 text-rose-500 sm:h-3 sm:w-3" />
          )}
          {photo.rating > 0 && (
            <span className="flex items-center gap-0.5 text-amber-300">
              <Star className="h-2.5 w-2.5 fill-amber-400 text-amber-400 sm:h-3 sm:w-3" />
              <span>{photo.rating}</span>
            </span>
          )}
        </div>
      )}
    </div>
  );
});
