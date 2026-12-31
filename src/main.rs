//! Lastro Rust 0.9.3 — Edição Leandro: janela em Rust (tao +
//! wry/WebView2, mesma stack dos outros programas do Leandro).
//! Recriação original inspirada no Lastro de murilaiooo
//! (github.com/murilaiooo/lastro, Apache 2.0) — nenhum código do
//! original. Coleta em thread de fundo a cada 1 s; a janela só
//! recebe o estado pronto por IPC, sem travar. Sensores completos
//! (opcional, clique + UAC) vivem em `sensores`: sidecar C#
//! próprio + LibreHardwareMonitorLib (MPL-2.0) + PawnIO oficial.
//! Leitura é o padrão; escrita só na página Fans (0.4.0), no
//! clique, com restauração ao automático ao fechar. Atualização
//! automática (0.5.0, `atualizacao`): única rede do programa,
//! consulta ao GitHub desligável, baixa + SHA-256 em segundo
//! plano e só aplica no clique dele. O overlay
//! tipo RivaTuner usa o PresentMon
//! oficial da Intel (MIT) no mesmo componente, sem injeção no
//! jogo e sem limitador de FPS; a janela dele é Win32 nativa
//! (`overlay_janela`), transparente e click-through.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "Lastro Rust {} é um programa para Windows 11. \
         No Linux só a lógica pura roda (cargo test --lib).",
        lastro_rust::VERSAO
    );
}

#[cfg(windows)]
mod overlay_janela;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
use lastro_rust as core;
#[cfg(windows)]
use core::coleta::{self, Coletor};
#[cfg(windows)]
use serde_json::{json, Value};
#[cfg(windows)]
use std::collections::HashSet;
#[cfg(windows)]
use std::sync::{Arc, Mutex};
#[cfg(windows)]
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
#[cfg(windows)]
use wry::{Rect, WebContext, WebView, WebViewBuilder};

#[cfg(windows)]
#[derive(Debug, Clone)]
enum Evento {
    Pagina(String),
    Estado(String),
    Estatico(String),
    Instalados(String),
    Historico(String),
    Aviso { texto: String, erro: bool },
    Tuning(String),
    /// Atualização aplicada e versão nova lançada: fechar esta
    /// cópia (a nova espera o PID sair para abrir a janela).
    FecharParaAtualizar,
}

/// Estado dividido entre a janela e a thread de coleta.
#[cfg(windows)]
struct Compartilhado {
    config: core::Config,
    historico: Vec<core::Amostra>,
    sessao_kwh: f64,
    historico_kwh: f64,
    alertas_ativos: HashSet<String>,
}

#[cfg(windows)]
struct App {
    gerenciador_sensores: Arc<core::sensores::Gerenciador>,
    tuning: Arc<core::tuning::GerenciadorTuning>,
    tuning_pagina_ativa: Arc<std::sync::atomic::AtomicBool>,
    overlay_janela: Arc<overlay_janela::OverlayJanela>,
    janela: Window,
    _contexto: WebContext,
    pagina: WebView,
    proxy: EventLoopProxy<Evento>,
    compartilhado: Arc<Mutex<Compartilhado>>,
    atualizacao: core::atualizacao::EstadoCompartilhado,
    verificar_agora: Arc<std::sync::atomic::AtomicBool>,
    recado_atualizacao: Option<String>,
    /// Nonce IPC da sessão (0.9.1): gerado no Rust, injetado na
    /// página; comando sem ele é ignorado e registrado.
    nonce_ipc: String,
    ultimo_estado: Option<String>,
    ultimo_estatico: Option<String>,
    ultimos_instalados: Option<String>,
}

/// Liquid Glass de verdade no Windows 11 (0.8.0, mesma técnica da
/// Muse Calculadora): fundo acrílico do sistema atrás da janela
/// (desfoque do que está atrás) + barra de título escura + cantos
/// arredondados. Desligado em Configurações, o backdrop sai e a
/// página volta ao visual opaco da 0.7.0. Windows antigo que
/// recusar não quebra nada: a página mantém o vidro desenhado em
/// CSS sobre o fundo escuro.
#[cfg(windows)]
fn aplicar_liquid_glass(janela: &Window, ligado: bool) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let hwnd = janela.hwnd() as windows_sys::Win32::Foundation::HWND;
    let aplicar = |atributo: u32, valor: i32, nome: &str| {
        let resultado = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                atributo,
                &valor as *const i32 as *const std::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            )
        };
        core::log(&format!(
            "liquid glass: {nome} -> {}",
            if resultado == 0 {
                "aplicado".to_string()
            } else {
                format!("recusado pelo Windows (HRESULT {resultado:#x}), seguindo com o vidro em CSS")
            }
        ));
    };
    aplicar(20, 1, "barra de título escura"); // DWMWA_USE_IMMERSIVE_DARK_MODE
    // DWMWA_SYSTEMBACKDROP_TYPE: 3 = DWMSBT_TRANSIENTWINDOW
    // (acrílico), 1 = DWMSBT_NONE (sem backdrop, visual 0.7.0).
    aplicar(
        38,
        if ligado { 3 } else { 1 },
        if ligado { "fundo acrílico" } else { "fundo acrílico desligado" },
    );
    aplicar(33, 2, "cantos arredondados"); // DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND
}

/// Threads de longa duração (coleta, atualização, tuning).
#[cfg(windows)]
fn lancar_thread(nome: &str, trabalho: impl FnOnce() + Send + 'static) {
    let resultado = std::thread::Builder::new()
        .name(nome.to_string())
        .stack_size(16 * 1024 * 1024)
        .spawn(trabalho);
    if let Err(erro) = resultado {
        core::log(&format!("falha ao criar thread {nome}: {erro}"));
    }
}

/// Pool limitado para trabalhos curtos vindos do IPC (0.9.1):
/// 4 trabalhadores fixos e fila de 32, em vez de thread nova de
/// 16 MB por chamada da página. Fila cheia descarta com log —
/// a página não consegue esgotar threads/memória do processo.
#[cfg(windows)]
fn enfileirar_trabalho(nome: &'static str, trabalho: impl FnOnce() + Send + 'static) {
    type Trabalho = Box<dyn FnOnce() + Send>;
    static FILA: std::sync::OnceLock<
        std::sync::mpsc::SyncSender<(&'static str, Trabalho)>,
    > = std::sync::OnceLock::new();
    let fila = FILA.get_or_init(|| {
        let (enviar, receber) =
            std::sync::mpsc::sync_channel::<(&'static str, Trabalho)>(32);
        let receber = Arc::new(Mutex::new(receber));
        for numero in 0..4 {
            let receber = receber.clone();
            let resultado = std::thread::Builder::new()
                .name(format!("trabalho-{numero}"))
                .stack_size(16 * 1024 * 1024)
                .spawn(move || loop {
                    let item = {
                        let guarda = match receber.lock() {
                            Ok(guarda) => guarda,
                            Err(envenenado) => envenenado.into_inner(),
                        };
                        guarda.recv()
                    };
                    match item {
                        Ok((nome, trabalho)) => {
                            let _ = core::executar_protegido(nome, trabalho);
                        }
                        Err(_) => break,
                    }
                });
            if let Err(erro) = resultado {
                core::log(&format!(
                    "falha ao criar trabalhador do pool: {erro}"
                ));
            }
        }
        enviar
    });
    if fila.try_send((nome, Box::new(trabalho))).is_err() {
        core::log(&format!(
            "pool de trabalhos cheio; '{nome}' descartado (página              chamando rápido demais?)"
        ));
    }
}

/// Nonce de sessão do IPC: 16 bytes do gerador do sistema
/// (BCryptGenRandom), hex. Sem ele, nenhum comando da página é
/// aceito — script estranho que rode na WebView não tem o nonce.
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
    // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x2
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            0x2,
        )
    };
    if status != 0 {
        // Reserva improvável: mistura relógio/pid/endereço. Melhor
        // que nonce fixo, e o log diz que aconteceu.
        core::log(&format!(
            "BCryptGenRandom falhou (status {status:#x}); nonce de reserva"
        ));
        let semente = (core::agora_unix() as u128)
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

/// Comparação em tempo constante (nonce não vaza por timing).
#[cfg(windows)]
fn nonce_confere(esperado: &str, recebido: Option<&str>) -> bool {
    let Some(recebido) = recebido else {
        return false;
    };
    if esperado.len() != recebido.len() {
        return false;
    }
    esperado
        .bytes()
        .zip(recebido.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

/// Origem da página embutida: ver `core::pagina`. A 0.9.1
/// supôs `about:blank` e recusou a própria página, que o
/// WebView2 reporta como `data:text/html;...;base64,...`
/// (regressão corrigida na 0.9.2 aceitando só a URI exata da
/// página gerada nesta sessão).

/// Confirmação NATIVA (MessageBox do Windows) para comandos
/// críticos (0.9.1): confirmação só em JS não conta como barreira.
/// Devolve true só no "Sim".
#[cfg(windows)]
fn confirmar_nativo(janela: &Window, titulo: &str, texto: &str) -> bool {
    use tao::platform::windows::WindowExtWindows;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            janela: *mut std::ffi::c_void,
            texto: *const u16,
            titulo: *const u16,
            tipo: u32,
        ) -> i32;
    }
    let largo =
        |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    // MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 (Não é o padrão)
    let resposta = unsafe {
        MessageBoxW(
            janela.hwnd() as *mut std::ffi::c_void,
            largo(texto).as_ptr(),
            largo(titulo).as_ptr(),
            0x0000_0004 | 0x0000_0030 | 0x0000_0100,
        )
    };
    resposta == 6 // IDYES
}

/// Caminho absoluto do `explorer.exe` da pasta do Windows, via
/// `GetWindowsDirectoryW` (mesmo padrão de `coleta.rs`/
/// `tuning.rs` para DLLs da System32): nunca o nome solto
/// `explorer.exe`, que o Windows procuraria também na pasta do
/// programa/PATH — um `explorer.exe` plantado ao lado do
/// portátil não pode ser o executado. Sem diretório do Windows
/// legível, recusa (sem fallback para nome solto).
#[cfg(windows)]
fn explorer_exe() -> Result<std::path::PathBuf, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetWindowsDirectoryW(buffer: *mut u16, tamanho: u32) -> u32;
        fn GetLastError() -> u32;
    }
    let mut buffer = [0u16; 512];
    let tamanho =
        unsafe { GetWindowsDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) };
    if tamanho == 0 || tamanho as usize >= buffer.len() {
        return Err(format!(
            "não achei a pasta do Windows para abrir o Explorer (código {})",
            unsafe { GetLastError() }
        ));
    }
    let diretorio = String::from_utf16_lossy(&buffer[..tamanho as usize]);
    let caminho = std::path::PathBuf::from(diretorio).join("explorer.exe");
    if caminho.is_absolute() {
        Ok(caminho)
    } else {
        Err("caminho do Explorer não é absoluto; recusado".into())
    }
}

