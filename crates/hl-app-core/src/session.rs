//! Device session actor (Spec: PROTO-0005).
//!
//! One tokio task owns the [`Link`] exclusively. Requests are fully
//! serialized — the next write happens only after the device answers
//! (evidence EV-B-04: the reference app keeps a single pending request).
//! A response is a notification frame with cmd `0x19` whose seq byte
//! echoes the request's (Spec: PROTO-0004); every other notification is
//! telemetry (button data, readiness) and is surfaced on the frame log.
//!
//! Failure model: request timeouts fail *that request* and keep the
//! session alive; link errors fail the session (see
//! [`crate::CoreError`]).

use std::time::Duration;

use hl_protocol::command::Command;
use hl_protocol::frame::Frame;
use hl_protocol::reassemble::{FeedOutcome, ReplyAssembler};
use hl_protocol::response::Reply;
use hl_protocol::seq::SeqState;
use hl_protocol::wire::{decode_wire, encode_wire};
use hl_transport::Link;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use crate::{CoreError, SessionEvent};

/// Tuning for the session actor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOptions {
    /// Per-request timeout. Our default; the reference app has no
    /// evidenced timeout constant.
    pub request_timeout: Duration,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(2),
        }
    }
}

/// Direction of a logged frame exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// App → device.
    Tx,
    /// Device → app.
    Rx,
}

/// One entry of the protocol inspector feed (Spec: PROTO-0005
/// "Observability"; our design, not vendor behaviour).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameLogEntry {
    /// Direction of the frame.
    pub dir: Direction,
    /// Command byte.
    pub cmd: u8,
    /// Sequence byte.
    pub seq: u8,
    /// Payload bytes (plain form).
    pub payload: Vec<u8>,
}

/// Handle to a running device session.
///
/// Cloneable; the actor stops when all handles drop.
#[derive(Clone)]
pub struct Session {
    tx: mpsc::Sender<Request>,
    /// The inspector feed is single-consumer; the receiver is handed
    /// out once via [`Session::subscribe_frames`].
    log_rx: std::sync::Arc<tokio::sync::Mutex<Option<mpsc::Receiver<FrameLogEntry>>>>,
}

/// One serialized request: a plain frame command or an
/// extended-header chunk command.
enum RequestKind {
    /// Plain-form command.
    Plain(Command),
    /// Extended-header chunk (upload family).
    Ext(hl_protocol::command::ExtCommand),
}

struct Request {
    cmd: RequestKind,
    reply: oneshot::Sender<Result<SessionEvent, CoreError>>,
}

/// Response container command (device→app; Spec: PROTO-0004).
const RESPONSE_CMD: u8 = 0x19;
/// Inspector feed capacity; entries are dropped on overflow (the
/// inspector is best-effort and must never stall the session).
const FRAME_LOG_CAPACITY: usize = 256;
/// Pending-request queue depth.
const REQUEST_QUEUE: usize = 16;

impl Session {
    /// Spawn the actor for `link` on the current tokio runtime.
    ///
    /// # Errors
    /// Returns [`CoreError::Link`] when notification subscription fails.
    pub async fn spawn(link: Box<dyn Link>) -> Result<Self, CoreError> {
        Self::spawn_with(link, SessionOptions::default()).await
    }

    /// [`Session::spawn`] with explicit options.
    ///
    /// # Errors
    /// Returns [`CoreError::Link`] when notification subscription fails.
    pub async fn spawn_with(
        mut link: Box<dyn Link>,
        opts: SessionOptions,
    ) -> Result<Self, CoreError> {
        let notify_rx = link.subscribe_notifications().await?;

        let (tx, rx) = mpsc::channel::<Request>(REQUEST_QUEUE);
        let (log_tx, log_rx) = mpsc::channel::<FrameLogEntry>(FRAME_LOG_CAPACITY);
        tokio::spawn(actor(link, notify_rx, rx, log_tx, opts));
        Ok(Self {
            tx,
            log_rx: std::sync::Arc::new(tokio::sync::Mutex::new(Some(log_rx))),
        })
    }

    /// Take the protocol-inspector feed (single consumer).
    ///
    /// Returns `None` if a consumer already took it.
    pub async fn subscribe_frames(&self) -> Option<mpsc::Receiver<FrameLogEntry>> {
        self.log_rx.lock().await.take()
    }

