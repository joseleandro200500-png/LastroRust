//! Overlay completo tipo RivaTuner (0.7.0) — lógica pura.
//!
//! Sem injeção no jogo, sem hook, sem limitador de FPS. Quem mede
//! os quadros é o PresentMon oficial da Intel (MIT, binário de
//! console 2.6.1 sem modificação, embutido com hash conferido),
//! rodando no componente elevado já existente e lendo eventos ETW
//! fora do processo do jogo. Aqui fica o que é testável sem
//! Windows: parser da linha CSV do PresentMon 2.6.1
//! (--v2_metrics), estatísticas de frametime (FPS, 1% e 0,1%
//! low), janela móvel, captura de sessão + CSV pt-BR, filtro de
//! processo/jogo e configurações do overlay.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const PRESENTMON_VERSAO: &str = "2.6.1";
pub const PRESENTMON_ARQUIVO: &str = "PresentMon-2.6.1-x64.exe";
pub const PRESENTMON_SHA256: &str =
    "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
pub const MAX_LINHA_PRESENTMON: usize = 4096;
pub const MAX_QUADROS_LOTE: usize = 2000;
/// Janela móvel das estatísticas ao vivo (segundos de quadros).
pub const JANELA_SEG: f64 = 20.0;
pub const MAX_QUADROS_JANELA: usize = 20_000;
pub const MAX_QUADROS_CAPTURA: usize = 2_000_000;

// ---------------------------------------------------------------------
// Configurações do overlay (persistidas em dados.json)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricasOverlay {
    #[serde(default = "sim")]
    pub fps: bool,
    #[serde(default = "sim")]
    pub frametime: bool,
    #[serde(default = "sim")]
    pub grafico: bool,
    #[serde(default = "sim")]
    pub cpu: bool,
    #[serde(default = "sim")]
    pub gpu: bool,
    #[serde(default = "sim")]
    pub ram: bool,
    #[serde(default = "sim")]
    pub vram: bool,
    #[serde(default = "sim")]
    pub clocks: bool,
    /// API gráfica do jogo (0.9.9): DirectX 11/12, Vulkan ou
    /// OpenGL, detectada pelos módulos carregados do processo
    /// alvo (sem injeção). dados.json antigo sem o campo liga.
    #[serde(default = "sim")]
    pub api_grafica: bool,
}

fn sim() -> bool {
    true
}

impl Default for MetricasOverlay {
    fn default() -> Self {
        MetricasOverlay {
            fps: true,
            frametime: true,
            grafico: true,
            cpu: true,
            gpu: true,
            ram: true,
            vram: true,
            clocks: true,
            api_grafica: true,
        }
    }
}

/// Atalhos globais oferecidos (sem conflito comum conhecido).
pub const ATALHOS_OVERLAY: &[&str] = &[
    "Ctrl+Shift+O",
    "Ctrl+Alt+O",
    "Ctrl+Shift+F12",
    "Alt+Shift+O",
];
pub const ATALHOS_CAPTURA: &[&str] = &[
    "Ctrl+Shift+C",
    "Ctrl+Alt+C",
    "Ctrl+Shift+F11",
    "Alt+Shift+C",
];
pub const CANTOS_OVERLAY: &[&str] = &[
    "superior-esquerdo",
    "superior-direito",
    "inferior-esquerdo",
    "inferior-direito",
];
pub const TAMANHOS_OVERLAY: &[&str] = &["pequeno", "medio", "grande"];
/// Modelos (presets) do overlay (0.9.10). "completo" é o desenho
/// de sempre; os outros são blocos menores para quem quer menos
/// tela ocupada. Os toggles de métricas continuam valendo dentro
/// de cada modelo no que ele mostra (ex.: gráfico só existe no
/// completo; RAM/VRAM/clocks não entram no compacto/mínimo).
pub const MODELOS_OVERLAY: &[&str] = &["completo", "compacto", "minimo", "barra"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigOverlay {
    /// Modelo de desenho; dados.json antigo sem o campo = completo.
    #[serde(default = "modelo_padrao")]
    pub modelo: String,
    #[serde(default = "canto_padrao")]
    pub canto: String,
    #[serde(default = "tamanho_padrao")]
    pub tamanho: String,
    /// Opacidade do fundo do overlay (0,30 a 1,00).
    #[serde(default = "opacidade_padrao")]
    pub opacidade: f64,
    #[serde(default)]
    pub metricas: MetricasOverlay,
    #[serde(default = "atalho_padrao")]
    pub atalho: String,
    #[serde(default = "atalho_captura_padrao")]
    pub atalho_captura: String,
    /// Só mostrar quando um jogo estiver em primeiro plano.
    #[serde(default = "sim")]
    pub so_jogo: bool,
}

fn modelo_padrao() -> String {
    "completo".into()
}
fn canto_padrao() -> String {
    "superior-esquerdo".into()
}
fn tamanho_padrao() -> String {
    "medio".into()
}
fn opacidade_padrao() -> f64 {
    0.82
}
fn atalho_padrao() -> String {
    "Ctrl+Shift+O".into()
}
fn atalho_captura_padrao() -> String {
    "Ctrl+Shift+C".into()
}

impl Default for ConfigOverlay {
    fn default() -> Self {
        ConfigOverlay {
            modelo: modelo_padrao(),
            canto: canto_padrao(),
            tamanho: tamanho_padrao(),
            opacidade: opacidade_padrao(),
            metricas: MetricasOverlay::default(),
            atalho: atalho_padrao(),
            atalho_captura: atalho_captura_padrao(),
            so_jogo: true,
        }
    }
}

impl ConfigOverlay {
    pub fn validada(mut self) -> Self {
        if !MODELOS_OVERLAY.contains(&self.modelo.as_str()) {
            self.modelo = modelo_padrao();
        }
        if !CANTOS_OVERLAY.contains(&self.canto.as_str()) {
            self.canto = canto_padrao();
        }
        if !TAMANHOS_OVERLAY.contains(&self.tamanho.as_str()) {
            self.tamanho = tamanho_padrao();
        }
        if !self.opacidade.is_finite() {
            self.opacidade = opacidade_padrao();
        }
        self.opacidade = self.opacidade.clamp(0.30, 1.00);
        if !ATALHOS_OVERLAY.contains(&self.atalho.as_str()) {
            self.atalho = atalho_padrao();
        }
        if !ATALHOS_CAPTURA.contains(&self.atalho_captura.as_str())
            || self.atalho_captura == self.atalho
        {
            self.atalho_captura = atalho_captura_padrao();
        }
        self
    }

    /// Escala do desenho conforme o tamanho escolhido.
    pub fn escala(&self) -> f64 {
        match self.tamanho.as_str() {
            "pequeno" => 0.85,
            "grande" => 1.25,
            _ => 1.0,
        }
    }

    /// Modelo normalizado (desconhecido vira completo).
    pub fn modelo(&self) -> &'static str {
        match self.modelo.as_str() {
            "compacto" => "compacto",
            "minimo" => "minimo",
            "barra" => "barra",
            _ => "completo",
        }
    }
}

/// O modelo mostra esta métrica (antes do toggle do usuário)?
/// Completo mostra tudo; compacto fica com FPS/frametime/API/
/// CPU/GPU; mínimo só FPS + API; barra FPS/frametime/API/CPU/
/// GPU/RAM em uma linha. Gráfico, VRAM e clocks só no completo.
pub fn modelo_mostra(modelo: &str, metrica: &str) -> bool {
    match modelo {
        "compacto" => matches!(
            metrica,
            "fps" | "frametime" | "api_grafica" | "cpu" | "gpu"
        ),
        "minimo" => matches!(metrica, "fps" | "api_grafica"),
        "barra" => matches!(
            metrica,
            "fps" | "frametime" | "api_grafica" | "cpu" | "gpu" | "ram"
        ),
        _ => true,
    }
}

