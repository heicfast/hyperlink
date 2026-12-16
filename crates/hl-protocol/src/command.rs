//! Command catalogue (Spec: PROTO-0004).
//!
//! Builders produce [`Frame`]s given a [`crate::SeqState`] and a nonce.
//! IDs and payload shapes are evidenced (EV-C-05); semantic names marked
//! `Unverified` in doc comments still need hardware confirmation
//! (docs/status/UNKNOWNS.md U-2).

use crate::frame::Frame;
use crate::seq::SeqState;

/// Command IDs (frame byte 0). Spec: PROTO-0004.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CommandId {
    /// Device-info query (payload `03 DF A9 01` / `03 DF A9 02`).
    DeviceInfo = 0x16,
    /// Switch mode / storage slot (payload `02 04 s` or `03 04 s m`).
    ModeSwitch = 0x17,
    /// Read storage slot (payload `slot + 192`).
    ReadStorage = 0x18,
    /// Config-space command (0xDFAB/0xDFAC subcommands).
    Config = 0x1D,
    /// Slot read via cmd `0x1A` (builder `j0`, payload `slot + 192`).
    Slot26 = 0x1A,
    /// Config query/set via cmd `0x1B` (builders `g0`/`e0`).
    Config27 = 0x1B,
    /// Button-test mode (cmd `0x1C`, builder `O`; `ButtonTestActivity`).
    TestMode = 0x1C,
    /// Connection leave/stop (cmd `0x1E`, builder `N`; onPause paths).
    Leave = 0x1E,
    /// Skin/image head (cmd `0x24`, builders `u0`/`x0`).
    Skin = 0x24,
    /// Slot read via cmd `0x25` (builder `h0`).
    Slot37 = 0x25,
    /// Slot read via cmd `0x26` (builder `w0`).
    Slot38 = 0x26,
    /// Key/macro data (cmd `0x27`, builders `W`/`s0`/`t0`/`r0`).
    KeyData = 0x27,
    /// Multi-chunk streams (cmds `0x31`-`0x37`).
    /// Multi-chunk stream via cmd 0x31 (builder `o0`).
    Chunk49 = 0x31,
    /// Multi-chunk stream via cmd 0x32 (builder mapping in EV-D-06).
    Chunk50 = 0x32,
    /// Multi-chunk stream via cmd 0x33 (builder mapping in EV-D-06).
    Chunk51 = 0x33,
    /// Multi-chunk stream via cmd 0x34 (builder mapping in EV-D-06).
    Chunk52 = 0x34,
    /// Multi-chunk stream via cmd 0x35 (builder mapping in EV-D-06).
    Chunk53 = 0x35,
    /// Multi-chunk stream via cmd 0x36 (builder mapping in EV-D-06).
    Chunk54 = 0x36,
    /// Multi-chunk stream via cmd 0x37 (builder mapping in EV-D-06).
    Chunk55 = 0x37,
    /// Cast-calibration block.
    CastCalibration = 0x29,
    /// Device-name query (builder `C(i5)`; reply handler `F0` decodes
    /// the name with `d.f`). Param = expected name length.
    NameQuery = 0x90,
    /// Handshake ping (empty payload).
    Ping = 0x91,
    /// Setting read by address (builder `o(i5)`; reply `k0` delivers
    /// the value to the UI).
    SettingQuery = 0x93,
    /// Send mode (发送模式) — storage switch with model negotiation.
    SendMode = 0x97,
    /// Button-map record query (builder `M(offset)`; the reference
    /// reads three records per request; replies `H0`/`E0`).
    ButtonMapQuery = 0x98,
    /// Layout/3D data query (builder `P(index)`, index 192 = phase
    /// trigger; replies `G0`/`C0`).
    LayoutQuery = 0x9A,
    /// Query with param (builder e.java L207; the reference reply
    /// handler is a no-op — semantics `Unverified`).
    QueryA4 = 0xA4,
    /// Turbo data query (builder L215; replies `y0`/`R0`).
    TurboQuery = 0xA5,
    /// Slide-screen data query (builder `T(index)`; replies `J0`/`Q0`).
    SlideScreenQuery = 0xA6,
    /// Macro slot query (builders `Q(i5)`/`Q(i5, i6)`; replies
    /// `I0`/`K0`).
    MacroQuery = 0xA7,
    /// Bluetooth-state query (payload `01 01`).
    BluetoothStateQuery = 0xA8,
    /// Editor operation selector (builders `m`/`n`/`s`/`t`/`y`;
    /// `b1.A(param, mode)` stores the second byte as the operation
    /// mode `f2694g`, and replies dispatch on it, `e1` case 176).
    EditorOp = 0xB0,
    /// Editor op with param (builder `v`; reply `l0`).
    OpB1 = 0xB1,
    /// Editor op with param (builder `z`).
    OpB2 = 0xB2,
    /// Editor op with param (builder `u`).
    OpB3 = 0xB3,
    /// Editor op with param (builder `w`).
    OpB4 = 0xB4,
    /// Editor op with two params (builder `x`).
    OpPairB5 = 0xB5,
    /// Editor op with param (builder `l`).
    OpB6 = 0xB6,
    /// Editor op with param (builder `q`; reply `m0`).
    OpB7 = 0xB7,
    /// Response container (device→app, cmd 0x19).
    Response = 0x19,
    /// Button-state / layout data (device→app).
    ButtonData = 0x1F,
    /// Save/apply confirmation (device→app).
    SaveConfirm = 0x20,
    /// Readiness ack (device→app).
    Ready = 0x21,
    /// Readiness ack, new firmwares (device→app).
    ReadyNew = 0x23,
}

