//! Step 2/3 probe: proves the cross-compiled binary runs on the Pi and that the
//! D-Bus and WebSocket crates work there. Replaced by the daemon in step 4.
//!
//!   ritititi                      list BlueZ objects on the system bus
//!   ritititi ws://127.0.0.1:9091  print Soloist WebSocket events until closed

use anyhow::{Context, Result};
use futures_util::StreamExt;
use zbus::{Connection, fdo::ObjectManagerProxy};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    match std::env::args().nth(1) {
        Some(url) => print_ws_events(&url).await,
        None => list_bluez_objects().await,
    }
}

async fn list_bluez_objects() -> Result<()> {
    let conn = Connection::system()
        .await
        .context("cannot reach the D-Bus system bus")?;
    let manager = ObjectManagerProxy::builder(&conn)
        .destination("org.bluez")
        .path("/")
        .build()
        .await?;
    let objects = manager
        .get_managed_objects()
        .await
        .context("org.bluez did not answer (is bluetoothd running?)")?;
    for (path, interfaces) in objects {
        println!("{path}");
        for name in interfaces.keys() {
            println!("  {name}");
        }
    }
    Ok(())
}

async fn print_ws_events(url: &str) -> Result<()> {
    let (mut ws, _) = tokio_tungstenite::connect_async(url)
        .await
        .with_context(|| format!("cannot connect to {url}"))?;
    while let Some(message) = ws.next().await {
        println!("{}", message?);
    }
    Ok(())
}
