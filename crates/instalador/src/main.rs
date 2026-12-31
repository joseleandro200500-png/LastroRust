//! Instalador do Lastro Rust — Edição Leandro.
//!
//! Sem administrador: instala em %LOCALAPPDATA%\Programs\LastroRust,
//! cria atalhos (Menu Iniciar e, se ele quiser, Área de Trabalho),
//! registra em "Aplicativos instalados" (HKCU) e deixa um
//! Desinstalar.exe de verdade (cópia deste instalador chamada com
//! --desinstalar). Com --atualizar (0.5.0, chamado pelo próprio
//! programa no clique "Reiniciar para atualizar") instala por cima
//! sem janela, relança o programa e, se falhar, restaura o backup
//! e deixa um recado para a abertura seguinte. Os dados (%LOCALAPPDATA%\LastroRust: histórico,
//! configurações, log) nunca são tocados na instalação e só são
//! apagados na desinstalação se ele marcar a opção.
//!
//! O LastroRust.exe vai embutido e o SHA-256 dele é conferido
//! antes de gravar e depois de gravar.
//!
//! Endurecimento B3 (0.9.1): instalação transacional (`.novo`
//! conferido → atual vira `.old` → novo entra → `.old` só sai
//! depois de exe, desinstalador, registro e atalhos; erro em
//! qualquer etapa restaura o `.old` e reporta a verdade);
//! `--atualizar` recusa downgrade/igual e valida o `--backup`
//! (caminho esperado, tamanho, PE, versão do recurso e
//! SHA-256 quando informado) antes de tocar em qualquer coisa;
//! desinstalação apaga só arquivos conhecidos, recusa reparse
//! point, só remove atalho/registro/`Run` se apontarem para
//! este programa e termina num ajudante temporário que espera
//! esta janela fechar com prazo, confere o carimbo de geração
//! (`instalacao.id`, anti-corrida de reinstalação) e só anuncia
//! sucesso depois de confirmar a remoção. Caminhos vêm de
//! `SHGetKnownFolderPath`/`GetSystemDirectoryW` (fail-closed,
//! nada de caminho relativo nem `powershell`/`cmd` pelo PATH).

#![cfg_attr(windows, windows_subsystem = "windows")]


// ---------------------------------------------------------------------
// Lógica pura (testável em qualquer sistema)
// ---------------------------------------------------------------------

/// "0.9.1" -> [0, 9, 1]; sufixo "-beta" fica fora do núcleo.
fn analisar_versao(texto: &str) -> Option<Vec<u64>> {
    let nucleo = texto.trim().trim_start_matches(['v', 'V']);
    let nucleo = nucleo.split('-').next().unwrap_or("");
    if nucleo.is_empty() {
        return None;
    }
    let mut partes = Vec::new();
    for parte in nucleo.split('.') {
        if parte.is_empty() || !parte.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        partes.push(parte.parse::<u64>().ok()?);
    }
    Some(partes)
}

fn comparar_versoes(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let (partes_a, partes_b) = (analisar_versao(a)?, analisar_versao(b)?);
    let tamanho = partes_a.len().max(partes_b.len());
    for i in 0..tamanho {
        let x = partes_a.get(i).copied().unwrap_or(0);
        let y = partes_b.get(i).copied().unwrap_or(0);
        if x != y {
            return Some(x.cmp(&y));
        }
    }
    Some(std::cmp::Ordering::Equal)
}

/// Normaliza caminho Windows para comparação: minúsculas, `/`
/// vira `\`, sem prefixo `\\?\`, sem barra final.
fn normalizar_caminho(caminho: &str) -> String {
    let mut texto = caminho.trim().replace('/', "\\").to_ascii_lowercase();
    if let Some(resto) = texto.strip_prefix("\\\\?\\unc\\") {
        texto = format!("\\\\{resto}");
    } else if let Some(resto) = texto.strip_prefix("\\\\?\\") {
        texto = resto.to_string();
    }
    while texto.len() > 3 && texto.ends_with('\\') {
        texto.pop();
    }
    texto
}

fn caminhos_iguais(a: &str, b: &str) -> bool {
    !a.trim().is_empty()
        && !b.trim().is_empty()
        && normalizar_caminho(a) == normalizar_caminho(b)
}

/// Arquivos que a desinstalação pode apagar da pasta de
/// instalação. Qualquer outro nome é desconhecido: fica, e a
/// pasta fica junto (nada de `Remove-Item -Recurse` cego).
fn arquivo_conhecido_instalacao(nome: &str) -> bool {
    matches!(
        nome,
        "LastroRust.exe" | "Desinstalar.exe" | "instalacao.id"
    ) || nome.starts_with("LastroRust.exe.old")
        || nome.starts_with("LastroRust.exe.novo-")
        || nome.starts_with("LastroRust.exe.falhou-")
        || nome.starts_with("LastroRust.exe.quebrado-")
        || nome.starts_with("LastroRust.exe.removendo-")
        || nome.starts_with("Desinstalar.exe.old")
        || nome.starts_with("Desinstalar.exe.novo-")
        || nome.starts_with("Desinstalar.exe.removendo-")
        || nome.starts_with("instalacao.id.old")
        || nome.starts_with("instalacao.id.novo-")
}

/// Entradas conhecidas da pasta de dados (só apagadas na
/// desinstalação se ele marcar "apagar meus dados").
fn entrada_conhecida_dados(nome: &str) -> bool {
    matches!(
        nome,
        "dados.json"
            | "log.txt"
            | "historico.jsonl"
            | "atualizacao-resultado.txt"
            | "desinstalar-pendente.txt"
            | "sensores.log"
            | "atualizacao"
            | "PerfilWebView"
            | "PerfilWebViewInstalador"
            | "sensores"
    ) || (nome.starts_with("historico") && nome.ends_with(".csv"))
}

/// Carimbo de geração válido: 32 hexadecimais (ou o formato
/// legado derivado do hash do desinstalador).
fn geracao_valida(texto: &str) -> bool {
    let texto = texto.trim();
    let hex = texto.strip_prefix("legado-").unwrap_or(texto);
    hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// Extrai o caminho do executável de um valor de registro tipo
/// `"C:\...\LastroRust.exe" --desinstalar` ou `C:\...\exe`.
fn extrair_caminho_comando(valor: &str) -> String {
    let valor = valor.trim();
    if let Some(resto) = valor.strip_prefix('"') {
        if let Some(fim) = resto.find('"') {
            return resto[..fim].to_string();
        }
    }
    valor
        .split(" --")
        .next()
        .unwrap_or(valor)
        .trim()
        .trim_matches('"')
        .to_string()
}

/// Cabeçalho PE minimamente válido (exe truncado não passa).
fn cabecalho_pe_valido(inicio: &[u8], tamanho_total: u64) -> bool {
    if tamanho_total < 4096 || inicio.len() < 64 || &inicio[0..2] != b"MZ" {
        return false;
    }
    let e_lfanew =
        u32::from_le_bytes([inicio[60], inicio[61], inicio[62], inicio[63]])
            as u64;
    e_lfanew + 4 <= tamanho_total
        && e_lfanew + 4 <= inicio.len() as u64
        && &inicio[e_lfanew as usize..e_lfanew as usize + 4] == b"PE\0\0"
}

/// Origem da página embutida — espelho de `src/pagina.rs` do
/// programa (o instalador não depende da biblioteca). O wry
/// carrega o HTML com `NavigateToString`, mas o WebView2
/// reporta a navegação como
/// `data:text/html;charset=utf-8;base64,...`, não `about:blank`:
/// a 0.9.1 recusou a própria página e abriu vazia (regressão
/// corrigida na 0.9.2). Só a URI exata da página gerada nesta
/// sessão passa na navegação, com âncora opcional. No IPC o
/// WebView2 reporta `Source=about:blank` (regressão 0.9.2:
/// botões mortos), então o IPC aceita também `about:blank`
/// — que sozinha não autoriza nada: o nonce de sessão é
/// obrigatório na mensagem, com CSP na página.
fn base64_padrao(dados: &[u8]) -> String {
    const ALFABETO: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut saida = String::with_capacity(dados.len().div_ceil(3) * 4);
    for pedaco in dados.chunks(3) {
        let b = [
            pedaco[0] as u32,
            *pedaco.get(1).unwrap_or(&0) as u32,
            *pedaco.get(2).unwrap_or(&0) as u32,
        ];
        let trio = (b[0] << 16) | (b[1] << 8) | b[2];
        saida.push(ALFABETO[(trio >> 18) as usize & 63] as char);
        saida.push(ALFABETO[(trio >> 12) as usize & 63] as char);
        saida.push(if pedaco.len() > 1 {
            ALFABETO[(trio >> 6) as usize & 63] as char
        } else {
            '='
        });
        saida.push(if pedaco.len() > 2 {
            ALFABETO[trio as usize & 63] as char
        } else {
            '='
        });
    }
    saida
}

fn uri_pagina_embutida(html: &str) -> String {
    format!(
        "data:text/html;charset=utf-8;base64,{}",
        base64_padrao(html.as_bytes())
    )
}

fn origem_pagina_valida(uri: &str, uri_esperada: &str) -> bool {
    if uri == uri_esperada {
        return true;
    }
    match uri.strip_prefix(uri_esperada) {
        Some(fragmento) => match fragmento.strip_prefix('#') {
            Some(ancora) => ancora
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
            None => false,
        },
        None => false,
    }
}

fn origem_ipc_valida(uri: &str, uri_esperada: &str) -> bool {
    if origem_pagina_valida(uri, uri_esperada) {
        return true;
    }
    match uri.strip_prefix("about:blank") {
        Some("") => true,
        Some(fragmento) => match fragmento.strip_prefix('#') {
            Some(ancora) => ancora
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
            None => false,
        },
        None => false,
    }
}

/// Nonce de sessão do IPC do instalador (BCryptGenRandom,
/// hex). Sem ele, nenhum comando da página roda — é ele, e
/// não a origem about:blank, que autoriza.
#[cfg(windows)]
fn gerar_nonce_ipc() -> String {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            algoritmo: *mut std::ffi::c_void,
            buffer: *mut u8,
            tamanho: u32,
            flags: u32,
        ) -> i32;
    }
    let mut bytes = [0u8; 16];
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            0x2, // BCRYPT_USE_SYSTEM_PREFERRED_RNG
        )
    };
    if status != 0 {
        registrar_log(&format!(
            "BCryptGenRandom falhou (status {status:#x}); nonce de reserva"
        ));
        let semente = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0))
            ^ ((std::process::id() as u128) << 64)
            ^ (bytes.as_ptr() as u128);
        let mut estado = semente | 1;
        for byte in bytes.iter_mut() {
            estado ^= estado << 13;
            estado ^= estado >> 7;
            estado ^= estado << 17;
            *byte = (estado >> 64) as u8;
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(windows)]
fn nonce_confere(esperado: &str, recebido: Option<&str>) -> bool {
    let Some(recebido) = recebido else { return false };
    esperado.len() == recebido.len()
        && esperado
            .bytes()
            .zip(recebido.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// Resumo seguro de URI para o log: nunca a URI inteira.
fn resumir_uri_log(uri: &str) -> String {
    let esquema = uri
        .split(':')
        .next()
        .filter(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
        .unwrap_or("sem-esquema");
    let comeco: String = uri.chars().take(80).collect();
    format!("{esquema}: {comeco}… ({} caracteres)", uri.chars().count())
}

#[cfg(not(windows))]
fn main() {
    eprintln!("O instalador do Lastro Rust é para Windows.");
}

#[cfg(windows)]
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::path::{Path, PathBuf};

#[cfg(windows)]
const VERSAO: &str = env!("CARGO_PKG_VERSION");
#[cfg(windows)]
const PROGRAMA: &[u8] = include_bytes!("../../../LastroRust.exe");
#[cfg(windows)]
const HASH_ESPERADO: &str = env!("HASH_PROGRAMA");
#[cfg(windows)]
const SITE_WEBVIEW2: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Pasta conhecida do Windows via `SHGetKnownFolderPath`.
/// Fail-closed: sem caminho absoluto do sistema, erro — nunca
/// caminho relativo nem variável de ambiente adulterável.
#[cfg(windows)]
fn pasta_conhecida(guid: (u32, u16, u16, [u8; 8])) -> Result<PathBuf, String> {
    #[repr(C)]
    struct Guid {
        dados1: u32,
        dados2: u16,
        dados3: u16,
        dados4: [u8; 8],
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHGetKnownFolderPath(
            pasta: *const Guid,
            flags: u32,
            token: *mut std::ffi::c_void,
            caminho: *mut *mut u16,
        ) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoTaskMemFree(memoria: *mut std::ffi::c_void);
    }
    let guid = Guid {
        dados1: guid.0,
        dados2: guid.1,
        dados3: guid.2,
        dados4: guid.3,
    };
    let mut bruto: *mut u16 = std::ptr::null_mut();
    let codigo = unsafe {
        SHGetKnownFolderPath(&guid, 0, std::ptr::null_mut(), &mut bruto)
    };
    if codigo != 0 || bruto.is_null() {
        return Err(format!(
            "não consegui descobrir a pasta do sistema (código {codigo})"
        ));
    }
    let mut tamanho = 0usize;
    while unsafe { *bruto.add(tamanho) } != 0 {
        tamanho += 1;
        if tamanho > 32_768 {
            break;
        }
    }
    let unidades =
        unsafe { std::slice::from_raw_parts(bruto, tamanho) }.to_vec();
    unsafe { CoTaskMemFree(bruto as *mut std::ffi::c_void) };
    let caminho = PathBuf::from(String::from_utf16_lossy(&unidades));
    if caminho.is_absolute() {
        Ok(caminho)
    } else {
        Err("o Windows devolveu uma pasta não absoluta; recusado".into())
    }
}

#[cfg(windows)]
const GUID_LOCAL_APPDATA: (u32, u16, u16, [u8; 8]) = (
    0xF1B3_2785,
    0x6FBA,
    0x4FCF,
    [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
);
#[cfg(windows)]
const GUID_PROGRAMAS_MENU: (u32, u16, u16, [u8; 8]) = (
    0xA77F_5D77,
    0x2E2B,
    0x44C3,
    [0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51],
);
#[cfg(windows)]
const GUID_AREA_TRABALHO: (u32, u16, u16, [u8; 8]) = (
    0xB4BF_CC3A,
    0xDB2C,
    0x424C,
    [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
);

#[cfg(windows)]
fn local_appdata() -> Result<PathBuf, String> {
    pasta_conhecida(GUID_LOCAL_APPDATA)
}

#[cfg(windows)]
fn pasta_instalacao() -> Result<PathBuf, String> {
    Ok(local_appdata()?.join("Programs").join("LastroRust"))
}

/// Mesma regra do app (`pasta_dados_unificada` em
/// `src/atualizacao.rs`): LocalAppData conhecido + `LastroRust`.
/// INTEGRAÇÃO PENDENTE: `src/lib.rs::pasta_dados()` deve adotar
/// a mesma função; no caso normal os caminhos coincidem.
#[cfg(windows)]
fn pasta_dados() -> Result<PathBuf, String> {
    Ok(local_appdata()?.join("LastroRust"))
}

#[cfg(windows)]
fn pasta_dados_texto() -> String {
    pasta_dados()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "%LOCALAPPDATA%\\LastroRust".into())
}

#[cfg(windows)]
fn registrar_log(mensagem: &str) {
    // Sem pasta de dados conhecida não grava em lugar relativo:
    // o log é melhor esforço, a segurança não.
    let Ok(pasta) = pasta_dados() else {
        return;
    };
    let _ = std::fs::create_dir_all(&pasta);
    if let Ok(mut arquivo) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(pasta.join("log.txt"))
    {
        use std::io::Write;
        let _ = writeln!(arquivo, "[instalador] {mensagem}");
        let _ = arquivo.flush();
    }
}

#[cfg(windows)]
fn pasta_menu_iniciar() -> Result<PathBuf, String> {
    pasta_conhecida(GUID_PROGRAMAS_MENU)
}

#[cfg(windows)]
fn pasta_area_trabalho() -> Result<PathBuf, String> {
    // SHGetKnownFolderPath já reflete o redirecionamento
    // (OneDrive etc.); registro só como reserva absoluta.
    if let Ok(pasta) = pasta_conhecida(GUID_AREA_TRABALHO) {
        return Ok(pasta);
    }
    if let Some(caminho) = registro::ler_texto_usuario(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
        "Desktop",
    ) {
        let caminho = PathBuf::from(caminho);
        if caminho.is_absolute() {
            return Ok(caminho);
        }
    }
    Err("não consegui descobrir a Área de Trabalho".into())
}

/// Caminho absoluto dentro do System32 (`GetSystemDirectoryW`).
/// `powershell.exe`/`cmd.exe` NUNCA são procurados no PATH nem
/// na pasta atual — executável plantado ao lado não roda.
#[cfg(windows)]
fn caminho_sistema(relativo: &str) -> Result<PathBuf, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, tamanho: u32) -> u32;
    }
    let mut buffer = vec![0u16; 1024];
    let tamanho =
        unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
    if tamanho == 0 || tamanho as usize >= buffer.len() {
        return Err("não consegui descobrir a pasta do sistema".into());
    }
    buffer.truncate(tamanho as usize);
    let caminho =
        PathBuf::from(String::from_utf16_lossy(&buffer)).join(relativo);
    if caminho.is_absolute() && caminho.exists() {
        Ok(caminho)
    } else {
        Err(format!(
            "executável do sistema não encontrado: {}",
            caminho.display()
        ))
    }
}

#[cfg(windows)]
fn powershell_exe() -> Result<PathBuf, String> {
    caminho_sistema(r"WindowsPowerShell\v1.0\powershell.exe")
}

#[cfg(windows)]
fn cmd_exe() -> Result<PathBuf, String> {
    caminho_sistema("cmd.exe")
}

/// Entropia para nomes aleatórios e carimbo de geração.
#[cfg(windows)]
fn entropia() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut valor = nanos
        ^ ((std::process::id() as u64) << 32)
        ^ CONTADOR.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    valor ^= valor >> 12;
    valor ^= valor << 25;
    valor ^= valor >> 27;
    valor.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

#[cfg(windows)]
fn gravar_exclusivo(caminho: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut arquivo = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(caminho)
        .map_err(|e| format!("gravar {}: {e}", caminho.display()))?;
    arquivo
        .write_all(bytes)
        .and_then(|()| arquivo.sync_all())
        .map_err(|e| format!("gravar {}: {e}", caminho.display()))
}

#[cfg(windows)]
fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(windows)]
fn hash_arquivo(caminho: &Path) -> Option<String> {
    std::fs::read(caminho).ok().map(|b| sha256_hex(&b))
}

