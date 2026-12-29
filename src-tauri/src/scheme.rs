//! Images the UI asks for by address, through schemes of our own.

use tauri::http::{Response, StatusCode, header::CONTENT_TYPE};

pub fn respond(kind: &str, image: Result<Vec<u8>, String>) -> Response<Vec<u8>> {
    let (status, kind, body) = match image {
        Ok(image) => (StatusCode::OK, kind, image),
        Err(error) => (StatusCode::NOT_FOUND, "text/plain", error.into_bytes()),
    };
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, kind)
        .body(body)
        .expect("constant headers")
}
