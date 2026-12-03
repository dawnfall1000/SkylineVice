//! Source of truth for edits admitted to the retail recurring apply.
//! Offsets are relative to the live collection (app+0xC18), not PE RVAs.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub key: &'static str,
    pub offset: usize,
    pub bytes: usize,
    pub choices: &'static [u32],
    pub pro: u32,
}

pub const FIELDS: &[Field] = &[
    // Settings suffix 03F7420E/0x03F7426D guard the unsigned table selectors.
    Field {
        key: "advancedGraphics.treeQuality",
        offset: 0x174,
        bytes: 4,
        choices: &[0, 1, 2, 3],
        pro: 1,
    },
    Field {
        key: "advancedGraphics.imposterQuality",
        offset: 0x17c,
        bytes: 4,
        choices: &[0, 1, 2, 3],
        pro: 1,
    },
    // 03F73E27 invokes the engine's AA apply, 029932E0 publishes the one-byte flag.
    Field {
        key: "advancedGraphics.sharpenEnabled",
        offset: 0x15c,
        bytes: 1,
        choices: &[0, 1],
        pro: 1,
    },
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub requires_pro: bool,
    pub values: Vec<(&'static str, u32)>,
}

impl Request {
    pub fn validated(&self) -> Option<Vec<(&'static Field, u32)>> {
        let mut offsets = std::collections::BTreeSet::new();
        self.values
            .iter()
            .map(|(key, value)| {
                let field = FIELDS.iter().find(|f| f.key == *key)?;
                (field.choices.contains(value)
                    && offsets.insert(field.offset)
                    && (!self.requires_pro || *value == field.pro))
                    .then_some((field, *value))
            })
            .collect()
    }
}