/// Id de fan vindo da página: texto curto, sem controles.
#[cfg(windows)]
fn id_fan_valido(id: &str) -> bool {
    !id.trim().is_empty()
        && id.chars().count() <= core::sensores::MAX_TEXTO
        && !id.chars().any(|c| c.is_control())
}

#[cfg(windows)]
impl App {
    fn chamar_pagina(&self, funcao: &str, json: &str) {
        let _ = self
            .pagina
            .evaluate_script(&format!("window.{funcao} && window.{funcao}({json})"));
    }

    fn aviso(&self, texto: String, erro: bool) {
        let json = json!({"texto": texto, "erro": erro}).to_string();
        self.chamar_pagina("__aviso", &json);
    }

    fn ajustar_tamanho(&self) {
        let tamanho = self.janela.inner_size();
        let _ = self.pagina.set_bounds(Rect {
            position: tao::dpi::PhysicalPosition::new(0, 0).into(),
            size: tao::dpi::PhysicalSize::new(tamanho.width, tamanho.height).into(),
        });
    }

    /// Muda a parte de fans da configuração e salva na hora
    /// (dados.json), como o resto das configurações.
    fn atualizar_config_fans(
        &self,
        mutacao: impl FnOnce(&mut core::FansConfig),
    ) {
        let resultado = {
            let mut comp = match self.compartilhado.lock() {
                Ok(comp) => comp,
                Err(envenenado) => envenenado.into_inner(),
            };
            mutacao(&mut comp.config.fans);
            comp.config = comp.config.clone().validada();
            comp.config.salvar_em(&core::caminho_config())
        };
        if let Err(erro) = resultado {
            core::log(&format!(
                "salvar configurações de fans falhou: {erro}"
            ));
            self.aviso(
                format!("Não consegui salvar os fans: {erro}"),
                true,
            );
        }
    }

    /// Muda a parte de tuning da configuração e salva na hora.
    fn atualizar_config_tuning(
        &self,
        mutacao: impl FnOnce(&mut core::tuning::TuningConfig),
    ) {
        let resultado = {
            let mut comp = match self.compartilhado.lock() {
                Ok(comp) => comp,
                Err(envenenado) => envenenado.into_inner(),
            };
            mutacao(&mut comp.config.tuning);
            comp.config = comp.config.clone().validada();
            comp.config.salvar_em(&core::caminho_config())
        };
        if let Err(erro) = resultado {
            core::log(&format!("salvar configurações de tuning falhou: {erro}"));
            self.aviso(format!("Não consegui salvar o tuning: {erro}"), true);
        }
    }

    fn config_tuning(&self) -> core::tuning::TuningConfig {
        self.compartilhado
            .lock()
            .map(|comp| comp.config.tuning.clone())
            .unwrap_or_default()
    }

    /// Manda estado + config do tuning para a página (thread,
    /// porque NVAPI/NVML podem demorar um pouco).
    fn enviar_estado_tuning(&self, resultado: Option<core::tuning::ResultadoAplicar>) {
        let tuning = self.tuning.clone();
        let config = self.config_tuning();
        let proxy = self.proxy.clone();
        enfileirar_trabalho("tuning-estado", move || {
            let estado = tuning.estado();
            let json = json!({
                "tipo": "estado",
                "estado": estado,
                "config": config,
                "resultado": resultado,
            })
            .to_string();
            let _ = proxy.send_event(Evento::Tuning(json));
        });
    }

    /// Tuning: confirmação nativa na primeira aplicação (o aceite
    /// fica salvo; depois aplicar é direto, sem quebrar o uso).
    /// Validação completa do perfil é no Rust (validado + faixas
    /// da placa no gerenciador), nunca só na página.
    fn confirmar_tuning_se_preciso(&self) -> bool {
        if self.config_tuning().aviso_aceito {
            return true;
        }
        confirmar_nativo(
            &self.janela,
            "Lastro Rust — tuning de GPU",
            "Tuning de GPU mexe nos clocks da placa.\n\nCurva/offset              agressivo pode travar o driver ou o jogo (tela preta,              reinício do driver). Não danifica a placa dentro das              faixas que ela expõe, mas teste em jogo e use Reset para              voltar ao padrão.\n\nFechar o programa restaura o              padrão por padrão.\n\nContinuar?",
        )
    }

