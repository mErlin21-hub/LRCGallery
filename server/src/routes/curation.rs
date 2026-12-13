use axum::extract::{Path, State};
use axum::Json;

use crate::auth::CurrentActor;
use crate::error::AppError;
use crate::models::{CurationUpdateRequest, CurationUpdateResponse, LiveEvent};
use crate::routes::AppState;

#[utoipa::path(
    patch,
    path = "/api/v1/photos/{id}/curation",
    params(
        ("id" = i64, Path, description = "Photo database ID")
    ),
    request_body = CurationUpdateRequest,
    responses(
        (status = 200, description = "Updated photo curation state", body = CurationUpdateResponse),
        (status = 401, description = "Unauthorized"),
        (status = 403, description = "Forbidden for non-owner rating edits"),
        (status = 404, description = "Photo not found")
    )
)]
pub async fn update_curation(
    State(state): State<AppState>,
    actor: CurrentActor,
    Path(id): Path<i64>,
    Json(req): Json<CurationUpdateRequest>,
) -> Result<Json<CurationUpdateResponse>, AppError> {
    actor.require_authenticated()?;
    let actor_user_id = actor.user().map(|u| u.id);
    let is_owner = actor.is_owner();

    let res = state
        .writer
        .update_curation_for_actor(id, req, actor_user_id, is_owner)
        .await?;
    state.bump_write_gen();
    state.emit_event(LiveEvent::CurationUpdated {
        id: res.id,
        rating: res.rating,
        pick_flag: res.pick_flag,
        family_fav_count: res.family_fav_count,
    });
    Ok(Json(res))
}