/// Dimensões da janela por modelo (lógica pura; a janela nativa
/// só posiciona no canto e prende à área do monitor).
/// `caracteres_barra` é o tamanho do texto da linha única da
/// barra, para a faixa caber sem cortar.
pub fn dimensoes_modelo(
    modelo: &str,
    escala: f64,
    linhas: usize,
    tem_fps: bool,
    tem_grafico: bool,
    tem_nota: bool,
    caracteres_barra: usize,
) -> (i32, i32) {
    let escala = if escala.is_finite() && escala > 0.0 {
        escala
    } else {
        1.0
    };
    let (largura, altura) = match modelo {
        "compacto" => {
            let mut altura = 12.0 + 19.0; // margem + título
            if tem_fps {
                altura += 30.0;
            }
            altura += linhas as f64 * 18.0;
            if tem_nota {
                altura += 17.0;
            }
            altura += 8.0;
            (252.0, altura)
        }
        "minimo" => {
            let mut altura = 10.0;
            if tem_fps {
                altura += 30.0;
            }
            altura += linhas as f64 * 16.0;
            altura += 6.0;
            (148.0, altura)
        }
        "barra" => {
            // ~7,4 px por caractere a 13 px + respiro das bordas;
            // faixa fina de uma linha, sem título nem gráfico.
            let largura =
                (caracteres_barra as f64 * 7.4 + 30.0).clamp(220.0, 980.0);
            (largura, 34.0)
        }
        _ => {
            let mut altura = 14.0 + 20.0; // margem + título
            if tem_fps {
                altura += 34.0;
            }
            altura += linhas as f64 * 19.0;
            if tem_grafico {
                altura += 52.0;
            }
            if tem_nota {
                altura += 18.0;
            }
            altura += 10.0;
            (320.0, altura)
        }
    };
    (
        (largura * escala).round() as i32,
        (altura * escala).round() as i32,
    )
}

