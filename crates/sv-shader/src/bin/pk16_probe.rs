//! r52 v2 CPU-only probe: stdin lines `name w0 w1 s0 s1 s2` (hex), stdout the packed result dword (hex).
use std::io::BufRead;
use sv_shader::cpu::Cpu;
use sv_shader::pk16::{eval, shift16, shift16_name, PkSel};

fn main() {
    let h = |s: &str| u32::from_str_radix(s, 16).unwrap();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let (w0, w1, s) = (h(f[1]), h(f[2]), [h(f[3]), h(f[4]), h(f[5])]);
        let r = if shift16_name(f[0]) {
            shift16(&mut Cpu, f[0], s[0], s[1])
        } else {
            let sel = if w0 == u32::MAX { PkSel::identity() } else { PkSel::from_words(w0, w1) };
            match eval(&mut Cpu, f[0], s, &sel) {
                Ok(Some(x)) => x,
                Ok(None) => { println!("none"); continue; }
                Err(e) => { println!("err {e}"); continue; }
            }
        };
        println!("{r:08x}");
    }
}