impl From<CommandId> for u8 {
    fn from(c: CommandId) -> u8 {
        c as u8
    }
}

/// A typed command with its builder inputs, ready to serialize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Handshake ping (Spec: PROTO-0004, cmd 0x91).
    Ping,
    /// Device-info query, variant 1 or 2 (Spec: PROTO-0004, cmd 0x16).
    DeviceInfo {
        /// Variant byte (1 or 2).
        variant: u8,
    },
    /// Storage read (Spec: PROTO-0004, cmd 0x18): slot 0-based.
    ReadStorage {
        /// Storage slot (0..=3; the wire payload is `slot + 192`).
        slot: u8,
    },
    /// Config-space query (Spec: PROTO-0004 cmd 0x1D, `03 DF AB v`).
    ConfigQuery {
        /// Config selector byte.
        selector: u8,
    },
    /// Set current model/storage (cmd 0x1D; seq byte forced to 255).
    SetModel {
        /// Model id bits (packed per Spec: PROTO-0004).
        packed: u8,
    },
    /// Mode/storage switch (cmd 0x17, builder `Y`): legacy `02 04 s`
    /// vs `03 04 s m` depending on device type.
    ModeSwitch {
        /// Storage slot.
        slot: u8,
        /// Negotiated model byte, if the device uses the 3-byte form.
        model: Option<u8>,
    },
    /// Mode/storage switch on the `SendMode` command (cmd `0x97`, builder
    /// `j`, log string 发送模式): same payload forms as
    /// [`Command::ModeSwitch`].
    SendMode {
        /// Storage slot.
        slot: u8,
        /// Negotiated model byte, if the device uses the 3-byte form.
        model: Option<u8>,
    },
    /// 6-byte mode write (cmd 0x17, builder `b0`): key-mapping block
    /// `06 a b c d e f`.
    ModeSwitch6 {
        /// Six payload bytes after the `06` head.
        values: [u8; 6],
    },
    /// Device-name query (cmd `0x90`, builder `C`; the reply handler
    /// `F0` decodes the name with `d.f` — ints truncated to bytes,
    /// UTF-8).
    ReadName {
        /// Expected name length (the request param).
        expect_len: u8,
    },
    /// Setting read by address (cmd `0x93`, builder `o`; the reply
    /// `k0` delivers the value).
    ReadSetting {
        /// Setting address.
        address: u8,
    },
    /// Button-map record query (cmd `0x98`, builder `M`; the reference
    /// reads three records per offset request — `H0`/`E0`).
    ReadButtonMap {
        /// Record offset.
        offset: u8,
    },
    /// Layout/3D data query (cmd `0x9A`, builder `P`; the value 192
    /// acts as the phase trigger between read phases — `G0`/`C0`).
    ReadLayout {
        /// Layout index (or the phase trigger 192).
        index: u8,
    },
    /// Cmd `0xA4` query (builder e.java L207; the reference reply
    /// handler is a no-op — semantics `Unverified`).
    QueryA4 {
        /// Query param.
        param: u8,
    },
    /// Turbo data query (cmd `0xA5`; replies `y0`/`R0`, per-button
    /// turbo records indexed from 128).
    ReadTurbo {
        /// Turbo record index.
        index: u8,
    },
    /// Slide-screen data query (cmd `0xA6`, builder `T`; replies
    /// `J0`/`Q0`).
    ReadSlideScreen {
        /// Slide-screen record index.
        index: u8,
    },
    /// Macro slot query (cmd `0xA7`, builders `Q(i5)`/`Q(i5, i6)`;
    /// replies `I0` (9-byte header) / `K0` (slot data)).
    ReadMacro {
        /// Macro slot.
        slot: u8,
        /// Second param of the two-arg builder form, if used.
        second: Option<u8>,
    },
    /// Editor operation selector (cmd `0xB0`, builders `m`/`n`/`s`/
    /// `t`/`y`). `b1.A(param, mode)` stores the second byte as the
    /// operation mode (`f2694g`), and the reply dispatches on it
    /// (`e1` case 176: 1→`p0`, 2→`f0`, 3→`i0`, 4→`u0`, 5→`o0`,
    /// 6→`r0`, 7→`g0`).
    EditorOp {
        /// Operation parameter.
        param: u8,
        /// Operation mode (the reference's `f2694g`).
        mode: u8,
    },
    /// Single-param editor op (cmds `0xB1`–`0xB4`, `0xB6`, `0xB7`).
    OpByte {
        /// Target command.
        cmd: OpCommand,
        /// Op parameter.
        param: u8,
    },
    /// Two-param editor op (cmd `0xB5`, builder `x(i5, i6)`).
    OpPair {
        /// First op parameter.
        a: u8,
        /// Second op parameter.
        b: u8,
    },
    /// Bluetooth/connection state query (cmd 0xA8, payload `01 01`;
    /// reply handled by the reference's `e0` — 收到蓝牙状态的回复).
    BluetoothState,
    /// Connection leave (cmd 0x1E, builder `N`; ButtonTest/Connection
    /// `onPause`): payload `02 DF AB` — **length quirk**: the length
    /// byte counts `02 DF AC` (EV-D-03).
    Leave,
    /// Button-test mode (cmd `0x1C`, builder `O`, `ButtonTestActivity`
    /// `onCheckedChanged`): same payload and length quirk as
    /// [`Command::Leave`].
    TestMode,
    /// Upload announce via cmd `0x1A` (builder `j0`, called from the
    /// upload orchestrator `f1`): payload `count + 192` precedes the
    /// per-record 3D chunks.
    Announce3DCount {
        /// Record count (wire: `count + 192`).
        count: u8,
    },
    /// Upload announce via cmd `0x25` (builder `h0`, `f1`): payload
    /// `count + 192` precedes the turbo chunks.
    AnnounceTurboCount {
        /// Record count (wire: `count + 192`).
        count: u8,
    },
    /// Upload announce via cmd `0x26` (builder `w0`, `f1`): payload
    /// `count + 192` precedes the slide-screen chunks.
    AnnounceSlideCount {
        /// Record count (wire: `count + 192`).
        count: u8,
    },
    /// Upload announce via cmd `0x18` (builder `Z`, `f1`): payload
    /// `count + 192` precedes the button-map chunks.
    AnnounceButtonCount {
        /// Record count (wire: `count + 192`).
        count: u8,
    },
    /// Config query via cmd `0x1B` (builder `g0`): payload `02 DF AB`
    /// (normal length count).
    Config27Query,
    /// Config set via cmd `0x1B` (builder `e0`): payload `03 DF AB v`.
    Config27Set {
        /// Config selector byte.
        selector: u8,
    },
    /// Calibration cast (cmd `0x29`, builder `a0`): bit-packed 12-bit
    /// coordinates; payload is the full 8 bytes `07 slot gx gy …`
    /// exactly as packed by the reference (`EV-D-04`).
    CastCalibration {
        /// Full 8-byte payload (byte 0 is the `07` head).
        packed: [u8; 8],
    },
    /// Connection handshake (cmd 0x1D, builders `c0`/`f0`): the
    /// variant payloads incl. the vivo/OPPO OEM byte quirks
    /// (reference `a()`/`b()`).
    Connect {
        /// Handshake variant (builder `c0` cases 1-8 and 0).
        variant: ConnectVariant,
        /// Host OEM profile for the quirk bytes (reference `c()`).
        brand: OemBrand,
    },
}

