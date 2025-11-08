use crate::database;
use crate::http;
use crate::utils::consts::{ADJECTIVES, NOUNS};

use actix_multipart::form::MultipartForm;
use actix_multipart::form::tempfile::TempFile;
use actix_web::error::ErrorInternalServerError;
use actix_web::{HttpResponse, Responder, get, patch, post, web};
use cdrs_tokio::frame::TryFromRow;
use cdrs_tokio::query_values;
use cdrs_tokio::types::IntoRustByName;
use cdrs_tokio_helpers_derive::TryFromRow;
use google_cloud_storage::client::{Client, ClientConfig};
use google_cloud_storage::http::objects::upload::{Media, UploadObjectRequest, UploadType};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, MultipartForm)]
struct UpdateLogoForm {
    #[multipart(limit = "2MB")]
    logo: TempFile,
}

#[derive(Debug, Serialize, Deserialize, TryFromRow)]
struct Project {
    owner_id: Uuid,
    project_id: Uuid,
    name: String,
    logo_url: Option<String>,
}

#[post("/project/")]
async fn create() -> actix_web::Result<impl Responder> {
    let session = match database::connect().await {
        Ok(sess) => sess,
        Err(e) => {
            let resp = http::Response::<()> {
                message: format!("Database connection error: {}", e),
                data: None,
            };
            return Ok(web::Json(resp));
        }
    };

    let cql = session
        .prepare("INSERT INTO projects (project_id, name) VALUES (?, ?)")
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    use rand::Rng;
    let mut rng = rand::rng();
    let random_project_name = format!(
        "{}-{}",
        ADJECTIVES[rng.random_range(0..ADJECTIVES.len())],
        NOUNS[rng.random_range(0..NOUNS.len())]
    );

    let project_id = Uuid::new_v1(
        uuid::v1::Timestamp::now(uuid::v1::Context::new(42)),
        &[1, 2, 3, 4, 5, 6],
    );

    {
        let config = ClientConfig::default().anonymous();
        let client = Client::new(config);

        let bucket_name = "sand-ia";
        let folder_name = format!(
            "projects/{project_name}-{project_id}/",
            project_name = &random_project_name,
            project_id = &project_id
        );

        let gcs_req = UploadObjectRequest {
            bucket: bucket_name.to_string(),
            ..Default::default()
        };

        // simulating folder creation by uploading an empty object with a trailing slash
        client
            .upload_object(
                &gcs_req,
                "".as_bytes(),
                &UploadType::Simple(Media::new(folder_name)),
            )
            .await
            .map_err(|e| {
                ErrorInternalServerError(format!("Google Cloud Storage upload error: {}", e))
            })?;
    }

    let values = query_values!(project_id, random_project_name);

    let result = session.exec_with_values(&cql, values).await;

    match result {
        Ok(_) => Ok(web::Json(http::Response {
            message: "Project created successfully".to_string(),
            data: None,
        })),
        Err(e) => Ok(web::Json(http::Response {
            message: format!("Failed to create project: {}", e),
            data: None,
        })),
    }
}

#[patch("/rename/{project_id}/{new_name}/")]
async fn rename(path: web::Path<(String, String)>) -> actix_web::Result<HttpResponse> {
    let (project_id_str, new_name) = path.into_inner();

    let project_id = match Uuid::parse_str(&project_id_str) {
        Ok(id) => id,
        Err(_) => Uuid::nil(),
    };

    if project_id.is_nil() {
        return Ok(HttpResponse::BadRequest().json(http::Response::<()> {
            message: "Invalid project_id".to_string(),
            data: None,
        }));
    }

    let session = match database::connect().await {
        Ok(sess) => sess,
        Err(_) => {
            return Ok(
                HttpResponse::InternalServerError().json(http::Response::<()> {
                    message: "Database connection error".to_string(),
                    data: None,
                }),
            );
        }
    };

    let cql = session
        .prepare("UPDATE projects SET name = ? WHERE project_id = ?")
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;

    let values = query_values!(new_name.clone(), project_id);

    let result = session.exec_with_values(&cql, values).await;

    match result {
        Ok(_) => Ok(HttpResponse::Ok().json(http::Response::<String> {
            message: "Project renamed successfully".to_string(),
            data: Some(new_name.clone()),
        })),
        Err(e) => Ok(
            HttpResponse::InternalServerError().json(http::Response::<()> {
                message: format!("Failed to rename project: {}", e),
                data: None,
            }),
        ),
    }
}

