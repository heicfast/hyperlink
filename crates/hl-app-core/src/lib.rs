//! Application core: the typed async surface consumed by the Tauri layer.
//!
//! v1 scope: a session running against the deterministic device
//! simulator (`hl-sim`), exposing connect/ping/settings over channels.
//! The real BLE transport arrives with the connectivity milestone; this
//! crate is the only hardware-facing API the UI will ever see.

use std::sync::Arc;

// Re-exported so the Tauri layer depends on this crate only (project
// §6.2: app-core is the single API surface above the protocol).
pub use hl_protocol::command::{Command, OpCommand};
use hl_protocol::frame::Frame;
use hl_protocol::reassemble::{FeedOutcome, ReplyAssembler};
use hl_protocol::response::Reply;
use hl_protocol::seq::SeqState;
use hl_protocol::wire::{decode_wire, encode_wire};
use hl_sim::DeviceSim;
use tokio::sync::Mutex;

pub mod editor;
pub mod session;
pub mod simlink;

pub use session::{Direction, FrameLogEntry, Session, SessionOptions};
pub use simlink::SimLink;

/// Events surfaced to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// A frame exchange completed (request and reply both decoded).
    FrameExchange {
        /// Command id byte of the request.
        cmd: u8,
        /// Correlation byte (frame byte 2 of the request; the plain `K()`
        /// seq for simple commands, the packed byte for extended ones).
        seq: u8,
        /// Whether the device replied.
        replied: bool,
        /// Typed reply facts parsed from the response payload
        /// (dispatched on the request's command byte; Spec PROTO-0004).
        reply: hl_protocol::response::Reply,
    },
    /// A stored setting changed on the device.
    SettingChanged {
        /// Command id of the settings write.
        cmd: u8,
        /// Last written value.
        value: u8,
    },
}

/// Errors surfaced to the UI.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// The device did not answer within the request timeout; the
    /// session stays usable.
    #[error("device did not answer within {0:?}")]
    Timeout(std::time::Duration),
    /// The transport/link failed; the session is likely dead.
    #[error("link error: {0}")]
    Link(#[from] hl_transport::TransportError),
    /// The link went away mid-exchange.
    #[error("link lost")]
    LinkLost,
    /// Underlying protocol failure (codec, malformed frames).
    #[error("protocol: {0}")]
    Protocol(String),
    /// The session actor is gone (all handles dropped or task failed).
    #[error("session stopped")]
    Stopped,
}

/// A simulated session: app-side codec state + the device simulator.
pub struct SimSession {
    sim: Arc<Mutex<DeviceSim>>,
    seq: Mutex<SeqState>,
    nonce: std::sync::atomic::AtomicU8,
}

