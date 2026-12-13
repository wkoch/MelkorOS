use crate::Error;

/// Intervalo em bytes [start, end), sempre alinhado a páginas.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Region {
    pub start: u64,
    pub end: u64,
}

/// União ordenada e sem adjacências. Somente o prefixo ativo é observável.
#[repr(C)]
#[derive(Debug)]
pub struct Regions<const N: usize> {
    entries: [Region; N],
    len: usize,
}

impl<const N: usize> Default for Regions<N> {
    fn default() -> Self {
        Self {
            entries: [Region::default(); N],
            len: 0,
        }
    }
}

impl<const N: usize> Regions<N> {
    pub fn as_slice(&self) -> &[Region] {
        &self.entries[..self.len]
    }

    pub fn bytes(&self) -> u64 {
        self.as_slice().iter().map(|r| r.end - r.start).sum()
    }

    // Uma única movimentação da cauda, inclusive quando uma inserção
    // conecta várias regiões. Capacidade verificada antes da mutação.
    fn replace(&mut self, first: usize, after: usize, with: &[Region]) -> Result<(), Error> {
        let len = self.len - (after - first) + with.len();
        if len > N {
            return Err(Error::Capacity);
        }
        let tail = first + with.len();
        if tail != after {
            self.entries.copy_within(after..self.len, tail);
        }
        self.entries[first..tail].copy_from_slice(with);
        self.len = len;
        Ok(())
    }

    pub(super) fn insert(&mut self, mut r: Region) -> Result<(), Error> {
        // Mapas já crescentes só precisam consultar o último intervalo.
        if let Some(last) = self.entries[..self.len].last_mut()
            && r.start >= last.start
        {
            if r.start <= last.end {
                last.end = last.end.max(r.end);
                return Ok(());
            }
            *self.entries.get_mut(self.len).ok_or(Error::Capacity)? = r;
            self.len += 1;
            return Ok(());
        }
        let rows = self.as_slice();
        let first = rows.partition_point(|p| p.end < r.start);
        let after = rows.partition_point(|p| p.start <= r.end);
        if first < after {
            r.start = r.start.min(rows[first].start);
            r.end = r.end.max(rows[after - 1].end);
        }
        self.replace(first, after, &[r])
    }

    pub(super) fn remove(&mut self, cut: Region) -> Result<(), Error> {
        let rows = self.as_slice();
        let first = rows.partition_point(|p| p.end <= cut.start);
        let after = rows.partition_point(|p| p.start < cut.end);
        if first == after {
            return Ok(());
        }
        let left = Region {
            start: rows[first].start,
            end: cut.start,
        };
        let right = Region {
            start: cut.end,
            end: rows[after - 1].end,
        };
        match (left.start < left.end, right.start < right.end) {
            (true, true) => self.replace(first, after, &[left, right]),
            (true, false) => self.replace(first, after, &[left]),
            (false, true) => self.replace(first, after, &[right]),
            (false, false) => self.replace(first, after, &[]),
        }
    }
}

impl<const N: usize> Regions<N> {
    pub(super) fn pop_page(&mut self) -> Option<u64> {
        let region = self.entries[..self.len].last_mut()?;
        region.end -= crate::PAGE;
        if region.start == region.end {
            self.len -= 1;
        }
        Some(region.end)
    }
}
