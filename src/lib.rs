//! Lastro Rust 0.7.0 — Edição Leandro.
//!
//! Monitor de hardware para Windows 10/11 x64. Interface e núcleo
//! em Rust original, inspirado no Lastro de murilaiooo
//! (https://github.com/murilaiooo/lastro, Apache 2.0) — nenhum
//! código do original foi copiado. Esta biblioteca guarda a lógica
//! pura (configurações, histórico, energia, alertas, formatação
//! pt-BR) testável em qualquer sistema; a coleta do Windows fica
//! em `coleta` e o componente opcional de sensores em `sensores`.
//!
//! Modo normal: sem serviço, sem admin/UAC, sem driver. A única
//! rede é a verificação de atualização no GitHub (0.5.0, sem
//! token nem telemetria, desligável em Configurações; baixa em
//! segundo plano, confere SHA-256 e só aplica no clique dele).
//! Sensores completos (opcional, só no clique + UAC): sidecar C#
//! próprio com LibreHardwareMonitorLib (MPL-2.0) + PawnIO oficial,
//! declarado, nunca "100% Rust". Leitura é o padrão; escrita só
//! na página Fans (0.4.0), no clique, com piso/failsafe e
//! restauração ao automático. O overlay tipo
//! RivaTuner (0.3.0) usa o PresentMon oficial da Intel (MIT) no
//! mesmo componente elevado, sem injeção no jogo e sem limitador
//! de FPS. Número ausente
//! é `None` ("sem leitura"), nunca zero inventado.

pub mod atualizacao;
pub mod coleta;
pub mod notebook_fan;
pub mod overlay;
pub mod pagina;
pub mod sensores;
pub mod tuning;
pub mod tuning_cpu;
#[allow(dead_code)]
pub mod sensores_hashes;

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
pub const RETENCAO_HISTORICO_SEG: u64 = 7 * 24 * 3600;
pub const INTERVALO_AMOSTRA_SEG: u64 = 5;

// ---------------------------------------------------------------------
// Pastas e log
// ---------------------------------------------------------------------

/// Pasta de dados do app — mesma regra do instalador e de
/// `atualizacao::pasta_dados_unificada` (0.9.1):
///
/// - **Windows:** `SHGetKnownFolderPath(FOLDERID_LocalAppData)`
///   + `LastroRust`, fail-closed. Variável de ambiente
///   (`LOCALAPPDATA`/`APPDATA`) NÃO é confiável (quem lança o
///   processo pode adulterá-la e redirecionar log/config/
///   atualização), então ela não entra no Windows.
/// - **Fora do Windows** (testes/desenvolvimento): reserva
///   documentada — `LOCALAPPDATA`/`APPDATA` somente se
///   absolutos.
/// - Se nem isso der: pasta absoluta ao lado do executável, ou
///   na pasta temporária do sistema — **nunca** caminho
///   relativo solto ("." / "LastroRust-dados" dependeria do
///   diretório de trabalho de quem lançou o processo). Se a
///   reserva não for gravável, criar a pasta falha de forma
///   visível para quem chama, em vez de gravar no lugar errado.
pub fn pasta_dados() -> PathBuf {
    #[cfg(windows)]
    let conhecida = local_appdata_conhecido();
    #[cfg(not(windows))]
    let conhecida: Option<PathBuf> = None;
    let ambiente: Vec<Option<String>> = ["LOCALAPPDATA", "APPDATA"]
        .iter()
        .map(|nome| std::env::var(nome).ok())
        .collect();
    escolher_pasta_dados(
        conhecida,
        &ambiente,
        // No Windows o ambiente não é fonte confiável.
        cfg!(not(windows)),
        std::env::current_exe().ok(),
        std::env::temp_dir(),
    )
}

/// Decisão pura da pasta de dados (testável em qualquer
/// sistema). `conhecida` é o LocalAppData vindo do sistema
/// operacional; `confiar_ambiente` só é verdadeiro fora do
/// Windows. O resultado é sempre absoluto (ou, no último
/// recurso inalcançável na prática, enraizado — nunca
/// relativo ao diretório de trabalho).
fn escolher_pasta_dados(
    conhecida: Option<PathBuf>,
    ambiente: &[Option<String>],
    confiar_ambiente: bool,
    executavel: Option<PathBuf>,
    temporaria: PathBuf,
) -> PathBuf {
    if let Some(local) = conhecida.filter(|p| p.is_absolute()) {
        return local.join("LastroRust");
    }
    if confiar_ambiente {
        for valor in ambiente.iter().flatten() {
            let caminho = PathBuf::from(valor.trim());
            if caminho.is_absolute() {
                return caminho.join("LastroRust");
            }
        }
    }
    if let Some(pasta) = executavel
        .as_deref()
        .and_then(|exe| exe.parent())
        .filter(|p| p.is_absolute())
    {
        return pasta.join("LastroRust-dados");
    }
    if temporaria.is_absolute() {
        return temporaria.join("LastroRust-dados");
    }
    // Inalcançável na prática (current_exe é absoluto no
    // Windows e temp_dir é absoluto fora dele); enraizado
    // para nunca virar caminho relativo silencioso.
    PathBuf::from("/LastroRust-dados")
}

