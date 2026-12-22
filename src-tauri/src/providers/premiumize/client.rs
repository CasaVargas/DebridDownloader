use async_trait::async_trait;
use futures::StreamExt;
use reqwest::Client;
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

use super::types::*;
use crate::providers::types as shared;
use crate::providers::DebridProvider;

const BASE_URL: &str = "https://www.premiumize.me/api";
/// How long a size that couldn't be found is left alone before looking it up again.
const SIZE_RETRY: Duration = Duration::from_secs(60);
/// The transfer list never waits longer than this for sizes.
const SIZE_TIMEOUT: Duration = Duration::from_secs(8);
/// Folders walked one by one per refresh, for transfers saved outside the cloud's root.
const MAX_FOLDER_WALKS: usize = 20;

#[derive(Debug, Clone, Copy)]
enum SizeEntry {
    Known(i64),
    Unknown(Instant),
}

#[derive(Clone)]
pub struct PremiumizeClient {
    http: Client,
    base_url: String,
    api_key: Arc<RwLock<Option<String>>>,
    /// Sizes of finished transfers by transfer id. `/transfer/list` doesn't report them.
    sizes: Arc<RwLock<HashMap<String, SizeEntry>>>,
}

impl PremiumizeClient {
    pub fn new() -> Self {
        Self::with_base_url(BASE_URL)
    }

    /// Points the client at another host (tests use a local mock server).
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            http: Client::builder()
                .user_agent("DebridDownloader/1.0.0")
                .build()
                .expect("Failed to create HTTP client"),
            base_url: base_url.into(),
            api_key: Arc::new(RwLock::new(None)),
            sizes: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    async fn get_key(&self) -> Result<String, shared::ProviderError> {
        self.api_key
            .read()
            .await
            .clone()
            .ok_or(shared::ProviderError::NotAuthenticated)
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<T, shared::ProviderError> {
        let key = self.get_key().await?;
        let separator = if path.contains('?') { '&' } else { '?' };
        let url = format!("{}{}{}apikey={}", self.base_url, path, separator, key);
        let resp = self.http.get(&url).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(shared::ProviderError::Other(format!(
                "HTTP {}: {}",
                status, text
            )));
        }
        let text = resp.text().await?;
        parse_body(&text)
    }

