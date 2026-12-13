use melkor_boot::{PAGE, handoff::*, paging::*};

fn layout() -> Layout {
    Layout {
        image: Image {
            entry: BASE + PAGE,
            ro: 3 * PAGE,
            data: 4 * PAGE,
            size: 5 * PAGE,
        },
        pool: 0x400000,
        trampoline: 0x300080,
        video: Video {
            physical: 0x1_0000_0004,
            width: 1920,
            height: 1080,
            stride: 2048,
            rgb: 0,
        },
    }
}

// Caminhada independente da implementação. Confere privilégios e tradução.
fn walk(tables: &[Table], root: u64, va: u64) -> Option<(u64, u64)> {
    let mut phys = root;
    for shift in [39, 30, 21, 12] {
        let table = &tables[((phys - root) / PAGE) as usize];
        let entry = table[((va >> shift) & 511u64) as usize];
        if entry == 0 {
            return None;
        }
        phys = entry & 0x000f_ffff_ffff_f000;
        let flags = entry ^ phys;
        if shift == 12 {
            return Some((phys, flags));
        }
        assert_eq!(flags, 3);
    }
    unreachable!()
}

#[test]
fn permissions_guard_pages_and_scratch_window() {
    let l = layout();
    let mut tables = vec![[u64::MAX; 512]; TABLE_PAGES];
    l.build(&mut tables).unwrap();
    let at = |va| walk(&tables, l.root(), va);
    let nx = 1 << 63;
    assert_eq!(at(0), None);
    assert_eq!(at(l.trampoline), Some((0x300000, 1)));
    assert_eq!(at(l.pool), None);
    assert_eq!(at(BASE), Some((l.pool, nx | 1)));
    assert_eq!(at(BASE + PAGE), Some((l.pool + PAGE, 1)));
    assert_eq!(at(BASE + 3 * PAGE), Some((l.pool + 3 * PAGE, nx | 1)));
    assert_eq!(at(BASE + 4 * PAGE), Some((l.pool + 4 * PAGE, nx | 3)));
    assert_eq!(at(BASE + 5 * PAGE), None);
    assert_eq!(at(STACK - PAGE), None);
    let first_ist = l.pool + l.image.size + STACK_PAGES * PAGE;
    assert_eq!(at(STACK_TOP - 1), Some((first_ist - PAGE, nx | 3)));
    let mut phys = first_ist;
    let mut guard = STACK_TOP;
    for index in 1..=4 {
        assert_eq!(at(guard), None);
        for _ in 0..8 {
            guard += PAGE;
            assert_eq!(at(guard), Some((phys, nx | 3)));
            phys += PAGE;
        }
        guard += PAGE;
        assert_eq!(ist_top(index), guard);
        assert_eq!(at(guard), None);
    }
    assert_eq!(phys, l.info());
    assert_eq!(
        l.root() + TABLE_PAGES as u64 * PAGE,
        l.pool + l.image.pool_pages() * PAGE
    );
    assert_eq!(at(STACK_TOP), None);
    assert_eq!(at(INFO), Some((l.info(), nx | 3)));
    assert_eq!(at(ROOT), Some((l.root(), nx | 3)));
    assert_eq!(at(WINDOW), None);
    let (pt, flags) = at(WINDOW_PT).unwrap();
    assert_eq!(flags, nx | 3);
    tables[((pt - l.root()) / PAGE) as usize][0] = 0x200000 | RW;
    assert_eq!(walk(&tables, l.root(), WINDOW), Some((0x200000, nx | 3)));
    let (fb, pages) = l.video.span(u64::MAX).unwrap();
    assert_eq!(pages, 2161);
    for i in 0..pages {
        assert_eq!(
            walk(&tables, l.root(), VIDEO + i * PAGE),
            Some((fb + i * PAGE, nx | 0x1b))
        );
    }
    assert_eq!(walk(&tables, l.root(), VIDEO + pages * PAGE), None);
}

#[test]
fn rejects_invalid_spans_and_overlapping_memory() {
    let mut l = layout();
    let mut tables = vec![[0; 512]; TABLE_PAGES];
    assert_eq!(l.build(&mut tables[..1]), Err(MapError::Bounds));
    assert_eq!(l.video.span(100), None);
    l.video.physical = u64::MAX - 3;
    assert_eq!(l.build(&mut tables), Err(MapError::Bounds));
    l.video.physical = l.root();
    assert_eq!(l.build(&mut tables), Err(MapError::Collision));
    l.video = layout().video;
    l.trampoline = l.pool;
    assert_eq!(l.build(&mut tables), Err(MapError::Collision));
    l.pool = u64::MAX;
    assert_eq!(l.build(&mut tables), Err(MapError::Bounds));
}

#[test]
fn kernel_header_rejects_invalid_entry_alignment_and_truncation() {
    let mut image = vec![0; (5 * PAGE) as usize];
    for (i, n) in [MAGIC, BASE + PAGE, 3 * PAGE, 4 * PAGE, 5 * PAGE]
        .iter()
        .enumerate()
    {
        image[i * 8..i * 8 + 8].copy_from_slice(&n.to_le_bytes());
    }
    assert!(Image::parse(&image).is_some());
    for len in [0, 8, 39, 40, image.len() - 1] {
        assert!(Image::parse(&image[..len]).is_none());
    }
    for (offset, n) in [
        (0, 0),
        (8, BASE),
        (8, BASE + 3 * PAGE),
        (16, u64::MAX),
        (16, 3 * PAGE + 1),
        (24, 2 * PAGE),
        (24, 6 * PAGE),
        (32, 0),
    ] {
        let mut corrupt = image.clone();
        corrupt[offset..offset + 8].copy_from_slice(&n.to_le_bytes());
        assert!(Image::parse(&corrupt).is_none());
    }
}
