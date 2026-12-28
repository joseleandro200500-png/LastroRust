//! Coleta de sensores. No Windows lê só APIs públicas de leitura:
//! GetSystemTimes (CPU), GlobalMemoryStatusEx (RAM), NVML carregada
//! dinamicamente de System32 (GPU NVIDIA), GetIfTable2 (rede),
//! Toolhelp + GetProcessTimes (processos), registro somente leitura
//! (peças e programas instalados) e GetDiskFreeSpaceEx (volumes).
//! Nada escreve em hardware, nada pede admin, nada usa a rede.
//! Fora do Windows tudo devolve "sem leitura" com o motivo, para a
//! lógica pura continuar testável no Linux.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct GpuLeitura {
    pub nome: Option<String>,
    pub temp_c: Option<f64>,
    pub uso_pct: Option<f64>,
    pub memoria_uso_pct: Option<f64>,
    pub watts: Option<f64>,
    pub limite_watts: Option<f64>,
    pub vram_usada: Option<u64>,
    pub vram_total: Option<u64>,
    pub clock_grafico_mhz: Option<u32>,
    pub clock_memoria_mhz: Option<u32>,
    pub fan_pct: Option<f64>,
    pub driver: Option<String>,
    /// Por que não há leitura (quando falta algo).
    pub motivo: Option<String>,
}