/// Handshake variants of cmd 0x1D (reference `c0`/`f0`, EV-D-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectVariant {
    /// Case 0: bare `02 DF AB`.
    Bare,
    /// Case 1: `05 DF AB 00 00 00`.
    V1,
    /// Case 2: `05 DF AB 00 06 05`.
    V2,
    /// Case 3: `05 DF AB 00 {quirk} 02`.
    V3,
    /// Case 4: `05 DF AB 00 {quirk} 02` (quirk via `a()`).
    V4,
    /// Case 5: `05 DF AB 00 02 06`.
    V5,
    /// Case 6: `05 DF AB 00 02 0E`.
    V6,
    /// Case 7: `05 DF AB 00 02 0C`.
    V7,
    /// Case 8: `05 DF AB 00 {quirk} 03`.
    V8,
}

/// Host OEM profile selecting the quirk bytes (reference `c()` reads
/// `Build.BRAND`/`SDK_INT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OemBrand {
    /// vivo/OPPO, SDK > 27: quirk bytes `0D 06`.
    VivoOppoModern,
    /// vivo/OPPO, SDK <= 27: quirk bytes `0A 06`.
    VivoOppoLegacy,
    /// Redmi (Xiaomi SDK > 27) / meizu / OASYS or everything else: no
    /// quirk substitution.
    Other,
}

