use jarvis_plugin_sdk::process::rpc::{PROTOCOL, Peer};
use jarvis_spotify::{Soloist, Spotify};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::sync::OnceCell;

fn start(peer: Peer) -> Result<Arc<Spotify>, String> {
    let soloist = Soloist::find(std::env::var("SOLOIST_DIR").ok().as_deref())
        .ok_or("Soloist не найден на колонке: установите его в разделе Spotify")?;
    let plugin = Spotify::new(Arc::new(soloist), Arc::new(move |method, params| {
        let peer = peer.clone();
        Box::pin(async move { peer.call(&method, params, Duration::from_secs(20)).await })
    }));
    plugin.watch();
    Ok(plugin)
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let plugin = Arc::new(OnceCell::<Arc<Spotify>>::new());
    let endpoint = Peer::open(
        tokio::io::stdin(),
        tokio::io::stdout(),
        Box::new(move |peer, method, params| {
            let plugin = plugin.clone();
            Box::pin(async move {
                if method == "init" {
                    if params["api"] != PROTOCOL || params["id"] != "spotify" {
                        return Err("Несовместимый API или идентификатор Spotify".into());
                    }
                    plugin.get_or_try_init(|| async { start(peer) }).await?;
                    return Ok(json!({"api": PROTOCOL}));
                }
                let spotify = plugin.get().ok_or("Spotify ещё не запущен")?;
                match method.as_str() {
                    "music" => spotify.music(params).await,
                    "volume" => Ok(true.into()),
                    "shutdown" => {
                        spotify.stop();
                        Ok(Value::Null)
                    }
                    _ => Err(format!("Spotify не поддерживает метод {method}")),
                }
            })
        }),
    );
    endpoint.closed().await;
}
