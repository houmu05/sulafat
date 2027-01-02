//! Integration-style tests for the public runtime contract.
//!
//! They use only synthetic Lua and OS temp directories, never a real library
//! or the network.

use crate::rate_limit::{self, RateLimitConfig};
use crate::test_support::{TempDir, manifest as base_manifest};
use crate::{
    LogEntry, Manifest, PluginError, PluginKind, PluginRuntime, PluginSource, RuntimeLimits,
    RuntimeOptions,
};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

fn source_with(
    manifest: Manifest,
    entry: &str,
    modules: &[(&str, &str)],
    resources: &[(&str, &str)],
) -> PluginSource {
    PluginSource {
        manifest,
        entry_source: entry.to_owned(),
        modules: modules
            .iter()
            .map(|(name, source)| ((*name).to_owned(), (*source).to_owned()))
            .collect::<BTreeMap<_, _>>(),
        resources: resources
            .iter()
            .map(|(name, source)| ((*name).to_owned(), (*source).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn runtime_from(entry: &str, limits: RuntimeLimits) -> PluginRuntime {
    let source = PluginSource::from_lua(base_manifest(), entry).unwrap();
    PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits,
        },
    )
    .unwrap()
}

fn runtime(entry: &str) -> PluginRuntime {
    runtime_from(entry, RuntimeLimits::default())
}

fn generous_limits() -> RuntimeLimits {
    RuntimeLimits {
        max_instructions: 20_000_000,
        ..RuntimeLimits::default()
    }
}

#[test]
fn public_runtime_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<PluginRuntime>();
    assert_send::<PluginSource>();
}

#[test]
fn small_instruction_limit_still_bootstraps_a_simple_entry() {
    let source = source_with(
        base_manifest(),
        "return { call = function(_operation, _args) return \"pong\" end }\n",
        &[],
        &[],
    );
    let runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits: RuntimeLimits {
                max_instructions: 1000,
                ..RuntimeLimits::default()
            },
        },
    );
    match runtime {
        Ok(mut runtime) => {
            assert_eq!(runtime.call("ping", json!({})).unwrap(), "pong");
        }
        Err(error) => panic!("simple startup should fit a 1000-instruction limit: {error}"),
    }
}

#[test]
fn bundled_example_is_a_valid_local_gateway_without_network() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/plugins/sulafat-example");
    let source = PluginSource::load_dir(&root).unwrap();
    let manifest = &source.manifest;
    assert_eq!(manifest.kind, PluginKind::Gateway);
    assert_eq!(manifest.provider.as_deref(), Some("sulafat_example"));
    assert_eq!(manifest.capabilities, vec!["search", "lyrics"]);
    assert!(manifest.permissions.network.is_empty());
    assert!(!manifest.permissions.storage);
    assert!(!manifest.permissions.filesystem);
    assert!(manifest.permissions.data.is_empty());

    let mut runtime = PluginRuntime::new(&source).unwrap();
    let described = runtime.describe().unwrap();
    assert_eq!(described["providers"][0]["id"], "sulafat_example");
    let search = runtime
        .search("sulafat_example", "anything", 20, 0)
        .unwrap();
    for key in ["songs", "albums", "artists", "playlists"] {
        assert_eq!(search[key], json!({}), "{key} should be an empty Lua table");
    }
    assert_eq!(
        runtime.lyrics("sulafat_example", "nothing").unwrap(),
        json!({})
    );
    let error = runtime
        .call("stream", json!({"id": "nothing"}))
        .unwrap_err();
    assert!(matches!(error, PluginError::Lua(_)), "{error}");
    assert!(error.to_string().contains("unsupported operation: stream"));
}

