//! Janela nativa do overlay (Win32 em Rust, sem WebView):
//! transparente, click-through, sempre por cima, sem roubar foco,
//! redesenho econômico (~10x/s) e escala por DPI (4K incluso).
//! Os dados vêm do estado compartilhado do componente elevado
//! (quadros do PresentMon) e da coleta normal (hardware).

use lastro_rust::overlay::{
    atalho_teclas, dimensoes_modelo, modelo_mostra, ConfigOverlay,
    EstadoOverlay,
};
use lastro_rust::sensores::EstadoCompartilhado;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

type Handle = *mut c_void;

#[derive(Debug, Clone, Default)]
pub struct HardwareOverlay {
    pub cpu_pct: Option<f64>,
    pub cpu_temp: Option<f64>,
    pub cpu_clock_mhz: Option<f64>,
    pub gpu_uso_pct: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub gpu_watts: Option<f64>,
    pub gpu_clock_mhz: Option<u32>,
    pub ram_pct: Option<f64>,
    pub ram_usada: Option<u64>,
    pub ram_total: Option<u64>,
    pub vram_usada: Option<u64>,
    pub vram_total: Option<u64>,
    pub sensores_ativos: bool,
}

pub struct OverlayJanela {
    pub config: Mutex<ConfigOverlay>,
    pub hardware: Mutex<HardwareOverlay>,
    pub visivel_manual: AtomicBool,
    /// Atalho de captura apertado; a coleta consome e alterna.
    pub pedido_captura: AtomicBool,
    /// Aviso de atalho que não registrou; a coleta consome e mostra
    /// na página (falha de registro nunca é só log, 0.9.1).
    pub aviso_atalho: Mutex<Option<String>>,
}

impl OverlayJanela {
    pub fn novo(config: ConfigOverlay) -> Arc<OverlayJanela> {
        Arc::new(OverlayJanela {
            config: Mutex::new(config),
            hardware: Mutex::new(HardwareOverlay::default()),
            visivel_manual: AtomicBool::new(true),
            pedido_captura: AtomicBool::new(false),
            aviso_atalho: Mutex::new(None),
        })
    }
}

static COMPARTILHADO: OnceLock<(
    Arc<OverlayJanela>,
    Arc<Mutex<EstadoCompartilhado>>,
)> = OnceLock::new();

static INICIADO: AtomicBool = AtomicBool::new(false);
static JANELA_HANDLE: AtomicUsize = AtomicUsize::new(0);