/// (modificadores Win32, tecla virtual) de um atalho oferecido.
/// MOD_ALT=0x1, MOD_CONTROL=0x2, MOD_SHIFT=0x4.
pub fn atalho_teclas(atalho: &str) -> Option<(u32, u32)> {
    const ALT: u32 = 0x1;
    const CTRL: u32 = 0x2;
    const SHIFT: u32 = 0x4;
    match atalho {
        "Ctrl+Shift+O" => Some((CTRL | SHIFT, 0x4F)),
        "Ctrl+Alt+O" => Some((CTRL | ALT, 0x4F)),
        "Ctrl+Shift+F12" => Some((CTRL | SHIFT, 0x7B)),
        "Alt+Shift+O" => Some((ALT | SHIFT, 0x4F)),
        "Ctrl+Shift+C" => Some((CTRL | SHIFT, 0x43)),
        "Ctrl+Alt+C" => Some((CTRL | ALT, 0x43)),
        "Ctrl+Shift+F11" => Some((CTRL | SHIFT, 0x7A)),
        "Alt+Shift+C" => Some((ALT | SHIFT, 0x43)),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// Quadro do PresentMon 2.6.1 (--v2_metrics)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuadroPresente {
    pub aplicativo: String,
    pub pid: u32,
    /// CPUStartTime (segundos desde o início da captura).
    pub tempo_s: f64,
    /// FrameTime (ms entre quadros).
    pub frame_ms: f64,
    /// DisplayedTime (ms); None quando o CSV traz NA.
    pub exibido_ms: Option<f64>,
    pub modo: String,
}

/// Índices das colunas que usamos, lidos do cabeçalho real do CSV
/// (nunca posição chutada).
#[derive(Debug, Clone)]
pub struct CabecalhoPresentMon {
    aplicativo: usize,
    pid: usize,
    tempo: usize,
    frame: usize,
    exibido: Option<usize>,
    modo: Option<usize>,
    total: usize,
}

impl CabecalhoPresentMon {
    pub fn de_linha(linha: &str) -> Option<CabecalhoPresentMon> {
        if linha.len() > MAX_LINHA_PRESENTMON {
            return None;
        }
        let colunas: Vec<&str> = linha.trim().split(',').map(|c| c.trim()).collect();
        let achar = |nome: &str| colunas.iter().position(|c| *c == nome);
        Some(CabecalhoPresentMon {
            aplicativo: achar("Application")?,
            pid: achar("ProcessID")?,
            tempo: achar("CPUStartTime")?,
            frame: achar("FrameTime")?,
            exibido: achar("DisplayedTime"),
            modo: achar("PresentMode"),
            total: colunas.len(),
        })
    }
}

fn texto_limpo(texto: &str, max: usize) -> Option<String> {
    let limpo: String = texto.chars().filter(|c| !c.is_control()).collect();
    let limpo = limpo.trim().to_string();
    if limpo.is_empty() || limpo.chars().count() > max {
        None
    } else {
        Some(limpo)
    }
}

fn numero_csv(texto: &str) -> Option<f64> {
    let valor: f64 = texto.trim().parse().ok()?;
    if valor.is_finite() {
        Some(valor)
    } else {
        None
    }
}

/// FrameTime sã: entre 0,01 ms e 10.000 ms (0.9.1). O teto antigo
/// de 1000 ms descartava justamente o freeze de 2 s: FPS/1%/0,1%
/// low e a captura inflavam no pior stutter. Acima de 10 s é lixo
/// de medição (ou jogo pausado/minimizado) e continua descartado —
/// mas contado em `descartados`, nunca some em silêncio.
pub const FRAME_MS_MAX: f64 = 10_000.0;
/// Acima disso o quadro é um freeze marcado nas estatísticas/CSV.
pub const FREEZE_MS: f64 = 1000.0;

pub fn frame_ms_valido(valor: f64) -> bool {
    valor.is_finite() && (0.01..=FRAME_MS_MAX).contains(&valor)
}

pub fn eh_freeze(frame_ms: f64) -> bool {
    frame_ms_valido(frame_ms) && frame_ms > FREEZE_MS
}

impl CabecalhoPresentMon {
    pub fn analisar_linha(&self, linha: &str) -> Option<QuadroPresente> {
        if linha.len() > MAX_LINHA_PRESENTMON {
            return None;
        }
        let campos: Vec<&str> = linha.trim().split(',').collect();
        if campos.len() != self.total {
            return None;
        }
        let aplicativo = texto_limpo(campos[self.aplicativo], 120)?;
        let pid: u32 = campos[self.pid].trim().parse().ok()?;
        if pid == 0 {
            return None;
        }
        let tempo_s = numero_csv(campos[self.tempo])?;
        if !(0.0..=86_400.0 * 7.0).contains(&tempo_s) {
            return None;
        }
        let frame_ms = numero_csv(campos[self.frame])?;
        if !frame_ms_valido(frame_ms) {
            return None;
        }
        let exibido_ms = self
            .exibido
            .and_then(|i| numero_csv(campos[i]))
            .filter(|v| frame_ms_valido(*v));
        let modo = self
            .modo
            .and_then(|i| texto_limpo(campos[i], 80))
            .unwrap_or_default();
        Some(QuadroPresente {
            aplicativo,
            pid,
            tempo_s,
            frame_ms,
            exibido_ms,
            modo,
        })
    }
}

// ---------------------------------------------------------------------
// Estatísticas de frametime
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct EstatisticasQuadros {
    pub quadros: usize,
    pub fps_medio: f64,
    pub frametime_medio_ms: f64,
    pub frametime_max_ms: f64,
    /// FPS médio do pior 1% dos quadros.
    pub low_1_fps: f64,
    /// FPS médio do pior 0,1% dos quadros.
    pub low_01_fps: f64,
    /// Quadros acima de FREEZE_MS incluídos na estatística.
    #[serde(default)]
    pub freezes: usize,
    /// Quadros descartados por sanidade (>10 s ou inválidos).
    /// Exibido junto do resultado; descarte nunca é silencioso.
    #[serde(default)]
    pub descartados: usize,
}

/// Low percentual: média dos piores `fracao` frametimes convertida
/// em FPS (método usual de 1% / 0,1% low).
fn low_fps(ordenados_desc: &[f64], fracao: f64) -> f64 {
    if ordenados_desc.is_empty() {
        return 0.0;
    }
    let quantidade = ((ordenados_desc.len() as f64 * fracao).ceil() as usize)
        .clamp(1, ordenados_desc.len());
    let soma: f64 = ordenados_desc[..quantidade].iter().sum();
    let media = soma / quantidade as f64;
    if media > 0.0 {
        1000.0 / media
    } else {
        0.0
    }
}

pub fn estatisticas_frame_ms(frame_ms: &[f64]) -> Option<EstatisticasQuadros> {
    let validos: Vec<f64> = frame_ms
        .iter()
        .copied()
        .filter(|v| frame_ms_valido(*v))
        .collect();
    if validos.is_empty() {
        return None;
    }
    let descartados = frame_ms.len() - validos.len();
    let freezes = validos.iter().filter(|v| eh_freeze(**v)).count();
    let soma: f64 = validos.iter().sum();
    let media = soma / validos.len() as f64;
    let mut desc = validos.clone();
    desc.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    Some(EstatisticasQuadros {
        quadros: validos.len(),
        fps_medio: if media > 0.0 { 1000.0 / media } else { 0.0 },
        frametime_medio_ms: media,
        frametime_max_ms: desc[0],
        low_1_fps: low_fps(&desc, 0.01),
        low_01_fps: low_fps(&desc, 0.001),
        freezes,
        descartados,
    })
}

/// Janela móvel de quadros de um processo (chegada monotônica em
/// ms de quem chama; lógica pura).
#[derive(Debug, Clone, Default)]
pub struct JanelaQuadros {
    quadros: VecDeque<(u64, f64)>,
    descartados: usize,
}

impl JanelaQuadros {
    pub fn nova() -> Self {
        JanelaQuadros::default()
    }

    pub fn registrar(&mut self, chegada_ms: u64, frame_ms: f64) {
        if !frame_ms_valido(frame_ms) {
            self.descartados = self.descartados.saturating_add(1);
            return;
        }
        self.quadros.push_back((chegada_ms, frame_ms));
        self.podar(chegada_ms);
    }

    pub fn podar(&mut self, agora_ms: u64) {
        let corte = agora_ms.saturating_sub((JANELA_SEG * 1000.0) as u64);
        while let Some((chegada, _)) = self.quadros.front() {
            if *chegada < corte {
                self.quadros.pop_front();
            } else {
                break;
            }
        }
        while self.quadros.len() > MAX_QUADROS_JANELA {
            self.quadros.pop_front();
        }
    }

    pub fn limpar(&mut self) {
        self.quadros.clear();
        self.descartados = 0;
    }

    /// Quadros recusados por sanidade desde a criação/limpeza.
    pub fn descartados(&self) -> usize {
        self.descartados
    }

    pub fn quantidade(&self) -> usize {
        self.quadros.len()
    }

    pub fn ultimo_chegada_ms(&self) -> Option<u64> {
        self.quadros.back().map(|(chegada, _)| *chegada)
    }

    pub fn estatisticas(&self) -> Option<EstatisticasQuadros> {
        let valores: Vec<f64> = self.quadros.iter().map(|(_, f)| *f).collect();
        estatisticas_frame_ms(&valores).map(|mut stats| {
            stats.descartados = self.descartados;
            stats
        })
    }

    /// Últimos `maximo` frametimes para o gráfico.
    pub fn grafico(&self, maximo: usize) -> Vec<f64> {
        let inicio = self.quadros.len().saturating_sub(maximo);
        self.quadros
            .iter()
            .skip(inicio)
            .map(|(_, f)| *f)
            .collect()
    }
}

// ---------------------------------------------------------------------
// Filtro de processo / jogo
// ---------------------------------------------------------------------

/// Processos que nunca são "o jogo" (0.9.1: lista bem maior).
/// Sistema/interface, navegadores (vídeo no Chrome ligava o
/// overlay), Discord/OBS/players, comunicação, launchers/lojas e
/// ferramentas de trabalho. "Só com jogo" = primeiro plano
/// apresentando quadros E fora desta lista; a checagem de janela
/// fullscreen/borderless (`janela_cobre_monitor`) é a barreira
/// extra para quem ligar o modo exigente.
pub const NAO_E_JOGO: &[&str] = &[
    // Sistema/interface do Windows
    "dwm.exe",
    "explorer.exe",
    "lastrorust.exe",
    "lastrosensores.exe",
    "presentmon-2.6.1-x64.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "applicationframehost.exe",
    "textinputhost.exe",
    "startmenuexperiencehost.exe",
    "widgets.exe",
    "widgetservice.exe",
    "msedgewebview2.exe",
    "lockapp.exe",
    "logonui.exe",
    "csrss.exe",
    "smss.exe",
    "winlogon.exe",
    "fontdrvhost.exe",
    "ctfmon.exe",
    "conhost.exe",
    "openconsole.exe",
    "windowsterminal.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "taskmgr.exe",
    "mmc.exe",
    "rundll32.exe",
    "dllhost.exe",
    "backgroundtaskhost.exe",
    "smartscreen.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
    // Navegadores
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "opera_gx.exe",
    "vivaldi.exe",
    "arc.exe",
    "waterfox.exe",
    "librewolf.exe",
    "tor.exe",
    "iexplore.exe",
    "yandex.exe",
    "whale.exe",
    // Comunicação / streaming / gravação
    "discord.exe",
    "obs64.exe",
    "obs32.exe",
    "obs.exe",
    "streamlabs obs.exe",
    "xsplit.core.exe",
    "teams.exe",
    "ms-teams.exe",
    "slack.exe",
    "telegram.exe",
    "whatsapp.exe",
    "zoom.exe",
    "skype.exe",
    "signal.exe",
    // Players de vídeo/música
    "vlc.exe",
    "mpv.exe",
    "potplayermini64.exe",
    "potplayer64.exe",
    "mpc-hc.exe",
    "mpc-hc64.exe",
    "mpc-be.exe",
    "mpc-be64.exe",
    "wmplayer.exe",
    "spotify.exe",
    "itunes.exe",
    "musicbee.exe",
    "foobar2000.exe",
    // Launchers/lojas (o jogo em si é outro processo)
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "battle.net.exe",
    "origin.exe",
    "eadesktop.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "galaxyclient.exe",
    "riotclientservices.exe",
    "leagueclient.exe",
    "leagueclientux.exe",
    "rockstargameslauncher.exe",
    "playgtav.exe",
    // Trabalho/edição
    "code.exe",
    "devenv.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "outlook.exe",
    "notepad.exe",
    "notepad++.exe",
    "photoshop.exe",
    "premiere pro.exe",
    "afterfx.exe",
    "blender.exe",
];

pub fn eh_candidato_jogo(nome: &str) -> bool {
    let minusculo = nome.trim().to_ascii_lowercase();
    !minusculo.is_empty()
        && minusculo.ends_with(".exe")
        && !NAO_E_JOGO.contains(&minusculo.as_str())
        // Ajudantes embutidos (CEF/Electron) de qualquer programa.
        && !minusculo.ends_with("webhelper.exe")
        && !minusculo.contains("crashpad")
        && !minusculo.contains("crashhandler")
}

/// Identidade completa do processo-alvo: PID sozinho é reusado
/// pelo Windows; nome + hora de criação fecham a identidade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentidadeProcesso {
    pub pid: u32,
    pub nome: String,
    /// Hora de criação (unix ms) quando conhecida.
    pub criacao_unix_ms: Option<u64>,
}

