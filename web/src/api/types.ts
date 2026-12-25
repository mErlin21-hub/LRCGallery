export interface CollectionRef {
  lrc_id: string;
  name: string;
  is_smart: boolean;
}

export interface PhotoSummary {
  id: number;
  lrc_uuid: string;
  content_rev: number;
  meta_rev: number;
  captured_at: number;
  width: number;
  height: number;
  aspect_ratio: number;
  thumbhash: string;
  dominant_hex: string;
  rating: number;
  pick_flag: number;
  color_label: string | null;
  family_fav_count: number;
  thumb_url: string;
  view_url: string;
  full_url?: string;
}

export interface PhotoPageResponse {
  items: PhotoSummary[];
  next_cursor: string | null;
}

export interface PhotoDetail {
  id: number;
  lrc_uuid: string;
  content_rev: number;
  meta_rev: number;
  captured_at: number;
  captured_year: number;
  captured_ym: number;
  width: number;
  height: number;
  aspect_ratio: number;
  thumbhash: string;
  dominant_hex: string;
  rating: number;
  pick_flag: number;
  color_label: string | null;
  family_fav_count: number;
  folder_id: number | null;
  folder_path: string | null;
  folder_name: string | null;
  camera_make: string | null;
  camera_model: string | null;
  lens: string | null;
  focal_length_mm: number | null;
  aperture: number | null;
  shutter_speed: string | null;
  iso: number | null;
  gps_lat: number | null;
  gps_lon: number | null;
  location_city: string | null;
  location_country: string | null;
  filename: string;
  title: string | null;
  caption: string | null;
  full_long_edge: number;
  file_size_full: number;
  collections: CollectionRef[];
  keywords: string[];
  thumb_url: string;
  view_url: string;
  full_url: string;
}

export interface TimelineBucket {
  ym: number;
  count: number;
}

export interface TimelineBucketsResponse {
  buckets: TimelineBucket[];
}

export interface FacetBucket {
  id: number | null;
  value: string;
  label: string;
  count: number;
}

export interface FacetsResponse {
  total: number;
  years: FacetBucket[];
  folders: FacetBucket[];
  collections: FacetBucket[];
  cameras: FacetBucket[];
  lenses: FacetBucket[];
  ratings: FacetBucket[];
  color_labels: FacetBucket[];
  keywords: FacetBucket[];
}

export interface FolderItem {
  id: number;
  path: string;
  name: string;
  year: number | null;
  photo_count: number;
  cover_thumb_url: string | null;
  cover_thumbhash: string | null;
}

export interface CollectionItem {
  id: number;
  lrc_id: string;
  name: string;
  is_smart: boolean;
  photo_count: number;
}

export type PhotoSort = 'date_desc' | 'date_asc' | 'updated_desc' | 'rating_desc' | 'random';

export interface PhotoFilters {
  q?: string;
  year?: number;
  ym?: number;
  folder_id?: number;
  collection_id?: number;
  camera_id?: number;
  lens_id?: number;
  keyword_id?: number;
  min_rating?: number;
  max_rating?: number;
  pick_flag?: number;
  color_label?: string;
  fav_only?: boolean;
  focal_min?: number;
  focal_max?: number;
  iso_min?: number;
  iso_max?: number;
  sort?: PhotoSort;
}

export interface CurationUpdateRequest {
  rating?: number;
  pick_flag?: number;
  color_label?: string | null;
  toggle_favorite?: boolean;
}

export interface CurationUpdateResponse {
  id: number;
  rating: number;
  pick_flag: number;
  color_label: string | null;
  family_fav_count: number;
  meta_rev: number;
}

export interface ZipExportRequest {
  photo_ids?: number[];
  folder_id?: number;
  collection_id?: number;
  size?: 'full' | 'view';
}

export interface AuthUser {
  id: number;
  username: string;
  display_name: string;
  role: 'owner' | 'family' | 'tv';
}

export interface AuthStatusResponse {
  setup_required: boolean;
  auth_enforced: boolean;
  user: AuthUser | null;
}

export interface AdminStatusResponse {
  total_photos: number;
  db_size_bytes: number;
  pending_outbox: number;
  back_sync_enabled: boolean;
  backups: string[];
}
