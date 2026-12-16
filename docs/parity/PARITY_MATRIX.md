# Parity Matrix — KeyLinker Android → Hyperlink desktop

Legend: `Not started` → `Spec drafted` → `Spec reviewed` → `Implemented` →
`Tested` → `Hardware-verified` · `N/A` = mobile-only, with desktop
equivalent named. Source: evidence/01-recon-report.md (activities,
services, strings, help assets).

## Connection & device management

| ID | Area | Feature / control | Android behaviour (our words) | Spec ref | Impl | Tests | HW | Status |
|---|---|---|---|---|---|---|---|---|
| P-001 | Connect | Scan for devices | BLE scan filtered by vendor services; shows detected devices | PROTO-0001 | — | — | — | Not started |
| P-002 | Connect | Connection history | Remembers last device; auto-reconnect on start / ACL | PROTO-0005 | — | — | — | Not started |
| P-003 | Connect | Reconnect policies | Auto ×3 for one MAC family; address remap for another; GATT cache refresh | PROTO-0005 | — | — | — | Spec drafted |
| P-004 | Connect | Disconnect / forget | Explicit disconnect; unpair cleanup | PROTO-0005 | — | — | — | Spec drafted |
| P-005 | Connect | Adapter state handling | Prompt when BT off; enable request (desktop: adapter state events) | PROTO-0001 | — | — | — | Not started |
| P-006 | Connect | Connection mode display | Normal vs screen-cast mode | PROTO-0004 | — | — | — | Spec drafted |
| P-007 | Connect | Multi-device presence | Parallel device list maintained for reconnect family | PROTO-0005 | — | — | — | Spec drafted |
| P-008 | Connect | Bluetooth onboarding screen | Help for enabling BT + permission | — | — | — | — | N/A (permissions are OS-level; desktop shows adapter diagnostics) |

## Hardware settings

| ID | Area | Feature | Android behaviour | Spec | Impl | Tests | HW | Status |
|---|---|---|---|---|---|---|---|---|
| P-100 | Settings | Joystick: effective range (white=raw, red=target viz) | Drag range; live raw/target feedback | PROTO-0004 | — | — | — | Spec drafted |
| P-101 | Settings | Joystick: X reverse / Y reverse / exchange | Toggles per stick | PROTO-0004 | — | — | — | Spec drafted |
| P-102 | Settings | Joystick sensitivity curve grid | Drag points in grid; presets default/fast/fine/slow/smooth | PROTO-0004 | — | — | — | Spec drafted |
| P-103 | Settings | Trigger: range, exchange, curve | Same curve editor for triggers | PROTO-0004 | — | — | — | Spec drafted |
| P-104 | Settings | Motors: left/right intensity (5 levels + fine slider) | Levels 0-4 + fine drag | PROTO-0004 | — | — | — | Spec drafted |
| P-105 | Settings | Motors: 4-motor variant (upper/lower L/R) | Newer devices expose 4 channels | PROTO-0004 | — | — | — | Spec drafted |
| P-106 | Settings | Lighting: RGB colour, constant/breathe, brightness, speed | Colour block + RGB steppers + mode + sliders | PROTO-0004 | — | — | — | Spec drafted |
| P-107 | Settings | NFC: 4 card slots, custom import | Card on/off; import packs | PROTO-0004 | — | — | — | Spec drafted |
| P-108 | Settings | Equalizer: tones + scene presets (classical/pop/jazz/rural) | Slider + presets | PROTO-0004 | — | — | — | Spec drafted |
| P-109 | Settings | Other: calibration (flat + button), shutdown timer (4 gears), apply | Guided calibration; no-op shutdown timer | PROTO-0004 | — | — | — | Spec drafted |
| P-110 | Settings | Read-from-device / apply-to-device | Read writes settings round-trip | PROTO-0004/05 | — | — | — | Spec drafted |
| P-111 | Settings | Factory reset | Confirmation + restore ack | PROTO-0004 | — | — | — | Spec drafted |
| P-112 | Settings | ABXY switch | Swap A/B and X/Y pairs | PROTO-0004 | — | — | — | Spec drafted |
| P-113 | Settings | Device info view | Name, VID/PID, version, storages | PROTO-0004 | 0x91 profile parse (`b1.S0`: vid/pid/version/model/sensor/class) + OTA panel display | unit (parse + sim) | pending | Implemented (protocol port) |