    async fn post_form<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T, shared::ProviderError> {
        let key = self.get_key().await?;
        let url = format!("{}{}", self.base_url, path);
        let mut form_params: Vec<(&str, String)> = params
            .iter()
            .map(|(k, v)| (*k, v.to_string()))
            .collect();
        form_params.push(("apikey", key));

        let resp = self
            .http
            .post(&url)
            .form(&form_params)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(shared::ProviderError::Other(format!(
                "HTTP {}: {}",
                status, text
            )));
        }
        let text = resp.text().await?;
        parse_body(&text)
    }

    async fn find_transfer(&self, id: &str) -> Result<PmTransfer, shared::ProviderError> {
        let resp: PmTransferList = self.get("/transfer/list").await?;
        resp.transfers
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| shared::ProviderError::Other(format!("Transfer {} not found", id)))
    }

    /// Looks up the sizes of finished transfers that aren't cached yet. A size is a nice-to-have,
    /// so failures are swallowed and the transfer keeps an unknown size until the next try.
    async fn load_sizes(&self, transfers: &[&PmTransfer]) {
        let missing: Vec<PmTransfer> = {
            let mut sizes = self.sizes.write().await;
            let missing: Vec<PmTransfer> = transfers
                .iter()
                .filter(|t| is_finished(t) && (t.file_id.is_some() || t.folder_id.is_some()))
                .filter(|t| match sizes.get(&t.id) {
                    None => true,
                    Some(SizeEntry::Known(_)) => false,
                    Some(SizeEntry::Unknown(since)) => since.elapsed() >= SIZE_RETRY,
                })
                .map(|t| (*t).clone())
                .collect();
            // Marked up front, so an error or timeout below isn't retried on every refresh.
            for t in &missing {
                sizes.insert(t.id.clone(), SizeEntry::Unknown(Instant::now()));
            }
            missing
        };
        if !missing.is_empty() {
            let _ = tokio::time::timeout(SIZE_TIMEOUT, self.look_up_sizes(missing)).await;
        }
    }

    /// Two requests cover files and top-level folders however many transfers there are. Only
    /// folders somewhere else in the cloud are walked individually.
    async fn look_up_sizes(&self, missing: Vec<PmTransfer>) {
        let (files, root) = tokio::join!(
            self.get::<PmFileList>("/item/listall"),
            self.get::<PmFolderList>("/folder/list"),
        );
        let files = files.map(|l| l.files).unwrap_or_default();
        let root = root.ok().and_then(|r| r.content).unwrap_or_default();
        let known = sizes_from_listing(&files, &root);

        let mut to_walk = Vec::new();
        {
            let mut sizes = self.sizes.write().await;
            for t in missing {
                // A single-file transfer names its file; its folder_id is just the parent folder.
                let key = t.file_id.as_ref().or(t.folder_id.as_ref());
                match key.and_then(|k| known.get(k)) {
                    Some(&size) => {
                        sizes.insert(t.id, SizeEntry::Known(size));
                    }
                    None => {
                        if let (None, Some(folder)) = (t.file_id, t.folder_id) {
                            to_walk.push((t.id, folder));
                        }
                    }
                }
            }
        }

        futures::stream::iter(to_walk.into_iter().take(MAX_FOLDER_WALKS))
            .for_each_concurrent(4, |(id, folder)| async move {
                if let Ok(size) = self.folder_size(folder).await {
                    self.sizes.write().await.insert(id, SizeEntry::Known(size));
                }
            })
            .await;
    }

    async fn folder_size(&self, folder_id: String) -> Result<i64, shared::ProviderError> {
        let mut total = 0;
        let mut pending = vec![folder_id];
        while let Some(id) = pending.pop() {
            let folder: PmFolderList = self.get(&format!("/folder/list?id={}", id)).await?;
            for item in folder.content.unwrap_or_default() {
                if item.item_type.as_deref() == Some("folder") {
                    pending.push(item.id);
                } else {
                    total += item.size.unwrap_or(0) as i64;
                }
            }
        }
        Ok(total)
    }

    /// Size in bytes, or 0 when it isn't known.
    async fn transfer_size(&self, t: &PmTransfer) -> i64 {
        if is_finished(t) {
            match self.sizes.read().await.get(&t.id) {
                Some(SizeEntry::Known(size)) => *size,
                _ => 0,
            }
        } else {
            t.message.as_deref().and_then(size_from_message).unwrap_or(0)
        }
    }
}

fn is_finished(t: &PmTransfer) -> bool {
    map_status(t.status.as_deref().unwrap_or("unknown")) == "downloaded"
}

/// Sizes by file id, plus by folder id for the folders in the cloud's root. Folders that share a
/// name are left out, since a path can't tell them apart.
fn sizes_from_listing(files: &[PmListedFile], root: &[PmItem]) -> HashMap<String, i64> {
    let mut sizes = HashMap::new();
    let mut by_folder: HashMap<&str, i64> = HashMap::new();
    for f in files {
        let size = f.size.unwrap_or(0) as i64;
        sizes.insert(f.id.clone(), size);
        if let Some((top, _)) = f.path.trim_start_matches('/').split_once('/') {
            *by_folder.entry(top).or_default() += size;
        }
    }
    let folders = || root.iter().filter(|i| i.item_type.as_deref() == Some("folder"));
    for folder in folders() {
        if folders().filter(|f| f.name == folder.name).count() > 1 {
            continue;
        }
        if let Some(&size) = by_folder.get(folder.name.as_str()) {
            sizes.insert(folder.id.clone(), size);
        }
    }
    sizes
}

/// Reads "4.59 MB" from the start of `text`: the bytes, and what follows the unit.
fn parse_quantity(text: &str) -> Option<(f64, &str)> {
    let text = text.trim_start();
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let value: f64 = text[..end].parse().ok()?;
    let rest = text[end..].trim_start();
    let unit_end = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
    // 1024-based, to match how the app formats sizes.
    let factor = match rest[..unit_end].to_ascii_lowercase().as_str() {
        "b" | "byte" | "bytes" => 1.0,
        "kb" | "kib" => 1024.0,
        "mb" | "mib" => 1024f64.powi(2),
        "gb" | "gib" => 1024f64.powi(3),
        "tb" | "tib" => 1024f64.powi(4),
        "kbit" => 1000.0 / 8.0,
        "mbit" => 1_000_000.0 / 8.0,
        "gbit" => 1_000_000_000.0 / 8.0,
        _ => return None,
    };
    Some((value * factor, &rest[unit_end..]))
}

