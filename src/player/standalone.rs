//! Short-lived, non-GTK resolver invoked by the experimental standalone MPV bridge.
use crate::backend::engine::Engine;
use crate::player::mpv::{Quality, ResolvedPlayback};
use crate::player::mpv_ipc::extract_youtube_id;
use serde_json::{json, Value};
use std::time::Duration;

fn payload(resolved: ResolvedPlayback) -> Value {
    json!({
        "ok": true,
        "load_url": resolved.to_loadfile_url(),
        "title": resolved.title,
        "user_agent": resolved.user_agent,
        "referer": resolved.referer,
        "is_audio_only": resolved.is_audio_only,
        "ytdl_json": resolved.ytdl_json,
    })
}

fn valid_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub fn run(args: &[String]) {
    let value = match args {
        [url, quality, format] => {
            match extract_youtube_id(url).filter(|id| valid_id(id)) {
                Some(id) => resolve(id, Quality::from_setting(quality), format),
                None => json!({"ok": false}),
            }
        }
        _ => json!({"ok": false}),
    };
    println!("{value}");
}

fn resolve(id: String, quality: Quality, format: &str) -> Value {
    // Isolate RustyPipe's storage from the UI and concurrent helper processes.
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos()).unwrap_or(0);
    let root = std::env::temp_dir().join(format!("youtube-rusty-resolver-{}-{nonce}", std::process::id()));
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    // Exclusive creation prevents using a pre-existing directory or symlink.
    if builder.create(&root).is_err() { return json!({"ok": false}); }
    let result = (|| {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        let engine = Engine::new(&root);
        let format = if format.trim().is_empty() { None } else { Some(format) };
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(60), engine.resolve_playback_for_mpv(&id, quality, format, 0))
                .await.ok()?.ok().map(payload)
        })
    })();
    let _ = std::fs::remove_dir_all(&root);
    result.unwrap_or_else(|| json!({"ok": false}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolver_validates_ids_and_preserves_stream_metadata() {
        assert!(valid_id("abcdefghijk"));
        assert!(!valid_id("../bad"));
        assert!(!valid_id("invalid url"));
        let result = payload(ResolvedPlayback {
            primary_url: "https://example.test/video".into(), audio_url: Some("https://example.test/audio".into()),
            user_agent: "ua".into(), referer: "ref".into(), is_audio_only: false,
            duration_secs: Some(3), title: "Title".into(), ytdl_json: Some("catalog".into()),
        });
        assert_eq!(result["ok"], true);
        assert!(result["load_url"].as_str().unwrap().starts_with("edl://"));
        assert_eq!(result["ytdl_json"], "catalog");
        assert_eq!(result["user_agent"], "ua");
    }
}
