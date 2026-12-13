//! ABI interna do carregador e do kernel x86-64, compilados juntos.
use crate::{Frames, PAGE};

pub const MAGIC: u64 = 0x4d454c4b4f520002;
pub const BASE: u64 = 0xffff_ffff_8000_0000;
pub const INFO: u64 = BASE + 0x0100_0000;
pub const STACK: u64 = BASE + 0x0200_0000;
pub const STACK_PAGES: u64 = 16;
pub const STACK_TOP: u64 = STACK + STACK_PAGES * PAGE;
// Uma página ausente antes de cada pilha e depois da última.
pub const IST_COUNT: usize = 4;
pub const IST_PAGES: u64 = 8;
pub const IST_BYTES: u64 = IST_PAGES * PAGE;

pub const fn ist_top(index: usize) -> u64 {
    assert!(index >= 1 && index <= IST_COUNT);
    STACK_TOP + index as u64 * (IST_BYTES + PAGE)
}

pub const ROOT: u64 = BASE + 0x0300_0000;
pub const WINDOW: u64 = BASE + 0x0400_0000;
pub const WINDOW_PT: u64 = WINDOW + PAGE;
pub const VIDEO: u64 = BASE + 0x0800_0000;
pub const TABLE_PAGES: usize = 64;
pub const INFO_PAGES: u64 = (size_of::<BootInfo>() as u64).div_ceil(PAGE);

#[repr(C)]
pub struct BootInfo {
    pub magic: u64,
    pub root: u64,
    pub ram_bytes: u64,
    pub regions: u64,
    pub video: Video,
    pub frames: Frames<256>,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Video {
    pub physical: u64,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub rgb: u32,
}

impl Video {
    pub fn span(self, bytes: u64) -> Option<(u64, u64)> {
        let size = u64::from(self.stride)
            .checked_mul(self.height.into())?
            .checked_mul(4)?;
        let base = self.physical & !(PAGE - 1);
        let pages = size.checked_add(self.physical - base)?.div_ceil(PAGE);
        (self.width >= 640
            && self.height >= 400
            && self.width <= self.stride
            && base > 0
            && self.physical.is_multiple_of(4)
            && size <= bytes
            && pages <= 16384
            && base.checked_add(pages * PAGE)? <= (1 << 52))
            .then_some((base, pages))
    }
}

/// Cabeçalho produzido por kernel/link.ld. Todos os limites são deslocamentos.
#[derive(Clone, Copy, Debug)]
pub struct Image {
    pub entry: u64,
    pub ro: u64,
    pub data: u64,
    pub size: u64,
}

impl Image {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let word = |i: usize| Some(u64::from_le_bytes(bytes.get(i..i + 8)?.try_into().ok()?));
        let image = Self {
            entry: word(8)?,
            ro: word(16)?,
            data: word(24)?,
            size: word(32)?,
        };
        (word(0)? == MAGIC
            && image.size == bytes.len() as u64
            && image.size <= INFO - BASE
            && [image.ro, image.data, image.size]
                .iter()
                .all(|n| n.is_multiple_of(PAGE))
            && image.ro <= image.data
            && image.data <= image.size
            && (BASE + PAGE..BASE + image.ro).contains(&image.entry))
        .then_some(image)
    }

    pub fn pool_pages(self) -> u64 {
        self.size / PAGE
            + STACK_PAGES
            + IST_COUNT as u64 * IST_PAGES
            + INFO_PAGES
            + TABLE_PAGES as u64
    }
}
