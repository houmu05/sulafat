//! Opt-in live compatibility check for the Bilibili gateway.
//!
//! Run with:
//! `LILT_BILIBILI_PLUGIN=<plugin dir> cargo test -p lilt-lua --test live_bilibili -- --ignored --nocapture`

use lilt_lua::{PluginRuntime, PluginSource};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("")
        .to_string()
}

#[test]
#[ignore = "requires LILT_BILIBILI_PLUGIN pointing to a local plugin copy and network access"]
fn installed_bilibili_gateway_smoke() {
    let root =
        PathBuf::from(std::env::var_os("LILT_BILIBILI_PLUGIN").expect("set LILT_BILIBILI_PLUGIN"));
    let source = PluginSource::load_dir(&root).expect("plugin package should validate");
    let mut runtime =
        PluginRuntime::with_data_dir(&source, std::env::temp_dir().join("lilt-live-bilibili"))
            .expect("plugin should load");
    let described = runtime.describe().expect("describe should succeed");
    assert_eq!(described["providers"][0]["id"], "bilibili");
    assert!(
        described["providers"][0]["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "search")
    );
    println!(
        "describe: provider={} auth={}",
        described["providers"][0]["name"], described["providers"][0]["auth"]
    );

    let session = runtime
        .call("session", serde_json::json!({}))
        .expect("session should succeed");
    assert!(session.is_null(), "fresh session should be nil: {session}");

    match runtime.call("qrKey", serde_json::json!({})) {
        Ok(value) if value.get("error").is_some() => println!("qrKey unavailable: {value}"),
        Ok(value) => {
            let key = value.as_str().unwrap_or_default().to_string();
            assert!(!key.is_empty(), "qrKey should return a key: {value}");
            let url = runtime
                .call("qrUrl", serde_json::json!({ "key": key }))
                .expect("qrUrl should succeed");
            let url_text = url.as_str().unwrap_or_default();
            assert!(
                url_text.starts_with("https://account.bilibili.com/"),
                "qrUrl should return the scan URL: {url}"
            );
            println!("qr: key_len={} url_host=account.bilibili.com", key.len());
        }
        Err(error) => println!("qrKey failed: {error}"),
    }

    let bad_login = runtime
        .call(
            "loginCookie",
            serde_json::json!({ "cookie": "SESSDATA=invalid; bili_jct=invalid" }),
        )
        .expect("loginCookie should return a value");
    if bad_login.get("error").is_some() {
        println!("loginCookie invalid -> {bad_login}");
    } else {
        println!("loginCookie invalid returned: {bad_login}");
    }

    let found = runtime
        .search("bilibili", "音乐", 5, 0)
        .expect("public search should succeed");
    if found.get("error").is_some() {
        panic!("Bilibili returned a structured error: {found}");
    }
    let songs = found
        .get("songs")
        .and_then(|value| value.as_array())
        .unwrap_or_else(|| panic!("search returns songs, got: {found}"));
    println!("search: {} song(s)", songs.len());
    if songs.is_empty() {
        println!("search returned no songs; skipping stream/lyrics");
        return;
    }
    let first = &songs[0];
    println!(
        "search first: {} / {} ({})",
        first["title"], first["artists"][0]["name"], first["id"]
    );
    let id = first["id"].as_str().expect("song id").to_string();

    match runtime.stream("bilibili", &id, "standard") {
        Ok(value) if value.get("error").is_some() => {
            println!("stream unavailable: {value}");
        }
        Ok(value) => {
            let url = value["url"].as_str().unwrap_or_default();
            let host = host_of(url);
            println!(
                "stream: ok={} scheme={} host={} contentType={} suffix={} quality={} bitRate={}",
                url.starts_with("https://"),
                url.split(':').next().unwrap_or(""),
                host,
                value["contentType"],
                value["suffix"],
                value["quality"],
                value["bitRate"]
            );
            assert!(url.starts_with("https://"));
            let mut headers = BTreeMap::new();
            if let Some(map) = value["headers"].as_object() {
                for (key, item) in map {
                    if let Some(text) = item.as_str() {
                        headers.insert(key.clone(), text.to_string());
                    }
                }
            }
            match runtime.download_media(url, headers, 8 * 1024 * 1024) {
                Ok(bytes) => println!(
                    "media download: {} bytes, head={:02x?}",
                    bytes.len(),
                    &bytes[..bytes.len().min(8)]
                ),
                Err(error) => println!("media download unavailable: {error}"),
            }
        }
        Err(error) => {
            let text = error.to_string();
            assert!(
                !text.contains("unsupported operation") && !text.contains("not implemented"),
                "stream hit an unimplemented host capability: {text}"
            );
            println!("stream unavailable for this song: {text}");
        }
    }

    match runtime.lyrics("bilibili", &id) {
        Ok(value) if value.get("error").is_some() => println!("lyrics unavailable: {value}"),
        Ok(value) => {
            let entries = value.as_array().cloned().unwrap_or_default();
            let lrc_len = entries
                .first()
                .and_then(|entry| entry.get("lrc"))
                .and_then(|lrc| lrc.as_str())
                .map(|lrc| lrc.len())
                .unwrap_or(0);
            println!(
                "lyrics: {} candidate(s), lrc bytes={}",
                entries.len(),
                lrc_len
            );
        }
        Err(error) => {
            let text = error.to_string();
            assert!(
                !text.contains("unsupported operation") && !text.contains("not implemented"),
                "lyrics hit an unimplemented host capability: {text}"
            );
            println!("lyrics unavailable for this song: {text}");
        }
    }

    match runtime.stream("bilibili", &id, "exhigh") {
        Ok(value) if value.get("error").is_some() => println!("stream exhigh error: {value}"),
        Ok(value) => println!(
            "stream exhigh: contentType={} suffix={} quality={} bitRate={}",
            value["contentType"], value["suffix"], value["quality"], value["bitRate"]
        ),
        Err(error) => println!("stream exhigh unavailable: {error}"),
    }

    match runtime.call(
        "albumSongs",
        serde_json::json!({ "id": id, "limit": 5, "offset": 0 }),
    ) {
        Ok(value) if value.get("error").is_some() => println!("albumSongs error: {value}"),
        Ok(value) => println!(
            "albumSongs: {} row(s)",
            value.as_array().map_or(0, Vec::len)
        ),
        Err(error) => println!("albumSongs unavailable: {error}"),
    }

    // Second query: a song-like video should have real lyrics (subtitle or LRCLIB).
    match runtime.search("bilibili", "周杰伦 晴天", 3, 0) {
        Ok(found2) if found2.get("error").is_some() => {
            println!("search2 error: {found2}");
        }
        Ok(found2) => {
            if let Some(songs2) = found2.get("songs").and_then(|s| s.as_array()) {
                println!("search2: {} song(s)", songs2.len());
                if let Some(song2) = songs2.first() {
                    if let Some(id2) = song2.get("id").and_then(|v| v.as_str()) {
                        println!("search2 first: {} ({})", song2["title"], id2);
                        match runtime.lyrics("bilibili", id2) {
                            Ok(value) if value.get("error").is_some() => {
                                println!("lyrics2 unavailable: {value}")
                            }
                            Ok(value) => {
                                let entries = value.as_array().cloned().unwrap_or_default();
                                let lrc_len = entries
                                    .first()
                                    .and_then(|entry| entry.get("lrc"))
                                    .and_then(|lrc| lrc.as_str())
                                    .map(|lrc| lrc.len())
                                    .unwrap_or(0);
                                println!(
                                    "lyrics2: {} candidate(s), lrc bytes={}",
                                    entries.len(),
                                    lrc_len
                                );
                            }
                            Err(error) => println!("lyrics2 unavailable: {error}"),
                        }
                        match runtime.stream("bilibili", id2, "exhigh") {
                            Ok(value) if value.get("error").is_some() => {
                                println!("stream2 error: {value}")
                            }
                            Ok(value) => println!(
                                "stream2: contentType={} suffix={} quality={} bitRate={}",
                                value["contentType"],
                                value["suffix"],
                                value["quality"],
                                value["bitRate"]
                            ),
                            Err(error) => println!("stream2 unavailable: {error}"),
                        }
                    }
                }
            } else {
                println!("search2: no songs array: {found2}");
            }
        }
        Err(error) => println!("search2 failed: {error}"),
    }
}