/// The single-param editor op commands (cmds `0xB1`–`0xB4`, `0xB6`,
/// `0xB7`; builders `v`/`z`/`u`/`w`/`l`/`q`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCommand {
    /// cmd `0xB1` (builder `v`).
    B1,
    /// cmd `0xB2` (builder `z`).
    B2,
    /// cmd `0xB3` (builder `u`).
    B3,
    /// cmd `0xB4` (builder `w`).
    B4,
    /// cmd `0xB6` (builder `l`).
    B6,
    /// cmd `0xB7` (builder `q`; reply `m0`).
    B7,
}

impl OpCommand {
    /// Wire command ID.
    #[must_use]
    pub fn id(self) -> u8 {
        match self {
            Self::B1 => 0xB1,
            Self::B2 => 0xB2,
            Self::B3 => 0xB3,
            Self::B4 => 0xB4,
            Self::B6 => 0xB6,
            Self::B7 => 0xB7,
        }
    }
}

impl Command {
    /// Serialize to a plain [`Frame`], consuming a sequence number and a
    /// nonce.
    ///
    /// # Panics
    /// Never: payload lengths are protocol-bounded and validated by
    /// construction.
    #[must_use]
    pub fn build(&self, seq: &mut SeqState, nonce: u8) -> Frame {
        match self {
            Self::Ping => Frame::new(0x91, seq.next_seq(), nonce, &[]),
            Self::DeviceInfo { variant } => {
                let v = u8::from(*variant >= 2);
                Frame::new(0x16, seq.next_seq(), nonce, &[0x03, 0xDF, 0xA9, v + 1])
            }
            Self::ReadStorage { slot } => {
                Frame::new(0x18, seq.next_seq(), nonce, &[slot.wrapping_add(192)])
            }
            Self::ConfigQuery { selector } => {
                Frame::new(0x1D, seq.next_seq(), nonce, &[0x03, 0xDF, 0xAB, *selector])
            }
            Self::SetModel { packed } => {
                // The reference forces seq 255 for model-set frames
                // (EV-C-05); the SeqState still advances for parity.
                let _ignored = seq.next_seq();
                Frame::new(0x1D, 255, nonce, &[0x03, 0xDF, 0xAB, *packed])
            }
            Self::ModeSwitch { slot, model } => {
                let payload = match model {
                    Some(m) => vec![0x03, 0x04, *slot, *m],
                    None => vec![0x02, 0x04, *slot],
                };
                Frame::new(0x17, seq.next_seq(), nonce, &payload)
            }
            Self::SendMode { slot, model } => {
                let payload = match model {
                    Some(m) => vec![0x03, 0x04, *slot, *m],
                    None => vec![0x02, 0x04, *slot],
                };
                Frame::new(0x97, seq.next_seq(), nonce, &payload)
            }
            Self::ModeSwitch6 { values } => {
                let mut payload = vec![0x06];
                payload.extend_from_slice(values);
                Frame::new(0x17, seq.next_seq(), nonce, &payload)
            }
            Self::ReadName { expect_len } => {
                Frame::new(0x90, seq.next_seq(), nonce, &[*expect_len])
            }
            Self::ReadSetting { address } => Frame::new(0x93, seq.next_seq(), nonce, &[*address]),
            Self::ReadButtonMap { offset } => Frame::new(0x98, seq.next_seq(), nonce, &[*offset]),
            Self::ReadLayout { index } => Frame::new(0x9A, seq.next_seq(), nonce, &[*index]),
            Self::QueryA4 { param } => Frame::new(0xA4, seq.next_seq(), nonce, &[*param]),
            Self::ReadTurbo { index } => Frame::new(0xA5, seq.next_seq(), nonce, &[*index]),
            Self::ReadSlideScreen { index } => Frame::new(0xA6, seq.next_seq(), nonce, &[*index]),
            Self::ReadMacro { slot, second } => {
                let mut payload = vec![*slot];
                payload.extend(second);
                Frame::new(0xA7, seq.next_seq(), nonce, &payload)
            }
            Self::EditorOp { param, mode } => {
                Frame::new(0xB0, seq.next_seq(), nonce, &[*param, *mode])
            }
            Self::OpByte { cmd, param } => Frame::new(cmd.id(), seq.next_seq(), nonce, &[*param]),
            Self::OpPair { a, b } => Frame::new(0xB5, seq.next_seq(), nonce, &[*a, *b]),
            Self::BluetoothState => Frame::new(0xA8, seq.next_seq(), nonce, &[0x01, 0x01]),
            Self::Leave => {
                // Note (EV-D-03): the reference computes the length from
                // a template array whose third value is 0xAC, but the
                // payload sent is `02 DF AB` — same length, no wire
                // difference; recorded so nobody re-derives a quirk.
                Frame::new(0x1E, seq.next_seq(), nonce, &[0x02, 0xDF, 0xAB])
            }
            Self::TestMode => Frame::new(0x1C, seq.next_seq(), nonce, &[0x02, 0xDF, 0xAB]),
            Self::Announce3DCount { count } => {
                Frame::new(0x1A, seq.next_seq(), nonce, &[count.wrapping_add(192)])
            }
            Self::AnnounceTurboCount { count } => {
                Frame::new(0x25, seq.next_seq(), nonce, &[count.wrapping_add(192)])
            }
            Self::AnnounceSlideCount { count } => {
                Frame::new(0x26, seq.next_seq(), nonce, &[count.wrapping_add(192)])
            }
            Self::AnnounceButtonCount { count } => {
                Frame::new(0x18, seq.next_seq(), nonce, &[count.wrapping_add(192)])
            }
            Self::Config27Query => Frame::new(0x1B, seq.next_seq(), nonce, &[0x02, 0xDF, 0xAB]),
            Self::Config27Set { selector } => {
                Frame::new(0x1B, seq.next_seq(), nonce, &[0x03, 0xDF, 0xAB, *selector])
            }
            Self::CastCalibration { packed } => Frame::new(0x29, seq.next_seq(), nonce, packed),
            Self::Connect { variant, brand } => {
                let payload = connect_payload(*variant, *brand);
                Frame::new(0x1D, seq.next_seq(), nonce, &payload)
            }
        }
    }
}

