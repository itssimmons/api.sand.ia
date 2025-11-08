use crate::http;

use actix_web::{HttpResponse, Responder, get, post, web};

#[derive(serde::Serialize)]
struct BuildInfo {
    version: String,
    status: String,
}

#[derive(serde::Serialize)]
struct BuildResponse {
    url: String,
}

#[get("/build/info/{project_id}/")]
async fn info(_: web::Path<String>) -> impl Responder {
    let info = BuildInfo {
        version: "1.0.0".to_string(),
        status: "running".to_string(),
    };

    HttpResponse::Ok().json(info)
}

#[post("/build/{project_id}/")]
async fn build(_: web::Path<String>) -> actix_web::Result<impl Responder> {
    // 1. get all the files of the project
    // 2. build the project using docker
    // 3. once built, tunnel the port using cloudflared
    // 4. return the url of the built project

    let data = BuildResponse {
        url: "https://wikipedia.org".to_string(),
    };

    Ok(web::Json(http::Response {
        message: "Built in 0,00".to_string(),
        data: Some(data),
    }))
}

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(info);
    cfg.service(build);
}
