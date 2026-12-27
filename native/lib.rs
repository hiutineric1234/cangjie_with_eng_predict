#![allow(non_snake_case)]
mod bridge;
mod candidates;
mod clipboard;
mod compat;
mod correction;
mod edit;
pub mod engine;
#[cfg(test)]
mod field_test;
#[cfg(test)]
mod host_test;
pub mod hotkeys;
mod key_text;
mod langbar;
pub mod lexicon;
mod mode;
mod panel;
mod service;
mod setup;
pub mod tools;
pub use setup::{DllCanUnloadNow, DllGetClassObject, CLSID, PROFILE};
#[no_mangle]
pub extern "system" fn FlowVersion() -> u32 {
    2
}