impl IdentidadeProcesso {
    pub fn nova(pid: u32, nome: &str, criacao_unix_ms: Option<u64>) -> Self {
        IdentidadeProcesso {
            pid,
            nome: nome.trim().to_ascii_lowercase(),
            criacao_unix_ms,
        }
    }

    /// Mesmo processo? PID e nome iguais e, quando os dois lados
    /// conhecem a criação, ela também igual (PID reusado por outro
    /// processo com o mesmo nome não passa).
    pub fn mesma(&self, outra: &IdentidadeProcesso) -> bool {
        self.pid == outra.pid
            && self.nome == outra.nome
            && match (self.criacao_unix_ms, outra.criacao_unix_ms) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            }
    }
}

/// A janela cobre o monitor inteiro (fullscreen ou borderless)?
/// Tolerância de poucos pixels para bordas/DPI. Lógica pura: quem
/// chama lê os retângulos no Windows.
pub fn janela_cobre_monitor(
    janela: (i32, i32, i32, i32), // esquerda, topo, direita, baixo
    monitor: (i32, i32, i32, i32),
) -> bool {
    const TOLERANCIA: i32 = 4;
    janela.0 <= monitor.0 + TOLERANCIA
        && janela.1 <= monitor.1 + TOLERANCIA
        && janela.2 >= monitor.2 - TOLERANCIA
        && janela.3 >= monitor.3 - TOLERANCIA
        && janela.2 > janela.0
        && janela.3 > janela.1
}

/// Escolhe o processo-alvo do overlay.
///
/// - Se o processo em primeiro plano está apresentando quadros
///   (frame recente) e é candidato, ele é o alvo. O casamento é
///   PID **e nome** (0.9.1): PID reusado por outro processo não
///   herda os quadros do anterior.
/// - Com `so_jogo`, sem jogo em primeiro plano não há alvo
///   (overlay some).
/// - Sem `so_jogo`, cai para o candidato que apresentou por
///   último (ex.: olhando o Lastro Rust com o jogo atrás).
pub fn escolher_alvo(
    primeiro_plano: Option<(u32, &str)>,
    recentes: &[(u32, String, u64)], // (pid, nome, ultima chegada ms)
    agora_ms: u64,
    so_jogo: bool,
) -> Option<(u32, String)> {
    let recente = |chegada: u64| agora_ms.saturating_sub(chegada) <= 2000;
    if let Some((pid, nome)) = primeiro_plano {
        if eh_candidato_jogo(nome)
            && recentes.iter().any(|(p, n, chegada)| {
                *p == pid
                    && n.eq_ignore_ascii_case(nome.trim())
                    && recente(*chegada)
            })
        {
            return Some((pid, nome.to_string()));
        }
        if so_jogo {
            return None;
        }
    } else if so_jogo {
        return None;
    }
    recentes
        .iter()
        .filter(|(_, nome, chegada)| eh_candidato_jogo(nome) && recente(*chegada))
        .max_by_key(|(_, _, chegada)| *chegada)
        .map(|(pid, nome, _)| (*pid, nome.clone()))
}

/// Versão exigente para "só com jogo": além de apresentar quadros
/// fora da lista de exclusão, a janela em primeiro plano precisa
/// cobrir o monitor (fullscreen/borderless) e a identidade
/// (PID+nome+criação) precisa casar com quem apresentou.
/// `fullscreen` é None quando não deu para medir — aí recusa
/// (fail-closed) em vez de chutar.
pub fn escolher_alvo_exigente(
    primeiro_plano: Option<(&IdentidadeProcesso, Option<bool>)>,
    recentes: &[(IdentidadeProcesso, u64)],
    agora_ms: u64,
) -> Option<(u32, String)> {
    let (frente, fullscreen) = primeiro_plano?;
    if fullscreen != Some(true) || !eh_candidato_jogo(&frente.nome) {
        return None;
    }
    let apresentou = recentes.iter().any(|(identidade, chegada)| {
        identidade.mesma(frente)
            && agora_ms.saturating_sub(*chegada) <= 2000
    });
    if apresentou {
        Some((frente.pid, frente.nome.clone()))
    } else {
        None
    }
}

// ---------------------------------------------------------------------
// API gráfica do processo alvo (0.9.9)
// ---------------------------------------------------------------------
//
// Sem injeção: quem chama enumera os módulos carregados do
// processo alvo (PSAPI, no gerenciador que já conhece o PID) e
// passa os caminhos para cá. A classificação é lógica pura:
//
// - d3d12.dll/d3d12core.dll -> DirectX 12
// - d3d11.dll               -> DirectX 11
// - vulkan-1.dll            -> Vulkan
// - opengl32.dll            -> OpenGL
// - dxgi.dll sozinho não identifica a API (DX11 e DX12 usam).
//
// Várias APIs carregadas são comuns (overlay de loja, camada de
// tradução). O caminho do módulo desempata a tradução: d3d11.dll
// FORA do System32 + Vulkan é a assinatura do DXVK (o jogo fala
// DirectX 11, quem renderiza é o Vulkan); d3d12.dll fora do
// System32 + Vulkan, do VKD3D; opengl32.dll fora do System32 +
// Vulkan, do Zink. Sem essa assinatura, a principal é estimativa
// por prioridade e as demais aparecem como "também" — nunca uma
// certeza fingida. Processo protegido/anti-cheat/elevado pode
// negar a enumeração: aí é "API sem leitura", nunca inventado.

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiGraficaDetectada {
    /// Texto pronto para overlay/página ("DirectX 11 (provável
    /// DXVK → Vulkan)", "API sem leitura" etc.).
    pub texto: String,
    /// API principal estimada; None = sem leitura/identificação.
    pub principal: Option<String>,
    /// Todas as APIs detectadas, principal primeiro.
    pub detectadas: Vec<String>,
    /// Nota honesta (camada de tradução provável, várias APIs).
    pub nota: Option<String>,
    /// True quando não deu para enumerar os módulos do alvo.
    pub sem_leitura: bool,
}

impl ApiGraficaDetectada {
    pub fn sem_leitura() -> Self {
        ApiGraficaDetectada {
            texto: "API sem leitura".into(),
            principal: None,
            detectadas: Vec::new(),
            nota: Some(
                "o Windows negou listar os módulos do jogo \
                 (processo protegido, anti-cheat ou elevado)"
                    .into(),
            ),
            sem_leitura: true,
        }
    }
}

/// Uma API achada nos módulos: nome + se algum módulo dela veio
/// de fora do System32/SysWOW64 (assinatura de tradução).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ApiAchada {
    nome: &'static str,
    fora_do_sistema: bool,
}

fn modulo_api(caminho: &str) -> Option<(&'static str, bool)> {
    let normalizado = caminho.trim().replace('/', "\\").to_ascii_lowercase();
    let arquivo = normalizado.rsplit('\\').next().unwrap_or("");
    let nome = match arquivo {
        "d3d12.dll" | "d3d12core.dll" => "DirectX 12",
        "d3d11.dll" => "DirectX 11",
        "vulkan-1.dll" => "Vulkan",
        "opengl32.dll" => "OpenGL",
        _ => return None,
    };
    // d3d12core.dll do Agility SDK mora na pasta do jogo sem ser
    // tradução: só d3d12.dll fora do sistema conta como sinal.
    let fora = arquivo != "d3d12core.dll"
        && !normalizado.contains("\\windows\\system32\\")
        && !normalizado.contains("\\windows\\syswow64\\")
        && normalizado.contains('\\');
    Some((nome, fora))
}