impl GpuLeitura {
    fn sem_leitura(motivo: &str) -> Self {
        GpuLeitura {
            nome: None,
            temp_c: None,
            uso_pct: None,
            memoria_uso_pct: None,
            watts: None,
            limite_watts: None,
            vram_usada: None,
            vram_total: None,
            clock_grafico_mhz: None,
            clock_memoria_mhz: None,
            fan_pct: None,
            driver: None,
            motivo: Some(motivo.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Volume {
    pub letra: String,
    pub rotulo: String,
    pub sistema_arquivos: String,
    pub tipo: String,
    pub total: u64,
    pub livre: u64,
}

impl Volume {
    pub fn usado_pct(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.total - self.livre.min(self.total)) as f64 / self.total as f64 * 100.0
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InterfaceRede {
    pub nome: String,
    pub descricao: String,
    pub down_bps: Option<f64>,
    pub up_bps: Option<f64>,
    pub sessao_down: u64,
    pub sessao_up: u64,
    pub link_bps: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Processo {
    pub nome: String,
    pub pid: u32,
    pub cpu_pct: Option<f64>,
    pub ram_bytes: Option<u64>,
    pub threads: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Leitura {
    pub cpu_pct: Option<f64>,
    pub ram_pct: Option<f64>,
    pub ram_usada: Option<u64>,
    pub ram_total: Option<u64>,
    pub gpu: GpuLeitura,
    pub volumes: Vec<Volume>,
    pub rede: Vec<InterfaceRede>,
    pub rede_down_bps: Option<f64>,
    pub rede_up_bps: Option<f64>,
    pub sessao_down: u64,
    pub sessao_up: u64,
    pub processos: Vec<Processo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Estatico {
    pub cpu_nome: Option<String>,
    pub cpu_nucleos: Option<u32>,
    pub cpu_threads: Option<u32>,
    pub ram_total: Option<u64>,
    pub placa_mae: Option<String>,
    pub sistema_fabricante: Option<String>,
    pub sistema_modelo: Option<String>,
    pub bios: Option<String>,
    pub sistema: Option<String>,
    pub computador: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Instalado {
    pub nome: String,
    pub versao: Option<String>,
    pub editora: Option<String>,
    pub tamanho_kb: Option<u64>,
    pub data: Option<String>,
}

pub const MOTIVO_CPU_TEMP: &str =
    "sem leitura — ative os sensores completos (página Sensores) para ler a temperatura do processador";
pub const MOTIVO_DISCO_TEMP: &str =
    "sem leitura — ative os sensores completos (página Sensores) para ler a temperatura dos discos";


/// Caminho de DLL do driver só dentro do diretório de sistema
/// (de `GetSystemDirectoryW`): nome precisa ser nome puro de
/// DLL, sem separador nem `:` — nada de nome solto no PATH nem
/// caminho vindo de variável de ambiente. Mesma regra do
/// tuning.rs (B6): `nvml.dll` plantado ao lado do portátil
/// nunca é carregado.
pub fn caminho_dll_system32(diretorio_sistema: &str, nome: &str) -> Option<String> {
    if diretorio_sistema.is_empty()
        || nome.is_empty()
        || nome.contains(['\\', '/', ':'])
        || !nome.to_ascii_lowercase().ends_with(".dll")
    {
        return None;
    }
    Some(format!(
        "{}\\{}",
        diretorio_sistema.trim_end_matches('\\'),
        nome
    ))
}

// =====================================================================
// Windows
// =====================================================================

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::time::Instant;

    type Handle = *mut c_void;
    const INVALID_HANDLE: Handle = -1isize as Handle;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct FileTime {
        baixo: u32,
        alto: u32,
    }
    impl FileTime {
        fn valor(&self) -> u64 {
            ((self.alto as u64) << 32) | self.baixo as u64
        }
    }

    #[repr(C)]
    struct MemoryStatusEx {
        tamanho: u32,
        carga_pct: u32,
        total_fisica: u64,
        livre_fisica: u64,
        total_paginacao: u64,
        livre_paginacao: u64,
        total_virtual: u64,
        livre_virtual: u64,
        livre_virtual_estendido: u64,
    }

    #[repr(C)]
    struct ProcessEntry32W {
        tamanho: u32,
        uso: u32,
        pid: u32,
        heap_padrao: usize,
        modulo: u32,
        threads: u32,
        pid_pai: u32,
        prioridade: i32,
        flags: u32,
        nome: [u16; 260],
    }

    #[repr(C)]
    struct ProcessMemoryCounters {
        tamanho: u32,
        falhas_pagina: u32,
        pico_working_set: usize,
        working_set: usize,
        pico_pool_paginado: usize,
        pool_paginado: usize,
        pico_pool_nao_paginado: usize,
        pool_nao_paginado: usize,
        uso_paginacao: usize,
        pico_uso_paginacao: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(raiz: *const u16) -> u32;
        fn GetDiskFreeSpaceExW(
            diretorio: *const u16,
            livre_para_mim: *mut u64,
            total: *mut u64,
            livre_total: *mut u64,
        ) -> i32;
        fn GetVolumeInformationW(
            raiz: *const u16,
            rotulo: *mut u16,
            rotulo_tam: u32,
            serial: *mut u32,
            componente_max: *mut u32,
            flags: *mut u32,
            sistema: *mut u16,
            sistema_tam: u32,
        ) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
        fn Process32FirstW(snapshot: Handle, entrada: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: Handle, entrada: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(acesso: u32, herdar: i32, pid: u32) -> Handle;
        fn CloseHandle(handle: Handle) -> i32;
        fn GetProcessTimes(
            processo: Handle,
            criacao: *mut FileTime,
            saida: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GetSystemInfo(info: *mut [u8; 48]);
        fn GetLogicalProcessorInformationEx(
            relacao: i32,
            buffer: *mut u8,
            tamanho: *mut u32,
        ) -> i32;
        fn LoadLibraryExW(nome: *const u16, arquivo: Handle, flags: u32) -> Handle;
        fn GetSystemDirectoryW(buffer: *mut u16, tamanho: u32) -> u32;
        fn GetProcAddress(modulo: Handle, nome: *const u8) -> *mut c_void;
        fn FreeLibrary(modulo: Handle) -> i32;
        fn GetLastError() -> u32;
    }

    #[link(name = "psapi")]
    extern "system" {
        fn K32GetProcessMemoryInfo(
            processo: Handle,
            contadores: *mut ProcessMemoryCounters,
            tamanho: u32,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            chave: Handle,
            subchave: *const u16,
            opcoes: u32,
            acesso: u32,
            resultado: *mut Handle,
        ) -> i32;
        fn RegQueryValueExW(
            chave: Handle,
            nome: *const u16,
            reservado: *mut u32,
            tipo: *mut u32,
            dados: *mut u8,
            tamanho: *mut u32,
        ) -> i32;
        fn RegEnumKeyExW(
            chave: Handle,
            indice: u32,
            nome: *mut u16,
            tamanho_nome: *mut u32,
            reservado: *mut u32,
            classe: *mut u16,
            tamanho_classe: *mut u32,
            ultima_escrita: *mut FileTime,
        ) -> i32;
        fn RegCloseKey(chave: Handle) -> i32;
        fn RegCreateKeyExW(
            chave: Handle,
            subchave: *const u16,
            reservado: u32,
            classe: *const u16,
            opcoes: u32,
            acesso: u32,
            seguranca: *mut c_void,
            resultado: *mut Handle,
            disposicao: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            chave: Handle,
            nome: *const u16,
            reservado: u32,
            tipo: u32,
            dados: *const u8,
            tamanho: u32,
        ) -> i32;
        fn RegDeleteValueW(chave: Handle, nome: *const u16) -> i32;
    }

    const HKCU: Handle = 0x8000_0001usize as Handle;
    const HKLM: Handle = 0x8000_0002usize as Handle;
    const KEY_READ: u32 = 0x0002_0019;
    const KEY_WRITE: u32 = 0x0002_0006;
    const KEY_WOW64_64KEY: u32 = 0x0100;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_DWORD: u32 = 4;

    pub fn largo(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn texto_de_largo(buffer: &[u16]) -> String {
        let fim = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..fim]).trim().to_string()
    }

    fn expandir_env(texto: &str) -> String {
        let mut saida = String::new();
        let mut resto = texto;
        while let Some(inicio) = resto.find('%') {
            saida.push_str(&resto[..inicio]);
            let depois = &resto[inicio + 1..];
            match depois.find('%') {
                Some(fim) => {
                    let nome = &depois[..fim];
                    match std::env::var(nome) {
                        Ok(valor) => saida.push_str(&valor),
                        Err(_) => {
                            saida.push('%');
                            saida.push_str(nome);
                            saida.push('%');
                        }
                    }
                    resto = &depois[fim + 1..];
                }
                None => {
                    saida.push_str(&resto[inicio..]);
                    resto = "";
                }
            }
        }
        saida.push_str(resto);
        saida
    }

    struct Chave(Handle);
    impl Drop for Chave {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn abrir_chave(raiz: Handle, caminho: &str, acesso: u32) -> Option<Chave> {
        let mut handle: Handle = std::ptr::null_mut();
        let codigo = unsafe {
            RegOpenKeyExW(raiz, largo(caminho).as_ptr(), 0, acesso, &mut handle)
        };
        if codigo == 0 && !handle.is_null() {
            Some(Chave(handle))
        } else {
            None
        }
    }

    fn valor_bruto(chave: &Chave, nome: &str) -> Option<(u32, Vec<u8>)> {
        let nome_largo = largo(nome);
        let mut tipo: u32 = 0;
        let mut tamanho: u32 = 0;
        let codigo = unsafe {
            RegQueryValueExW(
                chave.0,
                nome_largo.as_ptr(),
                std::ptr::null_mut(),
                &mut tipo,
                std::ptr::null_mut(),
                &mut tamanho,
            )
        };
        if codigo != 0 || tamanho == 0 || tamanho > 1_000_000 {
            return None;
        }
        let mut dados = vec![0u8; tamanho as usize];
        let codigo = unsafe {
            RegQueryValueExW(
                chave.0,
                nome_largo.as_ptr(),
                std::ptr::null_mut(),
                &mut tipo,
                dados.as_mut_ptr(),
                &mut tamanho,
            )
        };
        if codigo != 0 {
            return None;
        }
        dados.truncate(tamanho as usize);
        Some((tipo, dados))
    }

    fn reg_texto(raiz: Handle, caminho: &str, nome: &str) -> Option<String> {
        let chave = abrir_chave(raiz, caminho, KEY_READ | KEY_WOW64_64KEY)?;
        reg_texto_chave(&chave, nome)
    }

    fn reg_texto_chave(chave: &Chave, nome: &str) -> Option<String> {
        let (tipo, dados) = valor_bruto(chave, nome)?;
        if tipo != REG_SZ && tipo != REG_EXPAND_SZ {
            return None;
        }
        let unidades: Vec<u16> = dados
            .chunks_exact(2)
            .map(|par| u16::from_le_bytes([par[0], par[1]]))
            .collect();
        let texto = texto_de_largo(&unidades);
        if texto.is_empty() {
            None
        } else if tipo == REG_EXPAND_SZ {
            Some(expandir_env(&texto))
        } else {
            Some(texto)
        }
    }

    fn reg_dword_chave(chave: &Chave, nome: &str) -> Option<u32> {
        let (tipo, dados) = valor_bruto(chave, nome)?;
        if tipo != REG_DWORD || dados.len() < 4 {
            return None;
        }
        Some(u32::from_le_bytes([dados[0], dados[1], dados[2], dados[3]]))
    }

    fn subchaves(raiz: Handle, caminho: &str) -> Vec<String> {
        let Some(chave) = abrir_chave(raiz, caminho, KEY_READ | KEY_WOW64_64KEY) else {
            return Vec::new();
        };
        let mut nomes = Vec::new();
        let mut indice = 0u32;
        loop {
            let mut buffer = [0u16; 512];
            let mut tamanho = buffer.len() as u32;
            let codigo = unsafe {
                RegEnumKeyExW(
                    chave.0,
                    indice,
                    buffer.as_mut_ptr(),
                    &mut tamanho,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if codigo != 0 {
                break;
            }
            nomes.push(texto_de_largo(&buffer[..tamanho as usize]));
            indice += 1;
            if indice > 5000 {
                break;
            }
        }
        nomes
    }

    // ---------------- peças / estático ----------------

    fn threads_logicas() -> Option<u32> {
        let mut info = [0u8; 48];
        unsafe { GetSystemInfo(&mut info) };
        // dwNumberOfProcessors fica no deslocamento 32 (x64).
        let valor = u32::from_le_bytes([info[32], info[33], info[34], info[35]]);
        if valor == 0 || valor > 1024 {
            None
        } else {
            Some(valor)
        }
    }

    fn nucleos_fisicos() -> Option<u32> {
        // RelationProcessorCore = 0; cada entrada começa com
        // Relationship (u32) + Size (u32).
        let mut tamanho: u32 = 0;
        unsafe {
            GetLogicalProcessorInformationEx(0, std::ptr::null_mut(), &mut tamanho);
        }
        if tamanho == 0 || tamanho > 1_000_000 {
            return None;
        }
        let mut buffer = vec![0u8; tamanho as usize];
        let ok = unsafe {
            GetLogicalProcessorInformationEx(0, buffer.as_mut_ptr(), &mut tamanho)
        };
        if ok == 0 {
            return None;
        }
        let mut conta = 0u32;
        let mut pos = 0usize;
        while pos + 8 <= tamanho as usize {
            let entrada_tam = u32::from_le_bytes([
                buffer[pos + 4],
                buffer[pos + 5],
                buffer[pos + 6],
                buffer[pos + 7],
            ]) as usize;
            if entrada_tam < 8 {
                break;
            }
            conta += 1;
            pos += entrada_tam;
        }
        if conta == 0 {
            None
        } else {
            Some(conta)
        }
    }

    pub fn estatico() -> Estatico {
        let cpu_nome = reg_texto(
            HKLM,
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "));
        let bios_base = r"HARDWARE\DESCRIPTION\System\BIOS";
        let placa_mae = match (
            reg_texto(HKLM, bios_base, "BaseBoardManufacturer"),
            reg_texto(HKLM, bios_base, "BaseBoardProduct"),
        ) {
            (Some(fab), Some(prod)) => Some(format!("{fab} {prod}")),
            (None, Some(prod)) => Some(prod),
            (Some(fab), None) => Some(fab),
            (None, None) => None,
        };
        let bios = match (
            reg_texto(HKLM, bios_base, "BIOSVendor"),
            reg_texto(HKLM, bios_base, "BIOSVersion"),
            reg_texto(HKLM, bios_base, "BIOSReleaseDate"),
        ) {
            (fab, Some(versao), data) => {
                let mut texto = String::new();
                if let Some(fab) = fab {
                    texto.push_str(&fab);
                    texto.push(' ');
                }
                texto.push_str(&versao);
                if let Some(data) = data {
                    texto.push_str(&format!(" ({data})"));
                }
                Some(texto)
            }
            _ => None,
        };
        let sistema = {
            let base = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
            let produto = reg_texto(HKLM, base, "ProductName");
            let exibicao = reg_texto(HKLM, base, "DisplayVersion");
            let build = reg_texto(HKLM, base, "CurrentBuildNumber");
            match (produto, exibicao, build) {
                (Some(p), Some(v), Some(b)) => Some(format!("{p} {v} (build {b})")),
                (Some(p), _, Some(b)) => Some(format!("{p} (build {b})")),
                (Some(p), _, None) => Some(p),
                _ => None,
            }
        };
        let sistema_fabricante = reg_texto(HKLM, bios_base, "SystemManufacturer");
        let sistema_modelo = reg_texto(HKLM, bios_base, "SystemProductName");
        let computador = std::env::var("COMPUTERNAME").ok().filter(|s| !s.is_empty());
        Estatico {
            cpu_nome,
            cpu_nucleos: nucleos_fisicos(),
            cpu_threads: threads_logicas(),
            ram_total: memoria().map(|(_, total, _)| total),
            placa_mae,
            sistema_fabricante,
            sistema_modelo,
            bios,
            sistema,
            computador,
        }
    }

    fn memoria() -> Option<(u64, u64, f64)> {
        let mut status = MemoryStatusEx {
            tamanho: std::mem::size_of::<MemoryStatusEx>() as u32,
            carga_pct: 0,
            total_fisica: 0,
            livre_fisica: 0,
            total_paginacao: 0,
            livre_paginacao: 0,
            total_virtual: 0,
            livre_virtual: 0,
            livre_virtual_estendido: 0,
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 || status.total_fisica == 0 {
            return None;
        }
        let usada = status.total_fisica - status.livre_fisica.min(status.total_fisica);
        let pct = usada as f64 / status.total_fisica as f64 * 100.0;
        Some((usada, status.total_fisica, pct))
    }

    // ---------------- volumes ----------------

    fn volumes() -> Vec<Volume> {
        let mascara = unsafe { GetLogicalDrives() };
        let mut lista = Vec::new();
        for i in 0..26u32 {
            if mascara & (1 << i) == 0 {
                continue;
            }
            let letra = format!("{}:", (b'A' + i as u8) as char);
            let raiz = format!("{letra}\\");
            let raiz_larga = largo(&raiz);
            let tipo_codigo = unsafe { GetDriveTypeW(raiz_larga.as_ptr()) };
            let tipo = match tipo_codigo {
                2 => "Removível",
                3 => "Fixo",
                4 => "Rede",
                5 => "CD/DVD",
                6 => "RAM",
                _ => continue,
            };
            let (mut livre_mim, mut total, mut livre) = (0u64, 0u64, 0u64);
            let ok = unsafe {
                GetDiskFreeSpaceExW(
                    raiz_larga.as_ptr(),
                    &mut livre_mim,
                    &mut total,
                    &mut livre,
                )
            };
            if ok == 0 || total == 0 {
                continue;
            }
            let mut rotulo = [0u16; 261];
            let mut sistema = [0u16; 261];
            let ok_info = unsafe {
                GetVolumeInformationW(
                    raiz_larga.as_ptr(),
                    rotulo.as_mut_ptr(),
                    rotulo.len() as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    sistema.as_mut_ptr(),
                    sistema.len() as u32,
                )
            };
            let (rotulo_texto, sistema_texto) = if ok_info != 0 {
                (texto_de_largo(&rotulo), texto_de_largo(&sistema))
            } else {
                (String::new(), String::new())
            };
            lista.push(Volume {
                letra,
                rotulo: rotulo_texto,
                sistema_arquivos: sistema_texto,
                tipo: tipo.to_string(),
                total,
                livre,
            });
        }
        lista
    }

    // ---------------- NVML (GPU NVIDIA, dinâmico) ----------------

    type NvmlRet = i32;
    struct Nvml {
        modulo: Handle,
        aparelho: usize,
        nome: Option<String>,
        driver: Option<String>,
        vram_total: Option<u64>,
        temperatura: Option<unsafe extern "system" fn(usize, u32, *mut u32) -> NvmlRet>,
        utilizacao: Option<unsafe extern "system" fn(usize, *mut [u32; 2]) -> NvmlRet>,
        potencia: Option<unsafe extern "system" fn(usize, *mut u32) -> NvmlRet>,
        limite_potencia: Option<unsafe extern "system" fn(usize, *mut u32) -> NvmlRet>,
        memoria_info: Option<unsafe extern "system" fn(usize, *mut [u64; 3]) -> NvmlRet>,
        clock: Option<unsafe extern "system" fn(usize, u32, *mut u32) -> NvmlRet>,
        fan: Option<unsafe extern "system" fn(usize, *mut u32) -> NvmlRet>,
        desligar: Option<unsafe extern "system" fn() -> NvmlRet>,
    }

    impl Drop for Nvml {
        fn drop(&mut self) {
            unsafe {
                if let Some(desligar) = self.desligar {
                    desligar();
                }
                FreeLibrary(self.modulo);
            }
        }
    }

    fn simbolo<T>(modulo: Handle, nome: &str) -> Option<T> {
        let nome_c = format!("{nome}\0");
        let ponteiro = unsafe { GetProcAddress(modulo, nome_c.as_ptr()) };
        if ponteiro.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute_copy(&ponteiro) })
        }
    }

    /// Carrega a nvml.dll somente da System32: caminho absoluto
    /// via `GetSystemDirectoryW` (nada de `%SystemRoot%` de
    /// ambiente, nome puro ou pasta do NVSMI) e `LoadLibraryExW`
    /// com `LOAD_LIBRARY_SEARCH_SYSTEM32` (dependências também
    /// só da System32). Sem diretório de sistema, recusa.
    fn carregar_nvml_system32() -> Result<Handle, String> {
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
        let mut buffer = [0u16; 512];
        let tamanho = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), 512) };
        if tamanho == 0 || tamanho as usize >= buffer.len() {
            return Err(format!(
                "sem leitura — não achei o diretório de sistema para carregar a nvml.dll (código {})",
                unsafe { GetLastError() }
            ));
        }
        let diretorio = String::from_utf16_lossy(&buffer[..tamanho as usize]);
        let caminho = caminho_dll_system32(&diretorio, "nvml.dll")
            .ok_or("sem leitura — caminho da nvml.dll inválido")?;
        let modulo = unsafe {
            LoadLibraryExW(
                largo(&caminho).as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if modulo.is_null() {
            Err(format!(
                "sem leitura — nvml.dll não encontrada na System32 (driver NVIDIA ausente? código {})",
                unsafe { GetLastError() }
            ))
        } else {
            Ok(modulo)
        }
    }

    fn abrir_nvml() -> Result<Nvml, String> {
        let modulo = carregar_nvml_system32()?;
        macro_rules! falhar {
            ($msg:expr) => {{
                unsafe { FreeLibrary(modulo) };
                return Err($msg);
            }};
        }
        let iniciar: Option<unsafe extern "system" fn() -> NvmlRet> =
            simbolo(modulo, "nvmlInit_v2").or_else(|| simbolo(modulo, "nvmlInit"));
        let Some(iniciar) = iniciar else {
            falhar!("sem leitura — nvml.dll sem nvmlInit".to_string());
        };
        let codigo = unsafe { iniciar() };
        if codigo != 0 {
            falhar!(format!(
                "sem leitura — NVML recusou iniciar (código {codigo})"
            ));
        }
        let contar: Option<unsafe extern "system" fn(*mut u32) -> NvmlRet> =
            simbolo(modulo, "nvmlDeviceGetCount_v2")
                .or_else(|| simbolo(modulo, "nvmlDeviceGetCount"));
        let pegar: Option<unsafe extern "system" fn(u32, *mut usize) -> NvmlRet> =
            simbolo(modulo, "nvmlDeviceGetHandleByIndex_v2")
                .or_else(|| simbolo(modulo, "nvmlDeviceGetHandleByIndex"));
        let (Some(contar), Some(pegar)) = (contar, pegar) else {
            falhar!("sem leitura — NVML sem lista de aparelhos".to_string());
        };
        let mut quantidade: u32 = 0;
        if unsafe { contar(&mut quantidade) } != 0 || quantidade == 0 {
            falhar!("sem leitura — NVML não achou GPU NVIDIA".to_string());
        }
        let mut aparelho: usize = 0;
        if unsafe { pegar(0, &mut aparelho) } != 0 || aparelho == 0 {
            falhar!("sem leitura — NVML não abriu a GPU".to_string());
        }
        let nome = {
            let funcao: Option<
                unsafe extern "system" fn(usize, *mut u8, u32) -> NvmlRet,
            > = simbolo(modulo, "nvmlDeviceGetName");
            funcao.and_then(|f| {
                let mut buffer = [0u8; 96];
                if unsafe { f(aparelho, buffer.as_mut_ptr(), buffer.len() as u32) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if texto.is_empty() {
                        None
                    } else {
                        Some(texto)
                    }
                } else {
                    None
                }
            })
        };
        let driver = {
            let funcao: Option<unsafe extern "system" fn(*mut u8, u32) -> NvmlRet> =
                simbolo(modulo, "nvmlSystemGetDriverVersion");
            funcao.and_then(|f| {
                let mut buffer = [0u8; 80];
                if unsafe { f(buffer.as_mut_ptr(), buffer.len() as u32) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if texto.is_empty() {
                        None
                    } else {
                        Some(texto)
                    }
                } else {
                    None
                }
            })
        };
        let memoria_info: Option<unsafe extern "system" fn(usize, *mut [u64; 3]) -> NvmlRet> =
            simbolo(modulo, "nvmlDeviceGetMemoryInfo");
        let vram_total = memoria_info.and_then(|f| {
            let mut info = [0u64; 3]; // total, livre, usada
            if unsafe { f(aparelho, &mut info) } == 0 && info[0] > 0 {
                Some(info[0])
            } else {
                None
            }
        });
        Ok(Nvml {
            modulo,
            aparelho,
            nome,
            driver,
            vram_total,
            temperatura: simbolo(modulo, "nvmlDeviceGetTemperature"),
            utilizacao: simbolo(modulo, "nvmlDeviceGetUtilizationRates"),
            potencia: simbolo(modulo, "nvmlDeviceGetPowerUsage"),
            limite_potencia: simbolo(modulo, "nvmlDeviceGetPowerManagementLimit"),
            memoria_info,
            clock: simbolo(modulo, "nvmlDeviceGetClockInfo"),
            fan: simbolo(modulo, "nvmlDeviceGetFanSpeed"),
            desligar: simbolo(modulo, "nvmlShutdown"),
        })
    }

    impl Nvml {
        fn ler(&self) -> GpuLeitura {
            let mut leitura = GpuLeitura::sem_leitura("");
            leitura.motivo = None;
            leitura.nome = self.nome.clone();
            leitura.driver = self.driver.clone();
            leitura.vram_total = self.vram_total;
            if let Some(f) = self.temperatura {
                let mut temp: u32 = 0;
                // 0 = NVML_TEMPERATURE_GPU
                if unsafe { f(self.aparelho, 0, &mut temp) } == 0 && temp <= 120 {
                    leitura.temp_c = Some(temp as f64);
                }
            }
            if let Some(f) = self.utilizacao {
                let mut uso = [0u32; 2];
                if unsafe { f(self.aparelho, &mut uso) } == 0 {
                    if uso[0] <= 100 {
                        leitura.uso_pct = Some(uso[0] as f64);
                    }
                    if uso[1] <= 100 {
                        leitura.memoria_uso_pct = Some(uso[1] as f64);
                    }
                }
            }
            if let Some(f) = self.potencia {
                let mut mw: u32 = 0;
                if unsafe { f(self.aparelho, &mut mw) } == 0 && mw <= 2_000_000 {
                    leitura.watts = Some(mw as f64 / 1000.0);
                }
            }
            if let Some(f) = self.limite_potencia {
                let mut mw: u32 = 0;
                if unsafe { f(self.aparelho, &mut mw) } == 0 && mw > 0 && mw <= 2_000_000 {
                    leitura.limite_watts = Some(mw as f64 / 1000.0);
                }
            }
            if let Some(f) = self.memoria_info {
                let mut info = [0u64; 3];
                if unsafe { f(self.aparelho, &mut info) } == 0 && info[0] > 0 {
                    leitura.vram_total = Some(info[0]);
                    leitura.vram_usada = Some(info[2].min(info[0]));
                }
            }
            if let Some(f) = self.clock {
                let mut mhz: u32 = 0;
                // 0 = gráfico, 2 = memória
                if unsafe { f(self.aparelho, 0, &mut mhz) } == 0 && mhz > 0 {
                    leitura.clock_grafico_mhz = Some(mhz);
                }
                let mut mhz_mem: u32 = 0;
                if unsafe { f(self.aparelho, 2, &mut mhz_mem) } == 0 && mhz_mem > 0 {
                    leitura.clock_memoria_mhz = Some(mhz_mem);
                }
            }
            if let Some(f) = self.fan {
                let mut pct: u32 = 0;
                if unsafe { f(self.aparelho, &mut pct) } == 0 && pct <= 100 {
                    leitura.fan_pct = Some(pct as f64);
                }
            }
            if leitura.temp_c.is_none() && leitura.uso_pct.is_none() {
                leitura.motivo =
                    Some("sem leitura — a NVML abriu, mas a GPU não respondeu".into());
            }
            leitura
        }
    }

    // ---------------- rede (GetIfTable2) ----------------

    struct RedeBruta {
        nome: String,
        descricao: String,
        indice: u32,
        down_total: u64,
        up_total: u64,
        link_bps: Option<u64>,
    }

    fn rede_bruta() -> Vec<RedeBruta> {
        use windows_sys::Win32::NetworkManagement::IpHelper::{
            FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
        };
        let mut tabela: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let codigo = unsafe { GetIfTable2(&mut tabela) };
        if codigo != 0 || tabela.is_null() {
            return Vec::new();
        }
        let mut lista = Vec::new();
        unsafe {
            let quantidade = (*tabela).NumEntries as usize;
            let linhas = std::ptr::addr_of!((*tabela).Table) as *const MIB_IF_ROW2;
            for i in 0..quantidade.min(512) {
                let linha = &*linhas.add(i);
                // OperStatus 1 = ativa; Type 24 = loopback (fora).
                if linha.OperStatus != 1 || linha.Type == 24 {
                    continue;
                }
                let nome = texto_de_largo(&linha.Alias);
                if nome.is_empty() {
                    continue;
                }
                let link = linha.ReceiveLinkSpeed;
                lista.push(RedeBruta {
                    nome,
                    descricao: texto_de_largo(&linha.Description),
                    indice: linha.InterfaceIndex,
                    down_total: linha.InOctets,
                    up_total: linha.OutOctets,
                    link_bps: if link == 0 || link == u64::MAX {
                        None
                    } else {
                        Some(link)
                    },
                });
            }
            FreeMibTable(tabela as *const c_void);
        }
        lista
    }

    // ---------------- processos ----------------

    struct ProcessoBruto {
        nome: String,
        pid: u32,
        threads: u32,
        tempo_cpu: Option<u64>, // unidades de 100 ns (kernel+user)
        ram_bytes: Option<u64>,
    }

    fn processos_brutos() -> Vec<ProcessoBruto> {
        const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot.is_null() || snapshot == INVALID_HANDLE {
            return Vec::new();
        }
        let mut lista = Vec::new();
        let mut entrada = ProcessEntry32W {
            tamanho: std::mem::size_of::<ProcessEntry32W>() as u32,
            uso: 0,
            pid: 0,
            heap_padrao: 0,
            modulo: 0,
            threads: 0,
            pid_pai: 0,
            prioridade: 0,
            flags: 0,
            nome: [0; 260],
        };
        let mut tem = unsafe { Process32FirstW(snapshot, &mut entrada) } != 0;
        while tem {
            let pid = entrada.pid;
            let nome = texto_de_largo(&entrada.nome);
            let (mut tempo_cpu, mut ram_bytes) = (None, None);
            if pid != 0 {
                let processo = unsafe {
                    OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid)
                };
                if !processo.is_null() {
                    let (mut criacao, mut saida, mut kernel, mut user) = (
                        FileTime::default(),
                        FileTime::default(),
                        FileTime::default(),
                        FileTime::default(),
                    );
                    if unsafe {
                        GetProcessTimes(
                            processo,
                            &mut criacao,
                            &mut saida,
                            &mut kernel,
                            &mut user,
                        )
                    } != 0
                    {
                        tempo_cpu = Some(kernel.valor() + user.valor());
                    }
                    let mut contadores = ProcessMemoryCounters {
                        tamanho: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                        falhas_pagina: 0,
                        pico_working_set: 0,
                        working_set: 0,
                        pico_pool_paginado: 0,
                        pool_paginado: 0,
                        pico_pool_nao_paginado: 0,
                        pool_nao_paginado: 0,
                        uso_paginacao: 0,
                        pico_uso_paginacao: 0,
                    };
                    if unsafe {
                        K32GetProcessMemoryInfo(
                            processo,
                            &mut contadores,
                            contadores.tamanho,
                        )
                    } != 0
                    {
                        ram_bytes = Some(contadores.working_set as u64);
                    }
                    unsafe { CloseHandle(processo) };
                }
            }
            if !nome.is_empty() {
                lista.push(ProcessoBruto {
                    nome,
                    pid,
                    threads: entrada.threads,
                    tempo_cpu,
                    ram_bytes,
                });
            }
            entrada.tamanho = std::mem::size_of::<ProcessEntry32W>() as u32;
            tem = unsafe { Process32NextW(snapshot, &mut entrada) } != 0;
            if lista.len() > 2000 {
                break;
            }
        }
        unsafe { CloseHandle(snapshot) };
        lista
    }

    // ---------------- programas instalados ----------------

    pub fn instalados() -> Vec<Instalado> {
        let fontes: [(Handle, &str); 3] = [
            (HKLM, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
            (
                HKLM,
                r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            ),
            (HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        ];
        let mut lista: Vec<Instalado> = Vec::new();
        for (raiz, caminho) in fontes {
            for sub in subchaves(raiz, caminho) {
                let completo = format!(r"{caminho}\{sub}");
                let Some(chave) = abrir_chave(raiz, &completo, KEY_READ | KEY_WOW64_64KEY)
                else {
                    continue;
                };
                if reg_dword_chave(&chave, "SystemComponent") == Some(1) {
                    continue;
                }
                let Some(nome) = reg_texto_chave(&chave, "DisplayName") else {
                    continue;
                };
                let versao = reg_texto_chave(&chave, "DisplayVersion");
                if lista
                    .iter()
                    .any(|i: &Instalado| i.nome == nome && i.versao == versao)
                {
                    continue;
                }
                lista.push(Instalado {
                    nome,
                    versao,
                    editora: reg_texto_chave(&chave, "Publisher"),
                    tamanho_kb: reg_dword_chave(&chave, "EstimatedSize")
                        .map(|v| v as u64)
                        .filter(|v| *v > 0),
                    data: reg_texto_chave(&chave, "InstallDate").map(|d| {
                        // AAAAMMDD -> DD/MM/AAAA quando vem nesse formato.
                        if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) {
                            format!("{}/{}/{}", &d[6..8], &d[4..6], &d[0..4])
                        } else {
                            d
                        }
                    }),
                });
            }
        }
        lista.sort_by(|a, b| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()));
        lista
    }

    // ---------------- iniciar com o Windows (HKCU Run) ----------------

    const CHAVE_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NOME_RUN: &str = "LastroRust";

    pub fn iniciar_windows_ligado() -> bool {
        reg_texto(HKCU, CHAVE_RUN, NOME_RUN).is_some()
    }

    pub fn definir_iniciar_windows(ligado: bool) -> Result<(), String> {
        if ligado {
            let exe = std::env::current_exe()
                .map_err(|e| format!("não achei o próprio executável: {e}"))?;
            let valor = format!("\"{}\"", exe.display());
            let mut chave: Handle = std::ptr::null_mut();
            let codigo = unsafe {
                RegCreateKeyExW(
                    HKCU,
                    largo(CHAVE_RUN).as_ptr(),
                    0,
                    std::ptr::null(),
                    0,
                    KEY_WRITE,
                    std::ptr::null_mut(),
                    &mut chave,
                    std::ptr::null_mut(),
                )
            };
            if codigo != 0 || chave.is_null() {
                return Err(format!(
                    "não consegui abrir a chave de inicialização (código {codigo})"
                ));
            }
            let chave = Chave(chave);
            let dados = largo(&valor);
            let codigo = unsafe {
                RegSetValueExW(
                    chave.0,
                    largo(NOME_RUN).as_ptr(),
                    0,
                    REG_SZ,
                    dados.as_ptr() as *const u8,
                    (dados.len() * 2) as u32,
                )
            };
            if codigo != 0 {
                return Err(format!(
                    "não consegui gravar a inicialização automática (código {codigo})"
                ));
            }
            Ok(())
        } else {
            let Some(chave) = abrir_chave(HKCU, CHAVE_RUN, KEY_WRITE) else {
                return Ok(());
            };
            let codigo = unsafe { RegDeleteValueW(chave.0, largo(NOME_RUN).as_ptr()) };
            // 2 = valor já não existia: tudo bem.
            if codigo != 0 && codigo != 2 {
                return Err(format!(
                    "não consegui remover a inicialização automática (código {codigo})"
                ));
            }
            Ok(())
        }
    }

    // ---------------- coletor com memória entre leituras ----------------

    pub struct Coletor {
        nvml: Option<Nvml>,
        nvml_motivo: Option<String>,
        cpu_anterior: Option<(u64, u64, u64)>, // idle, kernel, user
        rede_anterior: HashMap<u32, (u64, u64, u64, u64)>, // down, up, sessao_down, sessao_up
        rede_instante: Option<Instant>,
        proc_anterior: HashMap<u32, u64>,
        proc_instante: Option<Instant>,
        threads: u32,
    }

    impl Coletor {
        pub fn novo() -> Self {
            let (nvml, nvml_motivo) = match abrir_nvml() {
                Ok(nvml) => {
                    crate::log(&format!(
                        "NVML aberta: {} (driver {})",
                        nvml.nome.clone().unwrap_or_else(|| "?".into()),
                        nvml.driver.clone().unwrap_or_else(|| "?".into())
                    ));
                    (Some(nvml), None)
                }
                Err(motivo) => {
                    crate::log(&format!("GPU sem leitura: {motivo}"));
                    (None, Some(motivo))
                }
            };
            Coletor {
                nvml,
                nvml_motivo,
                cpu_anterior: None,
                rede_anterior: HashMap::new(),
                rede_instante: None,
                proc_anterior: HashMap::new(),
                proc_instante: None,
                threads: threads_logicas().unwrap_or(1),
            }
        }

        fn cpu_pct(&mut self) -> Option<f64> {
            let (mut idle, mut kernel, mut user) = (
                FileTime::default(),
                FileTime::default(),
                FileTime::default(),
            );
            if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
                return None;
            }
            let atual = (idle.valor(), kernel.valor(), user.valor());
            let anterior = self.cpu_anterior.replace(atual)?;
            let d_idle = atual.0.saturating_sub(anterior.0) as f64;
            let d_total = (atual.1.saturating_sub(anterior.1)
                + atual.2.saturating_sub(anterior.2)) as f64;
            if d_total <= 0.0 {
                return None;
            }
            Some(((d_total - d_idle) / d_total * 100.0).clamp(0.0, 100.0))
        }

        pub fn coletar(&mut self) -> Leitura {
            let cpu_pct = self.cpu_pct();
            let (ram_usada, ram_total, ram_pct) = match memoria() {
                Some((usada, total, pct)) => (Some(usada), Some(total), Some(pct)),
                None => (None, None, None),
            };
            let gpu = match &self.nvml {
                Some(nvml) => nvml.ler(),
                None => GpuLeitura::sem_leitura(
                    self.nvml_motivo
                        .as_deref()
                        .unwrap_or("sem leitura — GPU NVIDIA não encontrada"),
                ),
            };

            // Rede: taxas pelo delta dos contadores da interface.
            let agora = Instant::now();
            let dt_rede = self
                .rede_instante
                .map(|antes| agora.duration_since(antes).as_secs_f64())
                .filter(|dt| *dt > 0.05);
            self.rede_instante = Some(agora);
            let mut rede = Vec::new();
            let (mut soma_down, mut soma_up) = (0f64, 0f64);
            let mut tem_taxa = false;
            let (mut sessao_down, mut sessao_up) = (0u64, 0u64);
            for bruta in rede_bruta() {
                let anterior = self.rede_anterior.get(&bruta.indice).copied();
                let (mut s_down, mut s_up) = (0u64, 0u64);
                let (mut down_bps, mut up_bps) = (None, None);
                if let Some((ant_down, ant_up, ant_s_down, ant_s_up)) = anterior {
                    let d_down = bruta.down_total.saturating_sub(ant_down);
                    let d_up = bruta.up_total.saturating_sub(ant_up);
                    s_down = ant_s_down + d_down;
                    s_up = ant_s_up + d_up;
                    if let Some(dt) = dt_rede {
                        down_bps = Some(d_down as f64 / dt);
                        up_bps = Some(d_up as f64 / dt);
                        soma_down += d_down as f64 / dt;
                        soma_up += d_up as f64 / dt;
                        tem_taxa = true;
                    }
                }
                self.rede_anterior.insert(
                    bruta.indice,
                    (bruta.down_total, bruta.up_total, s_down, s_up),
                );
                sessao_down += s_down;
                sessao_up += s_up;
                rede.push(InterfaceRede {
                    nome: bruta.nome,
                    descricao: bruta.descricao,
                    down_bps,
                    up_bps,
                    sessao_down: s_down,
                    sessao_up: s_up,
                    link_bps: bruta.link_bps,
                });
            }

            // Processos: CPU% pelo delta do tempo de CPU.
            let dt_proc = self
                .proc_instante
                .map(|antes| agora.duration_since(antes).as_secs_f64())
                .filter(|dt| *dt > 0.05);
            self.proc_instante = Some(agora);
            let mut processos: Vec<Processo> = Vec::new();
            let mut novo_anterior: HashMap<u32, u64> = HashMap::new();
            for bruto in processos_brutos() {
                let cpu_pct = match (bruto.tempo_cpu, dt_proc) {
                    (Some(tempo), Some(dt)) => {
                        novo_anterior.insert(bruto.pid, tempo);
                        self.proc_anterior.get(&bruto.pid).map(|antes| {
                            // tempo em unidades de 100 ns.
                            let delta_seg = tempo.saturating_sub(*antes) as f64 / 10_000_000.0;
                            (delta_seg / (dt * self.threads as f64) * 100.0)
                                .clamp(0.0, 100.0)
                        })
                    }
                    (Some(tempo), None) => {
                        novo_anterior.insert(bruto.pid, tempo);
                        None
                    }
                    _ => None,
                };
                processos.push(Processo {
                    nome: bruto.nome,
                    pid: bruto.pid,
                    cpu_pct,
                    ram_bytes: bruto.ram_bytes,
                    threads: bruto.threads,
                });
            }
            self.proc_anterior = novo_anterior;

            Leitura {
                cpu_pct,
                ram_pct,
                ram_usada,
                ram_total,
                gpu,
                volumes: volumes(),
                rede,
                rede_down_bps: if tem_taxa { Some(soma_down) } else { None },
                rede_up_bps: if tem_taxa { Some(soma_up) } else { None },
                sessao_down,
                sessao_up,
                processos,
            }
        }
    }
}

// =====================================================================
// Fora do Windows: tudo "sem leitura" (testes da lógica pura)
// =====================================================================

#[cfg(not(windows))]
mod win {
    use super::*;

    pub struct Coletor;

    impl Coletor {
        pub fn novo() -> Self {
            Coletor
        }
        pub fn coletar(&mut self) -> Leitura {
            Leitura {
                cpu_pct: None,
                ram_pct: None,
                ram_usada: None,
                ram_total: None,
                gpu: GpuLeitura::sem_leitura(
                    "sem leitura — coleta de sensores só no Windows",
                ),
                volumes: Vec::new(),
                rede: Vec::new(),
                rede_down_bps: None,
                rede_up_bps: None,
                sessao_down: 0,
                sessao_up: 0,
                processos: Vec::new(),
            }
        }
    }

    pub fn estatico() -> Estatico {
        Estatico {
            cpu_nome: None,
            cpu_nucleos: None,
            cpu_threads: None,
            ram_total: None,
            placa_mae: None,
            sistema_fabricante: None,
            sistema_modelo: None,
            bios: None,
            sistema: None,
            computador: None,
        }
    }

    pub fn instalados() -> Vec<Instalado> {
        Vec::new()
    }

    pub fn iniciar_windows_ligado() -> bool {
        false
    }

    pub fn definir_iniciar_windows(_ligado: bool) -> Result<(), String> {
        Err("só no Windows".into())
    }
}

pub use win::{definir_iniciar_windows, estatico, iniciar_windows_ligado, instalados, Coletor};

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn caminho_dll_so_system32() {
        assert_eq!(
            caminho_dll_system32(r"C:\Windows\System32", "nvml.dll").as_deref(),
            Some(r"C:\Windows\System32\nvml.dll")
        );
        assert_eq!(
            caminho_dll_system32(r"C:\Windows\System32\", "nvml.dll").as_deref(),
            Some(r"C:\Windows\System32\nvml.dll")
        );
        // Nome com caminho, separador ou vazio: recusa (DLL
        // plantada ao lado do portátil nunca entra).
        assert_eq!(caminho_dll_system32(r"C:\Windows\System32", r"..\nvml.dll"), None);
        assert_eq!(caminho_dll_system32(r"C:\Windows\System32", r"C:\nvml.dll"), None);
        assert_eq!(caminho_dll_system32("", "nvml.dll"), None);
        assert_eq!(caminho_dll_system32(r"C:\Windows\System32", "nvml.exe"), None);
    }
}
