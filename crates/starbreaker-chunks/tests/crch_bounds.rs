//! Synthetic CrCh files exercising out-of-line tables and invalid payload ranges.
use starbreaker_chunks::ChunkFile;

#[test]
fn follows_table_offset_and_validates_payload_before_exposing_it() {
    // Payload before the table. Neither its type nor its position is implicit.
    let mut bytes = b"CrCh".to_vec();
    for word in [0x746u32, 1, 20, 0xdeadbeef, 7, 1, 4, 16] {
        bytes.extend(word.to_le_bytes());
    }
    let ChunkFile::CrCh(file) = ChunkFile::from_bytes(&bytes).unwrap() else {
        panic!("expected CrCh")
    };
    assert_eq!(file.chunks()[0].chunk_type, 7);
    assert_eq!(
        file.chunk_data(&file.chunks()[0]),
        &0xdeadbeefu32.to_le_bytes()
    );
    bytes[32..].copy_from_slice(&35u32.to_le_bytes());
    assert!(ChunkFile::from_bytes(&bytes).is_err());
    bytes[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(ChunkFile::from_bytes(&bytes).is_err());
}
