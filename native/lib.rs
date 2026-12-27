#![allow(non_snake_case)]
mod bridge;
mod candidates;
mod compat;
mod edit;
pub mod engine;
#[cfg(test)]
mod host_test;
mod langbar;
pub mod lexicon;
mod panel;
mod service;
mod setup;
pub use setup::{DllCanUnloadNow, DllGetClassObject, CLSID, PROFILE};
#[no_mangle]
pub extern "system" fn FlowVersion() -> u32 {
    1
}
