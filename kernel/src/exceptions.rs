//! Entrada fatal para a CPU inicial. Nenhuma porta retorna ao código interrompido.
use crate::{display::Screen, halt};
use core::{
    arch::{asm, global_asm},
    mem::MaybeUninit,
};
use melkor_boot::handoff::Video;
use melkor_kernel::{
    CODE, DATA, Fault, Gdt, Idt, TASK, TSS_SIZE, VECTORS, gdt, interrupt_gate, task_state,
};

global_asm!(include_str!("entry.S"), error_mask = const melkor_kernel::ERROR_MASK, handler = sym fatal);

unsafe extern "C" {
    static melkor_vectors: [u64; VECTORS];
}

#[repr(C, packed)]
struct Register {
    limit: u16,
    base: u64,
}

impl Register {
    fn new<T>(base: *const T) -> Self {
        Self {
            limit: (size_of::<T>() - 1) as u16,
            base: base as u64,
        }
    }
}

#[repr(C, align(16))]
struct Tables {
    idt: Idt,
    gdt: Gdt,
    tss: [u8; TSS_SIZE],
    video: Video,
}

// LTR modifica o bit busy no descritor. Nenhuma referência Rust às tabelas
// fica viva depois de lgdt. A CPU é a única consumidora após a instalação.
static mut TABLES: MaybeUninit<Tables> = MaybeUninit::uninit();

/// # Safety
/// Executar uma única vez na CPU inicial, em CPL0, IF=0, após ativar a
/// paginação do kernel e as pilhas IST. Vídeo mapeado durante todo o boot.
pub unsafe fn install(video: Video) {
    let tables = (&raw mut TABLES).cast::<Tables>();
    // SAFETY: esta inicialização é exclusiva. Os destinos são campos alinhados
    // de armazenamento estático. A tabela de stubs é gerada em entry.S.
    unsafe {
        let tss = &raw mut (*tables).tss;
        let segments = &raw mut (*tables).gdt;
        let gates = &raw mut (*tables).idt;
        tss.write(task_state());
        segments.write(gdt(tss as u64));
        (&raw mut (*tables).video).write(video);
        for (i, &address) in melkor_vectors.iter().enumerate() {
            (&raw mut (*gates)[i]).write(interrupt_gate(i as u8, address));
        }
        let gdtr = Register::new(segments);
        let idtr = Register::new(gates);
        // SAFETY: o salto distante recarrega CS sem alterar o saldo da pilha.
        // O descritor TSS ocupa dois slots e a IDT só é ativada depois de LTR.
        asm!(
            "lgdt [{gdtr}]",
            "push {code}",
            "lea rax, [rip + 2f]",
            "push rax",
            "retfq",
            "2:",
            "mov ax, {data}",
            "mov ds, ax", "mov es, ax", "mov ss, ax",
            "xor eax, eax", "mov fs, ax", "mov gs, ax",
            "mov ax, {task}",
            "ltr ax",
            "lidt [{idtr}]",
            gdtr = in(reg) &gdtr, idtr = in(reg) &idtr,
            code = const CODE, data = const DATA, task = const TASK,
            out("rax") _,
        );
    }
}

extern "sysv64" fn fatal(frame: *const Fault, cr2: u64) -> ! {
    // SAFETY: entry.S alinhou a pilha para SysV e normalizou o quadro.
    // A IDT foi ativada após a publicação da cópia imutável de Video.
    let (fault, video) = unsafe {
        let tables = (&raw const TABLES).cast::<Tables>();
        (frame.read(), (&raw const (*tables).video).read())
    };
    // SAFETY: o acesso ao framebuffer é volátil e o código interrompido não
    // volta a executar. Uma nova exceção para a CPU antes de chamar Rust.
    if let Some(mut screen) = unsafe { Screen::from_video(video) } {
        screen.fault(&fault, cr2);
    }
    #[cfg(feature = "qemu")]
    crate::trace(format_args!(
        "MELKOR FAULT vector={} error={:x} rip={:x} cs={:x} flags={:x} rsp={:x} ss={:x} cr2={cr2:x} frame={:x}\n",
        fault.vector,
        fault.error,
        fault.rip,
        fault.cs,
        fault.flags,
        fault.rsp,
        fault.ss,
        frame as u64
    ));
    halt()
}

/// Os gatilhos pertencem exclusivamente a variantes do emulador.
#[cfg(feature = "qemu")]
pub fn exercise() {
    #[cfg(feature = "fault-double")]
    // SAFETY: nesta variante descartável, retirar P da porta #PF causa #NP
    // durante a entrega da falta de página, forçando #DF pela IST1.
    unsafe {
        let tables = (&raw mut TABLES).cast::<Tables>();
        let gate = &raw mut (*tables).idt[14][0];
        gate.write_volatile(gate.read_volatile() & !(1 << 47));
    }
    #[cfg(any(feature = "fault-page", feature = "fault-double"))]
    // SAFETY: acesso controlado à guarda ausente, sem ponteiro ou referência Rust.
    unsafe {
        asm!("mov byte ptr [{}], 0", in(reg) melkor_boot::handoff::STACK - 1, options(nostack));
    }
    #[cfg(feature = "fault-opcode")]
    // SAFETY: UD2 força #UD sem código de erro de hardware.
    unsafe {
        asm!("ud2", options(nostack));
    }
}
