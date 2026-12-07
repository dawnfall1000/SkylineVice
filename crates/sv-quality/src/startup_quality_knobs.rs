//! PC quality settings model for the PS5 build: publishes the engine's own graphics knobs
//! (`graphics.*`, `advancedGraphics.*`) through the SkylineVice overlay settings store and applies
//! them by writing the engine's settings object and letting the ENGINE's own apply path consume it.
//! There is no parallel renderer switch here: a knob changes nothing the engine does not already
//! read from that member.
//!
//! Layers (see `target/handoff-quality-knobs.md`):
//! * [`KNOBS`]: typed table generated from the Scarlett recovery (`_decomp/knobs/out/knob_table.md`);
//!   members/ranges/steps/flags are the Scarlett engine's. PS5 offsets and apply addresses are NOT
//!   assumed equal: they come from [`Ps5Table`] (`startup_quality_knobs_ps5.tsv`, merged from the PS5
//!   recoveries) and only rows marked `verified` are admitted.
//! * [`QualitySettings`]: profile (`Console Base/Pro`, Low..Ultra, Custom) + custom values, persisted
//!   as JSON in the user config dir. The default profile is `Console(Base)`: nothing is written.
//! * [`plan`]: admission. A knob is written only when it is verified for PS5, differs from the console
//!   baseline, and the native replacement it depends on ([`Dep`]) is published in [`Capabilities`].
//! * Apply: [`write_initial`] at the settings constructor/defaults site (first tranche); [`drain_live`]
//!   on the engine thread for knobs that are neither `reset` nor first-apply-only, once the master
//!   apply site is verified. Everything else is restart-only and the overlay says so.
//!
//! Std-only so the unit tests build standalone (`rustc --edition 2024 --test`).
#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::ThreadId;

/// `PE RVA = ELF VA + PE_SHIFT`.
pub const PE_SHIFT: usize = 0x10000;
pub const SETTINGS_FILE: &str = "quality-knobs.json";
pub const FILE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool,
    UInt,
    Int,
    Float,
    /// `QualityLevel`: 0 Low, 1 Medium, 2 High, 3 Ultra (4 Custom is a console marker, never published).
    Level,
    /// Another engine enum (e.g. `ScalingMode`); only the number is known.
    Enum,
}

impl Kind {
    /// Bytes the engine member occupies.
    pub fn size(self) -> usize {
        if self == Kind::Bool { 1 } else { 4 }
    }

    pub fn is_integral(self) -> bool {
        self != Kind::Float
    }

    /// The PS5 recovery names the member storage type, not the engine enum.
    fn ps5_type_ok(self, ty: &str) -> bool {
        match self {
            Kind::Bool => ty == "bool",
            Kind::UInt => ty == "uint32",
            Kind::Int => ty == "int32",
            Kind::Float => ty == "float32",
            Kind::Level | Kind::Enum => ty == "enum32" || ty == "uint32",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Preset {
    /// The preset does not touch the knob; it keeps the console value.
    Console,
    /// `QualityLevel` follows the preset: Low 0 .. Ultra 3 (clamped into the engine range).
    Level,
    Fixed([f64; 4]),
}

/// The native replacement that must exist before a non-console value may be admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dep {
    /// Pure engine state; no native owner needed.
    None,
    RtScene,
    TemporalUpscaler,
    Taa,
    RenderExtent,
    PostFx,
    ShadowTargets,
    Lighting,
    Reflections,
    Water,
    Volumetrics,
    Streaming,
    Hair,
    Effects,
    Geometry,
    /// No native implementation is planned (e.g. console VRS): never admitted.
    Never,
}

impl Dep {
    pub fn label(self) -> &'static str {
        match self {
            Dep::None => "none",
            Dep::RtScene => "native RT scene owner",
            Dep::TemporalUpscaler => "native temporal upscaler",
            Dep::Taa => "native TAA2 resolve",
            Dep::RenderExtent => "engine render-extent router (mode-6 0x02AFC120)",
            Dep::PostFx => "native post-FX sharpen",
            Dep::ShadowTargets => "native shadow target owner",
            Dep::Lighting => "native lighting/GI owners",
            Dep::Reflections => "native reflection/mirror owner",
            Dep::Water => "native water owner",
            Dep::Volumetrics => "native volumetrics owner",
            Dep::Streaming => "native world streaming + texture residency",
            Dep::Hair => "native hair owners",
            Dep::Effects => "native particle/decal/motion-blur owners",
            Dep::Geometry => "native tessellation/terrain/tree owners",
            Dep::Never => "unsupported on PC",
        }
    }

    fn bit(self) -> u32 {
        match self {
            Dep::None | Dep::Never => 0,
            d => 1u32 << (d as u32 - 1),
        }
    }
}

/// Which native replacements the integrator has armed. Default: none (console values only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities(pub u32);

impl Capabilities {
    pub fn with(mut self, dep: Dep) -> Self {
        self.0 |= dep.bit();
        self
    }

