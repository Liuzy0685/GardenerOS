#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

const NAME: &str = "memory B";
const SEED: usize = 0x2222;

include!("../memory_check.rs");
