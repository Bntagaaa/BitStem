//! Port of BitChord's YouTube InnerTube search (`Innertube.kt`), client identity
//! (`PlayerClient.kt`), and windowed Range-chunked downloader (`DesktopDownloadManager.kt`).

use std::path::Path;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{BitStemError, Result};

pub const MUSIC_API_BASE: &str = "https://music.youtube.com/youtubei/v1";
pub const YOUTUBE_API_BASE: &str = "https://www.youtube.com/youtubei/v1";
pub const MUSIC_ORIGIN: &str = "https://music.youtube.com";
pub const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";
pub const WEB_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

/// Default chunk size for googlevideo windowed Range requests (1 MB).
pub const DEFAULT_CHUNK_BYTES: u64 = 1024 * 1024;
pub const MAX_RERESOLVES: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchResult {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub duration_text: Option<String>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerClient {
    pub client_name: &'static str,
    pub client_version: &'static str,
    pub user_agent: &'static str,
    pub origin: Option<&'static str>,
}

impl PlayerClient {
    pub const ANDROID_VR: Self = Self {
        client_name: "ANDROID_VR",
        client_version: "1.65.10",
        user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        origin: None,
    };

    pub const IOS: Self = Self {
        client_name: "IOS",
        client_version: "21.26.4",
        user_agent: "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        origin: None,
    };

    pub const ANDROID_MUSIC: Self = Self {
        client_name: "ANDROID_MUSIC",
        client_version: "8.39.42",
        user_agent: "com.google.android.apps.youtube.music/8.39.42 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip",
        origin: None,
    };

    pub const WEB_REMIX: Self = Self {
        client_name: "WEB_REMIX",
        client_version: "1.20260707.12.00",
        user_agent: WEB_USER_AGENT,
        origin: Some(MUSIC_ORIGIN),
    };

    pub const TVHTML5: Self = Self {
        client_name: "TVHTML5",
        client_version: "7.20260707.07.00",
        user_agent: "Mozilla/5.0(SMART-TV; Linux; Tizen 4.0.0.2) AppleWebkit/605.1.15 (KHTML, like Gecko) SamsungBrowser/9.2 TV Safari/605.1.15",
        origin: Some(YOUTUBE_ORIGIN),
    };

    pub const FALLBACK_ORDER: [Self; 5] = [
        Self::ANDROID_VR,
        Self::IOS,
        Self::ANDROID_MUSIC,
        Self::WEB_REMIX,
        Self::TVHTML5,
    ];

    /// Infers the client headers expected by googlevideo from `c=` in the stream URL.
    pub fn for_stream_url(stream_url: &str) -> Self {
        let Ok(parsed) = Url::parse(stream_url) else {
            return Self::IOS;
        };
        let client = parsed
            .query_pairs()
            .find(|(k, _)| k == "c")
            .map(|(_, v)| v.to_ascii_uppercase());

        match client.as_deref() {
            Some(c) if c.starts_with("IOS") => Self::IOS,
            Some("ANDROID_VR") => Self::ANDROID_VR,
            Some("ANDROID_MUSIC") => Self::ANDROID_MUSIC,
            Some(c) if c.starts_with("TVHTML5") => Self::TVHTML5,
            Some("WEB_REMIX") => Self::WEB_REMIX,
            _ => Self::IOS,
        }
    }

    pub fn referer(&self) -> Option<String> {
        self.origin.map(|o| format!("{o}/"))
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedStream {
    pub url: String,
    pub mime_type: String,
    pub extension: String,
    pub content_length: Option<u64>,
    pub client: PlayerClient,
}

/// Extracts an 11-character YouTube video ID from a URL or raw ID.
pub fn extract_video_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if is_valid_video_id(trimmed) {
        return Some(trimmed.to_string());
    }

    let parsed = Url::parse(trimmed).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();

    if host == "youtu.be" {
        let seg = parsed.path_segments()?.next()?;
        return is_valid_video_id(seg).then(|| seg.to_string());
    }

    if host.ends_with("youtube.com") || host.ends_with("youtube-nocookie.com") {
        if let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v") {
            if is_valid_video_id(&v) {
                return Some(v.into_owned());
            }
        }
        let segs: Vec<&str> = parsed.path_segments()?.collect();
        if segs.len() >= 2 && matches!(segs[0], "shorts" | "embed" | "live" | "v") {
            if is_valid_video_id(segs[1]) {
                return Some(segs[1].to_string());
            }
        }
    }

    None
}

fn is_valid_video_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Computes `(start, end)` inclusive byte ranges for windowed downloads.
pub fn next_chunk_range(downloaded: u64, total: u64, chunk_bytes: u64) -> Option<(u64, u64)> {
    if downloaded >= total || chunk_bytes == 0 {
        return None;
    }
    let end = (downloaded + chunk_bytes - 1).min(total - 1);
    Some((downloaded, end))
}

/// Searches YouTube Music via InnerTube `WEB_REMIX`.
#[cfg(feature = "network")]
pub async fn search_music(query: &str, max_results: usize) -> Result<Vec<SearchResult>> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .user_agent(WEB_USER_AGENT)
        .build()
        .map_err(|e| BitStemError::Network(e.to_string()))?;

    let body = serde_json::json!({
        "context": {
            "client": {
                "clientName": PlayerClient::WEB_REMIX.client_name,
                "clientVersion": PlayerClient::WEB_REMIX.client_version,
                "hl": "en",
                "gl": "US"
            }
        },
        "query": query,
        "params": "EgWKAQIIAWoKEAMQBBAJEAoQBQ%3D%3D"
    });

    let resp = client
        .post(format!("{MUSIC_API_BASE}/search"))
        .header("Origin", MUSIC_ORIGIN)
        .header("Referer", format!("{MUSIC_ORIGIN}/"))
        .json(&body)
        .send()
        .await
        .map_err(|e| BitStemError::Network(e.to_string()))?;

    if !resp.status().is_success() {
        return Err(BitStemError::YouTube(format!(
            "Search failed with HTTP {}",
            resp.status()
        )));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| BitStemError::YouTube(e.to_string()))?;

    Ok(parse_search_results(&json, max_results))
}