    fn tratar_pagina(&mut self, mensagem: &str) {
        let pedido: Value = match serde_json::from_str(mensagem) {
            Ok(valor) => valor,
            Err(erro) => {
                core::log(&format!("mensagem inválida da página: {erro}"));
                return;
            }
        };
        // Barreira B4: sem o nonce da sessão, nenhum comando roda
        // (script estranho na WebView não conhece o nonce).
        if !nonce_confere(&self.nonce_ipc, pedido["nonce"].as_str()) {
            core::log(&format!(
                "IPC recusado: nonce ausente ou errado (cmd={:?})",
                pedido["cmd"].as_str().unwrap_or("?")
            ));
            return;
        }
        let comando = pedido["cmd"].as_str().unwrap_or("");
        match comando {
            "pronto" => {
                if let Some(estado) = self.ultimo_estado.clone() {
                    self.chamar_pagina("__estado", &estado);
                }
                if let Some(estatico) = self.ultimo_estatico.clone() {
                    self.chamar_pagina("__estatico", &estatico);
                }
                if let Some(instalados) = self.ultimos_instalados.clone() {
                    self.chamar_pagina("__instalados", &instalados);
                }
                if let Some(recado) = self.recado_atualizacao.take() {
                    let erro = recado.contains("não deu certo");
                    self.aviso(recado, erro);
                }
            }
            "salvar-config" => {
                let (overlay_atual, fans_atual, automatica_atual, tuning_atual, vidro_atual, notebook_atual) =
                    self.compartilhado
                        .lock()
                        .map(|comp| {
                            (
                                comp.config.overlay.clone(),
                                comp.config.fans.clone(),
                                comp.config.atualizacao_automatica,
                                comp.config.tuning.clone(),
                                comp.config.vidro_liquid,
                                comp.config.notebook_fan.clone(),
                            )
                        })
                        .unwrap_or_default();
                let nova = core::Config {
                    preco_kwh: pedido["preco_kwh"].as_f64().unwrap_or(f64::NAN),
                    alerta_gpu_c: pedido["alerta_gpu_c"].as_f64().unwrap_or(f64::NAN),
                    alerta_cpu_c: pedido["alerta_cpu_c"].as_f64().unwrap_or(f64::NAN),
                    alerta_disco_pct: pedido["alerta_disco_pct"]
                        .as_f64()
                        .unwrap_or(f64::NAN),
                    overlay: overlay_atual,
                    fans: fans_atual,
                    atualizacao_automatica: pedido["atualizacao_automatica"]
                        .as_bool()
                        .unwrap_or(automatica_atual),
                    tuning: tuning_atual,
                    vidro_liquid: pedido["vidro_liquid"]
                        .as_bool()
                        .unwrap_or(vidro_atual),
                    notebook_fan: notebook_atual,
                }
                .validada();
                let vidro_mudou = nova.vidro_liquid != vidro_atual;
                let vidro_novo = nova.vidro_liquid;
                match nova.salvar_em(&core::caminho_config()) {
                    Ok(()) => {
                        core::log(&format!(
                            "configurações salvas (kWh R$ {}, GPU {} °C, disco {}%)",
                            nova.preco_kwh, nova.alerta_gpu_c, nova.alerta_disco_pct
                        ));
                        if let Ok(mut comp) = self.compartilhado.lock() {
                            comp.config = nova;
                        }
                        if vidro_mudou {
                            // Backdrop do DWM troca na hora; o CSS
                            // acompanha pelo estado (classe no body).
                            aplicar_liquid_glass(&self.janela, vidro_novo);
                        }
                        self.aviso("Configurações salvas.".into(), false);
                    }
                    Err(erro) => {
                        core::log(&format!("salvar configurações falhou: {erro}"));
                        self.aviso(format!("Não consegui salvar: {erro}"), true);
                    }
                }
            }
            "iniciar-windows" => {
                let Some(ligado) = pedido["ligado"].as_bool() else {
                    self.aviso("Pedido inválido (iniciar com o Windows).".into(), true);
                    return;
                };
                if ligado
                    && !confirmar_nativo(
                        &self.janela,
                        "Lastro Rust — iniciar com o Windows",
                        "Abrir o Lastro Rust automaticamente toda vez que                          você entrar no Windows?\n\nIsso grava uma entrada                          em HKCU\\...\\Run (só do seu usuário, sem admin).                          Dá para desligar aqui depois.",
                    )
                {
                    core::log("iniciar com o Windows: cancelado na confirmação nativa");
                    return;
                }
                match coleta::definir_iniciar_windows(ligado) {
                    Ok(()) => {
                        core::log(&format!("iniciar com o Windows: {ligado}"));
                        self.aviso(
                            if ligado {
                                "Pronto: o Lastro Rust abre junto com o Windows."
                            } else {
                                "Pronto: não abre mais junto com o Windows."
                            }
                            .into(),
                            false,
                        );
                    }
                    Err(erro) => {
                        core::log(&format!("iniciar com o Windows falhou: {erro}"));
                        self.aviso(erro, true);
                    }
                }
            }
            "apagar-historico" => {
                if !confirmar_nativo(
                    &self.janela,
                    "Lastro Rust — apagar histórico",
                    "Apagar todo o histórico gravado? As configurações                      ficam. Isso não tem volta.",
                ) {
                    core::log("apagar histórico: cancelado na confirmação nativa");
                    return;
                }
                // Sob o MESMO lock da coleta (0.9.1): a amostra de
                // 5 s não ressuscita o histórico nem disputa o
                // temporário (que agora também é único).
                let resultado = {
                    let mut comp = match self.compartilhado.lock() {
                        Ok(comp) => comp,
                        Err(envenenado) => envenenado.into_inner(),
                    };
                    let resultado =
                        core::regravar_historico(&core::caminho_historico(), &[]);
                    if resultado.is_ok() {
                        comp.historico.clear();
                        comp.historico_kwh = 0.0;
                    }
                    resultado
                };
                match resultado {
                    Ok(()) => {
                        core::log("histórico apagado a pedido dele");
                        self.aviso("Histórico apagado. As configurações ficaram.".into(), false);
                    }
                    Err(erro) => self.aviso(format!("Não consegui apagar: {erro}"), true),
                }
            }
            "exportar-csv" => {
                let compartilhado = self.compartilhado.clone();
                let proxy = self.proxy.clone();
                enfileirar_trabalho("exportar-csv", move || {
                    let amostras = compartilhado
                        .lock()
                        .map(|comp| comp.historico.clone())
                        .unwrap_or_default();
                    let downloads = std::env::var("USERPROFILE")
                        .map(|p| std::path::PathBuf::from(p).join("Downloads"))
                        .unwrap_or_else(|_| core::pasta_dados());
                    let nome = format!(
                        "lastro-rust-historico-{}.csv",
                        core::carimbo_arquivo(core::agora_unix())
                    );
                    let caminho = downloads.join(&nome);
                    let csv = core::csv_historico(&amostras);
                    // BOM para o Excel abrir os acentos certos.
                    let conteudo = format!("\u{feff}{csv}");
                    // Sem sobrescrever exportação do mesmo minuto.
                    let gravado =
                        core::escrever_sem_sobrescrever(&caminho, &conteudo);
                    let (texto, erro) = match gravado {
                        Ok(caminho) => {
                            core::log(&format!(
                                "CSV exportado: {} ({} amostras)",
                                caminho.display(),
                                amostras.len()
                            ));
                            (
                                format!(
                                    "CSV exportado com {} amostras:\n{}",
                                    amostras.len(),
                                    caminho.display()
                                ),
                                false,
                            )
                        }
                        Err(e) => (format!("Não consegui exportar o CSV: {e}"), true),
                    };
                    let _ = proxy.send_event(Evento::Aviso { texto, erro });
                });
            }
            "historico" => {
                let periodo = pedido["periodo"].as_u64().unwrap_or(86400).clamp(60, 604800);
                let compartilhado = self.compartilhado.clone();
                let proxy = self.proxy.clone();
                enfileirar_trabalho("historico", move || {
                    let agora = core::agora_unix();
                    let inicio = agora.saturating_sub(periodo);
                    let (amostras, preco) = compartilhado
                        .lock()
                        .map(|comp| (comp.historico.clone(), comp.config.preco_kwh))
                        .unwrap_or_default();
                    let do_periodo: Vec<core::Amostra> = amostras
                        .iter()
                        .filter(|a| a.t >= inicio && a.t <= agora)
                        .cloned()
                        .collect();
                    let pontos = core::agregar(&do_periodo, inicio, agora, 160);
                    let pegar = |f: &dyn Fn(&core::Amostra) -> Option<f64>| {
                        let valores: Vec<Option<f64>> =
                            do_periodo.iter().map(|a| f(a)).collect();
                        core::estatisticas(&valores)
                            .map(|(min, media, max)| json!([min, media, max]))
                            .unwrap_or(Value::Null)
                    };
                    let kwh = core::integrar_kwh_amostras(&do_periodo);
                    let resposta = json!({
                        "amostras": do_periodo.len(),
                        "pontos": pontos,
                        "kwh": kwh,
                        "custo": core::custo_reais(kwh, preco),
                        "stats": {
                            "cpu": pegar(&|a| a.cpu),
                            "cpu_temp": pegar(&|a| a.cpu_temp),
                            "ram": pegar(&|a| a.ram),
                            "gpu_temp": pegar(&|a| a.gpu_temp),
                            "gpu_w": pegar(&|a| a.gpu_w),
                            "rede_down": pegar(&|a| a.rede_down),
                            "rede_up": pegar(&|a| a.rede_up),
                        },
                    });
                    let _ = proxy.send_event(Evento::Historico(resposta.to_string()));
                });
            }
            "atualizar-instalados" => {
                let proxy = self.proxy.clone();
                enfileirar_trabalho("instalados", move || {
                    let lista = coleta::instalados();
                    core::log(&format!("programas instalados relidos: {}", lista.len()));
                    if let Ok(json) = serde_json::to_string(&lista) {
                        let _ = proxy.send_event(Evento::Instalados(json));
                    }
                });
            }
            "abrir-pasta-dados" => {
                let pasta = core::pasta_dados();
                let _ = std::fs::create_dir_all(&pasta);
                // Explorer só pelo caminho absoluto da pasta do
                // Windows (ver `explorer_exe`), nunca nome solto.
                let resultado = explorer_exe().and_then(|explorer| {
                    std::process::Command::new(explorer)
                        .arg(&pasta)
                        .spawn()
                        .map_err(|erro| erro.to_string())
                });
                if let Err(erro) = resultado {
                    self.aviso(format!("Não consegui abrir a pasta: {erro}"), true);
                }
            }
            "ativar-sensores" => {
                core::log("clique: ativar sensores completos");
                self.gerenciador_sensores.ativar();
            }
            "desativar-sensores" => {
                core::log("clique: desativar sensores completos");
                self.gerenciador_sensores.desativar();
            }
            "zerar-estatisticas-sensores" => {
                self.gerenciador_sensores.zerar_estatisticas();
            }
            "fan-aplicar" => {
                let id = pedido["id"].as_str().unwrap_or("").to_string();
                if !id_fan_valido(&id) {
                    self.aviso("Fan inválido — nada foi comandado.".into(), true);
                    return;
                }
                let percentual = pedido["percentual"].as_f64().unwrap_or(f64::NAN);
                let permitir = pedido["permitir_abaixo_do_piso"]
                    .as_bool()
                    .unwrap_or(false);
                match core::sensores::validar_percentual_fan(percentual, permitir) {
                    Ok(percentual) => {
                        // Abaixo do piso de 20%: confirmação nativa,
                        // não só a caixinha da página.
                        if percentual < 20.0
                            && !confirmar_nativo(
                                &self.janela,
                                "Lastro Rust — fan abaixo do piso",
                                &format!(
                                    "Comandar este fan em {percentual:.0}%,                                      abaixo do piso de segurança de 20%?\n\n                                     O failsafe de 95 °C continua valendo,                                      mas resfriamento baixo demais pode                                      esquentar a peça."
                                ),
                            )
                        {
                            core::log("fan abaixo do piso: cancelado na confirmação nativa");
                            return;
                        }
                        core::log(&format!(
                            "clique: fan {id} em {percentual:.0}% (manual)"
                        ));
                        self.gerenciador_sensores.fan(
                            id.clone(),
                            percentual,
                            permitir,
                        );
                        // Lembra o escolhido (guardar não é aplicar
                        // sozinho depois: reaplicar é clique ou a
                        // opção desligada por padrão).
                        self.atualizar_config_fans(|fans| {
                            fans.salvos.insert(id, percentual);
                            fans.permitir_abaixo_do_piso = permitir;
                        });
                    }
                    Err(erro) => self.aviso(erro, true),
                }
            }
            "fan-auto" => {
                let id = pedido["id"].as_str().unwrap_or("").to_string();
                if !id_fan_valido(&id) {
                    self.aviso("Fan inválido — nada foi comandado.".into(), true);
                    return;
                }
                core::log(&format!("clique: fan {id} de volta ao automático"));
                self.gerenciador_sensores.fan_auto(id.clone());
                self.atualizar_config_fans(|fans| {
                    fans.salvos.remove(&id);
                });
            }
            "fan-auto-todos" => {
                core::log("clique: todos os fans de volta ao automático");
                self.gerenciador_sensores.fan_auto_todos();
                self.atualizar_config_fans(|fans| {
                    fans.salvos.clear();
                });
            }
            "cpu-ler" => {
                self.gerenciador_sensores.cpu_ler();
            }
            "cpu-reset" => {
                core::log("clique: tuning cpu reset");
                self.gerenciador_sensores.cpu_reset();
            }
            "cpu-aplicar" => {
                let pedido = core::tuning_cpu::PedidoCpu {
                    core_mv: pedido["core_mv"].as_i64().unwrap_or(999) as i32,
                    cache_mv: pedido["cache_mv"].as_i64().unwrap_or(999) as i32,
                    igpu_mv: pedido["igpu_mv"].as_i64().unwrap_or(999) as i32,
                    pl1_w: pedido["pl1_w"].as_f64().unwrap_or(f64::NAN),
                    pl2_w: pedido["pl2_w"].as_f64().unwrap_or(f64::NAN),
                };
                match core::tuning_cpu::validar_pedido(pedido) {
                    Ok(pedido) => {
                        if !confirmar_nativo(
                            &self.janela,
                            "Lastro Rust — Tuning CPU",
                            &format!(
                                "Aplicar undervolt Core {} mV, Cache {} mV,                                  iGPU {} mV e PL1 {:.0} W / PL2 {:.0} W?\n\n                                 Undervolt demais pode travar ou                                  reiniciar o PC (sem dano permanente:                                  reiniciou, voltou). Comece com -50 mV                                  e desça aos poucos. Fechar o programa                                  restaura os valores originais.",
                                pedido.core_mv, pedido.cache_mv,
                                pedido.igpu_mv, pedido.pl1_w, pedido.pl2_w
                            ),
                        ) {
                            core::log("tuning cpu: cancelado na confirmação nativa");
                            return;
                        }
                        core::log(&format!(
                            "clique: tuning cpu core {} cache {} igpu {}                              pl1 {:.1} pl2 {:.1}",
                            pedido.core_mv, pedido.cache_mv,
                            pedido.igpu_mv, pedido.pl1_w, pedido.pl2_w
                        ));
                        self.gerenciador_sensores.cpu_aplicar(pedido);
                    }
                    Err(erro) => self.aviso(erro, true),
                }
            }
            "cpu-amd-aplicar" => {
                let mut nucleos = [999i32; core::tuning_cpu::CO_SLOTS];
                if let Some(lista) = pedido["co_nucleos"].as_array() {
                    for (i, v) in lista.iter().enumerate() {
                        if i < nucleos.len() {
                            nucleos[i] =
                                v.as_i64().unwrap_or(999) as i32;
                        }
                    }
                }
                let pedido_amd = core::tuning_cpu::PedidoAmd {
                    co_todos_modo: pedido["co_todos_modo"]
                        .as_bool()
                        .unwrap_or(true),
                    co_todos: pedido["co_todos"]
                        .as_i64()
                        .unwrap_or(999) as i32,
                    co_nucleos: nucleos,
                    boost_delta_mhz: pedido["boost_delta_mhz"]
                        .as_i64()
                        .unwrap_or(999) as i32,
                };
                match core::tuning_cpu::validar_pedido_amd(pedido_amd) {
                    Ok(pedido_amd) => {
                        let resumo = if pedido_amd.co_todos_modo {
                            format!(
                                "Curve Optimizer {} em todos os núcleos",
                                pedido_amd.co_todos
                            )
                        } else {
                            format!(
                                "Curve Optimizer por núcleo {:?}",
                                pedido_amd.co_nucleos
                            )
                        };
                        if !confirmar_nativo(
                            &self.janela,
                            "Lastro Rust — Tuning CPU AMD",
                            &format!(
                                "Aplicar {resumo} e boost override \
                                 {:+} MHz?\n\nCurve Optimizer negativo \
                                 demais pode travar ou reiniciar o PC \
                                 (sem dano permanente: reiniciou, \
                                 voltou). Comece com -10 ou -20 e \
                                 desça aos poucos. Fechar o programa \
                                 restaura os valores originais.",
                                pedido_amd.boost_delta_mhz
                            ),
                        ) {
                            core::log(
                                "tuning cpu amd: cancelado na \
                                 confirmação nativa",
                            );
                            return;
                        }
                        core::log(&format!(
                            "clique: tuning cpu amd {resumo} boost {:+}",
                            pedido_amd.boost_delta_mhz
                        ));
                        self.gerenciador_sensores
                            .cpu_amd_aplicar(pedido_amd);
                    }
                    Err(erro) => self.aviso(erro, true),
                }
            }
            "fan-reaplicar-salvos" => {
                let permitir = pedido["permitir_abaixo_do_piso"]
                    .as_bool()
                    .unwrap_or(false);
                let salvos = self
                    .compartilhado
                    .lock()
                    .map(|comp| comp.config.fans.salvos.clone())
                    .unwrap_or_default();
                if permitir
                    && salvos.values().any(|pct| *pct < 20.0)
                    && !confirmar_nativo(
                        &self.janela,
                        "Lastro Rust — fans abaixo do piso",
                        "Reaplicar os fans salvos incluindo os abaixo do                          piso de segurança de 20%? O failsafe de 95 °C                          continua valendo.",
                    )
                {
                    core::log("reaplicar fans abaixo do piso: cancelado na confirmação nativa");
                    return;
                }
                if salvos.is_empty() {
                    self.aviso(
                        "Nenhum percentual de fan salvo ainda. Aplique                          um fan na página Fans e ele fica lembrado aqui."
                            .into(),
                        false,
                    );
                } else {
                    let mut aplicados = 0usize;
                    let mut pulados = 0usize;
                    for (id, percentual) in &salvos {
                        match core::sensores::validar_percentual_fan(
                            *percentual,
                            permitir,
                        ) {
                            Ok(percentual) => {
                                self.gerenciador_sensores.fan(
                                    id.clone(),
                                    percentual,
                                    permitir,
                                );
                                aplicados += 1;
                            }
                            Err(_) => pulados += 1,
                        }
                    }
                    core::log(&format!(
                        "clique: reaplicar fans salvos ({aplicados} \
                         aplicados, {pulados} pulados pelo piso)"
                    ));
                    self.atualizar_config_fans(|fans| {
                        fans.permitir_abaixo_do_piso = permitir;
                    });
                    if pulados > 0 {
                        self.aviso(
                            format!(
                                "{aplicados} fan(s) reaplicado(s); \
                                 {pulados} abaixo de 20% pulado(s) — \
                                 marque \"permitir abaixo de 20%\" \
                                 para reaplicar esses também."
                            ),
                            true,
                        );
                    }
                }
            }
            "fan-config" => {
                let reaplicar = pedido["reaplicar_ao_ativar"]
                    .as_bool()
                    .unwrap_or(false);
                let permitir = pedido["permitir_abaixo_do_piso"]
                    .as_bool()
                    .unwrap_or(false);
                core::log(&format!(
                    "fans: reaplicar ao ativar={reaplicar}, permitir \
                     abaixo do piso={permitir}"
                ));
                self.atualizar_config_fans(|fans| {
                    fans.reaplicar_ao_ativar = reaplicar;
                    fans.permitir_abaixo_do_piso = permitir;
                });
            }
            "notebook-fan-salvar" => {
                // Perfil NBFC salvo (curva/manual/modo). Guardar nao
                // e aplicar: nenhuma escrita em EC nesta versao.
                match serde_json::from_value::<core::notebook_fan::NotebookFanConfig>(
                    pedido["notebook_fan"].clone(),
                ) {
                    Ok(novo) => {
                        let novo = novo.validada();
                        core::log(&format!(
                            "fan notebook: perfil salvo (modo={}, manual={:.0}%, {} pontos)",
                            novo.modo,
                            novo.percentual_manual,
                            novo.curva.len()
                        ));
                        if let Ok(mut comp) = self.compartilhado.lock() {
                            comp.config.notebook_fan = novo;
                            comp.config = comp.config.clone().validada();
                            if let Err(erro) =
                                comp.config.salvar_em(&core::caminho_config())
                            {
                                core::log(&format!(
                                    "salvar perfil fan notebook falhou: {erro}"
                                ));
                            }
                        }
                        self.aviso(
                            "Perfil do fan do notebook salvo. Nada foi                              comandado no hardware: sem config verificada                              para este modelo, o modo e somente leitura."
                                .into(),
                            false,
                        );
                    }
                    Err(erro) => {
                        core::log(&format!("perfil fan notebook invalido: {erro}"));
                        self.aviso("Perfil invalido — nada foi salvo.".into(), true);
                    }
                }
            }
            "notebook-fan-descoberta" => {
                // Descoberta somente leitura: relatorio com modelo e
                // sensores de fan/temperatura ja lidos, para mapear
                // o modelo juntos. Nenhuma escrita em EC/SMM.
                core::log("clique: descoberta fan notebook (somente leitura)");
                let estatico = coleta::estatico();
                let veredito = core::notebook_fan::veredito(
                    estatico.sistema_fabricante.as_deref(),
                    estatico.sistema_modelo.as_deref(),
                );
                let downloads = std::env::var("USERPROFILE")
                    .map(|p| std::path::PathBuf::from(p).join("Downloads"))
                    .unwrap_or_else(|_| core::pasta_dados());
                let caminho = downloads.join(format!(
                    "lastro-rust-fan-notebook-descoberta-{}.txt",
                    core::carimbo_arquivo(core::agora_unix())
                ));
                // Sensores de fan/temperatura ja lidos (B9: o
                // relatorio inclui o prometido; sem sensores
                // ativos, diz isso em vez de omitir).
                let sensores_txt = {
                    let estado = self.gerenciador_sensores.estado.lock()
                        .map(|comp| comp.quadro.clone()).unwrap_or(None);
                    match estado {
                        Some(quadro) => {
                            let mut linhas = String::new();
                            for hw in &quadro.hardware {
                                for s in &hw.sensores {
                                    if s.tipo == "Fan" || s.tipo == "Temperature" || s.tipo == "Control" {
                                        linhas.push_str(&format!(
                                            "- {} | {} | {} | {}\n", hw.nome, s.tipo, s.nome,
                                            s.valor.map(|v| format!("{v:.1}")).unwrap_or_else(|| "sem leitura".into())));
                                    }
                                }
                            }
                            for c in &quadro.controles {
                                linhas.push_str(&format!(
                                    "- controle exposto: {} ({}) modo={} percentual={:?} rpm={:?}\n",
                                    c.nome, c.hardware, c.modo, c.percentual, c.rpm));
                            }
                            if linhas.is_empty() { "nenhum sensor de fan/temperatura no quadro atual\n".into() } else { linhas }
                        }
                        None => "sensores completos nao ativos no momento do relatorio (ative e gere de novo para incluir fan/temperatura)\n".into(),
                    }
                };
                let texto = format!(
                    "Lastro Rust {} - descoberta de fan de notebook (somente leitura)\n\
                     Fabricante: {}\nModelo: {}\nPlaca-mae: {}\nBIOS: {}\n\
                     CPU: {}\nVeredito: {:?} (escrita em EC: nao habilitada)\n\
                     Sensores de fan/temperatura lidos:\n{}\
                     Nenhum registrador foi escrito. Envie este arquivo para mapearmos o modelo.\n",
                    core::VERSAO,
                    estatico.sistema_fabricante.as_deref().unwrap_or("sem leitura"),
                    estatico.sistema_modelo.as_deref().unwrap_or("sem leitura"),
                    estatico.placa_mae.as_deref().unwrap_or("sem leitura"),
                    estatico.bios.as_deref().unwrap_or("sem leitura"),
                    estatico.cpu_nome.as_deref().unwrap_or("sem leitura"),
                    veredito,
                    sensores_txt,
                );
                match core::escrever_sem_sobrescrever(&caminho, &texto) {
                    Ok(caminho) => self.aviso(
                        format!(
                            "Relatorio de descoberta salvo em {}. Me manda esse arquivo.",
                            caminho.display()
                        ),
                        false,
                    ),
                    Err(erro) => self.aviso(
                        format!("Nao consegui salvar o relatorio: {erro}"),
                        true,
                    ),
                }
            }
            "instalar-pawnio" => {
                if !confirmar_nativo(
                    &self.janela,
                    "Lastro Rust — instalar PawnIO",
                    "Instalar o driver PawnIO oficial e assinado?\n\nEle                      já vem embutido no Lastro Rust (hash e assinatura                      conferidos antes de abrir) e a janela oficial dele                      vai aparecer para você confirmar. É o driver que                      programas como FanControl e Libre Hardware Monitor                      usam para ler sensores.",
                ) {
                    core::log("instalar PawnIO: cancelado na confirmação nativa");
                    return;
                }
                core::log("clique: instalar PawnIO oficial");
                self.gerenciador_sensores.instalar_pawnio();
            }
            "ativar-overlay" => {
                core::log("clique: ativar overlay");
                self.gerenciador_sensores.definir_overlay(true);
            }
            "desativar-overlay" => {
                core::log("clique: desativar overlay");
                self.gerenciador_sensores.definir_overlay(false);
            }
            "salvar-overlay" => {
                let overlay: core::overlay::ConfigOverlay =
                    match serde_json::from_value::<core::overlay::ConfigOverlay>(
                        pedido["overlay"].clone(),
                    ) {
                        Ok(config) => config.validada(),
                        Err(erro) => {
                            core::log(&format!(
                                "configuração de overlay inválida recusada: {erro}"
                            ));
                            self.aviso(
                                "Configuração do overlay inválida — nada foi salvo."
                                    .into(),
                                true,
                            );
                            return;
                        }
                    };
                let resultado = {
                    let mut comp = match self.compartilhado.lock() {
                        Ok(comp) => comp,
                        Err(envenenado) => envenenado.into_inner(),
                    };
                    comp.config.overlay = overlay.clone();
                    comp.config.salvar_em(&core::caminho_config())
                };
                match resultado {
                    Ok(()) => {
                        core::log(&format!(
                            "overlay: configurações salvas (modelo {}, canto {},                              tamanho {}, opacidade {}, atalho {},                              captura {}, só jogo {})",
                            overlay.modelo,
                            overlay.canto,
                            overlay.tamanho,
                            overlay.opacidade,
                            overlay.atalho,
                            overlay.atalho_captura,
                            overlay.so_jogo
                        ));
                        if let Ok(mut atual) =
                            self.overlay_janela.config.lock()
                        {
                            *atual = overlay.clone();
                        }
                        self.gerenciador_sensores.config_overlay(overlay);
                    }
                    Err(erro) => {
                        core::log(&format!(
                            "salvar configurações do overlay falhou: {erro}"
                        ));
                        self.aviso(
                            format!("Não consegui salvar o overlay: {erro}"),
                            true,
                        );
                    }
                }
            }
            "iniciar-captura" => {
                core::log("clique: iniciar captura de quadros");
                self.gerenciador_sensores.iniciar_captura();
            }
            "parar-captura" => {
                core::log("clique: parar captura de quadros");
                self.gerenciador_sensores.parar_captura();
            }
            "exportar-captura-csv" => {
                let captura = self
                    .gerenciador_sensores
                    .estado
                    .lock()
                    .ok()
                    .and_then(|comp| comp.captura.clone());
                match captura {
                    Some(captura) if !captura.quadros.is_empty() => {
                        let proxy = self.proxy.clone();
                        enfileirar_trabalho("exportar-captura", move || {
                            let downloads = std::env::var("USERPROFILE")
                                .map(|p| {
                                    std::path::PathBuf::from(p)
                                        .join("Downloads")
                                })
                                .unwrap_or_else(|_| core::pasta_dados());
                            let nome = format!(
                                "lastro-rust-captura-{}.csv",
                                core::carimbo_arquivo(core::agora_unix())
                            );
                            let caminho = downloads.join(&nome);
                            let conteudo =
                                format!("\u{feff}{}", captura.csv());
                            let gravado = core::escrever_sem_sobrescrever(
                                &caminho, &conteudo,
                            );
                            let (texto, erro) = match gravado {
                                    Ok(caminho) => {
                                        core::log(&format!(
                                            "CSV da captura exportado: {}                                              ({} quadros)",
                                            caminho.display(),
                                            captura.quadros.len()
                                        ));
                                        (
                                            format!(
                                                "CSV da captura exportado \
                                                 com {} quadros:\n{}",
                                                captura.quadros.len(),
                                                caminho.display()
                                            ),
                                            false,
                                        )
                                    }
                                    Err(e) => (
                                        format!(
                                            "Não consegui exportar a \
                                             captura: {e}"
                                        ),
                                        true,
                                    ),
                                };
                            let _ = proxy
                                .send_event(Evento::Aviso { texto, erro });
                        });
                    }
                    _ => {
                        self.aviso(
                            "Ainda não há captura para exportar. Inicie                              uma captura com o jogo em primeiro plano,                              pare e depois exporte."
                                .into(),
                            true,
                        );
                    }
                }
            }
            "verificar-atualizacao" => {
                core::log("clique: verificar atualização agora");
                self.verificar_agora
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            "adiar-atualizacao" => {
                core::log("clique: adiar atualização pronta (banner escondido)");
                if let Ok(mut comp) = self.atualizacao.lock() {
                    comp.adiada = true;
                }
            }
            "aplicar-atualizacao" => {
                if !confirmar_nativo(
                    &self.janela,
                    "Lastro Rust — atualizar",
                    "Reiniciar agora para aplicar a atualização já                      baixada e conferida? Fans voltam ao automático e                      o tuning é restaurado antes de trocar a versão.",
                ) {
                    core::log("aplicar atualização: cancelado na confirmação nativa");
                    return;
                }
                core::log("clique: reiniciar para atualizar");
                let estado = self.atualizacao.clone();
                let gerenciador = self.gerenciador_sensores.clone();
                let tuning = self.tuning.clone();
                let proxy = self.proxy.clone();
                enfileirar_trabalho("aplicar-atualizacao", move || {
                    // Fans ao automático + componente encerrado
                    // ANTES de trocar o exe (fechamento limpo da
                    // 0.4.0); nunca fechar forçado.
                    gerenciador.encerrar();
                    tuning.restaurar_ao_fechar();
                    match core::atualizacao::aplicar(&estado) {
                        Ok(mensagem) => {
                            core::log(&format!("atualização: {mensagem}"));
                            let _ = proxy.send_event(Evento::Aviso {
                                texto: mensagem,
                                erro: false,
                            });
                            let _ = proxy
                                .send_event(Evento::FecharParaAtualizar);
                        }
                        Err(erro) => {
                            core::log(&format!(
                                "atualização: aplicar falhou: {erro}"
                            ));
                            let _ = proxy.send_event(Evento::Aviso {
                                texto: format!(
                                    "Não consegui atualizar: {erro}"
                                ),
                                erro: true,
                            });
                        }
                    }
                });
            }
            "tuning-estado" => {
                self.enviar_estado_tuning(None);
            }
            "tuning-pagina" => {
                let ativa = pedido["ativa"].as_bool().unwrap_or(false);
                self.tuning_pagina_ativa
                    .store(ativa, std::sync::atomic::Ordering::Relaxed);
                if ativa {
                    self.enviar_estado_tuning(None);
                }
            }
            "tuning-aplicar" => {
                match serde_json::from_value::<core::tuning::PerfilTuning>(
                    pedido["perfil"].clone(),
                ) {
                    Ok(perfil) => {
                        if !self.confirmar_tuning_se_preciso() {
                            core::log("tuning: cancelado na confirmação nativa");
                            return;
                        }
                        let perfil = perfil.validado();
                        self.atualizar_config_tuning(|t| t.aviso_aceito = true);
                        let tuning = self.tuning.clone();
                        let config = self.config_tuning();
                        let proxy = self.proxy.clone();
                        enfileirar_trabalho("tuning-aplicar", move || {
                            let resultado = tuning.aplicar(&perfil);
                            let json = json!({
                                "tipo": "estado",
                                "estado": tuning.estado(),
                                "config": config,
                                "resultado": resultado,
                            })
                            .to_string();
                            let _ = proxy.send_event(Evento::Tuning(json));
                        });
                    }
                    Err(erro) => self.aviso(
                        format!("Perfil de tuning inválido: {erro}"),
                        true,
                    ),
                }
            }
            "tuning-reset" => {
                let tuning = self.tuning.clone();
                let config = self.config_tuning();
                let proxy = self.proxy.clone();
                enfileirar_trabalho("tuning-reset", move || {
                    let resultado = tuning.reset();
                    let json = json!({
                        "tipo": "estado",
                        "estado": tuning.estado(),
                        "config": config,
                        "resultado": resultado,
                    })
                    .to_string();
                    let _ = proxy.send_event(Evento::Tuning(json));
                });
            }
            "tuning-clock" => {
                // Lock real de clock NVML (0.9.8): travar no
                // ponto / destravar, pelo helper elevado.
                let acao = pedido["acao"].as_str().unwrap_or("").to_string();
                let mhz = pedido["mhz"].as_i64().unwrap_or(0) as i32;
                if acao == "travar" && !self.confirmar_tuning_se_preciso() {
                    core::log("tuning (lock de clock): cancelado na confirmação nativa");
                    return;
                }
                if acao == "travar" {
                    self.atualizar_config_tuning(|t| t.aviso_aceito = true);
                }
                let tuning = self.tuning.clone();
                let config = self.config_tuning();
                let proxy = self.proxy.clone();
                enfileirar_trabalho("tuning-clock", move || {
                    let resultado = if acao == "travar" {
                        tuning.travar_clock(mhz)
                    } else {
                        tuning.destravar_clock()
                    };
                    let json = json!({
                        "tipo": "estado",
                        "estado": tuning.estado(),
                        "config": config,
                        "resultado": resultado,
                    })
                    .to_string();
                    let _ = proxy.send_event(Evento::Tuning(json));
                });
            }
            "tuning-perfil" => {
                let acao = pedido["acao"].as_str().unwrap_or("").to_string();
                let indice = pedido["indice"].as_u64().unwrap_or(99) as usize;
                if indice >= 5 {
                    self.aviso("Perfil de tuning inválido.".into(), true);
                } else if acao == "salvar" {
                    match serde_json::from_value::<core::tuning::PerfilTuning>(
                        pedido["perfil"].clone(),
                    ) {
                        Ok(perfil) => {
                            self.atualizar_config_tuning(|t| {
                                t.perfis[indice] = Some(perfil.validado());
                            });
                            self.aviso(
                                format!("Perfil {} salvo.", indice + 1),
                                false,
                            );
                            self.enviar_estado_tuning(None);
                        }
                        Err(erro) => self.aviso(
                            format!("Perfil de tuning inválido: {erro}"),
                            true,
                        ),
                    }
                } else if acao == "excluir" {
                    self.atualizar_config_tuning(|t| {
                        t.perfis[indice] = None;
                        if t.aplicar_ao_abrir == Some(indice) {
                            t.aplicar_ao_abrir = None;
                        }
                    });
                    self.aviso(format!("Perfil {} excluído.", indice + 1), false);
                    self.enviar_estado_tuning(None);
                } else if acao == "aplicar" {
                    let perfil = self
                        .config_tuning()
                        .perfis
                        .get(indice)
                        .cloned()
                        .flatten();
                    match perfil {
                        Some(perfil) => {
                            if !self.confirmar_tuning_se_preciso() {
                                core::log("tuning (perfil): cancelado na confirmação nativa");
                                return;
                            }
                            let perfil = perfil.validado();
                            self.atualizar_config_tuning(|t| {
                                t.aviso_aceito = true
                            });
                            let tuning = self.tuning.clone();
                            let config = self.config_tuning();
                            let proxy = self.proxy.clone();
                            enfileirar_trabalho("tuning-aplicar-perfil", move || {
                                let resultado = tuning.aplicar(&perfil);
                                let json = json!({
                                    "tipo": "estado",
                                    "estado": tuning.estado(),
                                    "config": config,
                                    "resultado": resultado,
                                })
                                .to_string();
                                let _ = proxy.send_event(Evento::Tuning(json));
                            });
                        }
                        None => self.aviso(
                            format!("Perfil {} está vazio.", indice + 1),
                            true,
                        ),
                    }
                }
            }
            "tuning-config" => {
                let manter = pedido["manter_ao_fechar"].as_bool();
                let aplicar_ao_abrir = if pedido["aplicar_ao_abrir"].is_null() {
                    Some(None)
                } else {
                    pedido["aplicar_ao_abrir"]
                        .as_u64()
                        .map(|i| Some(i as usize))
                };
                self.atualizar_config_tuning(|t| {
                    if let Some(m) = manter {
                        t.manter_ao_fechar = m;
                    }
                    if let Some(a) = aplicar_ao_abrir {
                        t.aplicar_ao_abrir = a;
                    }
                });
                self.enviar_estado_tuning(None);
            }
            "abrir-credito" => {
                // Endereços externos só no clique dele.
                abrir_endereco("https://github.com/murilaiooo/lastro");
            }
            "abrir-credito-lhm" => {
                abrir_endereco("https://github.com/LibreHardwareMonitor/LibreHardwareMonitor");
            }
            "abrir-credito-pawnio" => {
                abrir_endereco("https://pawnio.eu/");
            }
            "abrir-credito-presentmon" => {
                abrir_endereco("https://github.com/GameTechDev/PresentMon");
            }
            outro => {
                core::log(&format!("comando desconhecido da página: {outro}"));
            }
        }
    }

    fn tratar_evento(&mut self, evento: Evento) {
        match evento {
            Evento::Pagina(mensagem) => self.tratar_pagina(&mensagem),
            Evento::Estado(json) => {
                self.chamar_pagina("__estado", &json);
                self.ultimo_estado = Some(json);
            }
            Evento::Estatico(json) => {
                self.chamar_pagina("__estatico", &json);
                self.ultimo_estatico = Some(json);
            }
            Evento::Instalados(json) => {
                self.chamar_pagina("__instalados", &json);
                self.ultimos_instalados = Some(json);
            }
            Evento::Historico(json) => self.chamar_pagina("__historico", &json),
            Evento::Aviso { texto, erro } => self.aviso(texto, erro),
            Evento::Tuning(json) => self.chamar_pagina("__tuning", &json),
            Evento::FecharParaAtualizar => {
                core::log("fechando para a versão nova abrir");
            }
        }
    }
}

/// Thread de atualização (0.5.0): espera a janela subir, verifica
/// ao abrir e a cada 6 h se a opção estiver ligada; o botão
/// "Verificar agora" acorda a thread na hora, mesmo com a opção
/// desligada. Sem rede/repo, só log — nenhum popup.
#[cfg(windows)]
fn thread_atualizacao(
    estado: core::atualizacao::EstadoCompartilhado,
    compartilhado: Arc<Mutex<Compartilhado>>,
    verificar_agora: Arc<std::sync::atomic::AtomicBool>,
) {
    use std::sync::atomic::Ordering;
    let dormir_acordavel = |segundos: u64| {
        for _ in 0..segundos {
            if verificar_agora.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    };
    dormir_acordavel(core::atualizacao::ATRASO_INICIAL_SEG);
    loop {
        let manual = verificar_agora.swap(false, Ordering::Relaxed);
        let automatica = compartilhado
            .lock()
            .map(|comp| comp.config.atualizacao_automatica)
            .unwrap_or(true);
        if manual || automatica {
            let estado_clone = estado.clone();
            let _ = core::executar_protegido("verificação de atualização", move || {
                core::atualizacao::verificar(&estado_clone);
            });
        } else {
            core::log(
                "atualização: verificação automática desligada em Configurações",
            );
        }
        dormir_acordavel(core::atualizacao::INTERVALO_VERIFICACAO_SEG);
    }
}

/// Thread de coleta: 1 leitura por segundo, amostra de histórico a
/// cada 5 s, energia da sessão integrada e alertas com log só na
/// transição (não repete a cada segundo).
#[cfg(windows)]
fn thread_coleta(
    proxy: EventLoopProxy<Evento>,
    compartilhado: Arc<Mutex<Compartilhado>>,
    atualizacao: core::atualizacao::EstadoCompartilhado,
    estado_sensores: Arc<Mutex<core::sensores::EstadoCompartilhado>>,
    overlay_janela: Arc<overlay_janela::OverlayJanela>,
    gerenciador: Arc<core::sensores::Gerenciador>,
) {
    let proxy_erro = proxy.clone();
    let resultado = core::executar_protegido("coleta de sensores", move || {
        // Peças e instalados primeiro (não mudam a cada segundo).
        let estatico = coleta::estatico();
        core::log(&format!(
            "peças: CPU={:?} núcleos={:?} threads={:?} placa={:?}",
            estatico.cpu_nome, estatico.cpu_nucleos, estatico.cpu_threads,
            estatico.placa_mae
        ));
        if let Ok(json) = serde_json::to_string(&estatico) {
            let _ = proxy.send_event(Evento::Estatico(json));
        }
        let proxy_instalados = proxy.clone();
        lancar_thread("instalados-inicial", move || {
            let lista = coleta::instalados();
            core::log(&format!("programas instalados: {}", lista.len()));
            if let Ok(json) = serde_json::to_string(&lista) {
                let _ = proxy_instalados.send_event(Evento::Instalados(json));
            }
        });

        let mut coletor = Coletor::novo();
        let mut tick: u64 = 0;
        let mut ultimo_instante = std::time::Instant::now();
        let mut ultima_amostra: u64 = 0;
        let mut sensores_ativos_antes = false;
        loop {
            let inicio_tick = std::time::Instant::now();
            let mut leitura = coletor.coletar();
            let dt = inicio_tick.duration_since(ultimo_instante).as_secs_f64();
            ultimo_instante = inicio_tick;
            tick += 1;

            // Processos a cada 2 s (payload menor, tela igual).
            let processos_atualizados = tick % 2 == 1;
            if !processos_atualizados {
                leitura.processos.clear();
            }

            let agora = core::agora_unix();
            let sensores = estado_sensores
                .lock()
                .map(|comp| comp.clone())
                .unwrap_or_default();
            // Fans salvos reaplicados ao ativar: só na transição
            // para ativo e só se ele ligou a opção (desligada por
            // padrão). Abaixo do piso só com a marca explícita
            // guardada; o resto é pulado com log, sem surpresa.
            let sensores_ativos_agora = sensores.estado
                == core::sensores::EstadoSensores::Ativo;
            if sensores_ativos_agora && !sensores_ativos_antes {
                let fans = compartilhado
                    .lock()
                    .map(|comp| comp.config.fans.clone())
                    .unwrap_or_default();
                if fans.reaplicar_ao_ativar && !fans.salvos.is_empty() {
                    let mut aplicados = 0usize;
                    let mut pulados = 0usize;
                    for (id, percentual) in &fans.salvos {
                        match core::sensores::validar_percentual_fan(
                            *percentual,
                            fans.permitir_abaixo_do_piso,
                        ) {
                            Ok(percentual) => {
                                gerenciador.fan(
                                    id.clone(),
                                    percentual,
                                    fans.permitir_abaixo_do_piso,
                                );
                                aplicados += 1;
                            }
                            Err(_) => pulados += 1,
                        }
                    }
                    core::log(&format!(
                        "fans salvos reaplicados ao ativar sensores \
                         ({aplicados} aplicados, {pulados} pulados \
                         pelo piso de segurança)"
                    ));
                }
            }
            sensores_ativos_antes = sensores_ativos_agora;
            // Aviso de atalho que não registrou (janela do overlay
            // tenta de novo sozinha; aqui só mostra na página).
            let aviso_atalho = overlay_janela
                .aviso_atalho
                .lock()
                .ok()
                .and_then(|mut aviso| aviso.take());
            if let Some(texto) = aviso_atalho {
                let _ = proxy.send_event(Evento::Aviso {
                    texto,
                    erro: true,
                });
            }
            // Atalho global de captura (janela do overlay).
            if overlay_janela
                .pedido_captura
                .swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                core::log("atalho: alternar captura de quadros");
                gerenciador.alternar_captura();
            }
            // Hardware que a janela do overlay desenha (modo normal
            // + sensores completos quando ativos; ausência continua
            // ausência, nunca zero inventado).
            if let Ok(mut hardware) = overlay_janela.hardware.lock() {
                *hardware = overlay_janela::HardwareOverlay {
                    cpu_pct: leitura.cpu_pct,
                    cpu_temp: sensores.cpu_temp,
                    cpu_clock_mhz: sensores.cpu_clock_mhz,
                    gpu_uso_pct: leitura.gpu.uso_pct,
                    gpu_temp_c: leitura.gpu.temp_c,
                    gpu_watts: leitura.gpu.watts,
                    gpu_clock_mhz: leitura.gpu.clock_grafico_mhz,
                    ram_pct: leitura.ram_pct,
                    ram_usada: leitura.ram_usada,
                    ram_total: leitura.ram_total,
                    vram_usada: leitura.gpu.vram_usada,
                    vram_total: leitura.gpu.vram_total,
                    sensores_ativos: sensores.estado
                        == core::sensores::EstadoSensores::Ativo,
                };
            }
            let estado_json = {
                let mut comp = match compartilhado.lock() {
                    Ok(comp) => comp,
                    Err(envenenado) => envenenado.into_inner(),
                };
                comp.sessao_kwh =
                    core::integrar_passo_kwh(comp.sessao_kwh, leitura.gpu.watts, dt);

                if agora >= ultima_amostra + core::INTERVALO_AMOSTRA_SEG {
                    ultima_amostra = agora;
                    let amostra = core::Amostra {
                        t: agora,
                        cpu: leitura.cpu_pct,
                        cpu_temp: sensores.cpu_temp,
                        ram: leitura.ram_pct,
                        gpu_temp: leitura.gpu.temp_c,
                        gpu_uso: leitura.gpu.uso_pct,
                        gpu_w: leitura.gpu.watts,
                        rede_down: leitura.rede_down_bps,
                        rede_up: leitura.rede_up_bps,
                    };
                    if let Err(erro) =
                        core::anexar_amostra(&core::caminho_historico(), &amostra)
                    {
                        core::log(&format!("gravar amostra falhou: {erro}"));
                    }
                    comp.historico.push(amostra);
                    // Poda em memória de vez em quando (a do arquivo
                    // é na abertura).
                    if comp.historico.len() % 720 == 0 {
                        let antes = comp.historico.len();
                        let historico = std::mem::take(&mut comp.historico);
                        comp.historico =
                            core::podar(historico, agora, core::RETENCAO_HISTORICO_SEG);
                        if comp.historico.len() != antes {
                            let _ = core::regravar_historico(
                                &core::caminho_historico(),
                                &comp.historico,
                            );
                        }
                    }
                    comp.historico_kwh = core::integrar_kwh_amostras(&comp.historico);
                }

                let volumes_pct: Vec<(String, f64)> = leitura
                    .volumes
                    .iter()
                    .map(|v| (v.letra.clone(), v.usado_pct()))
                    .collect();
                let alertas = core::avaliar_alertas(
                    leitura.gpu.temp_c,
                    sensores.cpu_temp,
                    &volumes_pct,
                    &comp.config,
                );
                let atuais: HashSet<String> = alertas
                    .iter()
                    .map(|a| core::chave_alerta(a).to_string())
                    .collect();
                for alerta in &alertas {
                    if !comp.alertas_ativos.contains(core::chave_alerta(alerta)) {
                        core::log(&format!("ALERTA: {alerta}"));
                    }
                }
                for chave in comp.alertas_ativos.difference(&atuais) {
                    core::log(&format!("alerta resolvido: {chave}"));
                }
                comp.alertas_ativos = atuais;

                let frase = core::frase_estado(
                    leitura.cpu_pct,
                    leitura.ram_pct,
                    leitura.gpu.temp_c,
                    sensores.cpu_temp,
                    &alertas,
                );
                let atualizacao_json = atualizacao
                    .lock()
                    .map(|comp| comp.clone())
                    .unwrap_or_default();
                json!({
                    "atualizacao": atualizacao_json,
                    "leitura": leitura,
                    "sensores": sensores,
                    "frase": frase,
                    "alertas": alertas,
                    "processos_atualizados": processos_atualizados,
                    "config": comp.config,
                    "sessao_kwh": comp.sessao_kwh,
                    "sessao_custo": core::custo_reais(comp.sessao_kwh, comp.config.preco_kwh),
                    "historico_kwh": comp.historico_kwh,
                    "historico_custo": core::custo_reais(comp.historico_kwh, comp.config.preco_kwh),
                    "amostras_historico": comp.historico.len(),
                    "iniciar_windows": coleta::iniciar_windows_ligado(),
                    "pasta_dados": core::pasta_dados().display().to_string(),
                    "caminho_log": core::caminho_log().display().to_string(),
                })
                .to_string()
            };
            if proxy.send_event(Evento::Estado(estado_json)).is_err() {
                core::log("janela fechou; coleta encerrando");
                break;
            }
            let gasto = inicio_tick.elapsed();
            if gasto < std::time::Duration::from_secs(1) {
                std::thread::sleep(std::time::Duration::from_secs(1) - gasto);
            }
        }
    });
    if let Err(erro) = resultado {
        let _ = proxy_erro.send_event(Evento::Aviso {
            texto: format!("A coleta de sensores parou: {erro}"),
            erro: true,
        });
    }
}

#[cfg(windows)]
fn abrir_endereco(endereco: &str) {
    // ShellExecuteW só para o crédito, endereço fixo no código.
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

#[cfg(windows)]
fn caixa_de_erro(titulo: &str, texto: &str) {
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
            0x10, // MB_ICONERROR
        );
    }
}

