mod address;
mod frame_allocator;
mod heap_allocator;
mod page_table;
mod memory_set;

pub use address::{
    PhysAddr, PhysPageNum, VirtAddr, VirtPageNum,
};
use address::{StepByOne, VPNRange};

pub use frame_allocator::{frame_alloc, FrameTracker};
pub use page_table::{
    PageTable, PageTableEntry, translated_byte_buffer,
};
use page_table::PTEFlags;

pub fn init() {
    heap_allocator::init_heap();
    heap_allocator::heap_test();

    frame_allocator::init_frame_allocator();
    frame_allocator::frame_allocator_test();

    KERNEL_SPACE.exclusive_access().activate();
}
pub use memory_set::{
    MapPermission, MemorySet, KERNEL_SPACE, remap_test,
};