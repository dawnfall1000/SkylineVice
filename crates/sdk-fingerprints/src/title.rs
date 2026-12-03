use crate::image::{Image, MODULE};
use anyhow::{Context, Result, ensure};
use iced_x86::{Decoder, DecoderOptions, FlowControl};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Link {
    pub iat: u32,
    pub calls: Vec<(u32, u32, u32)>, // enclosing unwind entry, call, thunk
}

fn target(next: u32, disp: &[u8]) -> u32 {
    next.wrapping_add_signed(i32::from_le_bytes(disp.try_into().unwrap()))
}

pub fn links(image: &Image) -> Result<BTreeMap<String, Link>> {
    let mut links = BTreeMap::new();
    let mut iats = BTreeMap::new();
    for i in image
        .pe
        .imports
        .iter()
        .filter(|i| i.dll.eq_ignore_ascii_case(MODULE))
    {
        let iat = u32::try_from(i.offset)?;
        ensure!(
            links
                .insert(i.name.to_string(), Link { iat, calls: vec![] })
                .is_none(),
            "duplicate named loader import"
        );
        iats.insert(iat, i.name.to_string());
    }
    ensure!(!iats.is_empty(), "EXE does not import {MODULE}");
    let mut thunks = BTreeMap::new();
    for section in image.code_sections() {
        for (pos, w) in image.section_bytes(section)?.windows(6).enumerate() {
            if w.starts_with(&[0xff, 0x25]) {
                let rva = section.virtual_address + pos as u32;
                if let Some(name) = iats.get(&target(rva + 6, &w[2..])) {
                    thunks.insert(rva, name);
                }
            }
        }
    }
    let table = image
        .pe
        .exception_data
        .as_ref()
        .context("missing title exception directory")?;
    for section in image.code_sections() {
        for (pos, w) in image.section_bytes(section)?.windows(5).enumerate() {
            if w[0] != 0xe8 {
                continue;
            }
            let site = section.virtual_address + pos as u32;
            let thunk = target(site + 5, &w[1..]);
            let Some(&name) = thunks.get(&thunk) else {
                continue;
            };
            let Some(f) = table.find_function(site)? else {
                continue;
            };
            if site + 5 > f.end_address {
                continue;
            }
            let code = image.code_at(f.begin_address)?;
            let through_call = code
                .get(..(site + 5 - f.begin_address) as usize)
                .context("out-of-section call")?;
            let mut decoder = Decoder::with_ip(
                64,
                through_call,
                f.begin_address.into(),
                DecoderOptions::NONE,
            );
            while decoder.can_decode() {
                let i = decoder.decode();
                if i.is_invalid() {
                    break;
                }
                if i.ip() == site as u64
                    && i.flow_control() == FlowControl::Call
                    && i.near_branch_target() == u64::from(thunk)
                {
                    links
                        .get_mut(name)
                        .unwrap()
                        .calls
                        .push((f.begin_address, site, thunk));
                }
            }
        }
    }
    Ok(links)
}