/// `SHGetKnownFolderPath(FOLDERID_LocalAppData)` — caminho
/// real do Windows, sem confiar em variável de ambiente.
/// Fail-closed: erro, ponteiro nulo, texto sem terminador no
/// teto ou caminho não absoluto devolvem `None`.
#[cfg(windows)]
fn local_appdata_conhecido() -> Option<PathBuf> {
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
    // {F1B32785-6FBA-4FCF-9D55-7B8E7F157091}
    let local_appdata = Guid {
        dados1: 0xF1B3_2785,
        dados2: 0x6FBA,
        dados3: 0x4FCF,
        dados4: [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
    };
    let mut bruto: *mut u16 = std::ptr::null_mut();
    let codigo = unsafe {
        SHGetKnownFolderPath(
            &local_appdata,
            0,
            std::ptr::null_mut(),
            &mut bruto,
        )
    };
    if codigo != 0 || bruto.is_null() {
        if !bruto.is_null() {
            unsafe { CoTaskMemFree(bruto as *mut std::ffi::c_void) };
        }
        return None;
    }
    // Procura o terminador com teto; sem terminador, recusa.
    let mut tamanho = 0usize;
    let terminador = loop {
        if tamanho > 32_768 {
            break false;
        }
        if unsafe { *bruto.add(tamanho) } == 0 {
            break true;
        }
        tamanho += 1;
    };
    let unidades = if terminador {
        Some(unsafe { std::slice::from_raw_parts(bruto, tamanho) }.to_vec())
    } else {
        None
    };
    unsafe { CoTaskMemFree(bruto as *mut std::ffi::c_void) };
    let unidades = unidades?;
    use std::os::windows::ffi::OsStringExt;
    let caminho =
        PathBuf::from(std::ffi::OsString::from_wide(&unidades));
    caminho.is_absolute().then_some(caminho)
}

pub fn caminho_log() -> PathBuf {
    pasta_dados().join("log.txt")
}

pub fn caminho_config() -> PathBuf {
    pasta_dados().join("dados.json")
}

pub fn caminho_historico() -> PathBuf {
    pasta_dados().join("historico.jsonl")
}

/// Teto do log.txt; ao passar, o atual vira log.txt.1 (substituindo
/// o anterior) e um novo começa. Sem isso o log cresce para sempre.
pub const LOG_MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Teto de uma linha de log (mensagem gigante é cortada, não forja
/// um arquivo inteiro).
pub const LOG_MAX_LINHA: usize = 4096;

/// Escapa quebras de linha e controles: texto vindo de fora (id de
/// fan, comando desconhecido, nome de processo) não forja linhas
/// novas no log nem injeta sequências de terminal.
pub fn escapar_log(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '\n' => saida.push_str("\\n"),
            '\r' => saida.push_str("\\r"),
            '\t' => saida.push_str("\\t"),
            c if c.is_control() => {
                saida.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
            c => saida.push(c),
        }
        if saida.len() >= LOG_MAX_LINHA {
            // Corta em fronteira de caractere e marca o corte.
            while !saida.is_char_boundary(LOG_MAX_LINHA) {
                saida.pop();
            }
            saida.truncate(LOG_MAX_LINHA);
            saida.push_str("…[cortado]");
            break;
        }
    }
    saida
}

static TRAVA_LOG: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Acrescenta uma linha ao log com flush imediato (melhor esforço,
/// nunca quebra o programa). Rotação por tamanho e escape de
/// quebras de linha (0.9.1).
pub fn log(mensagem: &str) {
    // try_lock: log chamado de dentro do hook de panic não pode
    // travar esperando uma trava que a própria thread segura.
    let _trava = TRAVA_LOG.try_lock().ok();
    let caminho = caminho_log();
    if let Some(pai) = caminho.parent() {
        let _ = std::fs::create_dir_all(pai);
    }
    if _trava.is_some() {
        let tamanho = std::fs::metadata(&caminho).map(|m| m.len()).unwrap_or(0);
        if tamanho > LOG_MAX_BYTES {
            let antigo = caminho.with_extension("txt.1");
            let _ = std::fs::remove_file(&antigo);
            let _ = std::fs::rename(&caminho, &antigo);
        }
    }
    if let Ok(mut arquivo) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&caminho)
    {
        let _ = writeln!(arquivo, "[{}] {}", agora_texto(), escapar_log(mensagem));
        let _ = arquivo.flush();
    }
}

// ---------------------------------------------------------------------
// Data/hora (fuso do Recife, UTC-3, sem horário de verão)
// ---------------------------------------------------------------------

pub fn agora_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Converte unix (UTC) para (ano, mês, dia, hora, minuto, segundo)
/// no fuso UTC-3. Algoritmo civil de Howard Hinnant.
pub fn civil_utc_menos3(unix: u64) -> (i64, u32, u32, u32, u32, u32) {
    let local = unix as i64 - 3 * 3600;
    let dias = local.div_euclid(86400);
    let resto = local.rem_euclid(86400);
    let (hora, minuto, segundo) = (
        (resto / 3600) as u32,
        ((resto % 3600) / 60) as u32,
        (resto % 60) as u32,
    );
    let z = dias + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let ano = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let ano = if mes <= 2 { ano + 1 } else { ano };
    (ano, mes, dia, hora, minuto, segundo)
}

/// Hora civil no fuso real do sistema (0.9.1; antes era UTC-3
/// fixo, errado fora do Recife). No Windows usa
/// SystemTimeToTzSpecificLocalTime com o fuso configurado; fora
/// do Windows ou em falha, cai para UTC-3.
pub fn civil_local(unix: u64) -> (i64, u32, u32, u32, u32, u32) {
    #[cfg(windows)]
    {
        if let Some(civil) = civil_local_windows(unix) {
            return civil;
        }
    }
    civil_utc_menos3(unix)
}

#[cfg(windows)]
fn civil_local_windows(unix: u64) -> Option<(i64, u32, u32, u32, u32, u32)> {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        ano: u16,
        mes: u16,
        dia_semana: u16,
        dia: u16,
        hora: u16,
        minuto: u16,
        segundo: u16,
        milissegundo: u16,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn FileTimeToSystemTime(
            arquivo: *const u64,
            sistema: *mut SystemTime,
        ) -> i32;
        fn SystemTimeToTzSpecificLocalTime(
            fuso: *const std::ffi::c_void,
            utc: *const SystemTime,
            local: *mut SystemTime,
        ) -> i32;
    }
    // FILETIME: intervalos de 100 ns desde 1601-01-01.
    let arquivo = unix.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let mut utc = SystemTime::default();
    let mut local = SystemTime::default();
    unsafe {
        if FileTimeToSystemTime(&arquivo, &mut utc) == 0 {
            return None;
        }
        // Fuso NULL = fuso atual do sistema.
        if SystemTimeToTzSpecificLocalTime(
            std::ptr::null(),
            &utc,
            &mut local,
        ) == 0
        {
            return None;
        }
    }
    Some((
        local.ano as i64,
        local.mes as u32,
        local.dia as u32,
        local.hora as u32,
        local.minuto as u32,
        local.segundo as u32,
    ))
}

pub fn agora_texto() -> String {
    data_hora_texto(agora_unix())
}

pub fn data_hora_texto(unix: u64) -> String {
    let (ano, mes, dia, hora, minuto, segundo) = civil_local(unix);
    format!("{dia:02}/{mes:02}/{ano} {hora:02}:{minuto:02}:{segundo:02}")
}

pub fn carimbo_arquivo(unix: u64) -> String {
    let (ano, mes, dia, hora, minuto, _) = civil_local(unix);
    format!("{ano}{mes:02}{dia:02}-{hora:02}{minuto:02}")
}

/// Temporário único por operação (pid + contador + nanos): duas
/// gravações simultâneas nunca disputam o mesmo .tmp fixo.
pub fn caminho_temporario_unico(caminho: &std::path::Path) -> PathBuf {
    static CONTADOR: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);
    let sequencia = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let nome = caminho
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "arquivo".into());
    let temporario = format!(
        ".{nome}.tmp-{}-{sequencia}-{nanos}",
        std::process::id()
    );
    match caminho.parent() {
        Some(pai) if !pai.as_os_str().is_empty() => pai.join(temporario),
        _ => PathBuf::from(temporario),
    }
}

/// Grava texto sem sobrescrever arquivo existente (exportações):
/// se o nome já existe, tenta "-2", "-3", … antes da extensão,
/// com criação exclusiva. Devolve o caminho realmente gravado.
pub fn escrever_sem_sobrescrever(
    caminho: &std::path::Path,
    conteudo: &str,
) -> Result<PathBuf, String> {
    escrever_bytes_sem_sobrescrever(caminho, conteudo.as_bytes())
}

