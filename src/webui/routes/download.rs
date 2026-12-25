use std::io;
use std::path::{Path as FilePath, PathBuf};

use axum::body::Body;
use axum::extract::Path;
use axum::response::{IntoResponse, Response};
use infer::{Infer, Type};
use mime::APPLICATION_OCTET_STREAM;
use reqwest::StatusCode;
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio_util::io::ReaderStream;

use crate::app_bail;
use crate::error::AppResult;

async fn infer_from_path(infer: &Infer, path: &FilePath) -> io::Result<Option<Type>> {
    let file = File::open(path).await?;

    let limit = file
        .metadata()
        .await
        .ok()
        .and_then(|m| usize::try_from(std::cmp::min(m.len(), 8192)).ok())
        .map_or(0, |len| len + 1);
    let mut bytes = Vec::with_capacity(limit);
    file.take(8192).read_to_end(&mut bytes).await?;

    Ok(infer.get(&bytes))
}

pub async fn handler(Path(sha256): Path<String>) -> AppResult<Response> {
    if sha256.len() != 64 || !sha256.chars().all(|x| x.is_ascii_hexdigit()) {
        app_bail!(StatusCode::BAD_REQUEST, "INVALID_SHA256", "SHA-256 无效");
    }
    let mut path = PathBuf::new();
    path.push("files");
    path.push(sha256);
    let infer = Infer::new();
    let file_type = infer_from_path(&infer, &path).await?;
    let file = File::open(&path).await?;
    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);
    let content_type = file_type
        .map(|x| x.mime_type())
        .unwrap_or(APPLICATION_OCTET_STREAM.essence_str());
    let content_disposition = &format!(
        "inline; filename=\"file.{}\"",
        file_type.map(|x| x.extension()).unwrap_or("bin")
    );
    let headers = [
        (CONTENT_TYPE, content_type),
        (CONTENT_DISPOSITION, content_disposition),
    ];
    Ok((headers, body).into_response())
}
