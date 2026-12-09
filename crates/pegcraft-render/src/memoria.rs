//! Memoria de la maquina y del proceso (solo Windows; en otros sistemas no se sabe y se devuelve `None`).

#[cfg(windows)]
mod win {
    #[repr(C)]
    pub struct Estado {
        pub largo: u32,
        pub carga: u32,
        pub total_fisica: u64,
        pub libre_fisica: u64,
        pub total_paginacion: u64,
        pub libre_paginacion: u64,
        pub total_virtual: u64,
        pub libre_virtual: u64,
        pub libre_extendida: u64,
    }

    #[repr(C)]
    pub struct Contadores {
        pub largo: u32,
        pub fallos_de_pagina: u32,
        pub pico_trabajo: usize,
        pub trabajo: usize,
        pub pico_paginado: usize,
        pub paginado: usize,
        pub pico_no_paginado: usize,
        pub no_paginado: usize,
        pub archivo_de_paginacion: usize,
        pub pico_archivo_de_paginacion: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GlobalMemoryStatusEx(e: *mut Estado) -> i32;
        pub fn GetCurrentProcess() -> isize;
        pub fn K32GetProcessMemoryInfo(proceso: isize, c: *mut Contadores, largo: u32) -> i32;
    }
}

/// Bytes de memoria fisica libre ahora.
pub fn libre() -> Option<u64> {
    #[cfg(windows)]
    {
        // SAFETY: la estructura es de datos planos, con su largo declarado, y la llamada solo escribe en ella.
        unsafe {
            let mut e: win::Estado = std::mem::zeroed();
            e.largo = std::mem::size_of::<win::Estado>() as u32;
            (win::GlobalMemoryStatusEx(&mut e) != 0).then_some(e.libre_fisica)
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// `(pico de memoria residente, pico de memoria comprometida)` de este proceso, en bytes.
pub fn picos() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        // SAFETY: igual que en `libre`.
        unsafe {
            let mut c: win::Contadores = std::mem::zeroed();
            c.largo = std::mem::size_of::<win::Contadores>() as u32;
            (win::K32GetProcessMemoryInfo(win::GetCurrentProcess(), &mut c, c.largo) != 0).then_some((c.pico_trabajo as u64, c.pico_archivo_de_paginacion as u64))
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}