/// Handshake payload table (reference `c0`/`f0`, EV-D-05). The OEM
/// quirk bytes substitute positions 4 and 5 on variants 3/4/8 per
/// `a()`/`b()`.
#[must_use]
pub fn connect_payload(variant: ConnectVariant, brand: OemBrand) -> Vec<u8> {
    let quirk = |base: [u8; 2]| -> [u8; 2] {
        match brand {
            OemBrand::VivoOppoModern => [0x0D, 0x06],
            OemBrand::VivoOppoLegacy => [0x0A, 0x06],
            OemBrand::Other => base,
        }
    };
    match variant {
        ConnectVariant::Bare => vec![0x02, 0xDF, 0xAB],
        ConnectVariant::V1 => vec![0x05, 0xDF, 0xAB, 0x00, 0x00, 0x00],
        ConnectVariant::V2 => vec![0x05, 0xDF, 0xAB, 0x00, 0x06, 0x05],
        ConnectVariant::V3 => {
            let q = quirk([0x06, 0x02]);
            vec![0x05, 0xDF, 0xAB, 0x00, q[0], q[1]]
        }
        ConnectVariant::V4 => {
            let q = quirk([0x0A, 0x02]);
            vec![0x05, 0xDF, 0xAB, 0x00, q[0], q[1]]
        }
        ConnectVariant::V5 => vec![0x05, 0xDF, 0xAB, 0x00, 0x02, 0x06],
        ConnectVariant::V6 => vec![0x05, 0xDF, 0xAB, 0x00, 0x02, 0x0E],
        ConnectVariant::V7 => vec![0x05, 0xDF, 0xAB, 0x00, 0x02, 0x0C],
        ConnectVariant::V8 => {
            let q = quirk([0x0A, 0x03]);
            vec![0x05, 0xDF, 0xAB, 0x00, q[0], q[1]]
        }
    }
}

