# Evidence 01 — Recon report (analysis of the reference app)

- **Date:** 2026-12-15 · **Tools:** jadx 1.5.7, androguard 4.1.4, custom
  ARSC/DEX parsers (scripts kept outside the repo)

All evidence below is stated in our own words. Where a vendor identifier
is named it is used descriptively for interoperability only.

## A. Package identity (EV-A-01..03)

- Application label "KeyLinker", package `com.pulsenet.inputset`,
  versionName 3.75, versionCode 375, minSdk 21, targetSdk 36, compileSdk 36.
- Kotlin application (kotlin/, kotlinx-coroutines, DebugProbesKt marker,
  okhttp3, AndroidX stack, Material). No native code, no Flutter/RN/Unity.
- Permissions: BLUETOOTH/BLUETOOTH_ADMIN (maxSdk 30), BLUETOOTH_SCAN
  (neverForLocation flag), BLUETOOTH_CONNECT, FOREGROUND_SERVICE(+CONNECTED_DEVICE),
  INTERNET/ACCESS_NETWORK_STATE/ACCESS_WIFI_STATE/CHANGE_NETWORK_STATE,
  SYSTEM_ALERT_WINDOW (overlay), POST_NOTIFICATIONS, storage/media-read,
  location (coarse+fine; scan support), one custom signature permission.
  **No USB permission, no NFC permission, no analytics SDK** (EV-G-02).
- `uses-feature android.hardware.bluetooth_le required=true`.
- Single launcher activity: `ConnectionActivity`. 20 activities, 3
  services (Bluetooth foreground service, NetService, floating-logo
  overlay service), 1 FileProvider. Full list in the Parity Matrix.

## B. Bluetooth / transport (EV-B-01..08)

- EV-B-01: connect via `connectGatt(autoConnect=false, callback,
  TRANSPORT_LE=2)` for SDK ≥ 23.
- EV-B-02: GATT command service `d7f010e0-660d-46e9-96c3-19c4148bdab5`;
  write char `d7f010e1-…`; notify char `d7f010e2-…` (write+notify pair).
- EV-B-03: OTA service `00010203-0405-0607-0809-0a0b0c0d1912`, char
  `00010203-0405-0607-0809-0a0b0c0d2b12` (write-no-response + read).
- EV-B-04: serialized command queue — one pending request; 20 ms drain
  tick; OTA takes over the link exclusively.
- EV-B-05: normal command writes use the characteristic's default write
  type; OTA data writes use write-without-response (property-checked
  against characteristic flags 0x04/0x08).
- EV-B-06: CCCD `00002902-…` subscribe on services-discovered.
- EV-B-07: OTA read-back verification reads the OTA characteristic.
- EV-B-08: MAC-prefix behaviour: `98:B6:ED:` auto-reconnect ×3 @50 ms +
  parallel device list; `98:B6:EC:` address remap before reconnect,
  `removeBond` via reflection on bond-loss; `98:B6:E9:` service-level
  reconnect; ACL_CONNECTED triggers 2 s-delayed auto-reconnect to the
  saved device address (persisted pref "address").

## C. Protocol (EV-C-01..07)

- EV-C-01: frame `[cmd][len][seq][rand][payload][ck]`; len = payload+5;
  pending requests keyed by seq byte; frames < 3 bytes dropped.
- EV-C-02: notification path — wire-decode → checksum verify (silent drop
  on mismatch) → dispatch by echoed seq; response container cmd 0x19.
- EV-C-03: device identity model: vid/pid strings (e.g. `1001`/`0001`),
  OEM-branded device names (e.g. one branded "THUNDEROBOT" name),
  `currentModel` byte, storage model byte, device type 8/9 branches,
  `is_new_2_ver` (2 = host family) capability flag; cast type + cast x/y
  ratio bytes in device-info response.
- EV-C-04: wire codec (PROTO-0003) applied on both directions; constants
  in three tables; **decompiler symbolization of small ints as AndroidX
  styleable constants is unreliable** — see EV-D-01 for the ground-truth
  method (this affected our first table reconstruction and is documented to
  prevent repeats).
- EV-C-05: builder function inventory (cmd IDs of PROTO-0004) incl. model
  byte forced into seq=255 for model-set frames; storage slots +192
  offset in payload; ABXY-switch helper; storage list `03 DF AB 10`.
- EV-C-06: OEM quirk table (vivo/OPPO ≤ SDK 27 vs >, Xiaomi/Redmi, meizu,
  OASYS) patching payload bytes 4/5 of config frames; device-type 8/0
  legacy payload shape for mode commands.
- EV-C-07: button data frames cmd 0x1F (20-byte frames; byte[6]==0x5C
  discriminator between two layouts of button data); save confirm 0x20;
  ready acks 0x21/0x23; async 0x28.

## D. Codec ground truth (EV-D-01..03)

- EV-D-01: the three constant tables were extracted from the DEX
  `fill-array-data-payload` instructions of the codec class constructor
  (256/15/40 entries). The checksum table is a permutation of 0..=255 and
  is *not* a standard named CRC (checked exhaustively over all 256
  polynomials in both MSB and reflected forms).
- EV-D-02: checksum update `state = T[state ^ byte]`, init 0 (verified
  against bytecode: `xor-int/2addr` + `aget`).
- EV-D-03: wire codec arithmetic (±154/155/173/191/219 constants, pad
  selection bit = bit 1 of encoded byte 3).

## E. OTA (EV-E-01..04)

- EV-E-01: 20-byte packets: LE16 chunk index, ≤16-byte chunk (0xFF-padded
  to the 18-byte span), LE16 CRC-16 (reflected poly 0xA001, init 0xFFFF)
  over bytes 0..18; total chunks = ceil(len/16).
- EV-E-02: read-back verify every 128 bytes ((count*16) % 128 == 0); END
  frame carries last chunk index + its bitwise complement.
- EV-E-03: control frames `00 FF` (prepare), `01 FF` (start), END as
  specified in PROTO-0006.
- EV-E-04: catalogue model (fields incl. `mdf` md5 key), MD5 check before
  transfer; two OTA activities in the reference (two product lines).

## F. Mapping / profiles (EV-F-01..02)

- EV-F-01: CK layout uploader packs controls into 24-bit bitfields split
  into three bytes, coordinates divided by 5, 5-byte records, 15-byte
  cells per frame, block-index headers (extended seq forms); macro
  container: 8 per-button macro bytes per frame; macro streams use
  `p()/I()` headers.
- EV-F-02: reference stores profiles as Java-serialized ArrayLists
  (Base64 in SharedPreferences) — not a portable format; we do not copy it.

## G. Cloud (EV-G-01..02)

- EV-G-01: endpoint table of PROTO-0008 (host `gpcloud.smart-one.cn`,
  `g/admin/*` paths, param names, JSON envelope).
- EV-G-02: no analytics/advertising SDK in the analysed build; IP-echo
  services are called for client-IP discovery (used as `ip` catalogue
  param).

## H. Feature inventory sources

- 534 English string resources dumped (feature copy: storages, joystick/
  trigger/motor/lighting/NFC/EQ/macro/turbo/press-gun/sensor pages, cast
  calibration, cloud share, factory reset, OTA, key test, help texts with
  full usage instructions), used to build `docs/parity/PARITY_MATRIX.md`.
- assets/: per-language help HTML for the two editor lines and touch
  mapping, agreements, help images.

## Open items

See `docs/status/UNKNOWNS.md`.