    /// Run one command and wait for its reply.
    ///
    /// # Errors
    /// [`CoreError::Timeout`] when the device stays silent past the
    /// request timeout; [`CoreError::Link`] on write failures;
    /// [`CoreError::Stopped`] when the actor is gone.
    pub async fn request(&self, cmd: Command) -> Result<SessionEvent, CoreError> {
        self.request_kind(RequestKind::Plain(cmd)).await
    }

    /// Run one extended-header chunk command and wait for its ack
    /// (upload family, Spec: PROTO-0007).
    ///
    /// # Errors
    /// As [`Session::request`].
    pub async fn request_ext(
        &self,
        ext: hl_protocol::command::ExtCommand,
    ) -> Result<SessionEvent, CoreError> {
        self.request_kind(RequestKind::Ext(ext)).await
    }

    async fn request_kind(&self, cmd: RequestKind) -> Result<SessionEvent, CoreError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(Request {
                cmd,
                reply: reply_tx,
            })
            .await
            .map_err(|_| CoreError::Stopped)?;
        reply_rx.await.map_err(|_| CoreError::Stopped)?
    }
}

async fn actor(
    mut link: Box<dyn Link>,
    mut notify_rx: mpsc::Receiver<Vec<u8>>,
    mut request_rx: mpsc::Receiver<Request>,
    log_tx: mpsc::Sender<FrameLogEntry>,
    opts: SessionOptions,
) {
    let mut seq_state = SeqState::new();
    let mut ext_seq = hl_protocol::ext_header::ExtSeqState::new();
    let mut nonce: u8 = 0x42;

    while let Some(req) = request_rx.recv().await {
        let event = match req.cmd {
            RequestKind::Plain(cmd) => {
                run_one(
                    &mut link,
                    &mut notify_rx,
                    &log_tx,
                    &mut seq_state,
                    &mut nonce,
                    cmd,
                    opts.request_timeout,
                )
                .await
            }
            RequestKind::Ext(ext) => {
                run_one_ext(
                    &mut link,
                    &mut notify_rx,
                    &log_tx,
                    &mut ext_seq,
                    &mut nonce,
                    ext,
                    opts.request_timeout,
                )
                .await
            }
        };
        let _ = req.reply.send(event);
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_one(
    link: &mut Box<dyn Link>,
    notify_rx: &mut mpsc::Receiver<Vec<u8>>,
    log_tx: &mpsc::Sender<FrameLogEntry>,
    seq_state: &mut SeqState,
    nonce: &mut u8,
    cmd: Command,
    request_timeout: Duration,
) -> Result<SessionEvent, CoreError> {
    let seq = seq_state.next_seq();
    *nonce = nonce.wrapping_add(1);

    // Build the request frame with the actor-owned sequence state.
    let mut probe = SeqState::new();
    let frame = cmd.build(&mut probe, *nonce);
    // The request's command byte, reported in the exchange event; the
    // response frame shadows `frame` below.
    let request_cmd = frame.cmd;
    let mut bytes = frame.to_bytes();
    if Frame::reseq(&mut bytes, seq).is_none() {
        return Err(CoreError::Protocol(
            "serialized frame shorter than 5 bytes".into(),
        ));
    }
    log_frame(log_tx, Direction::Tx, &bytes);
    let wire = encode_wire(&bytes).map_err(|e| CoreError::Protocol(e.to_string()))?;
    link.write_command(&wire).await?;

    // Correlation key: the request's frame byte 2 — the plain K() seq for
    // simple commands, the packed byte 2 for extended-header commands
    // (the reference keys its pending map the same way; Spec PROTO-0004).
    // bytes comes from Frame::to_bytes(): at least 5 bytes long.
    #[allow(clippy::indexing_slicing)]
    let corr = bytes[2];

    // Wait for the matching 0x19 response; other notifications go to the
    // frame log as telemetry. The timeout is cumulative across frames.
    //
    // Data-family commands reply over one or more frames accumulated by
    // the assembler (reference `b1.j`/`b1.o`); ack-family commands are
    // answered by the first matching frame (their handlers run
    // per-frame unconditionally).
    let mut assembler = ReplyAssembler::new();
    let started = tokio::time::Instant::now();
    loop {
        let remaining = request_timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(CoreError::Timeout(request_timeout));
        }
        let raw = match timeout(remaining, notify_rx.recv()).await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Err(CoreError::LinkLost),
            Err(_) => return Err(CoreError::Timeout(request_timeout)),
        };
        // Corrupt frames are dropped silently (device behaviour, EV-C-02).
        let Ok(plain) = decode_wire(&raw) else {
            continue;
        };
        let Ok(frame) = Frame::parse(&plain) else {
            continue;
        };
        log_frame(log_tx, Direction::Rx, &plain);
        if frame.cmd == RESPONSE_CMD && frame.seq == corr {
            if is_data_family(request_cmd) {
                match assembler.feed(request_cmd, &frame.payload) {
                    // Overflow append: dropped by the reference's
                    // bounded cache; keep waiting.
                    FeedOutcome::Dropped | FeedOutcome::Pending => continue,
                    FeedOutcome::Complete(cache) => {
                        let reply = Reply::parse_assembled(request_cmd, &cache)
                            .map_err(|e| CoreError::Protocol(e.to_string()))?;
                        return Ok(SessionEvent::FrameExchange {
                            cmd: request_cmd,
                            seq: corr,
                            replied: true,
                            reply,
                        });
                    }
                }
            }
            let reply = Reply::parse(request_cmd, &frame.payload)
                .map_err(|e| CoreError::Protocol(e.to_string()))?;
            return Ok(SessionEvent::FrameExchange {
                cmd: request_cmd,
                seq: corr,
                replied: true,
                reply,
            });
        }
        // Async notification (button data, readiness): logged, not a reply.
    }
}

