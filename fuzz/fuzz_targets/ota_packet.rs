#![no_main]
//! Fuzz the OTA packet builder: chunking and CRC must never panic for any
//! image/index pair.

use libfuzzer_sys::fuzz_target;

fuzz_target!(|(data, index): (Vec<u8>, usize)| {
    if let Ok(pkt) = hl_firmware::ota_packet(&data, index % 32) {
        let crc = hl_firmware::ota_crc16(&pkt[..18]);
        assert_eq!(pkt[18], (crc & 0xFF) as u8);
        assert_eq!(pkt[19], ((crc >> 8) & 0xFF) as u8);
    }
    let _ = hl_firmware::ota_end_frame(u16::try_from(index % 4096).unwrap_or(0));
});
