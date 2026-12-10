//! Checked native seven-field post tuple and the blur permutations over it.
//!
//! Static evidence (docs/engine/native-firstframe-lightpost-contracts/post-joins.md Q1;
//! pseudoc target/pseudoc/06/062A1300.c lines 970..1109):
//! * The guest tuple has SEVEN initialized qwords (fields 0..6 = A..G). The logical
//!   stack capacity is 64 bytes but only 56 bytes (7 qwords) are copied. No eighth
//!   qword is initialized; none is modelled here.
//! * Sample source = G if present, else A. The explicit sampled alias C is used
//!   only when G is absent; when G is present the request falls back to G.
//! * After each successful DrawBlurFiltersQuad into D the tuple becomes
//!   (D,E,F,A,B,C,None).
//! * Blur technique 0/1 with parameter byte +0x80 bit0 set first runs a PREPASS to D
//!   (variation 9 / 10 respectively) then the swap, then the final draw and swap.
//!   Techniques 2/3 have no prepass.
//! * Final variation: t0: extra texture => 8, else flag at params+0x40 bit0 => 7,
//!   else 1. t1: params+0x40 is a RAW byte (not Boolean-normalized, unproven in the
//!   ELF); variation = 9*raw+2. t2: extra => 46 else 3. t3 => 47.
//!
//! `T` is the leased NATIVE resource snapshot, never a guest descriptor. The
//! guest footprint constants below are markers only; Rust objects are not
//! serialized into guest memory.

use std::fmt;

/// Initialized guest qwords in the tuple (fields 0..6).
pub(crate) const POST_TUPLE_INITIALIZED_QWORDS: usize = 7;
/// Logical guest stack capacity in qwords (not all initialized/copied).
pub(crate) const POST_TUPLE_LOGICAL_CAPACITY_QWORDS: usize = 8;
/// Bytes the guest code copies (7 * 8).
pub(crate) const POST_TUPLE_GUEST_COPY_BYTES: usize = 56;

/// Marker describing the guest footprint; carries no data and no layout of `PostTuple`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GuestTupleFootprint {
    pub initialized_qwords: usize,
    pub logical_capacity_qwords: usize,
    pub copied_bytes: usize,
}

pub(crate) const GUEST_TUPLE_FOOTPRINT: GuestTupleFootprint = GuestTupleFootprint {
    initialized_qwords: POST_TUPLE_INITIALIZED_QWORDS,
    logical_capacity_qwords: POST_TUPLE_LOGICAL_CAPACITY_QWORDS,
    copied_bytes: POST_TUPLE_GUEST_COPY_BYTES,
};

/// Tuple field names (guest field index 0..6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PostSlot {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TupleError {
    /// A required resource slot is empty.
    MissingResource(PostSlot),
    /// Variation arithmetic overflowed.
    VariationOverflow { raw: u32 },
    /// Session protocol misuse (confirm/fail with no pending step).
    NoPendingStep,
}

impl fmt::Display for TupleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingResource(s) => write!(f, "post tuple slot {s:?} is empty"),
            Self::VariationOverflow { raw } => write!(f, "blur variation overflow for raw {raw}"),
            Self::NoPendingStep => write!(f, "no pending blur step"),
        }
    }
}

impl std::error::Error for TupleError {}

/// Seven named optional native resources A..G.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PostTuple<T> {
    pub a: Option<T>,
    pub b: Option<T>,
    pub c: Option<T>,
    pub d: Option<T>,
    pub e: Option<T>,
    pub f: Option<T>,
    pub g: Option<T>,
}

impl<T> Default for PostTuple<T> {
    fn default() -> Self {
        Self {
            a: None,
            b: None,
            c: None,
            d: None,
            e: None,
            f: None,
            g: None,
        }
    }
}

/// Which slot supplied the sampled source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceKind {
    /// G present: preferred source (also the answer when alias C was requested).
    PreferredG,
    /// G and C absent: A backing default sampled view.
    DefaultA,
    /// G absent and an explicit sampled alias C exists.
    ExplicitAliasC,
}