pub fn escrever_bytes_sem_sobrescrever(
    caminho: &std::path::Path,
    conteudo: &[u8],
) -> Result<PathBuf, String> {
    if let Some(pai) = caminho.parent() {
        if !pai.as_os_str().is_empty() {
            std::fs::create_dir_all(pai)
                .map_err(|e| format!("criar pasta de exportação: {e}"))?;
        }
    }
    let tronco = caminho
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "exportacao".into());
    let extensao = caminho
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let pai = caminho.parent().unwrap_or_else(|| std::path::Path::new(""));
    for tentativa in 1..=100u32 {
        let candidato = if tentativa == 1 {
            caminho.to_path_buf()
        } else {
            pai.join(format!("{tronco}-{tentativa}{extensao}"))
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidato)
        {
            Ok(mut arquivo) => {
                arquivo
                    .write_all(conteudo)
                    .map_err(|e| format!("gravar exportação: {e}"))?;
                arquivo
                    .sync_all()
                    .map_err(|e| format!("gravar exportação: {e}"))?;
                return Ok(candidato);
            }
            Err(erro) if erro.kind() == std::io::ErrorKind::AlreadyExists => {
                continue;
            }
            Err(erro) => return Err(format!("gravar exportação: {erro}")),
        }
    }
    Err("já existem 100 exportações com esse nome; apague alguma e tente de novo".into())
}

// ---------------------------------------------------------------------
// Panic -> erro visível (nunca fechamento silencioso)
// ---------------------------------------------------------------------

static PANIC_TRATADO: AtomicBool = AtomicBool::new(false);

pub fn panic_sendo_tratado() -> bool {
    PANIC_TRATADO.load(Ordering::SeqCst)
}

pub fn texto_do_panic(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "erro interno sem mensagem".to_string()
    }
}

pub fn executar_protegido<T>(contexto: &str, f: impl FnOnce() -> T) -> Result<T, String> {
    PANIC_TRATADO.store(true, Ordering::SeqCst);
    let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    PANIC_TRATADO.store(false, Ordering::SeqCst);
    match resultado {
        Ok(valor) => Ok(valor),
        Err(payload) => {
            let texto = texto_do_panic(&*payload);
            log(&format!("erro interno em {contexto}: {texto}"));
            Err(format!(
                "Aconteceu um erro interno em {contexto}: {texto}\n\
                 O programa continua aberto. O registro está em {}",
                caminho_log().display()
            ))
        }
    }
}

// ---------------------------------------------------------------------
// Configurações (dados.json)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Preço do kWh em R$ (editável; o padrão é só um ponto de
    /// partida, não a tarifa real de ninguém).
    #[serde(default = "preco_padrao")]
    pub preco_kwh: f64,
    /// Alerta de GPU quente (°C).
    #[serde(default = "alerta_gpu_padrao")]
    pub alerta_gpu_c: f64,
    /// Alerta de CPU quente (°C, só com sensores completos).
    #[serde(default = "alerta_cpu_padrao")]
    pub alerta_cpu_c: f64,
    /// Alerta de disco quase cheio (% usado).
    #[serde(default = "alerta_disco_padrao")]
    pub alerta_disco_pct: f64,
    /// Configurações do overlay (0.3.0); dados.json antigo sem o
    /// campo cai nos padrões.
    #[serde(default)]
    pub overlay: overlay::ConfigOverlay,
    /// Controle de fans (0.4.0); dados.json antigo sem o campo cai
    /// nos padrões seguros (nada salvo, nada reaplicado sozinho).
    #[serde(default)]
    pub fans: FansConfig,
    /// Verificação automática de atualização no GitHub (0.5.0).
    /// Ligada por padrão; desligar em Configurações para a única
    /// chamada de rede do programa. Aplicar é sempre clique dele,
    /// mesmo com a verificação ligada.
    #[serde(default = "atualizacao_automatica_padrao")]
    pub atualizacao_automatica: bool,
    /// Tuning da GPU NVIDIA (0.7.0); dados.json antigo sem o
    /// campo cai nos padrões seguros (nenhum perfil, nada
    /// aplicado sozinho, restaurar ao fechar).
    #[serde(default)]
    pub tuning: tuning::TuningConfig,
    /// Liquid Glass (0.8.0): fundo acrílico do Windows 11 +
    /// superfícies de vidro fosco. Ligado por padrão; desligar em
    /// Configurações volta ao visual opaco da 0.7.0 (se o acrílico
    /// custar desempenho na tela dele, é um clique).
    #[serde(default = "vidro_liquid_padrao")]
    pub vidro_liquid: bool,
    /// Fan de notebook estilo NBFC (0.9.0): curva/manual salvos,
    /// modo somente leitura por padrão; nenhuma escrita em EC.
    #[serde(default)]
    pub notebook_fan: notebook_fan::NotebookFanConfig,
}

fn atualizacao_automatica_padrao() -> bool {
    true
}

fn vidro_liquid_padrao() -> bool {
    true
}

/// Percentuais de fan lembrados por id de controle (0.4.0).
/// Guardar não é aplicar: ao abrir o programa nenhum fan é
/// comandado sozinho — reaplicar é clique no botão "reaplicar
/// salvos" ou a opção `reaplicar_ao_ativar`, desligada por padrão.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FansConfig {
    /// id do controle -> percentual escolhido (0-100).
    #[serde(default)]
    pub salvos: std::collections::BTreeMap<String, f64>,
    /// Reaplicar os salvos ao ativar os sensores completos.
    /// Padrão desligado (seguro): fan só muda no clique.
    #[serde(default)]
    pub reaplicar_ao_ativar: bool,
    /// Marca explícita "permitir abaixo de 20%" da página Fans.
    /// Sem ela, percentual abaixo do piso é recusado em todo
    /// caminho (aplicar, reaplicar salvos, reaplicar ao ativar).
    #[serde(default)]
    pub permitir_abaixo_do_piso: bool,
}

impl FansConfig {
    pub fn validada(mut self) -> Self {
        self.salvos.retain(|id, percentual| {
            !id.trim().is_empty()
                && id.chars().count() <= sensores::MAX_TEXTO
                && !id.chars().any(|c| c.is_control())
                && percentual.is_finite()
                && (0.0..=100.0).contains(percentual)
        });
        // Teto de entradas: id estranho acumulado não vira arquivo
        // gigante nem reaplicação infinita.
        while self.salvos.len() > sensores::MAX_CONTROLES_FAN {
            let Some(ultimo) = self.salvos.keys().next_back().cloned()
            else {
                break;
            };
            self.salvos.remove(&ultimo);
        }
        for percentual in self.salvos.values_mut() {
            *percentual = percentual.round();
        }
        self
    }
}

fn preco_padrao() -> f64 {
    0.85
}
fn alerta_gpu_padrao() -> f64 {
    83.0
}
fn alerta_cpu_padrao() -> f64 {
    95.0
}
fn alerta_disco_padrao() -> f64 {
    90.0
}

