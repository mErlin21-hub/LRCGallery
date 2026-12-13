const MONTHS_SHORT = [
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
  'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
];

export function formatYm(ym: number): string {
  const year = Math.floor(ym / 100);
  const monthIdx = (ym % 100) - 1;
  const mon = MONTHS_SHORT[monthIdx] ?? 'Jan';
  return `${mon} ${year}`;
}

export function formatDateTime(epochMs: number): string {
  const d = new Date(epochMs);
  return d.toLocaleDateString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  }) + ' • ' + d.toLocaleTimeString(undefined, {
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function formatDateShort(epochMs: number): string {
  return new Date(epochMs).toLocaleDateString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  });
}

export function formatExposurePills(params: {
  focal_length_mm: number | null;
  aperture: number | null;
  shutter_speed: string | null;
  iso: number | null;
}): string[] {
  const pills: string[] = [];
  if (params.focal_length_mm != null) {
    pills.push(`${Math.round(params.focal_length_mm)}mm`);
  }
  if (params.aperture != null) {
    pills.push(`f/${params.aperture}`);
  }
  if (params.shutter_speed) {
    pills.push(params.shutter_speed);
  }
  if (params.iso != null) {
    pills.push(`ISO ${params.iso}`);
  }
  return pills;
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(0)} KB`;
  const mb = kb / 1024;
  return `${mb.toFixed(1)} MB`;
}

export function pickFlagLabel(flag: number): string {
  if (flag === 1) return 'Picked';
  if (flag === -1) return 'Rejected';
  return 'Unflagged';
}
