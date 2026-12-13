//! Mesmo fluxo de operações alinhadas nas duas implementações.
use melkor_boot::{Descriptor, Kind, LOW, PAGE, physical_memory};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
#[ignore = "executar via tools/compare.py com o clone do Haiku"]
fn compare_with_haiku() {
    let mut input = Vec::new();
    let mut expected = Vec::new();
    for mask in 1..256 {
        for cut in 0..=8 {
            for pages in 1..=4 {
                let mut entries = Vec::new();
                for page in [5, 2, 0, 7, 1, 4, 6, 3] {
                    if mask & (1 << page) != 0 {
                        let start = LOW + page * PAGE;
                        entries.push(Descriptor {
                            kind: Kind::Conventional,
                            start,
                            pages: 1,
                        });
                        writeln!(input, "0 {start} {PAGE}").unwrap();
                    }
                }
                let start = LOW + cut * PAGE;
                entries.push(Descriptor {
                    kind: Kind::Reserved,
                    start,
                    pages,
                });
                writeln!(input, "1 {start} {}\n2 0 0", pages * PAGE).unwrap();
                match physical_memory::<32>(entries.into_iter()) {
                    Ok(map) => {
                        write!(expected, "{}", map.bytes()).unwrap();
                        for p in map.as_slice() {
                            write!(expected, " {} {}", p.start, p.end - p.start).unwrap();
                        }
                        writeln!(expected).unwrap();
                    }
                    Err(melkor_boot::Error::NoRam) => writeln!(expected, "0").unwrap(),
                    Err(error) => panic!("{error:?}"),
                }
            }
        }
    }
    let mut child = Command::new(std::env::var_os("HAIKU_RANGES").unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(&input).unwrap());
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(output.status.success());
    let cpp = String::from_utf8(output.stdout).unwrap();
    let rust = String::from_utf8(expected).unwrap();
    assert_eq!(cpp.lines().count(), rust.lines().count());
    for (i, (a, b)) in cpp.lines().zip(rust.lines()).enumerate() {
        assert_eq!(a, b, "Haiku x MelkorOS, caso {i}");
    }
}