/// Prioridade da principal quando várias APIs nativas estão
/// carregadas sem assinatura de tradução (estimativa declarada).
const PRIORIDADE_API: &[&str] = &["DirectX 12", "DirectX 11", "Vulkan", "OpenGL"];

pub fn classificar_api_grafica(modulos: &[String]) -> ApiGraficaDetectada {
    let mut achadas: Vec<ApiAchada> = Vec::new();
    let mut tem_dxgi = false;
    for caminho in modulos {
        let arquivo = caminho
            .trim()
            .replace('/', "\\")
            .to_ascii_lowercase();
        if arquivo.rsplit('\\').next() == Some("dxgi.dll") {
            tem_dxgi = true;
            continue;
        }
        if let Some((nome, fora)) = modulo_api(caminho) {
            match achadas.iter_mut().find(|a| a.nome == nome) {
                Some(existente) => {
                    existente.fora_do_sistema |= fora;
                }
                None => achadas.push(ApiAchada {
                    nome,
                    fora_do_sistema: fora,
                }),
            }
        }
    }
    if achadas.is_empty() {
        return ApiGraficaDetectada {
            texto: "API sem leitura".into(),
            principal: None,
            detectadas: Vec::new(),
            nota: Some(if tem_dxgi {
                "só o DXGI apareceu nos módulos; ele não distingue \
                 DirectX 11 de 12"
                    .into()
            } else {
                "nenhum módulo de DirectX/Vulkan/OpenGL nos módulos \
                 do jogo (pode carregar depois)"
                    .into()
            }),
            sem_leitura: false,
        };
    }
    let tem = |nome: &str| achadas.iter().any(|a| a.nome == nome);
    let fora = |nome: &str| {
        achadas
            .iter()
            .any(|a| a.nome == nome && a.fora_do_sistema)
    };
    // Assinatura de camada de tradução: a API que o jogo fala é
    // a principal; o Vulkan é quem renderiza por baixo.
    let traducao = if tem("Vulkan") && fora("DirectX 11") {
        Some(("DirectX 11", "provável DXVK → Vulkan"))
    } else if tem("Vulkan") && fora("DirectX 12") {
        Some(("DirectX 12", "provável VKD3D → Vulkan"))
    } else if tem("Vulkan") && fora("OpenGL") {
        Some(("OpenGL", "provável Zink → Vulkan"))
    } else {
        None
    };
    let (principal, nota) = match traducao {
        Some((principal, nota)) => (principal, Some(nota.to_string())),
        None if achadas.len() == 1 => (achadas[0].nome, None),
        None => {
            let principal = PRIORIDADE_API
                .iter()
                .copied()
                .find(|nome| tem(nome))
                .unwrap_or(achadas[0].nome);
            (
                principal,
                Some(
                    "várias APIs carregadas; principal é estimativa"
                        .into(),
                ),
            )
        }
    };
    let mut detectadas = vec![principal.to_string()];
    for nome in PRIORIDADE_API {
        if *nome != principal && tem(nome) {
            detectadas.push(nome.to_string());
        }
    }
    let texto = match (&nota, detectadas.len()) {
        (Some(nota), _) if traducao.is_some() => {
            format!("{principal} ({nota})")
        }
        (_, 1) => principal.to_string(),
        _ => format!(
            "{} · também {}",
            principal,
            detectadas[1..].join(", ")
        ),
    };
    ApiGraficaDetectada {
        texto,
        principal: Some(principal.to_string()),
        detectadas,
        nota,
        sem_leitura: false,
    }
}

/// Cache da detecção por identidade do alvo (PID + nome +
/// criação): enumerar módulos é barato, mas não é por frame —
/// só quando o alvo muda. Sem principal ainda (módulo pode
/// carregar depois, ou leitura negada), tenta de novo a cada
/// `RETRY_API_MS`; com principal, a identidade segura o valor.
pub const RETRY_API_MS: u64 = 5_000;

#[derive(Debug, Clone)]
pub struct CacheApiGrafica {
    pid: u32,
    nome: String,
    criacao_unix_ms: Option<u64>,
    pub detectada: ApiGraficaDetectada,
    ultima_tentativa_ms: u64,
}

impl CacheApiGrafica {
    pub fn nova(
        pid: u32,
        nome: &str,
        criacao_unix_ms: Option<u64>,
        detectada: ApiGraficaDetectada,
        agora_ms: u64,
    ) -> Self {
        CacheApiGrafica {
            pid,
            nome: nome.trim().to_ascii_lowercase(),
            criacao_unix_ms,
            detectada,
            ultima_tentativa_ms: agora_ms,
        }
    }

    /// Precisa (re)enumerar os módulos para este alvo agora?
    pub fn precisa_atualizar(
        &self,
        pid: u32,
        nome: &str,
        criacao_unix_ms: Option<u64>,
        agora_ms: u64,
    ) -> bool {
        let mesma_identidade = self.pid == pid
            && self.nome == nome.trim().to_ascii_lowercase()
            && match (self.criacao_unix_ms, criacao_unix_ms) {
                (Some(a), Some(b)) => a == b,
                // Criação conhecida agora e cache sem ela: relê
                // uma vez para fixar a identidade completa.
                (None, Some(_)) => false,
                _ => true,
            };
        if !mesma_identidade {
            return true;
        }
        self.detectada.principal.is_none()
            && agora_ms.saturating_sub(self.ultima_tentativa_ms)
                >= RETRY_API_MS
    }
}

