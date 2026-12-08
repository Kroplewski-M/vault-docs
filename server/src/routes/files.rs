use axum::{
    Extension,
    extract::{Path, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use domain::models::CurrentUser;
use services::Error;
use uuid::Uuid;

use crate::state::AppState;

pub async fn download_file(
    State(state): State<AppState>,
    user: Extension<CurrentUser>,
    Path(file_id): Path<Uuid>,
) -> Result<impl IntoResponse, StatusCode> {
    let file_info = state
        .file_service
        .get_bytes_for_file(&user.id, &file_id)
        .await
        .map_err(|e| match e {
            Error::FileNotFound => StatusCode::NOT_FOUND,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        })?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"{}\"",
                    file_info
                        .file_name
                        .replace("\\", "")
                        .replace("\"", "")
                        .replace("'", "")
                ),
            ),
        ],
        file_info.bytes,
    ))
}
