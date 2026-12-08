use super::*;
use std::cell::RefCell;

#[repr(C)]
#[derive(Default)]
struct Cells {
    lock: u8,
    count: u32,
    buffer: usize,
    list: usize,
}

#[repr(C)]
struct Ref {
    vt: *const usize,
    strong: AtomicU32,
    weak: AtomicU32,
}

thread_local! { static CALLS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }
unsafe extern "sysv64" fn strong(_: usize) {
    CALLS.with_borrow_mut(|v| v.push(0x10));
}
unsafe extern "sysv64" fn weak(_: usize) {
    CALLS.with_borrow_mut(|v| v.push(0x18));
}

const GEOMETRY: [(usize, usize); 4] = [(0xf10, 0xf00), (0xfe0, 0xfd0), (0x98, 0x88), (0x58, 0x44)];
fn queues() -> [Queue; 4] {
    std::array::from_fn(|i| {
        let a = i * size_of::<Cells>();
        let (stride, bytes) = GEOMETRY[i];
        Queue {
            lock: a + std::mem::offset_of!(Cells, lock),
            count: a + std::mem::offset_of!(Cells, count),
            buffer: a + std::mem::offset_of!(Cells, buffer),
            list: a + std::mem::offset_of!(Cells, list),
            stride,
            bytes,
        }
    })
}
fn record(offset: usize, object: usize, stride: usize) -> Vec<u8> {
    let mut r = vec![0x6a; stride];
    r[..8].copy_from_slice(&offset.to_le_bytes());
    r[8..16].copy_from_slice(&object.to_le_bytes());
    r
}

#[test]
fn skin_flush_empty_or_taken_do_not_resolve_or_record() -> Result<()> {
    let mut cells: [Cells; 4] = Default::default();
    cells[1].lock = 1;
    cells[1].count = 7;
    unsafe {
        flush::<()>(
            cells.as_mut_ptr().addr(),
            &queues(),
            |_| panic!("lookup"),
            |_, _| panic!("copy"),
        )?
    };
    assert_eq!((cells[1].lock, cells[1].count), (1, 7));
    assert_eq!((cells[0].lock, cells[2].lock, cells[3].lock), (0, 0, 0));
    Ok(())
}

#[test]
fn skin_flush_stages_all_of_a_queue_before_its_releases() -> Result<()> {
    CALLS.with_borrow_mut(Vec::clear);
    let mut cells: [Cells; 4] = Default::default();
    let buffer = [0u64; 4];
    let ptr = buffer.as_ptr().addr();
    let offsets = [4u32, 132, 8, 24];
    let vt = [
        0,
        0,
        strong as *const () as usize,
        weak as *const () as usize,
    ];
    let ref1 = Ref {
        vt: vt.as_ptr(),
        strong: AtomicU32::new(2),
        weak: AtomicU32::new(1),
    };
    let ref2 = Ref {
        vt: vt.as_ptr(),
        strong: AtomicU32::new(1),
        weak: AtomicU32::new(2),
    };
    let refs = [(&raw const ref1).addr(), (&raw const ref2).addr(), 0, 0];
    let mut records: [Vec<u8>; 4] =
        std::array::from_fn(|i| record((&raw const offsets[i]).addr(), refs[i], GEOMETRY[i].0));
    let second = record((&raw const offsets[3]).addr(), refs[0], GEOMETRY[0].0);
    records[0].extend_from_slice(&second);
    for (i, c) in cells.iter_mut().enumerate() {
        c.buffer = ptr;
        c.count = if i == 0 { 2 } else { 1 };
        c.list = records[i].as_ptr().addr();
    }
    let base = cells.as_mut_ptr().addr();
    let mut index = 0;
    unsafe {
        flush(
            base,
            &queues(),
            |obj| {
                assert_eq!(obj, ptr);
                Ok(Some(((), 0x4000)))
            },
            |_, req| {
                let (stride, size) = GEOMETRY[index];
                assert_eq!(
                    req[0],
                    CopyRequest {
                        offset: offsets[index].into(),
                        source: records[index].as_ptr().addr() + 16,
                        size
                    }
                );
                let expected: &[u8] = match index {
                    0 => &[],
                    1 => &[0x10, 0x18],
                    _ => &[0x10, 0x18, 0x10],
                };
                CALLS.with_borrow(|v| assert_eq!(v.as_slice(), expected));
                if index == 0 {
                    assert_eq!(req.len(), 2);
                    assert_eq!(
                        req[1],
                        CopyRequest {
                            offset: offsets[3].into(),
                            source: records[0].as_ptr().addr() + stride + 16,
                            size
                        }
                    );
                    assert_eq!(ref1.strong.load(Ordering::Relaxed), 2);
                }
                index += 1;
                Ok(())
            },
        )?;
    }
    assert_eq!(index, 4);
    assert_eq!(ref1.strong.load(Ordering::Relaxed), 0);
    assert_eq!(ref1.weak.load(Ordering::Relaxed), 0);
    assert_eq!(ref2.strong.load(Ordering::Relaxed), 0);
    assert_eq!(ref2.weak.load(Ordering::Relaxed), 1);
    assert!(cells.iter().all(|c| c.lock == 0 && c.count == 0));
    Ok(())
}

#[test]
fn skin_flush_refusals_leave_the_count_and_unlock() {
    let mut buffer = [0u8; 32];
    buffer[0x12..0x14].copy_from_slice(&0x6712u16.to_le_bytes());
    let offset = 19u32;
    for (case, expected) in [
        "null buffer",
        "u16[+0x12]=0x6712",
        "null record pointer",
        "null offset pointer",
        "outside native root size",
        "no active native recording",
    ]
    .into_iter()
    .enumerate()
    {
        let r = record(
            if case == 3 {
                0
            } else {
                (&raw const offset).addr()
            },
            0,
            GEOMETRY[0].0,
        );
        let mut cells: [Cells; 4] = Default::default();
        cells[0] = Cells {
            lock: 0,
            count: 1,
            buffer: if case == 0 { 0 } else { buffer.as_ptr().addr() },
            list: if case == 2 { 0 } else { r.as_ptr().addr() },
        };
        let error = unsafe {
            flush(
                cells.as_mut_ptr().addr(),
                &queues(),
                |_| Ok((case != 1).then_some(((), if case == 4 { 19 } else { 0x4000 }))),
                |_, _| {
                    assert_eq!(case, 5);
                    anyhow::bail!("no active native recording")
                },
            )
        }
        .unwrap_err();
        let printed = format!("{error:#}");
        assert!(
            printed.contains("queue 1") && printed.contains(expected),
            "{printed}"
        );
        assert_eq!((cells[0].lock, cells[0].count), (0, 1));
    }
}