/// Premiumize only reports speed and total size inside a running transfer's free-form message:
/// "4.59 MB/s from 3 peers, 10.5 MB of 421.7 MB, 1 min left", or in an older wording
/// "Downloading at 12 mbit/s from 3 peers. 5% of 1.2 GB finished.".
fn speed_from_message(message: &str) -> Option<i64> {
    word_starts(message)
        .filter_map(parse_quantity)
        .find(|(_, rest)| rest.starts_with("/s"))
        .map(|(speed, _)| speed as i64)
}

fn size_from_message(message: &str) -> Option<i64> {
    message
        .match_indices(" of ")
        .filter_map(|(i, sep)| parse_quantity(&message[i + sep.len()..]))
        .find(|(_, rest)| !rest.starts_with("/s"))
        .map(|(size, _)| size as i64)
}

fn word_starts(text: &str) -> impl Iterator<Item = &str> {
    std::iter::once(text).chain(text.match_indices(' ').map(|(i, _)| &text[i + 1..]))
}

fn added_date(t: &PmTransfer) -> String {
    t.created_at
        .filter(|&secs| secs > 0)
        .and_then(|secs| chrono::DateTime::from_timestamp(secs as i64, 0))
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_default()
}

/// Percent, like the other providers. Premiumize reports 0.0 to 1.0.
fn percent(t: &PmTransfer) -> f64 {
    if is_finished(t) {
        100.0
    } else {
        (t.progress.unwrap_or(0.0) * 100.0).clamp(0.0, 100.0)
    }
}

fn speed(t: &PmTransfer) -> Option<i64> {
    if is_finished(t) {
        return None;
    }
    t.message.as_deref().and_then(speed_from_message)
}

/// Decodes a Premiumize response body. On a shape mismatch, surfaces the API's own error message
/// when the body is a `{"status":"error","message":...}` envelope, otherwise a readable error that
/// names the decode problem instead of reqwest's opaque "error decoding response body".
fn parse_body<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, shared::ProviderError> {
    match serde_json::from_str::<T>(text) {
        Ok(v) => Ok(v),
        Err(e) => {
            if let Ok(env) = serde_json::from_str::<PmStatusResponse>(text) {
                if env.status != "success" {
                    let message = env
                        .message
                        .as_deref()
                        .map(shared::humanize_api_message)
                        .filter(|m| !m.is_empty())
                        .unwrap_or_else(|| "Premiumize returned an error".to_string());
                    return Err(shared::ProviderError::Api { message, code: None });
                }
            }
            let snippet: String = text.chars().take(200).collect();
            Err(shared::ProviderError::Other(format!(
                "Unexpected Premiumize response ({}): {}",
                e, snippet
            )))
        }
    }
}

fn map_status(status: &str) -> String {
    match status {
        "running" => "downloading".to_string(),
        // A seeding torrent has finished downloading; its files are already in the cloud.
        "finished" | "seeding" => "downloaded".to_string(),
        "waiting" | "queued" => "queued".to_string(),
        "error" | "timeout" | "banned" => "error".to_string(),
        _ => status.to_string(),
    }
}

fn map_torrent(t: &PmTransfer, bytes: i64) -> shared::Torrent {
    let status = map_status(t.status.as_deref().unwrap_or("unknown"));
    shared::Torrent {
        id: t.id.clone(),
        filename: t.name.clone().unwrap_or_default(),
        hash: String::new(),
        bytes,
        progress: percent(t),
        status,
        added: added_date(t),
        links: vec![],
        ended: None,
        speed: speed(t),
        seeders: None,
    }
}

#[async_trait]
impl DebridProvider for PremiumizeClient {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn info(&self) -> shared::ProviderInfo {
        shared::ProviderInfo {
            id: "premiumize".to_string(),
            name: "Premiumize".to_string(),
            auth_method: shared::AuthMethod::ApiKey,
            supports_streaming: true,
        }
    }

