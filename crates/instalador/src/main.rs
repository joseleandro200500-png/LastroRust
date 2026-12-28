//! Instalador do Lastro Rust 0.6.0 — Edição Leandro.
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

#![cfg_attr(windows, windows_subsystem = "windows")]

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

#[cfg(windows)]
fn local_appdata() -> PathBuf {
    std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(windows)]
fn pasta_instalacao() -> PathBuf {
    local_appdata().join("Programs").join("LastroRust")
}

#[cfg(windows)]
fn pasta_dados() -> PathBuf {
    local_appdata().join("LastroRust")
}

#[cfg(windows)]
fn registrar_log(mensagem: &str) {
    let pasta = pasta_dados();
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
fn pasta_menu_iniciar() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| local_appdata())
        .join(r"Microsoft\Windows\Start Menu\Programs")
}

#[cfg(windows)]
fn pasta_area_trabalho() -> PathBuf {
    // Área de Trabalho real pode estar no OneDrive; o registro
    // User Shell Folders sabe onde ela fica.
    if let Some(caminho) = registro::ler_texto_usuario(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
        "Desktop",
    ) {
        return PathBuf::from(caminho);
    }
    std::env::var("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Desktop"))
        .unwrap_or_else(|_| PathBuf::from("."))
}

#[cfg(windows)]
fn programa_aberto() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenMutexW(acesso: u32, herdar: i32, nome: *const u16) -> *mut std::ffi::c_void;
        fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let nome: Vec<u16> = "LastroRust-Edicao-Leandro"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let handle = unsafe { OpenMutexW(SYNCHRONIZE, 0, nome.as_ptr()) };
    if handle.is_null() {
        false
    } else {
        unsafe { CloseHandle(handle) };
        true
    }
}

#[cfg(windows)]
fn criar_atalho(destino_lnk: &Path, alvo: &Path) -> Result<(), String> {
    if let Some(pasta) = destino_lnk.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("atalho: {e}"))?;
    }
    let esc = |p: &Path| p.display().to_string().replace('\'', "''");
    // WScript.Shell cria o .lnk; IconLocation aponta para o exe,
    // então o ícone embutido aparece no atalho.
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{destino}');\
         $s.TargetPath='{alvo}';$s.WorkingDirectory='{pasta}';\
         $s.IconLocation='{alvo},0';\
         $s.Description='Lastro Rust — monitor de hardware (Edição Leandro)';\
         $s.Save()",
        destino = esc(destino_lnk),
        alvo = esc(alvo),
        pasta = esc(alvo.parent().unwrap_or(alvo)),
    );
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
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

#[cfg(windows)]
struct Opcoes {
    area_trabalho: bool,
    menu_iniciar: bool,
    abrir_depois: bool,
}

