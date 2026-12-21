//! Raw QVM header word components in file order.

/// Identifier and offset-table layout in a QVM header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeaderFieldsIdentifier {
    /// Byte offset of the identifier offset table at header offset 12.
    pub identifier_table_offset: u32,

    /// Byte offset of the identifier data block at header offset 16.
    pub identifier_data_offset: u32,

    /// Identifier offset-table byte length at header offset 20.
    pub identifier_table_byte_len: u32,

    /// Identifier data-block byte length at header offset 24.
    pub identifier_data_byte_len: u32,
}

/// String table offsets and byte lengths in a QVM header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeaderFieldsString {
    /// Byte offset of the string offset table at header offset 28.
    pub string_table_offset: u32,

    /// Byte offset of the string data block at header offset 32.
    pub string_data_offset: u32,

    /// String offset-table byte length at header offset 36.
    pub string_table_byte_len: u32,

    /// String data-block byte length at header offset 40.
    pub string_data_byte_len: u32,
}

/// Code section offset and size in a QVM header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeaderFieldsCode {
    /// Byte offset of the decoded code section at header offset 44.
    pub code_offset: u32,

    /// Encoded instruction stream length at header offset 48.
    pub code_size: u32,
}

/// QVM header magic, version, layout identifier and default stack and global sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeaderFieldsCore {
    /// Root magic word stored at header offset 0.
    pub magic: u32,

    /// Format version word stored at header offset 4.
    pub version: u32,

    /// Layout field word stored at header offset 8.
    pub layout_field: u32,

    /// Default stack word count at header offset 52.
    pub stack_words_default: u32,

    /// Default globals word count at header offset 56.
    pub globals_words_default: u32,
}

/// Raw little-endian words from one QVM v8 header in file order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QvmHeaderFields {
    /// QVM header magic, version, layout identifier and default stack and global sizes.
    pub core: QvmHeaderFieldsCore,

    /// Identifier and offset-table layout in a QVM header.
    pub identifier: QvmHeaderFieldsIdentifier,

    /// String table offsets and byte lengths in a QVM header.
    pub string: QvmHeaderFieldsString,

    /// Code section offset and size in a QVM header.
    pub code: QvmHeaderFieldsCode,
}
