#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

const NAME: &str = "memory A";
const SEED: usize = 0x1111;

include!("../memory_check.rs");