impl SourceKind {
    pub(crate) fn slot(self) -> PostSlot {
        match self {
            Self::PreferredG => PostSlot::G,
            Self::DefaultA => PostSlot::A,
            Self::ExplicitAliasC => PostSlot::C,
        }
    }
}

impl<T> PostTuple<T> {
    pub(crate) fn get(&self, s: PostSlot) -> Option<&T> {
        match s {
            PostSlot::A => self.a.as_ref(),
            PostSlot::B => self.b.as_ref(),
            PostSlot::C => self.c.as_ref(),
            PostSlot::D => self.d.as_ref(),
            PostSlot::E => self.e.as_ref(),
            PostSlot::F => self.f.as_ref(),
            PostSlot::G => self.g.as_ref(),
        }
    }

    /// Main wrapper used for dimensions/access bookkeeping (G, otherwise A).
    pub(crate) fn primary_source(&self) -> Result<&T, TupleError> {
        self.g
            .as_ref()
            .or(self.a.as_ref())
            .ok_or(TupleError::MissingResource(PostSlot::A))
    }

    /// Sampled source: G, else explicit C, else A backing default. ELF 062A1F35..56.
    pub(crate) fn source(&self) -> Result<(SourceKind, &T), TupleError> {
        let kind = if self.g.is_some() {
            SourceKind::PreferredG
        } else if self.c.is_some() {
            SourceKind::ExplicitAliasC
        } else {
            SourceKind::DefaultA
        };
        let r = self
            .get(kind.slot())
            .ok_or(TupleError::MissingResource(kind.slot()))?;
        Ok((kind, r))
    }

    /// Checked destination: always D.
    pub(crate) fn destination(&self) -> Result<&T, TupleError> {
        self.d
            .as_ref()
            .ok_or(TupleError::MissingResource(PostSlot::D))
    }

    /// Tuple after one successful DrawBlurFiltersQuad: (D,E,F,A,B,C,None).
    pub(crate) fn swapped(self) -> Self {
        Self {
            a: self.d,
            b: self.e,
            c: self.f,
            d: self.a,
            e: self.b,
            f: self.c,
            g: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlurTechnique {
    T0,
    T1,
    T2,
    T3,
}

/// Inputs read from the guest parameter block / call site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BlurParams {
    pub technique: BlurTechnique,
    /// Parameter byte at +0x80; bit0 enables the prepass (techniques 0/1 only).
    pub byte_80: u8,
    /// Raw byte at +0x40 (NOT Boolean-normalized).
    pub byte_40: u8,
    /// Extra texture present.
    pub extra_texture: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlurStepKind {
    Prepass,
    Final,
}

/// One planned draw with source/destination snapshots taken from the tuple at that draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlurStep<T> {
    pub kind: BlurStepKind,
    pub variation: u32,
    pub source_kind: SourceKind,
    pub source: T,
    /// Main wrapper for dimensions and access bookkeeping, independent of its sampled alias.
    pub primary_source: T,
    pub destination: T,
}

pub(crate) fn scaled_variation(raw: u32) -> Result<u32, TupleError> {
    raw.checked_mul(9)
        .and_then(|v| v.checked_add(2))
        .ok_or(TupleError::VariationOverflow { raw })
}

pub(crate) fn prepass_variation(p: &BlurParams) -> Option<u32> {
    if p.byte_80 & 1 == 0 {
        return None;
    }
    match p.technique {
        BlurTechnique::T0 => Some(9),
        BlurTechnique::T1 => Some(10),
        _ => None,
    }
}

pub(crate) fn final_variation(p: &BlurParams) -> Result<u32, TupleError> {
    match p.technique {
        BlurTechnique::T0 => Ok(if p.extra_texture {
            8
        } else if p.byte_40 & 1 != 0 {
            7
        } else {
            1
        }),
        BlurTechnique::T1 => scaled_variation(u32::from(p.byte_40)),
        BlurTechnique::T2 => Ok(if p.extra_texture { 46 } else { 3 }),
        BlurTechnique::T3 => Ok(47),
    }
}

/// Plan assuming every draw succeeds: ordered steps plus the tuple after all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlurPlan<T> {
    pub steps: Vec<BlurStep<T>>,
    pub resulting: PostTuple<T>,
}

fn snapshot<T: Clone>(
    t: &PostTuple<T>,
    kind: BlurStepKind,
    variation: u32,
) -> Result<BlurStep<T>, TupleError> {
    let primary = t.primary_source()?;
    let (source_kind, s) = t.source()?;
    let d = t.destination()?;
    Ok(BlurStep {
        kind,
        variation,
        source_kind,
        source: s.clone(),
        primary_source: primary.clone(),
        destination: d.clone(),
    })
}

/// Pure planning; the input tuple is untouched. Fails without a plan if any step
/// cannot be resolved (nothing has been encoded at planning time).
pub(crate) fn prepare_blur<T: Clone>(
    tuple: &PostTuple<T>,
    p: &BlurParams,
) -> Result<BlurPlan<T>, TupleError> {
    let final_var = final_variation(p)?;
    let mut cur = tuple.clone();
    let mut steps = Vec::with_capacity(2);
    if let Some(v) = prepass_variation(p) {
        steps.push(snapshot(&cur, BlurStepKind::Prepass, v)?);
        cur = cur.swapped();
    }
    steps.push(snapshot(&cur, BlurStepKind::Final, final_var)?);
    cur = cur.swapped();
    Ok(BlurPlan {
        steps,
        resulting: cur,
    })
}

/// Result of a (possibly partial) blur execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BlurOutcome<T> {
    /// Tuple reflecting exactly the draws that were confirmed encoded.
    pub tuple: PostTuple<T>,
    pub confirmed_steps: usize,
    pub total_steps: usize,
}