fn parse_search_results(root: &serde_json::Value, max_results: usize) -> Vec<SearchResult> {
    let mut results = Vec::new();
    collect_renderers(root, &mut results, max_results);
    results
}

fn collect_renderers(val: &serde_json::Value, out: &mut Vec<SearchResult>, max_results: usize) {
    if out.len() >= max_results {
        return;
    }
    match val {
        serde_json::Value::Object(map) => {
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(item) = parse_list_item(renderer) {
                    if !out.iter().any(|r| r.video_id == item.video_id) {
                        out.push(item);
                    }
                }
            }
            for v in map.values() {
                collect_renderers(v, out, max_results);
                if out.len() >= max_results {
                    return;
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                collect_renderers(v, out, max_results);
                if out.len() >= max_results {
                    return;
                }
            }
        }
        _ => {}
    }
}

fn parse_list_item(renderer: &serde_json::Value) -> Option<SearchResult> {
    let video_id = renderer
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            renderer.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        })
        .and_then(|v| v.as_str())?;

    if !is_valid_video_id(video_id) {
        return None;
    }

    let title = renderer
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Title")
        .to_string();

    let artist = renderer
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Artist")
        .to_string();

    let duration_text = renderer
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(|v| v.as_array())
        .and_then(|runs| {
            runs.iter()
                .rev()
                .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                .find(|t| t.contains(':') && t.chars().all(|c| c.is_ascii_digit() || c == ':'))
                .map(|s| s.to_string())
        });

    let thumbnail_url = renderer
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    Some(SearchResult {
        video_id: video_id.to_string(),
        title,
        artist,
        duration_text,
        thumbnail_url,
    })
}

/// Resolves the best audio-only stream URL by cycling BitChord's client fallback list.
#[cfg(feature = "network")]
pub async fn resolve_audio_stream(video_id: &str) -> Result<ResolvedStream> {
    let client = reqwest::Client::new();
    let mut last_err = String::from("No client returned a playable audio stream");

    for pc in PlayerClient::FALLBACK_ORDER {
        let body = serde_json::json!({
            "context": {
                "client": {
                    "clientName": pc.client_name,
                    "clientVersion": pc.client_version,
                    "hl": "en",
                    "gl": "US"
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });

        let mut req = client
            .post(format!("{YOUTUBE_API_BASE}/player"))
            .header("User-Agent", pc.user_agent)
            .json(&body);
        if let Some(origin) = pc.origin {
            req = req
                .header("Origin", origin)
                .header("Referer", format!("{origin}/"));
        }

        let Ok(resp) = req.send().await else {
            last_err = format!("{} request failed", pc.client_name);
            continue;
        };
        if !resp.status().is_success() {
            last_err = format!("{} HTTP {}", pc.client_name, resp.status());
            continue;
        }
        let Ok(json) = resp.json::<serde_json::Value>().await else {
            last_err = format!("{} invalid JSON", pc.client_name);
            continue;
        };

        if let Some(stream) = pick_best_audio(&json, &pc) {
            return Ok(stream);
        }
    }

    Err(BitStemError::YouTube(last_err))
}

#[cfg(feature = "network")]
fn pick_best_audio(json: &serde_json::Value, client: &PlayerClient) -> Option<ResolvedStream> {
    let formats = json.pointer("/streamingData/adaptiveFormats")?.as_array()?;
    let mut best: Option<(u64, ResolvedStream)> = None;

    for f in formats {
        let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
        if !mime.starts_with("audio/") {
            continue;
        }
        let Some(url) = f.get("url").and_then(|v| v.as_str()) else {
            continue;
        };
        let bitrate = f.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
        let content_length = f
            .get("contentLength")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok());
        let extension = if mime.contains("webm") { "webm" } else { "m4a" }.to_string();

        let stream = ResolvedStream {
            url: url.to_string(),
            mime_type: mime.to_string(),
            extension,
            content_length,
            client: PlayerClient::for_stream_url(url).clone(),
        };
        let score = if stream.extension == "webm" {
            bitrate + 10_000
        } else {
            bitrate
        };
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            let _ = client;
            best = Some((score, stream));
        }
    }

    best.map(|(_, s)| s)
}

