use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use user_lib::get_time;

const WORDS: usize = 1024;

#[repr(align(4096))]
struct PageData([usize; WORDS]);

// Two pages of BSS, and a nonzero variable in the data segment.
static mut PAGES: PageData = PageData([0; WORDS]);
static mut VALUE: usize = 7;

#[no_mangle]
fn main() -> i32 {
    let pages = unsafe { addr_of_mut!(PAGES.0).cast::<usize>() };
    let value = addr_of_mut!(VALUE);
    let mut stack_guard = [SEED; 32];

    println!("[{}] BEGIN: pages={:#x}, value={:#x}",
        NAME, pages as usize, value as usize);

    unsafe {
        assert_eq!(read_volatile(value), 7);
        for i in 0..WORDS {
            assert_eq!(read_volatile(pages.add(i)), 0);
            write_volatile(pages.add(i), SEED ^ i);
        }
        write_volatile(value, SEED);
    }
    println!("[{}] ELF data and two-page BSS OK", NAME);

    // No yield(): timer interrupts must preempt these busy waits.
    for round in 1..=4 {
        let deadline = get_time() + 80;
        while get_time() < deadline {
            core::hint::black_box(&mut stack_guard);
        }

        unsafe {
            assert_eq!(read_volatile(value), SEED);
            for i in 0..WORDS {
                assert_eq!(read_volatile(pages.add(i)), SEED ^ i);
            }
        }
        for word in &stack_guard {
            assert_eq!(*word, SEED);
        }
        println!("[{}] round {}: data and stack OK", NAME, round);
    }

    println!("[{}] PASS", NAME);
    0
}
