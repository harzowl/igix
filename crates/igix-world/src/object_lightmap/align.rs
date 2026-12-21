//! Dimension-guided alignment of predicted ref slots to archive `.olm` refs.

use super::olm::PageDimensions;

/// Archive ref index paired with its decoded page dimensions.
pub(super) struct ArchiveRef {
    /// Original ref suffix stored in the archive entry name.
    pub(super) index: u32,

    /// Page dimensions in page order.
    pub(super) dimensions: Vec<PageDimensions>,
}

/// Aligns predicted model page dimensions with archive ref page dimensions.
pub(super) fn align_refs(
    slot_dims: &[Vec<PageDimensions>],
    refs: &[ArchiveRef],
) -> Vec<Option<u32>> {
    let mut mapping = vec![None; slot_dims.len()];
    let mut used_refs = vec![false; refs.len()];

    if slot_dims.is_empty() || refs.is_empty() {
        return mapping;
    }

    let table = common_subsequence_table(slot_dims, refs);
    let mut slot_index = 0;
    let mut ref_index = 0;

    while slot_index < slot_dims.len() && ref_index < refs.len() {
        let equal = slot_dims[slot_index] == refs[ref_index].dimensions;

        if equal && table[slot_index][ref_index] == 1 + table[slot_index + 1][ref_index + 1] {
            mapping[slot_index] = Some(refs[ref_index].index);
            used_refs[ref_index] = true;
            slot_index += 1;
            ref_index += 1;
        } else if table[slot_index + 1][ref_index] >= table[slot_index][ref_index + 1] {
            slot_index += 1;
        } else {
            ref_index += 1;
        }
    }

    pair_unmatched_runs(slot_dims, refs, &used_refs, &mut mapping);

    mapping
}

/// Builds suffix longest-common-subsequence lengths over page dimensions.
fn common_subsequence_table(
    slot_dims: &[Vec<PageDimensions>],
    refs: &[ArchiveRef],
) -> Vec<Vec<u32>> {
    let mut table = vec![vec![0_u32; refs.len() + 1]; slot_dims.len() + 1];

    for slot_index in (0..slot_dims.len()).rev() {
        for ref_index in (0..refs.len()).rev() {
            table[slot_index][ref_index] = if slot_dims[slot_index] == refs[ref_index].dimensions {
                table[slot_index + 1][ref_index + 1] + 1
            } else {
                table[slot_index + 1][ref_index].max(table[slot_index][ref_index + 1])
            };
        }
    }

    table
}

/// Pairs displaced model chains whose exact page-dimension runs moved.
fn pair_unmatched_runs(
    slot_dims: &[Vec<PageDimensions>],
    refs: &[ArchiveRef],
    used_refs: &[bool],
    mapping: &mut [Option<u32>],
) {
    let mut ref_start = 0;

    while ref_start < refs.len() {
        if used_refs[ref_start] {
            ref_start += 1;
            continue;
        }

        let mut ref_end = ref_start + 1;

        while ref_end < refs.len() && !used_refs[ref_end] {
            ref_end += 1;
        }

        pair_run(slot_dims, &refs[ref_start..ref_end], mapping);
        ref_start = ref_end;
    }
}

/// Matches one unmatched ref run to an identical unused slot slice.
fn pair_run(
    slot_dims: &[Vec<PageDimensions>],
    ref_run: &[ArchiveRef],
    mapping: &mut [Option<u32>],
) {
    let length = ref_run.len();

    if length > slot_dims.len() {
        return;
    }

    for start in 0..=slot_dims.len() - length {
        let available = (start..start + length).all(|index| mapping[index].is_none());
        let matching =
            (0..length).all(|offset| slot_dims[start + offset] == ref_run[offset].dimensions);

        if available && matching {
            for (offset, archive_ref) in ref_run.iter().enumerate() {
                mapping[start + offset] = Some(archive_ref.index);
            }

            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ArchiveRef, align_refs};
    use crate::object_lightmap::olm::PageDimensions;

    fn dims(width: u32, height: u32) -> Vec<PageDimensions> {
        vec![PageDimensions::new(width, height)]
    }

    fn reference(index: u32, width: u32, height: u32) -> ArchiveRef {
        ArchiveRef {
            index,
            dimensions: dims(width, height),
        }
    }

    #[test]
    fn align_refs_pairs_reordered_dimension_runs() {
        let slots = vec![dims(16, 1), dims(64, 1), dims(32, 1)];
        let refs = vec![
            reference(7, 64, 1),
            reference(8, 32, 1),
            reference(9, 16, 1),
        ];
        let mapping = align_refs(&slots, &refs);

        assert_eq!(mapping, vec![Some(9), Some(7), Some(8)]);
    }

    #[test]
    fn align_refs_skips_unrelated_extra_archive_refs() {
        let slots = vec![dims(16, 1), dims(16, 1)];
        let refs = vec![
            reference(1, 8, 1),
            reference(2, 16, 1),
            reference(3, 2, 1),
            reference(4, 16, 1),
        ];
        let mapping = align_refs(&slots, &refs);

        assert_eq!(mapping, vec![Some(2), Some(4)]);
    }
}
