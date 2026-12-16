# Spec: PROTO-0004 — Command catalogue (v1, partial semantics)

- **Status:** DRAFT — command IDs and payload shapes are evidenced; the
  semantic names marked (?) are inferred from call sites and need hardware
  confirmation.
- **Evidence:** EV-C-01, EV-C-02, EV-C-05, EV-C-06, EV-C-07

## Summary

Commands are frame payload constructors keyed by the frame `cmd` byte.
Responses arrive as notification frames with cmd `0x19` whose payload at
offset 4.. echoes/extends the request; the pending request is located by
the echoed `seq` byte and dispatched by the *request's* cmd (EV-C-02).

## Command IDs (frame byte 0)

| ID | Hex | Direction | Payload (plain bytes 4..) | Semantics (evidence) |
|---|---|---|---|---|
| 22 | 0x16 | app→dev | `03 DF A9 01` / `03 DF A9 02` | device-info query, variant 1/2 (EV-C-05) |
| 23 | 0x17 | app→dev | `02 04 s` or `03 04 s m` | switch mode/storage slot `s`, incl. model byte on new firmwares |
| 24 | 0x18 | app→dev | `c0+192` | read storage slot `c` (EV-C-05) |
| 25 | 0x19 | dev→app | response container | see "Response frames" |
| 26 | 0x1A | app→dev | ext. | write bulk block (macro/CK layouts, H/I header) |
| 27 | 0x1B | app→dev | `03 DF AB v` | set/query config value `v` (0xDFAB space) |
| 28 | 0x1C | app→dev | `02 DF AC` | config query variant (0xDFAC space) |
| 29 | 0x1D | app→dev | see below | model/storage negotiation subcommands |
| 30 | 0x1E | app→dev | `02 DF AC` | config query variant |
| 31 | 0x1F | dev→app | button data | 20-byte frames: `byte[6]==0x5C` selects layout data (m) vs button-state (l) handlers (EV-C-07) |
| 32 | 0x20 | dev→app | — | save/apply confirm; triggers "read storage" flow |
| 33 | 0x21 | dev→app | — | connection/handshake ack ("device ready"); first frame after subscribe |
| 35 | 0x23 | dev→app | — | readiness ack (new firmwares), begins capability exchange |
| 36 | 0x24 | app→dev | ext. | bulk block write (H/I header, u0/x0 15-byte cell format) |
| 37 | 0x25 | app→dev | bulk | streamed macro block with p()/I() headers |
| 38 | 0x26 | app→dev | ext. | bulk block write (H/I header) |
| 39 | 0x27 | app→dev | ext. | macro data write (H/I header, 8×button macro cells) |
| 40 | 0x28 | dev→app | — | dispatched to x0() (EV-C-02) |
| 41 | 0x29 | app→dev | cast-calibration block | screen-projection calibration, seq captured as CalibrationCastSerial |
| 49 | 0x31 | app→dev | bulk | macro stream block A (o0) |
| 50 | 0x32 | app→dev | bulk | macro stream block B (q0) |
| 51 | 0x33 | app→dev | bulk | macro stream block C (n0) |
| 52 | 0x34 | app→dev | bulk | macro stream block D (p0) |
| 53 | 0x35 | app→dev | bulk | CK layout stream block (m0) |
| 54 | 0x36 | app→dev | bulk | macro stream block E (k0) |
| 55 | 0x37 | app→dev | bulk | macro stream block F (l0) |
| 144 | 0x90 | app→dev | `v` | set 1-byte setting `v` (EV-C-05) |
| 145 | 0x91 | app→dev | — | handshake ping (len 5). REPLY = the device-profile block (`b1.S0`): `vidH vidL pidH pidL verMaj verMin [flags]` — vid/pid as padded hex pairs (`1001`), display version unpadded-major + `.` + padded-minor (`1.03`), OTA query form 4-digit (`0103`); flags byte bits: class = 7-5, sensor = 4, model = 3-0 (class 2 + model 0/7/8 → `is_new_2_ver` 1, class 2 otherwise → 2) |
| 147 | 0x93 | app→dev | `v` | set 1-byte setting (motor page) |
| 151 | 0x97 | app→dev | `02 04 s` / `03 04 s m` | send mode (发送模式) — storage switch |
| 152 | 0x98 | app→dev | `v` | set 1-byte setting |
| 154 | 0x9A | app→dev | `v` | set 1-byte setting (trigger page) |
| 164 | 0xA4 | app→dev | `v` | set 1-byte setting |
| 165 | 0xA5 | app→dev | `v` | set 1-byte setting (query variant) |
| 166 | 0xA6 | app→dev | `v` | set 1-byte setting |
| 167 | 0xA7 | app→dev | `v` or `v w` | set 1–2 byte settings (lighting/motors) |
| 168 | 0xA8 | app→dev | `01 01` | apply/commit (EV-C-05) |
| 176 | 0xB0 | app→dev | `a b` | settings write pair (subtype-tagged responses) |
| 177 | 0xB1 | app→dev | `v` | set 1-byte setting |
| 178 | 0xB2 | app→dev | `v` | set 1-byte setting |
| 179 | 0xB3 | app→dev | `v` | set 1-byte setting |
| 180 | 0xB4 | app→dev | `v` | set 1-byte setting |
| 181 | 0xB5 | app→dev | `a b` | settings write pair |
| 182 | 0xB6 | app→dev | `v` | set 1-byte setting |
| 183 | 0xB7 | app→dev | `v` | set 1-byte setting |

### cmd 0x1D (29) subcommands (payload bytes 4..)

| Payload | Meaning |
|---|---|
| `02 DF AB` | query current config |
| `03 DF AB v` | query config value `v` |
| `05 DF AB 00 a b` | set config pair `a,b` (values 0/6/5, 0/10/2, 0/2/6, 0/2/14, 0/10/3 observed; OEM-quirk-adjusted for vivo/OPPO/Redmi/meizu — EV-C-06) |
| `03 DF AB v` where `v = ("0000" + slotBits + modelBits)` | set current model/storage; seq forced to 255 for this frame (EV-C-05) |
| `03 DF AB 10` | storage-list refresh |

### cmd 0x97 / 0x17 mode payload

`02 04 s` for firmware device-type 8 or 0 (legacy shape), `03 04 s m` for
others, where `m` is the negotiated model byte (EV-C-06).

## Response frames

All device→app *protocol responses* observed so far use cmd `0x19` with the
request's `seq` in byte 2:

- length 8: payload `[.., b7]` — bare ack (`receiveResponse = 0`)
- length 9, byte 7 == currentModel: model confirmation (`receiveResponse = 1`)
- length > 9, byte 7 == currentModel: extended model report

Async (non-request) notifications use `0x21`/`0x23` (ready), `0x1F`
(button/layout data), `0x20` (save confirm), `0x28`.

## Test vectors

`crates/hl-protocol/tests/vectors/commands.json` carries one vector per
builder we implement, generated from an independent implementation of this
spec (method: re-derive the reference builder functions and compare byte
arrays for a grid of parameter values).

## Open questions

1. Exact semantic names for cmds 0x90–0xB7 (which setting each one targets)
   — needs live device + settings-screen traffic capture (U-2).
2. The 0xDFAB/0xDFAC "config space" byte meanings (U-2).
3. Whether cmd 0x28 responses carry a payload (EV-C-02 shows dispatch only).

## Risks

- Semantic mapping errors would produce correct-looking frames with wrong
  device effects; every (?) name is flagged in code docs until hardware
  confirmation.
