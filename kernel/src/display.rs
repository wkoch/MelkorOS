use core::fmt::{self, Write};
use melkor_boot::{
    PAGE,
    handoff::{VIDEO, Video},
};
use melkor_kernel::Fault;
use noto_sans_mono_bitmap::{FontWeight, RasterHeight, get_raster, get_raster_width};

const BG: u32 = 0x101621;
const INK: u32 = 0xf5f6fa;
const MUTED: u32 = 0xaab8cd;
const GOLD: u32 = 0xffbd58;
const OK: u32 = 0x5ee1bd;

pub struct Screen {
    base: *mut u32,
    width: usize,
    height: usize,
    stride: usize,
    rgb: bool,
}

impl Screen {
    /// # Safety
    /// A região deve permanecer mapeada e gravável durante toda a exibição.
    pub unsafe fn from_video(video: Video) -> Option<Self> {
        video.span(u64::MAX)?;
        Some(Self {
            base: (VIDEO + video.physical % PAGE) as *mut u32,
            width: video.width as usize,
            height: video.height as usize,
            stride: video.stride as usize,
            rgb: video.rgb != 0,
        })
    }

    fn pixel(&mut self, x: usize, y: usize, color: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let value = if self.rgb {
            color.swap_bytes() >> 8
        } else {
            color
        };
        // SAFETY: dimensões e stride validados em new, coordenadas acima.
        unsafe {
            self.base
                .wrapping_add(y * self.stride + x)
                .write_volatile(value)
        }
    }

    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        for row in y..y + h {
            for col in x..x + w {
                self.pixel(col, row, color);
            }
        }
    }

    fn text(&mut self, y: usize, s: &str, color: u32, large: bool) {
        let (weight, size) = if large {
            (FontWeight::Bold, RasterHeight::Size32)
        } else {
            (FontWeight::Regular, RasterHeight::Size16)
        };
        let advance = get_raster_width(weight, size);
        let x = self.width.saturating_sub(s.chars().count() * advance) / 2;
        for (i, c) in s.chars().enumerate() {
            if let Some(glyph) = get_raster(c, weight, size) {
                for (dy, row) in glyph.rows().enumerate() {
                    for (dx, alpha) in row.iter().enumerate() {
                        if *alpha != 0 {
                            self.pixel(
                                x + i * advance + dx,
                                y + dy,
                                blend(color, u32::from(*alpha)),
                            );
                        }
                    }
                }
            }
        }
    }

    fn header(&mut self) {
        self.rect(0, 0, self.width, self.height, BG);
        let (x, y) = (self.width / 2, self.height / 2);
        for i in 0..64 {
            let slope = i.min(63 - i);
            self.rect(x - 48 + i / 2, y - 120 + i, 10, 1, GOLD);
            self.rect(x + 38 - i / 2, y - 120 + i, 10, 1, GOLD);
            self.rect(x - 32 + i, y - 110 + slope, 1, 12, INK);
        }
        self.text(y - 34, "MelkorOS", INK, true);
        self.rect(x - 228, y + 24, 456, 1, 0x344256);
    }

    pub fn ready(&mut self, mib: u64, free: u64) {
        self.header();
        let y = self.height / 2;
        let mut line = Line::new();
        let _ = write!(
            line,
            "{mib} MiB no mapa   /   {free} MiB livres   /   {} × {}",
            self.width, self.height
        );
        self.text(y + 46, line.as_str(), MUTED, false);
        self.text(y + 84, "Kernel Rust ativo   /   x86-64", OK, false);
        self.text(
            y + 110,
            "GDT, TSS e IDT ativas   /   4 KiB verificados",
            INK,
            false,
        );
        self.text(y + 148, "Fim do diagnóstico  /  CPU parada", MUTED, false);
    }

    pub fn fault(&mut self, fault: &Fault, cr2: u64) {
        self.rect(0, 0, self.width, self.height, BG);
        let y = self.height / 2;
        let caption = if cfg!(any(
            feature = "fault-page",
            feature = "fault-opcode",
            feature = "fault-double"
        )) {
            "MelkorOS   /   TESTE DE EXCEÇÃO"
        } else {
            "MelkorOS   /   EXCEÇÃO DO KERNEL"
        };
        self.text(y - 162, caption, GOLD, false);
        self.text(y - 126, fault.title(), 0xff8877, true);
        self.text(y - 80, fault.detail(cr2), INK, false);
        self.rect(self.width / 2 - 210, y - 44, 420, 1, 0x344256);
        let mut line = Line::new();
        let _ = write!(line, "Vetor {}", fault.vector);
        if fault.has_error_code() {
            let _ = write!(line, "   /   Erro 0x{:x}", fault.error);
        }
        self.text(y - 22, line.as_str(), INK, false);
        for (i, (label, value)) in [("RIP", fault.rip), ("RSP", fault.rsp), ("CR2", cr2)]
            .into_iter()
            .enumerate()
        {
            if i == 2 && fault.vector != 14 {
                continue;
            }
            let mut row = Line::new();
            let _ = write!(row, "{label}   0x{value:016x}");
            self.text(y + 14 + i * 24, row.as_str(), MUTED, false);
        }
        self.text(
            y + 128,
            "Execução interrompida   /   CPU parada",
            INK,
            false,
        );
    }

    pub fn error(&mut self) {
        self.header();
        self.text(
            self.height / 2 + 46,
            "Falha no teste de memória física",
            0xff8877,
            false,
        );
    }
}

fn blend(color: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| {
        ((((color >> shift) & 255) * alpha + ((BG >> shift) & 255) * (255 - alpha)) / 255) << shift
    };
    channel(16) | channel(8) | channel(0)
}

struct Line {
    bytes: [u8; 128],
    len: usize,
}

impl Line {
    fn new() -> Self {
        Self {
            bytes: [0; 128],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}
