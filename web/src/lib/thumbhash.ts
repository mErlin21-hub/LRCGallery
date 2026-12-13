import { thumbHashToDataURL } from 'thumbhash';

const MAX_CACHE = 4000;
const cache = new Map<string, string>();

export function decodeThumbHashUrl(base64: string | null | undefined): string | null {
  if (!base64) return null;
  const cached = cache.get(base64);
  if (cached) return cached;

  try {
    const bin = atob(base64);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) {
      bytes[i] = bin.charCodeAt(i);
    }
    const dataUrl = thumbHashToDataURL(bytes);
    if (cache.size >= MAX_CACHE) {
      const oldestKey = cache.keys().next().value;
      if (oldestKey !== undefined) cache.delete(oldestKey);
    }
    cache.set(base64, dataUrl);
    return dataUrl;
  } catch {
    return null;
  }
}
