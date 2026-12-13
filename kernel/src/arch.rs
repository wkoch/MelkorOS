use core::arch::asm;
use melkor_boot::{PAGE, handoff::*, paging::RW};

/// # Safety
/// Requer o mapa de Layout::build, sem outros processadores ativos.
pub unsafe fn assume_root(expected: u64) -> bool {
    let (root, sp, cr0): (u64, u64, u64);
    // SAFETY: entrada em CPL0 com interrupções desativadas.
    unsafe {
        asm!("mov {}, cr3", "mov {}, rsp", "mov {}, cr0",
            out(reg) root, out(reg) sp, out(reg) cr0, options(nomem, nostack, preserves_flags));
    }
    if root != expected || !(STACK..STACK_TOP).contains(&sp) || cr0 & (1 << 16) == 0 {
        return false;
    }
    // SAFETY: ROOT aponta à PML4. Código, pilha e dados já estão na metade
    // superior. O slot 0 continha somente o salto do carregador.
    unsafe {
        (ROOT as *mut u64).write_volatile(0);
        asm!("mov cr3, {}", in(reg) root, options(nostack, preserves_flags));
    }
    true
}

/// # Safety
/// O quadro é exclusivo, convencional e alinhado. A janela está livre e sua
/// tabela é acessível em WINDOW_PT. Não há interrupções ou outros núcleos.
pub unsafe fn probe(frame: u64) -> bool {
    let entry = WINDOW_PT as *mut u64;
    let page = WINDOW as *mut u64;
    // SAFETY: a primeira PTE controla apenas WINDOW. Invalidamos a tradução
    // depois de cada alteração. Os 512 acessos permanecem na página cedida,
    // fora das alocações Rust, por isso o cálculo usa wrapping_add.
    unsafe {
        entry.write_volatile(frame | RW);
        asm!("invlpg [{}]", in(reg) WINDOW, options(nostack, preserves_flags));
        for i in 0..PAGE as usize / 8 {
            page.wrapping_add(i)
                .write_volatile(frame ^ i as u64 ^ MAGIC);
        }
        let mut ok = true;
        for i in 0..PAGE as usize / 8 {
            ok &= page.wrapping_add(i).read_volatile() == (frame ^ i as u64 ^ MAGIC);
            page.wrapping_add(i).write_volatile(0);
        }
        entry.write_volatile(0);
        asm!("invlpg [{}]", in(reg) WINDOW, options(nostack, preserves_flags));
        ok
    }
}
