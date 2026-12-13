//! O inventário estilo Haiku inclui memória viva. Para alocar, a política
//! inicial só admite páginas convencionais sem nenhum descritor conflitante.
use crate::{Descriptor, Error, Kind, PAGE, Regions};

#[repr(C)]
pub struct Frames<const N: usize> {
    free: Regions<N>,
}

impl<const N: usize> Frames<N> {
    /// Reservas explícitas (incluindo o framebuffer) entram como Reserved.
    pub fn new(input: impl Iterator<Item = Descriptor> + Clone) -> Result<Self, Error> {
        let mut free = Regions::default();
        for d in input.clone().filter(|d| d.kind == Kind::Conventional) {
            if let Some(span) = d.clipped()? {
                free.insert(span)?;
            }
        }
        for d in input.filter(|d| d.kind != Kind::Conventional) {
            if let Some(span) = d.clipped()? {
                free.remove(span)?;
            }
        }
        Ok(Self { free })
    }

    pub fn remaining(&self) -> u64 {
        self.free.bytes() / PAGE
    }

    /// Alocador inicial monotônico. Não há devolução de páginas nesta fase.
    pub fn allocate(&mut self) -> Option<u64> {
        self.free.pop_page()
    }
}