/// Commands sent with an extended header (Spec: PROTO-0003 §3): bulk
/// transfers, multi-chunk streams, macro/key data, skin heads. These
/// need their own counter state ([`ExtSeqState`]) and correlate on
/// frame byte 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtCommand {
    /// Bulk read/write with a 6-bit sub-id (reference builders
    /// `V`=0x18, `X`=0x25, `i0`=0x1A, `v0`=0x26).
    Bulk {
        /// Wire command byte (0x18 / 0x1A / 0x25 / 0x26).
        cmd: u8,
        /// 6-bit sub-id.
        id: u8,
        /// Payload bytes (frame total ≤ 20).
        data: Vec<u8>,
    },
    /// Multi-chunk stream with a 4-bit sub-id (reference builders
    /// `o0`=0x31, `q0`=0x32, `n0`=0x33, `p0`=0x34, `k0`=0x36, `l0`=0x37).
    Chunk {
        /// Wire command byte (0x31–0x37).
        cmd: u8,
        /// 4-bit sub-id.
        id: u8,
        /// Chunk payload.
        data: Vec<u8>,
    },
    /// Chunk with rotated 7-bit id (reference builder `m0`=0x35, the
    /// `j0.f2777j` path).
    ChunkRot {
        /// 7-bit sub-id.
        id: u8,
        /// Explicit 3-bit field (reference `i6`).
        i6: u8,
        /// Chunk payload.
        data: Vec<u8>,
    },
    /// Macro slot write (reference builder `s0`=0x27): payload
    /// `slot+192` followed by 8 macro bytes.
    MacroSlot {
        /// Macro slot (wire head: `slot + 192`).
        slot: u8,
        /// Eight macro bytes (`ButtonBean` `getMacroData5` values).
        macro_bytes: [u8; 8],
    },
    /// Key data chunk (reference builder `W`=0x27): 13 fixed payload
    /// bytes with the sub-id in byte 0.
    KeyData13 {
        /// Sub-id (payload byte 0).
        id: u8,
        /// Remaining 12 payload bytes.
        data: [u8; 12],
    },
    /// Press-gun record upload (reference builder `u0`=0x24, the
    /// `f1`/`f.a` press-gun path): fixed 15-byte payload
    /// `06 r0 r1 r2 00 00 00 nonce×8` (single record form).
    PressGunSingle {
        /// Three-byte press-gun record.
        data: [u8; 3],
    },
    /// Press-gun pair upload (reference builder `x0`=0x24): fixed
    /// 15-byte payload `06 r0×3 r1×3 00×0 nonce×8` — two records.
    PressGunPair {
        /// Six bytes: two 3-byte press-gun records.
        data: [u8; 6],
    },
    /// Macro slot-count announce (reference builder `s0`=0x27,
    /// called from `f1`): payload `slots+192 c0 … c7` where each
    /// `cN` is the macro-point count of slot N; sub-id = slot count.
    MacroCounts {
        /// Macro slot count (wire: `slots + 192` in byte 0).
        slots: u8,
        /// Macro-point count per slot (8 entries, zero-padded).
        counts: [u8; 8],
    },
    /// Macro header per slot (reference builder `r0`=0x27, `f1`):
    /// payload `slot data0 … data12` (14 bytes), sub-id 0.
    MacroHeader {
        /// Macro slot (payload byte 0).
        slot: u8,
        /// Thirteen macro header bytes.
        data: [u8; 13],
    },
    /// Skin/image head (reference builders `u0`/`x0`=0x24): payload
    /// `06 r g b …` (+ optional second RGB triple for `x0`).
    SkinHead {
        /// Whether the second RGB triple is included (`x0`).
        second_rgb: bool,
        /// First RGB triple.
        rgb: [u8; 3],
        /// Second RGB triple (only used when `second_rgb`).
        rgb2: [u8; 3],
        /// Sub-id for the extended header.
        id: u8,
    },
}

