use core::arch::{asm, global_asm, x86_64::__cpuid};
use melkor_boot::{
    PAGE,
    handoff::*,
    paging::{Layout, Table},
};
use uefi::boot::{self, AllocateType, MemoryType};

const KERNEL: &[u8] = include_bytes!(env!("MELKOR_KERNEL"));

// ABI SysV: RDI = INFO, RSI = raiz, RDX = entrada, RCX = topo da pilha.
// O salto e a chamada cabem na mesma página com este alinhamento.
global_asm!(
    ".text",
    ".p2align 5",
    ".globl melkor_enter",
    "melkor_enter:",
    "mov cr3, rsi",
    "mov rsp, rcx",
    "xor ebp, ebp",
    "cld",
    "call rdx",
    "ud2",
);

unsafe extern "sysv64" {
    fn melkor_enter(info: u64, root: u64, entry: u64, stack: u64) -> !;
}

fn compatible_cache_types() -> bool {
    if __cpuid(1).edx & (1 << 16) == 0 {
        return false;
    }
    let low: u32;
    // SAFETY: CPUID confirmou PAT. CPL0, somente leitura do MSR IA32_PAT.
    unsafe {
        asm!("rdmsr", in("ecx") 0x277u32, out("eax") low, out("edx") _,
            options(nomem, nostack, preserves_flags));
    }
    // Páginas normais selecionam PAT[0] (WB), PCD|PWT seleciona PAT[3] (UC).
    low & 0xff00_00ff == 6
}

pub fn prepare(video: Video) -> Option<Layout> {
    let cr4: u64;
    // SAFETY: aplicação UEFI x86-64 executada em CPL0, apenas leitura.
    unsafe { asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags)) };
    if !compatible_cache_types()
        || cr4 & (1 << 12) != 0
        || __cpuid(0x80000000).eax < 0x80000001
        || __cpuid(0x80000001).edx & (1 << 20) == 0
    {
        return None;
    }
    let image = Image::parse(KERNEL)?;
    let pages = image.pool_pages() as usize;
    let pool = boot::allocate_pages(
        AllocateType::MaxAddress(u32::MAX.into()),
        MemoryType::LOADER_DATA,
        pages,
    )
    .ok()?;
    let layout = Layout {
        image,
        pool: pool.as_ptr() as u64,
        trampoline: melkor_enter as *const () as u64,
        video,
    };
    // SAFETY: bloco exclusivo de páginas UEFI, identidade física. A imagem,
    // pilha e BootInfo antecedem TABLE_PAGES páginas de tabelas sem sobreposição.
    unsafe {
        pool.as_ptr().write_bytes(0, pages * PAGE as usize);
        pool.as_ptr()
            .copy_from_nonoverlapping(KERNEL.as_ptr(), KERNEL.len());
        let tables = core::slice::from_raw_parts_mut(layout.root() as *mut Table, TABLE_PAGES);
        if layout.build(tables).is_err() {
            let _ = boot::free_pages(pool, pages);
            return None;
        }
    }
    Some(layout)
}

/// # Safety
/// Exige layout recém-preparado, serviços encerrados, IF=0 e acesso exclusivo.
pub unsafe fn enter(layout: Layout, info: BootInfo) -> ! {
    // SAFETY: prepare validou NX e paginação em quatro níveis e reservou
    // espaço para info. Ativar NXE e WP, limpar PGE para descartar traduções
    // globais do firmware. O salto não acessa a pilha antiga após trocar CR3.
    unsafe {
        (layout.info() as *mut BootInfo).write(info);
        asm!(
            "rdmsr", "bts eax, 11", "wrmsr",
            "mov rax, cr0", "bts rax, 16", "mov cr0, rax",
            "mov rax, cr4", "btr rax, 7", "mov cr4, rax",
            in("ecx") 0xc0000080u32, out("rax") _, out("rdx") _, options(nostack)
        );
        melkor_enter(INFO, layout.root(), layout.image.entry, STACK_TOP)
    }
}
