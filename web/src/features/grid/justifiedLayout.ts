import type { PhotoSummary } from '../../api/types';

export interface LayoutTile {
  photo: PhotoSummary;
  index: number;
  width: number;
  height: number;
}

export interface JustifiedRow {
  rowIndex: number;
  height: number;
  tiles: LayoutTile[];
}

export function computeJustifiedRows(
  photos: PhotoSummary[],
  containerWidth: number,
  targetRowHeight: number,
  gap: number
): JustifiedRow[] {
  if (containerWidth <= 0 || photos.length === 0) return [];

  const rows: JustifiedRow[] = [];
  let current: { photo: PhotoSummary; index: number; ar: number }[] = [];
  let sumAr = 0;

  for (let i = 0; i < photos.length; i++) {
    const photo = photos[i];
    const ar = Math.max(0.35, Math.min(3.5, photo.aspect_ratio || 1.5));
    current.push({ photo, index: i, ar });
    sumAr += ar;

    const totalGap = gap * (current.length - 1);
    const idealRowWidth = sumAr * targetRowHeight + totalGap;

    if (idealRowWidth >= containerWidth) {
      const availWidth = Math.max(1, containerWidth - totalGap);
      const rowHeight = Math.max(80, Math.round(availWidth / sumAr));
      const tiles: LayoutTile[] = [];
      let usedWidth = 0;

      for (let j = 0; j < current.length; j++) {
        const item = current[j];
        const w =
          j === current.length - 1
            ? Math.max(40, availWidth - usedWidth)
            : Math.max(40, Math.round(item.ar * rowHeight));
        usedWidth += w;
        tiles.push({
          photo: item.photo,
          index: item.index,
          width: w,
          height: rowHeight,
        });
      }

      rows.push({
        rowIndex: rows.length,
        height: rowHeight,
        tiles,
      });

      current = [];
      sumAr = 0;
    }
  }

  // Last incomplete row stays left-aligned at targetRowHeight without stretching awkwardly
  if (current.length > 0) {
    const rowHeight = Math.round(targetRowHeight);
    const tiles: LayoutTile[] = current.map((item) => ({
      photo: item.photo,
      index: item.index,
      width: Math.max(40, Math.round(item.ar * rowHeight)),
      height: rowHeight,
    }));
    rows.push({
      rowIndex: rows.length,
      height: rowHeight,
      tiles,
    });
  }

  return rows;
}
