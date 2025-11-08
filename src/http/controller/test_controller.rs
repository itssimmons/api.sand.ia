use actix_web::{HttpResponse, Responder, get, http::header::ContentType, web};

#[get("/ping")]
async fn ping() -> impl Responder {
    let start_time = std::time::Instant::now();
    let duration = start_time.elapsed();

    HttpResponse::Ok()
        .content_type(ContentType::plaintext())
        .body(format!("Pong in {}ms", duration.as_millis()))
}

pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(ping);
}