/// Downloads a resolved googlevideo stream using bounded `Range` chunks with resume.
#[cfg(feature = "network")]
pub async fn download_audio_windowed<F>(
    video_id: &str,
    dest_dir: &Path,
    mut on_progress: F,
) -> Result<std::path::PathBuf>
where
    F: FnMut(u64, Option<u64>),
{
    use tokio::io::AsyncWriteExt;

    tokio::fs::create_dir_all(dest_dir).await?;
    let client = reqwest::Client::new();
    let mut stream = resolve_audio_stream(video_id).await?;
    let target = dest_dir.join(format!("{video_id}.{}", stream.extension));
    let part = dest_dir.join(format!(".{video_id}.{}.part", stream.extension));

    let mut downloaded = tokio::fs::metadata(&part)
        .await
        .map(|m| m.len())
        .unwrap_or(0);
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&part)
        .await?;

    let mut reresolves = 0usize;
    let total = stream.content_length.unwrap_or(0);

    if total > 0 {
        while let Some((start, end)) = next_chunk_range(downloaded, total, DEFAULT_CHUNK_BYTES) {
            let mut req = client
                .get(&stream.url)
                .header("User-Agent", stream.client.user_agent)
                .header("Range", format!("bytes={start}-{end}"));
            if let Some(origin) = stream.client.origin {
                req = req
                    .header("Origin", origin)
                    .header("Referer", format!("{origin}/"));
            }

            let resp = req
                .send()
                .await
                .map_err(|e| BitStemError::Network(e.to_string()))?;

            if matches!(resp.status().as_u16(), 403 | 404 | 410) && reresolves < MAX_RERESOLVES {
                reresolves += 1;
                stream = resolve_audio_stream(video_id).await?;
                continue;
            }
            if !resp.status().is_success() && resp.status().as_u16() != 206 {
                return Err(BitStemError::Network(format!(
                    "Chunk download failed with HTTP {}",
                    resp.status()
                )));
            }

            let bytes = resp
                .bytes()
                .await
                .map_err(|e| BitStemError::Network(e.to_string()))?;
            file.write_all(&bytes).await?;
            downloaded += bytes.len() as u64;
            on_progress(downloaded, Some(total));
        }
    } else {
        let resp = client
            .get(&stream.url)
            .header("User-Agent", stream.client.user_agent)
            .send()
            .await
            .map_err(|e| BitStemError::Network(e.to_string()))?;
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| BitStemError::Network(e.to_string()))?;
        file.write_all(&bytes).await?;
        on_progress(bytes.len() as u64, Some(bytes.len() as u64));
    }

    file.flush().await?;
    drop(file);
    tokio::fs::rename(&part, &target).await?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_video_id_from_all_youtube_formats() {
        assert_eq!(
            extract_video_id("dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=abc").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://youtu.be/dQw4w9WgXcQ?t=42").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/shorts/dQw4w9WgXcQ").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(extract_video_id("not-a-valid-id"), None);
    }

    #[test]
    fn selects_player_client_from_stream_url() {
        let vr = PlayerClient::for_stream_url(
            "https://rr1---sn.googlevideo.com/videoplayback?c=ANDROID_VR&cver=1.65.10",
        );
        assert_eq!(vr.client_name, "ANDROID_VR");

        let web = PlayerClient::for_stream_url(
            "https://rr1---sn.googlevideo.com/videoplayback?c=WEB_REMIX",
        );
        assert_eq!(web.client_name, "WEB_REMIX");
        assert_eq!(web.origin, Some(MUSIC_ORIGIN));
    }

    #[test]
    fn computes_windowed_byte_ranges() {
        assert_eq!(next_chunk_range(0, 2500, 1000), Some((0, 999)));
        assert_eq!(next_chunk_range(1000, 2500, 1000), Some((1000, 1999)));
        assert_eq!(next_chunk_range(2000, 2500, 1000), Some((2000, 2499)));
        assert_eq!(next_chunk_range(2500, 2500, 1000), None);
    }
}
