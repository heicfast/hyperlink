//! Sequence bytes and extended header forms (Spec: PROTO-0002).

/// Simple-form sequence generator (`K` in the reference codec).
///
/// Bit 7 alternates every frame; the low 7 bits are a counter mod 128.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeqState {
    counter: u32,
}

impl Default for SeqState {
    fn default() -> Self {
        Self::new()
    }
}

impl SeqState {
    /// Fresh state (counter 0; the first emitted seq is 1).
    #[must_use]
    pub fn new() -> Self {
        Self { counter: 0 }
    }

    /// Produce the next sequence byte.
    #[must_use]
    pub fn next_seq(&mut self) -> u8 {
        self.counter = self.counter.wrapping_add(1);
        if self.counter.is_multiple_of(2) {
            u8::try_from((self.counter % 128) + 128).unwrap_or(0)
        } else {
            u8::try_from(self.counter % 128).unwrap_or(0)
        }
    }

    /// Current counter value (for tests / state restoration).
    #[must_use]
    pub fn counter(&self) -> u32 {
        self.counter
    }
}

/// The extended header forms used for bulk/macro transfers
/// (Spec: PROTO-0002 "Extended header forms", functions H/I/p/r/D).
///
/// `model_bits` are two bits derived from the negotiated device model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtendedHeader {
    /// Two bits of the device model folded into length/seq bytes.
    pub model_bits: u8,
    /// 3-bit sub-counter for streamed blocks (function I/p/r).
    pub block_counter: u8,
}

impl ExtendedHeader {
    /// Build an extended header for a given model value.
    ///
    /// The reference derives the two bits from the model byte; the exact
    /// slice differs per builder (some use bits 0..2 of a 12-bit padded
    /// binary string of the model). We encode the *observable* part
    /// (the two header bytes) and keep model derivation at the builder
    /// level until hardware tests pin it (Unverified: UNKNOWNS U-2).
    #[must_use]
    pub fn new(model_bits: u8, block_counter: u8) -> Self {
        Self {
            model_bits: model_bits & 0x03,
            block_counter: block_counter & 0x07,
        }
    }

    /// Extended length byte (function `H`): `0x80 | model_bits << 5 |
    /// (len+5) & 0x1F`. Bit 7 set marks the extended form.
    #[must_use]
    pub fn length_byte(&self, payload_len: usize) -> u8 {
        let total = payload_len + 5;
        debug_assert!(
            total <= 0x1F,
            "extended length byte carries only 5 bits of length"
        );
        let total = u8::try_from(total).unwrap_or(0x1F) & 0x1F;
        0x80 | (self.model_bits << 5) | total
    }

    /// Extended sequence byte (function `I`): `toggle<<7 | model_bits<<3 |`
    /// (counter % 8).
    #[must_use]
    pub fn seq_byte(&self, toggle: bool, counter: u8) -> u8 {
        (u8::from(toggle) << 7) | (self.model_bits << 3) | (counter & 0x07)
    }

    /// Streamed-block length byte (function `p`):
    /// `(counter % 8) << 3 | (len+5) & 0x1F`.
    #[must_use]
    pub fn stream_length_byte(&self, payload_len: usize) -> u8 {
        let total = payload_len + 5;
        debug_assert!(
            total <= 0x1F,
            "streamed length byte carries only 5 bits of length"
        );
        let total = u8::try_from(total).unwrap_or(0x1F) & 0x1F;
        (self.block_counter << 3) | total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seq_alternates_high_bit() {
        let mut s = SeqState::new();
        let a = s.next_seq();
        let b = s.next_seq();
        let c = s.next_seq();
        assert_eq!(a, 1);
        assert_eq!(b, 128 + 2);
        assert_eq!(c, 3);
    }

    #[test]
    fn seq_wraps_at_128() {
        let mut s = SeqState::new();
        let mut last = 0u8;
        for _ in 0..300 {
            let v = s.next_seq();
            last = v;
        }
        assert_eq!(s.counter(), 300);
        assert_eq!(s.counter() % 128, 300 % 128);
        assert_ne!(last, 0);
    }

    #[test]
    fn extended_length_sets_marker_bit() {
        let h = ExtendedHeader::new(0b10, 0);
        let lb = h.length_byte(10);
        assert_eq!(lb & 0x80, 0x80);
        assert_eq!(lb & 0x60, 0b10 << 5);
        assert_eq!(lb & 0x1F, 15);
    }

    #[test]
    fn stream_length_packs_counter_and_len() {
        let h = ExtendedHeader::new(0, 0b101);
        let lb = h.stream_length_byte(3);
        assert_eq!(lb, (0b101 << 3) | 8);
    }
}
