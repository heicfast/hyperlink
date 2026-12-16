//! btleplug-backed BLE central (ADR-0003; Spec: PROTO-0001).
//!
//! Verified against btleplug 0.13.6 (async trait API). Compile-tested on
//! all supported platforms; runtime behaviour needs hardware rigs
//! (docs/qa/HARDWARE_TEST_PLAN.md) — no runtime claims are made yet.

use std::collections::BTreeSet;

use btleplug::api::{Central as _, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use uuid::Uuid;

use hl_protocol::{COMMAND_NOTIFY_CHAR, COMMAND_SERVICE, COMMAND_WRITE_CHAR};

use crate::{Advertisement, Link, NotificationRx, Transport, TransportError};

/// BLE central over the first available adapter.
pub struct BleCentral {
    adapter: Adapter,
}

impl BleCentral {
    /// Open the first system adapter.
    ///
    /// # Errors
    /// [`TransportError::AdapterUnavailable`] when no adapter exists;
    /// [`TransportError::Backend`] on driver failures.
    pub async fn open() -> Result<Self, TransportError> {
        let manager = Manager::new().await.map_err(map_err)?;
        let adapter = manager
            .adapters()
            .await
            .map_err(map_err)?
            .into_iter()
            .next()
            .ok_or(TransportError::AdapterUnavailable)?;
        Ok(Self { adapter })
    }
}

#[async_trait::async_trait]
impl Transport for BleCentral {
    async fn start_scan(&mut self) -> Result<(), TransportError> {
        // Filter by the KeyLinker command service (Spec: PROTO-0001).
        self.adapter
            .start_scan(ScanFilter {
                services: vec![Uuid::from(COMMAND_SERVICE)],
            })
            .await
            .map_err(map_err)
    }

    async fn stop_scan(&mut self) -> Result<(), TransportError> {
        self.adapter.stop_scan().await.map_err(map_err)
    }

    async fn discovered(&mut self) -> Result<Vec<Advertisement>, TransportError> {
        let mut out = Vec::new();
        for p in self.adapter.peripherals().await.map_err(map_err)? {
            // Best-effort enrichment: pre-connection properties and RSSI
            // may be unavailable; never fail the snapshot for that.
            let name = p
                .properties()
                .await
                .ok()
                .flatten()
                .and_then(|props| props.local_name);
            let rssi = p.read_rssi().await.ok().and_then(|r| i8::try_from(r).ok());
            let has_command_service = p.services().contains(&service(&COMMAND_SERVICE));
            out.push(Advertisement {
                id: p.id().to_string(),
                name,
                rssi,
                has_command_service,
            });
        }
        Ok(out)
    }

    async fn connect(&mut self, id: &str) -> Result<Box<dyn Link>, TransportError> {
        let peripheral = self
            .adapter
            .peripherals()
            .await
            .map_err(map_err)?
            .into_iter()
            .find(|p| p.id().to_string() == id)
            .ok_or_else(|| TransportError::Backend(format!("unknown device {id}")))?;
        peripheral.connect().await.map_err(map_err)?;
        peripheral.discover_services().await.map_err(map_err)?;
        let chars = peripheral.characteristics();
        let write_char = find_char(&chars, &COMMAND_WRITE_CHAR)?;
        let notify_char = find_char(&chars, &COMMAND_NOTIFY_CHAR)?;
        Ok(Box::new(BleLink {
            peripheral,
            write_char,
            notify_char,
        }))
    }
}

/// A connected BLE link to one device.
pub struct BleLink {
    peripheral: Peripheral,
    write_char: btleplug::api::Characteristic,
    notify_char: btleplug::api::Characteristic,
}

#[async_trait::async_trait]
impl Link for BleLink {
    async fn write_command(&self, bytes: &[u8]) -> Result<(), TransportError> {
        // Normal command writes use the default (with-response) write
        // type; only OTA data uses write-without-response (Spec:
        // PROTO-0001, evidence EV-B-05).
        self.peripheral
            .write(&self.write_char, bytes, WriteType::WithResponse)
            .await
            .map_err(map_err)
    }

    async fn subscribe_notifications(&mut self) -> Result<NotificationRx, TransportError> {
        self.peripheral
            .subscribe(&self.notify_char)
            .await
            .map_err(map_err)?;
        let stream = self.peripheral.notifications().await.map_err(map_err)?;
        let notify_uuid = self.notify_char.uuid;
        let (tx, rx) = tokio::sync::mpsc::channel::<Vec<u8>>(128);
        tokio::spawn(async move {
            let mut stream = stream;
            while let Some(ev) = stream.next().await {
                if ev.uuid == notify_uuid {
                    // Drop on overflow: high-rate button traffic must
                    // never stall the device side (Spec: PROTO-0005).
                    if tx.send(ev.value).await.is_err() {
                        break; // receiver dropped
                    }
                }
            }
        });
        Ok(rx)
    }

    async fn is_connected(&self) -> bool {
        self.peripheral.is_connected().await.unwrap_or(false)
    }
}

fn service(u: &Uuid) -> btleplug::api::Service {
    btleplug::api::Service {
        uuid: *u,
        primary: true,
        characteristics: BTreeSet::new(),
    }
}

fn find_char(
    chars: &BTreeSet<btleplug::api::Characteristic>,
    want: &Uuid,
) -> Result<btleplug::api::Characteristic, TransportError> {
    chars
        .iter()
        .find(|c| c.uuid == *want)
        .cloned()
        .ok_or(TransportError::EntityNotFound(*want))
}

fn map_err(e: btleplug::Error) -> TransportError {
    TransportError::Backend(e.to_string())
}
