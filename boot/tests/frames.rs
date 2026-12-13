use melkor_boot::{Descriptor, Error, Frames, HIGH, Kind::*, LOW, PAGE};

#[test]
fn allocation_matches_bitmap_until_exhaustion() {
    for available in 0u32..64 {
        for busy in 0u32..64 {
            let mut input = Vec::new();
            for page in [3, 0, 4, 1, 5, 2] {
                let start = LOW + page * PAGE;
                if busy & (1 << page) != 0 {
                    let kind = [
                        LoaderData,
                        LoaderCode,
                        BootServicesData,
                        BootServicesCode,
                        Reserved,
                        Reserved,
                    ][page as usize];
                    input.push(Descriptor {
                        start,
                        pages: 1,
                        kind,
                    });
                }
                if available & (1 << page) != 0 {
                    input.push(Descriptor {
                        start,
                        pages: 1,
                        kind: Conventional,
                    });
                }
            }
            let mut pool = Frames::<3>::new(input.iter().copied()).unwrap();
            let mut expected = available & !busy;
            while expected != 0 {
                assert_eq!(pool.remaining(), u64::from(expected.count_ones()));
                let top = 31 - expected.leading_zeros();
                assert_eq!(pool.allocate(), Some(LOW + u64::from(top) * PAGE));
                expected &= !(1 << top);
            }
            assert_eq!(pool.remaining(), 0);
            assert_eq!(pool.allocate(), None);
            assert_eq!(pool.allocate(), None);
        }
    }
}

#[test]
fn exclusions_and_bounds() {
    let input = [
        Descriptor {
            start: LOW,
            pages: 1,
            kind: LoaderData,
        },
        Descriptor {
            start: LOW - PAGE,
            pages: 4,
            kind: Conventional,
        },
        Descriptor {
            start: HIGH - PAGE,
            pages: 2,
            kind: Conventional,
        },
        Descriptor {
            start: LOW + PAGE,
            pages: 1,
            kind: Reserved,
        },
    ];
    let mut pool = Frames::<2>::new(input.into_iter()).unwrap();
    assert_eq!(pool.allocate(), Some(HIGH - PAGE));
    assert_eq!(pool.allocate(), Some(LOW + 2 * PAGE));
    assert_eq!(pool.allocate(), None);
    assert!(matches!(
        Frames::<1>::new(input.into_iter()),
        Err(Error::Capacity)
    ));
}
