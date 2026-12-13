import { fetchZipBlob, getDownloadUrl } from '../../api/client';
import type { PhotoDetail, PhotoSummary, ZipExportRequest } from '../../api/types';

export async function shareOrDownloadPhoto(
  photo: Pick<PhotoSummary | PhotoDetail, 'id' | 'view_url'> & { filename?: string },
  size: 'full' | 'view' = 'full',
  preferShare = false
): Promise<'shared' | 'downloaded'> {
  const url = getDownloadUrl(photo.id, size);

  if (preferShare && typeof navigator !== 'undefined' && typeof navigator.share === 'function') {
    try {
      const resp = await fetch(url);
      if (resp.ok) {
        const blob = await resp.blob();
        const ext = size === 'view' ? 'webp' : 'jpg';
        const name = photo.filename
          ? `${photo.filename.replace(/\.[^.]+$/, '')}.${ext}`
          : `photo_${photo.id}.${ext}`;
        const file = new File([blob], name, { type: blob.type || 'image/jpeg' });
        if (navigator.canShare && navigator.canShare({ files: [file] })) {
          await navigator.share({ files: [file], title: name });
          return 'shared';
        }
      }
    } catch (err) {
      // User cancelled share or share failed — fall through only if not AbortError
      if (err instanceof Error && err.name === 'AbortError') {
        return 'shared';
      }
    }
  }

  const a = document.createElement('a');
  a.href = url;
  a.download = '';
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  return 'downloaded';
}

export async function downloadZipArchive(
  req: ZipExportRequest,
  archiveName = 'lrcgallery-export.zip'
): Promise<void> {
  const blob = await fetchZipBlob(req);
  const url = URL.createObjectURL(blob);
  try {
    const a = document.createElement('a');
    a.href = url;
    a.download = archiveName;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
  } finally {
    window.setTimeout(() => URL.revokeObjectURL(url), 5000);
  }
}