/// É junction/symlink (reparse point)? `symlink_metadata` não
/// segue o link; no Windows junction também é symlink aqui.
#[cfg(windows)]
fn eh_reparse(caminho: &Path) -> bool {
    std::fs::symlink_metadata(caminho)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Recusa operar se a pasta (ou o pai imediato) for reparse
/// point — apagar/instalar através de junction atinge o alvo.
#[cfg(windows)]
fn recusar_reparse(pasta: &Path) -> Result<(), String> {
    if eh_reparse(pasta) {
        return Err(format!(
            "{} é um link/junction; recusado por segurança",
            pasta.display()
        ));
    }
    if let Some(pai) = pasta.parent() {
        if eh_reparse(pai) {
            return Err(format!(
                "{} é um link/junction; recusado por segurança",
                pai.display()
            ));
        }
    }
    Ok(())
}

/// Versão do recurso (`FileVersion`) de um exe, via API do
/// Windows. `None` = sem recurso/ilegível (fail-closed).
#[cfg(windows)]
fn versao_recurso_exe(caminho: &Path) -> Option<[u16; 4]> {
    #[repr(C)]
    struct InfoFixa {
        assinatura: u32,
        versao_estrutura: u32,
        versao_arquivo_ms: u32,
        versao_arquivo_ls: u32,
        versao_produto_ms: u32,
        versao_produto_ls: u32,
        mascara_flags: u32,
        flags: u32,
        sistema: u32,
        tipo: u32,
        subtipo: u32,
        data_ms: u32,
        data_ls: u32,
    }
    #[link(name = "version")]
    extern "system" {
        fn GetFileVersionInfoSizeW(arquivo: *const u16, handle: *mut u32) -> u32;
        fn GetFileVersionInfoW(
            arquivo: *const u16,
            handle: u32,
            tamanho: u32,
            dados: *mut std::ffi::c_void,
        ) -> i32;
        fn VerQueryValueW(
            bloco: *const std::ffi::c_void,
            sub_bloco: *const u16,
            buffer: *mut *mut std::ffi::c_void,
            tamanho: *mut u32,
        ) -> i32;
    }
    let largo: Vec<u16> = caminho
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let tamanho =
        unsafe { GetFileVersionInfoSizeW(largo.as_ptr(), std::ptr::null_mut()) };
    if tamanho == 0 || tamanho > 1024 * 1024 {
        return None;
    }
    let mut dados = vec![0u8; tamanho as usize];
    if unsafe {
        GetFileVersionInfoW(
            largo.as_ptr(),
            0,
            tamanho,
            dados.as_mut_ptr() as *mut std::ffi::c_void,
        )
    } == 0
    {
        return None;
    }
    let raiz: Vec<u16> = "\\".encode_utf16().chain(std::iter::once(0)).collect();
    let mut buffer: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut tamanho_buffer: u32 = 0;
    if unsafe {
        VerQueryValueW(
            dados.as_ptr() as *const std::ffi::c_void,
            raiz.as_ptr(),
            &mut buffer,
            &mut tamanho_buffer,
        )
    } == 0
        || buffer.is_null()
        || (tamanho_buffer as usize) < 52
    {
        return None;
    }
    let info = unsafe { &*(buffer as *const InfoFixa) };
    if info.assinatura != 0xFEEF_04BD {
        return None;
    }
    Some([
        (info.versao_arquivo_ms >> 16) as u16,
        (info.versao_arquivo_ms & 0xFFFF) as u16,
        (info.versao_arquivo_ls >> 16) as u16,
        (info.versao_arquivo_ls & 0xFFFF) as u16,
    ])
}

#[cfg(windows)]
fn versao_recurso_texto(caminho: &Path) -> Option<String> {
    versao_recurso_exe(caminho)
        .map(|v| format!("{}.{}.{}", v[0], v[1], v[2]))
}

/// Exe válido para rollback/recuperação: PE íntegro e tamanho
/// plausível (truncado não passa). A versão do recurso é
/// conferida à parte onde ela importa.
#[cfg(windows)]
fn exe_valido(caminho: &Path) -> bool {
    use std::io::Read;
    let Ok(mut arquivo) = std::fs::File::open(caminho) else {
        return false;
    };
    let tamanho = arquivo.metadata().map(|m| m.len()).unwrap_or(0);
    let mut inicio = vec![0u8; 4096];
    let lidos = arquivo.read(&mut inicio).unwrap_or(0);
    inicio.truncate(lidos);
    tamanho >= 100_000 && cabecalho_pe_valido(&inicio, tamanho)
}

#[cfg(windows)]
fn programa_aberto() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenMutexW(acesso: u32, herdar: i32, nome: *const u16) -> *mut std::ffi::c_void;
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    // O programa 0.9.1+ segura Global\ (com reserva Local\);
    // versões antigas seguravam o nome puro da sessão. Testar
    // os três, senão o instalador não enxerga o app aberto.
    for nome_texto in [
        "Global\\LastroRust-Edicao-Leandro",
        "Local\\LastroRust-Edicao-Leandro",
        "LastroRust-Edicao-Leandro",
    ] {
        let nome: Vec<u16> = nome_texto
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe { OpenMutexW(SYNCHRONIZE, 0, nome.as_ptr()) };
        if !handle.is_null() {
            unsafe { CloseHandle(handle) };
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn criar_atalho(destino_lnk: &Path, alvo: &Path) -> Result<(), String> {
    if let Some(pasta) = destino_lnk.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("atalho: {e}"))?;
    }
    // Caminhos via ambiente, nunca interpolados no script: o
    // escape de apóstrofo não cobre aspas tipográficas (‘ ’ ‚ ‛),
    // que o PowerShell 5.1 também aceita como delimitador.
    // WScript.Shell cria o .lnk; IconLocation aponta para o exe,
    // então o ícone embutido aparece no atalho.
    let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:LASTRO_DESTINO);\
                  $s.TargetPath=$env:LASTRO_ALVO;\
                  $s.WorkingDirectory=$env:LASTRO_PASTA;\
                  $s.IconLocation=\"$($env:LASTRO_ALVO),0\";\
                  $s.Description='Lastro Rust — monitor de hardware (Edição Leandro)';\
                  $s.Save()";
    let status = std::process::Command::new(powershell_exe()?)
        .env("LASTRO_DESTINO", destino_lnk)
        .env("LASTRO_ALVO", alvo)
        .env("LASTRO_PASTA", alvo.parent().unwrap_or(alvo))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .status()
        .map_err(|e| format!("atalho: {e}"))?;
    if status.success() && destino_lnk.exists() {
        Ok(())
    } else {
        Err(format!(
            "não consegui criar o atalho {}",
            destino_lnk.display()
        ))
    }
}


