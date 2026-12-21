//! Latin-1 byte-to-text conversion for QVM names and string literals.

/// Decodes bytes using one Unicode code point per Latin-1 byte.
pub(crate) fn decode_latin_text(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());

    for byte in bytes {
        text.push(char::from(*byte));
    }

    text
}
