//! Tuning da GPU NVIDIA estilo Afterburner (0.7.0): curva de
//! tensão×frequência (VF), sliders de offset/limites/fan, curva de
//! fan por temperatura e perfis 1–5. Recriação de funções
//! inspirada, sem interface/assets/marca do MSI Afterburner.
//!
//! Como fala com a placa (só APIs do driver oficial, sem admin,
//! sem BIOS, sem driver modificado):
//! - Curva VF e fans da GPU: NVAPI (`nvapi64.dll` da System32) via
//!   `nvapi_QueryInterface`. As funções da curva
//!   (ClkVfPointsGetInfo/GetStatus/GetControl/SetControl) e dos
//!   fans (ClientFanCoolers*) não são documentadas pela NVIDIA;
//!   os IDs e layouts usados aqui são os publicados pela
//!   comunidade open source (LACT, MIT; LibreHardwareMonitor,
//!   MPL-2.0) e verificados por eles em Blackwell (RTX 5090).
//!   Podem mudar entre drivers — por isso toda escrita é
//!   read-modify-write com leitura de volta, e recusa do driver
//!   vira erro visível, nunca sucesso fingido.
//! - Offset de memória, power limit e temp limit: NVML oficial
//!   (documentada). A NVIDIA diz que escrita NVML pede admin;
//!   sem elevação o driver pode recusar — o erro aparece na
//!   página com o código, e o resto continua funcionando.
//! - Offset do núcleo: deslocamento uniforme sobre os pontos da
//!   curva VF (o mesmo efeito do "core clock" do Afterburner),
//!   somado aos offsets da curva ao aplicar.
//!
//! Proteções: faixa sempre vinda da placa (min/max lidos), curva
//! monotônica imposta, aviso antes do primeiro Aplicar (página),
//! restaurar padrão ao fechar por padrão, perfil nunca aplicado
//! sozinho (opção desligada), failsafe de fan a 95 °C → 100%.
//! Número ausente é `None` ("sem leitura"), nunca zero inventado.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------
// Lógica pura (testável em qualquer sistema)
// ---------------------------------------------------------------------

/// Ponto da curva VF lido da placa.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PontoVf {
    /// Índice na tabela do driver (0..254).
    pub indice: u16,
    /// Tensão do ponto, em mV (fixa: quem edita é a frequência).
    pub tensao_mv: u32,
    /// Frequência base (sem offset), em MHz.
    pub base_mhz: i32,
    /// Offset atual no driver, em MHz.
    pub offset_mhz: i32,
}

impl PontoVf {
    pub fn atual_mhz(&self) -> i32 {
        self.base_mhz + self.offset_mhz
    }
}

/// Um ponto editado pelo usuário: índice + frequência alvo (MHz).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PontoEditado {
    pub indice: u16,
    pub alvo_mhz: i32,
}

/// Teto de offset por ponto (MHz). A faixa real vem da placa
/// quando o driver expõe; este teto é o guarda-corpo contra
/// digitação catastrófica (ex.: 27970 em vez de 2797).
pub const OFFSET_MAX_MHZ: i32 = 1000;
/// Passo de frequência que a NVIDIA usa na curva.
pub const PASSO_MHZ: i32 = 15;

pub fn arredondar_passo(mhz: i32) -> i32 {
    ((mhz as f64) / PASSO_MHZ as f64).round() as i32 * PASSO_MHZ
}

/// Valida e prende os pontos editados contra a curva lida:
/// índice precisa existir, alvo preso entre o mínimo e o máximo
/// de frequência que a própria tabela expõe (± OFFSET_MAX_MHZ do
/// base do ponto), arredondado ao passo de 15 MHz e monotônico
/// não-decrescente com a tensão (como o Afterburner impõe: ponto
/// de tensão maior nunca fica abaixo do anterior).
pub fn validar_curva(
    curva: &[PontoVf],
    editados: &[PontoEditado],
) -> Result<Vec<PontoEditado>, String> {
    if curva.is_empty() {
        return Err("curva da placa vazia — nada para editar".into());
    }
    let mut ordenada: Vec<PontoVf> = curva.to_vec();
    ordenada.sort_by_key(|p| (p.tensao_mv, p.indice));
    let freq_min = ordenada.iter().map(|p| p.base_mhz).min().unwrap_or(0);
    let freq_max = ordenada.iter().map(|p| p.base_mhz).max().unwrap_or(0);
    let mut resultado: Vec<PontoEditado> = Vec::new();
    // Alvo final de cada ponto (editado ou atual), para impor
    // monotonicidade sobre a curva inteira, não só nos editados.
    let mut alvos: Vec<(u16, i32)> = ordenada
        .iter()
        .map(|p| (p.indice, p.atual_mhz()))
        .collect();
    for editado in editados {
        let Some(pos) = ordenada.iter().position(|p| p.indice == editado.indice)
        else {
            return Err(format!(
                "ponto {} não existe na curva lida da placa",
                editado.indice
            ));
        };
        let ponto = ordenada[pos];
        let teto = (ponto.base_mhz + OFFSET_MAX_MHZ).min(freq_max + OFFSET_MAX_MHZ);
        let piso = (ponto.base_mhz - OFFSET_MAX_MHZ).max(freq_min.min(ponto.base_mhz));
        let alvo = arredondar_passo(editado.alvo_mhz.clamp(piso.max(1), teto));
        alvos[pos].1 = alvo;
    }
    // Monotônica: varre da menor para a maior tensão levantando
    // quem ficou abaixo do anterior (só nos editados devolvemos;
    // ponto não editado levantado pela regra entra na lista,
    // porque aplicar sem ele quebraria a curva).
    let editados_idx: std::collections::HashSet<u16> =
        editados.iter().map(|e| e.indice).collect();
    let mut anterior = i32::MIN;
    for (pos, (indice, alvo)) in alvos.iter_mut().enumerate() {
        if *alvo < anterior {
            *alvo = anterior;
            if !editados_idx.contains(indice) {
                resultado.push(PontoEditado {
                    indice: *indice,
                    alvo_mhz: *alvo,
                });
            }
        }
        anterior = *alvo;
        let _ = pos;
    }
    for editado in editados {
        let alvo = alvos
            .iter()
            .find(|(i, _)| *i == editado.indice)
            .map(|(_, a)| *a)
            .unwrap_or(editado.alvo_mhz);
        resultado.push(PontoEditado {
            indice: editado.indice,
            alvo_mhz: alvo,
        });
    }
    resultado.sort_by_key(|p| p.indice);
    resultado.dedup_by_key(|p| p.indice);
    Ok(resultado)
}

/// "Travar ponto" (lock tipo Afterburner): achata a curva a
/// partir do ponto escolhido — todos os pontos de tensão maior
/// ficam na mesma frequência dele, então a placa não passa
/// daquela tensão para buscar clock maior. Devolve os editados.
pub fn achatar_a_partir_de(
    curva: &[PontoVf],
    indice_trava: u16,
    alvo_mhz: i32,
) -> Result<Vec<PontoEditado>, String> {
    let Some(trava) = curva.iter().find(|p| p.indice == indice_trava) else {
        return Err(format!("ponto {indice_trava} não existe na curva"));
    };
    let editados: Vec<PontoEditado> = curva
        .iter()
        .filter(|p| p.tensao_mv >= trava.tensao_mv)
        .map(|p| PontoEditado {
            indice: p.indice,
            alvo_mhz,
        })
        .collect();
    validar_curva(curva, &editados)
}

/// Ponto da curva de fan da GPU: temperatura (°C) × percentual.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PontoFan {
    pub temp_c: i32,
    pub pct: i32,
}

/// Curva de fan padrão sugerida (só ponto de partida editável).
pub fn curva_fan_padrao() -> Vec<PontoFan> {
    vec![
        PontoFan { temp_c: 30, pct: 30 },
        PontoFan { temp_c: 50, pct: 40 },
        PontoFan { temp_c: 65, pct: 55 },
        PontoFan { temp_c: 75, pct: 70 },
        PontoFan { temp_c: 85, pct: 90 },
        PontoFan { temp_c: 95, pct: 100 },
    ]
}

