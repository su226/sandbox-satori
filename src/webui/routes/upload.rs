use std::collections::HashMap;
use std::path::PathBuf;

use async_tempfile::TempFile;
use axum::Json;
use axum::extract::Multipart;
use hex::ToHex;
use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::app_bail;
use crate::error::AppResult;

pub async fn handler(mut files: Multipart) -> AppResult<Json<HashMap<String, String>>> {
    let mut result = HashMap::new();
    while let Some(mut file) = files.next_field().await? {
        let mut tempfile = TempFile::builder().dir("files").create().await?;
        let mut hash = Sha256::new();
        while let Some(chunk) = file.chunk().await? {
            tempfile.write_all(&chunk).await?;
            hash.update(&chunk);
        }
        let sha256: String = hash.finalize().encode_hex();
        let from_path = tempfile.keep();
        let mut to_path = PathBuf::new();
        to_path.push("files");
        to_path.push(&sha256);
        fs::rename(from_path, to_path).await?;
        let Some(name) = file.name() else {
            app_bail!(
                StatusCode::BAD_REQUEST,
                "FILE_NO_NAME",
                "文件没有 name 属性"
            );
        };
        result.insert(name.to_owned(), format!("internal:sandbox/0/{sha256}"));
    }
    Ok(Json(result))
}