impl Default for Config {
    fn default() -> Self {
        Config {
            preco_kwh: preco_padrao(),
            alerta_gpu_c: alerta_gpu_padrao(),
            alerta_cpu_c: alerta_cpu_padrao(),
            alerta_disco_pct: alerta_disco_padrao(),
            overlay: overlay::ConfigOverlay::default(),
            fans: FansConfig::default(),
            atualizacao_automatica: atualizacao_automatica_padrao(),
            tuning: tuning::TuningConfig::default(),
            vidro_liquid: vidro_liquid_padrao(),
            notebook_fan: notebook_fan::NotebookFanConfig::default(),
        }
    }
}

impl Config {
    /// Prende os valores em faixas sãs; entrada maluca vira limite,
    /// não quebra a conta.
    pub fn validada(mut self) -> Self {
        if !self.preco_kwh.is_finite() {
            self.preco_kwh = preco_padrao();
        }
        if !self.alerta_gpu_c.is_finite() {
            self.alerta_gpu_c = alerta_gpu_padrao();
        }
        if !self.alerta_cpu_c.is_finite() {
            self.alerta_cpu_c = alerta_cpu_padrao();
        }
        if !self.alerta_disco_pct.is_finite() {
            self.alerta_disco_pct = alerta_disco_padrao();
        }
        self.preco_kwh = self.preco_kwh.clamp(0.0, 100.0);
        self.alerta_gpu_c = self.alerta_gpu_c.clamp(40.0, 110.0);
        self.alerta_cpu_c = self.alerta_cpu_c.clamp(50.0, 120.0);
        self.alerta_disco_pct = self.alerta_disco_pct.clamp(50.0, 99.0);
        self.overlay = self.overlay.clone().validada();
        self.fans = self.fans.clone().validada();
        self.tuning = self.tuning.clone().validada();
        self.notebook_fan = self.notebook_fan.clone().validada();
        self
    }

    /// Teto de leitura do dados.json (config real tem poucos KB).
    pub const MAX_BYTES: u64 = 1024 * 1024;

    pub fn carregar_de(caminho: &std::path::Path) -> Config {
        let tamanho = match std::fs::metadata(caminho) {
            Ok(meta) => meta.len(),
            Err(_) => return Config::default(),
        };
        if tamanho > Self::MAX_BYTES {
            Self::guardar_backup_ilegivel(caminho, "grande demais");
            return Config::default();
        }
        match std::fs::read_to_string(caminho) {
            Ok(texto) => match serde_json::from_str::<Config>(&texto) {
                Ok(config) => config.validada(),
                Err(erro) => {
                    // Backup ANTES de cair para o padrão: o próximo
                    // salvamento não apaga os perfis antigos sem
                    // deixar cópia recuperável.
                    Self::guardar_backup_ilegivel(
                        caminho,
                        &format!("ilegível ({erro})"),
                    );
                    Config::default()
                }
            },
            Err(erro) => {
                log(&format!("dados.json não pôde ser lido ({erro}); usando padrões"));
                Config::default()
            }
        }
    }

    fn guardar_backup_ilegivel(caminho: &std::path::Path, motivo: &str) {
        let nome = caminho
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "dados.json".into());
        let destino_base = caminho.with_file_name(format!(
            "{nome}.ilegivel-{}",
            carimbo_arquivo(agora_unix())
        ));
        match std::fs::read(caminho) {
            Ok(bytes) => {
                match escrever_bytes_sem_sobrescrever(&destino_base, &bytes) {
                    Ok(destino) => log(&format!(
                        "dados.json {motivo}; cópia guardada em {} e padrões em uso",
                        destino.display()
                    )),
                    Err(erro) => log(&format!(
                        "dados.json {motivo}; backup falhou ({erro}); padrões em uso"
                    )),
                }
            }
            Err(erro) => log(&format!(
                "dados.json {motivo}; backup falhou ao ler ({erro}); padrões em uso"
            )),
        }
    }

    /// Salva na mutação, de forma atômica (temporário + troca).
    pub fn salvar_em(&self, caminho: &std::path::Path) -> Result<(), String> {
        if let Some(pai) = caminho.parent() {
            std::fs::create_dir_all(pai)
                .map_err(|e| format!("criar pasta de dados: {e}"))?;
        }
        let texto = serde_json::to_string_pretty(&self.clone().validada())
            .map_err(|e| format!("montar dados.json: {e}"))?;
        let temporario = caminho_temporario_unico(caminho);
        let gravacao = (|| -> Result<(), String> {
            let mut arquivo = std::fs::File::create(&temporario)
                .map_err(|e| format!("gravar configurações: {e}"))?;
            arquivo
                .write_all(texto.as_bytes())
                .map_err(|e| format!("gravar configurações: {e}"))?;
            arquivo
                .sync_all()
                .map_err(|e| format!("gravar configurações: {e}"))?;
            drop(arquivo);
            std::fs::rename(&temporario, caminho)
                .map_err(|e| format!("trocar configurações: {e}"))
        })();
        if gravacao.is_err() {
            let _ = std::fs::remove_file(&temporario);
        }
        gravacao
    }
}

// ---------------------------------------------------------------------
// Histórico (historico.jsonl, amostra a cada 5 s, retenção 7 dias)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Amostra {
    /// Unix (UTC) da amostra.
    pub t: u64,
    pub cpu: Option<f64>,
    /// Temperatura da CPU (só com sensores completos ativos).
    #[serde(default)]
    pub cpu_temp: Option<f64>,
    pub ram: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub gpu_uso: Option<f64>,
    pub gpu_w: Option<f64>,
    /// Bytes/s.
    pub rede_down: Option<f64>,
    pub rede_up: Option<f64>,
}

impl Amostra {
    pub fn vazia(t: u64) -> Self {
        Amostra {
            t,
            cpu: None,
            cpu_temp: None,
            ram: None,
            gpu_temp: None,
            gpu_uso: None,
            gpu_w: None,
            rede_down: None,
            rede_up: None,
        }
    }
}

/// Descarta amostras mais velhas que a retenção (e do futuro maluco).
pub fn podar(amostras: Vec<Amostra>, agora: u64, retencao_seg: u64) -> Vec<Amostra> {
    let corte = agora.saturating_sub(retencao_seg);
    amostras
        .into_iter()
        .filter(|a| a.t >= corte && a.t <= agora + 3600)
        .collect()
}

/// Teto de leitura do histórico: 7 dias a cada 5 s ≈ 121 mil
/// amostras (≈20 MB). Acima disso lê só a cauda (o mais recente),
/// alinhada à próxima quebra de linha.
pub const HISTORICO_MAX_BYTES_LEITURA: u64 = 64 * 1024 * 1024;


fn ler_cauda_limitada(caminho: &std::path::Path, teto: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut arquivo = std::fs::File::open(caminho).ok()?;
    let tamanho = arquivo.metadata().ok()?.len();
    if tamanho > teto {
        arquivo.seek(SeekFrom::Start(tamanho - teto)).ok()?;
        let mut bytes = Vec::with_capacity(teto as usize);
        arquivo.read_to_end(&mut bytes).ok()?;
        // Descarta a primeira linha parcial.
        let inicio = bytes
            .iter()
            .position(|b| *b == b'\n')
            .map(|i| i + 1)
            .unwrap_or(bytes.len());
        Some(String::from_utf8_lossy(&bytes[inicio..]).into_owned())
    } else {
        let mut texto = String::new();
        arquivo.read_to_string(&mut texto).ok()?;
        Some(texto)
    }
}

