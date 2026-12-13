use Kind::*;
use melkor_boot::{Descriptor, Error, HIGH, Kind, LOW, PAGE, Region, physical_memory};

fn desc(kind: Kind, start: u64, pages: u64) -> Descriptor {
    Descriptor { kind, start, pages }
}

#[test]
fn all_six_page_maps_match_independent_bitmap() {
    for ram in 0..64 {
        for reserved in 0..64 {
            let mut input = Vec::new();
            for i in [2, 5, 0, 4, 1, 3] {
                let address = LOW + i * PAGE;
                if reserved & (1 << i) != 0 {
                    input.push(desc(Reserved, address, 1));
                }
                if ram & (1 << i) != 0 {
                    input.push(desc(Conventional, address, 1));
                }
            }
            let expected: u32 = ram & !reserved;
            for reverse in [false, true] {
                if reverse {
                    input.reverse();
                }
                let result = physical_memory::<3>(input.iter().copied());
                if expected == 0 {
                    assert_eq!(result.unwrap_err(), Error::NoRam);
                    continue;
                }
                let map = result.unwrap();
                assert_eq!(map.bytes(), expected.count_ones() as u64 * PAGE);
                assert!(map.as_slice().windows(2).all(|p| p[0].end < p[1].start));
                for i in 0..6 {
                    let address = LOW + i * PAGE;
                    let found = map
                        .as_slice()
                        .iter()
                        .any(|p| (p.start..p.end).contains(&address));
                    assert_eq!(found, expected & (1 << i) != 0);
                }
            }
        }
    }
}

#[test]
fn bridge_then_cut_across_multiple_ranges() {
    let input = [
        desc(Reserved, LOW + PAGE, 8),
        desc(LoaderCode, LOW, 2),
        desc(LoaderData, LOW + 4 * PAGE, 2),
        desc(BootServicesCode, LOW + 8 * PAGE, 2),
        desc(BootServicesData, LOW + PAGE, 4),
        desc(Conventional, LOW, 1),
    ];
    let map = physical_memory::<3>(input.into_iter()).unwrap();
    assert_eq!(
        map.as_slice(),
        &[
            Region {
                start: LOW,
                end: LOW + PAGE
            },
            Region {
                start: LOW + 9 * PAGE,
                end: LOW + 10 * PAGE
            },
        ]
    );
}

#[test]
fn clips_both_edges_and_includes_every_haiku_ram_kind() {
    for kind in [
        LoaderCode,
        LoaderData,
        BootServicesCode,
        BootServicesData,
        Conventional,
    ] {
        let input = [
            desc(kind, HIGH - PAGE, 3),
            desc(kind, LOW - PAGE, 2),
            desc(kind, LOW + PAGE, 0),
            desc(kind, 0, 1),
            desc(kind, HIGH, 1),
        ];
        let map = physical_memory::<2>(input.into_iter()).unwrap();
        assert_eq!(
            map.as_slice(),
            &[
                Region {
                    start: LOW,
                    end: LOW + PAGE
                },
                Region {
                    start: HIGH - PAGE,
                    end: HIGH
                }
            ]
        );
    }
}

#[test]
fn bad_descriptors_or_insufficient_storage_never_return_partial_ram() {
    let ram = desc(Conventional, LOW, 3);
    for (d, expected) in [
        (desc(Reserved, LOW + 1, 1), Error::Misaligned),
        (desc(Reserved, LOW, u64::MAX), Error::Overflow),
        (desc(Conventional, u64::MAX - PAGE + 1, 1), Error::Overflow),
        (desc(Reserved, LOW + PAGE, 1), Error::Capacity),
        (desc(Conventional, HIGH - PAGE, 1), Error::Capacity),
        (desc(Reserved, LOW, 3), Error::NoRam),
    ] {
        assert_eq!(
            physical_memory::<1>([ram, d].into_iter()).unwrap_err(),
            expected
        );
    }
    assert_eq!(
        physical_memory::<0>([ram].into_iter()).unwrap_err(),
        Error::Capacity
    );
}