#[cfg(windows)]
fn instalar_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let mensagem = core::texto_do_panic(info.payload());
        let local = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "local desconhecido".to_string());
        core::log(&format!("PANIC: {mensagem} em {local}"));
        if !core::panic_sendo_tratado() {
            caixa_de_erro(
                "Lastro Rust - erro interno",
                &format!(
                    "Aconteceu um erro interno e o programa vai fechar.\n\n\
                     {mensagem}\n({local})\n\nO registro completo está em:\n{}\n\n\
                     Mande esse log.txt para o Muse olhar.",
                    core::caminho_log().display()
                ),
            );
        }
    }));
}

/// Resultado da checagem de instância única: "já existe" e
/// "não consegui criar o mutex" são coisas diferentes e a
/// mensagem para ele também (0.9.2).
#[cfg(windows)]
enum InstanciaUnica {
    /// Somos a única cópia; segue.
    Livre,
    /// Outra cópia já está aberta.
    JaAberta,
    /// CreateMutexW falhou nos dois nomes; não dá para afirmar
    /// que já existe outra cópia.
    Falhou,
}

/// Instância única: duas cópias gravando o mesmo histórico, não.
/// Nome em Global\ (0.9.1) para valer entre sessões do Windows;
/// se a política do PC negar criar objeto global sem admin, cai
/// para o nome local da sessão (comportamento anterior) em vez de
/// impedir o programa de abrir.
#[cfg(windows)]
fn garantir_instancia_unica() -> InstanciaUnica {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            seguranca: *const std::ffi::c_void,
            dono: i32,
            nome: *const u16,
        ) -> *mut std::ffi::c_void;
        fn GetLastError() -> u32;
    }
    for nome_texto in [
        "Global\\LastroRust-Edicao-Leandro",
        "Local\\LastroRust-Edicao-Leandro",
    ] {
        let nome: Vec<u16> = nome_texto
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, nome.as_ptr()) };
        let erro = unsafe { GetLastError() };
        if !handle.is_null() {
            // O handle vaza de propósito: vive até o processo fechar.
            if nome_texto.starts_with("Local") {
                core::log(
                    "instância única: Global\\ negado neste PC; usando                      mutex da sessão",
                );
            }
            // ERROR_ALREADY_EXISTS = 183
            return if erro == 183 {
                InstanciaUnica::JaAberta
            } else {
                InstanciaUnica::Livre
            };
        }
        core::log(&format!(
            "instância única: CreateMutexW({nome_texto}) falhou (código {erro})"
        ));
    }
    InstanciaUnica::Falhou
}

