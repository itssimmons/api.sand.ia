use serde::Serialize;

pub mod controller {
    pub mod build_controller;
    pub mod project_controller;
    pub mod test_controller;
    pub mod user_controller;

    pub fn init(cfg: &mut actix_web::web::ServiceConfig) {
        project_controller::init(cfg);
        build_controller::init(cfg);
        user_controller::init(cfg);
        test_controller::init(cfg);
    }
}

#[derive(Debug, Serialize)]
pub struct Response<T> {
    message: String,
    data: Option<T>,
}