    pub fn has(self, dep: Dep) -> bool {
        match dep {
            Dep::None => true,
            Dep::Never => false,
            d => self.0 & d.bit() != 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Knob {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub kind: Kind,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    /// Member offset in the Scarlett settings object. Reference only.
    pub scarlett_off: u32,
    pub scarlett_ctor: Option<f64>,
    pub scarlett_console: Option<f64>,
    /// The Scarlett engine needs a device reset to apply it (restart-only on PC).
    pub reset: bool,
    /// The Scarlett apply path only consumes it on the first apply.
    pub first_apply_only: bool,
    /// Scarlett recovery marked the knob inferred (no verified reader).
    pub inferred: bool,
    pub apply: &'static str,
    pub preset: Preset,
    pub dep: Dep,
}

include!("startup_quality_knobs_table.inc.rs");

pub fn knob(key: &str) -> Option<&'static Knob> {
    KNOBS.iter().find(|k| k.key == key)
}

impl Knob {
    /// Clamp into the engine range and snap to the step grid. Bool and integral kinds round.
    pub fn normalize(&self, value: f64) -> f64 {
        let value = if value.is_finite() { value } else { self.min };
        let value = value.clamp(self.min, self.max);
        if self.kind == Kind::Bool {
            return f64::from(value >= 0.5);
        }
        let step = if self.kind.is_integral() { self.step.max(1.0) } else { self.step };
        let snapped = self.min + ((value - self.min) / step).round() * step;
        // Round away binary noise (0.05 steps) without losing resolution.
        let snapped = (snapped * 1e6).round() / 1e6;
        snapped.clamp(self.min, self.max)
    }

    /// Engine bytes for a value (little endian, `kind.size()` meaningful bytes).
    pub fn encode(&self, value: f64) -> [u8; 4] {
        let v = self.normalize(value);
        match self.kind {
            Kind::Bool => [u8::from(v >= 0.5), 0, 0, 0],
            Kind::Float => (v as f32).to_le_bytes(),
            Kind::Int => (v as i32).to_le_bytes(),
            Kind::UInt | Kind::Level | Kind::Enum => (v as u32).to_le_bytes(),
        }
    }

    pub fn decode(&self, bytes: &[u8]) -> f64 {
        match self.kind {
            Kind::Bool => f64::from(bytes[0] != 0),
            Kind::Float => f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
            Kind::Int => f64::from(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
            _ => f64::from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
        }
    }

    /// Takes effect only through the constructor/defaults site (restart on PC).
    pub fn restart_only(&self) -> bool {
        self.reset || self.first_apply_only
    }

    fn preset_value(&self, index: usize) -> Option<f64> {
        match self.preset {
            Preset::Console => None,
            Preset::Level => Some(self.normalize(index as f64)),
            Preset::Fixed(values) => Some(self.normalize(values[index])),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// PS5 bindings (from the PS5 recoveries) and the verified-only admission data.
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Ps5Binding {
    pub offset: Option<u32>,
    pub type_name: String,
    /// Value the PS5 console constructor/override leaves in the member, when recovered.
    pub console_default: Option<f64>,
    /// Engine consumer named by the recovery (informational; see the master apply site).
    pub apply_va: Option<u32>,
    pub verified: bool,
    pub evidence: String,
}

#[derive(Clone, Debug, Default)]
pub struct Site {
    pub elf_va: Option<u32>,
    /// Expected original bytes (hex) for a patch window.
    pub bytes: String,
    pub verified: bool,
    pub evidence: String,
}

/// Parsed `startup_quality_knobs_ps5.tsv` (merged PS5 knob census), `..._ps5_sites.tsv` (settings
/// object identity, constructor/override return, master apply) and `..._pro.tsv` (Trinity values).
#[derive(Clone, Debug, Default)]
pub struct Ps5Table {
    pub bindings: HashMap<String, Ps5Binding>,
    pub sites: HashMap<String, Site>,
    /// Pro-tier values from the Trinity census: knob -> value.
    pub pro: HashMap<String, f64>,
}

fn parse_u32(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    t.strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .map_or_else(|| t.parse().ok(), |h| u32::from_str_radix(h, 16).ok())
}

/// Leading number of "1 (ctor retained ...)"; None when absent.
fn leading_number(text: &str) -> Option<f64> {
    let t = text.trim();
    let end = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(t.len());
    t[..end].parse().ok()
}

/// Rows of a tab-separated table, cells reordered into `header` order.
fn rows<'a>(text: &'a str, header: &[&str]) -> Result<Vec<Vec<&'a str>>, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let head = lines.next().ok_or("empty table")?;
    let cols: Vec<&str> = head.split('\t').map(str::trim).collect();
    for want in header {
        if !cols.contains(want) {
            return Err(format!("missing column {want}"));
        }
    }
    let at: Vec<usize> = header.iter().map(|h| cols.iter().position(|c| c == h).unwrap_or(usize::MAX)).collect();
    Ok(lines
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            at.iter().map(|&i| cells.get(i).copied().unwrap_or("").trim()).collect()
        })
        .collect())
}

impl Ps5Table {
    pub fn embedded() -> Self {
        let mut table = Self::parse(
            include_str!("startup_quality_knobs_ps5.tsv"),
            include_str!("startup_quality_knobs_ps5_sites.tsv"),
            include_str!("startup_quality_knobs_pro.tsv"),
        )
        .expect("embedded PS5 knob tables are well formed");
        for row in rows(include_str!("overlay/quality-knobs-overlay.tsv"), &["key", "pro_value"])
            .expect("embedded graphics census is well formed")
        {
            if let Some(value) = leading_number(row[1]) {
                table.pro.insert(row[0].to_owned(), value);
            }
        }
        table
    }

    pub fn parse(knobs: &str, sites: &str, pro: &str) -> Result<Self, String> {
        let mut table = Self::default();
        let cols = [
            "knob",
            "ps5_member_offset",
            "type",
            "console_default",
            "apply_function_elf_va",
            "confidence",
            "evidence",
        ];
        for r in rows(knobs, &cols)? {
            let binding = Ps5Binding {
                offset: parse_u32(r[1]),
                type_name: r[2].to_string(),
                console_default: leading_number(r[3]),
                apply_va: parse_u32(r[4]),
                verified: r[5] == "verified",
                evidence: r[6].to_string(),
            };
            if table.bindings.insert(r[0].to_string(), binding).is_some() {
                return Err(format!("duplicate PS5 knob row {}", r[0]));
            }
        }
        for r in rows(sites, &["site", "elf_va", "bytes", "status", "evidence"])? {
            let site = Site {
                elf_va: parse_u32(r[1]),
                bytes: r[2].to_string(),
                verified: r[3] == "verified" && parse_u32(r[1]).is_some(),
                evidence: r[4].to_string(),
            };
            table.sites.insert(r[0].to_string(), site);
        }
        for r in rows(pro, &["knob", "pro_value", "status", "evidence"])? {
            if r[2] == "verified" {
                if let Some(v) = leading_number(r[1]) {
                    table.pro.insert(r[0].to_string(), v);
                }
            }
        }
        Ok(table)
    }

    /// The PS5 member of `knob`, only when the recovery verified it and its storage type matches.
    pub fn verified(&self, knob: &Knob) -> Option<&Ps5Binding> {
        let b = self.bindings.get(knob.key)?;
        (b.verified && b.offset.is_some() && knob.kind.ps5_type_ok(&b.type_name)).then_some(b)
    }

    pub fn site(&self, name: &str) -> Option<&Site> {
        self.sites.get(name).filter(|s| s.verified)
    }

    /// Console (Base tier) value of the knob: the PS5-recovered console default when it lies inside
    /// the engine range (the recovery sometimes captured an unrelated immediate), else the Scarlett
    /// console value as a display reference.
    pub fn base_value(&self, knob: &Knob) -> f64 {
        if let Some(v) = self.verified(knob).and_then(|b| b.console_default) {
            if v >= knob.min && v <= knob.max {
                return knob.normalize(v);
            }
        }
        knob.normalize(knob.scarlett_console.or(knob.scarlett_ctor).unwrap_or(knob.min))
    }
}

// ---------------------------------------------------------------------------------------------
// Profiles and persisted settings.
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Base,
    Pro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// The console build's own values. `Pro` = the Trinity tier at maximum quality.
    Console(Tier),
    Low,
    Medium,
    High,
    Ultra,
    Custom,
}

impl Profile {
    pub const ALL: [Profile; 7] = [
        Profile::Console(Tier::Base),
        Profile::Console(Tier::Pro),
        Profile::Low,
        Profile::Medium,
        Profile::High,
        Profile::Ultra,
        Profile::Custom,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Profile::Console(Tier::Base) => "console-base",
            Profile::Console(Tier::Pro) => "console-pro",
            Profile::Low => "low",
            Profile::Medium => "medium",
            Profile::High => "high",
            Profile::Ultra => "ultra",
            Profile::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::Console(Tier::Base) => "Console tier: Base",
            Profile::Console(Tier::Pro) => "Console tier: Pro (max quality)",
            Profile::Low => "Low",
            Profile::Medium => "Medium",
            Profile::High => "High",
            Profile::Ultra => "Ultra",
            Profile::Custom => "Custom",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }

    pub fn index(self) -> i32 {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0) as i32
    }

    pub fn from_index(index: i32) -> Self {
        usize::try_from(index)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .unwrap_or(Profile::Console(Tier::Base))
    }