#[post("/project/logo/{project_id}/")]
async fn upload_logo(
    MultipartForm(form): MultipartForm<UpdateLogoForm>,
    project_id: web::Path<String>,
) -> actix_web::Result<HttpResponse> {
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

    let project_name = {
        let values = query_values!(project_id.as_str());
        let result = session
            .query_with_values(
                &"SELECT name FROM projects WHERE project_id = ? LIMIT 1",
                values,
            )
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
            let name: Option<String> = row.get_by_name("name").expect("Column extraction failed");
            name.ok_or_else(|| ErrorInternalServerError("Column value missing"))?
        } else {
            return Err(ErrorInternalServerError("Project not found"));
        }
    };

    let logo_url: String = {
        let client = Client::new(ClientConfig::default().anonymous());
        let bucket_name = "sand-ia";

        let object_name = format!(
            "projects/{project_name}-{project_id}/{filename}",
            project_name = project_name,
            project_id = project_id.as_str(),
            filename = form
                .logo
                .file_name
                .clone()
                .unwrap_or_else(|| "favicon".to_string())
        );

        let gcs_req = UploadObjectRequest {
            bucket: bucket_name.to_string(),
            ..Default::default()
        };

        let upload_type = UploadType::Simple(Media::new(object_name.clone()));

        let data = tokio::fs::read(&form.logo.file).await.map_err(|e| {
            ErrorInternalServerError(format!("Failed to read uploaded logo file: {}", e))
        })?;

        let uploaded_obj = client
            .upload_object(&gcs_req, data, &upload_type)
            .await
            .map_err(|e| ErrorInternalServerError(format!("GCS upload error: {}", e)))?;

        uploaded_obj.media_link
    };

    let cql = session
        .prepare("UPDATE projects SET logo_url = ? WHERE project_id = ?")
        .await
        .map_err(|e| actix_web::error::ErrorInternalServerError(e))?;
    let values = query_values!(logo_url.clone(), project_id.to_string());
    let result = session.exec_with_values(&cql, values).await;

    match result {
        Ok(_) => {
            let resp = http::Response::<String> {
                message: "Logo updated successfully".to_string(),
                data: Some(logo_url.clone()),
            };
            Ok(HttpResponse::Ok().json(resp))
        }
        Err(e) => {
            let resp = http::Response::<()> {
                message: format!("Failed to update logo: {}", e),
                data: None,
            };
            Ok(HttpResponse::InternalServerError().json(resp))
        }
    }
}

#[get("/project/owner/{owner_id}/")]
async fn find_by_owner(owner_id: web::Path<String>) -> actix_web::Result<HttpResponse> {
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

    let values = query_values!(owner_id.to_string());
    let result = session
        .query_with_values(&"SELECT * FROM projects WHERE owner_id = ? LIMIT 1", values)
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
        let project: Project = Project::try_from_row(row).map_err(|e| {
            actix_web::error::ErrorInternalServerError(format!("Row conversion error: {}", e))
        })?;
        let resp = http::Response {
            message: "Project found".to_string(),
            data: Some(project),
        };
        Ok(HttpResponse::Ok().json(resp))
    } else {
        let resp = http::Response::<()> {
            message: "No project found for the given owner_id".to_string(),
            data: None,
        };
        Ok(HttpResponse::NotFound().json(resp))
    }
}

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(create);
    cfg.service(rename);
    cfg.service(find_by_owner);
    cfg.service(upload_logo);
}