#[cfg(windows)]
fn main() {
    // Panic hook ANTES do primeiro log (0.9.2): panic dentro da
    // primeira escrita de log não pode fechar em silêncio.
    instalar_panic_hook();
    // Helper elevado de tuning (0.9.5): sem janela, sem mutex
    // de instancia unica; escreve no driver com o UAC dado.
    let args: Vec<String> = std::env::args().collect();
    if let Some(posicao) = args.iter().position(|a| a == "--tuning-elevado") {
        if let (Some(dir), Some(token)) =
            (args.get(posicao + 1), args.get(posicao + 2))
        {
            core::tuning::executar_helper_elevado(dir, token);
            return;
        }
    }
    core::log(&format!(
        "Lastro Rust {} iniciado (log em {})",
        core::VERSAO,
        core::caminho_log().display()
    ));
    if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(executar)) {
        core::log(&format!(
            "programa encerrado por erro interno: {}",
            core::texto_do_panic(&*payload)
        ));
    }
}

/// `--aguardar-pid N`: a cópia nova (lançada pela atualização
/// portátil) espera a antiga sair antes da checagem de instância
/// única. Teto de 30 s; se o PID já morreu, segue na hora.
#[cfg(windows)]
fn aguardar_pid_anterior() {
    let args: Vec<String> = std::env::args().collect();
    let Some(posicao) = args.iter().position(|a| a == "--aguardar-pid")
    else {
        return;
    };
    let Some(pid) = args
        .get(posicao + 1)
        .and_then(|texto| texto.parse::<u32>().ok())
    else {
        return;
    };
    if pid == std::process::id() {
        return;
    }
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
    // SYNCHRONIZE = 0x0010_0000
    let processo = unsafe { OpenProcess(0x0010_0000, 0, pid) };
    if processo.is_null() {
        return;
    }
    core::log(&format!(
        "atualização: aguardando a cópia anterior (pid {pid}) fechar"
    ));
    unsafe {
        WaitForSingleObject(processo, 30_000);
        CloseHandle(processo);
    }
}