impl<T> BlurOutcome<T> {
    pub(crate) fn complete(&self) -> bool {
        self.confirmed_steps == self.total_steps
    }
}

/// Per-step success API: the tuple advances only on `confirm_step`; a failed step
/// leaves the tuple as-is, and earlier confirmed draws are NOT rolled back.
#[derive(Clone, Debug)]
pub(crate) struct BlurSession<T> {
    steps: Vec<BlurStep<T>>,
    committed: PostTuple<T>,
    confirmed: usize,
}

impl<T: Clone> BlurSession<T> {
    pub(crate) fn begin(tuple: &PostTuple<T>, p: &BlurParams) -> Result<Self, TupleError> {
        let plan = prepare_blur(tuple, p)?;
        Ok(Self {
            steps: plan.steps,
            committed: tuple.clone(),
            confirmed: 0,
        })
    }

    pub(crate) fn pending(&self) -> Option<&BlurStep<T>> {
        self.steps.get(self.confirmed)
    }

    pub(crate) fn tuple(&self) -> &PostTuple<T> {
        &self.committed
    }

    /// Caller confirms the pending draw was actually encoded: apply the swap.
    pub(crate) fn confirm_step(&mut self) -> Result<(), TupleError> {
        if self.pending().is_none() {
            return Err(TupleError::NoPendingStep);
        }
        let t = std::mem::take(&mut self.committed);
        self.committed = t.swapped();
        self.confirmed += 1;
        Ok(())
    }