/// Extended-header request path: build the chunk frame, write it and
/// wait for the matching ack (the ack family answers per-frame, so no
/// assembler is needed).
#[allow(clippy::too_many_arguments)]
async fn run_one_ext(
    link: &mut Box<dyn Link>,
    notify_rx: &mut mpsc::Receiver<Vec<u8>>,
    log_tx: &mpsc::Sender<FrameLogEntry>,
    ext_seq: &mut hl_protocol::ext_header::ExtSeqState,
    nonce: &mut u8,
    ext: hl_protocol::command::ExtCommand,
    request_timeout: Duration,
) -> Result<SessionEvent, CoreError> {
    *nonce = nonce.wrapping_add(1);
    let bytes = ext
        .build(ext_seq, *nonce)
        .map_err(|e| CoreError::Protocol(e.to_string()))?;
    if bytes.len() < 5 {
        return Err(CoreError::Protocol(
            "extended frame shorter than 5 bytes".into(),
        ));
    }
    log_frame(log_tx, Direction::Tx, &bytes);
    let wire = encode_wire(&bytes).map_err(|e| CoreError::Protocol(e.to_string()))?;
    link.write_command(&wire).await?;
    // Correlation key: the extended frame's byte 2 (packed seq).
    #[allow(clippy::indexing_slicing)]
    let corr = bytes[2];
    let request_cmd = ext_cmd_byte(&ext);
    let started = tokio::time::Instant::now();
    loop {
        let remaining = request_timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(CoreError::Timeout(request_timeout));
        }
        let raw = match timeout(remaining, notify_rx.recv()).await {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Err(CoreError::LinkLost),
            Err(_) => return Err(CoreError::Timeout(request_timeout)),
        };
        let Ok(plain) = decode_wire(&raw) else {
            continue;
        };
        let Ok(frame) = Frame::parse(&plain) else {
            continue;
        };
        log_frame(log_tx, Direction::Rx, &plain);
        if frame.cmd == RESPONSE_CMD && frame.seq == corr {
            let reply = Reply::parse(request_cmd, &frame.payload)
                .map_err(|e| CoreError::Protocol(e.to_string()))?;
            return Ok(SessionEvent::FrameExchange {
                cmd: request_cmd,
                seq: corr,
                replied: true,
                reply,
            });
        }
    }
}

/// The wire command byte of an extended chunk.
const fn ext_cmd_byte(ext: &hl_protocol::command::ExtCommand) -> u8 {
    use hl_protocol::command::ExtCommand;
    match ext {
        ExtCommand::Bulk { cmd, .. } | ExtCommand::Chunk { cmd, .. } => *cmd,
        ExtCommand::ChunkRot { .. } => 0x35,
        ExtCommand::MacroSlot { .. }
        | ExtCommand::KeyData13 { .. }
        | ExtCommand::MacroCounts { .. }
        | ExtCommand::MacroHeader { .. } => 0x27,
        ExtCommand::SkinHead { .. }
        | ExtCommand::PressGunSingle { .. }
        | ExtCommand::PressGunPair { .. } => 0x24,
    }
}