/// Valida a curva de fan: 2..10 pontos, temperatura crescente
/// entre 20 e 100 °C, percentual monotônico não-decrescente
/// preso à faixa que a placa expõe (min/max lidos; sem leitura,
/// 0..100). Failsafe: a 95 °C ou mais é sempre 100%.
pub fn validar_curva_fan(
    pontos: &[PontoFan],
    pct_min: i32,
    pct_max: i32,
) -> Result<Vec<PontoFan>, String> {
    if pontos.len() < 2 || pontos.len() > 10 {
        return Err("curva de fan precisa de 2 a 10 pontos".into());
    }
    let (min, max) = (pct_min.clamp(0, 100), pct_max.clamp(0, 100));
    let mut ordenados: Vec<PontoFan> = pontos
        .iter()
        .map(|p| PontoFan {
            temp_c: p.temp_c.clamp(20, 100),
            pct: p.pct.clamp(min, max.max(min)),
        })
        .collect();
    ordenados.sort_by_key(|p| p.temp_c);
    ordenados.dedup_by_key(|p| p.temp_c);
    if ordenados.len() < 2 {
        return Err("curva de fan precisa de temperaturas distintas".into());
    }
    let mut anterior = i32::MIN;
    for ponto in &mut ordenados {
        if ponto.pct < anterior {
            ponto.pct = anterior;
        }
        anterior = ponto.pct;
    }
    Ok(ordenados)
}

/// Percentual da curva de fan para uma temperatura (interpolação
/// linear entre pontos; fora da faixa, o extremo). Failsafe
/// duro: 95 °C ou mais → 100%, independente da curva.
pub fn pct_fan_para_temp(curva: &[PontoFan], temp_c: f64) -> i32 {
    if temp_c >= 95.0 {
        return 100;
    }
    if curva.is_empty() {
        return 100;
    }
    let mut ordenados: Vec<PontoFan> = curva.to_vec();
    ordenados.sort_by_key(|p| p.temp_c);
    if temp_c <= ordenados[0].temp_c as f64 {
        return ordenados[0].pct;
    }
    for par in ordenados.windows(2) {
        let (a, b) = (par[0], par[1]);
        if temp_c <= b.temp_c as f64 {
            let fracao = (temp_c - a.temp_c as f64) / (b.temp_c - a.temp_c) as f64;
            return (a.pct as f64 + fracao * (b.pct - a.pct) as f64).round() as i32;
        }
    }
    ordenados[ordenados.len() - 1].pct
}

/// Prende um valor de slider à faixa lida da placa. Sem faixa
/// lida (None), o slider fica desabilitado na página — aqui,
/// devolve o valor como veio só para a lógica pura não inventar.
pub fn prender_faixa(valor: i32, faixa: Option<(i32, i32)>) -> i32 {
    match faixa {
        Some((min, max)) if min <= max => valor.clamp(min, max),
        _ => valor,
    }
}

/// Perfil de tuning completo (1–5, nomeável). Guardar não é
/// aplicar: perfil só entra na placa no clique (ou na opção
/// "aplicar ao abrir", desligada por padrão).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfilTuning {
    pub nome: String,
    /// Offset uniforme do núcleo (MHz), somado à curva.
    #[serde(default)]
    pub core_offset_mhz: i32,
    /// Offset de memória (MHz, como o driver reporta).
    #[serde(default)]
    pub mem_offset_mhz: Option<i32>,
    /// Power limit em % do padrão da placa.
    #[serde(default)]
    pub power_limit_pct: Option<i32>,
    /// Temp limit em °C.
    #[serde(default)]
    pub temp_limit_c: Option<i32>,
    /// Fan manual fixo (%); None = automático/curva.
    #[serde(default)]
    pub fan_manual_pct: Option<i32>,
    /// Curva de fan ativa (temp × %); vazia = sem curva.
    #[serde(default)]
    pub curva_fan: Vec<PontoFan>,
    /// Pontos editados da curva VF (índice + alvo MHz).
    #[serde(default)]
    pub curva_vf: Vec<PontoEditado>,
}

impl Default for PerfilTuning {
    fn default() -> Self {
        PerfilTuning {
            nome: String::new(),
            core_offset_mhz: 0,
            mem_offset_mhz: None,
            power_limit_pct: None,
            temp_limit_c: None,
            fan_manual_pct: None,
            curva_fan: Vec::new(),
            curva_vf: Vec::new(),
        }
    }
}

impl PerfilTuning {
    /// Perfil "padrão da placa": tudo zero/automático (Reset).
    pub fn padrao(nome: &str) -> Self {
        PerfilTuning {
            nome: nome.to_string(),
            mem_offset_mhz: Some(0),
            power_limit_pct: Some(100),
            ..Default::default()
        }
    }

    pub fn validado(mut self) -> Self {
        self.nome = self
            .nome
            .chars()
            .filter(|c| !c.is_control())
            .take(40)
            .collect::<String>()
            .trim()
            .to_string();
        self.core_offset_mhz = self.core_offset_mhz.clamp(-OFFSET_MAX_MHZ, OFFSET_MAX_MHZ);
        if let Some(v) = self.mem_offset_mhz {
            self.mem_offset_mhz = Some(v.clamp(-2000, 4000));
        }
        if let Some(v) = self.power_limit_pct {
            self.power_limit_pct = Some(v.clamp(30, 150));
        }
        if let Some(v) = self.temp_limit_c {
            self.temp_limit_c = Some(v.clamp(50, 100));
        }
        if let Some(v) = self.fan_manual_pct {
            self.fan_manual_pct = Some(v.clamp(0, 100));
        }
        self.curva_fan = validar_curva_fan(&self.curva_fan, 0, 100).unwrap_or_default();
        self.curva_vf.retain(|p| p.indice < 255 && p.alvo_mhz > 0 && p.alvo_mhz < 6000);
        self.curva_vf.sort_by_key(|p| p.indice);
        self.curva_vf.dedup_by_key(|p| p.indice);
        self.curva_vf.truncate(255);
        self
    }
}

/// Configuração do tuning em dados.json (0.7.0).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuningConfig {
    /// Perfis 1–5 (None = vazio).
    #[serde(default)]
    pub perfis: Vec<Option<PerfilTuning>>,
    /// Perfil para aplicar ao abrir (0..4); None = nenhum.
    /// Padrão desligado: tuning só muda no clique.
    #[serde(default)]
    pub aplicar_ao_abrir: Option<usize>,
    /// Manter o tuning ao fechar o programa. Padrão desligado:
    /// fechar restaura o padrão da placa.
    #[serde(default)]
    pub manter_ao_fechar: bool,
    /// Ele já viu e aceitou o aviso de risco do primeiro Aplicar.
    #[serde(default)]
    pub aviso_aceito: bool,
}

impl Default for TuningConfig {
    fn default() -> Self {
        TuningConfig {
            perfis: vec![None; 5],
            aplicar_ao_abrir: None,
            manter_ao_fechar: false,
            aviso_aceito: false,
        }
    }
}

impl TuningConfig {
    pub fn validada(mut self) -> Self {
        self.perfis.truncate(5);
        while self.perfis.len() < 5 {
            self.perfis.push(None);
        }
        for perfil in self.perfis.iter_mut().flatten() {
            *perfil = perfil.clone().validado();
        }
        if let Some(i) = self.aplicar_ao_abrir {
            if i >= 5 || self.perfis[i].is_none() {
                self.aplicar_ao_abrir = None;
            }
        }
        self
    }
}