/// Alvo atual de um atalho `.lnk`, lido pelo WScript.Shell.
/// `None` = não consegui ler (quem chama NÃO apaga no escuro).
#[cfg(windows)]
fn alvo_atalho(destino_lnk: &Path) -> Option<PathBuf> {
    // Caminho via ambiente, mesmo motivo de `criar_atalho`.
    let script =
        "(New-Object -ComObject WScript.Shell).CreateShortcut($env:LASTRO_DESTINO).TargetPath";
    let saida = std::process::Command::new(powershell_exe().ok()?)
        .env("LASTRO_DESTINO", destino_lnk)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout).trim().to_string();
    if texto.is_empty() {
        None
    } else {
        Some(PathBuf::from(texto))
    }
}

/// Só remove o atalho se ele apontar para este programa.
/// Devolve aviso quando mantém um atalho alheio/ilegível.
#[cfg(windows)]
fn remover_atalho_se_aponta(destino_lnk: &Path, exe: &Path) -> Option<String> {
    if !destino_lnk.exists() {
        return None;
    }
    match alvo_atalho(destino_lnk) {
        Some(alvo)
            if caminhos_iguais(
                &alvo.display().to_string(),
                &exe.display().to_string(),
            ) =>
        {
            match std::fs::remove_file(destino_lnk) {
                Ok(()) if !destino_lnk.exists() => None,
                _ => Some(format!(
                    "não consegui remover o atalho {}",
                    destino_lnk.display()
                )),
            }
        }
        Some(alvo) => Some(format!(
            "atalho {} aponta para {} (não é este programa); mantido",
            destino_lnk.display(),
            alvo.display()
        )),
        None => Some(format!(
            "não consegui ler o alvo do atalho {}; mantido",
            destino_lnk.display()
        )),
    }
}

#[cfg(windows)]
struct Opcoes {
    area_trabalho: bool,
    menu_iniciar: bool,
    abrir_depois: bool,
}

/// Uma troca de arquivo dentro da transação de instalação.
#[cfg(windows)]
struct Troca {
    destino: PathBuf,
    antigo: PathBuf,
    anterior: Option<PathBuf>,
    existia: bool,
    trocou: bool,
}

/// `destino` atual vira `.old`, o `.novo` entra no lugar. Um
/// `.old` pré-existente é guardado à parte (`.old.anterior-*`)
/// e só descartado no commit — nunca apagado antes da troca.
#[cfg(windows)]
fn trocar_arquivo(destino: &Path, novo: &Path) -> Result<Troca, String> {
    let antigo = destino.with_extension(format!(
        "{}.old",
        destino
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default()
    ));
    // Para instalacao.id o .old é instalacao.id.old (with_extension
    // trocaria o .id); monta pelo nome completo.
    let antigo = if destino.file_name().map(|n| n == "instalacao.id").unwrap_or(false) {
        destino.with_file_name("instalacao.id.old")
    } else {
        antigo
    };
    let mut troca = Troca {
        destino: destino.to_path_buf(),
        antigo: antigo.clone(),
        anterior: None,
        existia: destino.exists(),
        trocou: false,
    };
    if antigo.exists() {
        let guardado = destino.with_file_name(format!(
            "{}.old.anterior-{:016x}",
            destino
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            entropia()
        ));
        std::fs::rename(&antigo, &guardado).map_err(|e| {
            format!("guardar backup anterior de {}: {e}", destino.display())
        })?;
        troca.anterior = Some(guardado);
    }
    if troca.existia {
        if let Err(erro) = std::fs::rename(destino, &antigo) {
            // Nada trocou; devolve o .old anterior ao lugar.
            if let Some(guardado) = &troca.anterior {
                let _ = std::fs::rename(guardado, &antigo);
            }
            return Err(format!(
                "guardar {} atual como backup: {erro}",
                destino.display()
            ));
        }
    }
    if let Err(erro) = std::fs::rename(novo, destino) {
        // Restaura o atual na hora; o erro diz a verdade.
        let restaurou = !troca.existia
            || std::fs::rename(&antigo, destino).is_ok();
        if restaurou {
            if let Some(guardado) = &troca.anterior {
                let _ = std::fs::rename(guardado, &antigo);
            }
        }
        return Err(if restaurou {
            format!(
                "colocar {} novo no lugar: {erro} (o atual foi restaurado)",
                destino.display()
            )
        } else {
            format!(
                "colocar {} novo no lugar: {erro} E restaurar o backup \
                 também falhou; backup em {}",
                destino.display(),
                antigo.display()
            )
        });
    }
    troca.trocou = true;
    Ok(troca)
}

/// Desfaz uma troca: novo sai para `.falhou-*`, `.old` volta.
/// Instalação nova (sem anterior): o arquivo novo é removido.
#[cfg(windows)]
fn desfazer_troca(troca: &Troca) -> Result<(), String> {
    if !troca.trocou {
        return Ok(());
    }
    if troca.existia {
        let falhou = troca.destino.with_file_name(format!(
            "{}.falhou-{:016x}",
            troca
                .destino
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            entropia()
        ));
        if troca.destino.exists() {
            std::fs::rename(&troca.destino, &falhou).map_err(|e| {
                format!("afastar {} novo: {e}", troca.destino.display())
            })?;
        }
        std::fs::rename(&troca.antigo, &troca.destino).map_err(|e| {
            format!(
                "restaurar {} do backup {}: {e}",
                troca.destino.display(),
                troca.antigo.display()
            )
        })?;
        let _ = std::fs::remove_file(&falhou);
    } else if troca.destino.exists() {
        std::fs::remove_file(&troca.destino).map_err(|e| {
            format!("remover {} novo: {e}", troca.destino.display())
        })?;
    }
    if let Some(guardado) = &troca.anterior {
        if !troca.antigo.exists() {
            let _ = std::fs::rename(guardado, &troca.antigo);
        }
    }
    Ok(())
}

/// Commit da troca: só agora os backups saem. Falha ao apagar
/// (arquivo em uso) vira aviso, não desfaz a instalação boa.
#[cfg(windows)]
fn confirmar_troca(troca: &Troca, avisos: &mut Vec<String>) {
    for caminho in [&troca.antigo].into_iter().chain(troca.anterior.iter()) {
        if caminho.exists() && std::fs::remove_file(caminho).is_err() {
            avisos.push(format!(
                "backup antigo {} não pôde ser removido agora; ele fica \
                 e sai numa próxima instalação",
                caminho.display()
            ));
        }
    }
}

#[cfg(windows)]
fn ler_geracao(pasta: &Path) -> Option<String> {
    let texto = std::fs::read_to_string(pasta.join("instalacao.id")).ok()?;
    for linha in texto.lines() {
        if let Some(valor) = linha.trim().strip_prefix("geracao=") {
            let valor = valor.trim().to_string();
            if geracao_valida(&valor) {
                return Some(valor);
            }
            return None;
        }
    }
    None
}

/// Geração de instalação legada (sem `instalacao.id`, versões
/// anteriores): derivada do hash do desinstalador presente. Se
/// uma reinstalação nova gravar `instalacao.id`, a geração
/// muda e a limpeza pendente aborta.
#[cfg(windows)]
fn geracao_legada(pasta: &Path) -> Option<String> {
    hash_arquivo(&pasta.join("Desinstalar.exe"))
        .map(|hash| format!("legado-{}", &hash[..32]))
}

#[cfg(windows)]
fn instalar(opcoes: &Opcoes, progresso: &dyn Fn(&str, u32)) -> Result<(PathBuf, Vec<String>), String> {
    registrar_log(&format!(
        "instalação transacional iniciada (versão {VERSAO}, área={}, menu={})",
        opcoes.area_trabalho, opcoes.menu_iniciar
    ));
    if programa_aberto() {
        registrar_log("instalação adiada: Lastro Rust aberto");
        return Err(
            "O Lastro Rust está aberto. Feche a janela dele e tente instalar de novo."
                .into(),
        );
    }
    progresso("Conferindo o programa embutido (SHA-256)…", 5);
    let hash = sha256_hex(PROGRAMA);
    if HASH_ESPERADO.is_empty() || hash != HASH_ESPERADO {
        let erro = format!(
            "o programa embutido no instalador não confere (SHA-256 \
             esperado {HASH_ESPERADO}, calculado {hash}). Baixe o instalador de novo."
        );
        registrar_log(&format!("ERRO: {erro}"));
        return Err(erro);
    }
    let pasta = pasta_instalacao()?;
    recusar_reparse(&pasta)?;
    progresso("Criando a pasta de instalação…", 12);
    std::fs::create_dir_all(&pasta)
        .map_err(|e| format!("não consegui criar {}: {e}", pasta.display()))?;
    recusar_reparse(&pasta)?;

    let exe = pasta.join("LastroRust.exe");
    let desinstalar_exe = pasta.join("Desinstalar.exe");
    let id_arquivo = pasta.join("instalacao.id");
    let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    let eu_canonico = std::fs::canonicalize(&eu).unwrap_or_else(|_| eu.clone());
    let desinst_canonico =
        std::fs::canonicalize(&desinstalar_exe).unwrap_or_else(|_| desinstalar_exe.clone());
    let sou_o_desinstalador = caminhos_iguais(
        &eu_canonico.display().to_string(),
        &desinst_canonico.display().to_string(),
    );
    let mut avisos: Vec<String> = Vec::new();
    if sou_o_desinstalador {
        avisos.push(
            "instalando a partir do próprio Desinstalar.exe: ele não foi \
             substituído nesta rodada"
                .into(),
        );
    }

    // Etapa 1: gravar os `.novo-*` exclusivos e conferir hashes.
    // Nada do que está instalado é tocado ainda.
    progresso("Copiando o Lastro Rust…", 30);
    let exe_novo = pasta.join(format!("LastroRust.exe.novo-{:016x}", entropia()));
    let resultado_etapas = (|| -> Result<Vec<Troca>, String> {
        gravar_exclusivo(&exe_novo, PROGRAMA)?;
        if hash_arquivo(&exe_novo).as_deref() != Some(HASH_ESPERADO) {
            return Err(
                "a cópia gravada não conferiu no SHA-256; nada foi \
                 instalado. Tente de novo (pode ser antivírus ou disco \
                 com problema)."
                    .into(),
            );
        }
        let mut trocas: Vec<Troca> = Vec::new();
        let desinst_novo = if sou_o_desinstalador {
            None
        } else {
            progresso("Preparando o desinstalador…", 42);
            let bytes_eu = std::fs::read(&eu)
                .map_err(|e| format!("ler o instalador atual: {e}"))?;
            let caminho =
                pasta.join(format!("Desinstalar.exe.novo-{:016x}", entropia()));
            gravar_exclusivo(&caminho, &bytes_eu)?;
            if hash_arquivo(&caminho).as_deref()
                != Some(sha256_hex(&bytes_eu).as_str())
            {
                let _ = std::fs::remove_file(&caminho);
                return Err(
                    "a cópia do desinstalador não conferiu no SHA-256; \
                     nada foi instalado"
                        .into(),
                );
            }
            Some(caminho)
        };
        let geracao = format!("{:016x}{:016x}", entropia(), entropia());
        let id_novo =
            pasta.join(format!("instalacao.id.novo-{:016x}", entropia()));
        gravar_exclusivo(
            &id_novo,
            format!("geracao={geracao}\nversao={VERSAO}\n").as_bytes(),
        )?;

        // Etapa 2: trocas (atual → .old, novo → lugar). Falha
        // em qualquer troca desfaz as anteriores na hora.
        progresso("Instalando o programa…", 55);
        let tentar_trocas = |trocas: &mut Vec<Troca>| -> Result<(), String> {
            trocas.push(trocar_arquivo(&exe, &exe_novo)?);
            if let Some(desinst_novo) = &desinst_novo {
                trocas.push(trocar_arquivo(&desinstalar_exe, desinst_novo)?);
            }
            trocas.push(trocar_arquivo(&id_arquivo, &id_novo)?);
            Ok(())
        };
        if let Err(erro) = tentar_trocas(&mut trocas) {
            if let Some(desinst_novo) = &desinst_novo {
                let _ = std::fs::remove_file(desinst_novo);
            }
            let _ = std::fs::remove_file(&id_novo);
            let mut problemas = Vec::new();
            for troca in trocas.iter().rev() {
                if let Err(problema) = desfazer_troca(troca) {
                    problemas.push(problema);
                }
            }
            return Err(if problemas.is_empty() {
                format!("{erro}; a versão anterior foi restaurada")
            } else {
                format!(
                    "{erro}; rollback com problema: {}",
                    problemas.join("; ")
                )
            });
        }
        Ok(trocas)
    })();
    let trocas = match resultado_etapas {
        Ok(trocas) => trocas,
        Err(erro) => {
            let _ = std::fs::remove_file(&exe_novo);
            registrar_log(&format!("ERRO na instalação (nada trocado): {erro}"));
            return Err(erro);
        }
    };

    // A partir daqui, erro em qualquer etapa desfaz as trocas.
    let desfazer_tudo = |trocas: &[Troca]| -> Vec<String> {
        let mut problemas = Vec::new();
        for troca in trocas.iter().rev() {
            if let Err(problema) = desfazer_troca(troca) {
                problemas.push(problema);
            }
        }
        problemas
    };
    let registro_anterior = registro::ler_campo("DisplayVersion");
    let mut atalhos_novos: Vec<PathBuf> = Vec::new();
    let etapas_finais = (|| -> Result<(), String> {
        if opcoes.menu_iniciar {
            progresso("Criando atalho no Menu Iniciar…", 68);
            let atalho = pasta_menu_iniciar()?.join("Lastro Rust.lnk");
            let existia = atalho.exists();
            criar_atalho(&atalho, &exe)?;
            if !existia {
                atalhos_novos.push(atalho);
            }
        }
        if opcoes.area_trabalho {
            progresso("Criando atalho na Área de Trabalho…", 78);
            let atalho = pasta_area_trabalho()?.join("Lastro Rust.lnk");
            let existia = atalho.exists();
            criar_atalho(&atalho, &exe)?;
            if !existia {
                atalhos_novos.push(atalho);
            }
        }
        progresso("Registrando no Windows…", 88);
        let tamanho_instalador =
            std::fs::metadata(&eu).map(|m| m.len()).unwrap_or(0);
        let tamanho_kb =
            ((PROGRAMA.len() as u64 + tamanho_instalador) / 1024) as u32;
        registro::registrar_aplicativo(&pasta, tamanho_kb)
    })();
    if let Err(erro) = etapas_finais {
        // Registro pode ter ficado parcial: volta ao anterior ou
        // remove só se apontar para cá.
        match &registro_anterior {
            Some(versao_anterior) => {
                let _ = registro::registrar_aplicativo_versao(
                    &pasta,
                    0,
                    versao_anterior,
                );
            }
            None => {
                let _ = registro::remover_aplicativo_se_aponta(&pasta);
            }
        }
        // Atalho criado nesta rodada só sai se for instalação
        // nova; numa atualização ele aponta para o mesmo exe
        // (que volta a ser o antigo) e continua válido.
        let era_instalacao_nova = !trocas.first().map(|t| t.existia).unwrap_or(false);
        if era_instalacao_nova {
            for atalho in &atalhos_novos {
                let _ = remover_atalho_se_aponta(atalho, &exe);
            }
        }
        let problemas = desfazer_tudo(&trocas);
        registrar_log(&format!(
            "ERRO na instalação: {erro}; rollback problemas={problemas:?}"
        ));
        return Err(if problemas.is_empty() {
            format!(
                "a instalação falhou ({erro}); a versão anterior foi \
                 restaurada e continua funcionando"
            )
        } else {
            format!(
                "a instalação falhou ({erro}) e o rollback também teve \
                 problema: {}. Confira a pasta {}",
                problemas.join("; "),
                pasta.display()
            )
        });
    }

    // Commit: só agora os `.old` saem, e uma limpeza de
    // desinstalação pendente é cancelada (reinstalou).
    for troca in &trocas {
        confirmar_troca(troca, &mut avisos);
    }
    if let Ok(dados) = pasta_dados() {
        let pendente = dados.join("desinstalar-pendente.txt");
        if pendente.exists() {
            let _ = std::fs::remove_file(&pendente);
            registrar_log("limpeza de desinstalação pendente cancelada (reinstalação)");
        }
    }
    progresso("Concluído!", 100);
    registrar_log(&format!(
        "instalação concluída com sucesso em {} (avisos={})",
        exe.display(),
        avisos.len()
    ));
    Ok((exe, avisos))
}

