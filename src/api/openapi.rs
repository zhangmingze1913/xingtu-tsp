//! Served OpenAPI 3.1 contract.

use axum::{
    http::header,
    response::{IntoResponse, Response},
};

const SPEC: &str = include_str!("../../docs/openapi.json");

pub async fn spec() -> Response {
    (
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        SPEC,
    )
        .into_response()
}
