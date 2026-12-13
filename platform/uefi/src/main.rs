#![no_std]
#![no_main]

mod loader;

use core::arch::asm;
use melkor_boot::{Descriptor, Frames, Kind, handoff::*, physical_memory};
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

fn screen() -> Option<Video> {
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
    let video = Video {
        physical: buffer.as_mut_ptr() as u64,
        width: w.try_into().ok()?,
        height: h.try_into().ok()?,
        stride: mode.stride().try_into().ok()?,
        rgb: rgb.into(),
    };
    video.span(buffer.size() as u64)?;
    Some(video)
}

#[entry]
fn main() -> Status {
    let Some(video) = screen() else {
        uefi::println!("MelkorOS: modo GOP incompatível");
        return Status::UNSUPPORTED;
    };
    let Some(layout) = loader::prepare(video) else {
        uefi::println!("MelkorOS: falha ao preparar kernel, NX, PAT ou paginação");
        return Status::LOAD_ERROR;
    };

    // SAFETY: o protocolo GOP está fechado. Todo o pool permanece
    // reservado como LoaderData. Não há chamadas de firmware após a saída.
    let map = unsafe { boot::exit_boot_services(None) };
    // SAFETY: execução privilegiada na CPU de boot, sem IDT própria.
    unsafe { asm!("cli", options(nomem, nostack)) };
    let descriptors = map.entries().map(|d| Descriptor {
        kind: if d.att.contains(boot::MemoryAttribute::RUNTIME) {
            Kind::Reserved
        } else {
            kind(d.ty)
        },
        start: d.phys_start,
        pages: d.page_count,
    });
    let ram = physical_memory::<256>(descriptors.clone()).expect("mapa físico");
    let (start, pages) = video.span(u64::MAX).unwrap();
    let reserved = [
        Descriptor {
            start,
            pages,
            kind: Kind::Reserved,
        },
        Descriptor {
            start: layout.pool,
            pages: layout.image.pool_pages(),
            kind: Kind::Reserved,
        },
    ];
    let frames = Frames::new(descriptors.chain(reserved)).expect("páginas livres");
    let info = BootInfo {
        magic: MAGIC,
        root: layout.root(),
        ram_bytes: ram.bytes(),
        regions: ram.as_slice().len() as u64,
        video,
        frames,
    };
    // SAFETY: único proprietário do pool preparado. IF=0 e firmware encerrado.
    unsafe { loader::enter(layout, info) }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    #[cfg(feature = "qemu")]
    for byte in b"MELKOR LOADER PANIC\n" {
        // SAFETY: debugcon emulada apenas na imagem QEMU.
        unsafe { asm!("out 0xe9, al", in("al") *byte, options(nomem, nostack)) };
    }
    halt()
}

fn halt() -> ! {
    loop {
        // SAFETY: fim do diagnóstico, sem interrupções ou agendador.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