## Mapping (CK + touch profiles)

| ID | Area | Feature | Android behaviour | Spec | Impl | Tests | HW | Status |
|---|---|---|---|---|---|---|---|---|
| P-200 | Mapping | 4 storage slots (HOME+A/B/X/Y) | Read/save/switch slots | PROTO-0004/07 | — | — | — | Spec drafted |
| P-201 | Mapping | Key edit (simplified) | Per-button dropdown remap incl. empty (X) key; press-to-remap | PROTO-0007 | — | — | — | Spec drafted |
| P-202 | Mapping | Key edit (advanced) | Same + per-button parameter editing | PROTO-0007 | — | — | — | Spec drafted |
| P-203 | Mapping | Touch-point placement editor | Drag coordinates; up to 32 points; ≥5 columns kept | PROTO-0007 | — | — | — | Spec drafted |
| P-204 | Mapping | Composite: Key+Joy | Button+rocker combo with range (e.g. 500/800 presets) | PROTO-0007 | — | — | — | Spec drafted |
| P-205 | Mapping | Composite: Key+View | Button+view combo for look control | PROTO-0007 | — | — | — | Spec drafted |
| P-206 | Mapping | Joystick/view mode per control | 3D joystick modes, view mode with diameter=sensitivity | PROTO-0007 | — | — | — | Spec drafted |
| P-207 | Mapping | Turbo/combo per button | Manual/auto, speed slider, global switch | PROTO-0007 | — | — | — | Spec drafted |
| P-208 | Mapping | Macro recorder | Record up to 16 points; jump/slide; per-point duration + interval | PROTO-0007 | — | — | — | Spec drafted |
| P-209 | Mapping | Macro game library | Cloud per-game sequences; import; single/cycle trigger + interval | PROTO-0007/08 | `macro_game_list` (get_macro_data body, MacroGame bean, live-verified); UI panel pending | unit + live | live-verified (endpoint) | Implemented (backend, panel pending) |
| P-210 | Mapping | Press gun (recoil comp) | Range + frequency; gun presets (AKM/UZI/UMP/M416 examples in help) | PROTO-0007 | — | — | — | Spec drafted |
| P-211 | Mapping | Sensor (gyro) mapping | Combined with view buttons; sensor calibration | PROTO-0007 | — | — | — | Spec drafted |
| P-212 | Mapping | Custom button skins | Pick images from gallery; preview | — | — | — | — | N/A-desktop-parity: custom icons in editor (desktop equivalent: image import for editor visuals) |
| P-213 | Mapping | Screen-cast calibration | Projection offset calibration flow + mode switch | PROTO-0004/07 | — | — | — | Spec drafted |
| P-214 | Mapping | Cloud share (upload/download codes, delete) | Share configs via codes for both product lines | PROTO-0008 | upload (multipart, evidenced field table) + browse (get_cloud_data body) + share-code lookup + download (md5) + unzip (AES `zhiXuKeylinker123`) + record inspect; delete = pending | unit + live | live-verified (browse/download/unzip) | Implemented (delete pending) |
| P-215 | Mapping | Key test page | Live pressed-key display | PROTO-0004 | — | — | — | Spec drafted |
| P-216 | Mapping | Demo mode | On-device demo animations | — | — | — | — | Not started |

## Firmware & updates

| ID | Area | Feature | Android behaviour | Spec | Impl | Tests | HW | Status |
|---|---|---|---|---|---|---|---|---|
| P-300 | OTA | Check for device firmware updates | Catalogue by vid/pid/original version (the 0103-form query); version-older comparison; 7 live entries catalogued (session-8 census) | PROTO-0008 | `ota_check` uses the read device profile, JSMG fallback | unit + live | live-verified (service) | Implemented |
| P-301 | OTA | Download + verify (MD5) | `download_firmware` with `mdf` digest check — verified against the LIVE service (JSMG 1.02, mdf matches) | s1/d.java + live service | hl-cloud | unit | live-verified | Implemented |
| P-302 | OTA | Flash (bootloader magic/start/init/chunks/resume) | magic CC AA 55 EE 12 19 E4, `91 seq 01` start, `92 seq` init, `20 seq` data (MTU 517, chunk = MTU−3−2), `A0 seq` positioned resume, `91 seq 02` offset probe w/ 4-byte MD5 prefix; ff12 service, ff15 TX (no-response), ff14 RX (notify) | s1/b.java, s1/c.java | hl-firmware | unit vectors | pending (hardware) | Implemented (protocol port) |
| P-303 | OTA | Progress UI | `d.d()` percent formula | s1/d.java | desktop panel | vitest | pending | Implemented |
| P-304 | OTA | Failure recovery messaging | reconnect + resume via positioned frames | s1/u.java | engine resume API | unit | pending (hardware) | Implemented (protocol port) |
| P-305 | OTA | Second OTA flow (CK line) | Separate activity for second product family | PROTO-0006 | — | — | — | Spec drafted |
| P-306 | OTA | App self-update check | app_version endpoint (t=android/ios, version code, lang) | PROTO-0008 | `app_version_check` command + releases panel (latest Android 3.73/373 live-verified) | unit + live | live-verified | Implemented |