pub fn carregar_historico(caminho: &std::path::Path) -> Vec<Amostra> {
    let texto = match ler_cauda_limitada(caminho, HISTORICO_MAX_BYTES_LEITURA) {
        Some(t) => t,
        None => return Vec::new(),
    };
    let mut amostras: Vec<Amostra> = texto
        .lines()
        .filter_map(|linha| serde_json::from_str::<Amostra>(linha.trim()).ok())
        .collect();
    amostras.sort_by_key(|a| a.t);
    amostras
}

pub fn anexar_amostra(caminho: &std::path::Path, amostra: &Amostra) -> Result<(), String> {
    if let Some(pai) = caminho.parent() {
        let _ = std::fs::create_dir_all(pai);
    }
    let linha = serde_json::to_string(amostra).map_err(|e| e.to_string())?;
    let mut arquivo = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(caminho)
        .map_err(|e| format!("abrir histórico: {e}"))?;
    writeln!(arquivo, "{linha}").map_err(|e| format!("gravar histórico: {e}"))?;
    arquivo
        .sync_data()
        .map_err(|e| format!("gravar histórico: {e}"))
}

pub fn regravar_historico(caminho: &std::path::Path, amostras: &[Amostra]) -> Result<(), String> {
    if let Some(pai) = caminho.parent() {
        let _ = std::fs::create_dir_all(pai);
    }
    let temporario = caminho_temporario_unico(caminho);
    let gravacao = (|| -> Result<(), String> {
        {
            let mut arquivo = std::fs::File::create(&temporario)
                .map_err(|e| format!("criar histórico temporário: {e}"))?;
            for amostra in amostras {
                let linha =
                    serde_json::to_string(amostra).map_err(|e| e.to_string())?;
                writeln!(arquivo, "{linha}")
                    .map_err(|e| format!("gravar histórico: {e}"))?;
            }
            arquivo.sync_all().map_err(|e| e.to_string())?;
        }
        std::fs::rename(&temporario, caminho)
            .map_err(|e| format!("trocar histórico: {e}"))
    })();
    if gravacao.is_err() {
        let _ = std::fs::remove_file(&temporario);
    }
    gravacao
}

/// Ponto agregado do gráfico (média do balde, por métrica).
#[derive(Debug, Clone, Serialize)]
pub struct Ponto {
    pub t: u64,
    pub cpu: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub ram: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub gpu_uso: Option<f64>,
    pub gpu_w: Option<f64>,
    pub rede_down: Option<f64>,
    pub rede_up: Option<f64>,
}

fn media(valores: &[f64]) -> Option<f64> {
    if valores.is_empty() {
        None
    } else {
        Some(valores.iter().sum::<f64>() / valores.len() as f64)
    }
}

/// Agrupa as amostras do período em no máximo `max_pontos` baldes,
/// cada um com a média das métricas presentes (ausente continua
/// ausente, não vira zero).
pub fn agregar(amostras: &[Amostra], inicio: u64, fim: u64, max_pontos: usize) -> Vec<Ponto> {
    if fim <= inicio || max_pontos == 0 {
        return Vec::new();
    }
    let largura = ((fim - inicio) as f64 / max_pontos as f64).max(1.0);
    let mut baldes: Vec<Vec<&Amostra>> = vec![Vec::new(); max_pontos];
    for amostra in amostras {
        if amostra.t < inicio || amostra.t > fim {
            continue;
        }
        let indice = (((amostra.t - inicio) as f64 / largura) as usize).min(max_pontos - 1);
        baldes[indice].push(amostra);
    }
    let mut pontos = Vec::new();
    for (i, balde) in baldes.iter().enumerate() {
        if balde.is_empty() {
            continue;
        }
        let pegar = |f: &dyn Fn(&Amostra) -> Option<f64>| {
            media(&balde.iter().filter_map(|a| f(a)).collect::<Vec<_>>())
        };
        pontos.push(Ponto {
            t: inicio + (i as f64 * largura) as u64,
            cpu: pegar(&|a| a.cpu),
            cpu_temp: pegar(&|a| a.cpu_temp),
            ram: pegar(&|a| a.ram),
            gpu_temp: pegar(&|a| a.gpu_temp),
            gpu_uso: pegar(&|a| a.gpu_uso),
            gpu_w: pegar(&|a| a.gpu_w),
            rede_down: pegar(&|a| a.rede_down),
            rede_up: pegar(&|a| a.rede_up),
        });
    }
    pontos
}

/// (mínimo, média, máximo) dos valores presentes.
pub fn estatisticas(valores: &[Option<f64>]) -> Option<(f64, f64, f64)> {
    let presentes: Vec<f64> = valores.iter().filter_map(|v| *v).collect();
    if presentes.is_empty() {
        return None;
    }
    let minimo = presentes.iter().cloned().fold(f64::INFINITY, f64::min);
    let maximo = presentes.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    Some((minimo, media(&presentes)?, maximo))
}

// ---------------------------------------------------------------------
// Energia (só a GPU — CPU sem leitura não entra na conta)
// ---------------------------------------------------------------------

/// Integra a potência da GPU das amostras em kWh. Intervalo entre
/// amostras maior que 30 s (programa fechado/PC dormindo) não conta:
/// histórico só existe com o programa aberto.
pub fn integrar_kwh_amostras(amostras: &[Amostra]) -> f64 {
    let mut kwh = 0.0;
    for par in amostras.windows(2) {
        let (a, b) = (&par[0], &par[1]);
        let dt = b.t.saturating_sub(a.t);
        if dt == 0 || dt > 30 {
            continue;
        }
        if let (Some(wa), Some(wb)) = (a.gpu_w, b.gpu_w) {
            // Trapézio: média das duas pontas.
            kwh += (wa + wb) / 2.0 * dt as f64 / 3_600_000.0;
        }
    }
    kwh
}

/// Passo de integração ao vivo (sessão). dt preso em 0..=5 s para
/// um engasgo da thread não inventar energia.
pub fn integrar_passo_kwh(kwh: f64, watts: Option<f64>, dt_seg: f64) -> f64 {
    match watts {
        Some(w) if w.is_finite() && w >= 0.0 => {
            kwh + w * dt_seg.clamp(0.0, 5.0) / 3_600_000.0
        }
        _ => kwh,
    }
}