/// Faixas e valores atuais lidos da placa (o que a página usa
/// para habilitar/prender cada slider). None = driver não expôs.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EstadoTuning {
    pub disponivel: bool,
    /// Motivo quando indisponível (ex.: sem GPU NVIDIA).
    pub motivo: Option<String>,
    pub gpu_nome: Option<String>,
    pub driver: Option<String>,
    /// Curva VF editável lida (pontos do núcleo).
    pub curva: Vec<PontoVf>,
    /// Tensão atual da GPU (mV), quando o driver expõe.
    pub tensao_mv: Option<u32>,
    pub mem_offset_mhz: Option<i32>,
    pub mem_offset_faixa: Option<(i32, i32)>,
    pub power_limit_pct: Option<i32>,
    pub power_limit_faixa_pct: Option<(i32, i32)>,
    pub power_padrao_w: Option<f64>,
    pub temp_limit_c: Option<i32>,
    pub temp_limit_faixa: Option<(i32, i32)>,
    /// Fans da GPU: (id, rpm, nível %, min %, max %, manual?).
    pub fans: Vec<FanGpu>,
    /// Erros de leitura por função (honesto, sem travar a página).
    pub avisos: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FanGpu {
    pub id: u32,
    pub rpm: Option<u32>,
    pub nivel_pct: Option<u32>,
    pub min_pct: Option<u32>,
    pub max_pct: Option<u32>,
    pub manual: bool,
}

/// Resultado de um Aplicar/Reset: linha por função, pedido vs
/// aceito (leitura de volta), erro visível quando o driver recusa.
#[derive(Debug, Clone, Serialize)]
pub struct ResultadoAplicar {
    pub linhas: Vec<LinhaResultado>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinhaResultado {
    pub funcao: String,
    pub pedido: String,
    pub aceito: Option<String>,
    pub erro: Option<String>,
}

impl LinhaResultado {
    pub fn ok(funcao: &str, pedido: String, aceito: String) -> Self {
        LinhaResultado {
            funcao: funcao.to_string(),
            pedido,
            aceito: Some(aceito),
            erro: None,
        }
    }
    pub fn erro(funcao: &str, pedido: String, erro: String) -> Self {
        LinhaResultado {
            funcao: funcao.to_string(),
            pedido,
            aceito: None,
            erro: Some(erro),
        }
    }
}

// ---------------------------------------------------------------------
// Windows: NVAPI + NVML dinâmicos da System32
// ---------------------------------------------------------------------

#[cfg(not(windows))]
pub struct GerenciadorTuning;

#[cfg(not(windows))]
impl GerenciadorTuning {
    pub fn novo() -> Self {
        GerenciadorTuning
    }
    pub fn estado(&self) -> EstadoTuning {
        EstadoTuning {
            disponivel: false,
            motivo: Some("sem GPU NVIDIA neste sistema".into()),
            ..Default::default()
        }
    }
    pub fn aplicar(&self, _perfil: &PerfilTuning) -> ResultadoAplicar {
        ResultadoAplicar {
            linhas: vec![LinhaResultado::erro(
                "Tuning",
                "aplicar".into(),
                "sem GPU NVIDIA neste sistema".into(),
            )],
        }
    }
    pub fn reset(&self) -> ResultadoAplicar {
        self.aplicar(&PerfilTuning::padrao("padrão"))
    }
    pub fn restaurar_ao_fechar(&self) {}
    pub fn tick_fan(&self) {}
    pub fn ao_vivo(&self) -> (Option<u32>, Vec<FanGpu>) {
        (None, Vec::new())
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex;

    type Handle = *mut c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(nome: *const u16) -> Handle;
        fn GetProcAddress(modulo: Handle, nome: *const u8) -> *mut c_void;
        fn FreeLibrary(modulo: Handle) -> i32;
        fn GetLastError() -> u32;
    }

    fn largo(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain(std::iter::once(0)).collect()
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
    fn carregar(candidatos: &[String]) -> Option<Handle> {
        for candidato in candidatos {
            let modulo = unsafe { LoadLibraryW(largo(candidato).as_ptr()) };
            if !modulo.is_null() {
                return Some(modulo);
            }
        }
        None
    }
    fn candidatos_dll(nome: &str) -> Vec<String> {
        let mut lista = Vec::new();
        if let Ok(raiz) = std::env::var("SystemRoot") {
            lista.push(format!(r"{raiz}\System32\{nome}"));
        }
        lista.push(nome.to_string());
        lista
    }

    // ---------------- NVAPI ----------------
    // IDs publicados pela comunidade open source (LACT MIT,
    // LibreHardwareMonitor MPL-2.0); ver cabeçalho do módulo.
    const ID_INITIALIZE: u32 = 0x0150_E828;
    const ID_ENUM_GPUS: u32 = 0xE5AC_921F;
    const ID_GET_FULL_NAME: u32 = 0xCEEE_8E9F;
    const ID_GET_ERROR_MESSAGE: u32 = 0x6C2D_048C;
    const ID_VF_GET_INFO: u32 = 0x507B_4B59;
    const ID_VF_GET_STATUS: u32 = 0x2153_7AD4;
    const ID_VF_GET_CONTROL: u32 = 0x23F1_B133;
    const ID_VF_SET_CONTROL: u32 = 0x0733_E009;
    const ID_VOLT_RAILS_STATUS: u32 = 0x465F_9BCF;
    const ID_FAN_GET_STATUS: u32 = 0x35AE_D5E8;
    const ID_FAN_GET_CONTROL: u32 = 0x814B_209F;
    const ID_FAN_SET_CONTROL: u32 = 0xA589_71A5;

    type FnQuery = unsafe extern "system" fn(u32) -> *mut c_void;
    type FnSimples = unsafe extern "system" fn() -> i32;
    type FnGpuStruct = unsafe extern "system" fn(usize, *mut u8) -> i32;

    struct Nvapi {
        modulo: Handle,
        query: FnQuery,
        gpu: usize,
        nome: Option<String>,
    }

    impl Nvapi {
        fn abrir() -> Result<Nvapi, String> {
            let modulo = carregar(&candidatos_dll("nvapi64.dll")).ok_or_else(|| {
                format!(
                    "sem GPU NVIDIA — nvapi64.dll não encontrada (código {})",
                    unsafe { GetLastError() }
                )
            })?;
            let query: FnQuery = simbolo(modulo, "nvapi_QueryInterface")
                .ok_or("nvapi64.dll sem nvapi_QueryInterface")?;
            let inicializar = unsafe { query(ID_INITIALIZE) };
            if inicializar.is_null() {
                unsafe { FreeLibrary(modulo) };
                return Err("NVAPI sem Initialize".into());
            }
            let inicializar: FnSimples = unsafe { std::mem::transmute_copy(&inicializar) };
            let codigo = unsafe { inicializar() };
            if codigo != 0 {
                unsafe { FreeLibrary(modulo) };
                return Err(format!("NVAPI recusou iniciar (código {codigo})"));
            }
            let enumerar = unsafe { query(ID_ENUM_GPUS) };
            if enumerar.is_null() {
                unsafe { FreeLibrary(modulo) };
                return Err("NVAPI sem EnumPhysicalGPUs".into());
            }
            let enumerar: unsafe extern "system" fn(*mut usize, *mut i32) -> i32 =
                unsafe { std::mem::transmute_copy(&enumerar) };
            let mut gpus = [0usize; 64];
            let mut quantidade: i32 = 0;
            let codigo = unsafe { enumerar(gpus.as_mut_ptr(), &mut quantidade) };
            if codigo != 0 || quantidade <= 0 || gpus[0] == 0 {
                unsafe { FreeLibrary(modulo) };
                return Err("NVAPI não achou GPU NVIDIA".into());
            }
            let gpu = gpus[0];
            let nome = {
                let f = unsafe { query(ID_GET_FULL_NAME) };
                if f.is_null() {
                    None
                } else {
                    let f: unsafe extern "system" fn(usize, *mut u8) -> i32 =
                        unsafe { std::mem::transmute_copy(&f) };
                    let mut buffer = [0u8; 64];
                    if unsafe { f(gpu, buffer.as_mut_ptr()) } == 0 {
                        let fim = buffer.iter().position(|b| *b == 0).unwrap_or(64);
                        let texto =
                            String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                        if texto.is_empty() { None } else { Some(texto) }
                    } else {
                        None
                    }
                }
            };
            Ok(Nvapi { modulo, query, gpu, nome })
        }

        fn funcao(&self, id: u32) -> Option<FnGpuStruct> {
            let ponteiro = unsafe { (self.query)(id) };
            if ponteiro.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute_copy(&ponteiro) })
            }
        }

