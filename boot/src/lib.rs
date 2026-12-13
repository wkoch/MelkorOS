#![no_std]
#![forbid(unsafe_code)]

//! Inventário físico x86-64 do boot. RAM inclui o carregador e a pilha em uso.
//! Nunca entregue este mapa diretamente a um alocador.

mod frames;
pub use frames::Frames;
mod ranges;
pub use ranges::{Region, Regions};

pub const PAGE: u64 = 4096;
pub const LOW: u64 = 1 << 20;
pub const HIGH: u64 = 512 << 30;

#[derive(Clone, Copy, Debug)]
pub struct Descriptor {
    pub start: u64,
    pub pages: u64,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    LoaderCode,
    LoaderData,
    BootServicesCode,
    BootServicesData,
    Conventional,
    Reserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Misaligned,
    Overflow,
    Capacity,
    NoRam,
}

impl Descriptor {
    fn clipped(self) -> Result<Option<Region>, Error> {
        if !self.start.is_multiple_of(PAGE) {
            return Err(Error::Misaligned);
        }
        let bytes = self.pages.checked_mul(PAGE).ok_or(Error::Overflow)?;
        let end = self
            .start
            .checked_add(bytes)
            .ok_or(Error::Overflow)?
            .min(HIGH);
        let start = self.start.max(LOW);
        Ok((start < end).then_some(Region { start, end }))
    }
}

/// Equivalente à construção de physical_memory_range em arch_mmu_post_efi_setup.
/// N limita também o número de regiões intermediárias. A entrada deve permitir
/// duas travessias idênticas, mesmo quando as reservas vierem antes da RAM.
pub fn physical_memory<const N: usize>(
    descriptors: impl Iterator<Item = Descriptor> + Clone,
) -> Result<Regions<N>, Error> {
    let mut ram = Regions::default();
    for d in descriptors.clone().filter(|d| d.kind != Kind::Reserved) {
        if let Some(region) = d.clipped()? {
            ram.insert(region)?;
        }
    }
    for d in descriptors.filter(|d| d.kind == Kind::Reserved) {
        if let Some(region) = d.clipped()? {
            ram.remove(region)?;
        }
    }
    if ram.as_slice().is_empty() {
        return Err(Error::NoRam);
    }
    Ok(ram)
}

pub mod handoff;
pub mod paging;