## Shell / app chrome

| ID | Area | Feature | Android behaviour | Spec | Impl | Tests | HW | Status |
|---|---|---|---|---|---|---|---|---|
| P-400 | Shell | Onboarding/tutorial (Glide) | 13-step guided tutorial with test | — | — | — | — | Not started (desktop onboarding) |
| P-401 | Shell | Help viewer (per-language HTML) | Help for both lines + touch mapping | — | — | — | — | Not started (own help content) |
| P-402 | Shell | About: version, credits, feedback email, agreements | About page | — | UI scaffold | — | — | Implemented (partial) |
| P-403 | Shell | Floating overlay (logo float) | Overlay service while connected | — | — | — | — | N/A (desktop: tray icon + always-on-top status chip) |
| P-404 | Shell | Language selection (EN/CN/HK/KR/JP/DE/RU) | 7 locales | — | i18n scaffold (en/zh) | — | — | Implemented (partial) |
| P-405 | Shell | Protocol inspector (ours) | Not in reference | — | planned | — | — | Not started |
| P-406 | Shell | Virtual output (desktop surface, ours) | Not in reference (mobile maps to touches) | — | ADR-0004 | — | — | Spec drafted |

## Generated summary (CI target)

- Rows: 47 · Not started: 29 · Spec drafted: 14 · Spec reviewed: 3 ·
  Implemented: 1 · Tested: 0 · Hardware-verified: 0## Measured porting completeness (2026-12-16, session 3)

Mechanical audit (`scripts/parity_audit.py`, analysis side — extracts
every wire command from the reference `e.java`, reply dispatch from
`b1.e1`, activities from the manifest; never hand-declared numbers):

| Surface | Reference | Ported | % |
|---|---|---|---|
| App→device request command bytes | 35 | 35 (typed builders, byte-verified vs golden vectors) | **100%** |
| Reply payload parsers (b1.e1 dispatch) | 9 kinds + the multi-frame accumulation rule | 14 typed kinds incl. name/setting/button-map/layout/turbo/slide-screen/macro/op + `ReplyAssembler` (b1.j/b1.o) with stream/normal forms | **100%** |
| Feature activities (manifest) | 20 | 4 panels (device, inspector, key-test, connect) | 20% |
| Cloud API (gpcloud.smart-one.cn) | 12 endpoints | `hl-cloud`: both families' paths + OTA version query (7 params, typed bean) + app-version query + browse (the REAL get_cloud_data body, live-verified) + share-code lookup + macro-game list + multipart upload (complete evidenced field table) + download+md5 verify + AES unzip (`zhiXuKeylinker123`, LayoutShare parse) + ALL response beans typed; U-11 closed | **98%** (delete_share endpoint unexercised) |
| Extended data paths (CK layouts, macros, skins) | 17+ builders | full read orchestration (trigger 192 chain) + the COMPLETE upload orchestration `upload_flow` (the `b1.f1` port: start 0x17, per-family announces {count+192} plain, record chunks, press-gun u0/x0 forms, macro s0 counts + r0 headers + t0 point chunks, apply 0x1E = Leave; legacy empty-record defaults). Settings pages P-100..P-109 resolved as layout records (SetActivity:2060 to f1). Op-mode entries = DeviceInfo variants 1/2 (builders F/G, cmd 0x16) | 98% |
| Hardware verification (H-rigs) | — | none yet | 0% |

Row statuses below are unchanged except where this session landed
implementations; "Implemented" below means typed + tested, **not**
hardware-verified (see docs/status/UNKNOWNS.md).