    async fn authenticate(
        &self,
        auth: &shared::ProviderAuth,
    ) -> Result<shared::User, shared::ProviderError> {
        let token = match auth {
            shared::ProviderAuth::Token(t) => t.clone(),
            shared::ProviderAuth::OAuth { access_token, .. } => access_token.clone(),
        };
        *self.api_key.write().await = Some(token);

        let resp: PmAccountInfo = self.get("/account/info").await?;
        if resp.status != "success" {
            return Err(shared::ProviderError::Api {
                message: "Authentication failed".to_string(),
                code: None,
            });
        }

        let premium_until = resp.premium_until.unwrap_or(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let expiration = if premium_until > 0 {
            chrono::DateTime::from_timestamp(premium_until as i64, 0)
                .map(|dt| dt.to_rfc3339())
        } else {
            None
        };

        Ok(shared::User {
            username: resp
                .customer_id
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| "Premiumize User".to_string()),
            email: String::new(),
            premium: premium_until > now,
            expiration,
            plan: None,
        })
    }

    async fn is_authenticated(&self) -> bool {
        self.api_key.read().await.is_some()
    }

    async fn list_torrents(
        &self,
        page: u32,
        limit: u32,
    ) -> Result<Vec<shared::Torrent>, shared::ProviderError> {
        let resp: PmTransferList = self.get("/transfer/list").await?;
        let start = (page.saturating_sub(1) * limit) as usize;
        let shown: Vec<&PmTransfer> = resp
            .transfers
            .iter()
            .filter(|t| t.status.as_deref() != Some("deleted"))
            .skip(start)
            .take(limit as usize)
            .collect();
        self.load_sizes(&shown).await;
        let mut torrents = Vec::with_capacity(shown.len());
        for t in shown {
            torrents.push(map_torrent(t, self.transfer_size(t).await));
        }
        Ok(torrents)
    }

    async fn torrent_info(&self, id: &str) -> Result<shared::TorrentInfo, shared::ProviderError> {
        let transfer = self.find_transfer(id).await?;
        let status = map_status(transfer.status.as_deref().unwrap_or("unknown"));

        let files = if let Some(ref folder_id) = transfer.folder_id {
            let folder: PmFolderList = self
                .get(&format!("/folder/list?id={}", folder_id))
                .await?;
            folder
                .content
                .unwrap_or_default()
                .iter()
                .filter(|item| item.item_type.as_deref() == Some("file"))
                .enumerate()
                .map(|(i, item)| shared::TorrentFile {
                    id: i as u64,
                    path: item.name.clone(),
                    bytes: item.size.unwrap_or(0) as i64,
                    selected: true,
                })
                .collect()
        } else if let Some(ref file_id) = transfer.file_id {
            match self
                .get::<PmItem>(&format!("/item/details?id={}", file_id))
                .await
            {
                Ok(item) => vec![shared::TorrentFile {
                    id: 0,
                    path: item.name.clone(),
                    bytes: item.size.unwrap_or(0) as i64,
                    selected: true,
                }],
                Err(_) => vec![],
            }
        } else {
            vec![]
        };

        self.load_sizes(&[&transfer]).await;
        Ok(shared::TorrentInfo {
            bytes: self.transfer_size(&transfer).await,
            progress: percent(&transfer),
            added: added_date(&transfer),
            speed: speed(&transfer),
            id: transfer.id,
            filename: transfer.name.unwrap_or_default(),
            hash: String::new(),
            status,
            files,
            links: vec![],
            ended: None,
            seeders: None,
        })
    }

