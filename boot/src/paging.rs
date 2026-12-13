//! Constrói tabelas de quatro níveis em memória já reservada pelo carregador.
//! Os endereços físicos são números. Nenhum deles é dereferenciado aqui.
use crate::{PAGE, handoff::*};

const PRESENT: u64 = 1;
const WRITE: u64 = 2;
const NX: u64 = 1 << 63;
const MMIO: u64 = (1 << 3) | (1 << 4);
pub const RW: u64 = PRESENT | WRITE | NX;
const RX: u64 = PRESENT;
const RO: u64 = PRESENT | NX;
pub type Table = [u64; 512];

#[derive(Debug, PartialEq, Eq)]
pub enum MapError {
    Bounds,
    Collision,
    NoTables,
}

struct Builder<'a> {
    base: u64,
    tables: &'a mut [Table],
    next: usize,
}

impl Builder<'_> {
    fn leaf(&mut self, addr: u64) -> Result<usize, MapError> {
        let mut table = 0;
        for shift in [39, 30, 21] {
            let slot = ((addr >> shift) & 511u64) as usize;
            let entry = &mut self.tables[table][slot];
            if *entry == 0 {
                if self.next == TABLE_PAGES {
                    return Err(MapError::NoTables);
                }
                *entry = (self.base + self.next as u64 * PAGE) | PRESENT | WRITE;
                self.next += 1;
            }
            table = ((*entry - self.base) / PAGE) as usize;
        }
        Ok(table)
    }

    fn map(&mut self, va: u64, pa: u64, pages: u64, flags: u64) -> Result<(), MapError> {
        for i in 0..pages {
            let addr = va + i * PAGE;
            let index = self.leaf(addr)?;
            let slot = &mut self.tables[index][((addr >> 12) & 511) as usize];
            if *slot != 0 {
                return Err(MapError::Collision);
            }
            *slot = (pa + i * PAGE) | flags;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub image: Image,
    pub pool: u64,
    pub trampoline: u64,
    pub video: Video,
}

impl Layout {
    pub fn info(&self) -> u64 {
        self.pool + self.image.size + (STACK_PAGES + IST_COUNT as u64 * IST_PAGES) * PAGE
    }

    pub fn root(&self) -> u64 {
        self.info() + INFO_PAGES * PAGE
    }

    pub fn build(&self, tables: &mut [Table]) -> Result<(), MapError> {
        let img = self.image;
        if tables.len() != TABLE_PAGES
            || !self.pool.is_multiple_of(PAGE)
            || self.pool < crate::LOW
            || self.pool >= crate::HIGH
            || self.trampoline < PAGE
            || self.trampoline >= crate::HIGH
            || img.size > INFO - BASE
            || img.ro < PAGE
            || img.ro > img.data
            || img.data > img.size
            || ![img.size, img.ro, img.data]
                .iter()
                .all(|n| n.is_multiple_of(PAGE))
            || self.pool + img.pool_pages() * PAGE > crate::HIGH
        {
            return Err(MapError::Bounds);
        }
        let (fb, pages) = self.video.span(u64::MAX).ok_or(MapError::Bounds)?;
        let code = self.trampoline & !(PAGE - 1);
        let end = self.pool + img.pool_pages() * PAGE;
        if (self.pool < fb + pages * PAGE && fb < end)
            || (self.pool..end).contains(&code)
            || (fb..fb + pages * PAGE).contains(&code)
        {
            return Err(MapError::Collision);
        }
        tables.fill([0; 512]);
        let mut b = Builder {
            base: self.root(),
            tables,
            next: 1,
        };
        // A única identidade baixa contém a instrução logo após mov cr3.
        b.map(code, code, 1, RX)?;
        b.map(BASE, self.pool, 1, RO)?;
        for (start, end, flags) in [
            (PAGE, img.ro, RX),
            (img.ro, img.data, RO),
            (img.data, img.size, RW),
        ] {
            b.map(BASE + start, self.pool + start, (end - start) / PAGE, flags)?;
        }
        b.map(STACK, self.pool + img.size, STACK_PAGES, RW)?;
        for index in 1..=IST_COUNT {
            let phys = self.pool + img.size + STACK_PAGES * PAGE + (index - 1) as u64 * IST_BYTES;
            b.map(ist_top(index) - IST_BYTES, phys, IST_PAGES, RW)?;
        }
        b.map(INFO, self.info(), INFO_PAGES, RW)?;
        b.map(ROOT, self.root(), 1, RW)?;
        // A segunda página da janela expõe sua tabela. A primeira começa ausente.
        let pt = b.leaf(WINDOW)?;
        b.map(WINDOW_PT, self.root() + pt as u64 * PAGE, 1, RW)?;
        b.map(VIDEO, fb, pages, RW | MMIO)?;
        Ok(())
    }
}
