use crate::{
    app,
    server::{
        ServerError, ServerResult, ServerState,
        web::security::{Principal, require_operator, web},
    },
};
use axum::{Extension, Json, extract::State};
use xrat_web::types::{NapsternetRequest, NapsternetResult};

pub async fn import(
    State(state): State<ServerState>,
    Extension(principal): Extension<Principal>,
    Json(request): Json<NapsternetRequest>,
) -> ServerResult<Json<NapsternetResult>> {
    require_operator(&principal)?;
    let context = web(&state)?.context.clone().ok_or(ServerError::NotFound)?;
    let outcome = app::services::napsternet::import(&context, &request).await?;
    Ok(Json(app::services::napsternet::response(outcome)))
}
