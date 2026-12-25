//! Opt-in live compatibility check against a locally installed Lazer plugin.
//!
//! No plugin source or credentials are stored in this repository. Run with:
//! `LILT_NETEASE_PLUGIN=<plugin dir> cargo test -p lilt-lua --test live_netease -- --ignored --nocapture`

use lilt_lua::{PluginRuntime, PluginSource};
use std::path::PathBuf;

#[test]
#[ignore = "requires LILT_NETEASE_PLUGIN pointing to a local Lazer plugin copy"]
fn installed_netease_gateway_smoke() {
    let root =
        PathBuf::from(std::env::var_os("LILT_NETEASE_PLUGIN").expect("set LILT_NETEASE_PLUGIN"));
    let source = PluginSource::load_dir(&root).expect("plugin package should validate");
    let mut runtime = PluginRuntime::new(&source).expect("plugin should load");
    let described = runtime.describe().expect("describe should succeed");
    assert_eq!(described["providers"][0]["id"], "netease");
    assert!(
        described["providers"][0]["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "search")
    );

    let found = runtime
        .search("netease", "周杰伦", 5, 0)
        .expect("public search should succeed");
    println!(
        "search response keys: {}",
        found
            .as_object()
            .map(|object| object.keys().cloned().collect::<Vec<_>>().join(","))
            .unwrap_or_else(|| "<not an object>".into())
    );
    if found.get("error").is_some() {
        panic!("NetEase returned a structured error: {found}");
    }
    let songs = found["songs"].as_array().expect("search returns songs");
    assert!(
        !songs.is_empty(),
        "search should return at least one song: {found}"
    );
    let first = &songs[0];
    println!(
        "search: {} songs, first={} / {} ({})",
        songs.len(),
        first["title"],
        first["artists"][0]["name"],
        first["id"]
    );
    let id = first["id"].as_str().expect("song id").to_string();

    match runtime.lyrics("netease", &id) {
        Ok(value) => {
            let entries = value.as_array().cloned().unwrap_or_default();
            println!("lyrics: {} candidate(s)", entries.len());
        }
        Err(error) => {
            // An unavailable/pure-music result is an upstream answer, not a
            // host capability failure. Fail if the error is a host mismatch.
            let text = error.to_string();
            assert!(
                !text.contains("unsupported operation") && !text.contains("not implemented"),
                "lyrics hit an unimplemented host capability: {text}"
            );
            println!("lyrics unavailable for this song: {text}");
        }
    }

    match runtime.stream("netease", &id, "low") {
        Ok(value) => {
            let url = value["url"].as_str().unwrap_or_default();
            println!(
                "stream: ok={} scheme={} host={} contentType={} suffix={}",
                url.starts_with("http"),
                url.split(':').next().unwrap_or(""),
                url.split("://")
                    .nth(1)
                    .and_then(|rest| rest.split('/').next())
                    .unwrap_or(""),
                value["contentType"],
                value["suffix"]
            );
            assert!(url.starts_with("https://") || url.starts_with("http://"));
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
}
