//! Identity retained from the depth material candidate through each pass.
//! The material and bounds belong to the source geometry. 0009B404..040A
//! zero-extends the selected index before 0009BB22..34 loads the draw geometry
//! from [model+8][output_index]. Keep those identities separate.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    pub proxy: usize,
    pub drawable: usize,
    pub model: usize,
    pub material: usize,
    pub source_geometry: usize,
    pub source_index: u16,
    pub output_index: u32,
}
