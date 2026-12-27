use std::time::Duration;

use serde::{Deserialize, Serialize};

const WARRANTY_ENDPOINT: &str = "https://shefu223.shop/api/warranty";
const RELEASE_MANIFEST: &str =
    "https://raw.githubusercontent.com/shefu223/steam-token-login-tool/main/latest.json";

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warranty {
    pub ends: Option<u64>,
    pub none: bool,
}

#[derive(Deserialize)]
struct WarrantyReply {
    warranty_expires: Option<u64>,
    #[serde(default)]
    no_warranty: bool,
}

pub fn warranty(login: &str, token: &str) -> Option<Warranty> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .ok()?;
    let reply = client
        .post(WARRANTY_ENDPOINT)
        .json(&serde_json::json!({ "license_key": format!("{login}----{token}") }))
        .send()
        .ok()?;
    if !reply.status().is_success() {
        return None;
    }
    let reply: WarrantyReply = reply.json().ok()?;
    Some(Warranty {
        ends: reply.warranty_expires,
        none: reply.no_warranty,
    })
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    download_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub current: String,
    pub latest: String,
    pub url: Option<String>,
    pub available: bool,
}

pub fn release() -> Option<Release> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?;
    let reply = client.get(RELEASE_MANIFEST).send().ok()?;
    if !reply.status().is_success() {
        return None;
    }
    let manifest: Manifest = reply.json().ok()?;
    let latest = manifest.version.trim().to_string();
    if latest.is_empty() {
        return None;
    }
    let current = env!("CARGO_PKG_VERSION").to_string();
    Some(Release {
        available: latest != current,
        current,
        latest,
        url: manifest.download_url,
    })
}
