use super::{
    frame_alloc, FrameTracker, PageTable, PageTableEntry,
    PhysPageNum, PTEFlags, StepByOne,
    VirtAddr, VirtPageNum, VPNRange,PhysAddr,
};

use alloc::vec::Vec;
use crate::config::{
    MEMORY_END, PAGE_SIZE, TRAMPOLINE,
    TRAP_CONTEXT, USER_STACK_SIZE,
};
use alloc::collections::BTreeMap;
use bitflags::bitflags;
use core::arch::asm;
use riscv::register::satp;
use alloc::sync::Arc;
use crate::sync::UPSafeCell;
use lazy_static::lazy_static;

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum MapType {
    Identical,
    Framed,
}

bitflags! {
    pub struct MapPermission: u8 {
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
    }
}

pub struct MapArea {
    vpn_range: VPNRange,
    data_frames: BTreeMap<VirtPageNum, FrameTracker>,
    map_type: MapType,
    map_perm: MapPermission,
}
impl MapArea {
    pub fn new(
        start_va: VirtAddr,
        end_va: VirtAddr,
        map_type: MapType,
        map_perm: MapPermission,
    ) -> Self {
        Self {
            vpn_range: VPNRange::new(
                start_va.floor(),
                end_va.ceil(),
            ),
            data_frames: BTreeMap::new(),
            map_type,
            map_perm,
        }
    }

    pub fn map_one(
        &mut self,
        page_table: &mut PageTable,
        vpn: VirtPageNum,
    ) {
        let ppn: PhysPageNum;

        match self.map_type {
            MapType::Identical => {
                ppn = PhysPageNum(vpn.0);
            }
            MapType::Framed => {
                let frame = frame_alloc().unwrap();
                ppn = frame.ppn;
                self.data_frames.insert(vpn, frame);
            }
        }

        let flags =
            PTEFlags::from_bits(self.map_perm.bits()).unwrap();

        page_table.map(vpn, ppn, flags);
    }

    pub fn unmap_one(
        &mut self,
        page_table: &mut PageTable,
        vpn: VirtPageNum,
    ) {
        page_table.unmap(vpn);

        if self.map_type == MapType::Framed {
            self.data_frames.remove(&vpn);
        }
    }

    pub fn map(&mut self, page_table: &mut PageTable) {
        for vpn in self.vpn_range {
            self.map_one(page_table, vpn);
        }
    }

    pub fn unmap(&mut self, page_table: &mut PageTable) {
        for vpn in self.vpn_range {
            self.unmap_one(page_table, vpn);
        }
    }
}

impl MapArea {
    pub fn copy_data(
        &mut self,
        page_table: &mut PageTable,
        data: &[u8],
    ) {
        assert_eq!(self.map_type, MapType::Framed);

        let mut start = 0;
        let mut current_vpn = self.vpn_range.get_start();

        while start < data.len() {
            assert!(
                current_vpn < self.vpn_range.get_end(),
                "data exceeds map area"
            );

            let end = data.len().min(start + PAGE_SIZE);
            let src = &data[start..end];

            let ppn = page_table
                .translate(current_vpn)
                .unwrap()
                .ppn();

            let dst = &mut ppn.get_bytes_array()[..src.len()];
            dst.copy_from_slice(src);

            start = end;
            current_vpn.step();
        }
    }
}

pub struct MemorySet {
    page_table: PageTable,
    areas: Vec<MapArea>,
}

impl MemorySet {
    pub fn new_bare() -> Self {
        Self {
            page_table: PageTable::new(),
            areas: Vec::new(),
        }
    }

    pub fn token(&self) -> usize {
        self.page_table.token()
    }

    pub fn translate(
        &self,
        vpn: VirtPageNum,
    ) -> Option<PageTableEntry> {
        self.page_table.translate(vpn)
    }

    fn push(
        &mut self,
        mut map_area: MapArea,
        data: Option<&[u8]>,
    ) {
        map_area.map(&mut self.page_table);

        if let Some(data) = data {
            map_area.copy_data(&mut self.page_table, data);
        }

        self.areas.push(map_area);
    }

    pub fn insert_framed_area(
        &mut self,
        start_va: VirtAddr,
        end_va: VirtAddr,
        permission: MapPermission,
    ) {
        self.push(
            MapArea::new(
                start_va,
                end_va,
                MapType::Framed,
                permission,
            ),
            None,
        );
    }
}

extern "C" {
    fn stext();
    fn etext();
    fn srodata();
    fn erodata();
    fn sdata();
    fn edata();
    fn sbss_with_stack();
    fn ebss();
    fn ekernel();
    fn strampoline();
}

impl MemorySet {
    fn map_trampoline(&mut self) {
        self.page_table.map(
            VirtAddr::from(TRAMPOLINE).into(),
            PhysAddr::from(
                strampoline as *const () as usize,
            ).into(),
            PTEFlags::R | PTEFlags::X,
        );
    }