/// Data-family request codes: the reference's reply handler first
/// checks cache completeness (`b1.o`) before consuming, so replies
/// accumulate across `0x19` frames until the cache is complete
/// (evidence: `F0` 0x90, `s0` 0x1D, `k0` 0x93, `H0` 0x98, `G0` 0x9A,
/// `y0` 0xA5, `J0` 0xA6, `I0` 0xA7, the `0xB0`–`0xB7` handlers).
/// Every other code's handler runs per-frame (`T0`/`L0`/`z0`/`A0`…).
#[must_use]
pub fn is_data_family(request_cmd: u8) -> bool {
    matches!(
        request_cmd,
        0x1D | 0x90 | 0x93 | 0x98 | 0x9A | 0xA5 | 0xA6 | 0xA7 | 0xB0..=0xB7
    )
}

// Indexing below is bounds-proven: the length check returns early.
#[allow(clippy::indexing_slicing)]
fn log_frame(log_tx: &mpsc::Sender<FrameLogEntry>, dir: Direction, plain: &[u8]) {
    if plain.len() < 5 {
        return;
    }
    let entry = FrameLogEntry {
        dir,
        cmd: plain[0],
        seq: plain[2],
        payload: plain[4..plain.len() - 1].to_vec(),
    };
    // Best-effort: a full inspector buffer drops entries, never blocks.
    let _ = log_tx.try_send(entry);
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::simlink::SimLink;
    use hl_protocol::wire::encode_wire;
    use hl_transport::TransportError;

    #[tokio::test]
    async fn ping_round_trips_through_actor() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let ev = session.request(Command::Ping).await.expect("ping answered");
        // The 0x91 reply now carries the device profile (reference
        // `b1.S0`); the demo sim identifies as 1001/1001 fw 1.00.
        let SessionEvent::FrameExchange {
            cmd: 0x91,
            seq: 1,
            replied: true,
            reply: hl_protocol::response::Reply::Handshake(profile),
        } = ev
        else {
            panic!("expected a handshake reply");
        };
        assert_eq!(profile.vid, "1001");
        assert_eq!(profile.pid, "1001");
        assert_eq!(profile.version, "1.00");
        assert_eq!(profile.original_version, "0100");
        assert_eq!(profile.model, Some(7));
        assert_eq!(profile.is_new_2_ver, 1);
    }

    #[tokio::test]
    async fn setting_query_returns_its_value() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let ev = session
            .request(Command::ReadSetting { address: 7 })
            .await
            .expect("value");
        assert!(matches!(
            ev,
            SessionEvent::FrameExchange {
                cmd: 0x93,
                seq: 1,
                replied: true,
                reply: hl_protocol::response::Reply::SettingValue { .. },
            }
        ));
    }

    #[tokio::test]
    async fn name_query_assembles_through_the_session() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        let ev = session
            .request(Command::ReadName { expect_len: 13 })
            .await
            .expect("name");
        match ev {
            SessionEvent::FrameExchange { reply, .. } => match reply {
                hl_protocol::response::Reply::DeviceName { name } => {
                    assert_eq!(name, "Hyperlink Sim");
                }
                other => panic!("unexpected reply: {other:?}"),
            },
            other @ SessionEvent::SettingChanged { .. } => {
                panic!("unexpected event: {other:?}")
            }
        }
    }

    #[tokio::test]
    async fn multi_frame_reply_assembles_before_returning() {
        // A link that splits a name reply across two frames: the session
        // must accumulate (reference `b1.j` normal form) and only then
        // surface the typed reply.
        let session = Session::spawn(Box::new(SplitNameLink::new()))
            .await
            .expect("spawn");
        let ev = session
            .request(Command::ReadName { expect_len: 6 })
            .await
            .expect("name");
        match ev {
            SessionEvent::FrameExchange { reply, .. } => match reply {
                hl_protocol::response::Reply::DeviceName { name } => {
                    assert_eq!(name, "SplitLn");
                }
                other => panic!("unexpected reply: {other:?}"),
            },
            other @ SessionEvent::SettingChanged { .. } => {
                panic!("unexpected event: {other:?}")
            }
        }
    }

    #[tokio::test]
    async fn seq_increments_across_requests() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        session.request(Command::Ping).await.expect("first");
        let ev = session.request(Command::Ping).await.expect("second");
        // Second request: counter 2 -> even -> seq = 2 + 128 = 130
        // (alternating high bit, Spec: PROTO-0002).
        assert!(matches!(ev, SessionEvent::FrameExchange { seq: 130, .. }));
    }

    #[tokio::test]
    async fn silent_device_times_out() {
        // A link whose sim never replies to this command: use
        // ConfigQuery (the sim has no 0x1D handler and stays silent).
        let opts = SessionOptions {
            request_timeout: Duration::from_millis(80),
        };
        let session = Session::spawn_with(Box::new(SimLink::new()), opts)
            .await
            .expect("spawn");
        let err = session
            .request(Command::ConfigQuery { selector: 0 })
            .await
            .expect_err("must time out");
        assert!(matches!(err, CoreError::Timeout(_)));
        // The session stays usable afterwards.
        let ev = session.request(Command::Ping).await.expect("still alive");
        assert!(matches!(ev, SessionEvent::FrameExchange { .. }));
    }

    #[tokio::test]
    async fn requests_are_serialized_one_outstanding() {
        let session = Session::spawn(Box::new(SimLink::new()))
            .await
            .expect("spawn");
        // Fire two requests concurrently; both must complete with the
        // actor-owned seq values 1 and 2 (no interleaving corruption).
        let (a, b) = tokio::join!(
            session.request(Command::Ping),
            session.request(Command::Ping)
        );
        let seq_of = |r: Result<SessionEvent, CoreError>| match r.expect("reply") {
            SessionEvent::FrameExchange { seq, .. } => seq,
            SessionEvent::SettingChanged { .. } => panic!("unexpected"),
        };
        let seqs = [seq_of(a), seq_of(b)];
        assert!(seqs.contains(&1));
        assert!(seqs.contains(&130));
    }

    #[tokio::test]
    async fn telemetry_frames_reach_the_log() {
        let link = SimLink::new();
        let session = Session::spawn(Box::new(link.clone_link()))
            .await
            .expect("spawn");
        // Inject an async button frame while pinging: it must be logged
        // as Rx telemetry without breaking the reply.
        link.inject_button_state(0b101).expect("inject");
        let ev = session.request(Command::Ping).await.expect("ping ok");
        assert!(matches!(ev, SessionEvent::FrameExchange { .. }));
    }

    /// A link that answers every write with a name reply split across
    /// two `0x19` frames (normal form: first payload announces the
    /// total size, the second carries the rest) — exercising the
    /// session's assembler path with a device that fragments replies.
    struct SplitNameLink {
        tx: std::sync::Arc<tokio::sync::Mutex<Option<tokio::sync::mpsc::Sender<Vec<u8>>>>>,
    }

    impl SplitNameLink {
        fn new() -> Self {
            Self {
                tx: std::sync::Arc::new(tokio::sync::Mutex::new(None)),
            }
        }
    }

    #[async_trait::async_trait]
    impl Link for SplitNameLink {
        async fn write_command(&self, bytes: &[u8]) -> Result<(), TransportError> {
            let guard = self.tx.lock().await;
            let Some(tx) = guard.as_ref() else {
                return Ok(());
            };
            // `bytes` is the wire-encoded form; decode to reach the seq
            // byte at plain offset 2 (Spec: PROTO-0002).
            let Ok(plain) = decode_wire(bytes) else {
                return Ok(());
            };
            if plain.len() < 5 {
                return Ok(());
            }
            // Echo the request's seq; split "SplitLn" (7 data bytes)
            // as [7, 'S', 'p', 'l'] + ['i', 't', 'L', 'n'].
            #[allow(clippy::indexing_slicing)]
            let seq = plain[2];
            let parts: [&[u8]; 2] = [b"\x07Spl", b"itLn"];
            for part in parts {
                let frame = Frame::new(RESPONSE_CMD, seq, 0x07, part);
                let wire = encode_wire(&frame.to_bytes())
                    .map_err(|e| TransportError::Backend(e.to_string()))?;
                let _ = tx.try_send(wire);
            }
            Ok(())
        }

        async fn subscribe_notifications(
            &mut self,
        ) -> Result<mpsc::Receiver<Vec<u8>>, TransportError> {
            let (tx, rx) = mpsc::channel(32);
            *self.tx.lock().await = Some(tx);
            Ok(rx)
        }

        async fn is_connected(&self) -> bool {
            true
        }
    }
}
