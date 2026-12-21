//! Group-B morph reference resolution for terrain geometry blocks.

use crate::terrain::source::GeometryBlockData;

impl GeometryBlockData {
    /// Resolves group-B reference indices from the packed block words.
    ///
    /// Boundary references are kept as authored: rewriting them to another corner
    /// can collapse different triangles onto the same coarse corner and leave
    /// overlapping or reversed coarse geometry during LOD morphing.
    pub(super) fn resolve_references(&self, group_a_count: usize) -> Vec<Option<usize>> {
        self.vertices
            .iter()
            .map(|vertex| {
                vertex
                    .reference
                    .map(usize::from)
                    .filter(|reference| *reference < group_a_count)
            })
            .collect()
    }
}
