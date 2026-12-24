use crab_nbt::NbtTag;

use crate::{chunks::{
    sections::{BlockState, ChunkSection, SectionBlocks}, utils::{calculate_bits_per_block, unpack_value},
}, error::ChunkLoadError};

/// Iterates through the given raw section data and parses it
pub struct SectionIterator<I> {
    section_tags: I,
}
impl<I> SectionIterator<I> {
    pub(crate) fn new(section_tags: I) -> Self {
        SectionIterator {
            section_tags
        }
    }
}
impl<'a, I> Iterator for SectionIterator<I>
    where I: Iterator<Item = &'a NbtTag>
{
    type Item = Result<ChunkSection<'a>, ChunkLoadError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.section_tags.next().map(ChunkSection::from_tag)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.section_tags.size_hint()
    }
}
impl<'a, I> ExactSizeIterator for SectionIterator<I>
    where I: Iterator<Item = &'a NbtTag> + ExactSizeIterator
{
    fn len(&self) -> usize {
        self.section_tags.len()
    }
}

/// Iterator over all blocks in a section
/// in x-first, z-second, y-third order, starting from [0, 0, 0].
pub struct BlockIter<'a> {
    section: &'a SectionBlocks<'a>,
    values_returned: u16,
    bits_per_block: u8,
    array_index: usize,
    offset: u8,
}
impl<'a> BlockIter<'a> {
    /// Creates a new iterator starting from [0, 0, 0].
    pub(super) fn new(section: &'a SectionBlocks<'a>) -> Self {
        BlockIter {
            section,
            values_returned: 0,
            bits_per_block: calculate_bits_per_block(&section.palette),
            array_index: 0,
            offset: 0,
        }
    }

    /// Returns an iterator wrapping this one, which also yields the coordinate of block.
    pub fn with_coordinates(self) -> impl Iterator<Item = ([u8; 3], &'a BlockState<'a>)> {
        // FIXME: This breaks if the iterator is wrapped while it has partially started generating.
        self.enumerate().map(|(i, block)| {
            let x = (i % 16) as u8;

            let j = i / 16;
            let z = (j % 16) as u8;
            let y = (j / 16) as u8;
            ([x, y, z], block)
        })
    }
}
impl<'a> Iterator for BlockIter<'a> {
    type Item = &'a BlockState<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.values_returned += 1;
        let block_index;
        if self.section.data.is_empty() {
            block_index = if self.values_returned > 4096 {
                None
            } else {
                Some(0)
            };
        } else {
            block_index = self
                .section
                .data
                .get(self.array_index)
                .map(|value| unpack_value(*value, self.offset, self.bits_per_block) as usize);
            // TODO: Check this doesn't break
            self.offset += 1;
            if self.offset >= i64::BITS as u8 / self.bits_per_block {
                self.offset = 0;
                self.array_index += 1;
            }
        }
        block_index.map(|x| &self.section.palette[x])
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // TODO: Validate this against the iterator state
        (4096, Some(4096))
    }
}
