//! The speaker as a BlueZ `org.bluez.Device1` object on the D-Bus system bus.
//!
//! The device must already be paired and trusted (`bluetoothctl`); this only
//! connects and disconnects it.

use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use tokio::time::timeout;
use zbus::{Connection, proxy, proxy::CacheProperties};

/// A page to a switched-off speaker fails after about 5 s; anything much
/// longer means bluetoothd is stuck.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const CALL_TIMEOUT: Duration = Duration::from_secs(5);

#[proxy(interface = "org.bluez.Device1", default_service = "org.bluez")]
trait Device1 {
    fn connect(&self) -> zbus::Result<()>;
    fn disconnect(&self) -> zbus::Result<()>;
    #[zbus(property)]
    fn connected(&self) -> zbus::Result<bool>;
}

#[derive(Clone)]
pub struct Speaker {
    device: Device1Proxy<'static>,
}

impl Speaker {
    /// `address` is `AA:BB:CC:DD:EE:FF`. Succeeds even if bluetoothd is not
    /// running or the device is unknown; the calls below fail instead.
    pub async fn new(address: &str) -> Result<Self> {
        let bus = Connection::system().await.context("cannot reach the D-Bus system bus")?;
        // The Pi has one adapter, hci0.
        let path = format!("/org/bluez/hci0/dev_{}", address.replace(':', "_"));
        let device = Device1Proxy::builder(&bus)
            .path(path)
            // Ask bluetoothd every time: no cache to go stale when it restarts.
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        Ok(Self { device })
    }

    /// Returns when the link is up or the attempt failed. Success does not
    /// mean audio can flow yet; the PipeWire sink is the proof (decision D8).
    pub async fn connect(&self) -> Result<()> {
        match timeout(CONNECT_TIMEOUT, self.device.connect()).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) if is_benign(&e) => Ok(()),
            Ok(Err(e)) => Err(plain(e)),
            Err(_) => bail!("no answer from bluetoothd within {} s", CONNECT_TIMEOUT.as_secs()),
        }
    }

    pub async fn disconnect(&self) -> Result<()> {
        match timeout(CALL_TIMEOUT, self.device.disconnect()).await {
            Ok(result) => result.map_err(plain),
            Err(_) => bail!("no answer from bluetoothd"),
        }
    }

    pub async fn connected(&self) -> Result<bool> {
        match timeout(CALL_TIMEOUT, self.device.connected()).await {
            Ok(result) => result.map_err(plain),
            Err(_) => bail!("no answer from bluetoothd"),
        }
    }
}

/// zbus errors repeat their message in `source()`, which anyhow's `{:#}` would
/// print twice; keep one trimmed line.
fn plain(error: zbus::Error) -> anyhow::Error {
    anyhow!("{}", error.to_string().trim())
}

/// `Connect()` errors that mean "already there or on its way".
fn is_benign(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, _, _) => {
            matches!(name.as_str(), "org.bluez.Error.InProgress" | "org.bluez.Error.AlreadyConnected")
        }
        _ => false,
    }
}
