use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CollectionRef {
    pub lrc_id: String,
    pub name: String,
    #[serde(default)]
    pub is_smart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IngestMetadata {
    pub lrc_uuid: String,
    pub develop_hash: Option<String>,
    pub meta_hash: Option<String>,
    pub captured_at: i64,
    #[serde(default)]
    pub rating: i32,
    #[serde(default)]
    pub pick_flag: i32,
    pub color_label: Option<String>,
    pub folder_path: Option<String>,
    pub folder_name: Option<String>,
    #[serde(default)]
    pub collections: Vec<CollectionRef>,
    #[serde(default)]
    pub keywords: Vec<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens: Option<String>,
    pub focal_length_mm: Option<f64>,
    pub aperture: Option<f64>,
    pub shutter_speed: Option<String>,
    pub iso: Option<i32>,
    pub gps_lat: Option<f64>,
    pub gps_lon: Option<f64>,
    pub location_city: Option<String>,
    pub location_country: Option<String>,
    pub filename: String,
    pub title: Option<String>,
    pub caption: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ManifestCheckItem {
    pub lrc_uuid: String,
    pub develop_hash: Option<String>,
    pub meta_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ManifestCheckRequest {
    pub items: Vec<ManifestCheckItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ManifestCheckResponse {
    pub need_upload: Vec<String>,
    pub need_metadata: Vec<String>,
    pub up_to_date: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IngestPhotoResponse {
    pub id: i64,
    pub lrc_uuid: String,
    pub content_rev: i64,
    pub meta_rev: i64,
    pub full_long_edge: i32,
    pub thumb_url: String,
    pub view_url: String,
    pub full_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BatchMetadataRequest {
    pub items: Vec<IngestMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BatchMetadataResponse {
    pub updated: usize,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeletionsRequest {
    pub lrc_uuids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeletionsResponse {
    pub deleted: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct IngestUuidsResponse {
    pub lrc_uuids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub total_photos: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PhotoSummary {
    pub id: i64,
    pub lrc_uuid: String,
    pub content_rev: i64,
    pub meta_rev: i64,
    pub captured_at: i64,
    pub width: i32,
    pub height: i32,
    pub aspect_ratio: f64,
    pub thumbhash: String,
    pub dominant_hex: String,
    pub rating: i32,
    pub pick_flag: i32,
    pub color_label: Option<String>,
    pub family_fav_count: i64,
    pub thumb_url: String,
    pub view_url: String,
    pub full_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PhotoPageResponse {
    pub items: Vec<PhotoSummary>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PhotoDetail {
    pub id: i64,
    pub lrc_uuid: String,
    pub content_rev: i64,
    pub meta_rev: i64,
    pub captured_at: i64,
    pub captured_year: i32,
    pub captured_ym: i32,
    pub width: i32,
    pub height: i32,
    pub aspect_ratio: f64,
    pub thumbhash: String,
    pub dominant_hex: String,
    pub rating: i32,
    pub pick_flag: i32,
    pub color_label: Option<String>,
    pub family_fav_count: i64,
    pub folder_id: Option<i64>,
    pub folder_path: Option<String>,
    pub folder_name: Option<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub lens: Option<String>,
    pub focal_length_mm: Option<f64>,
    pub aperture: Option<f64>,
    pub shutter_speed: Option<String>,
    pub iso: Option<i32>,
    pub gps_lat: Option<f64>,
    pub gps_lon: Option<f64>,
    pub location_city: Option<String>,
    pub location_country: Option<String>,
    pub filename: String,
    pub title: Option<String>,
    pub caption: Option<String>,
    pub full_long_edge: i32,
    pub file_size_full: i64,
    pub collections: Vec<CollectionRef>,
    pub keywords: Vec<String>,
    pub thumb_url: String,
    pub view_url: String,
    pub full_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimelineBucket {
    pub ym: i32,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TimelineBucketsResponse {
    pub buckets: Vec<TimelineBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FacetBucket {
    pub id: Option<i64>,
    pub value: String,
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FacetsResponse {
    pub total: i64,
    pub years: Vec<FacetBucket>,
    pub folders: Vec<FacetBucket>,
    pub collections: Vec<FacetBucket>,
    pub cameras: Vec<FacetBucket>,
    pub lenses: Vec<FacetBucket>,
    pub ratings: Vec<FacetBucket>,
    pub color_labels: Vec<FacetBucket>,
    pub keywords: Vec<FacetBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FolderItem {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub year: Option<i32>,
    pub photo_count: i64,
    pub cover_thumb_url: Option<String>,
    pub cover_thumbhash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CollectionItem {
    pub id: i64,
    pub lrc_id: String,
    pub name: String,
    pub is_smart: bool,
    pub photo_count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, IntoParams)]
pub struct PhotoFilterParams {
    pub cursor: Option<String>,
    pub limit: Option<usize>,
    pub min_rating: Option<i32>,
    pub max_rating: Option<i32>,
    pub pick_flag: Option<i32>,
    pub color_label: Option<String>,
    pub fav_only: Option<bool>,
    pub year: Option<i32>,
    pub ym: Option<i32>,
    pub folder_id: Option<i64>,
    pub collection_id: Option<i64>,
    pub camera_id: Option<i64>,
    pub lens_id: Option<i64>,
    pub keyword_id: Option<i64>,
    pub focal_min: Option<f64>,
    pub focal_max: Option<f64>,
    pub iso_min: Option<i32>,
    pub iso_max: Option<i32>,
    pub q: Option<String>,
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct CurationUpdateRequest {
    pub rating: Option<i32>,
    pub pick_flag: Option<i32>,
    /// Outer Option: field present; inner Option: null clears label, string sets it.
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub color_label: Option<Option<String>>,
    pub toggle_favorite: Option<bool>,
}

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CurationUpdateResponse {
    pub id: i64,
    pub rating: i32,
    pub pick_flag: i32,
    pub color_label: Option<String>,
    pub family_fav_count: i64,
    pub meta_rev: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct ZipExportRequest {
    pub photo_ids: Option<Vec<i64>>,
    pub folder_id: Option<i64>,
    pub collection_id: Option<i64>,
    /// "full" (default) or "view"
    pub size: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DownloadQuery {
    /// "full" (default) or "view"
    pub size: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuthStatusResponse {
    pub setup_required: bool,
    pub auth_enforced: bool,
    pub user: Option<AuthUser>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct SetupOwnerRequest {
    pub username: String,
    pub display_name: String,
    pub password: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateUserRequest {
    pub username: String,
    pub display_name: String,
    pub password: String,
    pub role: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DeviceCodeRequest {
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub expires_in: i64,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DevicePollRequest {
    pub device_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DevicePollResponse {
    pub status: String,
    pub token: Option<String>,
    pub role: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DeviceApproveRequest {
    pub user_code: String,
}

#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct OutboxQuery {
    pub after_seq: Option<i64>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OutboxItem {
    pub seq_id: i64,
    pub lrc_uuid: String,
    pub change_type: String,
    pub payload: serde_json::Value,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OutboxResponse {
    pub back_sync_enabled: bool,
    pub items: Vec<OutboxItem>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct OutboxAckRequest {
    pub seq_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OutboxAckResponse {
    pub acked: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OutboxClearResponse {
    pub cleared: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminStatusResponse {
    pub total_photos: i64,
    pub db_size_bytes: i64,
    pub pending_outbox: i64,
    pub back_sync_enabled: bool,
    pub backups: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct AdminSettingsUpdateRequest {
    pub back_sync_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BackupTriggerResponse {
    pub filename: String,
    pub backups: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveEvent {
    PhotoUpserted { id: i64 },
    PhotoDeleted { count: usize },
    CurationUpdated { id: i64, rating: i32, pick_flag: i32, family_fav_count: i64 },
    SettingsUpdated { back_sync_enabled: bool },
}
