//! r119: the settings-changed listener list at `app+0x22B8`, walked by
//! `WalkRetailAppSettingsListeners 02BADF30` (call site `03F73CF2`).
//!
//! Node = {receiver, callback, this-adjust, next}; the walker calls
//! `callback(receiver + adjust, old, new)` (`02BADF86..02BADFA1`); odd callback
//! values are virtual (`02BAE000`). The four startup display nodes head the list
//! and keep their exact rows. After loading, further engine listeners register
//! behind them. Each admitted callback copies settings fields into CPU globals or
//! objects; none reads the legacy context, calls AGC or a renderer resource
//! primitive (orchestrator IDA read, two call levels; deeper levels and the
//! virtual targets inside `0397B960` / `08AFFB90` are unverified).
//!
//! r125 (AGENTS.md "Let the game's code run"): this is an observer only. The
//! validator `skylinevice_validate_app_listeners` always admits the stock walk
//! and logs, once per distinct shape, what `check_listener_list` reports as
//! differing from the mapped startup shape.

use anyhow::{Result, bail, ensure};

/// Walk bound for the whole list.
pub(crate) const LISTENER_LIMIT: usize = 512;

/// Admitted callbacks after the fourth node: (symbol, role from the decompile).
/// `02BAE360` and `04023420` are checked separately (slot +0x80 targets).
/// Each entry resolves its ELF VA through `sv_core::sym!` (symbol named in the comment).
pub(crate) const ADMITTED_CALLBACKS: &[(fn() -> usize, &str)] = &[
    (|| sv_core::sym!("SettingsListener_0526D6C0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("ControllerOptionsSettingsListener"), "controller options settings copy"),
    (|| sv_core::sym!("HandleRetailStartupMountListenerEvent"), "mount/streaming settings copy"),
    (|| sv_core::sym!("SettingsListener_02BAE7D0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("AiMotionSettingsListener"), "AI motion settings copy"),
    (|| sv_core::sym!("SettingsListener_033065E0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_0523EE30"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_03E5B410"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_02230C40"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_053481A0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_02BAE460"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_05347C60"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_02204C90"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_053233B0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("SettingsListener_0273B1C0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("RetailHdrSettingsListener"), "HDR curve settings copy"),
    (|| sv_core::sym!("SettingsListener_062BB9A0"), "settings copy, role not recovered"),
    (|| sv_core::sym!("RetailHdrFlagSettingsListener"), "HDR flag settings copy"),
    (|| sv_core::sym!("WaterFlagsSettingsListener"), "water flags settings copy"),
    (|| sv_core::sym!("SettingsListener_052B7980"), "settings copy, role not recovered"),
];

/// Live identities (image + ELF VA + 0x10000) and the head-node expectations.
#[derive(Clone, Debug)]
pub(crate) struct ListenerIds {
    /// The four startup display nodes and their exact rows (node 3's `next` is free).
    pub nodes: [usize; 4],
    pub rows: [[usize; 4]; 4],
    /// `02BAE360`: forwards to the receiver's vtable slot +0x80.
    pub forwarder: usize,
    /// Admitted slot +0x80 targets of the forwarder (`02BAE380`, `06989FC0`).
    pub forward_targets: [usize; 2],
    /// `04023420` and the slot +0x80 its receiver must have (`040234C0`).
    pub slot80_callback: usize,
    pub slot80_required: usize,
    pub admitted: Vec<usize>,
    /// Live title image range: class/slot reads in refusals only inside it.
    pub image: (usize, usize),
}

/// Guest reads for the checker (tests use a map).
pub(crate) trait Words {
    fn word(&self, address: usize) -> usize;
}

fn describe(mem: &impl Words, ids: &ListenerIds, node: usize, row: [usize; 4]) -> String {
    let receiver = row[0].wrapping_add(row[2]);
    let class = if receiver > 0x10000 && receiver % 8 == 0 { mem.word(receiver) } else { 0 };
    let slot80 = if class >= ids.image.0 && class < ids.image.1 && class % 8 == 0 { mem.word(class + 0x80) } else { 0 };
    format!(
        "node {node:#x} callback {:#x} receiver {:#x} adjust {:#x} receiver class {class:#x} slot +0x80 {slot80:#x}",
        row[1], row[0], row[2]
    )
}

/// Describe how the list differs from the mapped shape (`Err` = the
/// difference). Never used to refuse (r125). `head` = `[first, last, count, w3]`; `old`/`new` are
/// the settings words at +0x3E4; `final_enable` the byte at receiver3+8.
pub(crate) fn check_listener_list(
    mem: &impl Words,
    ids: &ListenerIds,
    head: [usize; 4],
    old: u32,
    new: u32,
    final_enable: u8,
) -> Result<()> {
    let [first, last, count, w3] = head;
    ensure!(first == ids.nodes[0], "listener list first {first:#x} is not the first startup node {:#x}", ids.nodes[0]);
    ensure!(w3 == 0, "listener list word 3 is {w3:#x}, not 0");
    ensure!(count >= 4, "listener list count {count} is below the four startup nodes");
    ensure!(count <= LISTENER_LIMIT, "listener list count {count} exceeds {LISTENER_LIMIT}");
    let mut node = first;
    for index in 0..count {
        ensure!(node != 0 && node % 8 == 0, "listener node {index} link {node:#x} is broken before count {count}");
        let row = [mem.word(node), mem.word(node + 8), mem.word(node + 16), mem.word(node + 24)];
        if index < 4 {
            ensure!(node == ids.nodes[index], "listener node {index} is {node:#x}, not the startup node {:#x}", ids.nodes[index]);
            let want = ids.rows[index];
            let fixed = if index == 3 { 3 } else { 4 };
            ensure!(
                row[..fixed] == want[..fixed],
                "unexpected app listener node {index} at {node:#x}: {row:#x?}, expected {want:#x?}"
            );
        } else {
            let callback = row[1];
            let refuse = |why: &str| anyhow::anyhow!("listener {index}: {why}: {}", describe(mem, ids, node, row));
            if row[2] != 0 {
                return Err(refuse("non-zero this-adjust"));
            }
            if callback & 1 != 0 {
                return Err(refuse("virtual (odd) callback encoding"));
            }
            if callback == ids.forwarder || callback == ids.slot80_callback {
                let receiver = row[0];
                if receiver == 0 || receiver % 8 != 0 {
                    return Err(refuse("slot +0x80 forwarder without a receiver"));
                }
                let class = mem.word(receiver);
                if class == 0 || class % 8 != 0 {
                    return Err(refuse("slot +0x80 forwarder receiver has no class"));
                }
                let slot80 = mem.word(class + 0x80);
                let admitted = if callback == ids.forwarder {
                    ids.forward_targets.contains(&slot80)
                } else {
                    slot80 == ids.slot80_required
                };
                if !admitted {
                    return Err(refuse("receiver slot +0x80 is not an admitted target"));
                }
            } else if !ids.admitted.contains(&callback) {
                return Err(refuse("callback is not an admitted settings listener"));
            }
        }
        if index + 1 == count {
            ensure!(node == last, "listener walk ends at {node:#x} after {count} nodes, but the list last is {last:#x}");
            ensure!(row[3] == 0, "listener last node {node:#x} links on to {:#x} beyond count {count}", row[3]);
            // r124: a change of settings +0x3E4 makes the three display listeners (02BAE030) post two
            // events to the engine event dispatcher [0E76F540] (02203170: queued as a 16-byte record
            // with vptr 0A2C07D8 from other threads, dispatched through the handler hash map by
            // 02203F00 on its own thread). CPU event bus, no console context: runs stock. The caller
            // logs the change. Live: a loaded profile-settings save changes this word at startup.
            let _ = (old, new);
            ensure!(final_enable != 1, "app listener requires the enabled renderer policy path (enabled fourth listener with a change in settings +0x2C0/+0x2D4)");
            return Ok(());
        }
        node = row[3];
    }
    bail!("listener list walk did not terminate")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Mem(HashMap<usize, usize>);
    impl Words for Mem {
        fn word(&self, address: usize) -> usize {
            *self.0.get(&address).unwrap_or(&0)
        }
    }

    // ELF literals with an image base of 0 (live = ELF here; the mapping is
    // the caller's): the r119a list.
    const NODES: [usize; 4] = [0x0af9_2318, 0x0af9_2338, 0x0af9_2358, 0x0afa_9020];
    const RECV: [usize; 4] = [0x0af9_22a0, 0x0af9_22b0, 0x0af9_22c0, 0x0af0_8880];
    const ORDINARY: usize = 0x02ba_e030;
    const FINAL: usize = 0x02ba_dde0;

    fn ids() -> ListenerIds {
        let admitted = [
            0x0526_d6c0, 0x0397_b960, 0x03d1_9df0, 0x02ba_e7d0, 0x02ba_e3d0, 0x0330_65e0, 0x0523_ee30, 0x03e5_b410,
            0x0223_0c40, 0x0534_81a0, 0x02ba_e460, 0x0534_7c60, 0x0220_4c90, 0x0532_33b0, 0x0273_b1c0, 0x064b_05e0,
            0x062b_b9a0, 0x05e2_0430, 0x0608_f250, 0x052b_7980,
        ];
        ListenerIds {
            nodes: NODES,
            rows: [
                [RECV[0], ORDINARY, 0, NODES[1]],
                [RECV[1], ORDINARY, 0, NODES[2]],
                [RECV[2], ORDINARY, 0, NODES[3]],
                [RECV[3], FINAL, 0, 0],
            ],
            forwarder: 0x02ba_e360,
            forward_targets: [0x02ba_e380, 0x0698_9fc0],
            slot80_callback: 0x0402_3420,
            slot80_required: 0x0402_34c0,
            admitted: admitted.to_vec(),
            image: (0, 0x1000_0000),
        }
    }

    /// (callback, receiver slot +0x80 or None for a null/non-class receiver)
    fn r119a_tail() -> Vec<(usize, Option<usize>)> {
        let mut v = vec![(0x02ba_e360, Some(0x02ba_e380)); 2];
        v.push((0x0526_d6c0, Some(0x0525_2c00)));
        v.push((0x0402_3420, Some(0x0402_34c0)));
        v.extend([(0x0397_b960, Some(0)); 2]);
        v.push((0x03d1_9df0, None));
        v.push((0x02ba_e7d0, None));
        v.push((0x02ba_e3d0, None));
        for i in 0..18 {
            v.push((0x02ba_e360, Some(if i == 6 { 0x0698_9fc0 } else { 0x02ba_e380 })));
            if i == 17 {
                v.push((0x0330_65e0, Some(0x02ba_e380)));
            }
        }
        v.extend([(0x02ba_e360, Some(0x02ba_e380)); 3]);
        v.extend([
            (0x0523_ee30, Some(0x12d0)),
            (0x03e5_b410, None),
            (0x0223_0c40, Some(0x0533_7420)),
            (0x0534_81a0, None),
        ]);
        v.extend([(0x02ba_e460, Some(0x08cb_2fb0)); 3]);
        v.extend([
            (0x0534_7c60, None),
            (0x0220_4c90, Some(0x1_0000_0000)),
            (0x0532_33b0, Some(0x08c6_71d0)),
            (0x0273_b1c0, Some(0x0393_ccf0)),
            (0x0273_b1c0, Some(0x08c2_ebc0)),
            (0x064b_05e0, None),
            (0x062b_b9a0, None),
            (0x05e2_0430, None),
            (0x0608_f250, None),
            (0x052b_7980, None),
        ]);
        v
    }

    fn world(tail: &[(usize, Option<usize>)]) -> (Mem, [usize; 4]) {
        let mut m = HashMap::new();
        let ids = ids();
        for (i, node) in NODES.into_iter().enumerate() {
            for (k, w) in ids.rows[i].into_iter().enumerate() {
                m.insert(node + 8 * k, w);
            }
        }
        let mut prev = NODES[3];
        let mut last = NODES[3];
        for (i, &(callback, slot80)) in tail.iter().enumerate() {
            let node = 0x10_1000_0000 + i * 0x100;
            let receiver = match slot80 {
                Some(target) => {
                    let receiver = 0x10_2000_0000 + i * 0x100;
                    let class = 0x0a00_0000 + i * 0x1000;
                    m.insert(receiver, class);
                    m.insert(class + 0x80, target);
                    receiver
                }
                None => 0,
            };
            m.insert(node, receiver);
            m.insert(node + 8, callback);
            m.insert(prev + 24, node);
            prev = node;
            last = node;
        }
        (Mem(m), [NODES[0], last, 4 + tail.len(), 0])
    }

    fn check(m: &Mem, head: [usize; 4]) -> Result<()> {
        check_listener_list(m, &ids(), head, 7, 7, 0)
    }

    #[test]
    fn startup_and_r119a_lists_admit() {
        let (m, head) = world(&[]);
        check(&m, head).unwrap();
        let tail = r119a_tail();
        assert_eq!(4 + tail.len(), 52, "r119a count");
        let (m, head) = world(&tail);
        check(&m, head).unwrap();
    }

    #[test]
    fn foreign_tail_members_refuse_by_name() {
        let tail = r119a_tail();
        let refuse = |edit: &dyn Fn(&mut Mem, &mut [usize; 4]), needle: &str| {
            let (mut m, mut head) = world(&tail);
            edit(&mut m, &mut head);
            let e = format!("{:#}", check(&m, head).unwrap_err());
            assert!(e.contains(needle), "{needle}: {e}");
        };
        let node = |i: usize| 0x10_1000_0000 + i * 0x100;
        refuse(&|m, _| { m.0.insert(node(0) + 8, 0x0123_4560); }, "not an admitted settings listener");
        // node 0 is a forwarder; foreign slot +0x80
        refuse(&|m, _| { m.0.insert(0x0a00_0000 + 0x80, 0x0555_0000); }, "slot +0x80 is not an admitted target");
        // 04023420 (tail index 3) with a foreign slot +0x80
        refuse(&|m, _| { m.0.insert(0x0a00_3000 + 0x80, 0x02ba_e380); }, "slot +0x80 is not an admitted target");
        refuse(&|m, _| { m.0.insert(node(2) + 16, 8); }, "non-zero this-adjust");
        refuse(&|m, _| { m.0.insert(node(2) + 8, 0x0526_d6c1); }, "virtual (odd) callback");
        refuse(&|_, h| { h[2] -= 1; }, "but the list last is");
        refuse(&|_, h| { h[1] = node(3); }, "but the list last is");
        // looping list: the last node links back into the list
        refuse(&|m, _| { m.0.insert(node(47) + 24, node(10)); }, "links on to");
        refuse(&|m, h| { m.0.insert(node(47) + 24, node(10)); h[2] = 600; }, "exceeds 512");
        // the refusal names the receiver class and slot +0x80
        refuse(&|m, _| { m.0.insert(node(0) + 8, 0x0123_4560); }, "slot +0x80 0x2bae380");
    }

    #[test]
    fn head_node_refusals_still_fire() {
        let (m0, head) = world(&r119a_tail());
        let refuse = |edit: &dyn Fn(&mut Mem, &mut [usize; 4]), old: u32, flag: u8, needle: &str| {
            let mut m = Mem(m0.0.clone());
            let mut h = head;
            edit(&mut m, &mut h);
            let e = format!("{:#}", check_listener_list(&m, &ids(), h, 7, old, flag).unwrap_err());
            assert!(e.contains(needle), "{needle}: {e}");
        };
        refuse(&|m, _| { m.0.insert(NODES[1], 0x1234); }, 7, 0, "unexpected app listener node 1");
        refuse(&|m, _| { m.0.insert(NODES[3] + 8, ORDINARY); }, 7, 0, "unexpected app listener node 3");
        refuse(&|m, _| { m.0.insert(NODES[2] + 24, NODES[3] + 0x100); }, 7, 0, "unexpected app listener node 2");
        refuse(&|_, h| { h[0] = NODES[1]; }, 7, 0, "first startup node");
        refuse(&|_, h| { h[3] = 1; }, 7, 0, "word 3");
        // A +0x3E4 change is admitted since r124 (event-bus post, see check_listener_list).
        let (m, head) = world(&r119a_tail());
        check_listener_list(&m, &ids(), head, 7, 8, 0).unwrap();
        refuse(&|_, _| {}, 7, 1, "enabled renderer policy path");
    }
}
