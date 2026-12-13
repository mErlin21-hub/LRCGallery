use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::error::ErrorBody;
use crate::models::{
    AdminSettingsUpdateRequest, AdminStatusResponse, AuthStatusResponse, AuthUser,
    BackupTriggerResponse, BatchMetadataRequest, BatchMetadataResponse, CollectionItem,
    CollectionRef, CreateUserRequest, CurationUpdateRequest, CurationUpdateResponse,
    DeletionsRequest, DeletionsResponse, DeviceApproveRequest, DeviceCodeRequest,
    DeviceCodeResponse, DevicePollRequest, DevicePollResponse, FacetBucket, FacetsResponse,
    FolderItem, HealthResponse, IngestMetadata, IngestPhotoResponse, IngestUuidsResponse,
    LiveEvent, LoginRequest,
    ManifestCheckItem, ManifestCheckRequest, ManifestCheckResponse, OutboxAckRequest,
    OutboxAckResponse, OutboxClearResponse, OutboxItem, OutboxResponse, PhotoDetail,
    PhotoPageResponse, PhotoSummary, SetupOwnerRequest, TimelineBucket, TimelineBucketsResponse,
    ZipExportRequest,
};
use crate::routes::{admin, auth, curation, events, exports, ingest, photos};

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("token")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "LRCGallery API",
        version = "0.1.0",
        description = "Self-hosted Lightroom Classic companion API (ingest, 200k-scale browse, curation, future TV clients)."
    ),
    modifiers(&SecurityAddon),
    paths(
        ingest::ingest_health,
        ingest::ingest_list_uuids,
        ingest::ingest_check,
        ingest::ingest_upload_photo,
        ingest::ingest_metadata_batch,
        ingest::ingest_deletions,
        ingest::get_sync_outbox,
        ingest::ack_sync_outbox,
        auth::auth_status,
        auth::setup_owner,
        auth::login,
        auth::logout,
        auth::device_code,
        auth::device_poll,
        auth::device_approve,
        admin::admin_status,
        admin::update_settings,
        admin::clear_outbox,
        admin::trigger_backup,
        admin::list_users,
        admin::create_user,
        admin::delete_user,
        events::sse_events,
        photos::list_photos,
        photos::get_photo,
        photos::timeline_buckets,
        photos::get_facets,
        photos::list_folders,
        photos::list_collections,
        curation::update_curation,
        exports::download_photo,
        exports::export_zip,
    ),
    components(schemas(
        ErrorBody,
        CollectionRef,
        IngestMetadata,
        ManifestCheckItem,
        ManifestCheckRequest,
        ManifestCheckResponse,
        IngestPhotoResponse,
        IngestUuidsResponse,
        BatchMetadataRequest,
        BatchMetadataResponse,
        DeletionsRequest,
        DeletionsResponse,
        HealthResponse,
        PhotoSummary,
        PhotoPageResponse,
        PhotoDetail,
        TimelineBucket,
        TimelineBucketsResponse,
        FacetBucket,
        FacetsResponse,
        FolderItem,
        CollectionItem,
        CurationUpdateRequest,
        CurationUpdateResponse,
        ZipExportRequest,
        AuthUser,
        AuthStatusResponse,
        LoginRequest,
        SetupOwnerRequest,
        CreateUserRequest,
        DeviceCodeRequest,
        DeviceCodeResponse,
        DevicePollRequest,
        DevicePollResponse,
        DeviceApproveRequest,
        OutboxItem,
        OutboxResponse,
        OutboxAckRequest,
        OutboxAckResponse,
        OutboxClearResponse,
        AdminStatusResponse,
        AdminSettingsUpdateRequest,
        BackupTriggerResponse,
        LiveEvent,
    ))
)]
pub struct ApiDoc;