        fn erro_texto(&self, codigo: i32) -> String {
            let f = unsafe { (self.query)(ID_GET_ERROR_MESSAGE) };
            if !f.is_null() {
                let f: unsafe extern "system" fn(i32, *mut u8) -> i32 =
                    unsafe { std::mem::transmute_copy(&f) };
                let mut buffer = [0u8; 64];
                if unsafe { f(codigo, buffer.as_mut_ptr()) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(64);
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if !texto.is_empty() {
                        return format!("driver recusou: {texto} (código {codigo})");
                    }
                }
            }
            format!("driver recusou (código NVAPI {codigo})")
        }

        fn chamar(&self, id: u32, buffer: &mut [u8]) -> Result<(), String> {
            let f = self
                .funcao(id)
                .ok_or_else(|| format!("driver não expõe a função NVAPI {id:#010x}"))?;
            let codigo = unsafe { f(self.gpu, buffer.as_mut_ptr()) };
            if codigo == 0 {
                Ok(())
            } else {
                Err(self.erro_texto(codigo))
            }
        }
    }

    impl Drop for Nvapi {
        fn drop(&mut self) {
            unsafe { FreeLibrary(self.modulo) };
        }
    }

    fn ler_u32(buffer: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(buffer[offset..offset + 4].try_into().unwrap_or([0; 4]))
    }
    fn ler_i32(buffer: &[u8], offset: usize) -> i32 {
        i32::from_le_bytes(buffer[offset..offset + 4].try_into().unwrap_or([0; 4]))
    }
    fn gravar_u32(buffer: &mut [u8], offset: usize, valor: u32) {
        buffer[offset..offset + 4].copy_from_slice(&valor.to_le_bytes());
    }
    fn gravar_i32(buffer: &mut [u8], offset: usize, valor: i32) {
        buffer[offset..offset + 4].copy_from_slice(&valor.to_le_bytes());
    }
    fn versao(versao: u32, tamanho: usize) -> u32 {
        (versao << 16) | (tamanho as u32 & 0xFFFF)
    }

    // Layouts da curva VF (LACT, MIT — fatos de layout, código nosso):
    // Info V1: 0x182C; máscara em +4 (8×u32); itens de 24 B em +68:
    //   type u32 +0, voltage_based u8 +4.
    // Status V3: 0x15B0C; máscara +4; itens de 348 B em +104:
    //   type +0, freq_khz nominal +4, voltage_uv +8,
    //   tuple_base freq +12, voltage +16.
    // Control V1: 0x2420; máscara +4; itens de 36 B em +68:
    //   type +0, freq_offset_khz i32 +20.
    const VF_INFO_TAM: usize = 0x182C;
    const VF_STATUS_TAM: usize = 0x15B0C;
    const VF_CONTROL_TAM: usize = 0x2420;
    const VF_PONTOS: usize = 255;

    struct CurvaBruta {
        mascara: [u32; 8],
        pontos: Vec<PontoVf>,
    }

    fn ler_curva(nvapi: &Nvapi) -> Result<CurvaBruta, String> {
        let mut info = vec![0u8; VF_INFO_TAM];
        gravar_u32(&mut info, 0, versao(1, VF_INFO_TAM));
        nvapi.chamar(ID_VF_GET_INFO, &mut info)?;
        let mut mascara = [0u32; 8];
        for (i, item) in mascara.iter_mut().enumerate() {
            *item = ler_u32(&info, 4 + i * 4);
        }
        let mut status = vec![0u8; VF_STATUS_TAM];
        gravar_u32(&mut status, 0, versao(3, VF_STATUS_TAM));
        for (i, item) in mascara.iter().enumerate() {
            gravar_u32(&mut status, 4 + i * 4, *item);
        }
        nvapi.chamar(ID_VF_GET_STATUS, &mut status)?;
        let mut control = vec![0u8; VF_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, VF_CONTROL_TAM));
        for (i, item) in mascara.iter().enumerate() {
            gravar_u32(&mut control, 4 + i * 4, *item);
        }
        nvapi.chamar(ID_VF_GET_CONTROL, &mut control)?;

        let base_suportada = status[36] != 0;
        let mut pontos = Vec::new();
        for i in 0..VF_PONTOS {
            if mascara[i / 32] & (1 << (i % 32)) == 0 {
                continue;
            }
            let info_item = 68 + i * 24;
            let tipo = ler_u32(&info, info_item);
            let voltage_based = info[info_item + 4];
            // Só pontos do núcleo editáveis; os demais domínios
            // (memória etc.) nunca são escritos.
            if tipo != 0 || voltage_based != 1 {
                continue;
            }
            let item = 104 + i * 348;
            let nominal_khz = ler_u32(&status, item + 4);
            let tensao_uv = ler_u32(&status, item + 8);
            let base_khz = if base_suportada {
                ler_u32(&status, item + 12)
            } else {
                nominal_khz
            };
            let offset_khz = ler_i32(&control, 68 + i * 36 + 20);
            if tensao_uv == 0 || nominal_khz == 0 {
                continue;
            }
            pontos.push(PontoVf {
                indice: i as u16,
                tensao_mv: tensao_uv / 1000,
                base_mhz: (base_khz / 1000) as i32,
                offset_mhz: offset_khz / 1000,
            });
        }
        pontos.sort_by_key(|p| (p.tensao_mv, p.indice));
        if pontos.is_empty() {
            return Err("driver não expôs pontos editáveis da curva VF".into());
        }
        Ok(CurvaBruta { mascara, pontos })
    }

    /// Escreve offsets (MHz) por índice, read-modify-write da
    /// tabela inteira preservando type/rsvd, e lê de volta.
    /// Devolve os offsets aceitos por índice.
    fn escrever_offsets(
        nvapi: &Nvapi,
        mascara: [u32; 8],
        offsets: &[(u16, i32)],
    ) -> Result<Vec<(u16, i32)>, String> {
        let mut control = vec![0u8; VF_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, VF_CONTROL_TAM));
        for (i, item) in mascara.iter().enumerate() {
            gravar_u32(&mut control, 4 + i * 4, *item);
        }
        nvapi.chamar(ID_VF_GET_CONTROL, &mut control)?;
        for (indice, offset_mhz) in offsets {
            let i = *indice as usize;
            if i >= VF_PONTOS {
                continue;
            }
            gravar_i32(
                &mut control,
                68 + i * 36 + 20,
                (*offset_mhz).clamp(-OFFSET_MAX_MHZ, OFFSET_MAX_MHZ) * 1000,
            );
        }
        nvapi.chamar(ID_VF_SET_CONTROL, &mut control)?;
        // Leitura de volta: o que o driver aceitou de verdade.
        let curva = ler_curva(nvapi)?;
        let aceitos = offsets
            .iter()
            .filter_map(|(indice, _)| {
                curva
                    .pontos
                    .iter()
                    .find(|p| p.indice == *indice)
                    .map(|p| (*indice, p.offset_mhz))
            })
            .collect();
        Ok(aceitos)
    }

    fn ler_tensao_mv(nvapi: &Nvapi) -> Option<u32> {
        // ClientVoltRailsGetStatus V1, 0x4C; tensão atual (µV) em +0x28.
        let mut buffer = vec![0u8; 0x4C];
        gravar_u32(&mut buffer, 0, versao(1, 0x4C));
        nvapi.chamar(ID_VOLT_RAILS_STATUS, &mut buffer).ok()?;
        let uv = ler_u32(&buffer, 0x28);
        if (300_000..=1_500_000).contains(&uv) {
            Some(uv / 1000)
        } else {
            None
        }
    }

    // Fans da GPU (LibreHardwareMonitor, MPL-2.0 — layouts):
    // Status V1: versão, count, 4×u64 rsvd, itens de 52 B:
    //   cooler_id, rpm, min, max, nível, 8×u32 rsvd. 32 itens.
    // Control V1: versão, rsvd, count, 8×u32 rsvd, itens de 44 B:
    //   cooler_id, nível, modo (0 auto, 1 manual), 8×u32 rsvd.
    const FAN_STATUS_TAM: usize = 8 + 32 + 32 * 52;
    const FAN_CONTROL_TAM: usize = 12 + 32 + 32 * 44;

    fn ler_fans(nvapi: &Nvapi) -> Result<Vec<FanGpu>, String> {
        let mut status = vec![0u8; FAN_STATUS_TAM];
        gravar_u32(&mut status, 0, versao(1, FAN_STATUS_TAM));
        nvapi.chamar(ID_FAN_GET_STATUS, &mut status)?;
        let quantidade = (ler_u32(&status, 4) as usize).min(32);
        let mut control = vec![0u8; FAN_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, FAN_CONTROL_TAM));
        let control_ok = nvapi.chamar(ID_FAN_GET_CONTROL, &mut control).is_ok();
        let qtd_control = if control_ok {
            (ler_u32(&control, 8) as usize).min(32)
        } else {
            0
        };
        let mut fans = Vec::new();
        for i in 0..quantidade {
            let item = 40 + i * 52;
            let id = ler_u32(&status, item);
            let rpm = ler_u32(&status, item + 4);
            let min = ler_u32(&status, item + 8);
            let max = ler_u32(&status, item + 12);
            let nivel = ler_u32(&status, item + 16);
            let mut manual = false;
            for j in 0..qtd_control {
                let citem = 44 + j * 44;
                if ler_u32(&control, citem) == id {
                    manual = ler_u32(&control, citem + 8) == 1;
                }
            }
            fans.push(FanGpu {
                id,
                rpm: Some(rpm),
                nivel_pct: if nivel <= 100 { Some(nivel) } else { None },
                min_pct: if min <= 100 { Some(min) } else { None },
                max_pct: if max <= 100 && max > 0 { Some(max) } else { None },
                manual,
            });
        }
        Ok(fans)
    }

    /// Define nível manual (%) em todos os fans, ou volta ao
    /// automático (None). Read-modify-write + leitura de volta.
    fn escrever_fans(nvapi: &Nvapi, nivel_pct: Option<u32>) -> Result<Vec<FanGpu>, String> {
        let mut control = vec![0u8; FAN_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, FAN_CONTROL_TAM));
        nvapi.chamar(ID_FAN_GET_CONTROL, &mut control)?;
        let quantidade = (ler_u32(&control, 8) as usize).min(32);
        if quantidade == 0 {
            return Err("driver não expôs controle de fan da GPU".into());
        }
        for i in 0..quantidade {
            let item = 44 + i * 44;
            match nivel_pct {
                Some(nivel) => {
                    gravar_u32(&mut control, item + 4, nivel.min(100));
                    gravar_u32(&mut control, item + 8, 1); // manual
                }
                None => {
                    gravar_u32(&mut control, item + 4, 0);
                    gravar_u32(&mut control, item + 8, 0); // auto
                }
            }
        }
        nvapi.chamar(ID_FAN_SET_CONTROL, &mut control)?;
        ler_fans(nvapi)
    }

    // ---------------- NVML (oficial, documentada) ----------------
    type NvmlRet = i32;
    struct Nvml {
        modulo: Handle,
        aparelho: usize,
        nome: Option<String>,
        driver: Option<String>,
    }
    impl Drop for Nvml {
        fn drop(&mut self) {
            if let Some(f) = simbolo::<unsafe extern "system" fn() -> NvmlRet>(
                self.modulo,
                "nvmlShutdown",
            ) {
                unsafe { f() };
            }
            unsafe { FreeLibrary(self.modulo) };
        }
    }
    impl Nvml {
        fn abrir() -> Result<Nvml, String> {
            let mut candidatos = candidatos_dll("nvml.dll");
            candidatos.push(
                r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll".to_string(),
            );
            let modulo = carregar(&candidatos)
                .ok_or("sem GPU NVIDIA — nvml.dll não encontrada")?;
            let iniciar: Option<unsafe extern "system" fn() -> NvmlRet> =
                simbolo(modulo, "nvmlInit_v2").or_else(|| simbolo(modulo, "nvmlInit"));
            let Some(iniciar) = iniciar else {
                unsafe { FreeLibrary(modulo) };
                return Err("nvml.dll sem nvmlInit".into());
            };
            if unsafe { iniciar() } != 0 {
                unsafe { FreeLibrary(modulo) };
                return Err("NVML recusou iniciar".into());
            }
            let pegar: Option<unsafe extern "system" fn(u32, *mut usize) -> NvmlRet> =
                simbolo(modulo, "nvmlDeviceGetHandleByIndex_v2")
                    .or_else(|| simbolo(modulo, "nvmlDeviceGetHandleByIndex"));
            let Some(pegar) = pegar else {
                unsafe { FreeLibrary(modulo) };
                return Err("NVML sem lista de aparelhos".into());
            };
            let mut aparelho: usize = 0;
            if unsafe { pegar(0, &mut aparelho) } != 0 || aparelho == 0 {
                unsafe { FreeLibrary(modulo) };
                return Err("NVML não achou GPU NVIDIA".into());
            }
            let nome = simbolo::<unsafe extern "system" fn(usize, *mut u8, u32) -> NvmlRet>(
                modulo,
                "nvmlDeviceGetName",
            )
            .and_then(|f| {
                let mut buffer = [0u8; 96];
                if unsafe { f(aparelho, buffer.as_mut_ptr(), 96) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(96);
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if texto.is_empty() { None } else { Some(texto) }
                } else {
                    None
                }
            });
            let driver = simbolo::<unsafe extern "system" fn(*mut u8, u32) -> NvmlRet>(
                modulo,
                "nvmlSystemGetDriverVersion",
            )
            .and_then(|f| {
                let mut buffer = [0u8; 80];
                if unsafe { f(buffer.as_mut_ptr(), 80) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(80);
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if texto.is_empty() { None } else { Some(texto) }
                } else {
                    None
                }
            });
            Ok(Nvml { modulo, aparelho, nome, driver })
        }

        fn erro_texto(&self, codigo: NvmlRet) -> String {
            if let Some(f) = simbolo::<unsafe extern "system" fn(NvmlRet) -> *const u8>(
                self.modulo,
                "nvmlErrorString",
            ) {
                let ponteiro = unsafe { f(codigo) };
                if !ponteiro.is_null() {
                    let texto = unsafe {
                        std::ffi::CStr::from_ptr(ponteiro as *const std::ffi::c_char)
                    }
                    .to_string_lossy()
                    .trim()
                    .to_string();
                    if !texto.is_empty() {
                        let dica = if codigo == 4 {
                            " (a NVIDIA pede administrador para escrita NVML; sem elevação o driver recusa)"
                        } else {
                            ""
                        };
                        return format!("driver recusou: {texto} (código {codigo}){dica}");
                    }
                }
            }
            format!("driver recusou (código NVML {codigo})")
        }

        fn ler_i32(&self, nome: &str) -> Option<i32> {
            let f: unsafe extern "system" fn(usize, *mut i32) -> NvmlRet =
                simbolo(self.modulo, nome)?;
            let mut valor: i32 = 0;
            if unsafe { f(self.aparelho, &mut valor) } == 0 {
                Some(valor)
            } else {
                None
            }
        }
        fn ler_par_i32(&self, nome: &str) -> Option<(i32, i32)> {
            let f: unsafe extern "system" fn(usize, *mut i32, *mut i32) -> NvmlRet =
                simbolo(self.modulo, nome)?;
            let (mut a, mut b) = (0i32, 0i32);
            if unsafe { f(self.aparelho, &mut a, &mut b) } == 0 {
                Some((a, b))
            } else {
                None
            }
        }
        fn ler_u32(&self, nome: &str) -> Option<u32> {
            let f: unsafe extern "system" fn(usize, *mut u32) -> NvmlRet =
                simbolo(self.modulo, nome)?;
            let mut valor: u32 = 0;
            if unsafe { f(self.aparelho, &mut valor) } == 0 {
                Some(valor)
            } else {
                None
            }
        }
        fn ler_par_u32(&self, nome: &str) -> Option<(u32, u32)> {
            let f: unsafe extern "system" fn(usize, *mut u32, *mut u32) -> NvmlRet =
                simbolo(self.modulo, nome)?;
            let (mut a, mut b) = (0u32, 0u32);
            if unsafe { f(self.aparelho, &mut a, &mut b) } == 0 {
                Some((a, b))
            } else {
                None
            }
        }
        fn escrever_i32(&self, nome: &str, valor: i32) -> Result<(), String> {
            let f: unsafe extern "system" fn(usize, i32) -> NvmlRet =
                simbolo(self.modulo, nome)
                    .ok_or_else(|| format!("driver não expõe {nome}"))?;
            let codigo = unsafe { f(self.aparelho, valor) };
            if codigo == 0 {
                Ok(())
            } else {
                Err(self.erro_texto(codigo))
            }
        }
        fn escrever_u32(&self, nome: &str, valor: u32) -> Result<(), String> {
            let f: unsafe extern "system" fn(usize, u32) -> NvmlRet =
                simbolo(self.modulo, nome)
                    .ok_or_else(|| format!("driver não expõe {nome}"))?;
            let codigo = unsafe { f(self.aparelho, valor) };
            if codigo == 0 {
                Ok(())
            } else {
                Err(self.erro_texto(codigo))
            }
        }
        fn temp_c(&self) -> Option<f64> {
            let f: unsafe extern "system" fn(usize, u32, *mut u32) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceGetTemperature")?;
            let mut temp: u32 = 0;
            if unsafe { f(self.aparelho, 0, &mut temp) } == 0 && temp <= 120 {
                Some(temp as f64)
            } else {
                None
            }
        }
        // Temp limit = limiar acústico NVML (enum documentado:
        // ACOUSTIC_MIN=4, ACOUSTIC_CURR=5, ACOUSTIC_MAX=6).
        fn temp_limiar(&self, tipo: u32) -> Option<i32> {
            let f: unsafe extern "system" fn(usize, u32, *mut i32) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceGetTemperatureThreshold")?;
            let mut valor: i32 = 0;
            if unsafe { f(self.aparelho, tipo, &mut valor) } == 0
                && (0..=120).contains(&valor)
            {
                Some(valor)
            } else {
                None
            }
        }
        fn escrever_temp_limiar(&self, valor: i32) -> Result<(), String> {
            let f: unsafe extern "system" fn(usize, u32, *mut i32) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceSetTemperatureThreshold")
                    .ok_or("driver não expõe nvmlDeviceSetTemperatureThreshold")?;
            let mut v = valor;
            let codigo = unsafe { f(self.aparelho, 5, &mut v) };
            if codigo == 0 {
                Ok(())
            } else {
                Err(self.erro_texto(codigo))
            }
        }
    }

    // ---------------- Gerenciador ----------------
    struct Interno {
        nvapi: Option<Nvapi>,
        nvml: Option<Nvml>,
        motivo: Option<String>,
        /// Curva de fan ativa (enforçada no tick).
        curva_fan: Vec<PontoFan>,
        ultimo_pct_fan: Option<u32>,
        /// Algo foi aplicado nesta sessão (para restaurar ao fechar).
        aplicado: bool,
    }

    pub struct GerenciadorTuning {
        interno: Mutex<Interno>,
    }

    // Os handles NVAPI/NVML só são usados sob o Mutex interno;
    // compartilhar o gerenciador entre threads é seguro.
    unsafe impl Send for GerenciadorTuning {}
    unsafe impl Sync for GerenciadorTuning {}

    impl GerenciadorTuning {
        pub fn novo() -> Self {
            let (nvapi, motivo_nvapi) = match Nvapi::abrir() {
                Ok(n) => (Some(n), None),
                Err(e) => (None, Some(e)),
            };
            let (nvml, motivo_nvml) = match Nvml::abrir() {
                Ok(n) => (Some(n), None),
                Err(e) => (None, Some(e)),
            };
            let motivo = if nvapi.is_none() && nvml.is_none() {
                Some(
                    motivo_nvapi
                        .or(motivo_nvml)
                        .unwrap_or_else(|| "sem GPU NVIDIA".into()),
                )
            } else {
                None
            };
            if let Some(m) = &motivo {
                crate::log(&format!("tuning GPU indisponível: {m}"));
            }
            GerenciadorTuning {
                interno: Mutex::new(Interno {
                    nvapi,
                    nvml,
                    motivo,
                    curva_fan: Vec::new(),
                    ultimo_pct_fan: None,
                    aplicado: false,
                }),
            }
        }

        fn travar(&self) -> std::sync::MutexGuard<'_, Interno> {
            match self.interno.lock() {
                Ok(g) => g,
                Err(envenenado) => envenenado.into_inner(),
            }
        }

        pub fn estado(&self) -> EstadoTuning {
            let interno = self.travar();
            let mut estado = EstadoTuning::default();
            if interno.nvapi.is_none() && interno.nvml.is_none() {
                estado.disponivel = false;
                estado.motivo = interno.motivo.clone();
                return estado;
            }
            estado.disponivel = true;
            if let Some(nvml) = &interno.nvml {
                estado.gpu_nome = nvml.nome.clone();
                estado.driver = nvml.driver.clone();
                estado.mem_offset_mhz = nvml.ler_i32("nvmlDeviceGetMemClkVfOffset");
                estado.mem_offset_faixa =
                    nvml.ler_par_i32("nvmlDeviceGetMemClkMinMaxVfOffset");
                let padrao_mw = nvml.ler_u32("nvmlDeviceGetPowerManagementDefaultLimit");
                let atual_mw = nvml.ler_u32("nvmlDeviceGetPowerManagementLimit");
                if let (Some(padrao), Some(atual)) = (padrao_mw, atual_mw) {
                    if padrao > 0 {
                        estado.power_padrao_w = Some(padrao as f64 / 1000.0);
                        estado.power_limit_pct =
                            Some((atual as f64 / padrao as f64 * 100.0).round() as i32);
                    }
                }
                if let (Some(padrao), Some((min_mw, max_mw))) = (
                    padrao_mw,
                    nvml.ler_par_u32("nvmlDeviceGetPowerManagementLimitConstraints"),
                ) {
                    if padrao > 0 {
                        estado.power_limit_faixa_pct = Some((
                            (min_mw as f64 / padrao as f64 * 100.0).round() as i32,
                            (max_mw as f64 / padrao as f64 * 100.0).round() as i32,
                        ));
                    }
                }
                estado.temp_limit_c = nvml.temp_limiar(5);
                if let (Some(min), Some(max)) = (nvml.temp_limiar(4), nvml.temp_limiar(6)) {
                    if min < max {
                        estado.temp_limit_faixa = Some((min, max));
                    }
                }
            }
            if let Some(nvapi) = &interno.nvapi {
                if estado.gpu_nome.is_none() {
                    estado.gpu_nome = nvapi.nome.clone();
                }
                match ler_curva(nvapi) {
                    Ok(curva) => estado.curva = curva.pontos,
                    Err(e) => estado.avisos.push(format!("curva VF: {e}")),
                }
                estado.tensao_mv = ler_tensao_mv(nvapi);
                match ler_fans(nvapi) {
                    Ok(fans) => estado.fans = fans,
                    Err(e) => estado.avisos.push(format!("fans da GPU: {e}")),
                }
            } else {
                estado
                    .avisos
                    .push("NVAPI indisponível: curva VF e fans da GPU fora".into());
            }
            estado
        }

        pub fn ao_vivo(&self) -> (Option<u32>, Vec<FanGpu>) {
            let interno = self.travar();
            match &interno.nvapi {
                Some(nvapi) => (ler_tensao_mv(nvapi), ler_fans(nvapi).unwrap_or_default()),
                None => (None, Vec::new()),
            }
        }

        pub fn aplicar(&self, perfil: &PerfilTuning) -> ResultadoAplicar {
            let perfil = perfil.clone().validado();
            let mut interno = self.travar();
            let mut linhas: Vec<LinhaResultado> = Vec::new();
            if interno.nvapi.is_none() && interno.nvml.is_none() {
                return ResultadoAplicar {
                    linhas: vec![LinhaResultado::erro(
                        "Tuning",
                        "aplicar".into(),
                        interno
                            .motivo
                            .clone()
                            .unwrap_or_else(|| "sem GPU NVIDIA".into()),
                    )],
                };
            }

            // 1) Curva VF + offset uniforme do núcleo (NVAPI).
            if let Some(nvapi) = &interno.nvapi {
                match ler_curva(nvapi) {
                    Ok(curva) => {
                        let editados = if perfil.curva_vf.is_empty() {
                            Ok(Vec::new())
                        } else {
                            validar_curva(&curva.pontos, &perfil.curva_vf)
                        };
                        match editados {
                            Ok(editados) => {
                                // Offset final por ponto: alvo-base
                                // nos editados, core_offset nos demais.
                                let mut offsets: Vec<(u16, i32)> = Vec::new();
                                for ponto in &curva.pontos {
                                    let offset = match editados
                                        .iter()
                                        .find(|e| e.indice == ponto.indice)
                                    {
                                        Some(e) => {
                                            e.alvo_mhz - ponto.base_mhz
                                                + perfil.core_offset_mhz
                                        }
                                        None => perfil.core_offset_mhz,
                                    };
                                    offsets.push((
                                        ponto.indice,
                                        offset.clamp(-OFFSET_MAX_MHZ, OFFSET_MAX_MHZ),
                                    ));
                                }
                                let pedido = format!(
                                    "núcleo {:+} MHz, {} ponto(s) da curva",
                                    perfil.core_offset_mhz,
                                    editados.len()
                                );
                                match escrever_offsets(nvapi, curva.mascara, &offsets) {
                                    Ok(aceitos) => {
                                        let divergentes = aceitos
                                            .iter()
                                            .filter(|(indice, aceito)| {
                                                offsets
                                                    .iter()
                                                    .find(|(i, _)| i == indice)
                                                    .map(|(_, pedido)| pedido != aceito)
                                                    .unwrap_or(false)
                                            })
                                            .count();
                                        let aceito = if divergentes == 0 {
                                            format!(
                                                "curva aceita como pedida ({} pontos relidos)",
                                                aceitos.len()
                                            )
                                        } else {
                                            format!(
                                                "driver aceitou com ajuste em {divergentes} ponto(s) (relido)"
                                            )
                                        };
                                        linhas.push(LinhaResultado::ok(
                                            "Curva VF / núcleo",
                                            pedido,
                                            aceito,
                                        ));
                                        interno.aplicado = true;
                                    }
                                    Err(e) => linhas.push(LinhaResultado::erro(
                                        "Curva VF / núcleo",
                                        pedido,
                                        e,
                                    )),
                                }
                            }
                            Err(e) => linhas.push(LinhaResultado::erro(
                                "Curva VF / núcleo",
                                "curva editada".into(),
                                e,
                            )),
                        }
                    }
                    Err(e) => linhas.push(LinhaResultado::erro(
                        "Curva VF / núcleo",
                        format!("núcleo {:+} MHz", perfil.core_offset_mhz),
                        e,
                    )),
                }
            }

            // 2) Memória, power e temp limit (NVML oficial).
            let mut aplicado_nvml = false;
            if let Some(nvml) = &interno.nvml {
                if let Some(mem) = perfil.mem_offset_mhz {
                    let faixa = nvml.ler_par_i32("nvmlDeviceGetMemClkMinMaxVfOffset");
                    let alvo = prender_faixa(mem, faixa);
                    let pedido = format!("memória {alvo:+} MHz");
                    match nvml.escrever_i32("nvmlDeviceSetMemClkVfOffset", alvo) {
                        Ok(()) => {
                            let aceito = nvml
                                .ler_i32("nvmlDeviceGetMemClkVfOffset")
                                .map(|v| format!("{v:+} MHz (relido)"))
                                .unwrap_or_else(|| "sem leitura de volta".into());
                            linhas.push(LinhaResultado::ok("Memória", pedido, aceito));
                            aplicado_nvml = true;
                        }
                        Err(e) => {
                            linhas.push(LinhaResultado::erro("Memória", pedido, e))
                        }
                    }
                }
                if let Some(pct) = perfil.power_limit_pct {
                    let padrao_mw =
                        nvml.ler_u32("nvmlDeviceGetPowerManagementDefaultLimit");
                    match padrao_mw {
                        Some(padrao) if padrao > 0 => {
                            let faixa = nvml
                                .ler_par_u32("nvmlDeviceGetPowerManagementLimitConstraints")
                                .map(|(min, max)| {
                                    (
                                        (min as f64 / padrao as f64 * 100.0).round() as i32,
                                        (max as f64 / padrao as f64 * 100.0).round() as i32,
                                    )
                                });
                            let alvo_pct = prender_faixa(pct, faixa);
                            let alvo_mw =
                                (padrao as f64 * alvo_pct as f64 / 100.0).round() as u32;
                            let pedido = format!(
                                "power limit {alvo_pct}% ({:.0} W)",
                                alvo_mw as f64 / 1000.0
                            );
                            match nvml
                                .escrever_u32("nvmlDeviceSetPowerManagementLimit", alvo_mw)
                            {
                                Ok(()) => {
                                    let aceito = nvml
                                        .ler_u32("nvmlDeviceGetPowerManagementLimit")
                                        .map(|mw| {
                                            format!(
                                                "{}% ({:.0} W, relido)",
                                                (mw as f64 / padrao as f64 * 100.0)
                                                    .round() as i32,
                                                mw as f64 / 1000.0
                                            )
                                        })
                                        .unwrap_or_else(|| "sem leitura de volta".into());
                                    linhas.push(LinhaResultado::ok(
                                        "Power limit",
                                        pedido,
                                        aceito,
                                    ));
                                    aplicado_nvml = true;
                                }
                                Err(e) => linhas.push(LinhaResultado::erro(
                                    "Power limit",
                                    pedido,
                                    e,
                                )),
                            }
                        }
                        _ => linhas.push(LinhaResultado::erro(
                            "Power limit",
                            format!("{pct}%"),
                            "driver não expôs o power limit padrão".into(),
                        )),
                    }
                }
                if let Some(temp) = perfil.temp_limit_c {
                    let faixa = match (nvml.temp_limiar(4), nvml.temp_limiar(6)) {
                        (Some(min), Some(max)) if min < max => Some((min, max)),
                        _ => None,
                    };
                    let alvo = prender_faixa(temp, faixa);
                    let pedido = format!("temp limit {alvo} °C");
                    match nvml.escrever_temp_limiar(alvo) {
                        Ok(()) => {
                            let aceito = nvml
                                .temp_limiar(5)
                                .map(|v| format!("{v} °C (relido)"))
                                .unwrap_or_else(|| "sem leitura de volta".into());
                            linhas.push(LinhaResultado::ok("Temp limit", pedido, aceito));
                            aplicado_nvml = true;
                        }
                        Err(e) => {
                            linhas.push(LinhaResultado::erro("Temp limit", pedido, e))
                        }
                    }
                }
            }

            if aplicado_nvml {
                interno.aplicado = true;
            }

            // 3) Fan da GPU: curva > manual fixo > automático.
            interno.curva_fan = perfil.curva_fan.clone();
            interno.ultimo_pct_fan = None;
            if let Some(nvapi) = &interno.nvapi {
                if !perfil.curva_fan.is_empty() {
                    let temp = interno
                        .nvml
                        .as_ref()
                        .and_then(|n| n.temp_c())
                        .unwrap_or(60.0);
                    let pct = pct_fan_para_temp(&perfil.curva_fan, temp) as u32;
                    let pedido = format!(
                        "curva de fan ativa (agora {pct}% a {temp:.0} °C)"
                    );
                    match escrever_fans(nvapi, Some(pct)) {
                        Ok(fans) => {
                            interno.ultimo_pct_fan = Some(pct);
                            interno.aplicado = true;
                            let aceito = fans
                                .iter()
                                .map(|f| {
                                    format!(
                                        "fan {}: {}%{}",
                                        f.id,
                                        f.nivel_pct
                                            .map(|n| n.to_string())
                                            .unwrap_or_else(|| "sem leitura".into()),
                                        if f.manual { " manual" } else { "" }
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(", ");
                            linhas.push(LinhaResultado::ok("Fan GPU", pedido, aceito));
                        }
                        Err(e) => {
                            interno.curva_fan.clear();
                            linhas.push(LinhaResultado::erro("Fan GPU", pedido, e));
                        }
                    }
                } else if let Some(manual) = perfil.fan_manual_pct {
                    let pedido = format!("fan manual {manual}%");
                    match escrever_fans(nvapi, Some(manual as u32)) {
                        Ok(fans) => {
                            interno.aplicado = true;
                            let aceito = fans
                                .iter()
                                .map(|f| {
                                    format!(
                                        "fan {}: {}%{}",
                                        f.id,
                                        f.nivel_pct
                                            .map(|n| n.to_string())
                                            .unwrap_or_else(|| "sem leitura".into()),
                                        if f.manual { " manual" } else { "" }
                                    )
                                })
                                .collect::<Vec<_>>()
                                .join(", ");
                            linhas.push(LinhaResultado::ok("Fan GPU", pedido, aceito));
                        }
                        Err(e) => {
                            linhas.push(LinhaResultado::erro("Fan GPU", pedido, e))
                        }
                    }
                } else {
                    // Automático: só escreve se algum fan estiver manual.
                    let algum_manual = ler_fans(nvapi)
                        .map(|fans| fans.iter().any(|f| f.manual))
                        .unwrap_or(false);
                    if algum_manual {
                        match escrever_fans(nvapi, None) {
                            Ok(_) => linhas.push(LinhaResultado::ok(
                                "Fan GPU",
                                "automático".into(),
                                "automático (relido)".into(),
                            )),
                            Err(e) => linhas.push(LinhaResultado::erro(
                                "Fan GPU",
                                "automático".into(),
                                e,
                            )),
                        }
                    }
                }
            }

            for linha in &linhas {
                crate::log(&format!(
                    "tuning {}: pedido={} aceito={:?} erro={:?}",
                    linha.funcao, linha.pedido, linha.aceito, linha.erro
                ));
            }
            ResultadoAplicar { linhas }
        }

        pub fn reset(&self) -> ResultadoAplicar {
            self.aplicar(&PerfilTuning::padrao("padrão da placa"))
        }

        /// Tick de 1 s: enforça a curva de fan (com failsafe).
        pub fn tick_fan(&self) {
            let mut interno = self.travar();
            if interno.curva_fan.is_empty() {
                return;
            }
            let Some(temp) = interno.nvml.as_ref().and_then(|n| n.temp_c()) else {
                return;
            };
            let pct = pct_fan_para_temp(&interno.curva_fan, temp) as u32;
            if interno.ultimo_pct_fan == Some(pct) {
                return;
            }
            if let Some(nvapi) = &interno.nvapi {
                match escrever_fans(nvapi, Some(pct)) {
                    Ok(_) => {
                        interno.ultimo_pct_fan = Some(pct);
                        if temp >= 95.0 {
                            crate::log(
                                "tuning fan GPU: failsafe 95 °C, fan em 100%",
                            );
                        }
                    }
                    Err(e) => {
                        crate::log(&format!("tuning fan GPU: {e}"));
                        interno.curva_fan.clear();
                    }
                }
            }
        }

        /// Fechar o programa: volta tudo ao padrão (se algo foi
        /// aplicado nesta sessão). Melhor esforço, com log.
        pub fn restaurar_ao_fechar(&self) {
            let aplicado = self.travar().aplicado;
            if !aplicado {
                return;
            }
            crate::log("tuning: restaurando padrão da placa ao fechar");
            let resultado = self.reset();
            for linha in &resultado.linhas {
                if let Some(erro) = &linha.erro {
                    crate::log(&format!(
                        "tuning restaurar {}: {erro}",
                        linha.funcao
                    ));
                }
            }
        }
    }
}

#[cfg(windows)]
pub use win::GerenciadorTuning;

#[cfg(test)]
mod testes {
    use super::*;

    fn curva_exemplo() -> Vec<PontoVf> {
        (0..10)
            .map(|i| PontoVf {
                indice: i as u16,
                tensao_mv: 700 + i as u32 * 50,
                base_mhz: 1500 + i as i32 * 150,
                offset_mhz: 0,
            })
            .collect()
    }

    #[test]
    fn curva_prende_e_arredonda() {
        let curva = curva_exemplo();
        let resultado = validar_curva(
            &curva,
            &[PontoEditado { indice: 5, alvo_mhz: 99999 }],
        )
        .unwrap();
        // Teto: base 2250 + 1000, passo de 15.
        assert_eq!(resultado[0].alvo_mhz, 3255);
        let resultado = validar_curva(
            &curva,
            &[PontoEditado { indice: 5, alvo_mhz: 2707 }],
        )
        .unwrap();
        assert_eq!(resultado[0].alvo_mhz, 2700);
    }

    #[test]
    fn curva_monotonica_levanta_seguintes() {
        let curva = curva_exemplo();
        // Ponto 3 (850 mV) sobe acima dos seguintes: eles sobem junto.
        let resultado = validar_curva(
            &curva,
            &[PontoEditado { indice: 3, alvo_mhz: 2700 }],
        )
        .unwrap();
        assert!(resultado.iter().all(|p| p.alvo_mhz >= 2700));
        assert!(resultado.len() > 1);
    }

    #[test]
    fn curva_ponto_inexistente_recusa() {
        let curva = curva_exemplo();
        assert!(validar_curva(
            &curva,
            &[PontoEditado { indice: 99, alvo_mhz: 2000 }]
        )
        .is_err());
    }

    #[test]
    fn lock_achata_a_partir_do_ponto() {
        let curva = curva_exemplo();
        let resultado = achatar_a_partir_de(&curva, 6, 2700).unwrap();
        assert_eq!(resultado.len(), 4);
        assert!(resultado.iter().all(|p| p.alvo_mhz == 2700));
        assert!(resultado.iter().all(|p| p.indice >= 6));
    }

    #[test]
    fn fan_curva_monotonica_e_failsafe() {
        let curva = validar_curva_fan(
            &[
                PontoFan { temp_c: 80, pct: 50 },
                PontoFan { temp_c: 40, pct: 60 },
                PontoFan { temp_c: 60, pct: 30 },
            ],
            30,
            100,
        )
        .unwrap();
        assert_eq!(curva[0].temp_c, 40);
        assert!(curva.windows(2).all(|p| p[1].pct >= p[0].pct));
        assert_eq!(pct_fan_para_temp(&curva, 96.0), 100);
        assert_eq!(pct_fan_para_temp(&curva_fan_padrao(), 20.0), 30);
        let meio = pct_fan_para_temp(&curva_fan_padrao(), 70.0);
        assert!((55..=70).contains(&meio));
    }

    #[test]
    fn perfil_serializa_e_valida() {
        let perfil = PerfilTuning {
            nome: "  Undervolt 900mV  ".into(),
            core_offset_mhz: 5000,
            mem_offset_mhz: Some(800),
            power_limit_pct: Some(110),
            temp_limit_c: Some(83),
            fan_manual_pct: None,
            curva_fan: curva_fan_padrao(),
            curva_vf: vec![PontoEditado { indice: 80, alvo_mhz: 2700 }],
        }
        .validado();
        assert_eq!(perfil.nome, "Undervolt 900mV");
        assert_eq!(perfil.core_offset_mhz, OFFSET_MAX_MHZ);
        let json = serde_json::to_string(&perfil).unwrap();
        let volta: PerfilTuning = serde_json::from_str(&json).unwrap();
        assert_eq!(volta, perfil);
    }

    #[test]
    fn config_padrao_segura() {
        let config = TuningConfig::default().validada();
        assert_eq!(config.perfis.len(), 5);
        assert!(config.aplicar_ao_abrir.is_none());
        assert!(!config.manter_ao_fechar);
        assert!(!config.aviso_aceito);
        // dados.json antigo sem o campo tuning: padrão seguro.
        let antiga: TuningConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(antiga.validada().perfis.len(), 5);
    }

    #[test]
    fn prender_faixa_da_placa() {
        assert_eq!(prender_faixa(120, Some((50, 110))), 110);
        assert_eq!(prender_faixa(40, Some((50, 110))), 50);
        assert_eq!(prender_faixa(90, None), 90);
    }
}