impl ExtCommand {
    /// Build the extended frame (pre-codec plain form + checksum).
    ///
    /// # Errors
    /// Returns [`crate::ext_header::ExtHeaderError`] on oversized
    /// frames or out-of-range ids.
    pub fn build(
        &self,
        seq: &mut crate::ext_header::ExtSeqState,
        nonce: u8,
    ) -> Result<Vec<u8>, crate::ext_header::ExtHeaderError> {
        use crate::ext_header::{ExtForm, build_ext};
        match self {
            Self::Bulk { cmd, id, data } => {
                build_ext(*cmd, ExtForm::BulkId6 { id: *id }, seq, nonce, data)
            }
            Self::Chunk { cmd, id, data } => {
                build_ext(*cmd, ExtForm::Chunk { id: *id }, seq, nonce, data)
            }
            Self::ChunkRot { id, i6, data } => build_ext(
                0x35,
                ExtForm::ChunkRot { id: *id, i6: *i6 },
                seq,
                nonce,
                data,
            ),
            Self::MacroSlot { slot, macro_bytes } => {
                let mut payload = Vec::with_capacity(9);
                payload.push(slot.wrapping_add(192));
                payload.extend_from_slice(macro_bytes);
                build_ext(0x27, ExtForm::BulkId6 { id: *slot }, seq, nonce, &payload)
            }
            Self::KeyData13 { id, data } => {
                let mut payload = Vec::with_capacity(13);
                payload.push(*id);
                payload.extend_from_slice(data);
                build_ext(0x27, ExtForm::BulkId6 { id: 0 }, seq, nonce, &payload)
            }
            Self::PressGunSingle { data } => {
                let mut payload = vec![0x06];
                payload.extend_from_slice(data);
                payload.extend_from_slice(&[0, 0, 0]);
                payload.extend_from_slice(&[nonce; 8]);
                build_ext(0x24, ExtForm::BulkId6 { id: 0 }, seq, nonce, &payload)
            }
            Self::PressGunPair { data } => {
                let mut payload = vec![0x06];
                payload.extend_from_slice(data);
                payload.extend_from_slice(&[nonce; 8]);
                build_ext(0x24, ExtForm::BulkId6 { id: 0 }, seq, nonce, &payload)
            }
            Self::MacroCounts { slots, counts } => {
                let mut payload = Vec::with_capacity(9);
                payload.push(slots.wrapping_add(192));
                payload.extend_from_slice(counts);
                build_ext(0x27, ExtForm::BulkId6 { id: *slots }, seq, nonce, &payload)
            }
            Self::MacroHeader { slot, data } => {
                let mut payload = Vec::with_capacity(14);
                payload.push(*slot);
                payload.extend_from_slice(data);
                build_ext(0x27, ExtForm::BulkId6 { id: 0 }, seq, nonce, &payload)
            }
            Self::SkinHead {
                second_rgb,
                rgb,
                rgb2,
                id,
            } => {
                let mut payload = Vec::with_capacity(15);
                payload.push(0x06);
                payload.extend_from_slice(rgb);
                if *second_rgb {
                    payload.extend_from_slice(rgb2);
                }
                build_ext(0x24, ExtForm::BulkId6 { id: *id }, seq, nonce, &payload)
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn ping_is_five_bytes() {
        let mut seq = SeqState::new();
        let f = Command::Ping.build(&mut seq, 0x37);
        assert_eq!(f.cmd, 0x91);
        assert_eq!(f.payload.len(), 0);
        assert_eq!(f.wire_len(), 5);
    }

    #[test]
    fn device_info_variants() {
        let mut seq = SeqState::new();
        let f = Command::DeviceInfo { variant: 1 }.build(&mut seq, 1);
        assert_eq!(f.payload, vec![0x03, 0xDF, 0xA9, 0x01]);
        let f2 = Command::DeviceInfo { variant: 2 }.build(&mut seq, 1);
        assert_eq!(f2.payload, vec![0x03, 0xDF, 0xA9, 0x02]);
    }

    #[test]
    fn read_storage_offsets_by_192() {
        let mut seq = SeqState::new();
        let f = Command::ReadStorage { slot: 0 }.build(&mut seq, 0);
        assert_eq!(f.payload, vec![192]);
        let f = Command::ReadStorage { slot: 3 }.build(&mut seq, 0);
        assert_eq!(f.payload, vec![195]);
    }

    #[test]
    fn model_set_forces_seq_255() {
        let mut seq = SeqState::new();
        let f = Command::SetModel { packed: 0x2A }.build(&mut seq, 9);
        assert_eq!(f.seq, 255);
        assert_eq!(f.payload, vec![0x03, 0xDF, 0xAB, 0x2A]);
    }

    #[test]
    fn mode_switch_legacy_and_new_forms() {
        let mut seq = SeqState::new();
        let legacy = Command::ModeSwitch {
            slot: 2,
            model: None,
        }
        .build(&mut seq, 0);
        assert_eq!(legacy.payload, vec![0x02, 0x04, 0x02]);
        let new = Command::ModeSwitch {
            slot: 2,
            model: Some(0x15),
        }
        .build(&mut seq, 0);
        assert_eq!(new.payload, vec![0x03, 0x04, 0x02, 0x15]);
    }

    #[test]
    fn every_catalog_variant_builds_with_its_command_byte() {
        // Completeness: every Command variant must build; the wire cmd
        // bytes pinned per-family (Spec: PROTO-0004).
        let mut seq = SeqState::new();
        let cases: Vec<(Command, u8)> = vec![
            (Command::Ping, 0x91),
            (Command::DeviceInfo { variant: 1 }, 0x16),
            (Command::ReadStorage { slot: 0 }, 0x18),
            (Command::ConfigQuery { selector: 4 }, 0x1D),
            (Command::SetModel { packed: 5 }, 0x1D),
            (
                Command::ModeSwitch {
                    slot: 1,
                    model: None,
                },
                0x17,
            ),
            (
                Command::SendMode {
                    slot: 1,
                    model: None,
                },
                0x97,
            ),
            (Command::ModeSwitch6 { values: [1; 6] }, 0x17),
            (Command::ReadName { expect_len: 13 }, 0x90),
            (Command::ReadSetting { address: 7 }, 0x93),
            (Command::ReadButtonMap { offset: 3 }, 0x98),
            (Command::ReadLayout { index: 192 }, 0x9A),
            (Command::QueryA4 { param: 5 }, 0xA4),
            (Command::ReadTurbo { index: 2 }, 0xA5),
            (Command::ReadSlideScreen { index: 1 }, 0xA6),
            (
                Command::ReadMacro {
                    slot: 4,
                    second: Some(9),
                },
                0xA7,
            ),
            (Command::EditorOp { param: 1, mode: 2 }, 0xB0),
            (
                Command::OpByte {
                    cmd: OpCommand::B7,
                    param: 9,
                },
                0xB7,
            ),
            (Command::OpPair { a: 1, b: 2 }, 0xB5),
            (Command::BluetoothState, 0xA8),
            (Command::Leave, 0x1E),
            (Command::TestMode, 0x1C),
            (Command::Announce3DCount { count: 1 }, 0x1A),
            (Command::AnnounceTurboCount { count: 1 }, 0x25),
            (Command::AnnounceSlideCount { count: 1 }, 0x26),
            (Command::Config27Query, 0x1B),
            (Command::Config27Set { selector: 9 }, 0x1B),
            (
                Command::CastCalibration {
                    packed: [7, 1, 2, 3, 4, 0, 0, 0],
                },
                0x29,
            ),
            (
                Command::Connect {
                    variant: ConnectVariant::V3,
                    brand: OemBrand::Other,
                },
                0x1D,
            ),
        ];
        for (i, (cmd, want)) in cases.into_iter().enumerate() {
            let f = cmd.build(&mut seq, 0x11);
            assert_eq!(f.cmd, want, "case {i}: {cmd:?}");
            assert_eq!(f.to_bytes().len(), f.wire_len());
        }
    }

    #[test]
    fn bluetooth_state_payload() {
        let mut seq = SeqState::new();
        let f = Command::BluetoothState.build(&mut seq, 0);
        assert_eq!(f.cmd, 0xA8);
        assert_eq!(f.payload, vec![0x01, 0x01]);
    }

    #[test]
    fn mode_switch_uses_17_and_send_mode_uses_97() {
        let mut seq = SeqState::new();
        let a = Command::ModeSwitch {
            slot: 2,
            model: None,
        }
        .build(&mut seq, 0);
        assert_eq!(a.cmd, 0x17);
        assert_eq!(a.payload, vec![0x02, 0x04, 0x02]);
        let b = Command::SendMode {
            slot: 2,
            model: None,
        }
        .build(&mut seq, 0);
        assert_eq!(b.cmd, 0x97);
        assert_eq!(b.payload, vec![0x02, 0x04, 0x02]);
    }

    #[test]
    fn slot_reads_use_their_command_bytes() {
        let mut seq = SeqState::new();
        assert_eq!(
            Command::Announce3DCount { count: 3 }.build(&mut seq, 0).cmd,
            0x1A
        );
        assert_eq!(
            Command::AnnounceTurboCount { count: 3 }
                .build(&mut seq, 0)
                .cmd,
            0x25
        );
        assert_eq!(
            Command::AnnounceSlideCount { count: 3 }
                .build(&mut seq, 0)
                .cmd,
            0x26
        );
        assert_eq!(
            Command::Announce3DCount { count: 3 }
                .build(&mut seq, 0)
                .payload,
            vec![195]
        );
    }

    #[test]
    fn leave_and_test_mode_commands() {
        let mut seq = SeqState::new();
        let l = Command::Leave.build(&mut seq, 0);
        assert_eq!(l.cmd, 0x1E);
        assert_eq!(l.wire_len(), 8);
        let t = Command::TestMode.build(&mut seq, 0);
        assert_eq!(t.cmd, 0x1C);
        assert_eq!(t.payload, vec![0x02, 0xDF, 0xAB]);
    }

    #[test]
    fn connect_variants_and_oem_quirks() {
        use ConnectVariant::*;
        // Case 3 with the vivo/OPPO modern quirk: 0D 06 (reference a()).
        assert_eq!(
            connect_payload(V3, OemBrand::VivoOppoModern),
            vec![0x05, 0xDF, 0xAB, 0x00, 0x0D, 0x06]
        );
        // Case 3 on other brands keeps the base bytes.
        assert_eq!(
            connect_payload(V3, OemBrand::Other),
            vec![0x05, 0xDF, 0xAB, 0x00, 0x06, 0x02]
        );
        // Case 2 fixed regardless of brand.
        assert_eq!(
            connect_payload(V2, OemBrand::VivoOppoModern),
            vec![0x05, 0xDF, 0xAB, 0x00, 0x06, 0x05]
        );
        assert_eq!(
            connect_payload(Bare, OemBrand::Other),
            vec![0x02, 0xDF, 0xAB]
        );
    }

    #[test]
    fn ext_commands_build_expected_heads() {
        use crate::ext_header::ExtSeqState;
        let mut s = ExtSeqState::new();
        let f = ExtCommand::Bulk {
            cmd: 0x18,
            id: 0b101_100,
            data: vec![0x11, 0x22, 0x33, 0x44],
        }
        .build(&mut s, 0x37)
        .expect("builds");
        assert_eq!(&f[..4], &[0x18, 0x89, 0xD9, 0x37]);
        let f = ExtCommand::MacroSlot {
            slot: 3,
            macro_bytes: [0xA1, 0xA2, 0xA3, 0xA4, 0, 0, 0, 0],
        }
        .build(&mut s, 0x33)
        .expect("builds");
        // s0: byte1 = 1|01|01110; shared counter is at 2 here
        // (Bulk took 1), so byte2 = parity0|id_high4<<3|2 = 0x02.
        assert_eq!(&f[..4], &[0x27, 0xEE, 0x02, 0x33]);
        assert_eq!(f[4], 0xC3);
    }
}
