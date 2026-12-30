use jarvis_plugin_sdk::process::rpc::{Peer, PROTOCOL};
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};

#[tokio::test]
async fn standalone_plugin_accepts_the_station_protocol_and_returns_a_snapshot() {
    let dir = std::env::temp_dir().join(format!("spotify-rpc-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("scripts/control.sh"), "").unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_jarvis-spotify"))
        .current_dir(&dir)
        .env_clear()
        .env("SOLOIST_DIR", &dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn().unwrap();
    let peer = Peer::open(
        child.stdout.take().unwrap(),
        child.stdin.take().unwrap(),
        Box::new(|_, _, _| Box::pin(async { Ok(Value::Null) })),
    );
    let limit = Duration::from_secs(5);
    let init = peer.call("init", json!({"api": PROTOCOL, "id": "spotify", "settings": {}}), limit)
        .await.unwrap();
    assert_eq!(init["api"], PROTOCOL);
    let result = peer.call("music", json!({"op":"snapshot", "args": null}), limit).await.unwrap();
    assert_eq!(result["value"]["source"], "spotify");
    assert_eq!(result["state"]["playing"], false);
    peer.call("shutdown", Value::Null, limit).await.unwrap();
    peer.close();
    tokio::time::timeout(limit, child.wait()).await.unwrap().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