pub fn custo_reais(kwh: f64, preco_kwh: f64) -> f64 {
    if kwh.is_finite() && preco_kwh.is_finite() {
        kwh.max(0.0) * preco_kwh.max(0.0)
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------
// Alertas e frase de estado
// ---------------------------------------------------------------------

/// Alertas ativos agora, em texto pronto para o banner. `volumes`
/// é (letra, % usado).
pub fn avaliar_alertas(
    gpu_temp_c: Option<f64>,
    cpu_temp_c: Option<f64>,
    volumes: &[(String, f64)],
    config: &Config,
) -> Vec<String> {
    let mut alertas = Vec::new();
    if let Some(temp) = cpu_temp_c {
        if temp >= config.alerta_cpu_c {
            alertas.push(format!(
                "CPU quente: {} °C (limite {} °C)",
                formatar_numero(temp, 0),
                formatar_numero(config.alerta_cpu_c, 0)
            ));
        }
    }
    if let Some(temp) = gpu_temp_c {
        if temp >= config.alerta_gpu_c {
            alertas.push(format!(
                "GPU quente: {} °C (limite {} °C)",
                formatar_numero(temp, 0),
                formatar_numero(config.alerta_gpu_c, 0)
            ));
        }
    }
    for (letra, pct) in volumes {
        if *pct >= config.alerta_disco_pct {
            alertas.push(format!(
                "Disco {letra} quase cheio: {}% usado (limite {}%)",
                formatar_numero(*pct, 0),
                formatar_numero(config.alerta_disco_pct, 0)
            ));
        }
    }
    alertas
}

/// Identidade estável de um alerta (sem o valor que muda a cada
/// segundo), para registrar no log só na transição.
pub fn chave_alerta(alerta: &str) -> &str {
    alerta.split(':').next().unwrap_or(alerta).trim()
}

/// Frase de estado geral da tela inicial, honesta com o que falta.
pub fn frase_estado(
    cpu_pct: Option<f64>,
    ram_pct: Option<f64>,
    gpu_temp_c: Option<f64>,
    cpu_temp_c: Option<f64>,
    alertas: &[String],
) -> String {
    if !alertas.is_empty() {
        return format!("Atenção: {}", alertas.join(" · "));
    }
    let quente = gpu_temp_c.map(|t| t >= 75.0).unwrap_or(false)
        || cpu_temp_c.map(|t| t >= 85.0).unwrap_or(false);
    let pesado = cpu_pct.map(|c| c >= 85.0).unwrap_or(false)
        || ram_pct.map(|r| r >= 90.0).unwrap_or(false);
    if quente && pesado {
        "PC trabalhando forte e esquentando — de olho nas temperaturas.".into()
    } else if quente {
        "Esquentando, mas dentro do limite configurado.".into()
    } else if pesado {
        "PC sob carga alta agora.".into()
    } else if cpu_pct.is_none() && ram_pct.is_none() {
        "Medindo o PC…".into()
    } else {
        "Tudo tranquilo por aqui.".into()
    }
}

// ---------------------------------------------------------------------
// Formatação pt-BR
// ---------------------------------------------------------------------

/// Número pt-BR: milhar com ponto, decimal com vírgula.
pub fn formatar_numero(valor: f64, casas: usize) -> String {
    if !valor.is_finite() {
        return "sem leitura".into();
    }
    let negativo = valor < 0.0;
    let texto = format!("{:.*}", casas, valor.abs());
    let (inteiro, decimal) = match texto.split_once('.') {
        Some((i, d)) => (i.to_string(), Some(d.to_string())),
        None => (texto, None),
    };
    let mut agrupado = String::new();
    for (i, c) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i) % 3 == 0 {
            agrupado.push('.');
        }
        agrupado.push(c);
    }
    let mut saida = if negativo {
        format!("-{agrupado}")
    } else {
        agrupado
    };
    if let Some(d) = decimal {
        saida.push(',');
        saida.push_str(&d);
    }
    saida
}

pub fn formatar_bytes(bytes: u64) -> String {
    const UNIDADES: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut valor = bytes as f64;
    let mut i = 0;
    while valor >= 1024.0 && i < UNIDADES.len() - 1 {
        valor /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{} {}", formatar_numero(valor, 1), UNIDADES[i])
    }
}

/// Taxa de rede em bytes/s -> texto (KB/s, MB/s...).
pub fn formatar_taxa(bytes_por_seg: f64) -> String {
    if !bytes_por_seg.is_finite() || bytes_por_seg < 0.0 {
        return "sem leitura".into();
    }
    format!("{}/s", formatar_bytes(bytes_por_seg.round() as u64))
}

pub fn formatar_reais(valor: f64) -> String {
    format!("R$ {}", formatar_numero(valor, 2))
}

pub fn formatar_kwh(kwh: f64) -> String {
    if kwh < 0.01 {
        format!("{} Wh", formatar_numero(kwh * 1000.0, 1))
    } else {
        format!("{} kWh", formatar_numero(kwh, 3))
    }
}

/// CSV pt-BR (separador ; e decimal com vírgula) do histórico.
pub fn csv_historico(amostras: &[Amostra]) -> String {
    let mut saida = String::from(
        "data_hora;cpu_pct;cpu_temp_c;ram_pct;gpu_temp_c;gpu_uso_pct;gpu_watts;rede_down_bytes_s;rede_up_bytes_s\n",
    );
    let campo = |v: Option<f64>, casas: usize| match v {
        Some(x) => formatar_numero(x, casas),
        None => String::new(),
    };
    for a in amostras {
        saida.push_str(&format!(
            "{};{};{};{};{};{};{};{};{}\n",
            data_hora_texto(a.t),
            campo(a.cpu, 1),
            campo(a.cpu_temp, 0),
            campo(a.ram, 1),
            campo(a.gpu_temp, 0),
            campo(a.gpu_uso, 0),
            campo(a.gpu_w, 1),
            campo(a.rede_down, 0),
            campo(a.rede_up, 0),
        ));
    }
    saida
}

// ---------------------------------------------------------------------
// Testes da lógica pura
// ---------------------------------------------------------------------

#[cfg(test)]
mod testes {
    use super::*;

    fn amostra(t: u64, cpu: Option<f64>, gpu_w: Option<f64>) -> Amostra {
        Amostra {
            cpu,
            gpu_w,
            ..Amostra::vazia(t)
        }
    }

    #[test]
    fn pasta_dados_mesma_regra_do_instalador() {
        let exe = Some(PathBuf::from("/opt/lastro/LastroRust.exe"));
        let temp = PathBuf::from("/tmp");
        // Conhecida do sistema ganha do ambiente.
        assert_eq!(
            escolher_pasta_dados(
                Some(PathBuf::from("/home/u/AppData/Local")),
                &[Some("/adulterado".into())],
                false,
                exe.clone(),
                temp.clone(),
            ),
            PathBuf::from("/home/u/AppData/Local/LastroRust")
        );
        // Windows (confiar_ambiente=false): ambiente ignorado,
        // mesmo absoluto — cai na reserva ao lado do exe.
        assert_eq!(
            escolher_pasta_dados(
                None,
                &[Some("/adulterado".into()), Some("/roaming".into())],
                false,
                exe.clone(),
                temp.clone(),
            ),
            PathBuf::from("/opt/lastro/LastroRust-dados")
        );
        // Fora do Windows: ambiente absoluto vale, relativo não.
        assert_eq!(
            escolher_pasta_dados(
                None,
                &[Some("relativo".into()), Some("/roaming".into())],
                true,
                exe.clone(),
                temp.clone(),
            ),
            PathBuf::from("/roaming/LastroRust")
        );
        assert_eq!(
            escolher_pasta_dados(
                None,
                &[Some(".".into()), Some(String::new())],
                true,
                exe.clone(),
                temp.clone(),
            ),
            PathBuf::from("/opt/lastro/LastroRust-dados")
        );
        // Sem exe utilizável: temporária absoluta; nunca ".".
        let reserva = escolher_pasta_dados(
            None,
            &[],
            false,
            Some(PathBuf::from("LastroRust.exe")),
            temp,
        );
        assert_eq!(reserva, PathBuf::from("/tmp/LastroRust-dados"));
        assert!(reserva.is_absolute());
        // Conhecida não absoluta é recusada (fail-closed).
        assert_eq!(
            escolher_pasta_dados(
                Some(PathBuf::from("relativo")),
                &[],
                false,
                exe,
                PathBuf::from("/tmp"),
            ),
            PathBuf::from("/opt/lastro/LastroRust-dados")
        );
        // A função real nunca devolve caminho relativo.
        assert!(pasta_dados().is_absolute());
    }