    fn preset_index(self) -> Option<usize> {
        match self {
            Profile::Low => Some(0),
            Profile::Medium => Some(1),
            Profile::High => Some(2),
            Profile::Ultra => Some(3),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct QualitySettings {
    pub profile: Profile,
    /// Explicit values, honoured only by [`Profile::Custom`].
    pub custom: BTreeMap<String, f64>,
}

impl Default for QualitySettings {
    fn default() -> Self {
        Self { profile: Profile::Console(Tier::Base), custom: BTreeMap::new() }
    }
}

impl QualitySettings {
    /// The value a knob has under the current profile (normalized into the engine range).
    pub fn effective(&self, knob: &Knob, ps5: &Ps5Table) -> f64 {
        let base = ps5.base_value(knob);
        let value = match self.profile {
            Profile::Console(Tier::Base) => base,
            // Never substitute Scarlett Ultra for a missing Trinity value.
            Profile::Console(Tier::Pro) => ps5.pro.get(knob.key).copied().unwrap_or(base),
            Profile::Custom => self.custom.get(knob.key).copied().unwrap_or(base),
            p => p.preset_index().and_then(|i| knob.preset_value(i)).unwrap_or(base),
        };
        knob.normalize(value)
    }

    /// A panel edit of one knob: any non-Custom profile forks into Custom first so the other
    /// knobs keep what the user was seeing.
    pub fn edit(&mut self, knob: &Knob, value: f64, ps5: &Ps5Table) {
        if self.profile != Profile::Custom {
            self.custom = KNOBS.iter().map(|k| (k.key.to_string(), self.effective(k, ps5))).collect();
            self.profile = Profile::Custom;
        }
        self.custom.insert(knob.key.to_string(), knob.normalize(value));
    }

    pub fn set_profile(&mut self, profile: Profile) {
        self.profile = profile;
    }

    pub fn to_json(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{{\n  \"version\": {FILE_VERSION},\n  \"profile\": \"{}\",\n  \"custom\": {{",
            self.profile.key()
        );
        let mut first = true;
        for (key, value) in &self.custom {
            if knob(key).is_none() || !value.is_finite() {
                continue;
            }
            let _ = write!(out, "{}\n    \"{key}\": {value}", if first { "" } else { "," });
            first = false;
        }
        out.push_str(if first { "}\n}\n" } else { "\n  }\n}\n" });
        out
    }

    /// Tolerant load: unknown keys, wrong types and out-of-range values are dropped/clamped; a file
    /// that does not parse yields the console defaults (never an error that blocks the title).
    pub fn from_json(text: &str) -> Self {
        let Some(json::Value::Object(root)) = json::parse(text) else { return Self::default() };
        let mut out = Self::default();
        if let Some(json::Value::Number(v)) = root.get("version") {
            if *v as u32 != FILE_VERSION {
                return out;
            }
        }
        if let Some(json::Value::String(p)) = root.get("profile") {
            out.profile = Profile::from_key(p).unwrap_or(out.profile);
        }
        if let Some(json::Value::Object(custom)) = root.get("custom") {
            for (key, value) in custom {
                if let (Some(k), json::Value::Number(v)) = (knob(key), value) {
                    out.custom.insert(key.clone(), k.normalize(*v));
                }
            }
        }
        out
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).map(|t| Self::from_json(&t)).unwrap_or_default()
    }

    /// Atomic replace (temp file + rename) so a crash never leaves a half-written settings file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(&tmp, path)
    }
}

/// `SKYLINEVICE_CONFIG_DIR` (tests, portable installs), else `%APPDATA%\SkylineVice`, else
/// `$XDG_CONFIG_HOME/skylinevice`, else `~/.config/skylinevice`.
pub fn config_dir_with(env: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let get = |name: &str| env(name).filter(|p| !p.as_os_str().is_empty());
    get("SKYLINEVICE_CONFIG_DIR")
        .or_else(|| get("APPDATA").map(|p| p.join("SkylineVice")))
        .or_else(|| get("XDG_CONFIG_HOME").map(|p| p.join("skylinevice")))
        .or_else(|| get("HOME").map(|p| p.join(".config").join("skylinevice")))
}

pub fn config_dir() -> Option<PathBuf> {
    config_dir_with(&|name| std::env::var_os(name).map(PathBuf::from))
}

pub fn settings_path() -> Option<PathBuf> {
    Some(config_dir()?.join(SETTINGS_FILE))
}

/// Minimal JSON reader for the flat settings file.
mod json {
    use std::collections::BTreeMap;

    #[derive(Debug)]
    pub enum Value {
        Null,
        Bool(bool),
        Number(f64),
        String(String),
        Array(Vec<Value>),
        Object(BTreeMap<String, Value>),
    }

    pub fn parse(text: &str) -> Option<Value> {
        let mut p = Parser { s: text.as_bytes(), i: 0, depth: 0 };
        let v = p.value()?;
        p.ws();
        (p.i == p.s.len()).then_some(v)
    }

    struct Parser<'a> {
        s: &'a [u8],
        i: usize,
        depth: u32,
    }

    impl Parser<'_> {
        fn ws(&mut self) {
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
        }

        fn eat(&mut self, c: u8) -> Option<()> {
            self.ws();
            (self.s.get(self.i) == Some(&c)).then(|| self.i += 1)
        }

        fn value(&mut self) -> Option<Value> {
            self.ws();
            if self.depth > 16 {
                return None;
            }
            match *self.s.get(self.i)? {
                b'{' => {
                    self.i += 1;
                    self.depth += 1;
                    let mut map = BTreeMap::new();
                    self.ws();
                    if self.s.get(self.i) == Some(&b'}') {
                        self.i += 1;
                    } else {
                        loop {
                            self.ws();
                            let key = self.string()?;
                            self.eat(b':')?;
                            map.insert(key, self.value()?);
                            self.ws();
                            match self.s.get(self.i)? {
                                b',' => self.i += 1,
                                b'}' => {
                                    self.i += 1;
                                    break;
                                }
                                _ => return None,
                            }
                        }
                    }
                    self.depth -= 1;
                    Some(Value::Object(map))
                }
                b'[' => {
                    self.i += 1;
                    self.depth += 1;
                    let mut items = Vec::new();
                    self.ws();
                    if self.s.get(self.i) == Some(&b']') {
                        self.i += 1;
                    } else {
                        loop {
                            items.push(self.value()?);
                            self.ws();
                            match self.s.get(self.i)? {
                                b',' => self.i += 1,
                                b']' => {
                                    self.i += 1;
                                    break;
                                }
                                _ => return None,
                            }
                        }
                    }
                    self.depth -= 1;
                    Some(Value::Array(items))
                }
                b'"' => self.string().map(Value::String),
                b't' => self.word("true", Value::Bool(true)),
                b'f' => self.word("false", Value::Bool(false)),
                b'n' => self.word("null", Value::Null),
                _ => self.number(),
            }
        }

        fn word(&mut self, w: &str, v: Value) -> Option<Value> {
            self.s[self.i..].starts_with(w.as_bytes()).then(|| {
                self.i += w.len();
                v
            })
        }

        fn number(&mut self) -> Option<Value> {
            let start = self.i;
            while self.s.get(self.i).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
                self.i += 1;
            }
            std::str::from_utf8(&self.s[start..self.i])
                .ok()?
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(Value::Number)
        }

