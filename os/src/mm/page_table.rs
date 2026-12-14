use bitflags::bitflags;
use super::{
    frame_alloc, FrameTracker, PhysPageNum, VirtPageNum,VirtAddr,
};
use alloc::vec;
use alloc::vec::Vec;
use crate::config::PAGE_SIZE;

bitflags! {
    pub struct PTEFlags: u8 {
        const V = 1 << 0;
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
        const G = 1 << 5;
        const A = 1 << 6;
        const D = 1 << 7;
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct PageTableEntry {
    pub bits: usize,
}

impl PageTableEntry {
    pub fn new(ppn: PhysPageNum, flags: PTEFlags) -> Self {
        Self {
            bits: (ppn.0 << 10) | flags.bits() as usize,
        }
    }

    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn ppn(&self) -> PhysPageNum {
        ((self.bits >> 10) & ((1usize << 44) - 1)).into()
    }

    pub fn flags(&self) -> PTEFlags {
        PTEFlags::from_bits(self.bits as u8).unwrap()
    }

    pub fn is_valid(&self) -> bool {
        self.flags().contains(PTEFlags::V)
    }

    pub fn readable(&self) -> bool {
        self.flags().contains(PTEFlags::R)
    }

    pub fn writable(&self) -> bool {
        self.flags().contains(PTEFlags::W)
    }

    pub fn executable(&self) -> bool {
        self.flags().contains(PTEFlags::X)
    }
}

pub struct PageTable {
    root_ppn: PhysPageNum,
    frames: Vec<FrameTracker>,
}

impl PageTable {
    pub fn new() -> Self {
        let frame = frame_alloc().unwrap();

        Self {
            root_ppn: frame.ppn,
            frames: vec![frame],
        }
    }
}

impl PageTable {
    fn find_pte_create(
        &mut self,
        vpn: VirtPageNum,
    ) -> Option<&mut PageTableEntry> {
        let indexes = vpn.indexes();
        let mut ppn = self.root_ppn;

        for i in 0..3 {
            let pte = &mut ppn.get_pte_array()[indexes[i]];

            if i == 2 {
                return Some(pte);
            }

            if !pte.is_valid() {
                let frame = frame_alloc().unwrap();

                *pte = PageTableEntry::new(
                    frame.ppn,
                    PTEFlags::V,
                );

                self.frames.push(frame);
            }

            ppn = pte.ppn();
        }

        None
    }

    pub fn map(
        &mut self,
        vpn: VirtPageNum,
        ppn: PhysPageNum,
        flags: PTEFlags,
    ) {
        let pte = self.find_pte_create(vpn).unwrap();

        assert!(
            !pte.is_valid(),
            "vpn {:?} is mapped before mapping",
            vpn
        );

        *pte = PageTableEntry::new(
            ppn,
            flags | PTEFlags::V,
        );
    }

    pub fn unmap(&mut self, vpn: VirtPageNum) {
        let pte = self.find_pte_create(vpn).unwrap();

        assert!(
            pte.is_valid(),
            "vpn {:?} is invalid before unmapping",
            vpn
        );

        *pte = PageTableEntry::empty();
    }
}

impl PageTable {
    pub fn from_token(satp: usize) -> Self {
        Self {
            root_ppn: PhysPageNum::from(
                satp & ((1usize << 44) - 1),
            ),
            frames: Vec::new(),
        }
    }

    fn find_pte(
        &self,
        vpn: VirtPageNum,
    ) -> Option<&PageTableEntry> {
        let indexes = vpn.indexes();
        let mut ppn = self.root_ppn;

        for i in 0..3 {
            let pte = &ppn.get_pte_array()[indexes[i]];

            if !pte.is_valid() {
                return None;
            }

            if i == 2 {
                return Some(pte);
            }

            ppn = pte.ppn();
        }

        None
    }

    pub fn translate(
        &self,
        vpn: VirtPageNum,
    ) -> Option<PageTableEntry> {
        self.find_pte(vpn).copied()
    }

    pub fn token(&self) -> usize {
        (8usize << 60) | self.root_ppn.0
    }
}

pub fn translated_byte_buffer(
    token: usize,
    ptr: *const u8,
    len: usize,
) -> Vec<&'static mut [u8]> {
    let page_table = PageTable::from_token(token);
    let mut start = ptr as usize;
    let end = start.checked_add(len)
        .expect("user buffer address overflow");

    let mut buffers = Vec::new();

    while start < end {
        let start_va = VirtAddr::from(start);
        let offset = start_va.page_offset();

        let ppn = page_table
            .translate(start_va.floor())
            .unwrap()
            .ppn();

        let count = (PAGE_SIZE - offset).min(end - start);

        buffers.push(
            &mut ppn.get_bytes_array()[offset..offset + count],
        );

        start += count;
    }

    buffers
}