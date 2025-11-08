use actix_web::{App, HttpServer, web};

mod database;
mod http;
mod utils;

mod rtc;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    println!("Server listening on http://127.0.0.1:8080");

    HttpServer::new(|| {
        App::new()
            .service(web::scope("/1").configure(http::controller::init))
            .route("/echo", web::get().to(rtc::echo))
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await
}