#[cfg(windows)]
fn instalar(opcoes: &Opcoes, progresso: &dyn Fn(&str, u32)) -> Result<(PathBuf, Vec<String>), String> {
    registrar_log(&format!(
        "instalação iniciada (área={}, menu={})",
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
    let hash = format!("{:x}", Sha256::digest(PROGRAMA));
    if HASH_ESPERADO.is_empty() || hash != HASH_ESPERADO {
        let erro = format!(
            "o programa embutido no instalador não confere (SHA-256 \
             esperado {HASH_ESPERADO}, calculado {hash}). Baixe o instalador de novo."
        );
        registrar_log(&format!("ERRO: {erro}"));
        return Err(erro);
    }
    registrar_log(&format!(
        "hash conferido: {}… ({} bytes)",
        &hash[..16],
        PROGRAMA.len()
    ));

    let pasta = pasta_instalacao();
    progresso("Criando a pasta de instalação…", 12);
    std::fs::create_dir_all(&pasta)
        .map_err(|e| format!("não consegui criar {}: {e}", pasta.display()))?;

    // Grava ao lado, confere o hash do gravado, só então troca.
    progresso("Copiando o Lastro Rust…", 35);
    let exe = pasta.join("LastroRust.exe");
    let temporario = pasta.join("LastroRust.exe.novo");
    std::fs::write(&temporario, PROGRAMA).map_err(|e| format!("copiar programa: {e}"))?;
    let gravado = std::fs::read(&temporario).map_err(|e| format!("conferir cópia: {e}"))?;
    if format!("{:x}", Sha256::digest(&gravado)) != HASH_ESPERADO {
        let _ = std::fs::remove_file(&temporario);
        return Err(
            "a cópia gravada não conferiu no SHA-256; nada foi instalado. \
             Tente de novo (pode ser antivírus ou disco com problema)."
                .into(),
        );
    }
    if exe.exists() {
        let antigo = pasta.join("LastroRust.exe.old");
        let _ = std::fs::remove_file(&antigo);
        if let Err(e) = std::fs::rename(&exe, &antigo) {
            let _ = std::fs::remove_file(&temporario);
            return Err(format!(
                "não consegui substituir o Lastro Rust. Se ele estiver \
                 aberto, feche e tente de novo. ({e})"
            ));
        }
        let _ = std::fs::remove_file(&antigo);
    }
    std::fs::rename(&temporario, &exe).map_err(|e| format!("instalar programa: {e}"))?;
    registrar_log(&format!("programa instalado em {}", exe.display()));

    progresso("Instalando o desinstalador…", 52);
    let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    let desinstalar = pasta.join("Desinstalar.exe");
    let tamanho_instalador = std::fs::metadata(&eu).map(|m| m.len()).unwrap_or(0);
    if eu != desinstalar {
        std::fs::copy(&eu, &desinstalar).map_err(|e| format!("desinstalador: {e}"))?;
    }

    let mut avisos = Vec::new();
    if opcoes.menu_iniciar {
        progresso("Criando atalho no Menu Iniciar…", 66);
        if let Err(e) = criar_atalho(&pasta_menu_iniciar().join("Lastro Rust.lnk"), &exe) {
            avisos.push(e);
        }
    }
    if opcoes.area_trabalho {
        progresso("Criando atalho na Área de Trabalho…", 76);
        if let Err(e) = criar_atalho(&pasta_area_trabalho().join("Lastro Rust.lnk"), &exe) {
            avisos.push(e);
        }
    }

    progresso("Registrando no Windows…", 88);
    let tamanho_kb = ((PROGRAMA.len() as u64 + tamanho_instalador) / 1024) as u32;
    registro::registrar_aplicativo(&pasta, tamanho_kb)?;
    registrar_log("registro em Aplicativos instalados aplicado");

    progresso("Concluído!", 100);
    registrar_log("instalação concluída com sucesso");
    Ok((exe, avisos))
}

#[cfg(windows)]
fn desinstalar(apagar_dados: bool, progresso: &dyn Fn(&str, u32)) -> Result<(), String> {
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
    let pasta = pasta_instalacao();
    progresso("Removendo o registro do Windows…", 20);
    registro::remover_aplicativo();
    progresso("Removendo atalhos…", 40);
    let _ = std::fs::remove_file(pasta_menu_iniciar().join("Lastro Rust.lnk"));
    let _ = std::fs::remove_file(pasta_area_trabalho().join("Lastro Rust.lnk"));
    progresso("Removendo o programa…", 65);
    for nome in ["LastroRust.exe", "LastroRust.exe.novo", "LastroRust.exe.old"] {
        let _ = std::fs::remove_file(pasta.join(nome));
    }
    // O próprio Desinstalar.exe não apaga a si mesmo rodando: um
    // PowerShell escondido espera esta janela fechar e só então
    // remove a pasta (e os dados, se ele mandou). Sem a opção
    // marcada, os dados ficam onde estão.
    progresso("Terminando…", 90);
    let esc = |p: &Path| p.display().to_string().replace('\'', "''");
    let mut script = format!(
        "Wait-Process -Id {} -ErrorAction SilentlyContinue; Start-Sleep -Seconds 1; \
         Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue",
        std::process::id(),
        esc(&pasta)
    );
    if apagar_dados {
        script.push_str(&format!(
            "; Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue",
            esc(&pasta_dados())
        ));
    }
    let lancou = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .spawn();
    if lancou.is_err() {
        // Plano B: cmd atrasado.
        let mut comando = format!(
            "ping 127.0.0.1 -n 6 > nul & rmdir /s /q \"{}\"",
            pasta.display()
        );
        if apagar_dados {
            comando.push_str(&format!(" & rmdir /s /q \"{}\"", pasta_dados().display()));
        }
        let _ = std::process::Command::new("cmd")
            .args(["/C", &comando])
            .spawn();
    }
    progresso("Concluído!", 100);
    registrar_log("desinstalação concluída");
    Ok(())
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
            ("DisplayVersion", super::VERSAO.into()),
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

    pub fn remover_aplicativo() {
        unsafe {
            RegDeleteKeyW(HKCU, largo(CHAVE_DESINSTALAR).as_ptr());
        }
        // Também tira o "iniciar com o Windows", se ele ligou.
        if let Some(chave) = abrir(HKCU, CHAVE_RUN, KEY_WRITE) {
            unsafe {
                RegDeleteValueW(chave.0, largo("LastroRust").as_ptr());
            }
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

/// Modo atualização silenciosa (0.5.0): sem janela. Espera a cópia
/// antiga sair, instala por cima preservando os atalhos que já
/// existem, relança o programa e deixa o resultado em
/// atualizacao-resultado.txt. Se a instalação falhar, restaura o
/// backup da versão anterior e relança ela — ele nunca fica sem
/// programa por causa de uma atualização.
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
    let opcoes = Opcoes {
        area_trabalho: pasta_area_trabalho()
            .join("Lastro Rust.lnk")
            .exists(),
        menu_iniciar: pasta_menu_iniciar()
            .join("Lastro Rust.lnk")
            .exists(),
        abrir_depois: false,
    };
    let resultado = instalar(&opcoes, &|texto, pct| {
        registrar_log(&format!("atualização: {pct}% {texto}"));
    });
    let exe = pasta_instalacao().join("LastroRust.exe");
    let recado = |texto: &str| {
        let _ = std::fs::create_dir_all(pasta_dados());
        let _ = std::fs::write(
            pasta_dados().join("atualizacao-resultado.txt"),
            texto,
        );
    };
    match resultado {
        Ok((instalado, avisos)) => {
            for aviso in &avisos {
                registrar_log(&format!("atualização: aviso: {aviso}"));
            }
            recado(&format!(
                "Atualizado para a versão {VERSAO}. Os dados e as configurações ficaram."
            ));
            registrar_log("atualização silenciosa concluída; relançando");
            let _ = std::process::Command::new(&instalado).spawn();
            0
        }
        Err(erro) => {
            registrar_log(&format!("atualização silenciosa FALHOU: {erro}"));
            // Restaura o backup da versão anterior por cima.
            if let Some(backup) = valor("--backup") {
                let backup = PathBuf::from(backup);
                if backup.exists() {
                    let quebrado = pasta_instalacao()
                        .join("LastroRust.exe.falhou");
                    let _ = std::fs::remove_file(&quebrado);
                    if exe.exists() {
                        let _ = std::fs::rename(&exe, &quebrado);
                    }
                    match std::fs::copy(&backup, &exe) {
                        Ok(_) => registrar_log(
                            "backup da versão anterior restaurado",
                        ),
                        Err(e) => registrar_log(&format!(
                            "restaurar backup falhou: {e}"
                        )),
                    }
                }
            }
            recado(&format!(
                "A atualização para {VERSAO} não deu certo ({erro}). A versão anterior foi restaurada e continua funcionando."
            ));
            if exe.exists() {
                let _ = std::process::Command::new(&exe).spawn();
            }
            1
        }
    }
}

#[cfg(windows)]
fn main() {
    if std::env::args().any(|a| a == "--atualizar") {
        std::process::exit(atualizar_silencioso());
    }
    let desinstalar_modo = std::env::args().any(|a| a == "--desinstalar");
    registrar_log(if desinstalar_modo {
        "janela de desinstalação aberta"
    } else {
        "janela de instalação aberta"
    });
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
                pasta_dados().join("log.txt").display()
            ),
            true,
        );
    }));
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
        let perfil = pasta_dados().join("PerfilWebViewInstalador");
        let _ = std::fs::create_dir_all(&perfil);
        let mut contexto = WebContext::new(Some(perfil));
        let proxy_pagina = proxy.clone();
        let pagina = match WebViewBuilder::new_with_web_context(&mut contexto)
            .with_html(html(desinstalar_modo, webview2_ok))
            .with_bounds(Rect::default())
            .with_ipc_handler(move |requisicao| {
                let _ = proxy_pagina.send_event(Evento::Pagina(requisicao.body().clone()));
            })
            .with_navigation_handler(|url| {
                let minuscula = url.to_ascii_lowercase();
                minuscula.starts_with("about:") || minuscula.starts_with("data:")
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
                    // "instalar|area|menu|abrir", "desinstalar|apagar",
                    // "fechar", "webview2".
                    let partes: Vec<&str> = mensagem.split('|').collect();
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
                                    let resultado =
                                        desinstalar(apagar, &progresso).map(|()| {
                                            if apagar {
                                                "Lastro Rust desinstalado e dados apagados."
                                                    .to_string()
                                            } else {
                                                "Lastro Rust desinstalado.\nTeus dados \
                                                 (histórico e configurações) ficaram em:\n"
                                                    .to_string()
                                                    + &pasta_dados().display().to_string()
                                            }
                                        });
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

    fn html(desinstalar_modo: bool, webview2_ok: bool) -> String {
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
  .rodape{{color:#64748b;font-size:12px;margin-top:22px;line-height:1.6}}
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
function enviar(m){{ if(window.ipc) window.ipc.postMessage(m); }}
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
        )
    }
}