#[test]
fn sandbox_removes_dangerous_globals_and_freezes_host() {
    let source = source_with(
        base_manifest(),
        r#"
        return {
          call = function(_operation, _args)
            local names = {
              "io", "os", "package", "debug", "dofile", "loadfile",
              "load", "loadstring", "print", "getfenv", "setfenv"
            }
            local out = {}
            for _, name in ipairs(names) do
              out[name] = type(_G[name])
            end
            out.require_type = type(require)
            out.host_type = type(host)
            out.json_encode_type = type(host.json_encode)
            out.socket = type(host.socket)
            out.timer = type(host.timer)
            out.player = type(host.player_control)
            out.file = type(host.file)
            out.library = type(host.library)
            out.native = type(host.native)
            local ok, err = pcall(function() host.log = nil end)
            out.host_write_ok = ok
            out.host_write_err = tostring(err)
            local ok_http, err_http = pcall(host.http, { url = "https://example.com" })
            out.http_ok = ok_http
            out.http_err = tostring(err_http)
            return out
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let value = runtime.call("probe", json!({})).unwrap();
    for name in [
        "io",
        "os",
        "package",
        "debug",
        "dofile",
        "loadfile",
        "load",
        "loadstring",
        "print",
        "getfenv",
        "setfenv",
    ] {
        assert_eq!(value[name], "nil", "{name} must be removed");
    }
    assert_eq!(value["require_type"], "function");
    assert_eq!(value["host_type"], "table");
    assert_eq!(value["json_encode_type"], "function");
    for name in ["socket", "timer", "player", "file", "library", "native"] {
        assert_eq!(value[name], "nil", "{name} must not be exposed");
    }
    assert_eq!(
        value["host_write_ok"], false,
        "host table must be read-only"
    );
    assert!(
        value["host_write_err"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("readonly")
            || value["host_write_err"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .contains("read-only")
            || !value["host_write_err"].as_str().unwrap().is_empty()
    );
    assert_eq!(value["http_ok"], false);
    assert!(
        value["http_err"]
            .as_str()
            .unwrap()
            .contains("Network permission required")
    );
}

#[test]
fn require_caches_once_no_return_is_true_and_missing_is_unknown() {
    let source = source_with(
        base_manifest(),
        r#"
        local a = require("lib.counter")
        local b = require("lib.counter")
        local false_value = require("lib.false")
        local false_value_again = require("lib.false")
        local no_return = require("lib.noreturn")
        local missing_ok, missing_err = pcall(require, "does.not.exist")
        local entry_ok, entry_err = pcall(require, "main")
        return {
          call = function(operation, _args)
            if operation == "state" then
              return {
                loads = counter,
                same = (a == b),
                false_value = false_value,
                false_same = (false_value == false_value_again),
                false_loads = false_loads,
                no_return = no_return,
                missing_ok = missing_ok,
                missing_err = tostring(missing_err),
                entry_ok = entry_ok,
                entry_err = tostring(entry_err),
              }
            end
            error("unsupported operation: " .. tostring(operation))
          end,
        }
        "#,
        &[
            (
                "lib.counter",
                "counter = (counter or 0) + 1\nreturn { loads = counter }\n",
            ),
            (
                "lib.false",
                "false_loads = (false_loads or 0) + 1\nreturn false\n",
            ),
            ("lib.noreturn", "local loaded_but_not_returned = 1\n"),
        ],
        &[],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let value = runtime.call("state", json!({})).unwrap();
    assert_eq!(value["loads"], 1);
    assert_eq!(value["same"], true);
    assert_eq!(value["false_value"], false);
    assert_eq!(value["false_same"], true);
    assert_eq!(value["false_loads"], 1, "false must be cached too");
    assert_eq!(value["no_return"], true);
    assert_eq!(value["missing_ok"], false);
    assert!(
        value["missing_err"]
            .as_str()
            .unwrap()
            .contains("unknown module: does.not.exist")
    );
    assert_eq!(value["entry_ok"], false, "entry cannot be required");
    assert!(
        value["entry_err"]
            .as_str()
            .unwrap()
            .contains("unknown module: main")
    );
}

#[test]
fn describe_search_lyrics_and_stream_forward_platform_arguments() {
    let mut runtime = runtime(
        r#"
        return {
          call = function(operation, args)
            if operation == "describe" then
              return { providers = { { id = "demo", name = "演示平台" } } }
            end
            return { operation = operation, args = args }
          end,
        }
        "#,
    );
    let described = runtime.describe().unwrap();
    assert_eq!(described["providers"][0]["name"], "演示平台");

    let search = runtime.search("demo", "夜曲", 20, 5).unwrap();
    assert_eq!(search["operation"], "search");
    assert_eq!(
        search["args"],
        json!({"platform": "demo", "query": "夜曲", "limit": 20, "offset": 5})
    );
    assert!(search["args"].get("cursor").is_none(), "v1 has no cursor");
    let songs = runtime.search_songs("demo", "夜曲", 20, 5).unwrap();
    assert_eq!(
        songs["args"],
        json!({
            "platform": "demo",
            "query": "夜曲",
            "limit": 20,
            "offset": 5,
            "types": ["songs"],
        })
    );
    let playlists = runtime.playlists("demo", 100, 20).unwrap();
    assert_eq!(playlists["operation"], "playlists");
    assert_eq!(
        playlists["args"],
        json!({"platform": "demo", "limit": 100, "offset": 20})
    );
    let playlist_songs = runtime
        .playlist_songs("demo", "playlist-7", 50, 10)
        .unwrap();
    assert_eq!(playlist_songs["operation"], "playlistSongs");
    assert_eq!(
        playlist_songs["args"],
        json!({"platform": "demo", "id": "playlist-7", "limit": 50, "offset": 10})
    );

    let lyrics = runtime.lyrics("demo", "song-1").unwrap();
    assert_eq!(lyrics["args"], json!({"platform": "demo", "id": "song-1"}));
    let stream = runtime.stream("demo", "song-1", "high").unwrap();
    assert_eq!(
        stream["args"],
        json!({"platform": "demo", "id": "song-1", "quality": "high"})
    );
}

#[test]
fn lua_errors_map_to_lua_and_vm_remains_usable() {
    let mut runtime = runtime(
        r#"
        return {
          call = function(operation, _args)
            if operation == "fail" then error("boom") end
            return "pong"
          end,
        }
        "#,
    );
    let error = runtime.call("fail", json!({})).unwrap_err();
    assert!(matches!(error, PluginError::Lua(_)), "{error}");
    assert!(error.to_string().contains("boom"));
    assert_eq!(runtime.call("ping", json!({})).unwrap(), "pong");
}

#[test]
fn json_and_url_helpers_handle_roundtrips_and_errors() {
    let mut runtime = runtime(
        r#"
        local function encode()
          return host.json_encode({
            title = "夜曲",
            tags = { "a", "b" },
            ratio = 1.5,
            ok = true,
            empty = {},
          })
        end
        return {
          call = function(operation, _args)
            if operation == "json" then
              local encoded = encode()
              local decoded = host.json_decode(encoded)
              local ok_bad, err_bad = pcall(host.json_decode, "{bad")
              local ok_fn, err_fn = pcall(host.json_encode, { fn = function() end })
              return {
                encoded = encoded,
                title = decoded.title,
                tags = decoded.tags,
                ratio = decoded.ratio,
                ok = decoded.ok,
                empty = decoded.empty,
                bad_decode_ok = ok_bad,
                bad_decode_err = tostring(err_bad),
                fn_ok = ok_fn,
                fn_err = tostring(err_fn),
              }
            elseif operation == "url" then
              local ok_bad, _ = pcall(host.url_decode, "%ZZ")
              return {
                encoded = host.url_encode("a b/中~"),
                decoded = host.url_decode("a+b%20c"),
                plus = host.url_decode("a+b"),
                bad_ok = ok_bad,
              }
            end
            error("unsupported")
          end,
        }
        "#,
    );
    let json = runtime.call("json", json!({})).unwrap();
    let encoded = json["encoded"].as_str().unwrap();
    assert!(encoded.contains("\"title\":\"夜曲\""));
    assert!(encoded.contains("\"empty\":{}"));
    let parsed: Json = serde_json::from_str(encoded).unwrap();
    assert_eq!(parsed["tags"], json!(["a", "b"]));
    assert_eq!(parsed["ratio"], 1.5);
    assert_eq!(json["title"], "夜曲");
    assert_eq!(json["tags"], json!(["a", "b"]));
    assert_eq!(json["ratio"], 1.5);
    assert_eq!(json["ok"], true);
    assert_eq!(json["empty"], json!({}));
    assert_eq!(json["bad_decode_ok"], false);
    assert!(
        json["bad_decode_err"]
            .as_str()
            .unwrap()
            .contains("host.json_decode")
    );
    assert_eq!(json["fn_ok"], false);
    assert!(
        json["fn_err"]
            .as_str()
            .unwrap()
            .contains("Only data can cross the plugin boundary")
    );

    let url = runtime.call("url", json!({})).unwrap();
    assert_eq!(url["encoded"], "a%20b%2F%E4%B8%AD~");
    assert_eq!(url["decoded"], "a b c");
    assert_eq!(url["plus"], "a b");
    assert_eq!(url["bad_ok"], false);
}

#[test]
fn crypto_primitives_match_known_vectors_and_unsupported_operations_error() {
    let mut runtime = runtime(
        r#"
        local function c(spec) return host.crypto(spec) end
        return {
          call = function(operation, _args)
            if operation == "hashes" then
              return {
                sha1 = c({ operation = "sha1", text = "abc" }),
                sha256 = c({ operation = "sha256", text = "abc" }),
                md5 = c({ operation = "md5", text = "abc" }),
                hmac = c({ operation = "hmac", key = "key",
                  text = "The quick brown fox jumps over the lazy dog" }),
                hmac_sha1 = c({ operation = "hmac", algorithm = "sha1", key = "Jefe",
                  text = "what do ya want for nothing?" }),
                hmac_md5 = c({ operation = "hmac", algorithm = "md5", key = "Jefe",
                  text = "what do ya want for nothing?" }),
              }
            elseif operation == "encoding" then
              return {
                base64 = c({ operation = "base64", text = "hello" }),
                decoded = c({ operation = "base64_decode", text = "aGVsbG8=" }),
                xor_hex = c({ operation = "xor", text = "aGVsbG8=", key = "key",
                  outputEncoding = "hex" }),
                xor_default = c({ operation = "xor", text = "aGVsbG8=", key = "key" }),
              }
            elseif operation == "zlib" then
              local packed = c({ operation = "zlib_deflate", text = "hello hello hello" })
              return {
                packed = packed,
                unpacked = c({ operation = "zlib_inflate", text = packed }),
                invalid = c({ operation = "zlib_inflate", text = "%%%" }),
              }
            elseif operation == "unsupported" then
              local ok, err = pcall(function() return c({ operation = "krc_decode" }) end)
              return { ok = ok, err = tostring(err) }
            end
            error("unsupported")
          end,
        }
        "#,
    );
    let hashes = runtime.call("hashes", json!({})).unwrap();
    assert_eq!(hashes["sha1"], "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(
        hashes["sha256"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(hashes["md5"], "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        hashes["hmac"],
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
    assert_eq!(
        hashes["hmac_sha1"],
        "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
    );
    assert_eq!(hashes["hmac_md5"], "750c783e6ab0b503eaa86e310a5db738");

    let encoding = runtime.call("encoding", json!({})).unwrap();
    assert_eq!(encoding["base64"], "aGVsbG8=");
    assert_eq!(encoding["decoded"], "hello");
    assert_eq!(encoding["xor_hex"], "030015070a");
    assert_eq!(encoding["xor_default"], "AwAVBwo=");

    let zlib = runtime.call("zlib", json!({})).unwrap();
    assert!(zlib["packed"].as_str().unwrap().len() > 8);
    assert_ne!(zlib["packed"], "hello hello hello");
    assert_eq!(zlib["unpacked"], "hello hello hello");
    assert_eq!(zlib["invalid"], "");

    let unsupported = runtime.call("unsupported", json!({})).unwrap();
    assert_eq!(unsupported["ok"], false);
    assert!(
        unsupported["err"]
            .as_str()
            .unwrap()
            .contains("not implemented in this build")
    );
}

#[test]
fn aes_and_rsa_helpers_support_the_net_ease_envelopes() {
    let mut runtime = runtime(
        r#"
        local function c(spec) return host.crypto(spec) end
        return {
          call = function(operation, _args)
            if operation == "aes" then
              local encrypted = c({
                operation = "aes", mode = "cbc", key = "1234567890abcdef",
                iv = "0102030405060708", text = "hello",
              })
              local decrypted = c({
                operation = "aes", mode = "cbc", key = "1234567890abcdef",
                iv = "0102030405060708", text = encrypted, decrypt = true,
              })
              local ecb = c({
                operation = "aes", mode = "ecb", key = "e82ckenh8dichen8",
                text = "x", encoding = "hex",
              })
              local invalid_ok = pcall(function()
                return c({ operation = "aes", mode = "cbc", key = "short", iv = "short", text = "x" })
              end)
              return { encrypted = encrypted, decrypted = decrypted, ecb = ecb, invalid_ok = invalid_ok }
            elseif operation == "rsa" then
              return c({
                operation = "rsa_modpow", input = "ab", inputEncoding = "utf8",
                reverse = true, modulus = "65", exponent = 3, width = 4,
              })
            end
            error("unsupported")
          end,
        }
        "#,
    );
    let aes = runtime.call("aes", json!({})).unwrap();
    assert!(aes["encrypted"].as_str().unwrap().len() > 10);
    assert_eq!(aes["decrypted"], "hello");
    assert_eq!(aes["ecb"].as_str().unwrap().len() % 32, 0);
    assert_eq!(aes["invalid_ok"], false);
    let rsa = runtime.call("rsa", json!({})).unwrap();
    assert_eq!(rsa, "005f");
}

#[test]
fn storage_permission_is_enforced_and_denied_gets_are_silent() {
    let mut manifest = base_manifest();
    manifest.permissions.storage = false;
    let source = source_with(
        manifest,
        r#"
        return {
          call = function(operation, _args)
            if operation ~= "probe" then error("unsupported") end
            local got = host.storage_get("x")
            local keys = host.storage_keys()
            local ok_set, err_set = pcall(host.storage_set, "x", 1)
            local ok_clear, err_clear = pcall(host.storage_clear)
            return {
              got_nil = (got == nil),
              keys_count = #keys,
              set_ok = ok_set,
              set_err = tostring(err_set),
              clear_ok = ok_clear,
              clear_err = tostring(err_clear),
            }
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let value = runtime.call("probe", json!({})).unwrap();
    assert_eq!(value["got_nil"], true);
    assert_eq!(value["keys_count"], 0);
    assert_eq!(value["set_ok"], false);
    assert!(
        value["set_err"]
            .as_str()
            .unwrap()
            .contains("Storage permission required")
    );
    assert_eq!(value["clear_ok"], false);
    assert!(
        value["clear_err"]
            .as_str()
            .unwrap()
            .contains("Storage permission required")
    );
}

#[test]
fn storage_in_memory_is_sorted_deletable_and_bounded() {
    let mut manifest = base_manifest();
    manifest.permissions.storage = true;
    let source = source_with(
        manifest,
        r#"
        return {
          call = function(operation, _args)
            if operation == "write" then
              host.storage_set("b", { n = 2, tags = { "x", "y" } })
              host.storage_set("a", "one")
              return host.storage_keys()
            elseif operation == "read" then
              return {
                b = host.storage_get("b"),
                a = host.storage_get("a"),
                missing = (host.storage_get("zz") == nil),
              }
            elseif operation == "delete" then
              host.storage_set("a", nil)
              return { keys = host.storage_keys(), a_missing = (host.storage_get("a") == nil) }
            elseif operation == "big" then
              local ok, err = pcall(host.storage_set, "big", string.rep("x", 1048577))
              return { ok = ok, err = tostring(err), still_missing = (host.storage_get("big") == nil) }
            elseif operation == "clear_count" then
              host.storage_clear()
              return #host.storage_keys()
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    assert_eq!(runtime.call("write", json!({})).unwrap(), json!(["a", "b"]));
    let read = runtime.call("read", json!({})).unwrap();
    assert_eq!(read["b"], json!({"n": 2, "tags": ["x", "y"]}));
    assert_eq!(read["a"], "one");
    assert_eq!(read["missing"], true);

    let deleted = runtime.call("delete", json!({})).unwrap();
    assert_eq!(deleted["keys"], json!(["b"]));
    assert_eq!(deleted["a_missing"], true);

    let big = runtime.call("big", json!({})).unwrap();
    assert_eq!(big["ok"], false);
    assert!(big["err"].as_str().unwrap().contains("Storage full"));
    assert_eq!(big["still_missing"], true);

    assert_eq!(runtime.call("clear_count", json!({})).unwrap(), 0);
}

#[test]
fn storage_persists_across_instances_in_data_dir_and_clears() {
    let dir = TempDir::new("lilt-storage");
    let data_dir: PathBuf = dir.path().join("plugin-data");
    let mut manifest = base_manifest();
    manifest.permissions.storage = true;
    let source = source_with(
        manifest,
        r#"
        return {
          call = function(operation, args)
            if operation == "set" then
              host.storage_set(args.key, args.value)
              return true
            elseif operation == "get" then
              return host.storage_get(args.key)
            elseif operation == "keys" then
              return #host.storage_keys()
            elseif operation == "clear" then
              host.storage_clear()
              return true
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    );

    {
        let mut runtime = PluginRuntime::with_data_dir(&source, data_dir.clone()).unwrap();
        runtime
            .call(
                "set",
                json!({"key": "cookie", "value": {"a": 1, "b": ["x", "y"]}}),
            )
            .unwrap();
        runtime
            .call("set", json!({"key": "other", "value": "value"}))
            .unwrap();
    }
    assert!(data_dir.join("storage.json").is_file());

    {
        let mut runtime = PluginRuntime::with_data_dir(&source, data_dir.clone()).unwrap();
        assert_eq!(
            runtime.call("get", json!({"key": "cookie"})).unwrap(),
            json!({"a": 1, "b": ["x", "y"]})
        );
        assert_eq!(
            runtime.call("get", json!({"key": "other"})).unwrap(),
            "value"
        );
        assert_eq!(runtime.call("keys", json!({})).unwrap(), 2);
        runtime.call("clear", json!({})).unwrap();
    }
    let mut runtime = PluginRuntime::with_data_dir(&source, data_dir.clone()).unwrap();
    assert_eq!(runtime.call("keys", json!({})).unwrap(), 0);
    assert_eq!(
        runtime.call("get", json!({"key": "cookie"})).unwrap(),
        Json::Null
    );
}

fn shared_storage_source() -> PluginSource {
    let mut manifest = base_manifest();
    manifest.permissions.storage = true;
    source_with(
        manifest,
        r#"
        return {
          call = function(operation, args)
            if operation == "set" then
              host.storage_set(args.key, args.value)
              return true
            elseif operation == "get" then
              return host.storage_get(args.key)
            elseif operation == "keys" then
              return host.storage_keys()
            elseif operation == "clear" then
              host.storage_clear()
              return true
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    )
}

#[test]
fn concurrent_vms_writing_different_keys_keep_every_update_without_temp_residue() {
    let dir = TempDir::new("lilt-storage-concurrent");
    let data_dir = dir.path().join("plugin-data");
    let source = shared_storage_source();
    let barrier = Arc::new(Barrier::new(3));
    let mut handles = Vec::new();
    for worker in 0..2 {
        let source = source.clone();
        let data_dir = data_dir.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            let mut runtime = PluginRuntime::with_data_dir(&source, data_dir).unwrap();
            barrier.wait();
            for round in 0..25 {
                runtime
                    .call(
                        "set",
                        json!({
                            "key": format!("worker-{worker}-{round}"),
                            "value": {"worker": worker, "round": round},
                        }),
                    )
                    .unwrap();
            }
        }));
    }
    barrier.wait();
    for handle in handles {
        handle.join().unwrap();
    }
    let persisted: Json =
        serde_json::from_slice(&fs::read(data_dir.join("storage.json")).unwrap()).unwrap();
    let object = persisted.as_object().unwrap();
    assert_eq!(object.len(), 50, "lost updates: {object:?}");
    for worker in 0..2 {
        for round in 0..25 {
            assert_eq!(
                object[&format!("worker-{worker}-{round}")],
                json!({"worker": worker, "round": round})
            );
        }
    }
    let mut entries: Vec<String> = fs::read_dir(&data_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    entries.sort();
    assert_eq!(
        entries,
        vec!["storage.json".to_string()],
        "leftover temporary files: {entries:?}"
    );
    let mut fresh = PluginRuntime::with_data_dir(&source, data_dir).unwrap();
    let keys = fresh.call("keys", json!({})).unwrap();
    assert_eq!(keys.as_array().unwrap().len(), 50);
}

#[test]
fn a_new_vm_and_existing_vms_see_the_latest_login_token_and_merge_external_writes() {
    let dir = TempDir::new("lilt-storage-token");
    let data_dir = dir.path().join("plugin-data");
    let source = shared_storage_source();
    let mut first = PluginRuntime::with_data_dir(&source, data_dir.clone()).unwrap();
    first
        .call(
            "set",
            json!({"key": "cookie", "value": "login-token-value"}),
        )
        .unwrap();
    // A newly created VM for the same directory reads the value written by the
    // first VM through the shared state / persisted file.
    let mut second = PluginRuntime::with_data_dir(&source, data_dir.clone()).unwrap();
    assert_eq!(
        second.call("get", json!({"key": "cookie"})).unwrap(),
        "login-token-value"
    );
    // A runtime created before the write also observes it, and a path spelled
    // with a non-existent `..` segment resolves to the same shared state.
    let mut third =
        PluginRuntime::with_data_dir(&source, data_dir.join("not-created").join("..")).unwrap();
    first
        .call("set", json!({"key": "token", "value": {"expires": 42}}))
        .unwrap();
    assert_eq!(
        third.call("get", json!({"key": "token"})).unwrap(),
        json!({"expires": 42})
    );
    // An external writer (another process, or a manual edit) is visible to
    // reads and keys without restarting the runtimes.
    fs::write(
        data_dir.join("storage.json"),
        br#"{"cookie":"fresh-cookie","external":true}"#,
    )
    .unwrap();
    assert_eq!(
        second.call("get", json!({"key": "cookie"})).unwrap(),
        "fresh-cookie"
    );
    assert_eq!(
        second.call("get", json!({"key": "external"})).unwrap(),
        true
    );
    assert_eq!(
        third.call("keys", json!({})).unwrap(),
        json!(["cookie", "external"])
    );
    // A write merges into the externally modified file instead of replacing it
    // with this runtime's stale snapshot.
    third
        .call("set", json!({"key": "added", "value": 1}))
        .unwrap();
    let persisted: Json =
        serde_json::from_slice(&fs::read(data_dir.join("storage.json")).unwrap()).unwrap();
    assert_eq!(persisted["cookie"], "fresh-cookie");
    assert_eq!(persisted["external"], true);
    assert_eq!(persisted["added"], 1);
}

#[test]
fn storage_without_permission_never_reads_or_writes_the_shared_file() {
    let dir = TempDir::new("lilt-storage-denied-shared");
    let data_dir = dir.path().join("plugin-data");
    fs::create_dir_all(&data_dir).unwrap();
    fs::write(data_dir.join("storage.json"), br#"{"secret":"value"}"#).unwrap();
    let mut denied = base_manifest();
    denied.permissions.storage = false;
    let source = source_with(
        denied,
        r#"
        return {
          call = function(operation, _args)
            if operation == "get" then
              return { value = host.storage_get("secret"), keys = #host.storage_keys() }
            elseif operation == "set" then
              local ok, err = pcall(host.storage_set, "secret", "changed")
              return { ok = ok, err = tostring(err) }
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::with_data_dir(&source, data_dir.clone()).unwrap();
    let read = runtime.call("get", json!({})).unwrap();
    assert_eq!(read["value"], Json::Null);
    assert_eq!(read["keys"], 0);
    let write = runtime.call("set", json!({})).unwrap();
    assert_eq!(write["ok"], false);
    assert!(
        write["err"]
            .as_str()
            .unwrap()
            .contains("Storage permission required")
    );
    assert_eq!(
        fs::read(data_dir.join("storage.json")).unwrap(),
        br#"{"secret":"value"}"#.to_vec()
    );
    assert_eq!(fs::read_dir(&data_dir).unwrap().count(), 1);
}

#[test]
fn corrupt_storage_file_is_a_storage_error_and_is_not_overwritten_by_a_write() {
    let dir = TempDir::new("lilt-storage-corrupt");
    let data_dir = dir.path().join("plugin-data");
    fs::create_dir_all(&data_dir).unwrap();
    fs::write(data_dir.join("storage.json"), b"{not json").unwrap();
    let source = shared_storage_source();
    let error = PluginRuntime::with_data_dir(&source, data_dir)
        .err()
        .expect("corrupt storage must fail construction");
    assert!(matches!(error, PluginError::Storage(_)), "{error}");
    // A runtime that loaded valid storage before an external corruption
    // reports the parse error on its next write and leaves the file bytes
    // untouched rather than overwriting them.
    let other_dir = dir.path().join("plugin-other");
    let mut runtime = PluginRuntime::with_data_dir(&source, other_dir.clone()).unwrap();
    runtime
        .call("set", json!({"key": "a", "value": 1}))
        .unwrap();
    fs::write(other_dir.join("storage.json"), b"{broken").unwrap();
    let write_error = runtime
        .call("set", json!({"key": "b", "value": 2}))
        .unwrap_err();
    assert!(
        write_error
            .to_string()
            .contains("cannot parse persisted storage"),
        "{write_error}"
    );
    assert_eq!(
        fs::read(other_dir.join("storage.json")).unwrap(),
        b"{broken".to_vec()
    );
}

#[test]
fn instruction_timeout_returns_timeout_then_rebuild_keeps_storage_and_logs() {
    let mut manifest = base_manifest();
    manifest.permissions.storage = true;
    let source = source_with(
        manifest,
        r#"
        return {
          call = function(operation, _args)
            if operation == "spin" then
              host.log("warn", "before-spin", { n = 1 })
              host.storage_set("survives", "yes")
              while true do end
            elseif operation == "ping" then
              return { pong = true, survives = host.storage_get("survives") }
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    );
    let limits = RuntimeLimits {
        max_instructions: 5000,
        wall_timeout: Duration::from_secs(5),
        ..RuntimeLimits::default()
    };
    let mut runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits,
        },
    )
    .unwrap();
    let error = runtime.call("spin", json!({})).unwrap_err();
    assert!(matches!(error, PluginError::Timeout(_)), "{error}");
    assert!(error.to_string().contains("instruction budget"), "{error}");

    let logs: Vec<LogEntry> = runtime.take_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].level, "warn");
    assert_eq!(logs[0].message, "before-spin");
    assert_eq!(logs[0].data, json!({"n": 1}));
    assert!(runtime.take_logs().is_empty());

    let value = runtime.call("ping", json!({})).unwrap();
    assert_eq!(value, json!({"pong": true, "survives": "yes"}));
}

#[test]
fn wall_clock_timeout_interrupts_host_sleep_and_rebuilds() {
    let source = source_with(
        base_manifest(),
        r#"
        return {
          call = function(operation, _args)
            if operation == "sleep" then
              host.sleep(60000)
              return "done"
            elseif operation == "ping" then
              return "pong"
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    );
    let limits = RuntimeLimits {
        max_instructions: 10_000_000,
        wall_timeout: Duration::from_millis(700),
        ..RuntimeLimits::default()
    };
    let mut runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits,
        },
    )
    .unwrap();
    let started = Instant::now();
    let error = runtime.call("sleep", json!({})).unwrap_err();
    let elapsed = started.elapsed();
    assert!(matches!(error, PluginError::Timeout(_)), "{error}");
    assert!(error.to_string().contains("wall-clock budget"), "{error}");
    assert!(
        elapsed >= Duration::from_millis(600) && elapsed < Duration::from_secs(5),
        "sleep should have been bounded by the wall budget, took {elapsed:?}"
    );
    assert_eq!(runtime.call("ping", json!({})).unwrap(), "pong");
}

#[test]
fn memory_limit_is_applied_as_a_best_effort_allocator_limit() {
    let source = source_with(
        base_manifest(),
        r#"
        return {
          call = function(operation, _args)
            if operation == "alloc" then
              local ok, err = pcall(function()
                return string.rep("x", 4 * 1024 * 1024)
              end)
              return { ok = ok, err = tostring(err) }
            elseif operation == "ping" then
              return "pong"
            end
            error("unsupported")
          end,
        }
        "#,
        &[],
        &[],
    );
    let limits = RuntimeLimits {
        memory_limit_bytes: 2 * 1024 * 1024,
        max_instructions: 20_000_000,
        ..RuntimeLimits::default()
    };
    let mut runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits,
        },
    )
    .unwrap();
    let value = runtime.call("alloc", json!({})).unwrap();
    assert_eq!(
        value["ok"], false,
        "the 4 MiB allocation should fail under a 2 MiB limit"
    );
    assert_eq!(runtime.call("ping", json!({})).unwrap(), "pong");
}

#[test]
fn data_boundary_rejects_non_data_values_and_accepts_plain_shapes() {
    let source = source_with(
        base_manifest(),
        r#"
        return {
          call = function(_operation, args)
            local kind = args.kind
            if kind == "function" then
              return function() end
            elseif kind == "nested_function" then
              return { ok = true, fn = function() end }
            elseif kind == "thread" then
              return coroutine.create(function() end)
            elseif kind == "nan" then
              return 0 / 0
            elseif kind == "inf" then
              return 1 / 0
            elseif kind == "boolean_key" then
              return { [true] = 1 }
            elseif kind == "mixed_keys" then
              return { "a", x = "b" }
            elseif kind == "holey" then
              return { [1] = "a", [3] = "c" }
            elseif kind == "deep" then
              local root = {}
              local current = root
              for _ = 1, 60 do
                current.next = {}
                current = current.next
              end
              return root
            elseif kind == "cycle" then
              local root = {}
              root.self = root
              return root
            elseif kind == "big" then
              local items = {}
              for i = 1, 5 do items[i] = i end
              return items
            elseif kind == "empty" then
              return {}
            elseif kind == "array" then
              return { 1, 2, 3 }
            elseif kind == "nil" then
              return nil
            end
            error("unknown kind")
          end,
        }
        "#,
        &[],
        &[],
    );
    let limits = RuntimeLimits {
        max_instructions: 20_000_000,
        max_table_entries: 4,
        ..RuntimeLimits::default()
    };
    let mut runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits,
        },
    )
    .unwrap();

    for (kind, needle) in [
        ("function", "Only data can cross"),
        ("nested_function", "Only data can cross"),
        ("thread", "Only data can cross"),
        ("nan", "NaN and infinity"),
        ("inf", "NaN and infinity"),
        ("boolean_key", "Invalid table key"),
        ("mixed_keys", "mixes string and integer keys"),
        ("holey", "contiguous 1..n array"),
        ("deep", "nesting exceeds"),
        ("cycle", "cyclic table"),
        ("big", "table exceeds 4 entries"),
    ] {
        let error = runtime.call("boundary", json!({"kind": kind})).unwrap_err();
        assert!(matches!(error, PluginError::Result(_)), "{kind}: {error}");
        assert!(
            error.to_string().contains(needle),
            "{kind}: expected `{needle}` in `{error}`"
        );
    }
    assert_eq!(
        runtime.call("boundary", json!({"kind": "empty"})).unwrap(),
        json!({})
    );
    assert_eq!(
        runtime.call("boundary", json!({"kind": "array"})).unwrap(),
        json!([1, 2, 3])
    );
    assert_eq!(
        runtime.call("boundary", json!({"kind": "nil"})).unwrap(),
        Json::Null
    );
}

#[test]
fn args_that_exceed_data_limits_are_rejected_before_plugin_runs() {
    let mut runtime = runtime(
        r#"
        return {
          call = function(_operation, _args)
            return "should not run"
          end,
        }
        "#,
    );
    let mut deep = json!(1);
    for _ in 0..60 {
        deep = json!([deep]);
    }
    let error = runtime.call("anything", deep).unwrap_err();
    assert!(matches!(error, PluginError::Result(_)), "{error}");
    assert!(error.to_string().contains("args:"));
    assert!(error.to_string().contains("nesting exceeds"));
}

#[test]
fn log_ring_keeps_last_256_truncates_and_take_logs_drains() {
    let source = source_with(
        base_manifest(),
        r#"
        return {
          call = function(operation, _args)
            if operation ~= "logs" then error("unsupported") end
            for i = 1, 300 do
              host.log("info", "m" .. i, { i = i })
            end
            host.log("debug", string.rep("x", 3000), nil)
            return true
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits: generous_limits(),
        },
    )
    .unwrap();
    assert_eq!(runtime.call("logs", json!({})).unwrap(), true);
    let logs = runtime.take_logs();
    assert_eq!(logs.len(), 256);
    assert_eq!(logs[0].level, "info");
    assert_eq!(logs[0].message, "m46");
    assert_eq!(logs[0].data, json!({"i": 46}));
    assert_eq!(logs[255].level, "debug");
    assert_eq!(logs[255].message.chars().count(), 2048);
    assert_eq!(logs[255].data, Json::Null);
    assert!(runtime.take_logs().is_empty());
}

#[test]
fn now_random_sleep_info_permissions_and_features_are_real() {
    let mut manifest = base_manifest();
    manifest.capabilities = vec!["Search".into(), "listen_together".into()];
    manifest.permissions.data = vec!["library".into(), "profile".into()];
    let source = source_with(
        manifest,
        r#"
        return {
          call = function(operation, _args)
            if operation ~= "probe" then error("unsupported") end
            local now = host.now()
            local random = host.random_hex(16)
            local random_default = host.random_hex()
            local ok_zero = pcall(host.random_hex, 0)
            local ok_too_big = pcall(host.random_hex, 1025)
            host.sleep(-5)
            host.sleep(1)
            local info = host.info()
            local info2 = host.plugin_info()
            local permissions = host.permissions()
            return {
              now = now,
              random = random,
              random_default = random_default,
              random_zero_ok = ok_zero,
              random_too_big_ok = ok_too_big,
              info = info,
              info2 = info2,
              permissions = permissions,
            }
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let value = runtime.call("probe", json!({})).unwrap();
    assert!(value["now"].as_i64().unwrap() > 1_600_000_000_000);
    for field in ["random", "random_default"] {
        let random = value[field].as_str().unwrap();
        assert_eq!(random.len(), 32, "{field}");
        assert!(random.chars().all(|c| c.is_ascii_hexdigit()), "{field}");
    }
    assert_eq!(value["random_zero_ok"], false);
    assert_eq!(value["random_too_big_ok"], false);

    let info = &value["info"];
    assert_eq!(info["runtime"], "native");
    assert_eq!(info["plugin"], "org.example.fixture");
    assert_eq!(info["id"], "org.example.fixture");
    assert_eq!(info["apiVersion"], 1);
    assert_eq!(info["provider"], "fixture");
    assert_eq!(info["capabilities"], json!(["Search", "listen_together"]));
    assert_eq!(
        info["normalizedCapabilities"],
        json!(["search", "listentogether"])
    );
    assert_eq!(info["permissions"]["storage"], false);
    let features = info["features"].as_array().unwrap();
    let mut expected_features = vec![
        "crypto",
        "resources",
        "sleep",
        "json",
        "url",
        "cookie",
        "storage",
    ];
    if cfg!(any(windows, target_os = "android", target_os = "linux")) {
        expected_features.push("http");
    }
    for expected in expected_features {
        assert!(
            features.iter().any(|feature| feature == expected),
            "missing feature {expected}"
        );
    }
    let mut forbidden_features = vec!["socket", "websocket", "filesystem", "player", "timer"];
    if !cfg!(any(windows, target_os = "android", target_os = "linux")) {
        forbidden_features.push("http");
    }
    for forbidden in forbidden_features {
        assert!(
            !features.iter().any(|feature| feature == forbidden),
            "must not claim {forbidden}"
        );
    }
    assert_eq!(value["info2"], value["info"]);

    let permissions = &value["permissions"];
    assert_eq!(permissions["declared"], json!(["library", "profile"]));
    // A Lua empty table crosses the boundary as an empty map, as Lazer v1
    // documents; ipairs on it still yields zero entries.
    assert_eq!(permissions["granted"], json!({}));

    // `features` is a build capability list (not a grant list): storage is
    // listed even when the plugin has not declared storage permission.
    let mut storage_manifest = base_manifest();
    storage_manifest.permissions.storage = true;
    let source = source_with(
        storage_manifest,
        r#"
        return {
          call = function(_operation, _args)
            local info = host.info()
            return {
              features = info.features,
              declared_storage = info.permissions.storage,
              get_keys = #host.storage_keys(),
            }
          end,
        }
        "#,
        &[],
        &[],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let info = runtime.call("info", json!({})).unwrap();
    assert_eq!(info["declared_storage"], true);
    assert!(
        info["features"]
            .as_array()
            .unwrap()
            .iter()
            .any(|feature| feature == "storage")
    );
    assert_eq!(info["get_keys"], 0);
}

#[test]
fn resources_are_read_only_sorted_and_never_traverse_paths() {
    let source = source_with(
        base_manifest(),
        r#"
        return {
          call = function(operation, _args)
            if operation ~= "probe" then error("unsupported") end
            return {
              keys = host.resource_keys(),
              json = host.resource("data/keys.json"),
              alias = host.read_resource("data/keys.json"),
              html = host.resource("frontend/index.html"),
              missing_nil = (host.resource("missing.txt") == nil),
              traversal_nil = (host.resource("../../secret.txt") == nil),
              lua_resource_nil = (host.resource("lib/util.lua") == nil),
            }
          end,
        }
        "#,
        &[("lib.util", "return { x = 1 }\n")],
        &[
            ("frontend/index.html", "<p>hi</p>\n"),
            ("data/keys.json", "{\"k\":1}\n"),
        ],
    );
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let value = runtime.call("probe", json!({})).unwrap();
    assert_eq!(
        value["keys"],
        json!(["data/keys.json", "frontend/index.html"])
    );
    assert_eq!(value["json"], "{\"k\":1}\n");
    assert_eq!(value["alias"], "{\"k\":1}\n");
    assert_eq!(value["html"], "<p>hi</p>\n");
    assert_eq!(value["missing_nil"], true);
    assert_eq!(value["traversal_nil"], true);
    assert_eq!(value["lua_resource_nil"], true);
}

#[test]
fn cookie_helpers_compact_field_and_merge_basic_set_cookie_strings() {
    let mut runtime = runtime(
        r#"
        return {
          call = function(operation, _args)
            if operation ~= "probe" then error("unsupported") end
            local compact = host.cookie_compact("a=1; Path=/; HttpOnly\nb=x=y; Secure; SameSite=Lax")
            local merged = host.cookie_merge("a=1; c=3", "a=2; Path=/\nd=4")
            return {
              compact = compact,
              field_b = host.cookie_field(compact, "b"),
              field_missing_nil = (host.cookie_field(compact, "nope") == nil),
              merged = merged,
            }
          end,
        }
        "#,
    );
    let value = runtime.call("probe", json!({})).unwrap();
    assert_eq!(value["compact"], "a=1; b=x=y");
    assert_eq!(value["field_b"], "x=y");
    assert_eq!(value["field_missing_nil"], true);
    assert_eq!(value["merged"], "a=2; c=3; d=4");
}

#[test]
fn console_evaluates_lua_and_restores_print() {
    let mut runtime =
        runtime("return { call = function(_operation, _args) return print == nil end }\n");
    assert_eq!(
        runtime.eval_console("print('hello', 2)").unwrap(),
        "hello\t2"
    );
    assert_eq!(
        runtime.eval_console("return { a = 1 }").unwrap(),
        "{\"a\":1}"
    );
    assert_eq!(runtime.eval_console("return 1 + 2").unwrap(), "3");
    assert_eq!(
        runtime.eval_console("print('a') return 'b'").unwrap(),
        "a\nb"
    );
    // Console print does not stay installed for plugin calls.
    assert_eq!(runtime.call("ping", json!({})).unwrap(), json!(true));
}

#[test]
fn console_timeout_drops_the_vm_and_next_use_recovers() {
    let limits = RuntimeLimits {
        max_instructions: 5000,
        wall_timeout: Duration::from_secs(5),
        ..RuntimeLimits::default()
    };
    let mut runtime = runtime_from(
        "return { call = function(_operation, _args) return 'alive' end }\n",
        limits,
    );
    let error = runtime.eval_console("while true do end").unwrap_err();
    assert!(matches!(error, PluginError::Timeout(_)), "{error}");
    assert_eq!(runtime.call("ping", json!({})).unwrap(), json!("alive"));
}

fn http_test_source(plugin_id: &str) -> PluginSource {
    let mut manifest = base_manifest();
    manifest.id = plugin_id.to_owned();
    manifest.permissions.network = vec!["example.com".into()];
    source_with(
        manifest,
        r#"
        return {
          call = function(operation, args)
            if operation ~= "http" then error("unsupported") end
            local response = host.http({ url = args.url })
            return { status = response.status, body = response.body }
          end,
        }
        "#,
        &[],
        &[],
    )
}

#[test]
fn host_http_rate_limit_rejection_is_explicit_and_counted_without_network() {
    let plugin_id = "org.example.fixture.host-rate-limit";
    let limiter = rate_limit::install_for_tests(
        plugin_id,
        RateLimitConfig {
            max_concurrent: 1,
            burst: 1.0,
            refill_per_second: 100.0,
            max_wait: Duration::from_millis(40),
        },
    );
    let source = http_test_source(plugin_id);
    let mut runtime = PluginRuntime::new(&source).unwrap();
    let held = limiter.acquire_until(None).expect("hold the only slot");
    let started = Instant::now();
    let error = runtime
        .call("http", json!({"url": "https://example.com/"}))
        .unwrap_err();
    assert!(
        matches!(error, PluginError::Network(_)),
        "expected a network-class rejection, got {error:?}"
    );
    assert!(
        error.to_string().contains("plugin request rate limited"),
        "{error}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    let metrics = rate_limit::plugin_rate_limit_metrics(plugin_id).expect("metrics");
    // One request for the permit held by the test, one for the rejected call.
    assert_eq!(metrics.total_requests, 2);
    assert_eq!(metrics.rate_limit_waits, 1);
    assert_eq!(metrics.rate_limit_rejections, 1);
    assert_eq!(metrics.upstream_429_responses, 0);
    drop(held);
    thread::sleep(Duration::from_millis(30));
    // The transport policy rejects this URL before any network access; the
    // permit must still be released after that failed request.
    let refused = runtime
        .call("http", json!({"url": "https://not-allowed.invalid/"}))
        .unwrap_err();
    assert!(
        refused.to_string().contains("Network permission denied"),
        "{refused}"
    );
    let metrics = rate_limit::plugin_rate_limit_metrics(plugin_id).expect("metrics");
    assert_eq!(metrics.total_requests, 3);
    assert_eq!(metrics.rate_limit_rejections, 1);
    let permit = limiter
        .acquire_until(Some(Instant::now() + Duration::from_millis(200)))
        .expect("permit released after the failed request");
    drop(permit);
    rate_limit::remove_for_tests(plugin_id);
}

#[test]
fn host_http_rate_limit_wait_never_outlives_the_call_wall_budget() {
    let plugin_id = "org.example.fixture.host-rate-limit-budget";
    let limiter = rate_limit::install_for_tests(
        plugin_id,
        RateLimitConfig {
            max_concurrent: 1,
            burst: 1.0,
            refill_per_second: 0.1,
            max_wait: Duration::from_secs(30),
        },
    );
    let _held = limiter.acquire_until(None).expect("hold the only slot");
    let source = http_test_source(plugin_id);
    let mut runtime = PluginRuntime::with_options(
        &source,
        RuntimeOptions {
            data_dir: None,
            limits: RuntimeLimits {
                wall_timeout: Duration::from_millis(150),
                max_instructions: 20_000_000,
                ..RuntimeLimits::default()
            },
        },
    )
    .unwrap();
    let started = Instant::now();
    let error = runtime
        .call("http", json!({"url": "https://example.com/"}))
        .unwrap_err();
    assert!(
        matches!(error, PluginError::Timeout(_)),
        "expected the wall budget to win over the limiter wait, got {error:?}"
    );
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(100) && elapsed < Duration::from_secs(5),
        "wall budget was not respected: {elapsed:?}"
    );
    let metrics = rate_limit::plugin_rate_limit_metrics(plugin_id).expect("metrics");
    // One request for the permit held by the test, one for the rejected call.
    assert_eq!(metrics.total_requests, 2);
    assert_eq!(metrics.rate_limit_waits, 1);
    assert_eq!(metrics.rate_limit_rejections, 1);
    rate_limit::remove_for_tests(plugin_id);
}

#[test]
fn download_media_rate_limit_rejection_is_counted_without_network() {
    let plugin_id = "org.example.fixture.media-rate-limit";
    let limiter = rate_limit::install_for_tests(
        plugin_id,
        RateLimitConfig {
            max_concurrent: 1,
            burst: 1.0,
            refill_per_second: 0.001,
            max_wait: Duration::from_millis(40),
        },
    );
    let source = http_test_source(plugin_id);
    let runtime = PluginRuntime::new(&source).unwrap();
    let held = limiter.acquire_until(None).expect("hold the only slot");
    let error = runtime
        .download_media("https://example.com/media", BTreeMap::new(), 1024)
        .unwrap_err();
    assert!(matches!(error, PluginError::Network(_)), "{error:?}");
    assert!(
        error.to_string().contains("plugin request rate limited"),
        "{error}"
    );
    let metrics = rate_limit::plugin_rate_limit_metrics(plugin_id).expect("metrics");
    // One request for the permit held by the test, one for the rejected call.
    assert_eq!(metrics.total_requests, 2);
    assert_eq!(metrics.rate_limit_waits, 1);
    assert_eq!(metrics.rate_limit_rejections, 1);
    assert_eq!(metrics.upstream_429_responses, 0);
    drop(held);
    rate_limit::remove_for_tests(plugin_id);
}

#[test]
fn download_media_stream_for_plugin_rate_limit_rejection_is_counted_without_network() {
    let plugin_id = "org.example.fixture.stream-rate-limit";
    let limiter = rate_limit::install_for_tests(
        plugin_id,
        RateLimitConfig {
            max_concurrent: 1,
            burst: 1.0,
            refill_per_second: 0.001,
            max_wait: Duration::from_millis(40),
        },
    );
    let mut permissions = base_manifest().permissions;
    permissions.network = vec!["example.com".into()];
    let held = limiter.acquire_until(None).expect("hold the only slot");
    let error = crate::download_media_stream_for_plugin(
        plugin_id,
        &permissions,
        "https://example.com/media",
        BTreeMap::new(),
        1024,
        |_status, _headers| Ok(()),
        |_chunk| Ok(()),
    )
    .unwrap_err();
    assert!(matches!(error, PluginError::Network(_)), "{error:?}");
    assert!(
        error.to_string().contains("plugin request rate limited"),
        "{error}"
    );
    let metrics = rate_limit::plugin_rate_limit_metrics(plugin_id).expect("metrics");
    // One request for the permit held by the test, one for the rejected call.
    assert_eq!(metrics.total_requests, 2);
    assert_eq!(metrics.rate_limit_waits, 1);
    assert_eq!(metrics.rate_limit_rejections, 1);
    assert_eq!(metrics.upstream_429_responses, 0);
    drop(held);
    rate_limit::remove_for_tests(plugin_id);
}
