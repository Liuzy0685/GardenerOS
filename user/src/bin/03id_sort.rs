#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

const STUDENT_ID: u32 = 24301128;
const SIZE: usize = 16;

// 使用学号作为种子，生成固定的一组伪随机数。
fn generate_numbers() -> [u32; SIZE] {
    let mut numbers = [0u32; SIZE];
    let mut seed = STUDENT_ID;

    for i in 0..SIZE {
        seed = seed
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        numbers[i] = seed % 1000;
    }

    numbers
}

// 插入排序：将当前元素插入前面已经排好序的部分。
fn insertion_sort(numbers: &mut [u32; SIZE]) {
    for i in 1..SIZE {
        let value = numbers[i];
        let mut j = i;

        while j > 0 && numbers[j - 1] > value {
            numbers[j] = numbers[j - 1];
            j -= 1;
        }

        numbers[j] = value;
    }
}

#[no_mangle]
fn main() -> i32 {
    println!("Student: ZiYi Liu(24301128)");
    println!("Test: student ID driven insertion sort");

    let mut numbers = generate_numbers();
    let sum_before: u32 = numbers.iter().copied().sum();

    println!("Seed: {}", STUDENT_ID);
    println!("Before: {:?}", numbers);

    insertion_sort(&mut numbers);

    println!("After:  {:?}", numbers);

    let mut ordered = true;
    for i in 1..SIZE {
        if numbers[i - 1] > numbers[i] {
            ordered = false;
            break;
        }
    }

    let sum_after: u32 = numbers.iter().copied().sum();
    let sum_preserved = sum_before == sum_after;

    println!("Sum before: {}", sum_before);
    println!("Sum after: {}", sum_after);
    println!("Ordered: {}", ordered);
    println!("Sum preserved: {}", sum_preserved);

    if ordered && sum_preserved {
        println!("Test ID sort OK!");
        0
    } else {
        println!("Test ID sort FAILED!");
        -1
    }
}
