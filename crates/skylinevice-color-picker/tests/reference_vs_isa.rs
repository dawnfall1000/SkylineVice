//! The Rust CPU reference replays vectors produced by executing the original
//! ISA words of `CS_Reduction` phase 3 (tools/ps5-color-picker/isa_sim.py).
//! `v_rcp/v_log/v_exp` are approximations in hardware and the simulator uses
//! numpy `log2/exp2`, so a path that executes them may differ by one byte LSB.

use skylinevice_color_picker::reference::{TileRecord, tile_color_path, Path};

#[test]
fn reference_matches_isa_simulation() {
    let text = include_str!("golden_isa.txt");
    let (mut n, mut exact, mut worst) = (0, 0, 0u32);
    let mut paths = [0usize; 4];
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let u = |i: usize| u32::from_str_radix(f[i], 16).unwrap();
        let fl = |i: usize| f32::from_bits(u(i));
        let sums = [fl(0), fl(1), fl(2), fl(3)];
        let rec = TileRecord {
            dest: 0,
            fallback: u(4),
            min: [fl(5), fl(6), fl(7)],
            max: [fl(8), fl(9), fl(10)],
            flags: f[11].parse().unwrap(),
        };
        let has = f[12] == "1";
        let want = u(13);
        let (got, path) = tile_color_path(sums, has, &rec);
        paths[path as usize] += 1;
        n += 1;
        if got == want {
            exact += 1;
        }
        for sh in [0, 8, 16, 24] {
            let d = ((got >> sh) & 0xff).abs_diff((want >> sh) & 0xff);
            worst = worst.max(d);
            let tolerance = if has { 1 } else { 0 };
            assert!(d <= tolerance, "vector {n}: {path:?} got {got:08x} want {want:08x}");
        }
    }
    println!("{n} ISA vectors, {exact} bit-exact, worst byte delta {worst}, paths {paths:?}");
    assert!(paths.iter().all(|&c| c > 5), "every arm must be exercised: {paths:?}");
    assert!(exact * 100 >= n * 95, "more than 5% of vectors are not bit-exact");
    let _ = Path::Mean;
}