    pub fn activate(&self) {
        let token = self.page_table.token();

        unsafe {
            satp::write(token);
            asm!("sfence.vma");
        }
    }
}

impl MemorySet {
    pub fn new_kernel() -> Self {
        let mut memory_set = Self::new_bare();

        memory_set.map_trampoline();

        println!("mapping .text section");
        memory_set.push(
            MapArea::new(
                (stext as *const () as usize).into(),
                (etext as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R | MapPermission::X,
            ),
            None,
        );

        println!("mapping .rodata section");
        memory_set.push(
            MapArea::new(
                (srodata as *const () as usize).into(),
                (erodata as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R,
            ),
            None,
        );

        println!("mapping .data section");
        memory_set.push(
            MapArea::new(
                (sdata as *const () as usize).into(),
                (edata as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        println!("mapping .bss section");
        memory_set.push(
            MapArea::new(
                (sbss_with_stack as *const () as usize).into(),
                (ebss as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        println!("mapping physical memory");
        memory_set.push(
            MapArea::new(
                (ekernel as *const () as usize).into(),
                MEMORY_END.into(),
                MapType::Identical,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        memory_set
    }
}

impl MemorySet {
    pub fn from_elf(elf_data: &[u8]) -> (Self, usize, usize) {
        let mut memory_set = Self::new_bare();
        memory_set.map_trampoline();

        let elf = xmas_elf::ElfFile::new(elf_data).unwrap();

        assert_eq!(
            elf.header.pt1.magic,
            [0x7f, 0x45, 0x4c, 0x46],
            "invalid elf!"
        );

        let mut max_end_vpn = VirtPageNum(0);

        for i in 0..elf.header.pt2.ph_count() {
            let ph = elf.program_header(i).unwrap();

            if ph.get_type().unwrap()
                != xmas_elf::program::Type::Load
            {
                continue;
            }

            if ph.mem_size() == 0 {
                continue;
            }

            let start_va =
                VirtAddr::from(ph.virtual_addr() as usize);

            let end_va = VirtAddr::from(
                (ph.virtual_addr() + ph.mem_size()) as usize,
            );

            // 当前 copy_data 要求段的起始虚拟地址按页对齐。
            assert!(
                start_va.aligned(),
                "ELF load segment must be page-aligned"
            );

            assert!(
                ph.file_size() <= ph.mem_size(),
                "invalid ELF segment size"
            );

            let mut permission = MapPermission::U;
            let flags = ph.flags();

            if flags.is_read() {
                permission |= MapPermission::R;
            }
            if flags.is_write() {
                permission |= MapPermission::W;
            }
            if flags.is_execute() {
                permission |= MapPermission::X;
            }

            let area = MapArea::new(
                start_va,
                end_va,
                MapType::Framed,
                permission,
            );

            max_end_vpn =
                max_end_vpn.max(area.vpn_range.get_end());

            let data_start = ph.offset() as usize;
            let data_end =
                (ph.offset() + ph.file_size()) as usize;

            memory_set.push(
                area,
                Some(&elf.input[data_start..data_end]),
            );
        }

        // 应用段之后留一页不映射，作为用户栈保护页。
        let max_end_va: VirtAddr = max_end_vpn.into();
        let user_stack_bottom = max_end_va.0 + PAGE_SIZE;
        let user_stack_top =
            user_stack_bottom + USER_STACK_SIZE;

        memory_set.push(
            MapArea::new(
                user_stack_bottom.into(),
                user_stack_top.into(),
                MapType::Framed,
                MapPermission::R
                    | MapPermission::W
                    | MapPermission::U,
            ),
            None,
        );

        // Trap 上下文由内核访问，不设置 U 位。
        memory_set.push(
            MapArea::new(
                TRAP_CONTEXT.into(),
                TRAMPOLINE.into(),
                MapType::Framed,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        (
            memory_set,
            user_stack_top,
            elf.header.pt2.entry_point() as usize,
        )
    }
}

lazy_static! {
    pub static ref KERNEL_SPACE: Arc<UPSafeCell<MemorySet>> =
        Arc::new(unsafe {
            UPSafeCell::new(MemorySet::new_kernel())
        });
}

pub fn remap_test() {
    let kernel_space = KERNEL_SPACE.exclusive_access();

    let mid_text = VirtAddr::from(
        (stext as *const () as usize
            + etext as *const () as usize)
            / 2,
    );

    let mid_rodata = VirtAddr::from(
        (srodata as *const () as usize
            + erodata as *const () as usize)
            / 2,
    );

    let mid_data = VirtAddr::from(
        (sdata as *const () as usize
            + edata as *const () as usize)
            / 2,
    );

    assert!(
        !kernel_space
            .translate(mid_text.floor())
            .unwrap()
            .writable()
    );

    assert!(
        !kernel_space
            .translate(mid_rodata.floor())
            .unwrap()
            .writable()
    );

    assert!(
        !kernel_space
            .translate(mid_data.floor())
            .unwrap()
            .executable()
    );

    println!("remap_test passed!");
}