        fn string(&mut self) -> Option<String> {
            if self.s.get(self.i) != Some(&b'"') {
                return None;
            }
            self.i += 1;
            let mut out = Vec::new();
            loop {
                match *self.s.get(self.i)? {
                    b'"' => {
                        self.i += 1;
                        return String::from_utf8(out).ok();
                    }
                    b'\\' => {
                        self.i += 1;
                        out.push(match *self.s.get(self.i)? {
                            b'n' => b'\n',
                            b't' => b'\t',
                            b'r' => b'\r',
                            c @ (b'"' | b'\\' | b'/') => c,
                            _ => return None, // \u escapes never occur in our keys
                        });
                        self.i += 1;
                    }
                    c => {
                        out.push(c);
                        self.i += 1;
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Admission and apply.
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// Written at the constructor/defaults site only (reset flag, first-apply-only, or no verified
    /// master apply yet).
    Initial,
    /// May also be written on the engine thread, followed by the master apply.
    Live,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Write {
    pub key: &'static str,
    pub offset: u32,
    pub size: u8,
    pub bytes: [u8; 4],
    pub value: f64,
    pub timing: Timing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decline {
    /// No verified PS5 member (unverified, wrong storage type, or no offset).
    Ps5Unverified,
    AtBaseline,
    Dependency(Dep),
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub writes: Vec<Write>,
    pub declined: Vec<(&'static str, Decline)>,
    /// True when the master apply site is verified, so `Live` writes can be pushed at runtime.
    pub live_capable: bool,
}

impl Plan {
    pub fn initial(&self) -> impl Iterator<Item = &Write> {
        self.writes.iter()
    }

    pub fn live(&self) -> impl Iterator<Item = &Write> {
        self.writes.iter().filter(|w| w.timing == Timing::Live)
    }

    pub fn declined_reason(&self, key: &str) -> Option<&Decline> {
        self.declined.iter().find(|(k, _)| *k == key).map(|(_, d)| d)
    }
}

/// Admit knobs for the engine: verified for PS5, away from the console baseline, dependency armed.
/// Under `Console(Base)` this is always empty (the default install changes no behaviour).
pub fn plan(settings: &QualitySettings, ps5: &Ps5Table, caps: Capabilities) -> Plan {
    let mut plan = Plan { live_capable: ps5.site("settings_apply_master").is_some(), ..Plan::default() };
    for knob in KNOBS {
        let Some(binding) = ps5.verified(knob) else {
            plan.declined.push((knob.key, Decline::Ps5Unverified));
            continue;
        };
        let value = settings.effective(knob, ps5);
        if value == ps5.base_value(knob) {
            plan.declined.push((knob.key, Decline::AtBaseline));
            continue;
        }
        if !caps.has(knob.dep) {
            plan.declined.push((knob.key, Decline::Dependency(knob.dep)));
            continue;
        }
        let timing = if knob.restart_only() || !plan.live_capable { Timing::Initial } else { Timing::Live };
        plan.writes.push(Write {
            key: knob.key,
            offset: binding.offset.unwrap_or_default(),
            size: knob.kind.size() as u8,
            bytes: knob.encode(value),
            value,
            timing,
        });
    }
    plan
}

/// The engine settings object being edited (the real guest object, or a test buffer).
pub trait SettingsObject {
    fn len(&self) -> usize;
    fn write(&mut self, offset: u32, bytes: &[u8]);
    fn read(&self, offset: u32, out: &mut [u8]);
}

pub struct RawObject {
    pub base: *mut u8,
    pub len: usize,
}

impl SettingsObject for RawObject {
    fn len(&self) -> usize {
        self.len
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) {
        // SAFETY: the creator of `RawObject` guarantees `base..base+len` is the live settings
        // object; `write_initial` bounds-checks `offset + size <= len` first.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.base.add(offset as usize), bytes.len()) }
    }

    fn read(&self, offset: u32, out: &mut [u8]) {
        // SAFETY: as for `write`.
        unsafe { std::ptr::copy_nonoverlapping(self.base.add(offset as usize), out.as_mut_ptr(), out.len()) }
    }
}

/// First tranche: write every admitted value at the constructor/defaults site, after the engine's
/// console overrides ran. Bounds-checked; one write outside the object fails the whole call with
/// nothing written.
pub fn write_initial(object: &mut dyn SettingsObject, plan: &Plan) -> Result<u32, String> {
    validate_writes(object, &plan.writes)?;
    Ok(write_batch(object, &plan.writes))
}

fn validate_writes(object: &dyn SettingsObject, writes: &[Write]) -> Result<(), String> {
    for w in writes {
        if !matches!(w.size, 1 | 4) || w.offset as usize + usize::from(w.size) > object.len() {
            return Err(format!("{} +{:#x}: invalid settings write size {}", w.key, w.offset, w.size));
        }
    }
    Ok(())
}

fn write_batch(object: &mut dyn SettingsObject, writes: &[Write]) -> u32 {
    for w in writes {
        object.write(w.offset, &w.bytes[..usize::from(w.size)]);
    }
    writes.len() as u32
}

/// Installer-free initial-values tranche: the (key, offset, console bytes) of every PS5-verified
/// knob. Writing exactly these bytes into an object that still holds the console defaults is a
/// no-op, which is what makes the tranche safe to land before any native replacement exists.
pub fn console_values(ps5: &Ps5Table) -> Vec<(&'static str, u32, [u8; 4])> {
    KNOBS
        .iter()
        .filter_map(|k| {
            let b = ps5.verified(k)?;
            Some((k.key, b.offset?, k.encode(ps5.base_value(k))))
        })
        .collect()
}

/// The engine's master apply, called after live writes (verified site only).
pub trait MasterApply {
    /// `first_apply == false`: the settings object already exists and is live.
    fn apply(&mut self, first_apply: bool) -> Result<(), String>;
}

static PENDING: Mutex<Option<Vec<Write>>> = Mutex::new(None);
static ENGINE_THREAD: Mutex<Option<ThreadId>> = Mutex::new(None);

/// Record the thread that runs the settings constructor site as the engine thread.
pub fn note_engine_thread() {
    if let Ok(mut t) = ENGINE_THREAD.lock() {
        t.get_or_insert_with(|| std::thread::current().id());
    }
}

/// Queue the `Live` writes of `plan` for the engine thread (replaces anything not yet drained).
pub fn publish_live(plan: &Plan) {
    if let Ok(mut pending) = PENDING.lock() {
        let writes: Vec<Write> = plan.live().cloned().collect();
        *pending = (!writes.is_empty()).then_some(writes);
    }
}

/// Engine-thread pump: write queued values, then run the engine's master apply once. A call from any
/// other thread, or before the engine thread is known, does nothing and keeps the queue.
pub fn drain_live(object: &mut dyn SettingsObject, apply: &mut dyn MasterApply) -> Result<u32, String> {
    let engine = *ENGINE_THREAD.lock().map_err(|e| e.to_string())?;
    if engine != Some(std::thread::current().id()) {
        return Ok(0);
    }
    let writes = {
        let mut pending = PENDING.lock().map_err(|e| e.to_string())?;
        let Some(writes) = pending.as_deref() else { return Ok(0) };
        validate_writes(object, writes)?;
        std::mem::take(&mut *pending).unwrap_or_default()
    };
    // The host must supply a staged settings object, not the current app snapshot:
    // the stock apply computes diffs against that snapshot and owns publication.
    let n = write_batch(object, &writes);
    apply.apply(false)?;
    Ok(n)
}

// ---------------------------------------------------------------------------------------------
// Process state and the exported constructor-site bridge.
// ---------------------------------------------------------------------------------------------

struct Published {
    settings: QualitySettings,
    caps: Capabilities,
    ps5: Ps5Table,
}

static PUBLISHED: Mutex<Option<Published>> = Mutex::new(None);

fn load_state() -> Published {
    Published {
        settings: settings_path().map(|p| QualitySettings::load(&p)).unwrap_or_default(),
        caps: Capabilities::default(),
        ps5: Ps5Table::embedded(),
    }
}

/// Integrator: arm the native replacements that exist (see the handoff dependency list).
pub fn publish_capabilities(caps: Capabilities) {
    if let Ok(mut p) = PUBLISHED.lock() {
        p.get_or_insert_with(load_state).caps = caps;
    }
}

/// Overlay: publish the current settings; queues the live subset for the engine thread.
pub fn publish_settings(settings: QualitySettings) {
    if let Ok(mut p) = PUBLISHED.lock() {
        let state = p.get_or_insert_with(load_state);
        state.settings = settings;
        publish_live(&plan(&state.settings, &state.ps5, state.caps));
    }
}

/// Constructor/defaults-site bridge (thunk after the engine's console-override function, owner
/// qualified by the settings vtable). Returns 0 = nothing written (stock continues), 1 = values
/// written. Any refusal is logged and returns 0: the title then runs with console values.
///
/// # Safety
/// `object` is the live settings object whose constructor/console-override just ran.
pub unsafe extern "sysv64" fn skylinevice_quality_knobs_initial(image: usize, object: *mut u8) -> u32 {
    let run = || -> Result<u32, String> {
        let mut guard = PUBLISHED.lock().map_err(|e| e.to_string())?;
        let state = guard.get_or_insert_with(load_state);
        let plan = plan(&state.settings, &state.ps5, state.caps);
        if plan.writes.is_empty() {
            return Ok(0);
        }
        let vtable = state.ps5.site("settings_vtable").and_then(|s| s.elf_va).ok_or("settings vtable not verified")?;
        let size = state.ps5.site("settings_object_size").and_then(|s| s.elf_va).ok_or("settings size not verified")?;
        if object.is_null() || (object as usize) & 7 != 0 {
            return Err("settings object is null or misaligned".into());
        }
        let expect = image.checked_add(PE_SHIFT + vtable as usize).ok_or("vtable address overflow")?;
        // SAFETY: the thunk passes the object it just saw constructed; the vtable word is readable.
        let actual = unsafe { object.cast::<usize>().read() };
        if actual != expect {
            return Err(format!("not the settings object (vtable {actual:#x} != {expect:#x})"));
        }
        note_engine_thread();
        publish_live(&plan);
        let mut raw = RawObject { base: object, len: size as usize };
        write_initial(&mut raw, &plan).map(|_| 1)
    };
    match run() {
        Ok(v) => v,
        Err(error) => {
            eprintln!("[arena] quality knobs initial values: {error}");
            0
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Overlay model.
// ---------------------------------------------------------------------------------------------

/// What the SkylineVice overlay settings store offers (`overlay::options::Settings`; the impl and
/// the one-line registration are in `startup_quality_knobs_overlay.rs`).
pub trait OverlayStore {
    fn register_toggle(&mut self, key: &str, label: &str, detail: &str, default: bool, restart: bool) -> usize;
    #[allow(clippy::too_many_arguments)]
    fn register_number(
        &mut self,
        key: &str,
        label: &str,
        detail: &str,
        range: (i32, i32),
        step: i32,
        divisor: u32,
        default: i32,
        restart: bool,
    ) -> usize;
    fn value(&self, index: usize) -> i32;
    fn set_value(&mut self, index: usize, value: i32);
    fn take_changes(&mut self) -> Vec<(usize, i32)>;
}

/// Integer ticks for the overlay: shown value = ticks / divisor.
pub fn overlay_scale(knob: &Knob) -> (u32, i32) {
    let divisor = if knob.kind == Kind::Float {
        [1u32, 10, 100, 1000]
            .into_iter()
            .find(|d| {
                let x = knob.step * f64::from(*d);
                (x - x.round()).abs() < 1e-6
            })
            .unwrap_or(1000)
    } else {
        1
    };
    (divisor, ((knob.step * f64::from(divisor)).round() as i32).max(1))
}

pub fn to_ticks(knob: &Knob, value: f64) -> i32 {
    (value * f64::from(overlay_scale(knob).0)).round() as i32
}

pub fn from_ticks(knob: &Knob, ticks: i32) -> f64 {
    knob.normalize(f64::from(ticks) / f64::from(overlay_scale(knob).0))
}

pub const PROFILE_KEY: &str = "quality.profile";

pub fn overlay_key(knob: &Knob) -> String {
    format!("quality.{}", knob.key.replace("advancedGraphics.", "adv.").replace("graphics.", "gfx."))
}

pub struct QualityModel {
    pub settings: QualitySettings,
    pub ps5: Ps5Table,
    pub caps: Capabilities,
    profile_index: usize,
    entries: Vec<(usize, usize)>, // (overlay index, KNOBS index)
    path: Option<PathBuf>,
}

impl QualityModel {
    /// Register the profile selector and one entry per knob (our settings only).
    pub fn register(store: &mut dyn OverlayStore, path: Option<PathBuf>, caps: Capabilities) -> Self {
        let ps5 = Ps5Table::embedded();
        let settings = path.as_deref().map(QualitySettings::load).unwrap_or_default();
        let names: Vec<_> = Profile::ALL.iter().map(|p| p.label()).collect();
        let profile_index = store.register_number(
            PROFILE_KEY,
            "Quality profile",
            &format!("0..6: {}. Console tier Base is the shipped behaviour.", names.join(" / ")),
            (0, Profile::ALL.len() as i32 - 1),
            1,
            1,
            0,
            false,
        );
        let mut model = Self { settings, ps5, caps, profile_index, entries: Vec::new(), path };
        let live = model.ps5.site("settings_apply_master").is_some();
        for (i, k) in KNOBS.iter().enumerate() {
            let verified = model.ps5.verified(k).is_some();
            let detail = format!(
                "{} | PS5: {} | needs: {}",
                k.key,
                if verified { "verified" } else { "unverified (not applied)" },
                k.dep.label()
            );
            let restart = k.restart_only() || !live;
            let (divisor, step) = overlay_scale(k);
            let default = to_ticks(k, model.settings.effective(k, &model.ps5));
            let key = overlay_key(k);
            let index = if k.kind == Kind::Bool {
                store.register_toggle(&key, k.label, &detail, default != 0, restart)
            } else {
                let range = (to_ticks(k, k.min), to_ticks(k, k.max));
                store.register_number(&key, k.label, &detail, range, step, divisor, default, restart)
            };
            model.entries.push((index, i));
        }
        model.refresh(store);
        model
    }

    /// Show the values of the current profile in the panel (does not report changes).
    pub fn refresh(&self, store: &mut dyn OverlayStore) {
        store.set_value(self.profile_index, self.settings.profile.index());
        for &(index, i) in &self.entries {
            let k = &KNOBS[i];
            store.set_value(index, to_ticks(k, self.settings.effective(k, &self.ps5)));
        }
    }

    /// Consume panel edits; saves the file and returns the new admission plan when anything changed.
    /// The caller then `publish_settings(model.settings.clone())` to queue the live subset.
    pub fn poll(&mut self, store: &mut dyn OverlayStore) -> Option<Plan> {
        let changes = store.take_changes();
        if changes.is_empty() {
            return None;
        }
        for (index, ticks) in changes {
            if index == self.profile_index {
                self.settings.set_profile(Profile::from_index(ticks));
            } else if let Some(&(_, i)) = self.entries.iter().find(|(o, _)| *o == index) {
                let k = &KNOBS[i];
                self.settings.edit(k, from_ticks(k, ticks), &self.ps5);
            }
        }
        self.refresh(store);
        if let Some(path) = &self.path {
            if let Err(error) = self.settings.save(path) {
                eprintln!("[arena] quality knobs save {}: {error}", path.display());
            }
        }
        Some(plan(&self.settings, &self.ps5, self.caps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Buffer(Vec<u8>);

    impl SettingsObject for Buffer {
        fn len(&self) -> usize {
            self.0.len()
        }

        fn write(&mut self, offset: u32, bytes: &[u8]) {
            self.0[offset as usize..offset as usize + bytes.len()].copy_from_slice(bytes);
        }

        fn read(&self, offset: u32, out: &mut [u8]) {
            out.copy_from_slice(&self.0[offset as usize..offset as usize + out.len()]);
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let base = std::env::var_os("SKYLINEVICE_TEST_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("quality-knobs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A PS5 table where every published knob is "verified" at a synthetic offset (tests only).
    fn synthetic_table() -> Ps5Table {
        let mut t = Ps5Table::default();
        for (i, k) in KNOBS.iter().enumerate() {
            let ty = match k.kind {
                Kind::Bool => "bool",
                Kind::UInt => "uint32",
                Kind::Int => "int32",
                Kind::Float => "float32",
                _ => "enum32",
            };
            t.bindings.insert(
                k.key.into(),
                Ps5Binding {
                    offset: Some(0x20 + 4 * i as u32),
                    type_name: ty.into(),
                    console_default: k.scarlett_console,
                    apply_va: None,
                    verified: true,
                    evidence: "synthetic".into(),
                },
            );
        }
        t
    }

    fn with_master(mut t: Ps5Table) -> Ps5Table {
        t.sites.insert(
            "settings_apply_master".into(),
            Site { elf_va: Some(0x1000), bytes: String::new(), verified: true, evidence: "synthetic".into() },
        );
        t
    }

    fn all_caps() -> Capabilities {
        [
            Dep::RtScene,
            Dep::TemporalUpscaler,
            Dep::Taa,
            Dep::RenderExtent,
            Dep::PostFx,
            Dep::ShadowTargets,
            Dep::Lighting,
            Dep::Reflections,
            Dep::Water,
            Dep::Volumetrics,
            Dep::Streaming,
            Dep::Hair,
            Dep::Effects,
            Dep::Geometry,
        ]
        .into_iter()
        .fold(Capabilities::default(), Capabilities::with)
    }

    #[test]
    fn console_values_tranche_is_identity_on_console_defaults() {
        let ps5 = Ps5Table::embedded();
        let values = console_values(&ps5);
        assert!(!values.is_empty());
        let mut object = Buffer(vec![0xAA; 0x290]);
        for (_, offset, bytes) in &values {
            object.0[*offset as usize..*offset as usize + 4].copy_from_slice(bytes);
        }
        let before = object.0.clone();
        let plan = plan(&QualitySettings::default(), &ps5, all_caps());
        assert_eq!(write_initial(&mut object, &plan), Ok(0));
        assert_eq!(object.0, before);
        for (key, offset, _) in &values {
            assert!((*offset as usize) + 4 <= 0x290, "{key} outside the 0x290 collection");
        }
    }

    #[test]
    fn table_is_well_formed() {
        assert!(KNOBS.len() >= 60);
        let mut seen = std::collections::HashSet::new();
        for k in KNOBS {
            assert!(seen.insert(k.key), "duplicate {}", k.key);
            assert!(k.min < k.max, "{}", k.key);
            assert!(k.step > 0.0, "{}", k.key);
            for v in [k.scarlett_ctor, k.scarlett_console].into_iter().flatten() {
                // Console markers outside the published range (e.g. 4 Custom) are allowed; the
                // normalized form must land inside.
                assert!(k.normalize(v) >= k.min && k.normalize(v) <= k.max, "{}", k.key);
            }
            if let Preset::Fixed(values) = k.preset {
                for v in values {
                    assert_eq!(k.normalize(v), v, "{} preset {v} off grid/range", k.key);
                }
            }
            assert_eq!(k.decode(&k.encode(k.max)) as f32, k.normalize(k.max) as f32, "{}", k.key);
        }
        for key in [
            "graphics.fsrQuality",
            "graphics.taa",
            "advancedGraphics.bvhQuality",
            "advancedGraphics.scalingMode",
            "advancedGraphics.sharpenIntensity",
            "advancedGraphics.rtDirectionalShadows",
            "graphics.directionalShadowQuality",
            "advancedGraphics.textureStreamingQuality",
        ] {
            assert!(knob(key).is_some(), "{key} not published");
        }
    }

    #[test]
    fn native_dependencies_are_recorded() {
        assert_eq!(knob("advancedGraphics.bvhQuality").unwrap().dep, Dep::RtScene);
        assert_eq!(knob("advancedGraphics.rtLocalShadows").unwrap().dep, Dep::RtScene);
        assert_eq!(knob("graphics.fsrQuality").unwrap().dep, Dep::TemporalUpscaler);
        assert_eq!(knob("advancedGraphics.scalingMode").unwrap().dep, Dep::RenderExtent);
        assert_eq!(knob("advancedGraphics.textureStreamingQuality").unwrap().dep, Dep::Streaming);
        assert_eq!(knob("advancedGraphics.vrsEnabled").unwrap().dep, Dep::Never);
        assert!(knob("graphics.hairQuality").unwrap().restart_only());
        assert!(knob("graphics.fsrQuality").unwrap().restart_only());
    }

    #[test]
    fn default_profile_writes_nothing() {
        let s = QualitySettings::default();
        assert_eq!(s.profile, Profile::Console(Tier::Base));
        assert!(plan(&s, &synthetic_table(), all_caps()).writes.is_empty());
        assert!(plan(&s, &Ps5Table::embedded(), all_caps()).writes.is_empty());
    }

    #[test]
    fn unverified_rows_are_never_admitted() {
        let ps5 = Ps5Table::embedded();
        let mut s = QualitySettings::default();
        s.set_profile(Profile::Ultra);
        for w in &plan(&s, &ps5, all_caps()).writes {
            assert!(ps5.verified(knob(w.key).unwrap()).is_some(), "{} admitted without verification", w.key);
        }
        let none = plan(&s, &Ps5Table::default(), all_caps());
        assert!(none.writes.is_empty());
        assert!(none.declined.iter().all(|(_, d)| *d == Decline::Ps5Unverified));
        // A verified row with the wrong storage type or a missing offset stays unverified.
        let mut t = synthetic_table();
        t.bindings.get_mut("graphics.taa").unwrap().type_name = "float32".into();
        t.bindings.get_mut("graphics.hairQuality").unwrap().offset = None;
        let p = plan(&s, &t, all_caps());
        assert_eq!(p.declined_reason("graphics.taa"), Some(&Decline::Ps5Unverified));
        assert_eq!(p.declined_reason("graphics.hairQuality"), Some(&Decline::Ps5Unverified));
    }

    #[test]
    fn dependencies_gate_admission() {
        let ps5 = synthetic_table();
        let mut s = QualitySettings::default();
        s.set_profile(Profile::Ultra);
        let none = plan(&s, &ps5, Capabilities::default());
        assert!(none.writes.iter().all(|w| knob(w.key).unwrap().dep == Dep::None), "{:?}", none.writes);
        assert_eq!(none.declined_reason("advancedGraphics.bvhQuality"), Some(&Decline::Dependency(Dep::RtScene)));
        let all = plan(&s, &ps5, all_caps());
        let bvh = all.writes.iter().find(|w| w.key == "advancedGraphics.bvhQuality").expect("bvh admitted");
        assert_eq!(bvh.value, 3.0);
        assert!(all.writes.iter().all(|w| w.key != "advancedGraphics.vrsEnabled"));
        // Without a verified master apply every write is initial-only.
        assert!(all.writes.iter().all(|w| w.timing == Timing::Initial));
        // With it, restart-only knobs stay Initial and the rest become Live.
        let live = plan(&s, &with_master(ps5), all_caps());
        assert!(live.live_capable);
        assert_eq!(live.writes.iter().find(|w| w.key == "graphics.hairQuality").unwrap().timing, Timing::Initial);
        assert_eq!(live.writes.iter().find(|w| w.key == "advancedGraphics.lodScale").unwrap().timing, Timing::Live);
    }

    #[test]
    fn edit_forks_to_custom_and_keeps_other_values() {
        let ps5 = synthetic_table();
        let mut s = QualitySettings::default();
        s.set_profile(Profile::High);
        let aniso = knob("graphics.anisotropicFiltering").unwrap();
        let before = s.effective(aniso, &ps5);
        s.edit(knob("graphics.taa").unwrap(), 0.0, &ps5);
        assert_eq!(s.profile, Profile::Custom);
        assert_eq!(s.effective(aniso, &ps5), before);
        assert_eq!(s.effective(knob("graphics.taa").unwrap(), &ps5), 0.0);
    }

    #[test]
    fn pro_tier_uses_census_values_without_ultra_fallback() {
        let mut ps5 = synthetic_table();
        let mut s = QualitySettings::default();
        s.set_profile(Profile::Console(Tier::Pro));
        let bvh = knob("advancedGraphics.bvhQuality").unwrap();
        assert_eq!(s.effective(bvh, &ps5), ps5.base_value(bvh));
        ps5.pro.insert(bvh.key.into(), 2.0);
        assert_eq!(s.effective(bvh, &ps5), 2.0);
    }

    #[test]
    fn json_roundtrip_ranges_and_tolerance() {
        let dir = scratch("json");
        let path = dir.join(SETTINGS_FILE);
        let mut s = QualitySettings { profile: Profile::Custom, custom: BTreeMap::new() };
        s.custom.insert("graphics.taa".into(), 2.0);
        s.custom.insert("advancedGraphics.lodScale".into(), 0.85);
        s.save(&path).unwrap();
        assert_eq!(QualitySettings::load(&path), s);
        // Out-of-range, unknown and wrong-typed entries are clamped or dropped.
        std::fs::write(
            &path,
            r#"{"version":1,"profile":"custom","custom":{"graphics.taa":99,"advancedGraphics.lodScale":-3,"nope":1,"graphics.hairQuality":"x"}}"#,
        )
        .unwrap();
        let l = QualitySettings::load(&path);
        assert_eq!(l.custom.get("graphics.taa"), Some(&2.0));
        assert_eq!(l.custom.get("advancedGraphics.lodScale"), Some(&0.75));
        assert_eq!(l.custom.len(), 2);
        for text in ["", "{", "[1]", r#"{"version":2,"profile":"ultra"}"#, "\u{0}\u{0}"] {
            assert_eq!(QualitySettings::from_json(text), QualitySettings::default(), "{text:?}");
        }
        assert_eq!(QualitySettings::load(&dir.join("missing.json")), QualitySettings::default());
        // Extremes saved above the engine range come back inside it, for every knob.
        let mut s = QualitySettings { profile: Profile::Custom, custom: BTreeMap::new() };
        for k in KNOBS {
            s.custom.insert(k.key.into(), k.max + 1.0);
        }
        let l = QualitySettings::from_json(&s.to_json());
        for k in KNOBS {
            let v = l.custom[k.key];
            assert!(v >= k.min && v <= k.max, "{} {v}", k.key);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn config_dir_precedence() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| PathBuf::from(v))
        };
        let a = env(&[("SKYLINEVICE_CONFIG_DIR", "C:/x"), ("APPDATA", "C:/roam")]);
        assert_eq!(config_dir_with(&a), Some(PathBuf::from("C:/x")));
        let b = env(&[("APPDATA", "C:/roam"), ("HOME", "C:/h")]);
        assert_eq!(config_dir_with(&b), Some(PathBuf::from("C:/roam").join("SkylineVice")));
        let c = env(&[("HOME", "/h")]);
        assert_eq!(config_dir_with(&c), Some(PathBuf::from("/h").join(".config").join("skylinevice")));
        assert_eq!(config_dir_with(&env(&[])), None);
    }

    #[test]
    fn tables_parse_with_the_worker_schema() {
        let knobs = "knob\tps5_member_offset\ttype\tconsole_default\tapply_function_elf_va\tengine_state_elf_va\treaders\tconfidence\tevidence\n\
                     graphics.hairQuality\t0x5C\tenum32\t0 (ctor retained by checked override)\t0x03F73560\t\t\tverified\tx\n\
                     graphics.particleQuality\t0x6C\tenum32\t1080\t0x08D37CC0\t\t\tverified\ty\n\
                     graphics.textureQuality\t0x80\tenum32\t0\t\t\t\tinferred\tz\n";
        let sites = "site\telf_va\tbytes\tstatus\tevidence\nsettings_vtable\t0x0A91D248\t\tverified\tt\nsettings_apply_master\t0x03F73560\t554889e5\tunverified\tt\n";
        let pro = "knob\tpro_value\tstatus\tevidence\nadvancedGraphics.bvhQuality\t2\tverified\tt\nx\t1\tunverified\tt\n";
        let t = Ps5Table::parse(knobs, sites, pro).unwrap();
        let hair = knob("graphics.hairQuality").unwrap();
        assert_eq!(t.verified(hair).unwrap().offset, Some(0x5C));
        assert_eq!(t.verified(hair).unwrap().apply_va, Some(0x03F73560));
        assert_eq!(t.base_value(hair), 0.0);
        // An out-of-range recovered console default is ignored in favour of the reference value.
        let particle = knob("graphics.particleQuality").unwrap();
        assert_eq!(t.base_value(particle), 0.0);
        assert!(t.verified(knob("graphics.textureQuality").unwrap()).is_none()); // inferred
        assert!(t.site("settings_vtable").is_some() && t.site("settings_apply_master").is_none());
        assert_eq!(t.pro.get("advancedGraphics.bvhQuality"), Some(&2.0));
        assert_eq!(t.pro.len(), 1);
        assert!(Ps5Table::parse("knob\tnope\n", sites, pro).is_err());
        let dup = format!("{knobs}graphics.hairQuality\t0x5C\tenum32\t0\t\t\t\tverified\tx\n");
        assert!(Ps5Table::parse(&dup, sites, pro).is_err());
    }

    #[test]
    fn initial_values_are_written_at_the_verified_offsets_only() {
        let ps5 = synthetic_table();
        let mut s = QualitySettings::default();
        s.set_profile(Profile::Ultra);
        let p = plan(&s, &ps5, all_caps());
        assert!(!p.writes.is_empty());
        let mut object = Buffer(vec![0xAA; 0x20 + 4 * KNOBS.len() + 8]);
        let n = write_initial(&mut object, &p).unwrap();
        assert_eq!(n as usize, p.writes.len());
        for w in &p.writes {
            let mut got = [0u8; 4];
            object.read(w.offset, &mut got[..usize::from(w.size)]);
            assert_eq!(&got[..usize::from(w.size)], &w.bytes[..usize::from(w.size)], "{}", w.key);
            assert_eq!(knob(w.key).unwrap().decode(&got) as f32, w.value as f32, "{}", w.key);
        }
        // Bytes outside admitted members are untouched (bool members write one byte).
        let touched: std::collections::HashSet<usize> =
            p.writes.iter().flat_map(|w| (w.offset as usize)..(w.offset as usize + usize::from(w.size))).collect();
        for (i, b) in object.0.iter().enumerate() {
            if !touched.contains(&i) {
                assert_eq!(*b, 0xAA, "stray write at {i:#x}");
            }
        }
        // A write outside the object fails closed with nothing written.
        let mut small = Buffer(vec![0xAA; 0x24]);
        assert!(write_initial(&mut small, &p).is_err());
        assert!(small.0.iter().all(|b| *b == 0xAA));
    }

    #[test]
    fn live_drain_is_engine_thread_only() {
        struct Apply(u32);
        impl MasterApply for Apply {
            fn apply(&mut self, first: bool) -> Result<(), String> {
                assert!(!first);
                self.0 += 1;
                Ok(())
            }
        }
        let mut s = QualitySettings::default();
        s.set_profile(Profile::Ultra);
        let p = plan(&s, &with_master(synthetic_table()), all_caps());
        let live = p.live().count();
        assert!(live > 0);
        *ENGINE_THREAD.lock().unwrap() = Some(std::thread::current().id());
        publish_live(&p);
        let mut small = Buffer(vec![0; 1]);
        let mut not_applied = Apply(0);
        assert!(drain_live(&mut small, &mut not_applied).is_err());
        assert_eq!(not_applied.0, 0);
        assert_eq!(small.0, vec![0]);
        let len = 0x20 + 4 * KNOBS.len() + 8;
        // Another thread must not drain and must not consume the queue.
        let other = std::thread::spawn(move || {
            let (mut b, mut a) = (Buffer(vec![0; len]), Apply(0));
            (drain_live(&mut b, &mut a).unwrap(), a.0)
        })
        .join()
        .unwrap();
        assert_eq!(other, (0, 0));
        let (mut object, mut apply) = (Buffer(vec![0; len]), Apply(0));
        assert_eq!(drain_live(&mut object, &mut apply).unwrap() as usize, live);
        assert_eq!(apply.0, 1);
        assert_eq!(drain_live(&mut object, &mut apply).unwrap(), 0); // queue consumed
        assert_eq!(apply.0, 1);
    }

    /// Windows fixture driven by test_ps5_quality_knobs.py: `SKYLINEVICE_FIXTURE_APPDATA` is the
    /// APPDATA the harness set; the file it seeded (out-of-range, unknown and valid entries) is read
    /// through the real default path, clamped, edited and written back for the harness to verify.
    #[test]
    fn windows_default_path_fixture() {
        let Some(appdata) = std::env::var_os("SKYLINEVICE_FIXTURE_APPDATA").map(PathBuf::from) else { return };
        assert_eq!(std::env::var_os("SKYLINEVICE_CONFIG_DIR"), None, "fixture exercises the APPDATA default");
        let path = settings_path().expect("config dir");
        assert_eq!(path, appdata.join("SkylineVice").join(SETTINGS_FILE));
        let seeded = QualitySettings::load(&path);
        assert_eq!(seeded.profile, Profile::Custom, "seed file not read");
        for (key, value) in &seeded.custom {
            let k = knob(key).unwrap();
            assert!(*value >= k.min && *value <= k.max, "{key} {value} outside {}..{}", k.min, k.max);
        }
        let mut s = seeded.clone();
        s.edit(knob("advancedGraphics.bvhQuality").unwrap(), 99.0, &synthetic_table());
        s.save(&path).unwrap();
        assert_eq!(QualitySettings::load(&path), s);
        // The title-facing default (profile file missing/console) is untouched by a Custom file only
        // when the profile says so: console profile writes nothing even with custom values present.
        let mut console = s.clone();
        console.set_profile(Profile::Console(Tier::Base));
        assert!(plan(&console, &synthetic_table(), all_caps()).writes.is_empty());
    }

    #[derive(Default)]
    struct Mock {
        /// key, value, range, divisor, step, toggle, restart
        options: Vec<(String, i32, (i32, i32), u32, i32, bool, bool)>,
        changes: Vec<(usize, i32)>,
    }

    impl OverlayStore for Mock {
        fn register_toggle(&mut self, key: &str, _l: &str, _d: &str, default: bool, restart: bool) -> usize {
            self.options.push((key.into(), i32::from(default), (0, 1), 1, 1, true, restart));
            self.options.len() - 1
        }

        fn register_number(
            &mut self,
            key: &str,
            _l: &str,
            _d: &str,
            range: (i32, i32),
            step: i32,
            divisor: u32,
            default: i32,
            restart: bool,
        ) -> usize {
            self.options.push((key.into(), default.clamp(range.0, range.1), range, divisor, step, false, restart));
            self.options.len() - 1
        }

        fn value(&self, index: usize) -> i32 {
            self.options[index].1
        }

        fn set_value(&mut self, index: usize, value: i32) {
            let o = &mut self.options[index];
            o.1 = value.clamp(o.2.0, o.2.1);
        }

        fn take_changes(&mut self) -> Vec<(usize, i32)> {
            std::mem::take(&mut self.changes)
        }
    }

    #[test]
    fn overlay_model_registers_ranges_and_persists_edits() {
        let dir = scratch("overlay");
        let path = dir.join(SETTINGS_FILE);
        let mut store = Mock::default();
        let mut model = QualityModel::register(&mut store, Some(path.clone()), Capabilities::default());
        assert_eq!(store.options.len(), KNOBS.len() + 1);
        let keys: std::collections::HashSet<_> = store.options.iter().map(|o| o.0.clone()).collect();
        assert_eq!(keys.len(), store.options.len(), "overlay keys must be unique");
        for o in &store.options {
            assert!(o.0.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'_'), "{}", o.0);
            assert!(o.1 >= o.2.0 && o.1 <= o.2.1);
        }
        assert_eq!(store.value(0), 0); // Console Base
        store.changes.push((0, Profile::Ultra.index()));
        assert!(model.poll(&mut store).is_some());
        assert_eq!(model.settings.profile, Profile::Ultra);
        // The panel shows the Ultra values.
        let bvh = KNOBS.iter().position(|k| k.key == "advancedGraphics.bvhQuality").unwrap();
        assert_eq!(store.value(bvh + 1), 3);
        // Editing one knob forks to Custom and persists.
        let sharp = KNOBS.iter().position(|k| k.key == "advancedGraphics.fsrSharpen").unwrap();
        assert_eq!(overlay_scale(&KNOBS[sharp]), (100, 5));
        store.changes.push((sharp + 1, 150));
        model.poll(&mut store);
        assert_eq!(model.settings.profile, Profile::Custom);
        assert_eq!(store.value(0), Profile::Custom.index());
        assert_eq!(QualitySettings::load(&path), model.settings);
        assert!((model.settings.custom["advancedGraphics.fsrSharpen"] - 1.5).abs() < 1e-9);
        let _ = std::fs::remove_dir_all(dir);
    }
}
