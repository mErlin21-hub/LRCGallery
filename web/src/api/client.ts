import type {
  AdminStatusResponse,
  AuthStatusResponse,
  AuthUser,
  CollectionItem,
  CurationUpdateRequest,
  CurationUpdateResponse,
  FacetsResponse,
  FolderItem,
  PhotoDetail,
  PhotoFilters,
  PhotoPageResponse,
  TimelineBucketsResponse,
  ZipExportRequest,
} from './types';

function buildQuery(filters: PhotoFilters, extra?: Record<string, string | number | undefined>): string {
  const params = new URLSearchParams();
  for (const [k, v] of Object.entries(filters)) {
    if (v !== undefined && v !== null && v !== '' && v !== false) {
      params.set(k, String(v));
    }
  }
  if (extra) {
    for (const [k, v] of Object.entries(extra)) {
      if (v !== undefined && v !== null && v !== '') {
        params.set(k, String(v));
      }
    }
  }
  const qs = params.toString();
  return qs ? `?${qs}` : '';
}

async function fetchJson<T>(url: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(url, init);
  if (!resp.ok) {
    let message = `Request failed (${resp.status})`;
    try {
      const err = (await resp.json()) as { message?: string };
      if (err?.message) message = err.message;
    } catch {
      // ignore non-json error body
    }
    throw new Error(message);
  }
  return resp.json() as Promise<T>;
}

export function fetchPhotos(
  filters: PhotoFilters,
  cursor?: string | null,
  limit = 100
): Promise<PhotoPageResponse> {
  const qs = buildQuery(filters, {
    cursor: cursor ?? undefined,
    limit,
  });
  return fetchJson<PhotoPageResponse>(
    `/api/v1/photos${qs}`,
    filters.sort === 'random' ? { cache: 'no-store' } : undefined
  );
}

export function fetchPhotoDetail(id: number): Promise<PhotoDetail> {
  return fetchJson<PhotoDetail>(`/api/v1/photos/${id}`);
}

export function fetchTimelineBuckets(filters: PhotoFilters): Promise<TimelineBucketsResponse> {
  const qs = buildQuery(filters);
  return fetchJson<TimelineBucketsResponse>(`/api/v1/timeline/buckets${qs}`);
}

export function fetchFacets(filters: PhotoFilters): Promise<FacetsResponse> {
  const qs = buildQuery(filters);
  return fetchJson<FacetsResponse>(`/api/v1/facets${qs}`);
}

export function fetchFolders(): Promise<FolderItem[]> {
  return fetchJson<FolderItem[]>('/api/v1/folders');
}

export function fetchCollections(): Promise<CollectionItem[]> {
  return fetchJson<CollectionItem[]>('/api/v1/collections');
}

export function updateCuration(
  id: number,
  body: CurationUpdateRequest
): Promise<CurationUpdateResponse> {
  return fetchJson<CurationUpdateResponse>(`/api/v1/photos/${id}/curation`, {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
}

export function getDownloadUrl(id: number, size: 'full' | 'view' = 'full'): string {
  return `/api/v1/photos/${id}/download?size=${size}`;
}

export async function fetchZipBlob(req: ZipExportRequest): Promise<Blob> {
  const resp = await fetch('/api/v1/exports/zip', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(req),
  });
  if (!resp.ok) {
    throw new Error(`ZIP export failed (${resp.status})`);
  }
  return resp.blob();
}

export function fetchAuthStatus(): Promise<AuthStatusResponse> {
  return fetchJson<AuthStatusResponse>('/api/v1/auth/status');
}

export function setupOwner(body: {
  username: string;
  display_name: string;
  password: string;
}): Promise<AuthStatusResponse> {
  return fetchJson<AuthStatusResponse>('/api/v1/auth/setup', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
}

export function loginUser(body: {
  username: string;
  password: string;
}): Promise<AuthStatusResponse> {
  return fetchJson<AuthStatusResponse>('/api/v1/auth/login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
}

export function logoutUser(): Promise<{ ok: boolean }> {
  return fetchJson<{ ok: boolean }>('/api/v1/auth/logout', { method: 'POST' });
}

export function fetchAdminStatus(): Promise<AdminStatusResponse> {
  return fetchJson<AdminStatusResponse>('/api/v1/admin/status');
}

export function updateAdminSettings(body: {
  back_sync_enabled?: boolean;
}): Promise<AdminStatusResponse> {
  return fetchJson<AdminStatusResponse>('/api/v1/admin/settings', {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
}

export function clearPendingOutbox(): Promise<{ cleared: number }> {
  return fetchJson<{ cleared: number }>('/api/v1/admin/outbox/clear', {
    method: 'POST',
  });
}

export function triggerBackup(): Promise<{ filename: string; backups: string[] }> {
  return fetchJson<{ filename: string; backups: string[] }>('/api/v1/admin/backup', {
    method: 'POST',
  });
}

export function fetchUsers(): Promise<AuthUser[]> {
  return fetchJson<AuthUser[]>('/api/v1/admin/users');
}

export function createHouseholdUser(body: {
  username: string;
  display_name: string;
  password: string;
  role: 'owner' | 'family' | 'tv';
}): Promise<AuthUser> {
  return fetchJson<AuthUser>('/api/v1/admin/users', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
}

export function deleteHouseholdUser(id: number): Promise<{ deleted: boolean }> {
  return fetchJson<{ deleted: boolean }>(`/api/v1/admin/users/${id}`, {
    method: 'DELETE',
  });
}

export function approveDevicePin(user_code: string): Promise<{ approved: boolean }> {
  return fetchJson<{ approved: boolean }>('/api/v1/auth/device/approve', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ user_code }),
  });
}
