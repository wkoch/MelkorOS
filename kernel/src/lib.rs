#![no_std]
#![forbid(unsafe_code)]

//! Descritores x86-64 construídos sem acesso privilegiado, também testáveis no host.
use melkor_boot::{
    PAGE,
    handoff::{IST_COUNT, STACK, STACK_TOP, ist_top},
};

pub const CODE: u16 = 1 << 3;
pub const DATA: u16 = 2 << 3;
pub const TASK: u16 = 3 << 3;
pub const VECTORS: usize = 256;
pub const TSS_SIZE: usize = 104;
pub type Gdt = [u64; 5];
pub type Idt = [[u64; 2]; VECTORS];

// A CPU empilha o código destas exceções. Nos demais vetores o stub empilha 0.
pub const ERROR_MASK: u32 =
    (1 << 8) | (0b11111 << 10) | (1 << 17) | (1 << 21) | (1 << 29) | (1 << 30);

pub const fn ist(vector: u8) -> u8 {
    match vector {
        8 => 1,  // #DF, como no Haiku
        2 => 3,  // NMI
        18 => 4, // #MC
        _ => 2,
    }
}

pub fn task_state() -> [u8; TSS_SIZE] {
    let mut bytes = [0; TSS_SIZE];
    bytes[4..12].copy_from_slice(&STACK_TOP.to_le_bytes());
    for i in 1..=IST_COUNT {
        let offset = 36 + 8 * (i - 1);
        bytes[offset..offset + 8].copy_from_slice(&ist_top(i).to_le_bytes());
    }
    // Sem bitmap de permissões de E/S. O primeiro byte ficaria além do limite.
    bytes[102..].copy_from_slice(&(TSS_SIZE as u16).to_le_bytes());
    bytes
}

pub fn gdt(tss: u64) -> Gdt {
    [
        0,
        0x00af_9b00_0000_ffff, // código longo, legível, acessado
        0x00cf_9300_0000_ffff, // dados graváveis, acessado
        (TSS_SIZE - 1) as u64
            | ((tss & 0xff_ffff) << 16)
            | (0x89 << 40)
            | (((tss >> 24) & 0xff) << 56),
        tss >> 32,
    ]
}

