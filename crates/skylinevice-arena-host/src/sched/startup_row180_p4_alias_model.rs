//! Row 180 census P4: decoded stock branch model of the transient texture-view
//! alias constructor `ConstructTextureViewOfExistingBacking` (ELF `01BC9780`).
//!
//! The cascade bank (`02F2DB00`, sixteen aliases), the C18 shadow atlas aux
//! (`0386B53C` through the `01BCA490` sibling) and the C19 shadow pool builder
//! (`01BC8CF0`) all hand stock-shaped keyed transient backings to this family.
//! This module owns no console resource. It states, from the original bytes,
//! which stock arm such a call takes so a native owner (or the first-boot
//! reader) can decide whether replaying the stock constructor is safe.
//!
//! Evidence limits: only the `01BC9780` body is decoded here. `01BCA490` shares
//! the same prefix (`01BCA4B9..01BCA4EF`, shell flags `0x214` instead of
//! `0x314`) but its tail was not decoded. The chained-node arm
//! (`01BC9E48`) is reported, not modelled. Pure functions: no engine calls, no
//! locks.

#![allow(dead_code)]

/// Planner node word at `backing+0x30`: low 3 bits tag, rest a link/pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    /// `[node]` low three bits; the alias path only proceeds for tag 2.
    pub(crate) tag: u8,
    /// `[node+0x11]`: pass index into the deferred slot array; `0xFF` = none.
    pub(crate) pass: u8,
    /// `[node+0x10]`: `1` selects the immediate console view arm.
    pub(crate) state: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AliasInputs {
    /// RDI == 0 (`01BC97A8`).
    pub(crate) backing_null: bool,
    /// `[backing+0x10] & 4` (`01BC97B1`).
    pub(crate) backing_flag4: bool,
    /// `[backing+0x30]` resolved to the head node; `None` when null.
    pub(crate) head: Option<Node>,
    /// The head word's link bits (`word & !7`) are nonzero.
    pub(crate) head_has_link: bool,
    /// RDX (prior alias shell) is null.
    pub(crate) prior_null: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StockAlias {
    /// `01BC9BAB` `INT 41`, then falls to `01BC97B1`.
    Int41NullBacking,
    /// `01BC9BBF` (no usable planner node); not decoded further here.
    NoPlannerNode,
    /// Head tag is not 2 and a link exists: `01BC9E48` after a chain walk. Not modelled.
    ChainedNode,
    /// Node state byte `1`: `01BC9AC7` calls `CreateRetailNormalizedTextureView`
    /// (legacy descriptor pool). This is the console-descriptor arm.
    Immediate,
    /// New 0x20-byte CPU shell plus a record appended to
    /// `TransientDeferredViewSlots[pass]` (`01BC9944..01BC99A6`). CPU only.
    Deferred { slot_offset: usize },
    /// Prior shell supplied: the existing record whose `+0x10` equals the prior is
    /// rewritten in place (`01BC9A5A..01BC9ABD`); no record when none matches.
    DeferredUpdate { slot_offset: usize },
}

/// Stride of one `TransientDeferredViewSlots` entry (`lea rax,[rax+rax*4]; shl eax,4`).
pub(crate) const DEFERRED_SLOT_STRIDE: usize = 0x50;

pub(crate) fn classify(i: AliasInputs) -> StockAlias {
    if i.backing_null {
        return StockAlias::Int41NullBacking;
    }
    if i.backing_flag4 {
        return StockAlias::NoPlannerNode;
    }
    let Some(node) = i.head else {
        return StockAlias::NoPlannerNode;
    };
    if node.tag != 2 {
        return if i.head_has_link {
            StockAlias::ChainedNode
        } else {
            StockAlias::NoPlannerNode
        };
    }
    if node.pass == 0xFF {
        return StockAlias::NoPlannerNode;
    }
    if node.state == 1 {
        return StockAlias::Immediate;
    }
    let slot_offset = node.pass as usize * DEFERRED_SLOT_STRIDE;
    if i.prior_null {
        StockAlias::Deferred { slot_offset }
    } else {
        StockAlias::DeferredUpdate { slot_offset }
    }
}

/// True when replaying the stock constructor cannot touch a console descriptor
/// pool: only the CPU-deferred arms. The immediate arm and the null-backing
/// assertion are the ones that reach legacy pools or `INT 41`.
pub(crate) fn stock_replay_is_cpu_only(i: AliasInputs) -> bool {
    matches!(
        classify(i),
        StockAlias::Deferred { .. } | StockAlias::DeferredUpdate { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> AliasInputs {
        AliasInputs {
            backing_null: false,
            backing_flag4: false,
            head: Some(Node { tag: 2, pass: 0x32, state: 0 }),
            head_has_link: false,
            prior_null: true,
        }
    }

    #[test]
    fn null_backing_is_the_assertion() {
        let i = AliasInputs { backing_null: true, ..base() };
        assert_eq!(classify(i), StockAlias::Int41NullBacking);
        assert!(!stock_replay_is_cpu_only(i));
    }

    #[test]
    fn unresolved_transient_node_defers_on_cpu() {
        assert_eq!(
            classify(base()),
            StockAlias::Deferred { slot_offset: 0x32 * 0x50 }
        );
        assert!(stock_replay_is_cpu_only(base()));
    }

    #[test]
    fn prior_shell_updates_in_place() {
        let i = AliasInputs { prior_null: false, ..base() };
        assert_eq!(classify(i), StockAlias::DeferredUpdate { slot_offset: 0x32 * 0x50 });
    }

    #[test]
    fn resolved_node_takes_the_console_descriptor_arm() {
        let i = AliasInputs {
            head: Some(Node { tag: 2, pass: 5, state: 1 }),
            ..base()
        };
        assert_eq!(classify(i), StockAlias::Immediate);
        assert!(!stock_replay_is_cpu_only(i));
    }

    #[test]
    fn missing_or_foreign_nodes_leave_the_decoded_path() {
        assert_eq!(
            classify(AliasInputs { backing_flag4: true, ..base() }),
            StockAlias::NoPlannerNode
        );
        assert_eq!(
            classify(AliasInputs { head: None, ..base() }),
            StockAlias::NoPlannerNode
        );
        assert_eq!(
            classify(AliasInputs {
                head: Some(Node { tag: 2, pass: 0xFF, state: 0 }),
                ..base()
            }),
            StockAlias::NoPlannerNode
        );
        let chained = AliasInputs {
            head: Some(Node { tag: 1, pass: 0, state: 0 }),
            head_has_link: true,
            ..base()
        };
        assert_eq!(classify(chained), StockAlias::ChainedNode);
        let dead = AliasInputs { head_has_link: false, ..chained };
        assert_eq!(classify(dead), StockAlias::NoPlannerNode);
    }
}