/// Desinstalação em duas fases (B3): esta janela remove só
/// arquivos conhecidos (renomeando antes, para poder voltar
/// atrás), registro/atalhos/`Run` apenas se apontarem para
/// este programa; um ajudante temporário espera esta janela
/// fechar (prazo), confere o carimbo de geração e só então
/// remove `Desinstalar.exe`/`instalacao.id` (e os dados, se
/// marcado), confirmando antes de anunciar sucesso.
#[cfg(windows)]
fn desinstalar(apagar_dados: bool, progresso: &dyn Fn(&str, u32)) -> Result<String, String> {
    registrar_log(&format!(
        "desinstalação iniciada (apagar_dados={apagar_dados})"
    ));
    if programa_aberto() {
        registrar_log("desinstalação adiada: Lastro Rust aberto");
        return Err(
            "O Lastro Rust está aberto. Feche a janela dele e tente desinstalar de novo."
                .into(),
        );
    }
    let pasta = pasta_instalacao()?;
    if !pasta.exists() {
        return Err(format!(
            "não achei a instalação em {}; nada foi removido",
            pasta.display()
        ));
    }
    recusar_reparse(&pasta)?;
    let exe = pasta.join("LastroRust.exe");
    let geracao = match ler_geracao(&pasta) {
        Some(geracao) => geracao,
        None if pasta.join("instalacao.id").exists() => {
            return Err(
                "o carimbo de geração da instalação está ilegível; \
                 desinstalação recusada por segurança (nada removido)"
                    .into(),
            );
        }
        None => geracao_legada(&pasta).ok_or(
            "não achei o desinstalador da instalação; nada foi removido",
        )?,
    };

    // Inventário: conhecido sai, desconhecido fica (e é dito).
    let mut conhecidos: Vec<PathBuf> = Vec::new();
    let mut desconhecidos: Vec<String> = Vec::new();
    let entradas = std::fs::read_dir(&pasta)
        .map_err(|e| format!("ler a pasta de instalação: {e}"))?;
    for entrada in entradas.flatten() {
        let nome = entrada.file_name().to_string_lossy().to_string();
        let tipo = entrada.file_type().ok();
        let eh_arquivo = tipo.map(|t| t.is_file() && !t.is_symlink()).unwrap_or(false);
        if eh_arquivo && arquivo_conhecido_instalacao(&nome) {
            conhecidos.push(entrada.path());
        } else {
            desconhecidos.push(nome);
        }
    }

    // Fase 1a: renomear os conhecidos (exceto o desinstalador e
    // o carimbo, que o ajudante remove) — se algo estiver
    // travado, volta tudo e nada foi removido.
    progresso("Removendo o programa…", 30);
    let mut renomeados: Vec<(PathBuf, PathBuf)> = Vec::new();
    for caminho in &conhecidos {
        let nome = caminho
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if nome == "Desinstalar.exe" || nome == "instalacao.id" {
            continue;
        }
        let temporario = pasta.join(format!("{nome}.removendo-{:016x}", entropia()));
        if let Err(erro) = std::fs::rename(caminho, &temporario) {
            for (original, temporario) in renomeados.iter().rev() {
                let _ = std::fs::rename(temporario, original);
            }
            return Err(format!(
                "não consegui remover {nome} ({erro}); nada foi \
                 desinstalado. Feche o programa e tente de novo."
            ));
        }
        renomeados.push((caminho.clone(), temporario));
    }

    // Fase 1b: registro, atalhos e Run — só se apontarem para cá.
    let mut avisos: Vec<String> = Vec::new();
    progresso("Removendo o registro do Windows…", 50);
    avisos.extend(registro::remover_aplicativo_se_aponta(&pasta));
    avisos.extend(registro::remover_run_se_aponta(&exe));
    progresso("Removendo atalhos…", 62);
    if let Ok(menu) = pasta_menu_iniciar() {
        if let Some(aviso) =
            remover_atalho_se_aponta(&menu.join("Lastro Rust.lnk"), &exe)
        {
            avisos.push(aviso);
        }
    }
    if let Ok(area) = pasta_area_trabalho() {
        if let Some(aviso) =
            remover_atalho_se_aponta(&area.join("Lastro Rust.lnk"), &exe)
        {
            avisos.push(aviso);
        }
    }

    // Fase 1c: apagar os renomeados e confirmar.
    progresso("Apagando arquivos…", 74);
    for (original, temporario) in &renomeados {
        let apagou = std::fs::remove_file(temporario).is_ok()
            && !temporario.exists();
        if !apagou {
            avisos.push(format!(
                "não consegui apagar {} agora; ele ficou como {}",
                original.display(),
                temporario.display()
            ));
        }
    }
    if !desconhecidos.is_empty() {
        avisos.push(format!(
            "arquivos desconhecidos mantidos na pasta: {}",
            desconhecidos.join(", ")
        ));
    }

    // Dados: carimbo com a geração para o ajudante conferir.
    let mut apagar_dados_efetivo = apagar_dados;
    if apagar_dados {
        match pasta_dados() {
            Ok(dados) if recusar_reparse(&dados).is_ok() => {
                let _ = std::fs::create_dir_all(&dados);
                let carimbo = dados.join("desinstalar-pendente.txt");
                let temporario = dados.join(format!(
                    "desinstalar-pendente.txt.novo-{:016x}",
                    entropia()
                ));
                let gravou = gravar_exclusivo(
                    &temporario,
                    format!("geracao={geracao}\n").as_bytes(),
                )
                .is_ok()
                    && (std::fs::rename(&temporario, &carimbo).is_ok()
                        || (std::fs::remove_file(&carimbo).is_ok()
                            && std::fs::rename(&temporario, &carimbo).is_ok()));
                if !gravou {
                    apagar_dados_efetivo = false;
                    avisos.push(
                        "não consegui marcar os dados para remoção; eles \
                         foram mantidos"
                            .into(),
                    );
                }
            }
            _ => {
                apagar_dados_efetivo = false;
                avisos.push(
                    "pasta de dados não conferiu (link/junction ou \
                     indisponível); dados mantidos"
                        .into(),
                );
            }
        }
    }

    // Fase 2: ajudante temporário (cópia deste instalador).
    progresso("Preparando a remoção final…", 88);
    let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    let bytes_eu =
        std::fs::read(&eu).map_err(|e| format!("ler o desinstalador: {e}"))?;
    let temporarios = pasta_temporarios()?;
    let ajudante = temporarios.join(format!(
        "LastroRust-Limpeza-{:016x}.exe",
        entropia()
    ));
    gravar_exclusivo(&ajudante, &bytes_eu)?;
    let mut comando = std::process::Command::new(&ajudante);
    comando
        .arg("--limpeza-final")
        .arg("--geracao")
        .arg(&geracao)
        .arg("--aguardar-pid")
        .arg(std::process::id().to_string());
    if apagar_dados_efetivo {
        comando.arg("--apagar-dados");
    }
    comando.spawn().map_err(|e| {
        format!(
            "o programa foi removido, mas não consegui lançar a remoção \
             final ({e}). Apague manualmente {} depois de fechar esta janela.",
            pasta.join("Desinstalar.exe").display()
        )
    })?;
    progresso("Quase lá…", 100);
    registrar_log(&format!(
        "desinstalação fase 1 concluída; ajudante lançado (avisos={})",
        avisos.len()
    ));
    let mut mensagem = String::from(
        "Programa, atalhos e registro removidos.\n\nFeche esta janela: \
         a remoção final do desinstalador acontece em seguida e uma \
         confirmação aparece na tela. Se você reinstalar antes, a \
         remoção final é cancelada sozinha.",
    );
    if apagar_dados_efetivo {
        mensagem.push_str("\nTeus dados também serão apagados nessa etapa final.");
    } else {
        mensagem.push_str(&format!(
            "\nTeus dados (histórico e configurações) ficam em:\n{}",
            pasta_dados_texto()
        ));
    }
    if !avisos.is_empty() {
        mensagem.push_str(&format!("\n\nAvisos:\n{}", avisos.join("\n")));
    }
    Ok(mensagem)
}

#[cfg(windows)]
fn pasta_temporarios() -> Result<PathBuf, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTempPathW(tamanho: u32, buffer: *mut u16) -> u32;
    }
    let mut buffer = vec![0u16; 1024];
    let tamanho =
        unsafe { GetTempPathW(buffer.len() as u32, buffer.as_mut_ptr()) };
    if tamanho == 0 || tamanho as usize >= buffer.len() {
        return Err("não consegui descobrir a pasta temporária".into());
    }
    buffer.truncate(tamanho as usize);
    let caminho = PathBuf::from(String::from_utf16_lossy(&buffer));
    if caminho.is_absolute() {
        Ok(caminho)
    } else {
        Err("pasta temporária não absoluta; recusado".into())
    }
}

/// Apaga uma entrada conhecida dos dados (arquivo ou pasta
/// conhecida), recusando reparse em qualquer nível. Devolve os
/// nomes que ficaram (desconhecidos dentro de pasta conhecida
/// não existem: o conteúdo dela é do programa; junction dentro
/// dela fica e é reportada).
#[cfg(windows)]
fn apagar_entrada_dados(caminho: &Path, ficaram: &mut Vec<String>) {
    if eh_reparse(caminho) {
        ficaram.push(format!("{} (link/junction, mantido)", caminho.display()));
        return;
    }
    let Ok(meta) = std::fs::symlink_metadata(caminho) else {
        return;
    };
    if meta.is_dir() {
        if let Ok(entradas) = std::fs::read_dir(caminho) {
            for entrada in entradas.flatten() {
                apagar_entrada_dados(&entrada.path(), ficaram);
            }
        }
        if std::fs::remove_dir(caminho).is_err() && caminho.exists() {
            ficaram.push(caminho.display().to_string());
        }
    } else if std::fs::remove_file(caminho).is_err() && caminho.exists() {
        ficaram.push(caminho.display().to_string());
    }
}