    /// Stop; the tuple keeps whatever was confirmed so far.
    pub(crate) fn finish(self) -> BlurOutcome<T> {
        BlurOutcome {
            tuple: self.committed,
            confirmed_steps: self.confirmed,
            total_steps: self.steps.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tup(g: bool) -> PostTuple<&'static str> {
        PostTuple {
            a: Some("A"),
            b: Some("B"),
            c: Some("C"),
            d: Some("D"),
            e: Some("E"),
            f: Some("F"),
            g: if g { Some("G") } else { None },
        }
    }

    fn params(t: BlurTechnique) -> BlurParams {
        BlurParams {
            technique: t,
            byte_80: 0,
            byte_40: 0,
            extra_texture: false,
        }
    }

    #[test]
    fn footprint_marker() {
        assert_eq!(GUEST_TUPLE_FOOTPRINT.copied_bytes, 56);
        assert_eq!(GUEST_TUPLE_FOOTPRINT.initialized_qwords * 8, 56);
        assert_eq!(GUEST_TUPLE_FOOTPRINT.logical_capacity_qwords, 8);
    }

    #[test]
    fn swap_clears_g() {
        let s = tup(true).swapped();
        assert_eq!(
            (s.a, s.b, s.c, s.d, s.e, s.f, s.g),
            (
                Some("D"),
                Some("E"),
                Some("F"),
                Some("A"),
                Some("B"),
                Some("C"),
                None
            )
        );
    }

    #[test]
    fn one_draw_permutation_and_g_preferred_then_cleared() {
        let plan = prepare_blur(&tup(true), &params(BlurTechnique::T3)).unwrap();
        assert_eq!(plan.steps.len(), 1);
        let st = &plan.steps[0];
        assert_eq!(
            (st.source_kind, st.source, st.destination, st.variation),
            (SourceKind::PreferredG, "G", "D", 47)
        );
        assert_eq!(plan.resulting.g, None);
        assert_eq!(plan.resulting.a, Some("D"));
    }

    #[test]
    fn two_draws_permutation_samples_new_c_and_keeps_primary_separate() {
        let mut p = params(BlurTechnique::T0);
        p.byte_80 = 1;
        let plan = prepare_blur(&tup(true), &p).unwrap();
        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.steps[0].kind, BlurStepKind::Prepass);
        assert_eq!(plan.steps[0].variation, 9);
        assert_eq!(
            (plan.steps[0].source, plan.steps[0].destination),
            ("G", "D")
        );
        // After first swap G is gone: sample C (= old F), primary A (= old D).
        assert_eq!(plan.steps[1].source_kind, SourceKind::ExplicitAliasC);
        assert_eq!(
            (plan.steps[1].source, plan.steps[1].destination),
            ("F", "A")
        );
        assert_eq!(plan.steps[1].primary_source, "D");
        // swap twice: identity on A..F, G None
        let r = plan.resulting;
        assert_eq!(
            (r.a, r.b, r.c, r.d, r.e, r.f, r.g),
            (
                Some("A"),
                Some("B"),
                Some("C"),
                Some("D"),
                Some("E"),
                Some("F"),
                None
            )
        );
    }

    #[test]
    fn alias_c_only_without_g() {
        let mut p = params(BlurTechnique::T3);
        let with_g = prepare_blur(&tup(true), &p).unwrap();
        assert_eq!(with_g.steps[0].source_kind, SourceKind::PreferredG);
        assert_eq!(with_g.steps[0].source, "G");
        let no_g = prepare_blur(&tup(false), &p).unwrap();
        assert_eq!(no_g.steps[0].source_kind, SourceKind::ExplicitAliasC);
        assert_eq!(no_g.steps[0].source, "C");
        let mut no_alias = tup(false);
        no_alias.c = None;
        assert_eq!(prepare_blur(&no_alias, &p).unwrap().steps[0].source, "A");
    }

    #[test]
    fn missing_resources_error() {
        let mut t = tup(false);
        t.d = None;
        assert_eq!(
            prepare_blur(&t, &params(BlurTechnique::T3)).unwrap_err(),
            TupleError::MissingResource(PostSlot::D)
        );
        let mut t = tup(false);
        t.a = None;
        assert_eq!(
            prepare_blur(&t, &params(BlurTechnique::T3)).unwrap_err(),
            TupleError::MissingResource(PostSlot::A)
        );
        let mut t = tup(false);
        t.c = None;
        let mut p = params(BlurTechnique::T3);
        assert_eq!(prepare_blur(&t, &p).unwrap().steps[0].source, "A");
    }