    async fn add_magnet(
        &self,
        magnet: &str,
    ) -> Result<shared::AddTorrentResponse, shared::ProviderError> {
        let resp: PmCreateResponse = self
            .post_form("/transfer/create", &[("src", magnet)])
            .await?;
        if resp.status != "success" {
            return Err(shared::ProviderError::Api {
                message: resp
                    .message
                    .as_deref()
                    .map(shared::humanize_api_message)
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "Premiumize couldn't add this magnet".to_string()),
                code: None,
            });
        }
        Ok(shared::AddTorrentResponse {
            id: resp.id.unwrap_or_default(),
        })
    }

    async fn add_torrent_file(
        &self,
        bytes: &[u8],
    ) -> Result<shared::AddTorrentResponse, shared::ProviderError> {
        let key = self.get_key().await?;
        let url = format!("{}/transfer/create", self.base_url);
        let part = reqwest::multipart::Part::bytes(bytes.to_vec())
            .file_name("torrent.torrent")
            .mime_str("application/x-bittorrent")
            .map_err(|e| shared::ProviderError::Other(e.to_string()))?;
        let form = reqwest::multipart::Form::new()
            .part("file", part)
            .text("apikey", key);

        let resp = self.http.post(&url).multipart(form).send().await?;
        let text = resp.text().await?;
        let api_resp: PmCreateResponse = parse_body(&text)?;
        if api_resp.status != "success" {
            return Err(shared::ProviderError::Api {
                message: api_resp
                    .message
                    .as_deref()
                    .map(shared::humanize_api_message)
                    .filter(|m| !m.is_empty())
                    .unwrap_or_else(|| "Premiumize couldn't add this torrent file".to_string()),
                code: None,
            });
        }
        Ok(shared::AddTorrentResponse {
            id: api_resp.id.unwrap_or_default(),
        })
    }

    async fn select_files(
        &self,
        _id: &str,
        _file_ids: &[u64],
    ) -> Result<(), shared::ProviderError> {
        // Premiumize downloads all files — no file selection supported
        Ok(())
    }

    async fn delete_torrent(&self, id: &str) -> Result<(), shared::ProviderError> {
        let _: PmStatusResponse = self
            .post_form("/transfer/delete", &[("id", id)])
            .await?;
        Ok(())
    }

    async fn get_download_links(
        &self,
        id: &str,
    ) -> Result<Vec<shared::DownloadLink>, shared::ProviderError> {
        let transfer = self.find_transfer(id).await?;

        if let Some(ref folder_id) = transfer.folder_id {
            let folder: PmFolderList = self
                .get(&format!("/folder/list?id={}", folder_id))
                .await?;
            Ok(folder
                .content
                .unwrap_or_default()
                .iter()
                .filter(|item| item.item_type.as_deref() == Some("file"))
                .filter_map(|item| {
                    item.link.as_ref().map(|link| shared::DownloadLink {
                        filename: item.name.clone(),
                        filesize: item.size.unwrap_or(0) as i64,
                        download: link.clone(),
                        streamable: item.stream_link.is_some().then_some(true),
                        source: shared::LinkSource::Premiumize { transfer_id: id.to_string(), filename: item.name.clone() },
                    })
                })
                .collect())
        } else if let Some(ref file_id) = transfer.file_id {
            let item: PmItem = self
                .get(&format!("/item/details?id={}", file_id))
                .await?;
            if let Some(link) = &item.link {
                Ok(vec![shared::DownloadLink {
                    filename: item.name.clone(),
                    filesize: item.size.unwrap_or(0) as i64,
                    download: link.clone(),
                    streamable: item.stream_link.is_some().then_some(true),
                    source: shared::LinkSource::Premiumize { transfer_id: id.to_string(), filename: item.name.clone() },
                }])
            } else {
                Err(shared::ProviderError::Other(
                    "No download link available".to_string(),
                ))
            }
        } else {
            Err(shared::ProviderError::Other(
                "Transfer has no folder or file ID".to_string(),
            ))
        }
    }

    async fn get_download_link_for_file(
        &self,
        torrent_id: &str,
        file_id: u64,
    ) -> Result<shared::DownloadLink, shared::ProviderError> {
        let links = self.get_download_links(torrent_id).await?;
        links
            .into_iter()
            .nth(file_id as usize)
            .ok_or_else(|| shared::ProviderError::Other("File not found".to_string()))
    }

    async fn get_download_links_for_files(
        &self,
        torrent_id: &str,
        file_ids: &[u64],
    ) -> Result<Vec<shared::DownloadLink>, shared::ProviderError> {
        // File ids are positions in the folder listing; match on name so files without a link don't shift them.
        let info = self.torrent_info(torrent_id).await?;
        let wanted: Vec<&str> = info
            .files
            .iter()
            .filter(|f| file_ids.contains(&f.id))
            .map(|f| f.path.as_str())
            .collect();
        Ok(self
            .get_download_links(torrent_id)
            .await?
            .into_iter()
            .filter(|l| wanted.contains(&l.filename.as_str()))
            .collect())
    }

    async fn refresh_link(&self, source: &shared::LinkSource) -> Result<shared::DownloadLink, shared::ProviderError> {
        match source {
            shared::LinkSource::Premiumize { transfer_id, filename } => self
                .get_download_links(transfer_id)
                .await?
                .into_iter()
                .find(|l| &l.filename == filename)
                .ok_or_else(|| shared::ProviderError::Other("File is no longer in this transfer".into())),
            _ => Err(shared::ProviderError::Other("Link belongs to a different provider".into())),
        }
    }

    async fn download_history(
        &self,
        page: u32,
        limit: u32,
    ) -> Result<Vec<shared::DownloadItem>, shared::ProviderError> {
        let resp: PmTransferList = self.get("/transfer/list").await?;
        let start = (page.saturating_sub(1) * limit) as usize;
        Ok(resp
            .transfers
            .iter()
            .filter(|t| t.status.as_deref() == Some("finished"))
            .skip(start)
            .take(limit as usize)
            .map(|t| shared::DownloadItem {
                id: t.id.clone(),
                filename: t.name.clone().unwrap_or_default(),
                filesize: 0,
                download: String::new(),
                generated: String::new(),
            })
            .collect())
    }

    async fn check_availability(&self, hashes: &[String]) -> Result<Vec<String>, shared::ProviderError> {
        if hashes.is_empty() {
            return Ok(vec![]);
        }
        let params: Vec<(&str, &str)> = hashes.iter().map(|h| ("items[]", h.as_str())).collect();
        let resp: PmCacheCheckResponse = self.post_form("/cache/check", &params).await?;
        Ok(hashes
            .iter()
            .zip(resp.response.iter())
            .filter(|(_, &cached)| cached)
            .map(|(hash, _)| hash.to_lowercase())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_body_decodes_real_account_info() {
        let a: PmAccountInfo = parse_body(
            r#"{"status":"success","customer_id":"123","premium_until":1767225600,"limit_used":0.1,"space_used":1.5e9}"#,
        )
        .unwrap();
        assert_eq!(a.customer_id.as_deref(), Some("123"));
        assert_eq!(a.space_used, Some(1_500_000_000));
    }

    #[test]
    fn parse_body_surfaces_api_error_message_on_shape_mismatch() {
        // An error envelope has no id/name, so PmItem fails to decode; the API message should
        // come through instead of a decode error.
        let err = parse_body::<PmItem>(r#"{"status":"error","message":"Not logged in."}"#)
            .unwrap_err();
        match err {
            shared::ProviderError::Api { message, .. } => assert_eq!(message, "Not logged in."),
            other => panic!("expected Api error, got {other:?}"),
        }
    }

    #[test]
    fn parse_body_non_json_gives_readable_error() {
        let err = parse_body::<PmAccountInfo>("<html>Bad Gateway</html>").unwrap_err();
        let msg = err.to_string();
        assert!(msg.starts_with("Unexpected Premiumize response"), "{msg}");
        assert!(msg.contains("Bad Gateway"), "{msg}");
        assert!(!msg.contains("error decoding response body"));
    }

    #[test]
    fn running_message_gives_speed_and_size() {
        let mb = 1024.0 * 1024.0;
        let m = "4.59 MB/s from 0 peer, 10.5 MB of 421.7 MB,  1 min left";
        assert_eq!(speed_from_message(m), Some((4.59 * mb) as i64));
        assert_eq!(size_from_message(m), Some((421.7 * mb) as i64));

        let m = "Downloading at 12 mbit/s from 3 peers. 5% of 1.5 GB finished. ETA is 00:10:00";
        assert_eq!(speed_from_message(m), Some(1_500_000));
        assert_eq!(size_from_message(m), Some(1536 * 1024 * 1024));

        let m = "0.00 KB/s from 34 peers, unknown left";
        assert_eq!(speed_from_message(m), Some(0));
        assert_eq!(size_from_message(m), None);
    }

    #[test]
    fn other_messages_give_no_speed_or_size() {
        for m in ["", "Downloading from server", "file 3 of 12", "größe of ä 5", "5.5.5 MB/s", "of "] {
            assert_eq!(speed_from_message(m), None, "{m}");
            assert_eq!(size_from_message(m), None, "{m}");
        }
    }

    type Hits = Arc<std::sync::Mutex<Vec<String>>>;

    /// Serves canned JSON by path and query (without the key), and records each request.
    async fn mock(routes: Vec<(&'static str, &'static str)>) -> (PremiumizeClient, Hits) {
        let hits: Hits = Hits::default();
        let seen = hits.clone();
        let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
            let url = uri.to_string();
            let path = url.split("apikey=").next().unwrap().trim_end_matches(['?', '&']).to_string();
            seen.lock().unwrap().push(path.clone());
            let body = routes.iter().find(|(p, _)| *p == path).map(|(_, b)| *b);
            async move {
                match body {
                    Some(b) => (axum::http::StatusCode::OK, b),
                    None => (axum::http::StatusCode::NOT_FOUND, "no route"),
                }
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = PremiumizeClient::with_base_url(format!("http://{addr}"));
        *client.api_key.write().await = Some("KEY".to_string());
        (client, hits)
    }

    const TRANSFERS: &str = r#"{"status":"success","transfers":[
        {"id":"run","name":"Running","status":"running","progress":0.42,"folder_id":null,"file_id":null,
         "message":"2.0 MB/s from 3 peers, 42 MB of 100 MB, 1 min left","created_at":1700000000},
        {"id":"single","name":"video.mkv","status":"finished","progress":1.0,"message":"","folder_id":"root","file_id":"f1","created_at":1700000000},
        {"id":"multi","name":"Show","status":"seeding","progress":1.0,"message":"","folder_id":"d1","file_id":null,"created_at":1700000000},
        {"id":"nested","name":"Deep","status":"finished","progress":1.0,"message":"","folder_id":"d2","file_id":null}]}"#;
    const LISTALL: &str = r#"{"status":"success","files":[
        {"id":"f1","name":"video.mkv","path":"video.mkv","size":1000},
        {"id":"f2","name":"a.mkv","path":"Show/a.mkv","size":200},
        {"id":"f3","name":"b.srt","path":"Show/Subs/b.srt","size":30},
        {"id":"f4","name":"c.mkv","path":"Movies/Deep/c.mkv","size":7}]}"#;
    const ROOT: &str = r#"{"status":"success","content":[
        {"id":"d1","name":"Show","type":"folder"},{"id":"d0","name":"Movies","type":"folder"},
        {"id":"f1","name":"video.mkv","type":"file","size":1000}]}"#;

    #[tokio::test]
    async fn list_torrents_fills_size_date_progress_and_speed() {
        let (c, hits) = mock(vec![
            ("/transfer/list", TRANSFERS),
            ("/item/listall", LISTALL),
            ("/folder/list", ROOT),
            ("/folder/list?id=d2", r#"{"status":"success","content":[
                {"id":"f4","name":"c.mkv","type":"file","size":7},{"id":"d3","name":"Extras","type":"folder"}]}"#),
            ("/folder/list?id=d3", r#"{"status":"success","content":[{"id":"f5","name":"d.mkv","type":"file","size":5}]}"#),
        ])
        .await;
        let list = c.list_torrents(1, 500).await.unwrap();
        let sizes: Vec<i64> = list.iter().map(|t| t.bytes).collect();
        assert_eq!(sizes, vec![100 * 1024 * 1024, 1000, 230, 12]);
        assert_eq!((list[0].progress, list[0].speed), (42.0, Some(2 * 1024 * 1024)));
        assert_eq!(list[0].added, "2023-11-14T22:13:20+00:00");
        assert_eq!(list[3].added, "");
        assert_eq!((list[2].status.as_str(), list[2].progress, list[2].speed), ("downloaded", 100.0, None));

        // Sizes are remembered: another refresh costs only the transfer list.
        hits.lock().unwrap().clear();
        assert_eq!(c.list_torrents(1, 500).await.unwrap()[2].bytes, 230);
        assert_eq!(*hits.lock().unwrap(), vec!["/transfer/list"]);
    }

    #[tokio::test]
    async fn list_torrents_survives_failed_size_lookups_without_hammering() {
        let (c, hits) = mock(vec![("/transfer/list", TRANSFERS)]).await;
        let list = c.list_torrents(1, 500).await.unwrap();
        assert_eq!(list.len(), 4);
        assert_eq!(list[1].bytes, 0);
        hits.lock().unwrap().clear();
        c.list_torrents(1, 500).await.unwrap();
        assert_eq!(*hits.lock().unwrap(), vec!["/transfer/list"]);
    }

    #[test]
    fn folders_that_share_a_name_are_not_guessed() {
        let files: PmFileList = serde_json::from_str(LISTALL).unwrap();
        let root: PmFolderList = serde_json::from_str(
            r#"{"status":"success","content":[{"id":"d1","name":"Show","type":"folder"},{"id":"d9","name":"Show","type":"folder"}]}"#,
        )
        .unwrap();
        let sizes = sizes_from_listing(&files.files, &root.content.unwrap());
        assert!(!sizes.contains_key("d1") && !sizes.contains_key("d9"));
        assert_eq!(sizes.get("f1"), Some(&1000));
    }
}
