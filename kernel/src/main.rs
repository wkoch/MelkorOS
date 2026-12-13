#![no_std]
#![no_main]

mod arch;
mod display;

use core::arch::asm;
use melkor_boot::{PAGE, handoff::*};

#[unsafe(no_mangle)]
extern "sysv64" fn kernel_entry(address: u64) -> ! {
    assert_eq!(address, INFO);
    // SAFETY: o carregador construiu BootInfo no mapeamento INFO e transferiu
    // seu acesso exclusivo. As imagens são compiladas juntas para x86-64.
    let info = unsafe { &mut *(address as *mut BootInfo) };
    assert_eq!(info.magic, MAGIC);
    // SAFETY: a entrada só é chamada no mapa próprio, com IF=0 e só a CPU inicial.
    assert!(unsafe { arch::assume_root(info.root) });
    let v = info.video;
    let (_, pages) = v.span(u64::MAX).unwrap();
    let offset = v.physical % PAGE;
    // SAFETY: o carregador validou a extensão GOP e mapeou VIDEO como MMIO.
    let mut screen = unsafe {
        display::Screen::new(
            (VIDEO + offset) as *mut u8,
            (pages * PAGE - offset) as usize,
            v.width as usize,
            v.height as usize,
            v.stride as usize,
            v.rgb != 0,
        )
    }
    .unwrap();

    let Some(frame) = info.frames.allocate() else {
        screen.error();
        panic!("sem página convencional");
    };
    // SAFETY: primeira alocação do quadro e único uso da janela de teste.
    if !unsafe { arch::probe(frame) } {
        screen.error();
        panic!("falha de leitura");
    }
    let mib = info.ram_bytes >> 20;
    let free = (info.frames.remaining() * PAGE) >> 20;
    screen.ready(mib, free);
    #[cfg(feature = "qemu")]
    trace(format_args!(
        "MELKOR KERNEL mib={mib} regions={} free={free} root={:x} frame={frame:x} probe=4096\n",
        info.regions, info.root
    ));
    halt()
}

#[cfg(feature = "qemu")]
fn trace(args: core::fmt::Arguments<'_>) {
    use core::fmt::Write;
    struct DebugCon;
    impl Write for DebugCon {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            for byte in s.bytes() {
                // SAFETY: porta de depuração emulada somente no build para QEMU.
                unsafe {
                    asm!("out 0xe9, al", in("al") byte, options(nomem, nostack, preserves_flags))
                };
            }
            Ok(())
        }
    }
    let _ = DebugCon.write_fmt(args);
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    #[cfg(feature = "qemu")]
    trace(format_args!("MELKOR PANIC\n"));
    halt()
}

fn halt() -> ! {
    loop {
        // SAFETY: fim do diagnóstico, sem interrupções ou agendador.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