    #[test]
    fn first_failure_keeps_tuple() {
        let mut p = params(BlurTechnique::T1);
        p.byte_80 = 1;
        let t = tup(true);
        let s = BlurSession::begin(&t, &p).unwrap();
        let o = s.finish();
        assert_eq!(o.tuple, t);
        assert_eq!(
            (o.confirmed_steps, o.total_steps, o.complete()),
            (0, 2, false)
        );
    }

    #[test]
    fn second_failure_preserves_prepass_swap() {
        let mut p = params(BlurTechnique::T1);
        p.byte_80 = 1;
        let t = tup(true);
        let mut s = BlurSession::begin(&t, &p).unwrap();
        assert_eq!(s.pending().unwrap().variation, 10);
        s.confirm_step().unwrap();
        assert_eq!(s.pending().unwrap().kind, BlurStepKind::Final);
        let o = s.finish(); // final draw failed
        assert_eq!(o.tuple, t.clone().swapped());
        assert!(!o.complete());
        assert_eq!(o.confirmed_steps, 1);
    }

    #[test]
    fn full_success_matches_plan() {
        let mut p = params(BlurTechnique::T0);
        p.byte_80 = 1;
        let t = tup(true);
        let plan = prepare_blur(&t, &p).unwrap();
        let mut s = BlurSession::begin(&t, &p).unwrap();
        s.confirm_step().unwrap();
        s.confirm_step().unwrap();
        assert_eq!(s.confirm_step().unwrap_err(), TupleError::NoPendingStep);
        let o = s.finish();
        assert!(o.complete());
        assert_eq!(o.tuple, plan.resulting);
    }

    #[test]
    fn techniques_and_variations() {
        let mut p = params(BlurTechnique::T0);
        assert_eq!(final_variation(&p).unwrap(), 1);
        p.byte_40 = 1;
        assert_eq!(final_variation(&p).unwrap(), 7);
        p.byte_40 = 2; // bit0 clear
        assert_eq!(final_variation(&p).unwrap(), 1);
        p.extra_texture = true;
        assert_eq!(final_variation(&p).unwrap(), 8);

        let mut p = params(BlurTechnique::T1);
        p.byte_40 = 0;
        assert_eq!(final_variation(&p).unwrap(), 2);
        p.byte_40 = 1;
        assert_eq!(final_variation(&p).unwrap(), 11);
        p.byte_40 = 0xFF; // raw, not normalized
        assert_eq!(final_variation(&p).unwrap(), 9 * 255 + 2);

        let mut p = params(BlurTechnique::T2);
        assert_eq!(final_variation(&p).unwrap(), 3);
        p.extra_texture = true;
        assert_eq!(final_variation(&p).unwrap(), 46);
        assert_eq!(final_variation(&params(BlurTechnique::T3)).unwrap(), 47);
    }

    #[test]
    fn prepass_flag_only_t0_t1() {
        for (t, v) in [
            (BlurTechnique::T0, Some(9)),
            (BlurTechnique::T1, Some(10)),
            (BlurTechnique::T2, None),
            (BlurTechnique::T3, None),
        ] {
            let mut p = params(t);
            p.byte_80 = 0xFF;
            assert_eq!(prepass_variation(&p), v);
            p.byte_80 = 0xFE;
            assert_eq!(prepass_variation(&p), None);
        }
    }

    #[test]
    fn arithmetic_overflow_checked() {
        assert!(matches!(
            scaled_variation(u32::MAX),
            Err(TupleError::VariationOverflow { .. })
        ));
        assert_eq!(scaled_variation(u32::MAX / 9).unwrap(), u32::MAX - 1);
        assert!(matches!(
            scaled_variation(u32::MAX / 9 + 1),
            Err(TupleError::VariationOverflow { .. })
        ));
        assert_eq!(scaled_variation(0).unwrap(), 2);
    }

    #[test]
    fn planning_does_not_mutate_input() {
        let t = tup(true);
        let before = t.clone();
        let _ = prepare_blur(&t, &params(BlurTechnique::T3)).unwrap();
        assert_eq!(t, before);
    }
}