#[cfg(windows)]
fn executar() {
    aguardar_pid_anterior();
    match garantir_instancia_unica() {
        InstanciaUnica::Livre => {}
        InstanciaUnica::JaAberta => {
            core::log("já existe um Lastro Rust aberto; esta cópia fecha");
            caixa_de_erro(
                "Lastro Rust",
                "O Lastro Rust já está aberto. Use a janela que já está aberta.",
            );
            return;
        }
        InstanciaUnica::Falhou => {
            // Não é "já está aberto": não conseguimos nem criar o
            // mutex. Abrir mesmo assim arriscaria duas cópias no
            // mesmo histórico; fechar dizendo a verdade.
            core::log(
                "instância única: não consegui criar o mutex; esta cópia fecha",
            );
            caixa_de_erro(
                "Lastro Rust",
                "Não consegui verificar se o Lastro Rust já está aberto \
                 (o Windows recusou criar o mutex de instância única; \
                 detalhe no log.txt). Feche qualquer cópia aberta e \
                 tente de novo.",
            );
            return;
        }
    }
    let dados_dir = core::pasta_dados();
    let _ = std::fs::create_dir_all(&dados_dir);
    let perfil_webview = dados_dir.join("PerfilWebView");
    let _ = std::fs::create_dir_all(&perfil_webview);

    let config = core::Config::carregar_de(&core::caminho_config());
    // Histórico: carrega, poda o que passou de 7 dias e regrava se
    // podou alguma coisa.
    let historico_bruto = core::carregar_historico(&core::caminho_historico());
    let total_bruto = historico_bruto.len();
    let historico = core::podar(
        historico_bruto,
        core::agora_unix(),
        core::RETENCAO_HISTORICO_SEG,
    );
    if historico.len() != total_bruto {
        core::log(&format!(
            "histórico podado na abertura: {total_bruto} -> {} amostras",
            historico.len()
        ));
        if let Err(erro) = core::regravar_historico(&core::caminho_historico(), &historico) {
            core::log(&format!("regravar histórico podado falhou: {erro}"));
        }
    } else {
        core::log(&format!("histórico carregado: {} amostras", historico.len()));
    }
    let historico_kwh = core::integrar_kwh_amostras(&historico);
    let vidro_liquid = config.vidro_liquid;
    let compartilhado = Arc::new(Mutex::new(Compartilhado {
        config,
        historico,
        sessao_kwh: 0.0,
        historico_kwh,
        alertas_ativos: HashSet::new(),
    }));

    let event_loop = EventLoopBuilder::<Evento>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let icone = tao::window::Icon::from_rgba(
        include_bytes!("../assets/icone-64.rgba").to_vec(),
        64,
        64,
    )
    .ok();
    let janela = match WindowBuilder::new()
        .with_window_icon(icone)
        .with_title(format!("Lastro Rust {} — Edição Leandro", core::VERSAO))
        .with_inner_size(LogicalSize::new(1180.0, 860.0))
        .with_min_inner_size(LogicalSize::new(880.0, 620.0))
        .build(&event_loop)
    {
        Ok(janela) => janela,
        Err(erro) => {
            caixa_de_erro(
                "Lastro Rust",
                &format!("Não consegui abrir a janela do programa.\n\n{erro}"),
            );
            return;
        }
    };
    aplicar_liquid_glass(&janela, vidro_liquid);

    let mut contexto = WebContext::new(Some(perfil_webview));
    let proxy_pagina = proxy.clone();
    let nonce_ipc = gerar_nonce_ipc();
    let html = ui::HTML
        .replace("__VERSAO__", core::VERSAO)
        .replace("__NONCE_IPC__", &nonce_ipc);
    // URI exata que o WebView2 reporta para esta página na
    // navegação (data:...;base64,...). Navegação só aceita
    // ela; o IPC aceita também about:blank, que é o Source
    // do WebMessageReceived (regressão 0.9.2: botões mortos).
    // about:blank sozinha não autoriza nada: o nonce de
    // sessão continua obrigatório no corpo de cada comando.
    let uri_pagina = core::pagina::uri_pagina_embutida(&html);
    let uri_pagina_ipc = uri_pagina.clone();
    let pagina = match WebViewBuilder::new_with_web_context(&mut contexto)
        .with_html(html)
        // Transparente para o acrílico do DWM aparecer atrás do
        // vidro da página; com o Liquid Glass desligado, o CSS
        // pinta o fundo opaco da 0.7.0 por cima.
        .with_transparent(true)
        .with_bounds(Rect::default())
        .with_ipc_handler({
            // Limite de tamanho e taxa do IPC (0.9.1): mensagem
            // gigante ou enxurrada é descartada com log espaçado.
            let janela_taxa: Mutex<std::collections::VecDeque<std::time::Instant>> =
                Mutex::new(std::collections::VecDeque::new());
            let ultimo_log_recusa: Mutex<Option<std::time::Instant>> =
                Mutex::new(None);
            move |requisicao| {
                let recusar = |motivo: &str| {
                    let agora = std::time::Instant::now();
                    let mut ultimo = match ultimo_log_recusa.lock() {
                        Ok(guarda) => guarda,
                        Err(envenenado) => envenenado.into_inner(),
                    };
                    if ultimo
                        .map(|instante| {
                            agora.duration_since(instante).as_secs() >= 10
                        })
                        .unwrap_or(true)
                    {
                        *ultimo = Some(agora);
                        core::log(&format!("IPC recusado: {motivo}"));
                    }
                };
                // Origem do IPC: página exata ou about:blank
                // (Source do WebMessageReceived). Quem autoriza
                // é o nonce conferido em tratar_pagina.
                if !core::pagina::origem_ipc_valida(
                    &requisicao.uri().to_string(),
                    &uri_pagina_ipc,
                ) {
                    recusar(&format!(
                        "origem inesperada {}",
                        core::pagina::resumir_uri_log(
                            &requisicao.uri().to_string()
                        )
                    ));
                    return;
                }
                if requisicao.body().len() > 64 * 1024 {
                    recusar("mensagem acima de 64 KB");
                    return;
                }
                {
                    let agora = std::time::Instant::now();
                    let mut marcas = match janela_taxa.lock() {
                        Ok(guarda) => guarda,
                        Err(envenenado) => envenenado.into_inner(),
                    };
                    while marcas
                        .front()
                        .map(|instante| {
                            agora.duration_since(*instante).as_secs() >= 10
                        })
                        .unwrap_or(false)
                    {
                        marcas.pop_front();
                    }
                    if marcas.len() >= 240 {
                        recusar("taxa acima de 240 mensagens/10 s");
                        return;
                    }
                    marcas.push_back(agora);
                }
                let _ = proxy_pagina
                    .send_event(Evento::Pagina(requisicao.body().clone()));
            }
        })
        .with_navigation_handler(move |url| {
            // Só a página embutida exata desta sessão (URI data:
            // gerada pelo próprio app). Qualquer outro data:,
            // http:, file:, about:blank etc.: recusado.
            let permitido =
                core::pagina::origem_pagina_valida(&url, &uri_pagina);
            if !permitido {
                core::log(&format!(
                    "navegação recusada: {}",
                    core::pagina::resumir_uri_log(&url)
                ));
            }
            permitido
        })
        .build_as_child(&janela)
    {
        Ok(pagina) => pagina,
        Err(erro) => {
            caixa_de_erro(
                "Lastro Rust",
                &format!(
                    "Não consegui iniciar o motor da janela (WebView2).\n\n\
                     Ele já vem no Windows 11. Se o seu Windows for mais antigo, \
                     instale o \"Microsoft Edge WebView2 Runtime\" no site da \
                     Microsoft e abra o Lastro Rust de novo.\n\nDetalhe: {erro}"
                ),
            );
            return;
        }
    };

    let gerenciador_sensores = Arc::new(core::sensores::Gerenciador::novo());
    let config_overlay = compartilhado
        .lock()
        .map(|comp| comp.config.overlay.clone())
        .unwrap_or_default();
    gerenciador_sensores.config_overlay(config_overlay.clone());
    let overlay_janela =
        overlay_janela::OverlayJanela::novo(config_overlay);
    overlay_janela::iniciar(
        overlay_janela.clone(),
        gerenciador_sensores.estado.clone(),
    );
    let atualizacao = core::atualizacao::novo_estado();
    let verificar_agora = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let recado_atualizacao = core::atualizacao::limpar_e_ler_resultado();
    let tuning = Arc::new(core::tuning::GerenciadorTuning::novo());
    let tuning_pagina_ativa =
        Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut app = App {
        gerenciador_sensores: gerenciador_sensores.clone(),
        tuning: tuning.clone(),
        tuning_pagina_ativa: tuning_pagina_ativa.clone(),
        overlay_janela: overlay_janela.clone(),
        janela,
        _contexto: contexto,
        pagina,
        proxy: proxy.clone(),
        compartilhado: compartilhado.clone(),
        atualizacao: atualizacao.clone(),
        verificar_agora: verificar_agora.clone(),
        recado_atualizacao,
        nonce_ipc,
        ultimo_estado: None,
        ultimo_estatico: None,
        ultimos_instalados: None,
    };
    app.ajustar_tamanho();
    let estado_sensores = gerenciador_sensores.estado.clone();
    let gerenciador_coleta = gerenciador_sensores.clone();
    let compartilhado_atualizacao = compartilhado.clone();
    let compartilhado_tuning = compartilhado.clone();
    let proxy_tuning = proxy.clone();
    let atualizacao_coleta = atualizacao.clone();
    lancar_thread("coleta", move || {
        thread_coleta(
            proxy,
            compartilhado,
            atualizacao_coleta,
            estado_sensores,
            overlay_janela,
            gerenciador_coleta,
        )
    });
    lancar_thread("atualizacao", move || {
        thread_atualizacao(atualizacao, compartilhado_atualizacao, verificar_agora)
    });
    // Tuning GPU (0.7.0): tick de 1 s enforça a curva de fan
    // (failsafe 95 °C) e, com a página aberta, manda tensão/fans
    // ao vivo. Perfil "aplicar ao abrir" só se ele ligou a opção.
    {
        let tuning_tick = tuning.clone();
        let pagina_ativa = tuning_pagina_ativa.clone();
        let proxy_tick = proxy_tuning;
        let perfil_abrir = compartilhado_tuning
            .lock()
            .ok()
            .and_then(|comp| {
                comp.config
                    .tuning
                    .aplicar_ao_abrir
                    .and_then(|i| comp.config.tuning.perfis.get(i).cloned().flatten())
            });
        lancar_thread("tuning", move || {
            if let Some(perfil) = perfil_abrir {
                core::log("tuning: aplicando perfil ao abrir (opção dele)");
                let resultado = tuning_tick.aplicar(&perfil);
                for linha in &resultado.linhas {
                    core::log(&format!(
                        "tuning ao abrir {}: aceito={:?} erro={:?}",
                        linha.funcao, linha.aceito, linha.erro
                    ));
                }
            }
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                tuning_tick.tick_fan();
                if pagina_ativa.load(std::sync::atomic::Ordering::Relaxed) {
                    let (tensao_mv, fans) = tuning_tick.ao_vivo();
                    let json = json!({
                        "tipo": "vivo",
                        "tensao_mv": tensao_mv,
                        "fans": fans,
                    })
                    .to_string();
                    let _ = proxy_tick.send_event(Evento::Tuning(json));
                }
            }
        });
    }

    event_loop.run(move |evento, _alvo, fluxo| {
        *fluxo = ControlFlow::Wait;
        match evento {
            Event::UserEvent(evento) => {
                let fechar = matches!(evento, Evento::FecharParaAtualizar);
                if let Err(erro) =
                    core::executar_protegido("tratamento de evento", || app.tratar_evento(evento))
                {
                    app.aviso(erro, true);
                }
                if fechar {
                    overlay_janela::parar();
                    *fluxo = ControlFlow::Exit;
                }
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    core::log("janela fechada por ele; encerrando");
                    overlay_janela::parar();
                    app.gerenciador_sensores.encerrar();
                    let manter = app
                        .compartilhado
                        .lock()
                        .map(|comp| comp.config.tuning.manter_ao_fechar)
                        .unwrap_or(false);
                    if !manter {
                        app.tuning.restaurar_ao_fechar();
                    }
                    *fluxo = ControlFlow::Exit;
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.ajustar_tamanho();
                }
                _ => {}
            },
            _ => {}
        }
    });
}