// ---------------------------------------------------------------------
// Captura de sessão
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoCaptura {
    pub aplicativo: String,
    pub duracao_seg: f64,
    pub estatisticas: EstatisticasQuadros,
    /// Quadros recusados por sanidade durante a captura (também
    /// dentro de estatisticas.descartados; repetido aqui para a
    /// tela mostrar mesmo se a estatística mudar de forma).
    #[serde(default)]
    pub descartados: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Captura {
    pub aplicativo: String,
    pub quadros: Vec<(f64, f64, Option<f64>)>, // (tempo rel. ms, frame ms, exibido ms)
    pub descartados: usize,
    inicio_ms: Option<u64>,
}

impl Captura {
    pub fn iniciar(aplicativo: &str, agora_ms: u64) -> Captura {
        Captura {
            aplicativo: aplicativo.to_string(),
            quadros: Vec::new(),
            descartados: 0,
            inicio_ms: Some(agora_ms),
        }
    }

    pub fn ativa(&self) -> bool {
        self.inicio_ms.is_some()
    }

    pub fn registrar(&mut self, agora_ms: u64, frame_ms: f64, exibido_ms: Option<f64>) {
        let Some(inicio) = self.inicio_ms else {
            return;
        };
        if !frame_ms_valido(frame_ms) || self.quadros.len() >= MAX_QUADROS_CAPTURA {
            // Descarte contado e exibido no resultado (0.9.1).
            self.descartados = self.descartados.saturating_add(1);
            return;
        }
        self.quadros.push((
            agora_ms.saturating_sub(inicio) as f64,
            frame_ms,
            exibido_ms.filter(|v| frame_ms_valido(*v)),
        ));
    }

    pub fn cancelar(&mut self) {
        self.inicio_ms = None;
    }

    pub fn parar(&mut self, agora_ms: u64) -> Option<ResultadoCaptura> {
        let inicio = self.inicio_ms.take()?;
        let valores: Vec<f64> = self.quadros.iter().map(|(_, f, _)| *f).collect();
        let mut estatisticas = estatisticas_frame_ms(&valores)?;
        estatisticas.descartados = self.descartados;
        Some(ResultadoCaptura {
            aplicativo: self.aplicativo.clone(),
            duracao_seg: agora_ms.saturating_sub(inicio) as f64 / 1000.0,
            estatisticas,
            descartados: self.descartados,
        })
    }

    /// CSV pt-BR da captura (separador ; e decimal com vírgula).
    pub fn csv(&self) -> String {
        let mut saida =
            String::from("tempo_ms;frametime_ms;fps;exibido_ms;freeze\n");
        for (tempo, frame, exibido) in &self.quadros {
            saida.push_str(&format!(
                "{};{};{};{};{}\n",
                crate::formatar_numero(*tempo, 1),
                crate::formatar_numero(*frame, 3),
                crate::formatar_numero(1000.0 / frame, 1),
                exibido
                    .map(|v| crate::formatar_numero(v, 3))
                    .unwrap_or_default(),
                if eh_freeze(*frame) { 1 } else { 0 },
            ));
        }
        if self.descartados > 0 {
            saida.push_str(&format!(
                "# quadros descartados por sanidade (>10 s ou inválidos): {}\n",
                self.descartados
            ));
        }
        saida
    }
}

// ---------------------------------------------------------------------
// Estado visível do overlay
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoOverlay {
    Desligado,
    AguardandoUac,
    Ativando,
    Ativo,
    Erro,
}

impl EstadoOverlay {
    pub fn texto(&self) -> &'static str {
        match self {
            EstadoOverlay::Desligado => "desligado",
            EstadoOverlay::AguardandoUac => "aguardando aprovação no Windows (UAC)",
            EstadoOverlay::Ativando => "ativando o overlay",
            EstadoOverlay::Ativo => "ativo",
            EstadoOverlay::Erro => "erro",
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    // Cabeçalho real do PresentMon 2.6.1 com --v2_metrics
    // (PresentMon/CsvOutput.cpp da tag v2.6.1, track display/gpu/
    // input ligados, sem frame type/hybrid/app timing).
    const CABECALHO: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,\
        SyncInterval,PresentFlags,AllowsTearing,PresentMode,CPUStartTime,FrameTime,\
        CPUBusy,CPUWait,GPULatency,GPUTime,GPUBusy,GPUWait,DisplayLatency,\
        DisplayedTime,AnimationError,AnimationTime,MsFlipDelay,\
        AllInputToPhotonLatency,ClickToPhotonLatency";

    fn linha(frame_ms: &str, exibido: &str) -> String {
        format!(
            "PathOfExile.exe,4242,0x0000000000000001,DXGI,0,0,1,\
             Hardware: Independent Flip,12.345678,{frame_ms},4.1,12.5,\
             0.5,8.0,7.5,0.5,20.0,{exibido},0.1,12.3,0.0,25.0,25.0"
        )
    }

    #[test]
    fn parser_presentmon_261() {
        let cabecalho = CabecalhoPresentMon::de_linha(CABECALHO).unwrap();
        let quadro = cabecalho.analisar_linha(&linha("16.666667", "16.700000")).unwrap();
        assert_eq!(quadro.aplicativo, "PathOfExile.exe");
        assert_eq!(quadro.pid, 4242);
        assert!((quadro.tempo_s - 12.345678).abs() < 1e-9);
        assert!((quadro.frame_ms - 16.666667).abs() < 1e-9);
        assert_eq!(quadro.exibido_ms, Some(16.7));
        assert_eq!(quadro.modo, "Hardware: Independent Flip");
        // Quadro não exibido: DisplayedTime NA vira None.
        let nao_exibido = cabecalho.analisar_linha(&linha("8.333333", "NA")).unwrap();
        assert_eq!(nao_exibido.exibido_ms, None);
        // Lixo é recusado, nunca vira número.
        assert!(cabecalho.analisar_linha("lixo").is_none());
        assert!(cabecalho.analisar_linha(&linha("99999", "1")).is_none());
        assert!(cabecalho.analisar_linha(&linha("NA", "1")).is_none());
        assert!(CabecalhoPresentMon::de_linha("Application,ProcessID").is_none());
    }

    #[test]
    fn estatisticas_e_lows() {
        // 1000 quadros a 10 ms (100 FPS) + 10 quadros a 100 ms.
        let mut valores = vec![10.0; 1000];
        valores.extend(vec![100.0; 10]);
        let stats = estatisticas_frame_ms(&valores).unwrap();
        assert_eq!(stats.quadros, 1010);
        assert!((stats.frametime_medio_ms - 11000.0 / 1010.0).abs() < 1e-9);
        assert!((stats.fps_medio - 1000.0 / (11000.0 / 1010.0)).abs() < 1e-9);
        assert_eq!(stats.frametime_max_ms, 100.0);
        // Pior 1% = 11 quadros (10 de 100 ms + 1 de 10 ms).
        let esperado_1 = 1000.0 / ((10.0 * 100.0 + 10.0) / 11.0);
        assert!((stats.low_1_fps - esperado_1).abs() < 1e-9);
        // Pior 0,1% = 2 quadros de 100 ms = 10 FPS.
        assert!((stats.low_01_fps - 10.0).abs() < 1e-9);
        assert!(estatisticas_frame_ms(&[]).is_none());
        assert!(estatisticas_frame_ms(&[f64::NAN, -1.0]).is_none());
    }

    #[test]
    fn janela_movel_poda_e_grafico() {
        let mut janela = JanelaQuadros::nova();
        janela.registrar(0, 16.7);
        janela.registrar(1000, 16.7);
        janela.registrar(2000, 33.3);
        assert_eq!(janela.quantidade(), 3);
        // 21 s depois, os quadros velhos saem da janela de 20 s.
        janela.registrar(23_000, 16.7);
        assert_eq!(janela.quantidade(), 1);
        assert_eq!(janela.ultimo_chegada_ms(), Some(23_000));
        let grafico = janela.grafico(120);
        assert_eq!(grafico, vec![16.7]);
        janela.limpar();
        assert!(janela.estatisticas().is_none());
    }

    #[test]
    fn filtro_de_jogo() {
        assert!(eh_candidato_jogo("PathOfExile.exe"));
        assert!(!eh_candidato_jogo("dwm.exe"));
        assert!(!eh_candidato_jogo("EXPLORER.EXE"));
        assert!(!eh_candidato_jogo("LastroRust.exe"));
        assert!(!eh_candidato_jogo("sem-extensao"));
        let recentes = vec![
            (4242u32, "PathOfExile.exe".to_string(), 9_500u64),
            (100u32, "dwm.exe".to_string(), 9_900u64),
        ];
        // Jogo em primeiro plano apresentando: alvo é ele.
        assert_eq!(
            escolher_alvo(Some((4242, "PathOfExile.exe")), &recentes, 10_000, true),
            Some((4242, "PathOfExile.exe".to_string()))
        );
        // Área de trabalho em primeiro plano + só jogo: sem alvo.
        assert_eq!(
            escolher_alvo(Some((100, "explorer.exe")), &recentes, 10_000, true),
            None
        );
        // Sem só-jogo: cai para o jogo recente atrás.
        assert_eq!(
            escolher_alvo(Some((100, "explorer.exe")), &recentes, 10_000, false),
            Some((4242, "PathOfExile.exe".to_string()))
        );
        // Quadro velho demais não conta.
        assert_eq!(
            escolher_alvo(Some((4242, "PathOfExile.exe")), &recentes, 20_000, true),
            None
        );
    }

    #[test]
    fn captura_e_csv() {
        let mut captura = Captura::iniciar("Jogo.exe", 1000);
        captura.registrar(1000, 10.0, Some(10.0));
        captura.registrar(1010, 20.0, None);
        captura.registrar(1030, 99999.0, None); // inválido, fora
        let csv = captura.csv();
        assert!(csv.starts_with("tempo_ms;frametime_ms;fps;exibido_ms;freeze\n"));
        assert!(csv.contains("0,0;10,000;100,0;10,000"));
        assert!(csv.contains("10,0;20,000;50,0;"));
        let resultado = captura.parar(2000).unwrap();
        assert_eq!(resultado.aplicativo, "Jogo.exe");
        assert!((resultado.duracao_seg - 1.0).abs() < 1e-9);
        assert_eq!(resultado.estatisticas.quadros, 2);
        assert_eq!(resultado.descartados, 1);
        assert_eq!(resultado.estatisticas.descartados, 1);
        assert!((resultado.estatisticas.fps_medio - 1000.0 / 15.0).abs() < 1e-9);
        assert!(!captura.ativa());
    }

    fn modulos(lista: &[&str]) -> Vec<String> {
        lista.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn api_grafica_uma_so() {
        let dx12 = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\d3d12.dll",
            r"C:\Windows\System32\dxgi.dll",
            r"C:\Windows\System32\kernel32.dll",
        ]));
        assert_eq!(dx12.texto, "DirectX 12");
        assert_eq!(dx12.principal.as_deref(), Some("DirectX 12"));
        assert_eq!(dx12.detectadas, vec!["DirectX 12"]);
        assert!(!dx12.sem_leitura);
        let vulkan = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\vulkan-1.dll",
        ]));
        assert_eq!(vulkan.texto, "Vulkan");
        let gl = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\opengl32.dll",
        ]));
        assert_eq!(gl.texto, "OpenGL");
        // Maiúsculas e caminho com / também casam.
        let dx11 = classificar_api_grafica(&modulos(&[
            "C:/Windows/System32/D3D11.DLL",
        ]));
        assert_eq!(dx11.texto, "DirectX 11");
        // Agility SDK: d3d12core na pasta do jogo é DirectX 12
        // nativo, não tradução.
        let agility = classificar_api_grafica(&modulos(&[
            r"D:\Jogos\Jogo\d3d12core.dll",
            r"C:\Windows\System32\dxgi.dll",
        ]));
        assert_eq!(agility.texto, "DirectX 12");
    }

    #[test]
    fn api_grafica_traducao_dxvk_vkd3d_zink() {
        // DXVK: d3d11.dll na pasta do jogo + Vulkan do sistema.
        let dxvk = classificar_api_grafica(&modulos(&[
            r"D:\Jogos\PoE\d3d11.dll",
            r"D:\Jogos\PoE\dxgi.dll",
            r"C:\Windows\System32\vulkan-1.dll",
        ]));
        assert_eq!(dxvk.principal.as_deref(), Some("DirectX 11"));
        assert_eq!(dxvk.detectadas, vec!["DirectX 11", "Vulkan"]);
        assert_eq!(dxvk.texto, "DirectX 11 (provável DXVK → Vulkan)");
        let vkd3d = classificar_api_grafica(&modulos(&[
            r"D:\Jogos\Jogo\d3d12.dll",
            r"C:\Windows\System32\vulkan-1.dll",
        ]));
        assert_eq!(vkd3d.texto, "DirectX 12 (provável VKD3D → Vulkan)");
        let zink = classificar_api_grafica(&modulos(&[
            r"D:\Jogos\Jogo\opengl32.dll",
            r"C:\Windows\System32\vulkan-1.dll",
        ]));
        assert_eq!(zink.texto, "OpenGL (provável Zink → Vulkan)");
    }

    #[test]
    fn api_grafica_varias_e_sem_identificacao() {
        // Jogo Vulkan com d3d11 do sistema (overlay de loja):
        // várias APIs, principal é estimativa declarada.
        let varias = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\vulkan-1.dll",
            r"C:\Windows\System32\d3d11.dll",
        ]));
        assert_eq!(varias.detectadas.len(), 2);
        assert_eq!(varias.detectadas[0], varias.principal.clone().unwrap());
        assert!(varias.texto.contains("também"), "{}", varias.texto);
        assert!(varias.nota.unwrap().contains("estimativa"));
        // Só DXGI não distingue 11 de 12: sem inventar.
        let so_dxgi = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\dxgi.dll",
            r"C:\Windows\System32\kernel32.dll",
        ]));
        assert_eq!(so_dxgi.texto, "API sem leitura");
        assert!(so_dxgi.principal.is_none());
        assert!(so_dxgi.nota.unwrap().contains("DXGI"));
        // Nenhum módulo de API: idem.
        let nada = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\kernel32.dll",
        ]));
        assert_eq!(nada.texto, "API sem leitura");
        assert!(nada.principal.is_none());
        // Enumeração negada (protegido/anti-cheat/elevado).
        let negada = ApiGraficaDetectada::sem_leitura();
        assert_eq!(negada.texto, "API sem leitura");
        assert!(negada.sem_leitura);
    }

    #[test]
    fn cache_api_grafica_por_identidade() {
        let ok = classificar_api_grafica(&modulos(&[
            r"C:\Windows\System32\d3d12.dll",
        ]));
        let cache = CacheApiGrafica::nova(4242, "Jogo.exe", Some(100), ok, 0);
        // Mesmo alvo com principal: não reenumera (sem custo por frame).
        assert!(!cache.precisa_atualizar(4242, "jogo.exe", Some(100), 60_000));
        // Alvo mudou: atualiza.
        assert!(cache.precisa_atualizar(777, "Outro.exe", Some(100), 60_000));
        // PID reusado (outra criação): atualiza.
        assert!(cache.precisa_atualizar(4242, "Jogo.exe", Some(200), 60_000));
        // Sem principal: tenta de novo só depois do retry.
        let cache = CacheApiGrafica::nova(
            4242,
            "Jogo.exe",
            Some(100),
            ApiGraficaDetectada::sem_leitura(),
            10_000,
        );
        assert!(!cache.precisa_atualizar(4242, "Jogo.exe", Some(100), 12_000));
        assert!(cache.precisa_atualizar(
            4242,
            "Jogo.exe",
            Some(100),
            10_000 + RETRY_API_MS
        ));
    }

    #[test]
    fn config_overlay_validada() {
        let maluca = ConfigOverlay {
            modelo: "gigante".into(),
            canto: "meio".into(),
            tamanho: "gigante".into(),
            opacidade: 5.0,
            atalho: "F1".into(),
            atalho_captura: "Ctrl+Shift+O".into(),
            ..ConfigOverlay::default()
        }
        .validada();
        assert_eq!(maluca.modelo, "completo");
        assert_eq!(maluca.modelo(), "completo");
        assert_eq!(maluca.canto, "superior-esquerdo");
        assert_eq!(maluca.tamanho, "medio");
        assert_eq!(maluca.opacidade, 1.0);
        assert_eq!(maluca.atalho, "Ctrl+Shift+O");
        // Atalho de captura igual ao do overlay volta ao padrão.
        assert_eq!(maluca.atalho_captura, "Ctrl+Shift+C");
        assert_eq!(atalho_teclas("Ctrl+Shift+O"), Some((0x6, 0x4F)));
        assert_eq!(atalho_teclas("Ctrl+Shift+F11"), Some((0x6, 0x7A)));
        assert_eq!(atalho_teclas("F1"), None);
        assert_eq!(ConfigOverlay::default().escala(), 1.0);
    }

    #[test]
    fn modelos_de_overlay() {
        // dados.json antigo sem o campo modelo = completo.
        let antiga: ConfigOverlay =
            serde_json::from_str("{}").unwrap();
        assert_eq!(antiga.modelo, "completo");
        assert_eq!(antiga.modelo(), "completo");
        for modelo in MODELOS_OVERLAY {
            let config: ConfigOverlay = serde_json::from_str(
                &format!("{{\"modelo\":\"{modelo}\"}}"),
            )
            .unwrap();
            assert_eq!(config.validada().modelo(), *modelo);
        }
        // O que cada modelo mostra (toggle do usuário aplica depois).
        for metrica in [
            "fps", "frametime", "grafico", "cpu", "gpu", "ram",
            "vram", "clocks", "api_grafica",
        ] {
            assert!(modelo_mostra("completo", metrica), "{metrica}");
        }
        assert!(modelo_mostra("compacto", "cpu"));
        assert!(modelo_mostra("compacto", "gpu"));
        assert!(!modelo_mostra("compacto", "grafico"));
        assert!(!modelo_mostra("compacto", "ram"));
        assert!(!modelo_mostra("compacto", "vram"));
        assert!(!modelo_mostra("compacto", "clocks"));
        assert!(modelo_mostra("minimo", "fps"));
        assert!(modelo_mostra("minimo", "api_grafica"));
        assert!(!modelo_mostra("minimo", "frametime"));
        assert!(!modelo_mostra("minimo", "cpu"));
        assert!(modelo_mostra("barra", "ram"));
        assert!(!modelo_mostra("barra", "vram"));
        assert!(!modelo_mostra("barra", "grafico"));
        // Dimensões: completo é o bloco de sempre; os outros são
        // menores; barra é faixa fina que cresce com o texto.
        let completo = dimensoes_modelo("completo", 1.0, 7, true, true, false, 0);
        assert_eq!(completo.0, 320);
        let compacto = dimensoes_modelo("compacto", 1.0, 4, true, false, false, 0);
        assert!(compacto.0 < completo.0 && compacto.1 < completo.1);
        let minimo = dimensoes_modelo("minimo", 1.0, 1, true, false, false, 0);
        assert!(minimo.0 < compacto.0 && minimo.1 < compacto.1);
        let barra_curta = dimensoes_modelo("barra", 1.0, 0, true, false, false, 30);
        let barra_longa = dimensoes_modelo("barra", 1.0, 0, true, false, false, 80);
        assert_eq!(barra_curta.1, 34);
        assert!(barra_longa.0 > barra_curta.0);
        assert!(barra_longa.1 < minimo.1);
        // Escala (tamanho × DPI) multiplica; escala inválida não quebra.
        let grande = dimensoes_modelo("minimo", 2.0, 1, true, false, false, 0);
        assert_eq!(grande, (minimo.0 * 2, minimo.1 * 2));
        assert_eq!(
            dimensoes_modelo("minimo", f64::NAN, 1, true, false, false, 0),
            minimo
        );
        // Sem FPS (toggle desligado) o bloco encolhe em todo modelo.
        for modelo in ["completo", "compacto", "minimo"] {
            let com = dimensoes_modelo(modelo, 1.0, 2, true, false, false, 0);
            let sem = dimensoes_modelo(modelo, 1.0, 2, false, false, false, 0);
            assert!(sem.1 < com.1, "{modelo}");
        }
    }

    #[test]
    fn freeze_entra_na_estatistica_e_no_csv() {
        // 999 quadros a 10 ms + freeze de 2 s: o pior quadro NÃO
        // some mais dos lows (era o furo do teto de 1000 ms).
        let mut valores = vec![10.0; 999];
        valores.push(2000.0);
        let stats = estatisticas_frame_ms(&valores).unwrap();
        assert_eq!(stats.quadros, 1000);
        assert_eq!(stats.freezes, 1);
        assert_eq!(stats.frametime_max_ms, 2000.0);
        // Pior 0,1% = 1 quadro: o freeze (0,5 FPS).
        assert!((stats.low_01_fps - 0.5).abs() < 1e-9);
        // Pior 1% = 10 quadros (2000 + 9x10) -> média 209 ms.
        assert!((stats.low_1_fps - 1000.0 / 209.0).abs() < 1e-9);
        // Acima de 10 s continua fora, mas contado.
        let com_lixo = estatisticas_frame_ms(&[10.0, 20_000.0, f64::NAN]).unwrap();
        assert_eq!(com_lixo.quadros, 1);
        assert_eq!(com_lixo.descartados, 2);
        // Captura marca freeze na linha do CSV.
        let mut captura = Captura::iniciar("Jogo.exe", 0);
        captura.registrar(0, 16.7, None);
        captura.registrar(2017, 2000.0, None);
        let csv = captura.csv();
        assert!(csv.contains("2.000,000;0,5;;1"), "csv={csv}");
        let resultado = captura.parar(3000).unwrap();
        assert_eq!(resultado.estatisticas.freezes, 1);
        assert_eq!(resultado.estatisticas.frametime_max_ms, 2000.0);
        // Janela móvel também conta descarte.
        let mut janela = JanelaQuadros::nova();
        janela.registrar(0, 2000.0);
        janela.registrar(10, 99_999.0);
        assert_eq!(janela.quantidade(), 1);
        assert_eq!(janela.descartados(), 1);
        assert_eq!(janela.estatisticas().unwrap().descartados, 1);
    }

    #[test]
    fn so_jogo_exclui_navegador_discord_obs_player() {
        for nome in [
            "chrome.exe", "msedge.exe", "firefox.exe", "discord.exe",
            "obs64.exe", "vlc.exe", "mpv.exe", "spotify.exe",
            "steam.exe", "steamwebhelper.exe", "code.exe",
            "meuappwebhelper.exe", "jogo-crashpad-handler.exe",
        ] {
            assert!(!eh_candidato_jogo(nome), "{nome} não é jogo");
        }
        assert!(eh_candidato_jogo("PathOfExile2.exe"));
        // Chrome com vídeo em primeiro plano apresentando: sem alvo.
        let recentes = vec![(777u32, "chrome.exe".to_string(), 9_900u64)];
        assert_eq!(
            escolher_alvo(Some((777, "chrome.exe")), &recentes, 10_000, true),
            None
        );
        // PID reusado: mesmo PID, nome diferente -> não herda quadro.
        let recentes = vec![(4242u32, "JogoAntigo.exe".to_string(), 9_900u64)];
        assert_eq!(
            escolher_alvo(Some((4242, "OutroJogo.exe")), &recentes, 10_000, true),
            None
        );
    }

    #[test]
    fn alvo_exigente_fullscreen_e_identidade() {
        assert!(janela_cobre_monitor((0, 0, 3840, 2160), (0, 0, 3840, 2160)));
        assert!(janela_cobre_monitor((-2, -2, 3842, 2162), (0, 0, 3840, 2160)));
        assert!(!janela_cobre_monitor((100, 100, 1920, 1080), (0, 0, 3840, 2160)));
        let frente = IdentidadeProcesso::nova(4242, "Jogo.exe", Some(1_000));
        let recentes = vec![(frente.clone(), 9_900u64)];
        assert_eq!(
            escolher_alvo_exigente(Some((&frente, Some(true))), &recentes, 10_000),
            Some((4242, "jogo.exe".to_string()))
        );
        // Janela comum (não cobre o monitor): recusa.
        assert_eq!(
            escolher_alvo_exigente(Some((&frente, Some(false))), &recentes, 10_000),
            None
        );
        // Sem medir fullscreen: fail-closed.
        assert_eq!(
            escolher_alvo_exigente(Some((&frente, None)), &recentes, 10_000),
            None
        );
        // PID reusado com outra hora de criação: recusa.
        let reusado = IdentidadeProcesso::nova(4242, "Jogo.exe", Some(5_000));
        assert_eq!(
            escolher_alvo_exigente(Some((&reusado, Some(true))), &recentes, 10_000),
            None
        );
    }
}
