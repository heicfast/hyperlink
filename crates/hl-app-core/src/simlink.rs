//! The simulator behind the [`Link`] trait.
//!
//! Used by the desktop app's demo mode and by the session tests: the
//! deterministic `hl-sim` device speaks the real wire codec, so the
//! actor exercises the exact byte path a real device would.

use std::sync::{Arc, Mutex};

use hl_protocol::frame::Frame;
use hl_protocol::seq::SeqState;
use hl_protocol::wire::encode_wire;
use hl_sim::{DeviceSim, SimAction};
use hl_transport::{Link, TransportError};

/// Button-data command (device→app async frames; Spec: PROTO-0004).
const BUTTON_DATA_CMD: u8 = 0x1F;

/// Shared simulator link.
///
/// `clone_link` hands the same underlying device to another owner (the
/// tests use it to inject async traffic while the actor owns a handle).
#[derive(Clone)]
pub struct SimLink {
    inner: Arc<Inner>,
}

/// The notification sink stored behind the link.
type Sink = Mutex<Option<Box<dyn Fn(Vec<u8>) + Send>>>;

struct Inner {
    sim: Mutex<DeviceSim>,
    sink: Sink,
    /// Sequence source for injected async frames (never correlates with
    /// request replies: those match cmd 0x19 + seq).
    inject_seq: Mutex<SeqState>,
}

impl SimLink {
    /// A link to a fresh simulator device.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                sim: Mutex::new(DeviceSim::new()),
                sink: Mutex::new(None),
                inject_seq: Mutex::new(SeqState::new()),
            }),
        }
    }

    /// Another handle to the same simulated device.
    #[must_use]
    pub fn clone_link(&self) -> Self {
        self.clone()
    }

    /// Demo mode: inject an async button-state notification.
    ///
    /// The frame is *sim-shaped*: a valid 20-byte plain-form frame with
    /// cmd 0x1F and the evidenced `0x5C` discriminator at payload byte 2
    /// (EV-C-07); the remaining payload layout is our demo placeholder —
    /// the real 0x1F payload semantics stay unverified (UNKNOWNS U-6) and
    /// no parity row claims otherwise.
    ///
    /// # Errors
    /// Returns [`TransportError::Backend`] on internal lock poisoning.
    pub fn inject_button_state(&self, buttons: u16) -> Result<(), TransportError> {
        let mut payload = [0u8; 15];
        payload[0] = (buttons & 0xFF) as u8;
        payload[1] = ((buttons >> 8) & 0xFF) as u8;
        payload[2] = 0x5C;
        let seq = {
            let mut s = self
                .inner
                .inject_seq
                .lock()
                .map_err(|_| TransportError::Backend("poisoned".into()))?;
            s.next_seq()
        };
        let frame = Frame::new(BUTTON_DATA_CMD, seq, 0x11, &payload);
        let wire =
            encode_wire(&frame.to_bytes()).map_err(|e| TransportError::Backend(e.to_string()))?;
        self.deliver(&wire)
    }

    fn deliver(&self, wire: &[u8]) -> Result<(), TransportError> {
        let sink = self
            .inner
            .sink
            .lock()
            .map_err(|_| TransportError::Backend("poisoned".into()))?;
        if let Some(sink) = sink.as_ref() {
            sink(wire.to_vec());
        }
        Ok(())
    }
}

impl Default for SimLink {
    fn default() -> Self {
        Self::new()
    }
}

impl Link for SimLink {
    fn write_command(&self, bytes: &[u8]) -> Result<(), TransportError> {
        let action = {
            let mut sim = self
                .inner
                .sim
                .lock()
                .map_err(|_| TransportError::Backend("poisoned".into()))?;
            sim.feed_wire(bytes)
        };
        if let SimAction::Replied(wire) = action {
            self.deliver(&wire)?;
        }
        Ok(())
    }

    fn subscribe_notifications(
        &mut self,
        sink: Box<dyn Fn(Vec<u8>) + Send>,
    ) -> Result<(), TransportError> {
        *self
            .inner
            .sink
            .lock()
            .map_err(|_| TransportError::Backend("poisoned".into()))? = Some(sink);
        Ok(())
    }

    fn is_connected(&self) -> bool {
        true
    }
}
