use crate::chunks::sections::BlockState;

/// Retrieves a value from a packed i64.
/// Used for various compressed arrays in MCAnvil.
/// Packed values can be thought of as using little endian format,
/// that is, the value with the lowest offset is stored in the last bits of the value.
/// 
/// `value` is the packed number we want to extract a value from. 
/// `bits_per_value` is the amount of bits used for a single value.
/// `offset` is the offset **in increments** from the last position.
pub(crate) fn unpack_value(value: i64, offset: u8, bits_per_value: u8) -> u64 {
    let mask = (1 << bits_per_value) - 1;
    let shift = bits_per_value*offset;
    debug_assert!(shift <= u64::BITS as u8 - bits_per_value, "offset too high");
    return (value as u64 & (mask << shift)) >> shift
}

/// Calculate how many bits are required to represent a block state in this palette.
pub(crate) fn calculate_bits_per_block<'a>(palette: &[BlockState<'a>]) -> u8 {
    let x = palette.len() - 1;
    // TODO: Is this really the fastest way to do it?
    ((x.checked_ilog2().unwrap_or(0) + 1) as u8).max(4)
}

/// Get the index into a packed integer array
/// and the offset of the targeted unpacked value.
/// The return values of this function can be used directly in [`unpack_value`].
/// 
/// `i` is the index into the equivalent unpacked array.
/// `bits_per_value` is the number of bits used for a single unpacked value.
/// `packed_bits` is the number of bits of an element in the packed array.
/// Usually this is 64 bits.
pub(crate) fn get_index_offset_form(i: u16, bits_per_value: u8, packed_bits: u8) -> (usize, u8) {
    let values_per_long = packed_bits / bits_per_value;
    let index = i as usize / values_per_long as usize;
    let offset = (i % values_per_long as u16) as u8;
    (index, offset)
}
