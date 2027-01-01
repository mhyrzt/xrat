use crate::{
    app,
    server::{
        ServerResult, ServerState,
        web::security::{Principal, require_operator},
    },
};
use axum::{Extension, Json, extract::State};
use xrat_web::types::{NapsternetRequest, NapsternetResult};

pub async fn decode(
    State(_state): State<ServerState>,
    Extension(principal): Extension<Principal>,
    Json(request): Json<NapsternetRequest>,
) -> ServerResult<Json<NapsternetResult>> {
    require_operator(&principal)?;
    let decoded = app::services::napsternet::decode(&request).await?;
    Ok(Json(app::services::napsternet::response(decoded)))
}
