use crate::database;
use crate::http;

use actix_web::{HttpResponse, post, web};
use cdrs_tokio::query_values;
use cdrs_tokio::types::IntoRustByName;
use cdrs_tokio_helpers_derive::TryFromRow;
use serde::Deserialize;
use serde::Serialize;
use uuid::Uuid;

#[derive(serde::Deserialize)]
struct CreateUserRequest {
    mac: String,
}

#[derive(Debug, Serialize, Deserialize, TryFromRow)]
struct User {
    id: Uuid,
    mac: String,
}

#[post("/user/create")]
async fn create(data: web::Json<CreateUserRequest>) -> actix_web::Result<HttpResponse> {
    let session = match database::connect().await {
        Ok(sess) => sess,
        Err(e) => {
            let resp = http::Response::<()> {
                message: format!("Database connection error: {}", e),
                data: None,
            };
            return Ok(HttpResponse::InternalServerError().json(resp));
        }
    };
    let user_id = Uuid::new_v1(
        uuid::v1::Timestamp::now(uuid::v1::Context::new(42)),
        &[1, 2, 3, 4, 5, 6],
    );

    let cql = session
        .prepare("INSERT INTO users (id, mac) VALUES (?, ?) IF NOT EXISTS")
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    let values = query_values!(user_id, data.mac.clone());
    let result = session
        .exec_with_values(&cql, values)
        .await
        .map_err(actix_web::error::ErrorInternalServerError)?;

    let row = match result.response_body() {
        Ok(body) => match body
            .into_rows()
            .ok_or(actix_web::error::ErrorInternalServerError(
                "No rows returned",
            )) {
            Ok(mut rows) => rows.pop(),
            Err(_) => None,
        },
        Err(_) => None,
    };

    if let Some(row) = row {
        let applied: bool = row
            .get_by_name(&"applied")
            .unwrap_or(Some(false))
            .unwrap_or(false);

        if applied {
            // created
            let user = User {
                id: user_id,
                mac: data.mac.clone(),
            };
            let resp = http::Response {
                message: "User created successfully".to_string(),
                data: Some(user),
            };

            Ok(HttpResponse::Ok().json(resp))
        } else {
            // already exists
            let resp = http::Response::<()> {
                message: "User already exists".to_string(),
                data: None,
            };

            Ok(HttpResponse::Conflict().json(resp))
        }
    } else {
        // No rows returned
        let resp = http::Response::<()> {
            message: "Failed to create user".to_string(),
            data: None,
        };
        Ok(HttpResponse::InternalServerError().json(resp))
    }
}

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(create);
}
