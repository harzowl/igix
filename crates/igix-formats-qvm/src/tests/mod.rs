//! Unit and hostile-input tests for QVM v8 decoding.

use igix_test_support::write_u32_le;

mod hostile;
mod malformed;
mod opcodes;

const HEADER_SIZE: usize = 60;

fn build_table(entries: &[&[u8]]) -> (Vec<u8>, Vec<u8>) {
    let mut table = Vec::with_capacity(entries.len() * 4);
    let mut data = Vec::new();

    for entry in entries {
        table.extend_from_slice(&(data.len() as u32).to_le_bytes());
        data.extend_from_slice(entry);
        data.push(0);
    }

    (table, data)
}

fn build_qvm_raw(code: &[u8], identifiers: &[&[u8]], strings: &[&[u8]]) -> Vec<u8> {
    let (identifier_table, identifier_data) = build_table(identifiers);
    let (string_table, string_data) = build_table(strings);
    let identifier_table_offset = HEADER_SIZE;
    let identifier_data_offset = identifier_table_offset + identifier_table.len();
    let string_table_offset = identifier_data_offset + identifier_data.len();
    let string_data_offset = string_table_offset + string_table.len();
    let code_offset = string_data_offset + string_data.len();
    let mut bytes = vec![0_u8; code_offset];

    bytes[0..4].copy_from_slice(b"LOOP");
    write_u32_le(&mut bytes, 4, 8);
    write_u32_le(&mut bytes, 8, 5);
    write_u32_le(&mut bytes, 12, identifier_table_offset as u32);
    write_u32_le(&mut bytes, 16, identifier_data_offset as u32);
    write_u32_le(&mut bytes, 20, identifier_table.len() as u32);
    write_u32_le(&mut bytes, 24, identifier_data.len() as u32);
    write_u32_le(&mut bytes, 28, string_table_offset as u32);
    write_u32_le(&mut bytes, 32, string_data_offset as u32);
    write_u32_le(&mut bytes, 36, string_table.len() as u32);
    write_u32_le(&mut bytes, 40, string_data.len() as u32);
    write_u32_le(&mut bytes, 44, code_offset as u32);
    write_u32_le(&mut bytes, 48, code.len() as u32);
    bytes[identifier_table_offset..identifier_data_offset].copy_from_slice(&identifier_table);
    bytes[identifier_data_offset..string_table_offset].copy_from_slice(&identifier_data);
    bytes[string_table_offset..string_data_offset].copy_from_slice(&string_table);
    bytes[string_data_offset..code_offset].copy_from_slice(&string_data);
    bytes.extend_from_slice(code);

    bytes
}

fn build_qvm(code: &[u8], identifiers: &[&str], strings: &[&str]) -> Vec<u8> {
    let identifiers: Vec<&[u8]> = identifiers.iter().map(|entry| entry.as_bytes()).collect();
    let strings: Vec<&[u8]> = strings.iter().map(|entry| entry.as_bytes()).collect();

    build_qvm_raw(code, &identifiers, &strings)
}
