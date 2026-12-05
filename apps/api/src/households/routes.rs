use axum::{Json, extract::State};
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{CurrentUser, Role},
    error::ApiError,
    households::repository,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    pub id: Uuid,
    pub display_name: String,
    pub email: Option<String>,
    pub role: Role,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct MembersResponse {
    pub members: Vec<MemberView>,
}

pub async fn list_members(
    State(state): State<AppState>,
    current: CurrentUser,
) -> Result<Json<MembersResponse>, ApiError> {
    let privileged = current.role.can_manage_household();
    let rows = repository::list_members(&state.db, current.household.id).await?;

    let members = rows
        .into_iter()
        .map(|row| {
            let role = Role::from_db(&row.role).unwrap_or(Role::Member);
            let can_see_email = privileged || row.id == current.user.id;
            MemberView {
                id: row.id,
                display_name: row.display_name,
                email: can_see_email.then_some(row.email),
                role,
                joined_at: row.joined_at,
            }
        })
        .collect();

    Ok(Json(MembersResponse { members }))
}
