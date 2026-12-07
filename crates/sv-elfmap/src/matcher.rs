//! Old->new matcher (cross-check only): unique masked-signature pairs, then positional propagation
//! through calls, tail jumps and rip-relative refs of body-equal pairs, to a fixpoint. Data cells are
//! mapped by unanimous votes from body-equal pairs.
use crate::scan::Map;
use std::collections::{HashMap, VecDeque};

pub struct Matched {
    pub funcs: HashMap<u64, u64>,
    pub data: HashMap<u64, u64>,
    pub body_equal: usize,
    pub equal: std::collections::HashSet<u64>,
}

pub fn match_maps(old: &Map, new: &Map) -> Matched {
    let mut oi: HashMap<(u64, u32), Vec<usize>> = HashMap::new();
    let mut ni: HashMap<(u64, u32), Vec<usize>> = HashMap::new();
    for (i, f) in old.funcs.iter().enumerate() {
        oi.entry((f.sig, f.size)).or_default().push(i);
    }
    for (i, f) in new.funcs.iter().enumerate() {
        ni.entry((f.sig, f.size)).or_default().push(i);
    }
    let mut fm: HashMap<u64, u64> = HashMap::new();
    let mut taken: HashMap<u64, u64> = HashMap::new();
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();
    for (k, v) in &oi {
        if v.len() == 1 {
            if let Some(w) = ni.get(k) {
                if w.len() == 1 {
                    fm.insert(old.funcs[v[0]].va, new.funcs[w[0]].va);
                    taken.insert(new.funcs[w[0]].va, old.funcs[v[0]].va);
                    q.push_back((v[0], w[0]));
                }
            }
        }
    }
    let mut votes: HashMap<u64, HashMap<u64, u32>> = HashMap::new();
    let mut body_equal = 0;
    let mut equal = std::collections::HashSet::new();
    while let Some((a, b)) = q.pop_front() {
        let (fo, fnw) = (&old.funcs[a], &new.funcs[b]);
        if fo.sig != fnw.sig || fo.size != fnw.size {
            continue;
        }
        body_equal += 1;
        equal.insert(fo.va);
        let edges = fo
            .calls
            .iter()
            .zip(&fnw.calls)
            .chain(fo.tails.iter().zip(&fnw.tails));
        let mut prop = vec![];
        for (x, y) in edges {
            if x.0 == y.0 {
                prop.push((x.1, y.1));
            }
        }
        for (x, y) in fo.refs.iter().zip(&fnw.refs) {
            if x.0 != y.0 {
                continue;
            }
            if new.starts.contains_key(&y.1) && old.starts.contains_key(&x.1) {
                prop.push((x.1, y.1));
            } else {
                *votes.entry(x.1).or_default().entry(y.1).or_default() += 1;
            }
        }
        for (ot, nt) in prop {
            if fm.contains_key(&ot) || taken.contains_key(&nt) {
                continue;
            }
            let (Some(&oa), Some(&nb)) = (old.starts.get(&ot), new.starts.get(&nt)) else {
                continue;
            };
            fm.insert(ot, nt);
            taken.insert(nt, ot);
            q.push_back((oa, nb));
        }
    }
    let data = votes
        .into_iter()
        .filter_map(|(o, m)| {
            if m.len() == 1 {
                m.into_iter().next().map(|(n, _)| (o, n))
            } else {
                None
            }
        })
        .collect();
    Matched {
        funcs: fm,
        data,
        body_equal,
        equal,
    }
}

impl Matched {
    /// Map any old VA: function start, inside a body-equal function (same offset), or a data cell.
    pub fn map_va(&self, old: &Map, va: u64) -> Option<u64> {
        if let Some(&n) = self.funcs.get(&va) {
            return Some(n);
        }
        if let Some(&n) = self.data.get(&va) {
            return Some(n);
        }
        let fi = old.func_containing(va)?;
        let f = &old.funcs[fi];
        if !self.equal.contains(&f.va) {
            return None;
        }
        self.funcs.get(&f.va).map(|n| n + (va - f.va))
    }
}
