import {
  Camera,
  Calendar,
  Download,
  Flag,
  Folder,
  Heart,
  MapPin,
  Share2,
  Star,
  Tag,
  X,
} from 'lucide-react';
import type { CurationUpdateRequest, PhotoDetail, PhotoSummary } from '../../api/types';
import {
  formatBytes,
  formatDateTime,
  formatExposurePills,
  pickFlagLabel,
} from '../../lib/format';
import { shareOrDownloadPhoto } from '../export/exportActions';

interface AttributesSheetProps {
  open: boolean;
  summary: PhotoSummary;
  detail?: PhotoDetail;
  canEditRatings: boolean;
  onClose: () => void;
  onCurate: (req: CurationUpdateRequest) => void;
  onFilterByFolder: (folderId: number) => void;
}

export function AttributesSheet({
  open,
  summary,
  detail,
  canEditRatings,
  onClose,
  onCurate,
  onFilterByFolder,
}: AttributesSheetProps) {
  if (!open) return null;

  const rating = detail?.rating ?? summary.rating;
  const pickFlag = detail?.pick_flag ?? summary.pick_flag;
  const isFav = (detail?.family_fav_count ?? summary.family_fav_count) > 0;

  const exposurePills = detail
    ? formatExposurePills({
        focal_length_mm: detail.focal_length_mm,
        aperture: detail.aperture,
        shutter_speed: detail.shutter_speed,
        iso: detail.iso,
      })
    : [];

  return (
    <aside
      onClick={(e) => e.stopPropagation()}
      className="safe-pb fixed inset-x-0 bottom-0 z-50 flex max-h-[78vh] flex-col rounded-t-3xl border-t border-zinc-800 bg-[#121217]/95 backdrop-blur-xl md:static md:h-full md:max-h-none md:w-[360px] md:shrink-0 md:rounded-none md:border-t-0 md:border-l"
    >
      <div className="flex items-center justify-between border-b border-zinc-800/80 px-4 py-3">
        <span className="truncate text-sm font-semibold text-zinc-100">
          {detail?.title || detail?.filename || `Photo #${summary.id}`}
        </span>
        <button
          type="button"
          aria-label="Close attributes"
          onClick={onClose}
          className="rounded-lg p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 space-y-5 overflow-y-auto p-4 text-xs">
        {/* Interactive Curation Bar */}
        <div className="space-y-2.5 rounded-2xl border border-zinc-800 bg-zinc-900/70 p-3">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-medium uppercase tracking-wider text-zinc-400">
              Rating & Favorite
            </span>
            <button
              type="button"
              onClick={() => onCurate({ toggle_favorite: true })}
              className={`flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium transition ${
                isFav
                  ? 'bg-rose-500/20 text-rose-300 ring-1 ring-rose-500/50'
                  : 'bg-zinc-800 text-zinc-300 hover:bg-zinc-700'
              }`}
            >
              <Heart className={`h-3.5 w-3.5 ${isFav ? 'fill-rose-500 text-rose-500' : ''}`} />
              <span>{isFav ? 'Favorited' : 'Favorite'}</span>
            </button>
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1">
              {[1, 2, 3, 4, 5].map((star) => (
                <button
                  key={star}
                  type="button"
                  disabled={!canEditRatings}
                  aria-label={`Rate ${star} stars`}
                  onClick={() => onCurate({ rating: rating === star ? 0 : star })}
                  className="rounded-lg p-1 transition hover:bg-zinc-800 disabled:cursor-default disabled:hover:bg-transparent"
                >
                  <Star
                    className={`h-5 w-5 ${
                      star <= rating
                        ? 'fill-amber-400 text-amber-400'
                        : 'text-zinc-600 hover:text-zinc-400'
                    }`}
                  />
                </button>
              ))}
            </div>

            {canEditRatings && (
              <div className="flex items-center gap-1">
                {[
                  { label: 'Pick', val: 1 },
                  { label: 'Reject', val: -1 },
                ].map((btn) => {
                  const active = pickFlag === btn.val;
                  return (
                    <button
                      key={btn.label}
                      type="button"
                      onClick={() => onCurate({ pick_flag: active ? 0 : btn.val })}
                      className={`flex items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-medium transition ${
                        active
                          ? btn.val === 1
                            ? 'bg-emerald-500/20 text-emerald-300 ring-1 ring-emerald-500/50'
                            : 'bg-rose-500/20 text-rose-300 ring-1 ring-rose-500/50'
                          : 'bg-zinc-800 text-zinc-400 hover:text-zinc-200'
                      }`}
                    >
                      <Flag className="h-3 w-3" />
                      {btn.label}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        </div>

        {/* Share & Download */}
        <div className="grid grid-cols-3 gap-2">
          <button
            type="button"
            onClick={() => shareOrDownloadPhoto({ ...summary, filename: detail?.filename }, 'full', true)}
            className="flex items-center justify-center gap-1.5 rounded-xl bg-amber-400 px-2.5 py-2 font-semibold text-zinc-950 transition hover:bg-amber-300"
          >
            <Share2 className="h-3.5 w-3.5" />
            Share
          </button>
          <button
            type="button"
            onClick={() => shareOrDownloadPhoto({ ...summary, filename: detail?.filename }, 'full', false)}
            className="flex items-center justify-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-800 px-2.5 py-2 font-medium text-zinc-100 hover:bg-zinc-700"
          >
            <Download className="h-3.5 w-3.5" />
            Full
          </button>
          <button
            type="button"
            onClick={() => shareOrDownloadPhoto({ ...summary, filename: detail?.filename }, 'view', false)}
            className="flex items-center justify-center gap-1.5 rounded-xl border border-zinc-700 bg-zinc-800 px-2.5 py-2 font-medium text-zinc-100 hover:bg-zinc-700"
          >
            <Download className="h-3.5 w-3.5" />
            2K Web
          </button>
        </div>

        {detail ? (
          <>
            {/* Caption */}
            {detail.caption && (
              <p className="rounded-xl bg-zinc-900/60 p-3 text-zinc-300 leading-relaxed">
                {detail.caption}
              </p>
            )}

            {/* Exposure Pills */}
            {exposurePills.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {exposurePills.map((pill) => (
                  <span
                    key={pill}
                    className="rounded-lg border border-zinc-800 bg-zinc-900 px-2.5 py-1 font-mono text-[11px] text-zinc-200"
                  >
                    {pill}
                  </span>
                ))}
              </div>
            )}

            {/* Camera & Capture Info */}
            <div className="space-y-2.5 text-zinc-300">
              {(detail.camera_model || detail.lens) && (
                <div className="flex items-start gap-2.5">
                  <Camera className="mt-0.5 h-4 w-4 shrink-0 text-zinc-500" />
                  <div>
                    <div className="font-medium text-zinc-100">
                      {[detail.camera_make, detail.camera_model].filter(Boolean).join(' ')}
                    </div>
                    {detail.lens && <div className="text-zinc-400">{detail.lens}</div>}
                  </div>
                </div>
              )}

              <div className="flex items-start gap-2.5">
                <Calendar className="mt-0.5 h-4 w-4 shrink-0 text-zinc-500" />
                <div>
                  <div className="text-zinc-100">{formatDateTime(detail.captured_at)}</div>
                  <div className="text-zinc-500">
                    {detail.width} × {detail.height} • {detail.full_long_edge}px master •{' '}
                    {formatBytes(detail.file_size_full)} • {pickFlagLabel(detail.pick_flag)}
                  </div>
                </div>
              </div>

              {(detail.location_city || detail.location_country) && (
                <div className="flex items-center gap-2.5">
                  <MapPin className="h-4 w-4 shrink-0 text-zinc-500" />
                  <span>
                    {[detail.location_city, detail.location_country].filter(Boolean).join(', ')}
                  </span>
                </div>
              )}

              {detail.folder_id && detail.folder_name && (
                <div className="flex items-center gap-2.5">
                  <Folder className="h-4 w-4 shrink-0 text-zinc-500" />
                  <button
                    type="button"
                    onClick={() => onFilterByFolder(detail.folder_id!)}
                    className="text-left font-medium text-amber-300 hover:underline"
                  >
                    {detail.folder_name}
                  </button>
                </div>
              )}
            </div>

            {/* Collections */}
            {detail.collections.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                  Collections
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {detail.collections.map((col) => (
                    <span
                      key={col.lrc_id}
                      className="rounded-lg border border-zinc-800 bg-zinc-900 px-2 py-1 text-zinc-300"
                    >
                      {col.name}
                    </span>
                  ))}
                </div>
              </div>
            )}

            {/* Keywords */}
            {detail.keywords.length > 0 && (
              <div className="space-y-1.5">
                <div className="flex items-center gap-1 text-[11px] font-semibold uppercase tracking-wider text-zinc-400">
                  <Tag className="h-3 w-3" />
                  Keywords
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {detail.keywords.map((kw) => (
                    <span
                      key={kw}
                      className="rounded-md bg-zinc-800/80 px-2 py-0.5 text-[11px] text-zinc-300"
                    >
                      {kw.replace(/\|/g, ' › ')}
                    </span>
                  ))}
                </div>
              </div>
            )}
          </>
        ) : (
          <div className="py-6 text-center text-zinc-500">Loading EXIF details…</div>
        )}
      </div>
    </aside>
  );
}
