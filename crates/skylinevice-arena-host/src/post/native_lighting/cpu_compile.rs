//! Compile/CPU fixture root only. No host registrar/installer side effects.
//! Integrator imports contracts/interface.rs once as interface beside
//! these modules; do not install this fixture root in the host DLL.
#![allow(dead_code)]
#[path = "contracts/interface.rs"]
pub mod interface;
pub mod light_numeric;
pub mod light_resources;
pub mod worklists;
