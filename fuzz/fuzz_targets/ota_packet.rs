#![no_main]
//! Fuzz the OTA packet builder: chunking and CRC must never panic for any
//! image/index pair (index taken from the first two input bytes, LE).

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() < 3 {
        return;
    }
    let index = usize::from(u16::from_le_bytes([data[0], data[1]]));
    let image = &data[2..];
    if let Ok(pkt) = hl_firmware::ota_packet(image, index) {
        let crc = hl_firmware::packet::ota_crc16(&pkt[..18]);
        assert_eq!(pkt[18], (crc & 0xFF) as u8);
        assert_eq!(pkt[19], ((crc >> 8) & 0xFF) as u8);
    }
    let _ = hl_firmware::ota_end_frame(index as u16);
});
