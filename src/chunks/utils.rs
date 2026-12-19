use crate::chunks::sections::BlockState;

pub(crate) fn unpack_value(value: i64, offset: u8, bits_per_value: u8) -> u64 {
    let mask = (1 << bits_per_value) - 1;
    let shift = bits_per_value*offset;
    debug_assert!(shift <= u64::BITS as u8 - bits_per_value, "offset too high");
    return (value as u64 & (mask << shift)) >> shift
}

pub(crate) fn calculate_bits_per_block<'a>(palette: &[BlockState<'a>]) -> u8 {
    let x = palette.len() - 1;
    // TODO: Is this really the fastest way to do it?
    ((x.checked_ilog2().unwrap_or(0) + 1) as u8).max(4)
}

pub(crate) fn get_index_offset_form(i: u16, bits_per_value: u8, packed_bits: u8) -> (usize, u8) {
    let values_per_long = packed_bits / bits_per_value;
    let index = i as usize / values_per_long as usize;
    let offset = (i % values_per_long as u16) as u8;
    (index, offset)
}