/// Fase 2 da desinstalação (ajudante temporário): espera a
/// janela fechar com prazo, confere geração/reinstalação,
/// remove só o conhecido, confirma e só então anuncia.
#[cfg(windows)]
fn limpeza_final() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    let valor = |nome: &str| {
        args.iter()
            .position(|a| a == nome)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let Some(geracao) = valor("--geracao").filter(|g| geracao_valida(g)) else {
        return 2;
    };
    let apagar_dados = args.iter().any(|a| a == "--apagar-dados");
    if let Some(pid) = valor("--aguardar-pid")
        .and_then(|texto| texto.parse::<u32>().ok())
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(acesso: u32, herdar: i32, pid: u32) -> *mut std::ffi::c_void;
            fn WaitForSingleObject(handle: *mut std::ffi::c_void, timeout_ms: u32) -> u32;
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        let processo = unsafe { OpenProcess(0x0010_0000, 0, pid) };
        if !processo.is_null() {
            // Prazo: 180 s. Estourou = aborta sem apagar nada
            // (a geração pode ter mudado quando fechar).
            let espera = unsafe { WaitForSingleObject(processo, 180_000) };
            unsafe { CloseHandle(processo) };
            if espera != 0 {
                registrar_log(
                    "limpeza final abortada: janela de desinstalação \
                     não fechou no prazo; nada apagado",
                );
                caixa(
                    "Desinstalar o Lastro Rust",
                    "A remoção final foi cancelada porque a janela de \
                     desinstalação ficou aberta tempo demais. Nada a \
                     mais foi apagado; se sobrou o Desinstalar.exe na \
                     pasta, apague manualmente ou rode a desinstalação \
                     de novo.",
                    true,
                );
                return 1;
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    let Ok(pasta) = pasta_instalacao() else {
        return 1;
    };
    // Anti-corrida: reinstalação muda a geração (ou o exe volta).
    let geracao_atual = ler_geracao(&pasta).or_else(|| geracao_legada(&pasta));
    if geracao_atual.as_deref() != Some(geracao.as_str())
        || pasta.join("LastroRust.exe").exists()
    {
        registrar_log(
            "limpeza final cancelada: instalação mudou/reinstalou; \
             nada apagado",
        );
        return 0;
    }
    if recusar_reparse(&pasta).is_err() {
        registrar_log("limpeza final recusada: pasta virou link/junction");
        caixa(
            "Desinstalar o Lastro Rust",
            "A pasta de instalação virou um link/junction; por \
             segurança não apaguei o restante. Confira manualmente.",
            true,
        );
        return 1;
    }
    let mut ficaram: Vec<String> = Vec::new();
    for nome in ["Desinstalar.exe", "instalacao.id"] {
        let caminho = pasta.join(nome);
        if caminho.exists()
            && (std::fs::remove_file(&caminho).is_err() || caminho.exists())
        {
            ficaram.push(caminho.display().to_string());
        }
    }
    // Desconhecidos que surgiram depois também ficam.
    if let Ok(entradas) = std::fs::read_dir(&pasta) {
        for entrada in entradas.flatten() {
            ficaram.push(entrada.path().display().to_string());
        }
    }
    let pasta_sumiu = std::fs::remove_dir(&pasta).is_ok() || !pasta.exists();

    let mut dados_ficaram: Vec<String> = Vec::new();
    if apagar_dados {
        if let Ok(dados) = pasta_dados() {
            let carimbo = std::fs::read_to_string(
                dados.join("desinstalar-pendente.txt"),
            )
            .unwrap_or_default();
            let carimbo_ok = carimbo
                .lines()
                .any(|l| l.trim() == format!("geracao={geracao}"));
            if !carimbo_ok || recusar_reparse(&dados).is_err() {
                dados_ficaram.push(format!(
                    "{} (carimbo não confere; dados mantidos)",
                    dados.display()
                ));
            } else if let Ok(entradas) = std::fs::read_dir(&dados) {
                for entrada in entradas.flatten() {
                    let nome =
                        entrada.file_name().to_string_lossy().to_string();
                    if entrada_conhecida_dados(&nome) {
                        apagar_entrada_dados(&entrada.path(), &mut dados_ficaram);
                    } else {
                        dados_ficaram.push(entrada.path().display().to_string());
                    }
                }
                let _ = std::fs::remove_dir(&dados);
            }
        }
    }
    // Sem apagar dados, registra; apagando, não recria a pasta.
    if !apagar_dados {
        registrar_log(&format!(
            "limpeza final concluída (pasta_sumiu={pasta_sumiu}, ficaram={})",
            ficaram.len()
        ));
    }
    let sucesso_total = pasta_sumiu && ficaram.is_empty() && dados_ficaram.is_empty();
    if sucesso_total {
        caixa(
            "Desinstalar o Lastro Rust",
            if apagar_dados {
                "Lastro Rust desinstalado e dados apagados. Conferido: \
                 a pasta de instalação não existe mais."
            } else {
                "Lastro Rust desinstalado. Conferido: a pasta de \
                 instalação não existe mais. Teus dados ficaram \
                 guardados."
            },
            false,
        );
    } else {
        let mut detalhes = Vec::new();
        if !ficaram.is_empty() {
            detalhes.push(format!("na pasta do programa: {}", ficaram.join(", ")));
        }
        if !dados_ficaram.is_empty() {
            detalhes.push(format!("nos dados: {}", dados_ficaram.join(", ")));
        }
        caixa(
            "Desinstalar o Lastro Rust",
            &format!(
                "O programa foi removido, mas nem tudo pôde ser apagado \
                 (arquivo desconhecido ou em uso foi mantido por \
                 segurança):\n{}",
                detalhes.join("\n")
            ),
            true,
        );
    }
    // Apaga a própria cópia temporária (cmd do sistema, caminho
    // absoluto, só o próprio arquivo conhecido).
    if let (Ok(cmd), Ok(eu)) = (cmd_exe(), std::env::current_exe()) {
        if let Ok(temporarios) = pasta_temporarios() {
            let eu_texto = eu.display().to_string();
            if normalizar_caminho(&eu_texto)
                .starts_with(&normalizar_caminho(&temporarios.display().to_string()))
                && eu
                    .file_name()
                    .map(|n| n.to_string_lossy().starts_with("LastroRust-Limpeza-"))
                    .unwrap_or(false)
            {
                // Caminho via ambiente, nunca interpolado: se o
                // %TEMP%/usuário contiver &, |, ^, % ou ", o parser
                // do cmd não interpreta como comando/variável. /D
                // impede AutoRun do registro; /F /Q apaga também
                // somente leitura, sem pedir confirmação.
                let _ = std::process::Command::new(cmd)
                    .env("LASTRO_ALVO", &eu_texto)
                    .args([
                        "/D",
                        "/C",
                        "ping 127.0.0.1 -n 3 > nul & del /F /Q \"%LASTRO_ALVO%\"",
                    ])
                    .spawn();
            }
        }
    }
    if sucesso_total {
        0
    } else {
        1
    }
}

/// Registro do Windows (HKCU, sem admin): Aplicativos instalados,
/// leitura da Área de Trabalho e presença do WebView2.
#[cfg(windows)]
mod registro {
    use std::ffi::c_void;
    use std::path::Path;

    type Handle = *mut c_void;
    const HKCU: Handle = 0x8000_0001usize as Handle;
    const HKLM: Handle = 0x8000_0002usize as Handle;
    const KEY_READ: u32 = 0x0002_0019;
    const KEY_WRITE: u32 = 0x0002_0006;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_DWORD: u32 = 4;
    const CHAVE_DESINSTALAR: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\LastroRust";
    const CHAVE_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            chave: Handle,
            subchave: *const u16,
            opcoes: u32,
            acesso: u32,
            resultado: *mut Handle,
        ) -> i32;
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
        fn RegQueryValueExW(
            chave: Handle,
            nome: *const u16,
            reservado: *mut u32,
            tipo: *mut u32,
            dados: *mut u8,
            tamanho: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            chave: Handle,
            nome: *const u16,
            reservado: u32,
            tipo: u32,
            dados: *const u8,
            tamanho: u32,
        ) -> i32;
        fn RegDeleteKeyW(chave: Handle, subchave: *const u16) -> i32;
        fn RegDeleteValueW(chave: Handle, nome: *const u16) -> i32;
        fn RegCloseKey(chave: Handle) -> i32;
    }

    fn largo(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Chave(Handle);
    impl Drop for Chave {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn abrir(raiz: Handle, caminho: &str, acesso: u32) -> Option<Chave> {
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

    fn ler_texto(raiz: Handle, caminho: &str, nome: &str) -> Option<String> {
        let chave = abrir(raiz, caminho, KEY_READ)?;
        let nome_largo = largo(nome);
        let (mut tipo, mut tamanho) = (0u32, 0u32);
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
        if codigo != 0 || tamanho == 0 || tamanho > 100_000 {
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
        if codigo != 0 || (tipo != REG_SZ && tipo != REG_EXPAND_SZ) {
            return None;
        }
        dados.truncate(tamanho as usize);
        let unidades: Vec<u16> = dados
            .chunks_exact(2)
            .map(|par| u16::from_le_bytes([par[0], par[1]]))
            .collect();
        let fim = unidades.iter().position(|c| *c == 0).unwrap_or(unidades.len());
        let texto = String::from_utf16_lossy(&unidades[..fim]).trim().to_string();
        if texto.is_empty() {
            None
        } else if tipo == REG_EXPAND_SZ {
            Some(expandir(&texto))
        } else {
            Some(texto)
        }
    }

    fn expandir(texto: &str) -> String {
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

    pub fn ler_texto_usuario(caminho: &str, nome: &str) -> Option<String> {
        ler_texto(HKCU, caminho, nome)
    }

    /// WebView2 Runtime presente? (registro do Evergreen, HKCU/HKLM)
    pub fn webview2_presente() -> bool {
        const CLIENTE: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
        let caminhos = [
            format!(r"Software\Microsoft\EdgeUpdate\Clients\{CLIENTE}"),
            format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{CLIENTE}"),
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{CLIENTE}"),
        ];
        for raiz in [HKCU, HKLM] {
            for caminho in &caminhos {
                if let Some(versao) = ler_texto(raiz, caminho, "pv") {
                    if versao != "0.0.0.0" {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn registrar_aplicativo(pasta: &Path, tamanho_kb: u32) -> Result<(), String> {
        registrar_aplicativo_versao(pasta, tamanho_kb, super::VERSAO)
    }

    pub fn registrar_aplicativo_versao(
        pasta: &Path,
        tamanho_kb: u32,
        versao: &str,
    ) -> Result<(), String> {
        let mut handle: Handle = std::ptr::null_mut();
        let codigo = unsafe {
            RegCreateKeyExW(
                HKCU,
                largo(CHAVE_DESINSTALAR).as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_WRITE,
                std::ptr::null_mut(),
                &mut handle,
                std::ptr::null_mut(),
            )
        };
        if codigo != 0 || handle.is_null() {
            return Err(format!(
                "não consegui registrar em Aplicativos instalados (código {codigo})"
            ));
        }
        let chave = Chave(handle);
        let exe = pasta.join("LastroRust.exe");
        let textos: [(&str, String); 7] = [
            ("DisplayName", "Lastro Rust — Edição Leandro".into()),
            ("DisplayVersion", versao.into()),
            ("Publisher", "Muse (Edição Leandro)".into()),
            ("InstallLocation", pasta.display().to_string()),
            ("DisplayIcon", format!("{},0", exe.display())),
            (
                "UninstallString",
                format!("\"{}\" --desinstalar", pasta.join("Desinstalar.exe").display()),
            ),
            ("InstallDate", data_hoje()),
        ];
        for (nome, valor) in &textos {
            let dados = largo(valor);
            let codigo = unsafe {
                RegSetValueExW(
                    chave.0,
                    largo(nome).as_ptr(),
                    0,
                    REG_SZ,
                    dados.as_ptr() as *const u8,
                    (dados.len() * 2) as u32,
                )
            };
            if codigo != 0 {
                return Err(format!("registrar {nome} falhou (código {codigo})"));
            }
        }
        let numeros: [(&str, u32); 3] = [
            ("EstimatedSize", tamanho_kb),
            ("NoModify", 1),
            ("NoRepair", 1),
        ];
        for (nome, valor) in numeros {
            let codigo = unsafe {
                RegSetValueExW(
                    chave.0,
                    largo(nome).as_ptr(),
                    0,
                    REG_DWORD,
                    valor.to_le_bytes().as_ptr(),
                    4,
                )
            };
            if codigo != 0 {
                return Err(format!("registrar {nome} falhou (código {codigo})"));
            }
        }
        Ok(())
    }

    pub fn ler_campo(nome: &str) -> Option<String> {
        ler_texto(HKCU, CHAVE_DESINSTALAR, nome)
    }

    /// Só remove a chave de desinstalação se ela apontar para
    /// esta pasta/programa. Chave alheia fica, com aviso.
    pub fn remover_aplicativo_se_aponta(pasta: &Path) -> Vec<String> {
        let local = ler_campo("InstallLocation");
        let comando = ler_campo("UninstallString");
        if local.is_none() && comando.is_none() {
            return Vec::new();
        }
        let pasta_texto = pasta.display().to_string();
        let aponta = local
            .as_deref()
            .map(|l| super::caminhos_iguais(l, &pasta_texto))
            .unwrap_or(false)
            || comando
                .as_deref()
                .map(|c| {
                    super::caminhos_iguais(
                        &super::extrair_caminho_comando(c),
                        &pasta.join("Desinstalar.exe").display().to_string(),
                    )
                })
                .unwrap_or(false);
        if aponta {
            unsafe {
                RegDeleteKeyW(HKCU, largo(CHAVE_DESINSTALAR).as_ptr());
            }
            if ler_campo("DisplayName").is_some() {
                vec!["não consegui remover o registro em Aplicativos \
                      instalados"
                    .into()]
            } else {
                Vec::new()
            }
        } else {
            vec![format!(
                "registro em Aplicativos instalados aponta para outro \
                 lugar ({}); mantido",
                local.unwrap_or_else(|| comando.unwrap_or_default())
            )]
        }
    }

    /// Só remove o "iniciar com o Windows" se apontar para
    /// este executável.
    pub fn remover_run_se_aponta(exe: &Path) -> Vec<String> {
        let Some(valor) = ler_texto(HKCU, CHAVE_RUN, "LastroRust") else {
            return Vec::new();
        };
        if super::caminhos_iguais(
            &super::extrair_caminho_comando(&valor),
            &exe.display().to_string(),
        ) {
            if let Some(chave) = abrir(HKCU, CHAVE_RUN, KEY_WRITE) {
                unsafe {
                    RegDeleteValueW(chave.0, largo("LastroRust").as_ptr());
                }
            }
            Vec::new()
        } else {
            vec![format!(
                "inicialização automática aponta para {valor} (não é \
                 este programa); mantida"
            )]
        }
    }

    fn data_hoje() -> String {
        // AAAAMMDD a partir do relógio do sistema (UTC-3).
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0) as i64
            - 3 * 3600;
        let dias = unix.div_euclid(86400) + 719468;
        let era = dias.div_euclid(146097);
        let doe = dias.rem_euclid(146097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let ano = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let dia = doy - (153 * mp + 2) / 5 + 1;
        let mes = if mp < 10 { mp + 3 } else { mp - 9 };
        let ano = if mes <= 2 { ano + 1 } else { ano };
        format!("{ano}{mes:02}{dia:02}")
    }
}

#[cfg(windows)]
fn caixa(titulo: &str, texto: &str, erro: bool) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            janela: *mut std::ffi::c_void,
            texto: *const u16,
            titulo: *const u16,
            tipo: u32,
        ) -> i32;
    }
    let largo = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            largo(texto).as_ptr(),
            largo(titulo).as_ptr(),
            if erro { 0x10 } else { 0x40 },
        );
    }
}

#[cfg(windows)]
fn abrir_endereco(endereco: &str) {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            janela: *mut std::ffi::c_void,
            operacao: *const u16,
            arquivo: *const u16,
            parametros: *const u16,
            diretorio: *const u16,
            mostrar: i32,
        ) -> isize;
    }
    let largo = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            largo("open").as_ptr(),
            largo(endereco).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

/// Lança o programa e confirma que ele continua vivo após uma
/// espera curta — recado só afirma relançamento que subiu.
#[cfg(windows)]
fn lancar_e_confirmar(exe: &Path) -> Result<(), String> {
    let mut filho = std::process::Command::new(exe)
        .spawn()
        .map_err(|e| format!("lançar {}: {e}", exe.display()))?;
    std::thread::sleep(std::time::Duration::from_millis(700));
    match filho.try_wait() {
        Ok(None) => Ok(()),
        Ok(Some(status)) => Err(format!(
            "{} fechou logo ao abrir (status {status})",
            exe.display()
        )),
        Err(erro) => Err(format!("confirmar abertura: {erro}")),
    }
}

#[cfg(windows)]
fn escrever_recado(texto: &str) {
    if let Ok(dados) = pasta_dados() {
        let _ = std::fs::create_dir_all(&dados);
        let _ = std::fs::write(dados.join("atualizacao-resultado.txt"), texto);
    }
}

/// Valida o `--backup` ANTES de tocar na instalação: caminho
/// exatamente o esperado, tamanho plausível, PE íntegro, versão
/// do recurso igual à instalada e SHA-256 igual ao informado
/// (quando o app informa). Qualquer desvio = recusa.
#[cfg(windows)]
fn validar_backup(
    backup: &Path,
    versao_instalada: &str,
    sha_informado: Option<&str>,
) -> Result<String, String> {
    let esperado = pasta_dados()?
        .join("atualizacao")
        .join("LastroRust.exe.backup");
    let backup_canonico =
        std::fs::canonicalize(backup).map_err(|e| format!("backup ilegível: {e}"))?;
    let esperado_canonico = std::fs::canonicalize(&esperado)
        .map_err(|e| format!("backup esperado ilegível: {e}"))?;
    if !caminhos_iguais(
        &backup_canonico.display().to_string(),
        &esperado_canonico.display().to_string(),
    ) {
        return Err(format!(
            "backup fora do caminho esperado ({}); recusado",
            backup.display()
        ));
    }
    let tamanho = std::fs::metadata(backup)
        .map(|m| m.len())
        .map_err(|e| format!("backup ilegível: {e}"))?;
    if !(100_000..=64 * 1024 * 1024).contains(&tamanho) {
        return Err(format!(
            "backup com tamanho implausível ({tamanho} bytes); recusado"
        ));
    }
    if !exe_valido(backup) {
        return Err("backup não é um executável válido; recusado".into());
    }
    match versao_recurso_texto(backup) {
        Some(versao) if versao == versao_instalada => {}
        outra => {
            return Err(format!(
                "versão do backup ({}) não é a instalada ({versao_instalada}); \
                 recusado",
                outra.unwrap_or_else(|| "ilegível".into())
            ));
        }
    }
    let hash = hash_arquivo(backup).ok_or("não consegui ler o backup")?;
    if let Some(sha) = sha_informado {
        let sha = sha.trim().to_ascii_lowercase();
        if sha.len() != 64
            || !sha.chars().all(|c| c.is_ascii_hexdigit())
            || hash != sha
        {
            return Err(
                "SHA-256 do backup não confere com o informado; recusado"
                    .into(),
            );
        }
    }
    Ok(hash)
}

/// Restaura o backup validado por cima do exe (temp + hash +
/// troca), confirmando a versão no fim.
#[cfg(windows)]
fn restaurar_backup(
    backup: &Path,
    exe: &Path,
    hash_esperado: &str,
    versao_esperada: &str,
) -> Result<(), String> {
    let bytes =
        std::fs::read(backup).map_err(|e| format!("ler backup: {e}"))?;
    if sha256_hex(&bytes) != hash_esperado {
        return Err("backup mudou desde a validação; não restaurado".into());
    }
    let pasta = exe.parent().ok_or("pasta do programa desconhecida")?;
    let temporario =
        pasta.join(format!("LastroRust.exe.novo-{:016x}", entropia()));
    gravar_exclusivo(&temporario, &bytes)?;
    if hash_arquivo(&temporario).as_deref() != Some(hash_esperado) {
        let _ = std::fs::remove_file(&temporario);
        return Err("cópia do backup não conferiu; não restaurado".into());
    }
    let falhou = pasta.join(format!("LastroRust.exe.falhou-{:016x}", entropia()));
    let afastou = !exe.exists() || std::fs::rename(exe, &falhou).is_ok();
    if !afastou || std::fs::rename(&temporario, exe).is_err() {
        let _ = std::fs::remove_file(&temporario);
        if falhou.exists() && !exe.exists() {
            let _ = std::fs::rename(&falhou, exe);
        }
        return Err("não consegui colocar o backup no lugar".into());
    }
    if versao_recurso_texto(exe).as_deref() != Some(versao_esperada) {
        return Err("backup restaurado não confere a versão".into());
    }
    let _ = std::fs::remove_file(&falhou);
    Ok(())
}

/// Modo atualização silenciosa: sem janela. Espera a cópia
/// antiga sair (prazo), recusa downgrade/igual, valida o
/// backup, instala transacionalmente por cima preservando os
/// atalhos que apontam para cá, relança confirmando que subiu
/// e deixa recado honesto em atualizacao-resultado.txt. Se a
/// instalação falhar, a transação já restaurou o `.old`; o
/// backup validado é a segunda linha. O recado só afirma
/// restauração/relançamento que realmente aconteceram.
#[cfg(windows)]
fn atualizar_silencioso() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    let valor = |nome: &str| {
        args.iter()
            .position(|a| a == nome)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    registrar_log(&format!(
        "atualização silenciosa iniciada (versão do instalador {VERSAO})"
    ));
    if let Some(pid) = valor("--aguardar-pid")
        .and_then(|texto| texto.parse::<u32>().ok())
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(
                acesso: u32,
                herdar: i32,
                pid: u32,
            ) -> *mut std::ffi::c_void;
            fn WaitForSingleObject(
                handle: *mut std::ffi::c_void,
                timeout_ms: u32,
            ) -> u32;
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        let processo = unsafe { OpenProcess(0x0010_0000, 0, pid) };
        if !processo.is_null() {
            unsafe {
                WaitForSingleObject(processo, 30_000);
                CloseHandle(processo);
            }
        }
    }
    // Margem para o mutex de instância única sumir de vez.
    for _ in 0..50 {
        if !programa_aberto() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let pasta = match pasta_instalacao() {
        Ok(pasta) => pasta,
        Err(erro) => {
            registrar_log(&format!("atualização abortada: {erro}"));
            escrever_recado(&format!(
                "A atualização para {VERSAO} não foi aplicada: {erro}. \
                 Nada foi trocado."
            ));
            return 1;
        }
    };
    let exe = pasta.join("LastroRust.exe");
    let recusar = |motivo: String| -> i32 {
        registrar_log(&format!("atualização recusada: {motivo}"));
        let relancou = exe.exists() && lancar_e_confirmar(&exe).is_ok();
        escrever_recado(&format!(
            "A atualização para {VERSAO} não foi aplicada: {motivo}. \
             Nada foi trocado.{}",
            if relancou {
                " A versão atual foi reaberta."
            } else {
                " Abra o Lastro Rust de novo manualmente."
            }
        ));
        1
    };
    if programa_aberto() {
        return recusar("o programa não fechou no prazo".into());
    }
    if !exe.exists() {
        registrar_log("atualização recusada: sem instalação existente");
        escrever_recado(
            "A atualização silenciosa não achou uma instalação \
             existente; nada foi trocado. Rode o instalador normalmente.",
        );
        return 1;
    }
    let Some(versao_instalada) = versao_recurso_texto(&exe) else {
        return recusar(
            "não consegui ler a versão instalada (recurso do exe \
             ilegível)"
                .into(),
        );
    };
    // Downgrade/igual silencioso: recusado sempre.
    match comparar_versoes(VERSAO, &versao_instalada) {
        Some(std::cmp::Ordering::Greater) => {}
        _ => {
            return recusar(format!(
                "este instalador ({VERSAO}) não é mais novo que a \
                 versão instalada ({versao_instalada})"
            ));
        }
    }
    if let Some(esperada) = valor("--versao-esperada") {
        if esperada != VERSAO {
            return recusar(format!(
                "o programa esperava a versão {esperada}, este \
                 instalador é {VERSAO}"
            ));
        }
    }
    // Backup validado antes de tocar em qualquer coisa.
    let backup_validado: Option<(PathBuf, String)> = match valor("--backup") {
        Some(caminho) => {
            let caminho = PathBuf::from(caminho);
            match validar_backup(
                &caminho,
                &versao_instalada,
                valor("--backup-sha256").as_deref(),
            ) {
                Ok(hash) => Some((caminho, hash)),
                Err(erro) => return recusar(erro),
            }
        }
        None => {
            registrar_log(
                "atualização sem --backup: a transação .old é a \
                 proteção de rollback",
            );
            None
        }
    };
    let atalho_aponta = |atalho: PathBuf| -> bool {
        atalho.exists()
            && alvo_atalho(&atalho)
                .map(|alvo| {
                    caminhos_iguais(
                        &alvo.display().to_string(),
                        &exe.display().to_string(),
                    )
                })
                .unwrap_or(false)
    };
    let opcoes = Opcoes {
        area_trabalho: pasta_area_trabalho()
            .map(|p| atalho_aponta(p.join("Lastro Rust.lnk")))
            .unwrap_or(false),
        menu_iniciar: pasta_menu_iniciar()
            .map(|p| atalho_aponta(p.join("Lastro Rust.lnk")))
            .unwrap_or(false),
        abrir_depois: false,
    };
    let resultado = instalar(&opcoes, &|texto, pct| {
        registrar_log(&format!("atualização: {pct}% {texto}"));
    });
    match resultado {
        Ok((instalado, avisos)) => {
            for aviso in &avisos {
                registrar_log(&format!("atualização: aviso: {aviso}"));
            }
            escrever_recado(&format!(
                "Atualizado para a versão {VERSAO}. Os dados e as \
                 configurações ficaram."
            ));
            match lancar_e_confirmar(&instalado) {
                Ok(()) => {
                    registrar_log(
                        "atualização silenciosa concluída e relançada",
                    );
                    0
                }
                Err(erro) => {
                    registrar_log(&format!(
                        "versão nova instalada mas não subiu: {erro}"
                    ));
                    // Tenta voltar ao backup validado.
                    let restaurou = backup_validado
                        .as_ref()
                        .map(|(backup, hash)| {
                            restaurar_backup(
                                backup,
                                &exe,
                                hash,
                                &versao_instalada,
                            )
                            .is_ok()
                        })
                        .unwrap_or(false);
                    let relancou =
                        restaurou && lancar_e_confirmar(&exe).is_ok();
                    escrever_recado(&if restaurou && relancou {
                        format!(
                            "A versão {VERSAO} foi instalada mas não \
                             abriu ({erro}); a versão anterior \
                             ({versao_instalada}) foi restaurada do \
                             backup e reaberta."
                        )
                    } else if restaurou {
                        format!(
                            "A versão {VERSAO} não abriu ({erro}); a \
                             versão anterior ({versao_instalada}) foi \
                             restaurada do backup, mas não consegui \
                             reabri-la. Abra o Lastro Rust manualmente."
                        )
                    } else {
                        format!(
                            "A versão {VERSAO} foi instalada mas não \
                             abriu ({erro}) e não consegui restaurar o \
                             backup automaticamente. Abra o Lastro Rust \
                             manualmente; se não abrir, rode o \
                             instalador de novo."
                        )
                    });
                    1
                }
            }
        }
        Err(erro) => {
            registrar_log(&format!("atualização silenciosa FALHOU: {erro}"));
            // A transação já restaurou o .old; confere. Se o exe
            // não estiver íntegro na versão antiga, usa o backup.
            let integro = exe_valido(&exe)
                && versao_recurso_texto(&exe).as_deref()
                    == Some(versao_instalada.as_str());
            let restaurou = if integro {
                true
            } else {
                backup_validado
                    .as_ref()
                    .map(|(backup, hash)| {
                        restaurar_backup(backup, &exe, hash, &versao_instalada)
                            .is_ok()
                    })
                    .unwrap_or(false)
            };
            let relancou = restaurou && lancar_e_confirmar(&exe).is_ok();
            escrever_recado(&if restaurou && relancou {
                format!(
                    "A atualização para {VERSAO} não deu certo ({erro}). \
                     A versão anterior ({versao_instalada}) foi \
                     restaurada e reaberta; continua funcionando."
                )
            } else if restaurou {
                format!(
                    "A atualização para {VERSAO} não deu certo ({erro}). \
                     A versão anterior ({versao_instalada}) foi \
                     restaurada, mas não consegui reabri-la. Abra o \
                     Lastro Rust manualmente."
                )
            } else {
                format!(
                    "A atualização para {VERSAO} não deu certo ({erro}) \
                     e NÃO consegui confirmar a restauração da versão \
                     anterior. Rode o instalador manualmente para \
                     recuperar o programa; teus dados não foram tocados."
                )
            });
            1
        }
    }
}

#[cfg(windows)]
fn main() {
    // Panic hook ANTES de qualquer log ou trabalho (0.9.2):
    // panic no primeiro registrar_log não fecha em silêncio.
    std::panic::set_hook(Box::new(|info| {
        let mensagem = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "erro interno sem mensagem".into());
        registrar_log(&format!("PANIC: {mensagem}"));
        caixa(
            "Lastro Rust - erro interno",
            &format!(
                "Aconteceu um erro interno.\n\n{mensagem}\n\n\
                 O registro está em:\n{}",
                format!("{}\\log.txt", pasta_dados_texto())
            ),
            true,
        );
    }));
    if std::env::args().any(|a| a == "--limpeza-final") {
        std::process::exit(limpeza_final());
    }
    if std::env::args().any(|a| a == "--atualizar") {
        std::process::exit(atualizar_silencioso());
    }
    let desinstalar_modo = std::env::args().any(|a| a == "--desinstalar");
    registrar_log(if desinstalar_modo {
        "janela de desinstalação aberta"
    } else {
        "janela de instalação aberta"
    });
    janela::executar(desinstalar_modo);
}

#[cfg(windows)]
mod janela {
    use super::*;
    use tao::{
        dpi::LogicalSize,
        event::{Event, WindowEvent},
        event_loop::{ControlFlow, EventLoopBuilder},
        window::WindowBuilder,
    };
    use wry::{Rect, WebContext, WebViewBuilder};

    #[derive(Debug, Clone)]
    enum Evento {
        Pagina(String),
        Progresso(String, u32),
        Fim(Result<String, String>),
    }

    pub fn executar(desinstalar_modo: bool) {
        let webview2_ok = registro::webview2_presente();
        if !webview2_ok {
            registrar_log("WebView2 Runtime NÃO detectado no registro");
        }
        let event_loop = EventLoopBuilder::<Evento>::with_user_event().build();
        let proxy = event_loop.create_proxy();
        let icone = tao::window::Icon::from_rgba(
            include_bytes!("../../../assets/icone-64.rgba").to_vec(),
            64,
            64,
        )
        .ok();
        let titulo = if desinstalar_modo {
            "Desinstalar o Lastro Rust"
        } else {
            "Instalar o Lastro Rust"
        };
        let janela = match WindowBuilder::new()
            .with_window_icon(icone)
            .with_title(titulo)
            .with_inner_size(LogicalSize::new(560.0, 520.0))
            .with_resizable(false)
            .build(&event_loop)
        {
            Ok(janela) => janela,
            Err(erro) => {
                caixa(titulo, &format!("Não consegui abrir a janela.\n\n{erro}"), true);
                return;
            }
        };
        let perfil = match pasta_dados() {
            Ok(dados) => dados.join("PerfilWebViewInstalador"),
            Err(erro) => {
                caixa(titulo, &format!("Não consegui descobrir a pasta de dados.\n\n{erro}"), true);
                return;
            }
        };
        let _ = std::fs::create_dir_all(&perfil);
        let mut contexto = WebContext::new(Some(perfil));
        let proxy_pagina = proxy.clone();
        let nonce_ipc = gerar_nonce_ipc();
        let pagina_html = html(desinstalar_modo, webview2_ok, &nonce_ipc);
        // URI exata da navegação (data:...;base64,...). IPC
        // aceita também about:blank (Source do
        // WebMessageReceived); quem autoriza é o nonce.
        let uri_pagina = uri_pagina_embutida(&pagina_html);
        let uri_pagina_ipc = uri_pagina.clone();
        let pagina = match WebViewBuilder::new_with_web_context(&mut contexto)
            .with_html(pagina_html)
            .with_bounds(Rect::default())
            .with_ipc_handler(move |requisicao| {
                if !origem_ipc_valida(
                    &requisicao.uri().to_string(),
                    &uri_pagina_ipc,
                ) {
                    registrar_log(&format!(
                        "IPC recusado: origem inesperada {}",
                        resumir_uri_log(&requisicao.uri().to_string())
                    ));
                    return;
                }
                let _ = proxy_pagina.send_event(Evento::Pagina(requisicao.body().clone()));
            })
            .with_navigation_handler(move |url| {
                let permitido = origem_pagina_valida(&url, &uri_pagina);
                if !permitido {
                    registrar_log(&format!(
                        "navegação recusada: {}",
                        resumir_uri_log(&url)
                    ));
                }
                permitido
            })
            .build_as_child(&janela)
        {
            Ok(pagina) => pagina,
            Err(erro) => {
                caixa(
                    titulo,
                    &format!(
                        "Não consegui iniciar o motor da janela (WebView2).\n\n\
                         Ele já vem no Windows 11. Instale o \"Microsoft Edge \
                         WebView2 Runtime\" no site da Microsoft e tente de novo.\n\n\
                         Detalhe: {erro}"
                    ),
                    true,
                );
                return;
            }
        };
        let ajustar = |janela: &tao::window::Window, pagina: &wry::WebView| {
            let tamanho = janela.inner_size();
            let _ = pagina.set_bounds(Rect {
                position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                size: tao::dpi::PhysicalSize::new(tamanho.width, tamanho.height).into(),
            });
        };
        ajustar(&janela, &pagina);
        let mut ocupado = false;
        event_loop.run(move |evento, _alvo, fluxo| {
            *fluxo = ControlFlow::Wait;
            match evento {
                Event::UserEvent(Evento::Pagina(mensagem)) => {
                    // Mensagens simples da página, sem JSON completo:
                    // "<nonce>|instalar|area|menu|abrir",
                    // "<nonce>|desinstalar|apagar", "<nonce>|fechar",
                    // "<nonce>|webview2". Sem o nonce da sessão,
                    // nada roda (about:blank não autoriza).
                    let mut partes: Vec<&str> = mensagem.split('|').collect();
                    if !nonce_confere(&nonce_ipc, partes.first().copied()) {
                        registrar_log("IPC recusado: nonce ausente ou errado");
                        return;
                    }
                    partes.remove(0);
                    match partes.first().copied().unwrap_or("") {
                        "instalar" if !ocupado => {
                            ocupado = true;
                            let opcoes = Opcoes {
                                area_trabalho: partes.get(1) == Some(&"1"),
                                menu_iniciar: partes.get(2) == Some(&"1"),
                                abrir_depois: partes.get(3) == Some(&"1"),
                            };
                            let proxy = proxy.clone();
                            let _ = std::thread::Builder::new()
                                .name("instalar".into())
                                .spawn(move || {
                                    let proxy_progresso = proxy.clone();
                                    let progresso = move |texto: &str, pct: u32| {
                                        let _ = proxy_progresso.send_event(
                                            Evento::Progresso(texto.to_string(), pct),
                                        );
                                    };
                                    let resultado = instalar(&opcoes, &progresso).map(
                                        |(exe, avisos)| {
                                            if opcoes.abrir_depois {
                                                let _ =
                                                    std::process::Command::new(&exe).spawn();
                                            }
                                            let mut texto = format!(
                                                "Lastro Rust {} instalado em:\n{}",
                                                VERSAO,
                                                exe.display()
                                            );
                                            if !avisos.is_empty() {
                                                texto.push_str(&format!(
                                                    "\n\nAvisos:\n{}",
                                                    avisos.join("\n")
                                                ));
                                            }
                                            texto
                                        },
                                    );
                                    let _ = proxy.send_event(Evento::Fim(resultado));
                                });
                        }
                        "desinstalar" if !ocupado => {
                            ocupado = true;
                            let apagar = partes.get(1) == Some(&"1");
                            let proxy = proxy.clone();
                            let _ = std::thread::Builder::new()
                                .name("desinstalar".into())
                                .spawn(move || {
                                    let proxy_progresso = proxy.clone();
                                    let progresso = move |texto: &str, pct: u32| {
                                        let _ = proxy_progresso.send_event(
                                            Evento::Progresso(texto.to_string(), pct),
                                        );
                                    };
                                    let resultado = desinstalar(apagar, &progresso);
                                    let _ = proxy.send_event(Evento::Fim(resultado));
                                });
                        }
                        "webview2" => abrir_endereco(SITE_WEBVIEW2),
                        "fechar" => *fluxo = ControlFlow::Exit,
                        _ => {}
                    }
                }
                Event::UserEvent(Evento::Progresso(texto, pct)) => {
                    let json = format!(
                        "{{\"texto\":{},\"pct\":{}}}",
                        serde_json_escape(&texto),
                        pct
                    );
                    let _ = pagina.evaluate_script(&format!(
                        "window.__progresso && window.__progresso({json})"
                    ));
                }
                Event::UserEvent(Evento::Fim(resultado)) => {
                    ocupado = false;
                    let (texto, erro) = match resultado {
                        Ok(texto) => (texto, false),
                        Err(texto) => (texto, true),
                    };
                    let json = format!(
                        "{{\"texto\":{},\"erro\":{}}}",
                        serde_json_escape(&texto),
                        erro
                    );
                    let _ = pagina
                        .evaluate_script(&format!("window.__fim && window.__fim({json})"));
                }
                Event::WindowEvent { event, .. } => match event {
                    WindowEvent::CloseRequested => *fluxo = ControlFlow::Exit,
                    WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        ajustar(&janela, &pagina);
                    }
                    _ => {}
                },
                _ => {}
            }
        });
    }

    fn serde_json_escape(texto: &str) -> String {
        let mut saida = String::from("\"");
        for c in texto.chars() {
            match c {
                '"' => saida.push_str("\\\""),
                '\\' => saida.push_str("\\\\"),
                '\n' => saida.push_str("\\n"),
                '\r' => saida.push_str("\\r"),
                '\t' => saida.push_str("\\t"),
                c if (c as u32) < 0x20 => saida.push_str(&format!("\\u{:04x}", c as u32)),
                c => saida.push(c),
            }
        }
        saida.push('"');
        saida
    }

    fn html(desinstalar_modo: bool, webview2_ok: bool, nonce_ipc: &str) -> String {
        let (titulo, subtitulo, opcoes, botao) = if desinstalar_modo {
            (
                "Desinstalar o Lastro Rust",
                "Remove o programa, os atalhos e o registro no Windows. \
                 Sem pedir administrador. O driver PawnIO (compartilhado \
                 com outros programas) NÃO é removido.",
                r#"<label class="opcao"><input type="checkbox" id="apagar">
                   Apagar também meus dados (histórico e configurações)</label>"#,
                "Desinstalar",
            )
        } else {
            (
                "Lastro Rust — Edição Leandro",
                "Monitor de hardware universal: CPU, RAM, GPU, discos, \
                 rede, processos, histórico local e sensores completos \
                 opcionais de qualquer PC. Instala sem administrador e \
                 sem rede; sensores pedem UAC só no clique, dentro do \
                 programa.",
                r#"<label class="opcao"><input type="checkbox" id="menu" checked>
                   Atalho no Menu Iniciar</label>
                   <label class="opcao"><input type="checkbox" id="area" checked>
                   Atalho na Área de Trabalho</label>
                   <label class="opcao"><input type="checkbox" id="abrir" checked>
                   Abrir o Lastro Rust ao terminar</label>"#,
                "Instalar",
            )
        };
        let aviso_webview2 = if webview2_ok {
            String::new()
        } else {
            r##"<div class="alerta">Não detectei o <b>Microsoft Edge WebView2 Runtime</b>,
               que a janela do programa usa (grátis, já vem no Windows 11).
               <a href="#" id="link-webview2">Baixar no site da Microsoft</a> e depois
               instalar de novo.</div>"##
                .to_string()
        };
        format!(
            r##"<!DOCTYPE html><html lang="pt-BR"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">
<style>
  *{{box-sizing:border-box;margin:0;padding:0}}
  body{{background:#0b1220;color:#e2e8f0;font-family:"Segoe UI",system-ui,sans-serif;
        padding:30px 34px;font-size:14px}}
  h1{{font-size:21px;margin-bottom:8px}} h1 span{{color:#2dd4bf}}
  p{{color:#94a3b8;line-height:1.6;margin-bottom:16px}}
  .opcao{{display:flex;gap:10px;align-items:center;margin:11px 0;cursor:pointer}}
  .opcao input{{width:17px;height:17px;accent-color:#2dd4bf}}
  .alerta{{background:#33270f;border:1px solid #fbbf24;color:#fde68a;border-radius:10px;
        padding:11px 14px;margin-bottom:16px;line-height:1.55}}
  .alerta a{{color:#38bdf8}}
  #barra-fundo{{height:10px;background:#121c2e;border:1px solid #22334f;border-radius:99px;
        overflow:hidden;margin:18px 0 8px;display:none}}
  #barra{{height:100%;width:0%;background:#2dd4bf;transition:width .3s}}
  #progresso-texto{{color:#94a3b8;font-size:13px;min-height:18px}}
  #resultado{{display:none;border-radius:10px;padding:12px 14px;margin:16px 0;
        white-space:pre-wrap;line-height:1.55}}
  #resultado.ok{{background:#12312b;border:1px solid #2dd4bf;color:#ccfbf1}}
  #resultado.erro{{background:#3b1d1d;border:1px solid #f87171;color:#fecaca}}
  .botoes{{display:flex;gap:10px;margin-top:20px}}
  button{{border:none;border-radius:9px;padding:11px 22px;font-size:14px;cursor:pointer}}
  #principal{{background:#2dd4bf;color:#04241f;font-weight:700}}
  #principal:disabled{{opacity:.5;cursor:default}}
  #cancelar{{background:#16233a;color:#e2e8f0;border:1px solid #22334f}}
  button:focus-visible,input:focus-visible,a:focus-visible{{
        outline:2px solid #2dd4bf;outline-offset:2px}}
  button{{transition:filter .15s,background .15s}}
  #principal:hover:not(:disabled){{filter:brightness(1.08)}}
  #cancelar:hover{{background:#1d2f4d}}
  @media (prefers-reduced-motion:reduce){{
    *{{transition:none!important}}
  }}
  .rodape{{color:#8fa4bd;font-size:12px;margin-top:22px;line-height:1.6}}
</style></head><body>
<h1>{titulo} <span>{VERSAO}</span></h1>
<p>{subtitulo}</p>
{aviso_webview2}
<div id="opcoes">{opcoes}</div>
<div id="barra-fundo"><div id="barra"></div></div>
<div id="progresso-texto"></div>
<div id="resultado"></div>
<div class="botoes">
  <button id="principal">{botao}</button>
  <button id="cancelar">Cancelar</button>
</div>
<p class="rodape">Instala só para o teu usuário, sem pedir administrador.
Dados em %LOCALAPPDATA%\LastroRust. Recriação original inspirada no Lastro
de murilaiooo (Apache 2.0). Sensores completos: LibreHardwareMonitorLib
(MPL-2.0) + PawnIO oficial (GPL-2.0), declarados no Sobre do programa.</p>
<script>
"use strict";
const $=id=>document.getElementById(id);
function enviar(m){{ if(window.ipc) window.ipc.postMessage("{nonce}|"+m); }}
function marcado(id){{ const el=$(id); return el && el.checked ? "1" : "0"; }}
$("principal").addEventListener("click", ()=>{{
  $("principal").disabled=true;
  $("barra-fundo").style.display="block";
  $("resultado").style.display="none";
  if("{modo}"==="desinstalar") enviar("desinstalar|"+marcado("apagar"));
  else enviar("instalar|"+marcado("area")+"|"+marcado("menu")+"|"+marcado("abrir"));
}});
$("cancelar").addEventListener("click", ()=>enviar("fechar"));
const link=$("link-webview2");
if(link) link.addEventListener("click", e=>{{ e.preventDefault(); enviar("webview2"); }});
window.__progresso=function(p){{
  $("barra").style.width=p.pct+"%";
  $("progresso-texto").textContent=p.texto;
}};
window.__fim=function(r){{
  $("progresso-texto").textContent="";
  const caixa=$("resultado");
  caixa.textContent=r.texto;
  caixa.className=r.erro?"erro":"ok";
  caixa.style.display="block";
  $("principal").disabled=false;
  $("cancelar").textContent="Fechar";
  if(!r.erro) $("principal").style.display="none";
}};
</script></body></html>"##,
            modo = if desinstalar_modo { "desinstalar" } else { "instalar" },
            nonce = nonce_ipc,
        )
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pagina_embutida_exata() {
        // Regressão 0.9.1: WebView2 reporta data:...;base64,...,
        // não about:blank. Só a página exata da sessão passa.
        let esperada = uri_pagina_embutida("<html>instalar</html>");
        assert!(origem_pagina_valida(&esperada, &esperada));
        assert!(origem_pagina_valida(&format!("{esperada}#"), &esperada));
        assert!(!origem_pagina_valida("about:blank", &esperada));
        assert!(!origem_pagina_valida(
            &uri_pagina_embutida("<html>outra</html>"),
            &esperada
        ));
        assert!(!origem_pagina_valida("https://exemplo.com/", &esperada));
        assert!(!origem_pagina_valida("file:///C:/x", &esperada));
        assert!(resumir_uri_log(&esperada).chars().count() < 140);
        // Regressão 0.9.2: IPC recebe Source=about:blank.
        assert!(origem_ipc_valida("about:blank", &esperada));
        assert!(origem_ipc_valida("about:blank#secao", &esperada));
        assert!(origem_ipc_valida(&esperada, &esperada));
        assert!(!origem_ipc_valida("about:config", &esperada));
        assert!(!origem_ipc_valida(
            &uri_pagina_embutida("<html>outra</html>"),
            &esperada
        ));
        assert!(!origem_ipc_valida("https://exemplo.com/", &esperada));
        assert!(!origem_ipc_valida("file:///C:/x", &esperada));
        // Navegação continua recusando about:blank.
        assert!(!origem_pagina_valida("about:blank", &esperada));
    }

    #[test]
    fn comparacao_para_downgrade() {
        use std::cmp::Ordering::*;
        assert_eq!(comparar_versoes("0.9.1", "0.9.0"), Some(Greater));
        assert_eq!(comparar_versoes("0.9.0", "0.9.1"), Some(Less));
        assert_eq!(comparar_versoes("0.9.1", "0.9.1"), Some(Equal));
        assert_eq!(comparar_versoes("v1.0.0", "0.9.9"), Some(Greater));
        assert_eq!(comparar_versoes("lixo", "0.9.1"), None);
    }

    #[test]
    fn caminhos_normalizados() {
        assert!(caminhos_iguais(
            r"C:\Users\LEANDRO\AppData\Local\Programs\LastroRust\LastroRust.exe",
            r"c:/users/leandro/appdata/local/programs/lastrorust/lastrorust.exe"
        ));
        assert!(caminhos_iguais(
            r"\\?\C:\Users\LEANDRO\LastroRust",
            r"C:\Users\LEANDRO\LastroRust\"
        ));
        assert!(!caminhos_iguais(
            r"C:\Users\LEANDRO\LastroRust",
            r"C:\Users\LEANDRO\LastroRust2"
        ));
        assert!(!caminhos_iguais("", r"C:\x"));
        assert_eq!(
            extrair_caminho_comando(
                r#""C:\Users\LEANDRO\AppData\Local\Programs\LastroRust\Desinstalar.exe" --desinstalar"#
            ),
            r"C:\Users\LEANDRO\AppData\Local\Programs\LastroRust\Desinstalar.exe"
        );
        assert_eq!(
            extrair_caminho_comando(r"C:\Apps\LastroRust.exe"),
            r"C:\Apps\LastroRust.exe"
        );
    }

    #[test]
    fn arquivos_conhecidos() {
        assert!(arquivo_conhecido_instalacao("LastroRust.exe"));
        assert!(arquivo_conhecido_instalacao("Desinstalar.exe"));
        assert!(arquivo_conhecido_instalacao("instalacao.id"));
        assert!(arquivo_conhecido_instalacao("LastroRust.exe.old"));
        assert!(arquivo_conhecido_instalacao("LastroRust.exe.novo-0123abcd"));
        assert!(!arquivo_conhecido_instalacao("documento.txt"));
        assert!(!arquivo_conhecido_instalacao("LastroRust.exe.bak"));
        assert!(!arquivo_conhecido_instalacao("outro-programa.exe"));

        assert!(entrada_conhecida_dados("dados.json"));
        assert!(entrada_conhecida_dados("PerfilWebView"));
        assert!(entrada_conhecida_dados("historico-2026.csv"));
        assert!(!entrada_conhecida_dados("fotos-da-familia"));
        assert!(!entrada_conhecida_dados("documentos"));
    }

    #[test]
    fn geracao_e_pe() {
        assert!(geracao_valida("0123456789abcdef0123456789abcdef"));
        assert!(geracao_valida("legado-0123456789abcdef0123456789abcdef"));
        assert!(!geracao_valida("curta"));
        assert!(!geracao_valida("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"));

        let mut inicio = vec![0u8; 4096];
        inicio[0] = b'M';
        inicio[1] = b'Z';
        inicio[60..64].copy_from_slice(&128u32.to_le_bytes());
        inicio[128..132].copy_from_slice(b"PE\0\0");
        assert!(cabecalho_pe_valido(&inicio, 1_000_000));
        assert!(!cabecalho_pe_valido(&inicio, 200));
        assert!(!cabecalho_pe_valido(&vec![0u8; 4096], 1_000_000));
    }
}