/// Idempotente (0.9.1): chamar de novo com a janela viva não cria
/// segunda thread/janela nem registra atalho em dobro.
pub fn iniciar(
    janela: Arc<OverlayJanela>,
    estado: Arc<Mutex<EstadoCompartilhado>>,
) {
    if INICIADO.swap(true, Ordering::SeqCst) {
        lastro_rust::log("overlay: iniciar chamado com a janela já viva; ignorado");
        return;
    }
    let _ = COMPARTILHADO.set((janela, estado));
    let resultado = std::thread::Builder::new()
        .name("overlay-janela".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(laco_janela);
    if let Err(erro) = resultado {
        INICIADO.store(false, Ordering::SeqCst);
        lastro_rust::log(&format!("falha ao criar thread do overlay: {erro}"));
    }
}

/// Desligamento completo (0.9.1): pede o fechamento à thread da
/// janela, que solta timer/atalhos, destrói a janela e desregistra
/// a classe. Seguro chamar sem janela viva.
pub fn parar() {
    let handle = JANELA_HANDLE.load(Ordering::SeqCst);
    if handle != 0 {
        unsafe {
            PostMessageW(handle as Handle, WM_CLOSE, 0, 0);
        }
    }
}

// ---------------- FFI mínima ----------------

#[repr(C)]
struct Mensagem {
    janela: Handle,
    mensagem: u32,
    wparam: usize,
    lparam: isize,
    tempo: u32,
    ponto_x: i32,
    ponto_y: i32,
    privado: u32,
}

#[repr(C)]
struct ClasseJanela {
    tamanho: u32,
    estilo: u32,
    procedimento: Option<extern "system" fn(Handle, u32, usize, isize) -> isize>,
    extra_classe: i32,
    extra_janela: i32,
    instancia: Handle,
    icone: Handle,
    cursor: Handle,
    fundo: Handle,
    menu: *const u16,
    nome_classe: *const u16,
    icone_pequeno: Handle,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Retangulo {
    esquerda: i32,
    topo: i32,
    direita: i32,
    baixo: i32,
}

#[repr(C)]
struct InfoMonitor {
    tamanho: u32,
    monitor: Retangulo,
    trabalho: Retangulo,
    flags: u32,
}

#[repr(C)]
struct EstruturaPintura {
    dc: Handle,
    apagar: i32,
    pintura: Retangulo,
    restaurar: i32,
    atualizar: i32,
    reservado: [u8; 32],
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(classe: *const ClasseJanela) -> u16;
    fn CreateWindowExW(
        estilo_extra: u32,
        classe: *const u16,
        titulo: *const u16,
        estilo: u32,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        pai: Handle,
        menu: Handle,
        instancia: Handle,
        parametro: *mut c_void,
    ) -> Handle;
    fn DefWindowProcW(janela: Handle, msg: u32, w: usize, l: isize) -> isize;
    fn ShowWindow(janela: Handle, mostrar: i32) -> i32;
    fn SetWindowPos(
        janela: Handle,
        depois: Handle,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        flags: u32,
    ) -> i32;
    fn SetLayeredWindowAttributes(
        janela: Handle,
        chave: u32,
        alfa: u8,
        flags: u32,
    ) -> i32;
    fn SetTimer(janela: Handle, id: usize, ms: u32, proc: *mut c_void) -> usize;
    fn InvalidateRect(janela: Handle, ret: *const Retangulo, apagar: i32) -> i32;
    fn BeginPaint(janela: Handle, pintura: *mut EstruturaPintura) -> Handle;
    fn EndPaint(janela: Handle, pintura: *const EstruturaPintura) -> i32;
    fn GetClientRect(janela: Handle, ret: *mut Retangulo) -> i32;
    fn GetForegroundWindow() -> Handle;
    fn MonitorFromWindow(janela: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut InfoMonitor) -> i32;
    fn GetDpiForWindow(janela: Handle) -> u32;
    fn RegisterHotKey(janela: Handle, id: i32, mods: u32, tecla: u32) -> i32;
    fn UnregisterHotKey(janela: Handle, id: i32) -> i32;
    fn GetMessageW(msg: *mut Mensagem, janela: Handle, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Mensagem) -> i32;
    fn DispatchMessageW(msg: *const Mensagem) -> isize;
    fn PostQuitMessage(codigo: i32);
    fn IsWindowVisible(janela: Handle) -> i32;
    fn DestroyWindow(janela: Handle) -> i32;
    fn KillTimer(janela: Handle, id: usize) -> i32;
    fn UnregisterClassW(classe: *const u16, instancia: Handle) -> i32;
    fn PostMessageW(janela: Handle, msg: u32, w: usize, l: isize) -> i32;
    fn ValidateRect(janela: Handle, ret: *const Retangulo) -> i32;
}

#[repr(C)]
#[derive(Default)]
struct ExtensaoTexto {
    largura: i32,
    altura: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateCompatibleBitmap(dc: Handle, largura: i32, altura: i32) -> Handle;
    fn SelectObject(dc: Handle, objeto: Handle) -> Handle;
    fn DeleteObject(objeto: Handle) -> i32;
    fn DeleteDC(dc: Handle) -> i32;
    fn BitBlt(
        destino: Handle,
        x: i32,
        y: i32,
        largura: i32,
        altura: i32,
        origem: Handle,
        x_origem: i32,
        y_origem: i32,
        operacao: u32,
    ) -> i32;
    fn CreateSolidBrush(cor: u32) -> Handle;
    fn CreatePen(estilo: i32, largura: i32, cor: u32) -> Handle;
    fn FillRect(dc: Handle, ret: *const Retangulo, pincel: Handle) -> i32;
    fn Rectangle(dc: Handle, e: i32, t: i32, d: i32, b: i32) -> i32;
    fn MoveToEx(dc: Handle, x: i32, y: i32, anterior: *mut c_void) -> i32;
    fn LineTo(dc: Handle, x: i32, y: i32) -> i32;
    fn SetBkMode(dc: Handle, modo: i32) -> i32;
    fn SetTextColor(dc: Handle, cor: u32) -> u32;
    fn TextOutW(dc: Handle, x: i32, y: i32, texto: *const u16, tamanho: i32) -> i32;
    fn GetTextExtentPoint32W(
        dc: Handle,
        texto: *const u16,
        tamanho: i32,
        extensao: *mut ExtensaoTexto,
    ) -> i32;
    fn CreateFontW(
        altura: i32,
        largura: i32,
        escapamento: i32,
        orientacao: i32,
        peso: i32,
        italico: u32,
        sublinhado: u32,
        riscado: u32,
        charset: u32,
        precisao_saida: u32,
        precisao_recorte: u32,
        qualidade: u32,
        familia: u32,
        fonte: *const u16,
    ) -> Handle;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(nome: *const u16) -> Handle;
    fn GetLastError() -> u32;
}

const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_PAINT: u32 = 0x000F;
const WM_TIMER: u32 = 0x0113;
const WM_HOTKEY: u32 = 0x0312;
const WM_NCHITTEST: u32 = 0x0084;
const HTTRANSPARENT: isize = -1;
const SW_HIDE: i32 = 0;
const SW_SHOWNOACTIVATE: i32 = 4;

fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(std::iter::once(0)).collect()
}

fn cor(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

struct DadosDesenho {
    /// Modelo de desenho (0.9.10): completo/compacto/minimo/barra.
    modelo: &'static str,
    titulo: String,
    fps_texto: Option<String>,
    linhas: Vec<(String, String)>,
    /// Segmentos da linha única do modelo barra.
    segmentos: Vec<String>,
    grafico: Vec<f64>,
    nota: Option<String>,
    capturando: bool,
}

fn numero(valor: Option<f64>, casas: usize, sufixo: &str) -> String {
    match valor {
        Some(v) => format!(
            "{}{sufixo}",
            lastro_rust::formatar_numero(v, casas)
        ),
        None => "sem leitura".into(),
    }
}

fn api_curta(comp: &EstadoCompartilhado) -> String {
    comp.overlay
        .api_grafica
        .as_ref()
        .map(|api| {
            // Versão curta para caber na janela; o texto
            // completo com a nota vai na página Overlay.
            let nota = api.nota.as_deref().unwrap_or("");
            if nota.contains("DXVK") {
                "DirectX 11 (DXVK→Vulkan)".into()
            } else if nota.contains("VKD3D") {
                "DirectX 12 (VKD3D→Vulkan)".into()
            } else if nota.contains("Zink") {
                "OpenGL (Zink→Vulkan)".into()
            } else if api.detectadas.len() > 1 {
                api.detectadas.join(" + ")
            } else {
                api.texto.clone()
            }
        })
        .unwrap_or_else(|| "API sem leitura".into())
}

fn truncar(texto: &str, maximo: usize) -> String {
    if texto.chars().count() <= maximo {
        texto.to_string()
    } else {
        let corte: String = texto.chars().take(maximo - 1).collect();
        format!("{corte}…")
    }
}

/// Número curto da barra: ausência é "—", nunca zero inventado.
fn numero_barra(valor: Option<f64>, casas: usize, sufixo: &str) -> String {
    match valor {
        Some(v) => format!("{}{sufixo}", lastro_rust::formatar_numero(v, casas)),
        None => "—".into(),
    }
}

fn montar_dados() -> Option<(DadosDesenho, ConfigOverlay)> {
    let (janela, estado) = COMPARTILHADO.get()?;
    if !janela.visivel_manual.load(Ordering::Relaxed) {
        return None;
    }
    let config = janela.config.lock().ok()?.clone();
    let comp = estado.lock().ok()?;
    if comp.overlay.estado != EstadoOverlay::Ativo {
        return None;
    }
    let jogo = comp.overlay.jogo.clone()?;
    let hardware = janela.hardware.lock().ok()?.clone();
    let m = &config.metricas;
    let modelo = config.modelo();
    // Toggle do usuário E o modelo mostra a métrica.
    let mostra = |metrica: &str, ligado: bool| {
        ligado && modelo_mostra(modelo, metrica)
    };
    let mut linhas: Vec<(String, String)> = Vec::new();
    let mut segmentos: Vec<String> = Vec::new();
    let fps_texto = if mostra("fps", m.fps) {
        Some(numero(comp.overlay.fps, 0, " FPS"))
    } else {
        None
    };
    if modelo == "barra" {
        if let Some(fps) = &fps_texto {
            segmentos.push(fps.clone());
        }
        if mostra("frametime", m.frametime) {
            segmentos.push(numero_barra(comp.overlay.frametime_ms, 2, " ms"));
        }
        if mostra("cpu", m.cpu) {
            segmentos.push(format!(
                "CPU {} {}",
                numero_barra(hardware.cpu_pct, 0, "%"),
                numero_barra(hardware.cpu_temp, 0, "°C")
            ));
        }
        if mostra("gpu", m.gpu) {
            segmentos.push(format!(
                "GPU {} {}",
                numero_barra(hardware.gpu_uso_pct, 0, "%"),
                numero_barra(hardware.gpu_temp_c, 0, "°C")
            ));
        }
        if mostra("ram", m.ram) {
            segmentos.push(format!(
                "RAM {}",
                numero_barra(hardware.ram_pct, 0, "%")
            ));
        }
        if mostra("api_grafica", m.api_grafica) {
            segmentos.push(api_curta(&comp));
        }
        if comp.overlay.captura_ativa {
            segmentos.push("● CAPTURA".into());
        }
        if segmentos.is_empty() {
            segmentos.push("overlay".into());
        }
    } else {
        if mostra("api_grafica", m.api_grafica) {
            // No mínimo a API vai pequena, sem rótulo, sob o FPS.
            let rotulo = if modelo == "minimo" { "" } else { "API" };
            linhas.push((rotulo.into(), api_curta(&comp)));
        }
        if mostra("frametime", m.frametime) {
            let valor = if modelo == "compacto" {
                format!(
                    "{}  (1% {})",
                    numero(comp.overlay.frametime_ms, 2, " ms"),
                    numero(comp.overlay.low_1_fps, 0, " FPS")
                )
            } else {
                format!(
                    "{}  (1% {} · 0,1% {})",
                    numero(comp.overlay.frametime_ms, 2, " ms"),
                    numero(comp.overlay.low_1_fps, 0, " FPS"),
                    numero(comp.overlay.low_01_fps, 0, " FPS")
                )
            };
            linhas.push(("Frametime".into(), valor));
        }
        if mostra("cpu", m.cpu) {
            linhas.push((
                "CPU".into(),
                format!(
                    "{} · {}",
                    numero(hardware.cpu_pct, 0, "%"),
                    numero(hardware.cpu_temp, 0, " °C")
                ),
            ));
        }
        if mostra("gpu", m.gpu) {
            let valor = if modelo == "compacto" {
                format!(
                    "{} · {}",
                    numero(hardware.gpu_uso_pct, 0, "%"),
                    numero(hardware.gpu_temp_c, 0, " °C")
                )
            } else {
                format!(
                    "{} · {} · {}",
                    numero(hardware.gpu_uso_pct, 0, "%"),
                    numero(hardware.gpu_temp_c, 0, " °C"),
                    numero(hardware.gpu_watts, 0, " W")
                )
            };
            linhas.push(("GPU".into(), valor));
        }
        if mostra("ram", m.ram) {
            let detalhe = match (hardware.ram_usada, hardware.ram_total) {
                (Some(usada), Some(total)) => format!(
                    "{} / {}",
                    lastro_rust::formatar_bytes(usada),
                    lastro_rust::formatar_bytes(total)
                ),
                _ => numero(hardware.ram_pct, 0, "%"),
            };
            linhas.push(("RAM".into(), detalhe));
        }
        if mostra("vram", m.vram) {
            let detalhe = match (hardware.vram_usada, hardware.vram_total) {
                (Some(usada), Some(total)) => format!(
                    "{} / {}",
                    lastro_rust::formatar_bytes(usada),
                    lastro_rust::formatar_bytes(total)
                ),
                _ => "sem leitura".into(),
            };
            linhas.push(("VRAM".into(), detalhe));
        }
        if mostra("clocks", m.clocks) {
            linhas.push((
                "Clocks".into(),
                format!(
                    "CPU {} · GPU {}",
                    numero(hardware.cpu_clock_mhz, 0, " MHz"),
                    hardware
                        .gpu_clock_mhz
                        .map(|c| format!("{c} MHz"))
                        .unwrap_or_else(|| "sem leitura".into())
                ),
            ));
        }
    }
    // Nota de leitura faltando só nos blocos com espaço para ela;
    // mínimo/barra ficam discretos (a página Overlay nomeia).
    let nota = if modelo == "minimo" || modelo == "barra" {
        None
    } else if !hardware.sensores_ativos
        && (m.cpu && hardware.cpu_temp.is_none())
    {
        Some("temp/clock da CPU: ative os sensores completos".into())
    } else if m.gpu && hardware.gpu_uso_pct.is_none() {
        Some("GPU sem leitura no modo normal".into())
    } else {
        None
    };
    Some((
        DadosDesenho {
            modelo,
            titulo: truncar(&jogo, if modelo == "compacto" { 26 } else { 34 }),
            fps_texto,
            linhas,
            segmentos,
            grafico: if mostra("grafico", m.grafico) {
                comp.overlay.grafico.clone()
            } else {
                Vec::new()
            },
            nota,
            capturando: comp.overlay.captura_ativa,
        },
        config,
    ))
}

fn dimensoes(dados: &DadosDesenho, escala: f64) -> (i32, i32) {
    let caracteres_barra: usize = dados
        .segmentos
        .iter()
        .map(|segmento| segmento.chars().count() + 3)
        .sum();
    dimensoes_modelo(
        dados.modelo,
        escala,
        dados.linhas.len(),
        dados.fps_texto.is_some(),
        !dados.grafico.is_empty(),
        dados.nota.is_some() || dados.capturando,
        caracteres_barra,
    )
}

fn fonte(tamanho: f64, escala: f64, negrito: bool) -> Handle {
    unsafe {
        CreateFontW(
            -((tamanho * escala) as i32),
            0,
            0,
            0,
            if negrito { 700 } else { 400 },
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            largo("Segoe UI").as_ptr(),
        )
    }
}

fn texto(dc: Handle, x: i32, y: i32, conteudo: &str) {
    let largo: Vec<u16> = conteudo.encode_utf16().collect();
    unsafe {
        TextOutW(dc, x, y, largo.as_ptr(), largo.len() as i32);
    }
}

fn largura_texto(dc: Handle, conteudo: &str) -> i32 {
    let largo: Vec<u16> = conteudo.encode_utf16().collect();
    let mut extensao = ExtensaoTexto::default();
    let ok = unsafe {
        GetTextExtentPoint32W(
            dc,
            largo.as_ptr(),
            largo.len() as i32,
            &mut extensao,
        )
    };
    if ok != 0 {
        extensao.largura
    } else {
        // Estimativa se a medição falhar; nunca zero.
        (conteudo.chars().count() as i32 * 7).max(1)
    }
}

fn desenhar(janela: Handle) {
    // WM_PAINT SEMPRE valida a região (0.9.1): sem BeginPaint/
    // EndPaint o Windows reposta WM_PAINT sem parar e um núcleo
    // fica a 100% com o overlay congelado. Mesmo sem dados para
    // desenhar, a região é validada.
    let mut pintura = EstruturaPintura {
        dc: std::ptr::null_mut(),
        apagar: 0,
        pintura: Retangulo::default(),
        restaurar: 0,
        atualizar: 0,
        reservado: [0; 32],
    };
    let dc_tela = unsafe { BeginPaint(janela, &mut pintura) };
    if dc_tela.is_null() {
        unsafe {
            ValidateRect(janela, std::ptr::null());
            EndPaint(janela, &pintura);
        }
        return;
    }
    let Some((dados, config)) = montar_dados() else {
        unsafe { EndPaint(janela, &pintura) };
        return;
    };
    unsafe {
        let mut ret = Retangulo::default();
        GetClientRect(janela, &mut ret);
        let largura = ret.direita - ret.esquerda;
        let altura = ret.baixo - ret.topo;
        if largura <= 0 || altura <= 0 {
            EndPaint(janela, &pintura);
            return;
        }
        let dpi = GetDpiForWindow(janela);
        let escala = (if dpi == 0 { 96.0 } else { dpi as f64 } / 96.0)
            * config.escala();
        let dc = CreateCompatibleDC(dc_tela);
        let bitmap = CreateCompatibleBitmap(dc_tela, largura, altura);
        let bitmap_antigo = SelectObject(dc, bitmap);
        // Fundo escuro + borda.
        let pincel_fundo = CreateSolidBrush(cor(12, 14, 18));
        FillRect(dc, &ret, pincel_fundo);
        DeleteObject(pincel_fundo);
        let caneta_borda = CreatePen(0, 1, cor(70, 80, 95));
        let pincel_vazio = CreateSolidBrush(cor(12, 14, 18));
        let caneta_antiga = SelectObject(dc, caneta_borda);
        let pincel_antigo = SelectObject(dc, pincel_vazio);
        Rectangle(dc, 0, 0, largura, altura);
        SelectObject(dc, caneta_antiga);
        SelectObject(dc, pincel_antigo);
        DeleteObject(caneta_borda);
        DeleteObject(pincel_vazio);
        SetBkMode(dc, 1); // TRANSPARENT

        let margem = (12.0 * escala) as i32;
        let mut y = (8.0 * escala) as i32;
        let fonte_titulo = fonte(14.0, escala, true);
        let fonte_antiga = SelectObject(dc, fonte_titulo);
        let fonte_linha = fonte(
            if dados.modelo == "minimo" { 11.0 } else { 13.0 },
            escala,
            false,
        );
        if dados.modelo == "barra" {
            // Faixa fina: uma linha só, FPS em verde, resto claro,
            // captura em vermelho; segmentos medidos de verdade.
            let fonte_barra = fonte(13.0, escala, true);
            SelectObject(dc, fonte_barra);
            let mut x = margem;
            let y_barra = ((altura as f64 - 17.0 * escala) / 2.0) as i32;
            for (i, segmento) in dados.segmentos.iter().enumerate() {
                if i > 0 {
                    SetTextColor(dc, cor(110, 125, 145));
                    texto(dc, x, y_barra, " · ");
                    x += largura_texto(dc, " · ");
                }
                let cor_segmento = if segmento.contains("CAPTURA") {
                    cor(255, 90, 90)
                } else if i == 0 && dados.fps_texto.is_some() {
                    cor(110, 231, 160)
                } else {
                    cor(235, 240, 245)
                };
                SetTextColor(dc, cor_segmento);
                texto(dc, x, y_barra, segmento);
                x += largura_texto(dc, segmento);
            }
            SelectObject(dc, fonte_titulo);
            DeleteObject(fonte_barra);
            y = altura;
        } else {
            // Título (jogo) + indicador de captura; mínimo não
            // mostra título, só FPS e API pequena.
            if dados.modelo != "minimo" {
                SetTextColor(dc, cor(235, 240, 245));
                texto(dc, margem, y, &dados.titulo);
                if dados.capturando {
                    SetTextColor(dc, cor(255, 90, 90));
                    texto(dc, largura - (86.0 * escala) as i32, y, "● CAPTURA");
                }
                y += (if dados.modelo == "compacto" {
                    19.0
                } else {
                    20.0
                } * escala) as i32;
            }
            if let Some(fps) = &dados.fps_texto {
                let fonte_fps = fonte(
                    if dados.modelo == "completo" {
                        28.0
                    } else {
                        24.0
                    },
                    escala,
                    true,
                );
                SelectObject(dc, fonte_fps);
                SetTextColor(dc, cor(110, 231, 160));
                texto(dc, margem, y, fps);
                if dados.modelo == "minimo" && dados.capturando {
                    let x = margem + largura_texto(dc, fps) + (8.0 * escala) as i32;
                    SetTextColor(dc, cor(255, 90, 90));
                    texto(dc, x, y, "●");
                }
                SelectObject(dc, fonte_titulo);
                DeleteObject(fonte_fps);
                y += (if dados.modelo == "completo" {
                    34.0
                } else {
                    30.0
                } * escala) as i32;
            }
            SelectObject(dc, fonte_linha);
            let coluna = if dados.modelo == "compacto" {
                62.0
            } else {
                72.0
            };
            let passo = if dados.modelo == "minimo" {
                16.0
            } else if dados.modelo == "compacto" {
                18.0
            } else {
                19.0
            };
            for (rotulo, valor) in &dados.linhas {
                if rotulo.is_empty() {
                    SetTextColor(dc, cor(150, 162, 178));
                    texto(dc, margem, y, valor);
                } else {
                    SetTextColor(dc, cor(150, 162, 178));
                    texto(dc, margem, y, rotulo);
                    SetTextColor(dc, cor(235, 240, 245));
                    texto(dc, margem + (coluna * escala) as i32, y, valor);
                }
                y += (passo * escala) as i32;
            }
        }
        if !dados.grafico.is_empty() {
            let gx = margem;
            let gy = y + (4.0 * escala) as i32;
            let gw = largura - margem * 2;
            let gh = (44.0 * escala) as i32;
            let maximo = dados
                .grafico
                .iter()
                .copied()
                .fold(33.3f64, f64::max);
            // Linha de referência 16,7 ms (60 FPS).
            let caneta_ref = CreatePen(0, 1, cor(70, 80, 95));
            let antiga = SelectObject(dc, caneta_ref);
            let y_ref = gy + gh - ((16.7 / maximo) * gh as f64) as i32;
            MoveToEx(dc, gx, y_ref, std::ptr::null_mut());
            LineTo(dc, gx + gw, y_ref);
            SelectObject(dc, antiga);
            DeleteObject(caneta_ref);
            let caneta = CreatePen(
                0,
                ((1.5 * escala) as i32).max(1),
                cor(110, 231, 160),
            );
            let antiga = SelectObject(dc, caneta);
            let total = dados.grafico.len();
            for (i, valor) in dados.grafico.iter().enumerate() {
                let x = gx
                    + if total > 1 {
                        (i as f64 / (total - 1) as f64 * gw as f64) as i32
                    } else {
                        0
                    };
                let yy = gy + gh
                    - ((valor / maximo).clamp(0.0, 1.0) * gh as f64) as i32;
                if i == 0 {
                    MoveToEx(dc, x, yy, std::ptr::null_mut());
                } else {
                    LineTo(dc, x, yy);
                }
            }
            SelectObject(dc, antiga);
            DeleteObject(caneta);
            y = gy + gh + (4.0 * escala) as i32;
        }
        if let Some(nota) = &dados.nota {
            let fonte_nota = fonte(11.0, escala, false);
            SelectObject(dc, fonte_nota);
            SetTextColor(dc, cor(240, 190, 90));
            texto(dc, margem, y, nota);
            SelectObject(dc, fonte_linha);
            DeleteObject(fonte_nota);
        }
        SelectObject(dc, fonte_antiga);
        DeleteObject(fonte_titulo);
        DeleteObject(fonte_linha);
        BitBlt(dc_tela, 0, 0, largura, altura, dc, 0, 0, 0x00CC0020);
        SelectObject(dc, bitmap_antigo);
        DeleteObject(bitmap);
        DeleteDC(dc);
        EndPaint(janela, &pintura);
    }
}

extern "system" fn procedimento(
    janela: Handle,
    mensagem: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    match mensagem {
        WM_NCHITTEST => HTTRANSPARENT,
        WM_PAINT => {
            desenhar(janela);
            0
        }
        WM_TIMER => {
            atualizar(janela);
            0
        }
        WM_HOTKEY => {
            // Atalhos só existem registrados com o overlay ativo
            // (ver atualizar); aqui só despacha pelo id vigente.
            let (id_overlay, id_captura) = {
                let atalhos = travar_atalhos();
                (
                    atalhos.overlay.as_ref().map(|a| a.id),
                    atalhos.captura.as_ref().map(|a| a.id),
                )
            };
            if let Some((compartilhado, _)) = COMPARTILHADO.get() {
                if Some(wparam as i32) == id_overlay {
                    let atual =
                        compartilhado.visivel_manual.load(Ordering::Relaxed);
                    compartilhado
                        .visivel_manual
                        .store(!atual, Ordering::Relaxed);
                    lastro_rust::log(&format!(
                        "overlay: atalho mostrar/esconder -> {}",
                        if atual { "escondido" } else { "visível" }
                    ));
                } else if Some(wparam as i32) == id_captura {
                    compartilhado
                        .pedido_captura
                        .store(true, Ordering::Relaxed);
                }
            }
            0
        }
        WM_CLOSE => {
            // Desligamento completo: timer e atalhos soltos antes
            // de destruir; a classe sai no WM_DESTROY.
            unsafe {
                KillTimer(janela, 1);
            }
            soltar_atalhos(janela);
            unsafe {
                DestroyWindow(janela);
            }
            0
        }
        WM_DESTROY => {
            soltar_atalhos(janela);
            unsafe {
                let instancia = GetModuleHandleW(std::ptr::null());
                UnregisterClassW(largo("LastroRustOverlay").as_ptr(), instancia);
                PostQuitMessage(0);
            }
            JANELA_HANDLE.store(0, Ordering::SeqCst);
            INICIADO.store(false, Ordering::SeqCst);
            0
        }
        _ => unsafe { DefWindowProcW(janela, mensagem, wparam, lparam) },
    }
}

static TICKS: AtomicU64 = AtomicU64::new(0);
static ULTIMO_RET: Mutex<(i32, i32, i32, i32)> = Mutex::new((0, 0, 0, 0));

#[derive(Clone)]
struct AtalhoRegistrado {
    id: i32,
    texto: String,
}

#[derive(Default)]
struct EstadoAtalhos {
    overlay: Option<AtalhoRegistrado>,
    captura: Option<AtalhoRegistrado>,
    /// Tick (50 ms) da próxima retentativa após falha.
    proxima_tentativa: u64,
    /// Aviso já mostrado neste episódio de falha (não repete).
    avisado: bool,
}

static ATALHOS: Mutex<EstadoAtalhos> = Mutex::new(EstadoAtalhos {
    overlay: None,
    captura: None,
    proxima_tentativa: 0,
    avisado: false,
});

fn travar_atalhos() -> std::sync::MutexGuard<'static, EstadoAtalhos> {
    match ATALHOS.lock() {
        Ok(guarda) => guarda,
        Err(envenenado) => envenenado.into_inner(),
    }
}

/// Solta os dois atalhos (overlay desligado ou janela fechando):
/// Ctrl+Shift+C volta a ser do sistema.
fn soltar_atalhos(janela: Handle) {
    let mut atalhos = travar_atalhos();
    let registrados = [atalhos.overlay.take(), atalhos.captura.take()];
    for registrado in registrados.into_iter().flatten() {
        unsafe {
            UnregisterHotKey(janela, registrado.id);
        }
    }
    atalhos.proxima_tentativa = 0;
    atalhos.avisado = false;
    if let Some((compartilhado, _)) = COMPARTILHADO.get() {
        if let Ok(mut aviso) = compartilhado.aviso_atalho.lock() {
            *aviso = None;
        }
    }
}

/// Garante um atalho registrado com o texto desejado. Trocar
/// registra o NOVO (id alternado) antes de soltar o antigo: se o
/// novo falhar (outro programa usando), o antigo continua valendo
/// e a tentativa se repete a cada ~5 s, com aviso na página.
fn garantir_um_atalho(
    janela: Handle,
    slot: &mut Option<AtalhoRegistrado>,
    desejado: &str,
    ids: (i32, i32),
    rotulo: &str,
    compartilhado: &OverlayJanela,
    atalhos: &mut EstadoAtalhos,
) {
    if slot
        .as_ref()
        .map(|registrado| registrado.texto == desejado)
        .unwrap_or(false)
    {
        return;
    }
    let tick = TICKS.load(Ordering::Relaxed);
    if tick < atalhos.proxima_tentativa {
        return;
    }
    let Some((mods, tecla)) = atalho_teclas(desejado) else {
        return;
    };
    // Id livre: o alternado em relação ao vigente (ou o primeiro).
    let id_novo = match slot.as_ref() {
        Some(registrado) if registrado.id == ids.0 => ids.1,
        _ => ids.0,
    };
    // MOD_NOREPEAT = 0x4000
    let registrou = unsafe { RegisterHotKey(janela, id_novo, mods | 0x4000, tecla) };
    if registrou != 0 {
        if let Some(antigo) = slot.replace(AtalhoRegistrado {
            id: id_novo,
            texto: desejado.to_string(),
        }) {
            unsafe {
                UnregisterHotKey(janela, antigo.id);
            }
        }
        atalhos.avisado = false;
        if let Ok(mut aviso) = compartilhado.aviso_atalho.lock() {
            *aviso = None;
        }
        lastro_rust::log(&format!("overlay: atalho {rotulo} {desejado} registrado"));
    } else {
        let codigo = unsafe { GetLastError() };
        lastro_rust::log(&format!(
            "overlay: atalho {rotulo} {desejado} não registrou (código \
             {codigo}); outro programa pode estar usando — retento em \
             ~5 s{}",
            if slot.is_some() {
                " e o atalho anterior continua valendo"
            } else {
                ""
            }
        ));
        atalhos.proxima_tentativa = tick + 100; // 100 ticks de 50 ms
        if !atalhos.avisado {
            atalhos.avisado = true;
            if let Ok(mut aviso) = compartilhado.aviso_atalho.lock() {
                *aviso = Some(format!(
                    "O atalho {rotulo} {desejado} não registrou: outro \
                     programa já está usando essa combinação. {}Troque o \
                     atalho na página Overlay ou feche o outro programa; \
                     continuo tentando a cada poucos segundos.",
                    if slot.is_some() {
                        "O atalho anterior continua funcionando. "
                    } else {
                        ""
                    }
                ));
            }
        }
    }
}

fn garantir_atalhos(
    janela: Handle,
    config: &ConfigOverlay,
    compartilhado: &OverlayJanela,
) {
    let mut atalhos = travar_atalhos();
    // Overlay usa ids 1/3, captura 2/4 (alternados na troca).
    let mut overlay = atalhos.overlay.clone();
    garantir_um_atalho(
        janela,
        &mut overlay,
        &config.atalho,
        (1, 3),
        "do overlay",
        compartilhado,
        &mut atalhos,
    );
    atalhos.overlay = overlay;
    let mut captura = atalhos.captura.clone();
    garantir_um_atalho(
        janela,
        &mut captura,
        &config.atalho_captura,
        (2, 4),
        "de captura",
        compartilhado,
        &mut atalhos,
    );
    atalhos.captura = captura;
}

fn atualizar(janela: Handle) {
    let tick = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let Some((compartilhado, estado)) = COMPARTILHADO.get() else {
        return;
    };
    // Atalhos globais SÓ com o overlay ativo (0.9.1): desligado,
    // Ctrl+Shift+C não fica roubado do sistema.
    let overlay_ativo = estado
        .lock()
        .map(|comp| comp.overlay.estado == EstadoOverlay::Ativo)
        .unwrap_or(false);
    if overlay_ativo {
        if let Ok(config) = compartilhado.config.lock() {
            garantir_atalhos(janela, &config.clone(), compartilhado);
        }
    } else {
        soltar_atalhos(janela);
    }
    match montar_dados() {
        Some((dados, config)) => {
            let dpi = unsafe { GetDpiForWindow(janela) };
            let escala = (if dpi == 0 { 96.0 } else { dpi as f64 } / 96.0)
                * config.escala();
            let (largura, altura) = dimensoes(&dados, escala);
            // Canto no monitor do jogo em primeiro plano.
            let mut info = InfoMonitor {
                tamanho: std::mem::size_of::<InfoMonitor>() as u32,
                monitor: Retangulo::default(),
                trabalho: Retangulo::default(),
                flags: 0,
            };
            let trabalho = unsafe {
                let frente = GetForegroundWindow();
                let monitor = MonitorFromWindow(frente, 1);
                if GetMonitorInfoW(monitor, &mut info) != 0 {
                    info.trabalho
                } else {
                    Retangulo {
                        esquerda: 0,
                        topo: 0,
                        direita: 1920,
                        baixo: 1080,
                    }
                }
            };
            let margem = (14.0 * escala) as i32;
            // Modelo barra (ou qualquer um) nunca passa da área
            // útil do monitor do jogo.
            let largura = largura.min(
                (trabalho.direita - trabalho.esquerda - margem * 2).max(120),
            );
            let x = if config.canto.ends_with("direito") {
                trabalho.direita - largura - margem
            } else {
                trabalho.esquerda + margem
            };
            let y = if config.canto.starts_with("inferior") {
                trabalho.baixo - altura - margem
            } else {
                trabalho.topo + margem
            };
            unsafe {
                let alfa = (config.opacidade.clamp(0.3, 1.0) * 255.0) as u8;
                SetLayeredWindowAttributes(janela, 0, alfa, 0x2);
                let ret = (x, y, largura, altura);
                let mudou = {
                    let ultimo = ULTIMO_RET
                        .lock()
                        .map(|guarda| *guarda)
                        .unwrap_or((0, 0, 0, 0));
                    ultimo != ret
                };
                // Topmost reafirmado a cada ~1 s (jogo fullscreen
                // pode empurrar o overlay para trás); falha de
                // SetWindowPos NÃO é cacheada — retenta no próximo
                // tick em vez de fingir que posicionou.
                if mudou || tick % 20 == 0 {
                    let ok = SetWindowPos(
                        janela,
                        -1isize as Handle, // HWND_TOPMOST
                        x,
                        y,
                        largura,
                        altura,
                        0x0010 | 0x0040, // NOACTIVATE | SHOWWINDOW
                    );
                    if ok != 0 {
                        if let Ok(mut ultimo) = ULTIMO_RET.lock() {
                            *ultimo = ret;
                        }
                    } else {
                        if let Ok(mut ultimo) = ULTIMO_RET.lock() {
                            *ultimo = (0, 0, 0, 0);
                        }
                        if tick % 100 == 0 {
                            lastro_rust::log(&format!(
                                "overlay: SetWindowPos falhou (código {}); \
                                 retentando",
                                GetLastError()
                            ));
                        }
                    }
                }
                if IsWindowVisible(janela) == 0 {
                    ShowWindow(janela, SW_SHOWNOACTIVATE);
                }
                // Redesenho ~10x/s (timer de 50 ms, pinta a cada 2).
                if tick % 2 == 0 {
                    InvalidateRect(janela, std::ptr::null(), 0);
                }
            }
        }
        None => unsafe {
            if IsWindowVisible(janela) != 0 {
                ShowWindow(janela, SW_HIDE);
                if let Ok(mut ultimo) = ULTIMO_RET.lock() {
                    *ultimo = (0, 0, 0, 0);
                }
            }
        },
    }
}

fn laco_janela() {
    unsafe {
        let instancia = GetModuleHandleW(std::ptr::null());
        let nome = largo("LastroRustOverlay");
        let classe = ClasseJanela {
            tamanho: std::mem::size_of::<ClasseJanela>() as u32,
            estilo: 0,
            procedimento: Some(procedimento),
            extra_classe: 0,
            extra_janela: 0,
            instancia,
            icone: std::ptr::null_mut(),
            cursor: std::ptr::null_mut(),
            fundo: std::ptr::null_mut(),
            menu: std::ptr::null(),
            nome_classe: nome.as_ptr(),
            icone_pequeno: std::ptr::null_mut(),
        };
        if RegisterClassExW(&classe) == 0 {
            let codigo = GetLastError();
            // 1410 = ERROR_CLASS_ALREADY_EXISTS: classe de uma
            // janela anterior ainda registrada; dá para reusar.
            if codigo != 1410 {
                lastro_rust::log(&format!(
                    "overlay: RegisterClassExW falhou (código {codigo})"
                ));
                INICIADO.store(false, Ordering::SeqCst);
                return;
            }
        }
        // WS_EX_TOPMOST | TRANSPARENT | LAYERED | TOOLWINDOW |
        // NOACTIVATE; WS_POPUP. Click-through e sem foco.
        let janela = CreateWindowExW(
            0x0000_0008 | 0x0000_0020 | 0x0008_0000 | 0x0000_0080
                | 0x0800_0000,
            nome.as_ptr(),
            largo("Lastro Rust Overlay").as_ptr(),
            0x8000_0000,
            0,
            0,
            320,
            200,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instancia,
            std::ptr::null_mut(),
        );
        if janela.is_null() {
            lastro_rust::log(&format!(
                "overlay: CreateWindowExW falhou (código {})",
                GetLastError()
            ));
            UnregisterClassW(nome.as_ptr(), instancia);
            INICIADO.store(false, Ordering::SeqCst);
            return;
        }
        JANELA_HANDLE.store(janela as usize, Ordering::SeqCst);
        if SetTimer(janela, 1, 50, std::ptr::null_mut()) == 0 {
            lastro_rust::log(&format!(
                "overlay: SetTimer falhou (código {}); janela sem \
                 atualização",
                GetLastError()
            ));
        }
        lastro_rust::log("overlay: janela nativa criada (oculta até ativar)");
        let mut mensagem = Mensagem {
            janela: std::ptr::null_mut(),
            mensagem: 0,
            wparam: 0,
            lparam: 0,
            tempo: 0,
            ponto_x: 0,
            ponto_y: 0,
            privado: 0,
        };
        loop {
            let resultado = GetMessageW(&mut mensagem, std::ptr::null_mut(), 0, 0);
            if resultado <= 0 {
                break;
            }
            TranslateMessage(&mensagem);
            DispatchMessageW(&mensagem);
        }
        // Saída do laço: nada fica registrado para trás.
        JANELA_HANDLE.store(0, Ordering::SeqCst);
        INICIADO.store(false, Ordering::SeqCst);
        lastro_rust::log("overlay: janela nativa encerrada (timer/atalhos/classe soltos)");
    }
}
