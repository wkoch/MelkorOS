#![no_std]
#![no_main]

mod display;

use core::arch::asm;
use melkor_boot::{Descriptor, Kind, physical_memory};
use uefi::{
    boot::{self, MemoryType},
    mem::memory_map::MemoryMap,
    prelude::*,
    proto::console::gop::{GraphicsOutput, PixelFormat},
};

fn kind(ty: MemoryType) -> Kind {
    match ty {
        MemoryType::LOADER_CODE => Kind::LoaderCode,
        MemoryType::LOADER_DATA => Kind::LoaderData,
        MemoryType::BOOT_SERVICES_CODE => Kind::BootServicesCode,
        MemoryType::BOOT_SERVICES_DATA => Kind::BootServicesData,
        MemoryType::CONVENTIONAL => Kind::Conventional,
        _ => Kind::Reserved,
    }
}

fn screen() -> Option<display::Screen> {
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().ok()?;
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).ok()?;
    let mode = gop.current_mode_info();
    let (w, h) = mode.resolution();
    let rgb = match mode.pixel_format() {
        PixelFormat::Rgb => true,
        PixelFormat::Bgr => false,
        _ => return None,
    };
    let mut buffer = gop.frame_buffer();
    // SAFETY: GOP fornece MMIO linear de 32 bits. Não trocamos de modo
    // nem de tabelas de páginas. Só esta instância escreve após a saída.
    unsafe { display::Screen::new(buffer.as_mut_ptr(), buffer.size(), w, h, mode.stride(), rgb) }
}

#[entry]
fn main() -> Status {
    let Some(mut screen) = screen() else {
        uefi::println!("MelkorOS: GOP RGB/BGR indisponivel");
        return Status::UNSUPPORTED;
    };

    // SAFETY: screen() já fechou o protocolo. Não restam referências a
    // serviços de boot. A imagem e a pilha permanecem reservadas.
    let map = unsafe { boot::exit_boot_services(None) };
    // SAFETY: x86-64 em nível privilegiado, ainda sem IDT própria.
    unsafe { asm!("cli", options(nomem, nostack)) };
    let descriptors = map.entries().map(|d| Descriptor {
        kind: kind(d.ty),
        start: d.phys_start,
        pages: d.page_count,
    });
    match physical_memory::<256>(descriptors) {
        Ok(ram) => {
            let mib = ram.bytes() >> 20;
            screen.ready(mib, ram.as_slice().len());
            #[cfg(feature = "qemu")]
            trace(format_args!(
                "MELKOR POST_EBS mib={mib} regions={}\n",
                ram.as_slice().len()
            ));
        }
        Err(err) => {
            screen.error(err);
            #[cfg(feature = "qemu")]
            trace(format_args!("MELKOR ERROR {err:?}\n"));
        }
    }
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