pub fn interrupt_gate(vector: u8, handler: u64) -> [u64; 2] {
    let low = (handler & 0xffff) | (u64::from(CODE) << 16)
        | (u64::from(ist(vector)) << 32)
        | (0x8e << 40) // presente, DPL0, interrupt gate de 64 bits
        | ((handler & 0xffff_0000) << 32);
    [low, handler >> 32]
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Fault {
    pub vector: u64,
    pub error: u64,
    pub rip: u64,
    pub cs: u64,
    pub flags: u64,
    pub rsp: u64,
    pub ss: u64,
}

impl Fault {
    pub fn has_error_code(&self) -> bool {
        self.vector < 32 && ERROR_MASK & (1 << self.vector) != 0
    }

    pub fn detail(&self, cr2: u64) -> &'static str {
        match self.vector {
            6 => "A CPU não reconheceu a instrução.",
            8 => "Outra exceção ocorreu durante a entrega da primeira.",
            14 if self.error == 2 && (STACK - PAGE..STACK).contains(&cr2) => {
                "Escrita na página de guarda da pilha do kernel."
            }
            14 if self.error & 8 != 0 => "Bit reservado na tabela de páginas.",
            14 if self.error & 1 != 0 => "Violação de proteção de memória.",
            14 if self.error & 16 != 0 => "Execução em página ausente.",
            14 if self.error & 2 != 0 => "Escrita em página ausente.",
            14 => "Leitura em página ausente.",
            _ => "O kernel interrompeu a execução.",
        }
    }

    pub fn title(&self) -> &'static str {
        match self.vector {
            0 => "#DE   Divisão inválida",
            2 => "NMI   Interrupção não mascarável",
            3 => "#BP   Ponto de parada",
            6 => "#UD   Instrução inválida",
            8 => "#DF   Falha dupla",
            13 => "#GP   Proteção geral",
            14 => "#PF   Falta de página",
            18 => "#MC   Erro de hardware",
            _ => "Exceção não tratada",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;

    #[test]
    #[ignore = "executar via tools/compare_descriptors.py com o clone do Haiku"]
    fn haiku_descriptors() {
        let output = std::process::Command::new(std::env::var_os("HAIKU_DESCRIPTORS").unwrap())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), VECTORS * 40);
        for (i, record) in output.stdout.chunks_exact(40).enumerate() {
            let word = |offset| u64::from_le_bytes(record[offset..offset + 8].try_into().unwrap());
            let segments = gdt(0xffff_ffff_81ff_0000 + 257 * i as u64);
            assert_eq!(&segments[3..], &[word(0), word(8)], "TSS {i}");
            // O Haiku habilita DPL3 em #BP e usa IST apenas em #DF.
            // Confira primeiro a política original, depois as diferenças declaradas.
            let original = word(24);
            assert_eq!((original >> 45) & 3, if i == 3 { 3 } else { 0 });
            assert_eq!((original >> 32) & 7, u64::from(i == 8));
            let adapted = (original & !((3 << 45) | (7 << 32))) | (u64::from(ist(i as u8)) << 32);
            assert_eq!(
                interrupt_gate(i as u8, word(16)),
                [adapted, word(32)],
                "IDT {i}"
            );
        }
    }

    #[test]
    fn guard_diagnostic_requires_the_right_address_and_error() {
        let mut fault = Fault {
            vector: 14,
            error: 2,
            rip: 0,
            cs: 8,
            flags: 2,
            rsp: STACK_TOP,
            ss: 16,
        };
        for address in [STACK - PAGE, STACK - 1] {
            assert!(fault.detail(address).contains("guarda"));
        }
        for address in [STACK - PAGE - 1, STACK] {
            assert!(!fault.detail(address).contains("guarda"));
        }
        fault.error = 0;
        assert!(fault.detail(STACK - 1).contains("Leitura"));
        assert!(fault.has_error_code());
        fault.vector = 6;
        assert!(!fault.has_error_code());
        assert!(!fault.detail(STACK - 1).contains("guarda"));
    }

    #[test]
    fn task_and_segments_have_the_cpu_layout() {
        let table = gdt(0xffff_ffff_8123_abcd);
        assert_eq!(table[0], 0);
        assert_eq!(table[CODE as usize / 8], 0x00af_9b00_0000_ffff);
        assert_eq!(table[DATA as usize / 8], 0x00cf_9300_0000_ffff);
        assert_eq!(table[TASK as usize / 8], 0x8100_8923_abcd_0067);
        assert_eq!(table[4], 0xffff_ffff);
        let tss = task_state();
        assert_eq!(tss.len(), 104);
        assert_eq!(&tss[4..12], &STACK_TOP.to_le_bytes());
        for i in 0..4 {
            let start = 36 + i * 8;
            assert_eq!(&tss[start..start + 8], &ist_top(i + 1).to_le_bytes());
        }
        assert_eq!(&tss[68..102], &[0; 34]);
        assert_eq!(&tss[102..], &[104, 0]);
    }

    #[test]
    fn every_gate_preserves_the_address_and_uses_the_expected_stack() {
        for vector in 0..=255u8 {
            let expected = match vector {
                8 => 1,
                2 => 3,
                18 => 4,
                _ => 2,
            };
            for address in [0, 0x1234_5678, 0xffff_ffff_8000_1030, u64::MAX] {
                let [a, b] = interrupt_gate(vector, address);
                assert_eq!(a & 0xffff | (a >> 48) << 16 | b << 32, address);
                assert_eq!((a >> 16) & 0xffff, 8);
                assert_eq!((a >> 32) & 0xffff, 0x8e00 | expected);
                assert_eq!(b >> 32, 0);
            }
        }
        let errors: [u8; 10] = [8, 10, 11, 12, 13, 14, 17, 21, 29, 30];
        for vector in 0..32 {
            assert_eq!(ERROR_MASK & (1 << vector) != 0, errors.contains(&vector));
        }
        assert_eq!(size_of::<Fault>(), 7 * 8);
    }
}