impl Default for SimSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SimSession {
    /// New session with a fresh simulator.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sim: Arc::new(Mutex::new(DeviceSim::new())),
            seq: Mutex::new(SeqState::new()),
            nonce: std::sync::atomic::AtomicU8::new(0x42),
        }
    }

    fn next_nonce(&self) -> u8 {
        // try_update on AtomicU8 with a total function never fails; the
        // closure's infallibility is expressed by the Option it returns.
        self.nonce
            .try_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |n| Some(n.wrapping_add(1)),
            )
            .unwrap_or(0x42)
    }

    /// Run one command round-trip; returns the exchange summary.
    ///
    /// # Errors
    /// [`CoreError::NoReply`] when the simulator stays silent
    /// (mirroring the app's 2 s timeout without the wall clock).
    pub async fn run(&self, cmd: Command) -> Result<SessionEvent, CoreError> {
        let seq = {
            let mut s = self.seq.lock().await;
            s.next_seq()
        };
        // Rebuild with our seq: the Command API owns its SeqState, so we
        // drive a parallel one here.
        let frame = {
            let mut owned = SeqState::new();
            let f = cmd.build(&mut owned, self.next_nonce());
            let mut bytes = f.to_bytes();
            if Frame::reseq(&mut bytes, seq).is_none() {
                return Err(CoreError::Protocol(
                    "serialized frame shorter than 5 bytes".into(),
                ));
            }
            Frame::parse(&bytes).map_err(|e| CoreError::Protocol(e.to_string()))?
        };
        let wire =
            encode_wire(&frame.to_bytes()).map_err(|e| CoreError::Protocol(e.to_string()))?;
        let action = self.sim.lock().await.feed_wire(&wire);
        match action {
            hl_sim::SimAction::Replied(wires) => {
                // Accumulate the reply frames through the same assembler
                // rules the session actor uses (reference `b1.j`/`b1.o`).
                let mut assembler = ReplyAssembler::new();
                let mut completed: Option<Vec<u8>> = None;
                for w in &wires {
                    let plain = decode_wire(w).map_err(|e| CoreError::Protocol(e.to_string()))?;
                    let parsed =
                        Frame::parse(&plain).map_err(|e| CoreError::Protocol(e.to_string()))?;
                    if parsed.cmd == u8::from(hl_protocol::CommandId::Response)
                        && parsed.seq == frame.seq
                    {
                        match assembler.feed(frame.cmd, &parsed.payload) {
                            FeedOutcome::Dropped | FeedOutcome::Pending => {}
                            FeedOutcome::Complete(done) => {
                                completed = Some(done);
                                break;
                            }
                        }
                    }
                }
                // For op writes the authoritative value is what the
                // device actually stored, not what we asked for.
                if let Command::EditorOp { param, .. } = &cmd {
                    let stored = self.sim.lock().await.state().settings.get(param).copied();
                    if let Some(value) = stored {
                        return Ok(SessionEvent::SettingChanged {
                            cmd: frame.cmd,
                            value,
                        });
                    }
                }
                let reply = match completed {
                    Some(cache) => Reply::parse_assembled(frame.cmd, &cache)
                        .map_err(|e| CoreError::Protocol(e.to_string()))?,
                    None => Reply::parse(frame.cmd, &[])
                        .map_err(|e| CoreError::Protocol(e.to_string()))?,
                };
                Ok(SessionEvent::FrameExchange {
                    cmd: frame.cmd,
                    seq: frame.seq,
                    replied: true,
                    reply,
                })
            }
            hl_sim::SimAction::Dropped => Err(CoreError::Protocol("frame dropped".into())),
            hl_sim::SimAction::Silent => Ok(SessionEvent::FrameExchange {
                cmd: frame.cmd,
                seq: frame.seq,
                replied: false,
                reply: hl_protocol::response::Reply::Generic {
                    request_cmd: frame.cmd,
                },
            }),
        }
    }

    /// Current device settings snapshot (op param → value).
    pub async fn settings(&self) -> Vec<(u8, u8)> {
        let sim = self.sim.lock().await;
        let mut out: Vec<(u8, u8)> = sim.state().settings.clone().into_iter().collect();
        out.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn ping_round_trip() {
        let s = SimSession::new();
        let ev = s.run(Command::Ping).await.expect("ping answered");
        assert!(
            matches!(
                ev,
                SessionEvent::FrameExchange {
                    cmd: 0x91,
                    seq: 1,
                    replied: true,
                    ..
                }
            ),
            "unexpected {ev:?}"
        );
    }

    #[tokio::test]
    async fn editor_op_write_flows_through() {
        let s = SimSession::new();
        let ev = s
            .run(Command::EditorOp { param: 3, mode: 4 })
            .await
            .expect("ack");
        assert!(matches!(
            ev,
            SessionEvent::SettingChanged {
                cmd: 0xB0,
                value: 4
            }
        ));
        assert!(s.settings().await.contains(&(3, 4)));
    }

    #[tokio::test]
    async fn name_query_round_trips() {
        let s = SimSession::new();
        let ev = s
            .run(Command::ReadName { expect_len: 13 })
            .await
            .expect("name");
        assert!(matches!(
            ev,
            SessionEvent::FrameExchange {
                replied: true,
                reply: hl_protocol::response::Reply::DeviceName { .. },
                ..
            }
        ));
    }

    #[tokio::test]
    async fn unknown_command_is_silent_not_error() {
        let s = SimSession::new();
        let ev = s
            .run(Command::ConfigQuery { selector: 0 })
            .await
            .expect("not dropped");
        assert!(matches!(
            ev,
            SessionEvent::FrameExchange { replied: false, .. }
        ));
    }
}