    #[test]
    fn numero_pt_br() {
        assert_eq!(formatar_numero(1234.5, 1), "1.234,5");
        assert_eq!(formatar_numero(0.85, 2), "0,85");
        assert_eq!(formatar_numero(1000000.0, 0), "1.000.000");
        assert_eq!(formatar_numero(-12.34, 2), "-12,34");
        assert_eq!(formatar_reais(2.5), "R$ 2,50");
    }

    #[test]
    fn bytes_e_taxa() {
        assert_eq!(formatar_bytes(512), "512 B");
        assert_eq!(formatar_bytes(1536), "1,5 KB");
        assert_eq!(formatar_bytes(8 * 1024 * 1024 * 1024), "8,0 GB");
        assert_eq!(formatar_taxa(2.0 * 1024.0 * 1024.0), "2,0 MB/s");
        assert_eq!(formatar_taxa(f64::NAN), "sem leitura");
    }

    #[test]
    fn data_hora_recife() {
        // 2026-12-28 12:00 UTC = 09:00 no Recife.
        assert_eq!(data_hora_texto(1_798_459_200), "28/12/2026 09:00:00");
        assert_eq!(data_hora_texto(10_800), "01/01/1970 00:00:00");
    }

    #[test]
    fn config_ciclo_fechar_reabrir() {
        let pasta = std::env::temp_dir().join(format!("lastro-teste-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&pasta);
        let caminho = pasta.join("dados.json");
        let mut config = Config {
            preco_kwh: 1.23,
            alerta_gpu_c: 80.0,
            alerta_cpu_c: 90.0,
            alerta_disco_pct: 92.0,
            overlay: overlay::ConfigOverlay::default(),
            fans: FansConfig::default(),
            atualizacao_automatica: false,
            tuning: tuning::TuningConfig::default(),
            vidro_liquid: false,
            notebook_fan: notebook_fan::NotebookFanConfig::default(),
        };
        config.overlay.modelo = "barra".into();
        config.overlay.canto = "inferior-direito".into();
        config.overlay.opacidade = 0.5;
        config.overlay.atalho = "Ctrl+Alt+O".into();
        config.overlay.metricas.clocks = false;
        config.overlay.metricas.api_grafica = false;
        config
            .fans
            .salvos
            .insert("/lpc/x|/lpc/x/control/0".into(), 50.0);
        config.fans.reaplicar_ao_ativar = true;
        config.salvar_em(&caminho).unwrap();
        let lida = Config::carregar_de(&caminho);
        assert!((lida.preco_kwh - 1.23).abs() < 1e-9);
        assert_eq!(lida.alerta_gpu_c, 80.0);
        assert_eq!(lida.alerta_disco_pct, 92.0);
        assert_eq!(lida.overlay.modelo, "barra");
        assert_eq!(lida.overlay.canto, "inferior-direito");
        assert_eq!(lida.overlay.opacidade, 0.5);
        assert_eq!(lida.overlay.atalho, "Ctrl+Alt+O");
        assert!(!lida.overlay.metricas.clocks);
        assert!(!lida.overlay.metricas.api_grafica);
        assert_eq!(
            lida.fans.salvos.get("/lpc/x|/lpc/x/control/0"),
            Some(&50.0)
        );
        assert!(lida.fans.reaplicar_ao_ativar);
        // Atualização automática desligada por ele persiste.
        assert!(!lida.atualizacao_automatica);
        // Liquid Glass desligado por ele persiste.
        assert!(!lida.vidro_liquid);
        // dados.json da 0.2.1 (sem overlay) abre com padrões.
        std::fs::write(&caminho, "{\"preco_kwh\":1.5}").unwrap();
        let antiga = Config::carregar_de(&caminho);
        assert_eq!(antiga.preco_kwh, 1.5);
        assert_eq!(antiga.overlay.atalho, "Ctrl+Shift+O");
        // Sem o campo api_grafica (0.9.8-): métrica ligada.
        assert!(antiga.overlay.metricas.api_grafica);
        // Sem o campo modelo (0.9.9-): modelo completo.
        assert_eq!(antiga.overlay.modelo, "completo");
        // Sem o campo fans: padrão seguro, nada reaplicado sozinho.
        assert!(antiga.fans.salvos.is_empty());
        assert!(!antiga.fans.reaplicar_ao_ativar);
        assert!(!antiga.fans.permitir_abaixo_do_piso);
        // Sem o campo (dados.json antigo): verificação ligada.
        assert!(antiga.atualizacao_automatica);
        // Sem o campo vidro_liquid: Liquid Glass ligado (padrão).
        assert!(antiga.vidro_liquid);
        // Arquivo quebrado -> padrões, sem quebrar.
        std::fs::write(&caminho, "{quebrado").unwrap();
        assert_eq!(Config::carregar_de(&caminho).preco_kwh, preco_padrao());
        // Valores malucos são presos na faixa.
        let maluca = Config {
            preco_kwh: -5.0,
            alerta_gpu_c: 999.0,
            alerta_cpu_c: f64::NAN,
            alerta_disco_pct: 10.0,
            overlay: overlay::ConfigOverlay::default(),
            fans: FansConfig {
                salvos: [
                    ("/lpc/x|/lpc/x/control/0".to_string(), 50.4),
                    ("".to_string(), 50.0),
                    ("/gpu|/gpu/control/0".to_string(), 150.0),
                ]
                .into_iter()
                .collect(),
                reaplicar_ao_ativar: true,
                permitir_abaixo_do_piso: false,
            },
            atualizacao_automatica: true,
            tuning: tuning::TuningConfig::default(),
            vidro_liquid: true,
            notebook_fan: notebook_fan::NotebookFanConfig::default(),
        }
        .validada();
        assert_eq!(maluca.preco_kwh, 0.0);
        assert_eq!(maluca.alerta_gpu_c, 110.0);
        assert_eq!(maluca.alerta_disco_pct, 50.0);
        // Fans salvos: id vazio e percentual maluco fora, resto
        // arredondado; reaplicar continua como ele deixou.
        assert_eq!(maluca.fans.salvos.len(), 1);
        assert_eq!(
            maluca.fans.salvos.get("/lpc/x|/lpc/x/control/0"),
            Some(&50.0)
        );
        assert!(maluca.fans.reaplicar_ao_ativar);
        assert!(!maluca.fans.permitir_abaixo_do_piso);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn historico_poda_e_agregacao() {
        let agora = 1_000_000;
        let amostras = vec![
            amostra(agora - RETENCAO_HISTORICO_SEG - 10, Some(10.0), None),
            amostra(agora - 3600, Some(20.0), Some(100.0)),
            amostra(agora - 1800, Some(40.0), Some(120.0)),
            amostra(agora, None, None),
        ];
        let podadas = podar(amostras, agora, RETENCAO_HISTORICO_SEG);
        assert_eq!(podadas.len(), 3);
        let pontos = agregar(&podadas, agora - 3600, agora, 2);
        assert_eq!(pontos.len(), 2);
        assert_eq!(pontos[0].cpu, Some(20.0));
        assert_eq!(pontos[1].cpu, Some(40.0));
        let stats = estatisticas(&[Some(10.0), None, Some(30.0)]).unwrap();
        assert_eq!(stats, (10.0, 20.0, 30.0));
        assert!(estatisticas(&[None, None]).is_none());
    }

    #[test]
    fn energia_e_custo() {
        // 100 W constantes por 1 hora em amostras de 5 s = 0,1 kWh.
        let amostras: Vec<Amostra> = (0..=720)
            .map(|i| amostra(i * 5, None, Some(100.0)))
            .collect();
        let kwh = integrar_kwh_amostras(&amostras);
        assert!((kwh - 0.1).abs() < 1e-9, "kwh={kwh}");
        // Buraco maior que 30 s não conta (programa fechado).
        let com_buraco = vec![
            amostra(0, None, Some(100.0)),
            amostra(5, None, Some(100.0)),
            amostra(3605, None, Some(100.0)),
            amostra(3610, None, Some(100.0)),
        ];
        let kwh2 = integrar_kwh_amostras(&com_buraco);
        assert!((kwh2 - 100.0 * 10.0 / 3_600_000.0).abs() < 1e-12);
        // Sem leitura de potência, nada é inventado.
        assert_eq!(integrar_passo_kwh(1.0, None, 1.0), 1.0);
        assert!((custo_reais(0.1, 0.85) - 0.085).abs() < 1e-12);
        assert_eq!(formatar_kwh(0.005), "5,0 Wh");
    }

    #[test]
    fn alertas_e_frase() {
        let config = Config::default();
        let alertas = avaliar_alertas(
            Some(90.0),
            Some(99.0),
            &[("C:".into(), 95.0), ("D:".into(), 50.0)],
            &config,
        );
        assert_eq!(alertas.len(), 3);
        assert!(alertas[0].contains("CPU quente"));
        assert!(alertas[1].contains("GPU quente"));
        assert!(alertas[2].contains("C:"));
        // Sem leitura de GPU não dispara alerta falso.
        assert!(avaliar_alertas(None, None, &[], &config).is_empty());
        assert_eq!(
            frase_estado(Some(10.0), Some(40.0), Some(50.0), Some(55.0), &[]),
            "Tudo tranquilo por aqui."
        );
        assert!(frase_estado(None, None, None, None, &[]).contains("Medindo"));
        // A chave do alerta não muda quando o valor muda.
        assert_eq!(chave_alerta("GPU quente: 90 °C (limite 83 °C)"), "GPU quente");
        assert_eq!(
            chave_alerta("Disco C: quase cheio: 95% usado (limite 90%)"),
            "Disco C"
        );
    }

    #[test]
    fn csv_pt_br() {
        let mut a = amostra(1_700_000_000, Some(12.5), Some(95.0));
        a.gpu_temp = Some(60.0);
        let csv = csv_historico(&[a]);
        assert!(csv.starts_with("data_hora;cpu_pct;"));
        assert!(csv.contains(";12,5;"));
        assert!(csv.contains(";60;"));
    }

    #[test]
    fn historico_arquivo_ciclo() {
        let pasta =
            std::env::temp_dir().join(format!("lastro-hist-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&pasta);
        let caminho = pasta.join("historico.jsonl");
        anexar_amostra(&caminho, &amostra(100, Some(1.0), None)).unwrap();
        anexar_amostra(&caminho, &amostra(105, Some(2.0), Some(50.0))).unwrap();
        // Linha quebrada no meio não derruba a leitura.
        std::fs::write(
            &caminho,
            format!(
                "{}\nlinha quebrada\n",
                std::fs::read_to_string(&caminho).unwrap().trim_end()
            ),
        )
        .unwrap();
        let lidas = carregar_historico(&caminho);
        assert_eq!(lidas.len(), 2);
        regravar_historico(&caminho, &lidas[..1]).unwrap();
        assert_eq!(carregar_historico(&caminho).len(), 1);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn log_escapa_quebras_e_corta() {
        assert_eq!(escapar_log("a\nb\rc"), "a\\nb\\rc");
        assert_eq!(escapar_log("normal çã"), "normal çã");
        assert!(!escapar_log("x\u{1b}[31m").contains('\u{1b}'));
        let longa = escapar_log(&"a".repeat(LOG_MAX_LINHA + 500));
        assert!(longa.len() <= LOG_MAX_LINHA + "…[cortado]".len());
        assert!(longa.ends_with("[cortado]"));
    }

    #[test]
    fn exportacao_nao_sobrescreve() {
        let pasta = std::env::temp_dir()
            .join(format!("lastro-export-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&pasta);
        let caminho = pasta.join("historico.csv");
        let primeiro = escrever_sem_sobrescrever(&caminho, "um").unwrap();
        let segundo = escrever_sem_sobrescrever(&caminho, "dois").unwrap();
        assert_eq!(primeiro, caminho);
        assert_eq!(segundo, pasta.join("historico-2.csv"));
        assert_eq!(std::fs::read_to_string(&primeiro).unwrap(), "um");
        assert_eq!(std::fs::read_to_string(&segundo).unwrap(), "dois");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn dados_ilegivel_ganha_backup_e_tmp_unico() {
        let pasta = std::env::temp_dir()
            .join(format!("lastro-backup-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&pasta);
        let caminho = pasta.join("dados.json");
        std::fs::write(&caminho, "{quebrado com perfis").unwrap();
        let config = Config::carregar_de(&caminho);
        assert_eq!(config.preco_kwh, preco_padrao());
        let backups: Vec<_> = std::fs::read_dir(&pasta)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name().to_string_lossy().contains(".ilegivel-")
            })
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(
            std::fs::read_to_string(backups[0].path()).unwrap(),
            "{quebrado com perfis"
        );
        // Temporários nunca repetem o nome.
        assert_ne!(
            caminho_temporario_unico(&caminho),
            caminho_temporario_unico(&caminho)
        );
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
