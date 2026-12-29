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
//!   read-modify-write com leitura de volta, sanidade do layout
//!   antes de escrever, e recusa do driver vira erro visível,
//!   nunca sucesso fingido.
//! - Offset de memória, power limit e temp limit: NVML oficial
//!   (documentada). A NVIDIA diz que escrita NVML pede admin;
//!   sem elevação o driver pode recusar — o erro aparece na
//!   página com o código, e o resto continua funcionando.
//! - Offset do núcleo: deslocamento uniforme sobre os pontos da
//!   curva VF (o mesmo efeito do "core clock" do Afterburner),
//!   somado aos offsets da curva ao aplicar.
//!
//! Proteções (B6, ajustado na 0.9.4 para uso próprio): faixa
//! lida da placa manda; quando o driver GeForce não expõe
//! MinMax de memória nem limiares acústicos do temp limit,
//! usa faixa conservadora documentada na tela (memória
//! -1000..+2000 MHz, temp limit 65..90 °C) e a recusa do
//! driver na escrita vira erro visível; power sem faixa lida
//! continua desabilitado; fan
//! sem min/max lidos não aceita nível manual/curva); core offset
//! sem faixa lida do driver fica no teto conservador documentado
//! em `CORE_OFFSET_MAX_MHZ`; curva final validada já com core
//! offset + clamp (monotonicidade e lock sobre o que será
//! escrito, arredondamento nunca fura o teto); sem leitura de
//! temperatura não aplica curva/manual de fan e o tick volta ao
//! automático; leitura acima de 120 °C é emergência (100%),
//! nunca "sem leitura"; failsafe a 95 °C → 100% também no fan
//! manual fixo, com piso de 20% salvo marca explícita
//! (`fan_abaixo_do_piso`); erro de escrita no tick tem retry com
//! backoff curto e, persistindo, volta ao automático avisando —
//! nunca apaga a curva desistindo com fan manual baixo; reset e
//! fechar restauram tudo que foi mexido, incluindo temp limit
//! (original guardado ao primeiro aplicar); escrita parcial
//! marca `aplicado` mesmo com leitura de volta falha; leitura
//! de volta honesta (0 pontos VF relidos = erro, fan confere
//! nível/modo relidos, subsistema ausente gera linha de erro e
//! não grava curva como ativa); NVAPI e NVML só escrevem casados
//! na mesma GPU (PCI exato, PCI só-bus único, ou GPU única dos
//! dois lados com mesmo nome/device id — método e valores crus
//! no log); DLLs só da System32 via
//! `LoadLibraryExW` + `LOAD_LIBRARY_SEARCH_SYSTEM32` com caminho
//! de `GetSystemDirectoryW` (nada de nome puro nem `%SystemRoot%`).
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

/// Teto de offset por ponto da curva VF (MHz). A faixa real vem
/// da tabela lida da placa; este teto é o guarda-corpo contra
/// digitação catastrófica (ex.: 27970 em vez de 2797).
pub const OFFSET_MAX_MHZ: i32 = 1000;
/// Passo de frequência que a NVIDIA usa na curva.
pub const PASSO_MHZ: i32 = 15;
/// Faixa conservadora do offset uniforme do núcleo quando o
/// driver não expõe MinMax dele (não expõe nas APIs usadas aqui).
/// Documentado de propósito: +250 MHz já é overclock forte numa
/// placa atual; acima disso o caminho é editar a curva VF ponto
/// a ponto, onde a tabela lida limita cada ponto. O piso -500
/// cobre underclock/undervolt sem desligar a placa. Pedido fora
/// da faixa é preso nela e a linha do Aplicar mostra o preso.
pub const CORE_OFFSET_MIN_MHZ: i32 = -500;
pub const CORE_OFFSET_MAX_MHZ: i32 = 250;
/// Piso do fan da GPU (%): manual/curva abaixo disso só com a
/// marca explícita `fan_abaixo_do_piso` no perfil.
pub const FAN_PISO_PCT: i32 = 20;
/// Failsafe duro do fan: nesta temperatura ou acima, 100%.
pub const FAN_FAILSAFE_TEMP_C: f64 = 95.0;
/// Acima disto a leitura é emergência (100%), nunca descartada
/// como "sem leitura" — o failsafe não desliga no extremo.
pub const TEMP_EMERGENCIA_C: f64 = 120.0;
/// Teto de plausibilidade da leitura de temperatura: acima
/// disto é lixo de sensor/driver, tratado como sem leitura
/// (tick volta ao automático). 121–200 °C é emergência real.
pub const TEMP_LEITURA_MAX_C: u32 = 200;
/// Limites duros que cruzam com a faixa lida da placa: faixa
/// lida fora disto é lixo de layout e o controle desabilita.
pub const MEM_OFFSET_LIMITES_MHZ: (i32, i32) = (-2000, 4000);
pub const POWER_LIMIT_LIMITES_PCT: (i32, i32) = (30, 150);
pub const TEMP_LIMIT_LIMITES_C: (i32, i32) = (50, 100);
/// Faixas conservadoras (0.9.4, uso próprio) quando o driver
/// GeForce não expõe MinMax: na RTX 5060/driver 621.61 o
/// `nvmlDeviceGetMemClkMinMaxVfOffset` e os limiares acústicos
/// (ACOUSTIC_MIN/MAX) não vêm, e desabilitar tudo por isso
/// matava o tuning. Não é limite inventado da placa: é teto
/// nosso, dito na tela; o driver ainda pode recusar/prender
/// na escrita e o erro aparece. Memória +2000 já é OC forte;
/// temp limit 90 °C fica abaixo do slowdown típico.
pub const MEM_OFFSET_CONSERVADOR_MHZ: (i32, i32) = (-1000, 2000);
pub const TEMP_LIMIT_CONSERVADOR_C: (i32, i32) = (65, 90);

/// Faixa utilizável: a lida da placa se existir; senão a
/// conservadora documentada. Devolve (faixa, veio_da_placa).
pub fn faixa_ou_conservadora(
    lida: Option<(i32, i32)>,
    conservadora: (i32, i32),
) -> ((i32, i32), bool) {
    match lida {
        Some(f) if f.0 <= f.1 => (f, true),
        _ => (conservadora, false),
    }
}
/// Políticas térmicas NVAPI (0.9.6, parser corrigido na
/// 0.9.7): é o caminho que as ferramentas de OC usam para o
/// temp limit — o limiar acústico do NVML não responde no
/// GeForce/driver 621.61 (nem elevado, print 0.9.5) e o SDK
/// NVAPI público não tem setter de temp limit. IDs/layouts
/// são fatos publicados pela comunidade (NvAPIWrapper
/// LGPL-3.0 e NVFC — só os números, código nosso):
/// ClientThermalPoliciesGetInfo 0xD258BB5, GetStatus
/// 0xE9C425A1, SetStatus 0x34C0B13D. Só existe layout V2
/// publicado: Info (104 B) versão u32, flags u32 em +4
/// (NÃO é count — era o bug da 0.9.6: exigíamos 1..=4 nesse
/// campo e o driver devolveu sucesso com flags fora disso,
/// print 22:18 info/status Some(0)), entradas de 24 B em +8
/// (controller, desconhecido, min/default/max em °C×256,
/// flags). Status (56 B): versão, count u32 em +4, entradas
/// de 12 B em +8 (controller, alvo °C×256, flags/pstate).
/// Controller GPU_INTERNAL = 1. O pareamento info×status é
/// pelo mesmo índice (como o NVFC faz), com preferência ao
/// controlador GPU; entrada única plausível vale mesmo com
/// outro controlador. Plausível = 40..=110 °C.
pub const TERMICA_INFO_TAM: usize = 104;
pub const TERMICA_STATUS_TAM: usize = 56;
pub const TERMICA_CONTROLADOR_GPU: i32 = 1;
pub const TERMICA_PLAUSIVEL_C: (i32, i32) = (40, 110);

fn ler_i32_puro(buffer: &[u8], offset: usize) -> Option<i32> {
    buffer
        .get(offset..offset + 4)
        .map(|b| i32::from_le_bytes(b.try_into().unwrap_or([0; 4])))
}

fn graus256(cru: i32) -> i32 {
    cru >> 8
}

fn plausivel_c(valor: i32) -> bool {
    (TERMICA_PLAUSIVEL_C.0..=TERMICA_PLAUSIVEL_C.1).contains(&valor)
}

/// Entrada do Info: (controller, min, default, max) em °C.
fn entrada_info(info: &[u8], i: usize) -> Option<(i32, i32, i32, i32)> {
    let base = 8 + i * 24;
    Some((
        ler_i32_puro(info, base)?,
        graus256(ler_i32_puro(info, base + 8)?),
        graus256(ler_i32_puro(info, base + 12)?),
        graus256(ler_i32_puro(info, base + 16)?),
    ))
}

/// Entrada do Status: (controller, alvo °C).
fn entrada_status(status: &[u8], i: usize) -> Option<(i32, i32)> {
    let base = 8 + i * 12;
    Some((
        ler_i32_puro(status, base)?,
        graus256(ler_i32_puro(status, base + 4)?),
    ))
}

fn info_plausivel(e: &(i32, i32, i32, i32)) -> bool {
    plausivel_c(e.1) && plausivel_c(e.3) && e.1 <= e.3
}

fn status_plausivel(e: &(i32, i32)) -> bool {
    plausivel_c(e.1)
}

/// Índice da entrada do temp limit, pareando info×status:
/// 1) mesmo índice com controlador GPU nos dois e plausível;
/// 2) controlador GPU no status com info plausível no mesmo
///    índice; 3) mesmo controlador nos dois, plausível;
/// 4) entrada plausível única dos dois lados (mesmo índice
///    ou não). Sem pareamento plausível = None.
pub fn indice_entrada_termica(info: &[u8], status: &[u8]) -> Option<usize> {
    if info.len() < TERMICA_INFO_TAM || status.len() < TERMICA_STATUS_TAM {
        return None;
    }
    let infos: Vec<Option<(i32, i32, i32, i32)>> =
        (0..4).map(|i| entrada_info(info, i)).collect();
    let count_status = ler_i32_puro(status, 4).unwrap_or(0);
    let n_status = if (1..=4).contains(&count_status) {
        count_status as usize
    } else {
        4
    };
    let statuses: Vec<Option<(i32, i32)>> =
        (0..n_status).map(|i| entrada_status(status, i)).collect();
    let par_ok = |i: usize, j: usize| -> bool {
        match (infos.get(i).copied().flatten(), statuses.get(j).copied().flatten()) {
            (Some(inf), Some(st)) => info_plausivel(&inf) && status_plausivel(&st),
            _ => false,
        }
    };
    // 1) GPU nos dois, mesmo índice.
    for i in 0..n_status {
        if par_ok(i, i)
            && infos[i].map(|e| e.0) == Some(TERMICA_CONTROLADOR_GPU)
            && statuses[i].map(|e| e.0) == Some(TERMICA_CONTROLADOR_GPU)
        {
            return Some(i);
        }
    }
    // 2) GPU no status, info plausível no mesmo índice.
    for i in 0..n_status {
        if par_ok(i, i) && statuses[i].map(|e| e.0) == Some(TERMICA_CONTROLADOR_GPU) {
            return Some(i);
        }
    }
    // 3) Mesmo controlador, mesmo índice.
    for i in 0..n_status {
        if par_ok(i, i) && infos[i].map(|e| e.0) == statuses[i].map(|e| e.0) {
            return Some(i);
        }
    }
    // 4) Única entrada plausível de cada lado.
    let infos_ok: Vec<usize> = (0..4)
        .filter(|&i| infos[i].map(|e| info_plausivel(&e)).unwrap_or(false))
        .collect();
    let status_ok: Vec<usize> = (0..n_status)
        .filter(|&i| statuses[i].map(|e| status_plausivel(&e)).unwrap_or(false))
        .collect();
    if infos_ok.len() == 1 && status_ok.len() == 1 {
        return Some(status_ok[0]);
    }
    None
}

/// (atual °C, faixa °C) das políticas térmicas. A faixa é a
/// do Info pareado, presa aos limites duros; se o Info
/// pareado não for o do mesmo índice, usa o único plausível.
pub fn temp_limit_de_politicas(info: &[u8], status: &[u8]) -> Option<(i32, (i32, i32))> {
    let idx = indice_entrada_termica(info, status)?;
    let atual = entrada_status(status, idx)?.1;
    let faixa_info = entrada_info(info, idx)
        .filter(|e| info_plausivel(e))
        .or_else(|| {
            let ok: Vec<_> = (0..4)
                .filter_map(|i| entrada_info(info, i))
                .filter(|e| info_plausivel(e))
                .collect();
            if ok.len() == 1 { ok.first().copied() } else { None }
        })?;
    let faixa = faixa_efetiva(Some((faixa_info.1, faixa_info.3)), TEMP_LIMIT_LIMITES_C)?;
    if plausivel_c(atual) {
        Some((atual, faixa))
    } else {
        None
    }
}

/// Resumo cru das políticas para o log (diagnóstico quando o
/// parser recusar de novo): versão/flags/count e as 4
/// entradas dos dois buffers, valores já em °C.
pub fn resumo_politicas_cru(info: &[u8], status: &[u8]) -> String {
    let mut partes = vec![format!(
        "info versao={:#010x} flags={:#010x}",
        ler_i32_puro(info, 0).unwrap_or(0) as u32,
        ler_i32_puro(info, 4).unwrap_or(0) as u32
    )];
    for i in 0..4 {
        if let Some((c, min, def, max)) = entrada_info(info, i) {
            partes.push(format!("info[{i}] ctrl={c} min={min} def={def} max={max}"));
        }
    }
    partes.push(format!(
        "status versao={:#010x} count={}",
        ler_i32_puro(status, 0).unwrap_or(0) as u32,
        ler_i32_puro(status, 4).unwrap_or(0)
    ));
    for i in 0..4 {
        if let Some((c, alvo)) = entrada_status(status, i) {
            partes.push(format!("status[{i}] ctrl={c} alvo={alvo}"));
        }
    }
    partes.join("; ")
}

/// Grava o alvo (°C×256) na entrada pareada do buffer de
/// status lido (RMW: count, flags/pstate e demais entradas
/// intactos). False se não houver pareamento plausível.
pub fn gravar_alvo_termico(info: &[u8], status: &mut [u8], alvo_c: i32) -> bool {
    let idx = match indice_entrada_termica(info, status) {
        Some(i) => i,
        None => return false,
    };
    let base = 8 + idx * 12;
    status[base + 4..base + 8].copy_from_slice(&(alvo_c * 256).to_le_bytes());
    true
}

/// Falhas seguidas de escrita no tick do fan antes de desistir
/// do modo manual/curva e voltar ao automático (com aviso).
pub const FAN_TICK_MAX_FALHAS: u32 = 5;

pub fn arredondar_passo(mhz: i32) -> i32 {
    ((mhz as f64) / PASSO_MHZ as f64).round() as i32 * PASSO_MHZ
}

/// Arredonda ao passo sem furar piso nem teto: se o arredondamento
/// comum passaria do teto, desce um passo; se ficaria abaixo do
/// piso, sobe um passo. `None` quando nenhum múltiplo do passo
/// cabe na faixa (aí quem chama recusa, não inventa).
pub fn arredondar_dentro(valor: i32, piso: i32, teto: i32) -> Option<i32> {
    if piso > teto {
        return None;
    }
    let preso = valor.clamp(piso, teto);
    // Múltiplos do passo que cabem na faixa: o de baixo e o de
    // cima do valor preso; escolhe o mais perto (empate, o de
    // cima, como o arredondamento comum).
    let abaixo = (preso / PASSO_MHZ) * PASSO_MHZ;
    let acima = abaixo + PASSO_MHZ;
    let candidatos: Vec<i32> = [abaixo, acima]
        .into_iter()
        .filter(|c| *c >= piso && *c <= teto)
        .collect();
    candidatos
        .into_iter()
        .min_by_key(|c| ((c - preso).abs(), -*c))
}

/// Limites de frequência de um ponto: ±OFFSET_MAX_MHZ da base,
/// sem passar do máximo da tabela + OFFSET_MAX_MHZ nem descer
/// abaixo do mínimo da tabela (ou da própria base, o menor).
fn limites_ponto(ponto: &PontoVf, freq_min: i32, freq_max: i32) -> (i32, i32) {
    let teto = (ponto.base_mhz + OFFSET_MAX_MHZ).min(freq_max + OFFSET_MAX_MHZ);
    let piso = (ponto.base_mhz - OFFSET_MAX_MHZ)
        .max(freq_min.min(ponto.base_mhz))
        .max(1);
    (piso, teto.max(piso))
}

/// Impõe, sobre os alvos finais (ordenada por tensão), nesta
/// ordem: limites por ponto com arredondamento dentro da faixa,
/// achatamento de sequências editadas com o mesmo alvo pedido
/// (o lock continua achatado depois do clamp), monotonicidade
/// subindo quem segue (sem furar o teto dele) e descendo quem
/// precede (sem furar o piso dele; se nem assim couber, erro —
/// recusar é melhor que escrever curva quebrada).
fn impor_finais(
    ordenada: &[PontoVf],
    alvos: &mut [i32],
    pedidos: &[Option<i32>],
) -> Result<(), String> {
    let freq_min = ordenada.iter().map(|p| p.base_mhz).min().unwrap_or(0);
    let freq_max = ordenada.iter().map(|p| p.base_mhz).max().unwrap_or(0);
    let limites: Vec<(i32, i32)> = ordenada
        .iter()
        .map(|p| limites_ponto(p, freq_min, freq_max))
        .collect();
    for (alvo, (piso, teto)) in alvos.iter_mut().zip(&limites) {
        *alvo = arredondar_dentro(*alvo, *piso, *teto).ok_or_else(|| {
            "curva VF sem frequência válida dentro dos limites da placa".to_string()
        })?;
    }
    // Lock: sequência de pontos editados com o mesmo alvo pedido
    // termina achatada no nível alcançável por todos eles.
    let mut i = 0;
    while i < alvos.len() {
        if let Some(pedido) = pedidos[i] {
            let mut j = i + 1;
            while j < alvos.len() && pedidos[j] == Some(pedido) {
                j += 1;
            }
            if j - i >= 2 {
                let piso_run = limites[i..j].iter().map(|(p, _)| *p).max().unwrap_or(1);
                let teto_run = limites[i..j]
                    .iter()
                    .map(|(_, t)| *t)
                    .min()
                    .unwrap_or(piso_run);
                let menor = *alvos[i..j].iter().min().unwrap_or(&pedido);
                // Erro detalhado (0.9.8): qual ponto impõe o
                // piso/teto da faixa comum e qual a frequência
                // mínima aceitável p/ achatar a partir daqui —
                // mensagem genérica não ajuda a corrigir o lock.
                let nivel = arredondar_dentro(menor, piso_run, teto_run)
                    .ok_or_else(|| {
                        let pos_piso = (i..j)
                            .max_by_key(|&k| limites[k].0)
                            .unwrap_or(i);
                        let pos_teto = (i..j)
                            .min_by_key(|&k| limites[k].1)
                            .unwrap_or(i);
                        format!(
                            "lock da curva VF não cabe nos limites da placa: pedido {pedido} MHz nos pontos {}..{} ({}..{} mV), faixa comum {piso_run}..{teto_run} MHz — piso imposto pelo ponto {} (base {} MHz, piso {} MHz), teto pelo ponto {} (base {} MHz, teto {} MHz); frequência mínima aceitável p/ achatar aqui: {piso_run} MHz",
                            ordenada[i].indice,
                            ordenada[j - 1].indice,
                            ordenada[i].tensao_mv,
                            ordenada[j - 1].tensao_mv,
                            ordenada[pos_piso].indice,
                            ordenada[pos_piso].base_mhz,
                            limites[pos_piso].0,
                            ordenada[pos_teto].indice,
                            ordenada[pos_teto].base_mhz,
                            limites[pos_teto].1,
                        )
                    })?;
                for alvo in &mut alvos[i..j] {
                    *alvo = nivel;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    // Monotônica subindo: quem segue sobe até o anterior, preso
    // ao próprio teto (arredondado para dentro).
    for i in 1..alvos.len() {
        if alvos[i] < alvos[i - 1] {
            let (piso, teto) = limites[i];
            alvos[i] = arredondar_dentro(alvos[i - 1], piso, teto)
                .ok_or_else(|| "curva VF monotônica não cabe na placa".to_string())?;
        }
    }
    // Monotônica descendo: se o teto de quem segue segurou a
    // subida, quem precede desce até ele (lock achata junto,
    // porque a descida propaga pela sequência inteira).
    for i in (0..alvos.len().saturating_sub(1)).rev() {
        if alvos[i] > alvos[i + 1] {
            if alvos[i + 1] < limites[i].0 {
                return Err(
                    "curva VF impossível: ponto precisa descer abaixo do piso da placa"
                        .into(),
                );
            }
            alvos[i] = alvos[i + 1];
        }
    }
    if alvos.windows(2).any(|par| par[1] < par[0]) {
        return Err("curva VF final não ficou monotônica — escrita recusada".into());
    }
    Ok(())
}

/// Valida e prende os pontos editados contra a curva lida:
/// índice precisa existir, alvo preso aos limites do ponto,
/// arredondado ao passo sem furar o teto e monotônico
/// não-decrescente com a tensão sobre a curva inteira (ponto
/// não editado mexido pela regra entra na lista devolvida,
/// porque aplicar sem ele quebraria a curva). Sequência
/// editada com o mesmo alvo (lock) sai achatada.
pub fn validar_curva(
    curva: &[PontoVf],
    editados: &[PontoEditado],
) -> Result<Vec<PontoEditado>, String> {
    if curva.is_empty() {
        return Err("curva da placa vazia — nada para editar".into());
    }
    let mut ordenada: Vec<PontoVf> = curva.to_vec();
    ordenada.sort_by_key(|p| (p.tensao_mv, p.indice));
    let mut alvos: Vec<i32> = ordenada.iter().map(|p| p.atual_mhz()).collect();
    let mut pedidos: Vec<Option<i32>> = vec![None; ordenada.len()];
    for editado in editados {
        let Some(pos) = ordenada.iter().position(|p| p.indice == editado.indice)
        else {
            return Err(format!(
                "ponto {} não existe na curva lida da placa",
                editado.indice
            ));
        };
        alvos[pos] = editado.alvo_mhz;
        pedidos[pos] = Some(editado.alvo_mhz);
    }
    impor_finais(&ordenada, &mut alvos, &pedidos)?;
    let mut resultado: Vec<PontoEditado> = Vec::new();
    for (pos, ponto) in ordenada.iter().enumerate() {
        if pedidos[pos].is_some() || alvos[pos] != ponto.atual_mhz() {
            resultado.push(PontoEditado {
                indice: ponto.indice,
                alvo_mhz: alvos[pos],
            });
        }
    }
    resultado.sort_by_key(|p| p.indice);
    resultado.dedup_by_key(|p| p.indice);
    Ok(resultado)
}

/// Offsets finais prontos para escrever: curva validada já com
/// o core offset somado e o clamp aplicado. Monotonicidade e
/// lock valem sobre estes valores, não sobre o alvo
/// intermediário — somar o core depois da validação desfazia
/// o lock quando o clamp cortava pontos em alturas diferentes.
#[derive(Debug, Clone, PartialEq)]
pub struct OffsetsFinais {
    /// (índice, offset MHz) de todos os pontos, ordem da tabela.
    pub offsets: Vec<(u16, i32)>,
    /// (índice, frequência final MHz) correspondente.
    pub finais: Vec<(u16, i32)>,
    /// Core offset depois do teto conservador.
    pub core_aplicado_mhz: i32,
}

pub fn offsets_finais(
    curva: &[PontoVf],
    editados_validados: &[PontoEditado],
    core_offset_mhz: i32,
) -> Result<OffsetsFinais, String> {
    if curva.is_empty() {
        return Err("curva da placa vazia — nada para escrever".into());
    }
    let core = core_offset_mhz.clamp(CORE_OFFSET_MIN_MHZ, CORE_OFFSET_MAX_MHZ);
    let mut ordenada: Vec<PontoVf> = curva.to_vec();
    ordenada.sort_by_key(|p| (p.tensao_mv, p.indice));
    let mut alvos: Vec<i32> = Vec::with_capacity(ordenada.len());
    let mut pedidos: Vec<Option<i32>> = Vec::with_capacity(ordenada.len());
    for ponto in &ordenada {
        match editados_validados
            .iter()
            .find(|e| e.indice == ponto.indice)
        {
            Some(e) => {
                alvos.push(e.alvo_mhz.saturating_add(core));
                pedidos.push(Some(e.alvo_mhz));
            }
            None => {
                // Consistente com validar_curva (0.9.8): sem
                // core offset, ponto não editado preserva o
                // offset atual da placa (não volta à base
                // calado). Com core offset, ele é o
                // deslocamento uniforme explícito sobre a base
                // — substitui offsets não editados, como o
                // slider promete na página.
                alvos.push(if core == 0 {
                    ponto.atual_mhz()
                } else {
                    ponto.base_mhz.saturating_add(core)
                });
                pedidos.push(None);
            }
        }
    }
    impor_finais(&ordenada, &mut alvos, &pedidos)?;
    let mut offsets = Vec::with_capacity(ordenada.len());
    let mut finais = Vec::with_capacity(ordenada.len());
    for (ponto, alvo) in ordenada.iter().zip(&alvos) {
        let offset = alvo - ponto.base_mhz;
        if offset.abs() > OFFSET_MAX_MHZ {
            return Err(format!(
                "offset final do ponto {} fora do teto ({offset:+} MHz) — escrita recusada",
                ponto.indice
            ));
        }
        offsets.push((ponto.indice, offset));
        finais.push((ponto.indice, *alvo));
    }
    Ok(OffsetsFinais {
        offsets,
        finais,
        core_aplicado_mhz: core,
    })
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
/// preso à faixa que a placa expõe (min/max lidos dos fans,
/// já cruzados com o piso). Faixa inválida (min > max) recusa:
/// faixa desconhecida desabilita, não vira 0..100 inventado.
/// Failsafe: a 95 °C ou mais é sempre 100% (no tick).
pub fn validar_curva_fan(
    pontos: &[PontoFan],
    pct_min: i32,
    pct_max: i32,
) -> Result<Vec<PontoFan>, String> {
    if pontos.len() < 2 || pontos.len() > 10 {
        return Err("curva de fan precisa de 2 a 10 pontos".into());
    }
    if pct_min > pct_max || pct_min < 0 || pct_max > 100 {
        return Err(format!(
            "faixa de fan da placa inválida ({pct_min}–{pct_max}%) — curva recusada"
        ));
    }
    let mut ordenados: Vec<PontoFan> = pontos
        .iter()
        .map(|p| PontoFan {
            temp_c: p.temp_c.clamp(20, 100),
            pct: p.pct.clamp(pct_min, pct_max),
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
/// duro: 95 °C ou mais → 100%, independente da curva — o que
/// cobre também a emergência acima de 120 °C.
pub fn pct_fan_para_temp(curva: &[PontoFan], temp_c: f64) -> i32 {
    if !temp_c.is_finite() || temp_c >= FAN_FAILSAFE_TEMP_C {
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

/// Leitura bruta de temperatura do driver → temperatura
/// utilizável. Acima de 120 °C continua sendo leitura
/// (emergência, fan 100%); só lixo acima do teto de
/// plausibilidade vira `None` (sem leitura → automático).
pub fn temp_de_leitura(bruta_c: u32) -> Option<f64> {
    if bruta_c <= TEMP_LEITURA_MAX_C {
        Some(bruta_c as f64)
    } else {
        None
    }
}

/// Modo do fan da GPU mantido entre ticks.
#[derive(Debug, Clone, PartialEq)]
pub enum ModoFan {
    /// Automático da placa; tick não escreve nada.
    Automatico,
    /// Curva ativa com o piso efetivo já cruzado com a placa.
    Curva { curva: Vec<PontoFan>, piso_pct: i32 },
    /// Manual fixo com o piso efetivo já cruzado com a placa.
    Manual { pct: i32, piso_pct: i32 },
    /// Precisa voltar ao automático (sem leitura ou falhas
    /// persistentes) e a escrita ainda não confirmou: o tick
    /// continua tentando com backoff, nunca desiste calado.
    AutomaticoPendente,
}

/// O que o tick do fan deve fazer neste ciclo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlvoFan {
    Nada,
    Automatico,
    Pct(i32),
}

/// Decisão pura do tick (1 s): sem leitura de temperatura,
/// curva/manual voltam ao automático (nunca mantêm o último %
/// baixo sem failsafe); a 95 °C ou mais — emergência acima de
/// 120 °C incluída — 100% nos dois modos.
pub fn alvo_fan_tick(modo: &ModoFan, temp_c: Option<f64>) -> AlvoFan {
    let temp = temp_c.filter(|t| t.is_finite());
    match modo {
        ModoFan::Automatico => AlvoFan::Nada,
        ModoFan::AutomaticoPendente => AlvoFan::Automatico,
        ModoFan::Curva { curva, piso_pct } => match temp {
            None => AlvoFan::Automatico,
            Some(t) if t >= FAN_FAILSAFE_TEMP_C => AlvoFan::Pct(100),
            Some(t) => AlvoFan::Pct(pct_fan_para_temp(curva, t).max(*piso_pct)),
        },
        ModoFan::Manual { pct, piso_pct } => match temp {
            None => AlvoFan::Automatico,
            Some(t) if t >= FAN_FAILSAFE_TEMP_C => AlvoFan::Pct(100),
            Some(_) => AlvoFan::Pct((*pct).max(*piso_pct)),
        },
    }
}

/// Espera (em ticks de 1 s) antes de repetir uma escrita de fan
/// que falhou: backoff curto 1, 2, 4, 8, 8…
pub fn backoff_tick(falhas_seguidas: u32) -> u64 {
    let expoente = falhas_seguidas.saturating_sub(1).min(3);
    1u64 << expoente
}

/// Prende um valor de slider à faixa lida da placa. Sem faixa
/// lida (ou faixa inválida) devolve `None`: controle
/// desabilitado, escrita recusada — nunca o valor como veio.
pub fn prender_faixa(valor: i32, faixa: Option<(i32, i32)>) -> Option<i32> {
    match faixa {
        Some((min, max)) if min <= max => Some(valor.clamp(min, max)),
        _ => None,
    }
}

/// Faixa efetiva = faixa lida da placa cruzada com os limites
/// duros. `None` se a placa não expôs faixa, se ela é inválida
/// ou se o cruzamento fica vazio (lixo de layout).
pub fn faixa_efetiva(
    lida: Option<(i32, i32)>,
    limites_duros: (i32, i32),
) -> Option<(i32, i32)> {
    let (min, max) = lida?;
    if min > max {
        return None;
    }
    let efetiva = (min.max(limites_duros.0), max.min(limites_duros.1));
    if efetiva.0 <= efetiva.1 {
        Some(efetiva)
    } else {
        None
    }
}

/// Faixa agregada dos fans: todos precisam expor min/max
/// plausíveis; o agregado é o que todos alcançam (maior min,
/// menor max). Um fan sem faixa desabilita manual/curva.
pub fn faixa_fan_agregada(fans: &[FanGpu]) -> Option<(i32, i32)> {
    if fans.is_empty() {
        return None;
    }
    let mut min_agregado = 0i32;
    let mut max_agregado = 100i32;
    for fan in fans {
        let (min, max) = (fan.min_pct?, fan.max_pct?);
        if min > max || max > 100 {
            return None;
        }
        min_agregado = min_agregado.max(min as i32);
        max_agregado = max_agregado.min(max as i32);
    }
    if min_agregado <= max_agregado {
        Some((min_agregado, max_agregado))
    } else {
        None
    }
}

/// Piso efetivo do fan: o maior entre o min da placa e o piso
/// de 20% (este último só cai com a marca explícita).
pub fn piso_fan_efetivo(faixa_agregada: (i32, i32), abaixo_do_piso: bool) -> i32 {
    let piso = if abaixo_do_piso { 0 } else { FAN_PISO_PCT };
    faixa_agregada.0.max(piso)
}

/// Casa NVAPI e NVML na mesma GPU por PCI (bus, device/slot):
/// a primeira GPU da NVAPI precisa ter exatamente um par na
/// NVML, com o PCI único dos dois lados. Sem par ou com
/// ambiguidade devolve `None` e a escrita desabilita em vez de
/// misturar placas (curva numa, temperatura do failsafe noutra)
/// ou de trocar silenciosamente a GPU alvo.
/// Identidade de uma GPU num dos subsistemas, para casamento.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IdentidadeGpu {
    /// (bus, device/slot) PCI quando exposto.
    pub pci: Option<(u32, u32)>,
    pub nome: Option<String>,
    /// PCI device id no formato (device<<16)|vendor, ex. 0x2C0510DE.
    pub device_id: Option<u32>,
}

/// Como NVAPI e NVML casaram (vai para o log).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetodoCasamento {
    PciExato,
    PciSoBus,
    UnicaMesmoNome,
    UnicaMesmoDeviceId,
}

impl MetodoCasamento {
    pub fn rotulo(self) -> &'static str {
        match self {
            MetodoCasamento::PciExato => "PCI bus/device exato",
            MetodoCasamento::PciSoBus => "PCI só-bus único (slot/device divergem)",
            MetodoCasamento::UnicaMesmoNome => "GPU única dos dois lados, mesmo nome",
            MetodoCasamento::UnicaMesmoDeviceId => {
                "GPU única dos dois lados, mesmo PCI device id"
            }
        }
    }
}

/// Nome comparável: minúsculas, sem marca/linha nem pontuação
/// ("NVIDIA GeForce RTX 5060" e "GeForce RTX 5060" casam).
pub fn normalizar_nome_gpu(nome: &str) -> String {
    nome.to_lowercase()
        .replace("nvidia", " ")
        .replace("geforce", " ")
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Casamento robusto NVAPI×NVML (0.9.4). Na RTX 5060 real o
/// PCI exato não casou: o "slot" do NVAPI
/// (`GetBusSlotId`) não é necessariamente o device PCI do
/// NVML, e um dos lados pode nem expor PCI. Ordem: PCI exato
/// único → bus único dos dois lados → GPU única dos dois
/// lados com mesmo nome normalizado ou mesmo device id.
/// Multi-GPU ambíguo continua sem casar (escrita desabilita).
pub fn casar_gpu_robusto(
    nvapi: &[IdentidadeGpu],
    nvml: &[IdentidadeGpu],
) -> Option<(usize, usize, MetodoCasamento)> {
    let alvo = nvapi.first()?;
    // 1) PCI exato único.
    if let Some(pci) = alvo.pci {
        let api_ok = nvapi.iter().filter(|g| g.pci == Some(pci)).count() == 1;
        let pares: Vec<usize> = nvml
            .iter()
            .enumerate()
            .filter(|(_, g)| g.pci == Some(pci))
            .map(|(j, _)| j)
            .collect();
        if api_ok && pares.len() == 1 {
            return Some((0, pares[0], MetodoCasamento::PciExato));
        }
    }
    // 2) Bus único dos dois lados (slot/device podem divergir).
    if let Some((bus, _)) = alvo.pci {
        let api_ok = nvapi
            .iter()
            .filter(|g| g.pci.map(|p| p.0) == Some(bus))
            .count()
            == 1;
        let pares: Vec<usize> = nvml
            .iter()
            .enumerate()
            .filter(|(_, g)| g.pci.map(|p| p.0) == Some(bus))
            .map(|(j, _)| j)
            .collect();
        if api_ok && pares.len() == 1 {
            return Some((0, pares[0], MetodoCasamento::PciSoBus));
        }
    }
    // 3) GPU única dos dois lados: mesmo nome ou device id.
    if nvapi.len() == 1 && nvml.len() == 1 {
        let outro = &nvml[0];
        if let (Some(a), Some(b)) = (alvo.device_id, outro.device_id) {
            if a != 0 && a == b {
                return Some((0, 0, MetodoCasamento::UnicaMesmoDeviceId));
            }
        }
        if let (Some(a), Some(b)) = (&alvo.nome, &outro.nome) {
            let (na, nb) = (normalizar_nome_gpu(a), normalizar_nome_gpu(b));
            if !na.is_empty() && na == nb {
                return Some((0, 0, MetodoCasamento::UnicaMesmoNome));
            }
        }
    }
    None
}

pub fn casar_gpu(
    nvapi_pci: &[(u32, u32)],
    nvml_pci: &[(u32, u32)],
) -> Option<(usize, usize)> {
    let alvo = nvapi_pci.first()?;
    if nvapi_pci.iter().filter(|p| *p == alvo).count() != 1 {
        return None;
    }
    let pares: Vec<usize> = nvml_pci
        .iter()
        .enumerate()
        .filter(|(_, p)| *p == alvo)
        .map(|(j, _)| j)
        .collect();
    if pares.len() == 1 {
        Some((0, pares[0]))
    } else {
        None
    }
}

/// Sanidade dos pontos VF lidos do layout NVAPI não documentado,
/// antes de qualquer escrita baseada neles: quantidade, tensão,
/// base, offset e máscara plausíveis e tensão não-decrescente
/// com o índice. Fora disso é layout mudado/lixo: recusa.
pub fn sanidade_pontos_vf(pontos: &[PontoVf], bits_mascara: u32) -> Result<(), String> {
    if pontos.len() < 4 {
        return Err(format!(
            "layout NVAPI suspeito: só {} ponto(s) VF editáveis — escrita recusada",
            pontos.len()
        ));
    }
    if bits_mascara < pontos.len() as u32 || bits_mascara > 255 {
        return Err(format!(
            "layout NVAPI suspeito: máscara com {bits_mascara} bits para {} pontos — escrita recusada",
            pontos.len()
        ));
    }
    let mut por_indice: Vec<PontoVf> = pontos.to_vec();
    por_indice.sort_by_key(|p| p.indice);
    if por_indice.windows(2).any(|par| par[0].indice == par[1].indice) {
        return Err("layout NVAPI suspeito: índice VF repetido — escrita recusada".into());
    }
    for ponto in &por_indice {
        if ponto.indice >= 255
            || !(300..=1500).contains(&ponto.tensao_mv)
            || !(100..=6000).contains(&ponto.base_mhz)
            || ponto.offset_mhz.abs() > 2 * OFFSET_MAX_MHZ
        {
            return Err(format!(
                "layout NVAPI suspeito: ponto {} tensão {} mV base {} MHz offset {:+} MHz — escrita recusada",
                ponto.indice, ponto.tensao_mv, ponto.base_mhz, ponto.offset_mhz
            ));
        }
    }
    if por_indice
        .windows(2)
        .any(|par| par[1].tensao_mv < par[0].tensao_mv)
    {
        return Err(
            "layout NVAPI suspeito: tensão VF decrescente com o índice — escrita recusada"
                .into(),
        );
    }
    let tensao_min = por_indice.iter().map(|p| p.tensao_mv).min().unwrap_or(0);
    let tensao_max = por_indice.iter().map(|p| p.tensao_mv).max().unwrap_or(0);
    let base_min = por_indice.iter().map(|p| p.base_mhz).min().unwrap_or(0);
    let base_max = por_indice.iter().map(|p| p.base_mhz).max().unwrap_or(0);
    if tensao_max - tensao_min < 50 || base_max <= base_min {
        return Err(
            "layout NVAPI suspeito: curva VF sem amplitude plausível — escrita recusada"
                .into(),
        );
    }
    Ok(())
}

/// Leitura de volta da curva VF (0.9.8): o driver pode
/// arredondar pontos extremos além de um passo mesmo tendo
/// gravado a tabela. Divergência pontual pequena (≤ 2 passos)
/// vira aviso detalhado em `Ok`; `Err` só quando nenhum ponto
/// confirmou ou a divergência grande/ausência é maioria —
/// sucesso fingido continua proibido.
pub fn avaliar_leitura_volta_vf(
    pedidos: &[(u16, i32)],
    relidos: &[(u16, i32)],
) -> Result<Vec<String>, String> {
    if pedidos.is_empty() {
        return Err("nenhum offset para conferir na leitura de volta".into());
    }
    let mut confirmados = 0usize;
    let mut grandes: Vec<String> = Vec::new();
    let mut avisos: Vec<String> = Vec::new();
    for (indice, pedido) in pedidos {
        match relidos.iter().find(|(i, _)| i == indice) {
            Some((_, relido)) => {
                let divergencia = (relido - pedido).abs();
                if divergencia <= PASSO_MHZ {
                    confirmados += 1;
                } else if divergencia <= 2 * PASSO_MHZ {
                    avisos.push(format!(
                        "ponto {indice}: pedido {pedido:+} MHz, driver relido {relido:+} MHz (ajuste do driver)"
                    ));
                } else {
                    grandes.push(format!(
                        "ponto {indice}: pedido {pedido:+} MHz, relido {relido:+} MHz"
                    ));
                }
            }
            None => grandes.push(format!("ponto {indice}: sumiu na releitura")),
        }
    }
    if confirmados == 0 && avisos.is_empty() {
        return Err(format!(
            "leitura de volta achou 0 de {} pontos VF confirmados — sucesso não confirmado ({})",
            pedidos.len(),
            grandes.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
        ));
    }
    if grandes.len() * 2 > pedidos.len() {
        return Err(format!(
            "leitura de volta divergiu forte em {} de {} pontos ({})",
            grandes.len(),
            pedidos.len(),
            grandes.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
        ));
    }
    avisos.extend(grandes);
    Ok(avisos)
}

/// Nota curta dos ajustes do driver na leitura de volta,
/// para a linha de resultado (vazia quando não houve).
pub fn resumir_avisos_volta(avisos: &[String]) -> String {
    if avisos.is_empty() {
        String::new()
    } else {
        format!(
            "; {} ponto(s) ajustado(s) pelo driver ({})",
            avisos.len(),
            avisos.iter().take(3).cloned().collect::<Vec<_>>().join("; ")
        )
    }
}

/// Mensagem clara por classe de erro (0.9.8): sem privilégio
/// (UAC), casamento NVAPI×NVML e layout V/F rejeitado são
/// problemas diferentes e a tela diz qual é, sem esconder o
/// erro cru do driver no fim.
pub fn classificar_erro_tuning(erro: &str) -> String {
    if erro_de_privilegio(erro) {
        format!(
            "sem privilégio de administrador (UAC) — o driver recusou a escrita; clique Aplicar de novo e aceite o UAC do helper elevado. Detalhe: {erro}"
        )
    } else if erro.contains("não casaram") || erro.contains("casamento") {
        format!(
            "casamento NVAPI×NVML falhou — escrita desabilitada p/ não escrever na GPU errada. Detalhe: {erro}"
        )
    } else if erro.contains("layout NVAPI") || erro.contains("layout suspeito") {
        format!(
            "leitura V/F rejeitada pelo layout da placa — curva só de leitura nesta sessão. Detalhe: {erro}"
        )
    } else {
        erro.to_string()
    }
}

/// Valida o clock do lock real NVML (0.9.8): faixa dura
/// plausível e, quando a curva foi lida, dentro da amplitude
/// dela (base mínima..máxima + teto de offset). Fora disso
/// recusa antes de chamar o driver.
pub fn validar_clock_lock(
    mhz: i32,
    faixa_curva: Option<(i32, i32)>,
) -> Result<i32, String> {
    if !(100..=6000).contains(&mhz) {
        return Err(format!(
            "clock de lock {mhz} MHz fora da faixa plausível 100..6000 MHz — nada travado"
        ));
    }
    if let Some((min, max)) = faixa_curva {
        let teto = max + OFFSET_MAX_MHZ;
        if mhz < min || mhz > teto {
            return Err(format!(
                "clock de lock {mhz} MHz fora da curva lida da placa ({min}..{teto} MHz) — nada travado"
            ));
        }
    }
    Ok(arredondar_passo(mhz))
}

/// Caminho de DLL do driver só dentro do diretório de sistema
/// (de `GetSystemDirectoryW`): nome precisa ser nome puro de
/// DLL, sem separador nem `:` — nada de nome solto no PATH nem
/// caminho vindo de variável de ambiente.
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

/// Perfil de tuning completo (1–5, nomeável). Guardar não é
/// aplicar: perfil só entra na placa no clique (ou na opção
/// "aplicar ao abrir", desligada por padrão).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerfilTuning {
    pub nome: String,
    /// Offset uniforme do núcleo (MHz), somado à curva. Ao
    /// aplicar, preso ao teto conservador documentado.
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
    /// Marca explícita: permite fan (manual/curva) abaixo do
    /// piso de 20%. Sem ela, o piso vale na validação e na
    /// escrita, mesmo que o perfil guardado peça menos.
    #[serde(default)]
    pub fan_abaixo_do_piso: bool,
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
            fan_abaixo_do_piso: false,
            curva_fan: Vec::new(),
            curva_vf: Vec::new(),
        }
    }
}

impl PerfilTuning {
    /// Perfil "padrão da placa": tudo zero/automático (Reset).
    /// O temp limit não entra aqui: o Reset restaura o original
    /// guardado ao primeiro aplicar, não um número inventado.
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
            self.mem_offset_mhz =
                Some(v.clamp(MEM_OFFSET_LIMITES_MHZ.0, MEM_OFFSET_LIMITES_MHZ.1));
        }
        if let Some(v) = self.power_limit_pct {
            self.power_limit_pct =
                Some(v.clamp(POWER_LIMIT_LIMITES_PCT.0, POWER_LIMIT_LIMITES_PCT.1));
        }
        if let Some(v) = self.temp_limit_c {
            self.temp_limit_c =
                Some(v.clamp(TEMP_LIMIT_LIMITES_C.0, TEMP_LIMIT_LIMITES_C.1));
        }
        if let Some(v) = self.fan_manual_pct {
            let piso = if self.fan_abaixo_do_piso {
                0
            } else {
                FAN_PISO_PCT
            };
            self.fan_manual_pct = Some(v.clamp(piso, 100));
        }
        let piso_curva = if self.fan_abaixo_do_piso {
            0
        } else {
            FAN_PISO_PCT
        };
        self.curva_fan =
            validar_curva_fan(&self.curva_fan, piso_curva, 100).unwrap_or_default();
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

/// Capacidade de escrita por controle, para a página habilitar
/// só o que pode escrever de verdade (faixa lida, subsistema
/// presente, GPU casada). `false` = desabilitado fail-closed;
/// o motivo vai em `EstadoTuning.avisos`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct CapacidadeEscrita {
    pub curva_vf: bool,
    pub core_offset: bool,
    pub memoria: bool,
    pub power_limit: bool,
    pub temp_limit: bool,
    /// Fan manual fixo (exige faixa dos fans + temperatura
    /// legível para o failsafe).
    pub fan_manual: bool,
    /// Curva de fan (idem, enforçada no tick).
    pub curva_fan: bool,
    /// Voltar o fan ao automático (só exige NVAPI presente).
    pub fan_automatico: bool,
    /// Lock real de clock via NVML (0.9.8): símbolo presente
    /// e escrita liberada. GeForce pode recusar na chamada —
    /// o erro aparece, nunca sucesso fingido.
    #[serde(default)]
    pub clock_lock: bool,
}

/// Faixas e valores atuais lidos da placa (o que a página usa
/// para habilitar/prender cada slider). None = driver não expôs
/// e o controle correspondente fica desabilitado.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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
    /// Faixa do core offset que o Aplicar aceita (teto
    /// conservador documentado; o driver não expõe MinMax).
    pub core_offset_faixa: Option<(i32, i32)>,
    pub mem_offset_mhz: Option<i32>,
    pub mem_offset_faixa: Option<(i32, i32)>,
    pub power_limit_pct: Option<i32>,
    pub power_limit_faixa_pct: Option<(i32, i32)>,
    pub power_padrao_w: Option<f64>,
    pub temp_limit_c: Option<i32>,
    pub temp_limit_faixa: Option<(i32, i32)>,
    /// Fans da GPU com nível atual, nível pedido no controle,
    /// min/max e modo.
    pub fans: Vec<FanGpu>,
    /// Faixa agregada dos fans (o que todos alcançam).
    pub fan_faixa_pct: Option<(i32, i32)>,
    /// Clock travado via NVML nesta sessão (MHz), quando o
    /// helper confirmou; None = destravado/desconhecido.
    #[serde(default)]
    pub clock_travado_mhz: Option<i32>,
    /// Capacidade de escrita por controle (fail-closed).
    pub escrita: CapacidadeEscrita,
    /// Erros de leitura/capacidade por função (honesto, sem
    /// travar a página), incluindo aviso do tick do fan.
    pub avisos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanGpu {
    pub id: u32,
    pub rpm: Option<u32>,
    /// Nível atual medido (%).
    pub nivel_pct: Option<u32>,
    /// Nível pedido no controle do driver (%), relido — é ele
    /// que a leitura de volta confere, não a rotação instantânea.
    pub nivel_controle_pct: Option<u32>,
    pub min_pct: Option<u32>,
    pub max_pct: Option<u32>,
    pub manual: bool,
}

/// Resultado de um Aplicar/Reset: linha por função, pedido vs
/// aceito (leitura de volta), erro visível quando o driver
/// recusa, quando a faixa é desconhecida ou quando o
/// subsistema está ausente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoAplicar {
    pub linhas: Vec<LinhaResultado>,
    /// Todas as linhas sem erro (leitura de volta conferida).
    pub tudo_ok: bool,
}

impl ResultadoAplicar {
    pub fn novo(linhas: Vec<LinhaResultado>) -> Self {
        let tudo_ok = linhas.iter().all(|l| l.erro.is_none());
        ResultadoAplicar { linhas, tudo_ok }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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


/// Pedido do app para o helper elevado de tuning (0.9.5).
/// O driver 621.61 exige administrador para escrita NVAPI/NVML
/// (NVAPI_INVALID_USER_PRIVILEGE -137, NVML codigo 4); o app
/// segue sem admin e o Aplicar/Reset sobe o proprio exe em
/// modo `--tuning-elevado` com UAC uma vez por sessao.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedidoHelper {
    pub token: String,
    pub seq: u64,
    /// "aplicar" | "reset" | "fechar" | "ping" |
    /// "travar-clock" | "destravar-clock"
    pub acao: String,
    #[serde(default)]
    pub perfil: Option<PerfilTuning>,
    /// Clock alvo do lock NVML (só em "travar-clock").
    #[serde(default)]
    pub clock_mhz: Option<i32>,
}

/// Resposta do helper: resultado pedido x aceito + estado
/// relido no processo elevado (memoria/temp limit atuais).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespostaHelper {
    pub token: String,
    pub seq: u64,
    #[serde(default)]
    pub resultado: Option<ResultadoAplicar>,
    #[serde(default)]
    pub estado: Option<EstadoTuning>,
    #[serde(default)]
    pub erro: Option<String>,
}

/// Valida pedido no helper: token da sessao, sequencia nova,
/// acao conhecida e perfil revalidado/clampado aqui tambem
/// (nao confiar so no arquivo). Devolve o perfil validado.
pub fn validar_pedido_helper(
    pedido: &PedidoHelper,
    token_esperado: &str,
    ultima_seq: u64,
) -> Result<Option<PerfilTuning>, String> {
    if token_esperado.is_empty() || pedido.token != token_esperado {
        return Err("token de sessao invalido".into());
    }
    if pedido.seq <= ultima_seq {
        return Err(format!(
            "sequencia repetida/velha ({} <= {ultima_seq})",
            pedido.seq
        ));
    }
    match pedido.acao.as_str() {
        "aplicar" => {
            let perfil = pedido
                .perfil
                .clone()
                .ok_or("aplicar sem perfil")?
                .validado();
            Ok(Some(perfil))
        }
        "reset" | "fechar" | "ping" | "destravar-clock" => Ok(None),
        "travar-clock" => {
            // Revalida no helper: faixa dura antes do driver.
            let mhz = pedido.clock_mhz.ok_or("travar-clock sem clock_mhz")?;
            validar_clock_lock(mhz, None)?;
            Ok(None)
        }
        outra => Err(format!("acao desconhecida: {outra}")),
    }
}

/// Erro de privilegio do driver (escrita sem elevacao).
pub fn erro_de_privilegio(texto: &str) -> bool {
    texto.contains("INVALID_USER_PRIVILEGE")
        || texto.contains("-137")
        || texto.contains("Insufficient Permissions")
        || texto.contains("(código 4)")
        || texto.contains("(codigo 4)")
}

// ---------------------------------------------------------------------
// Windows: NVAPI + NVML dinâmicos, só da System32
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
        ResultadoAplicar::novo(vec![LinhaResultado::erro(
            "Tuning",
            "aplicar".into(),
            "sem GPU NVIDIA neste sistema".into(),
        )])
    }
    pub fn reset(&self) -> ResultadoAplicar {
        self.aplicar(&PerfilTuning::padrao("padrão"))
    }
    pub fn travar_clock(&self, _mhz: i32) -> ResultadoAplicar {
        ResultadoAplicar::novo(vec![LinhaResultado::erro(
            "Lock de clock (NVML)",
            "travar".into(),
            "sem GPU NVIDIA neste sistema".into(),
        )])
    }
    pub fn destravar_clock(&self) -> ResultadoAplicar {
        self.travar_clock(0)
    }
    pub fn restaurar_ao_fechar(&self) {}
    pub fn tick_fan(&self) {}
    pub fn ao_vivo(&self) -> (Option<u32>, Vec<FanGpu>) {
        (None, Vec::new())
    }
}

#[cfg(not(windows))]
pub fn executar_helper_elevado(_dir: &str, _token: &str) {}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex;

    type Handle = *mut c_void;
    /// LOAD_LIBRARY_SEARCH_SYSTEM32: dependências da DLL também
    /// só procuram na System32 — DLL plantada ao lado do
    /// executável portátil nunca é carregada.
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(nome: *const u16, arquivo: Handle, flags: u32) -> Handle;
        fn GetSystemDirectoryW(buffer: *mut u16, tamanho: u32) -> u32;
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

    /// Carrega DLL do driver somente da System32: caminho
    /// absoluto via `GetSystemDirectoryW` (nada de `%SystemRoot%`
    /// de ambiente, nome puro ou pasta do NVSMI) e
    /// `LoadLibraryExW` com `LOAD_LIBRARY_SEARCH_SYSTEM32`.
    /// Sem diretório de sistema, recusa — sem fallback.
    fn carregar_system32(nome: &str) -> Result<Handle, String> {
        let mut buffer = [0u16; 512];
        let tamanho = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), 512) };
        if tamanho == 0 || tamanho as usize >= buffer.len() {
            return Err(format!(
                "não achei o diretório de sistema para carregar {nome} (código {})",
                unsafe { GetLastError() }
            ));
        }
        let diretorio = String::from_utf16_lossy(&buffer[..tamanho as usize]);
        let caminho = caminho_dll_system32(&diretorio, nome)
            .ok_or_else(|| format!("nome de DLL inválido: {nome}"))?;
        let modulo = unsafe {
            LoadLibraryExW(
                largo(&caminho).as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if modulo.is_null() {
            Err(format!(
                "{nome} não encontrada na System32 (código {})",
                unsafe { GetLastError() }
            ))
        } else {
            Ok(modulo)
        }
    }

    // ---------------- NVAPI ----------------
    // IDs publicados pela comunidade open source (LACT MIT,
    // LibreHardwareMonitor MPL-2.0); ver cabeçalho do módulo.
    const ID_INITIALIZE: u32 = 0x0150_E828;
    const ID_ENUM_GPUS: u32 = 0xE5AC_921F;
    const ID_GET_FULL_NAME: u32 = 0xCEEE_8E9F;
    const ID_GET_ERROR_MESSAGE: u32 = 0x6C2D_048C;
    const ID_GET_BUS_ID: u32 = 0x1BE0_B8E5;
    const ID_GET_BUS_SLOT_ID: u32 = 0x2A0A_350F;
    const ID_GET_PCI_IDENTIFIERS: u32 = 0x2DDF_B66E;
    const ID_VF_GET_INFO: u32 = 0x507B_4B59;
    const ID_VF_GET_STATUS: u32 = 0x2153_7AD4;
    const ID_VF_GET_CONTROL: u32 = 0x23F1_B133;
    const ID_VF_SET_CONTROL: u32 = 0x0733_E009;
    const ID_VOLT_RAILS_STATUS: u32 = 0x465F_9BCF;
    const ID_FAN_GET_STATUS: u32 = 0x35AE_D5E8;
    const ID_FAN_GET_CONTROL: u32 = 0x814B_209F;
    const ID_FAN_SET_CONTROL: u32 = 0xA589_71A5;
    // Políticas térmicas (temp limit, 0.9.6 — ver nota no topo).
    const ID_TERMICA_GET_INFO: u32 = 0x0D25_8BB5;
    const ID_TERMICA_GET_STATUS: u32 = 0x0E9C_425A1;
    const ID_TERMICA_SET_STATUS: u32 = 0x34C0_B13D;

    type FnQuery = unsafe extern "system" fn(u32) -> *mut c_void;
    type FnSimples = unsafe extern "system" fn() -> i32;
    type FnGpuStruct = unsafe extern "system" fn(usize, *mut u8) -> i32;

    struct Nvapi {
        modulo: Handle,
        query: FnQuery,
        gpus: Vec<usize>,
        gpu: usize,
        nome: Option<String>,
        /// PCI (bus, slot) de cada GPU enumerada, quando o
        /// driver expõe; `None` = casamento impossível.
        pci: Vec<Option<(u32, u32)>>,
        identidades: Vec<IdentidadeGpu>,
        pci_cru: Vec<String>,
    }

    impl Nvapi {
        fn abrir() -> Result<Nvapi, String> {
            let modulo = carregar_system32("nvapi64.dll")
                .map_err(|e| format!("sem GPU NVIDIA — {e}"))?;
            let query: FnQuery = match simbolo(modulo, "nvapi_QueryInterface") {
                Some(q) => q,
                None => {
                    unsafe { FreeLibrary(modulo) };
                    return Err("nvapi64.dll sem nvapi_QueryInterface".into());
                }
            };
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
            let mut gpus_brutas = [0usize; 64];
            let mut quantidade: i32 = 0;
            let codigo = unsafe { enumerar(gpus_brutas.as_mut_ptr(), &mut quantidade) };
            if codigo != 0 || quantidade <= 0 || quantidade > 64 {
                unsafe { FreeLibrary(modulo) };
                return Err("NVAPI não achou GPU NVIDIA".into());
            }
            let gpus: Vec<usize> = gpus_brutas[..quantidade as usize]
                .iter()
                .copied()
                .filter(|g| *g != 0)
                .collect();
            if gpus.is_empty() {
                unsafe { FreeLibrary(modulo) };
                return Err("NVAPI não achou GPU NVIDIA".into());
            }
            let mut nvapi = Nvapi {
                modulo,
                query,
                gpu: gpus[0],
                gpus,
                nome: None,
                pci: Vec::new(),
                identidades: Vec::new(),
                pci_cru: Vec::new(),
            };
            nvapi.pci = nvapi
                .gpus
                .iter()
                .map(|gpu| nvapi.pci_da_gpu(*gpu))
                .collect();
            nvapi.identidades = nvapi
                .gpus
                .iter()
                .enumerate()
                .map(|(i, gpu)| IdentidadeGpu {
                    pci: nvapi.pci.get(i).copied().flatten(),
                    nome: nvapi.nome_da_gpu(*gpu),
                    device_id: nvapi.device_id_da_gpu(*gpu),
                })
                .collect();
            nvapi.pci_cru = nvapi
                .identidades
                .iter()
                .enumerate()
                .map(|(i, id)| format!(
                    "NVAPI[{i}] nome={:?} pci(bus,slot)={:?} deviceId={:?}",
                    id.nome, id.pci,
                    id.device_id.map(|d| format!("{d:#010x}"))))
                .collect();
            nvapi.escolher(0);
            Ok(nvapi)
        }

        fn pci_da_gpu(&self, gpu: usize) -> Option<(u32, u32)> {
            let ler = |id: u32| -> Option<u32> {
                let ponteiro = unsafe { (self.query)(id) };
                if ponteiro.is_null() {
                    return None;
                }
                let f: unsafe extern "system" fn(usize, *mut u32) -> i32 =
                    unsafe { std::mem::transmute_copy(&ponteiro) };
                let mut valor: u32 = 0;
                if unsafe { f(gpu, &mut valor) } == 0 {
                    Some(valor)
                } else {
                    None
                }
            };
            let bus = ler(ID_GET_BUS_ID)?;
            let slot = ler(ID_GET_BUS_SLOT_ID)?;
            if bus <= 255 && slot <= 31 {
                Some((bus, slot))
            } else {
                None
            }
        }


        fn nome_da_gpu(&self, gpu: usize) -> Option<String> {
            let f = unsafe { (self.query)(ID_GET_FULL_NAME) };
            if f.is_null() { return None; }
            let f: unsafe extern "system" fn(usize, *mut u8) -> i32 =
                unsafe { std::mem::transmute_copy(&f) };
            let mut buffer = [0u8; 64];
            if unsafe { f(gpu, buffer.as_mut_ptr()) } == 0 {
                let fim = buffer.iter().position(|b| *b == 0).unwrap_or(64);
                let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                if texto.is_empty() { None } else { Some(texto) }
            } else { None }
        }

        fn device_id_da_gpu(&self, gpu: usize) -> Option<u32> {
            // GetPCIIdentifiers: deviceId (device<<16)|vendor,
            // igual ao pciDeviceId do NVML.
            let f = unsafe { (self.query)(ID_GET_PCI_IDENTIFIERS) };
            if f.is_null() { return None; }
            let f: unsafe extern "system" fn(usize, *mut u32, *mut u32, *mut u32, *mut u32) -> i32 =
                unsafe { std::mem::transmute_copy(&f) };
            let (mut dev, mut sub, mut rev, mut ext) = (0u32, 0u32, 0u32, 0u32);
            if unsafe { f(gpu, &mut dev, &mut sub, &mut rev, &mut ext) } == 0 && dev != 0 {
                Some(dev)
            } else { None }
        }

        fn escolher(&mut self, indice: usize) {
            if let Some(gpu) = self.gpus.get(indice) {
                self.gpu = *gpu;
            }
            self.nome = {
                let f = unsafe { (self.query)(ID_GET_FULL_NAME) };
                if f.is_null() {
                    None
                } else {
                    let f: unsafe extern "system" fn(usize, *mut u8) -> i32 =
                        unsafe { std::mem::transmute_copy(&f) };
                    let mut buffer = [0u8; 64];
                    if unsafe { f(self.gpu, buffer.as_mut_ptr()) } == 0 {
                        let fim = buffer.iter().position(|b| *b == 0).unwrap_or(64);
                        let texto =
                            String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                        if texto.is_empty() { None } else { Some(texto) }
                    } else {
                        None
                    }
                }
            };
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

        /// Como `chamar`, mas devolve o código cru (None =
        /// função ausente) para diagnóstico no log.
        fn chamar_codigo(&self, id: u32, buffer: &mut [u8]) -> Option<i32> {
            let f = self.funcao(id)?;
            Some(unsafe { f(self.gpu, buffer.as_mut_ptr()) })
        }

        /// Temp limit pelas políticas térmicas NVAPI:
        /// (atual, faixa, código info, código status).
        fn temp_limit_politicas(
            &self,
        ) -> (Option<(i32, (i32, i32))>, Option<i32>, Option<i32>) {
            let mut info = vec![0u8; TERMICA_INFO_TAM];
            gravar_u32(&mut info, 0, versao(2, TERMICA_INFO_TAM));
            let codigo_info = self.chamar_codigo(ID_TERMICA_GET_INFO, &mut info);
            let mut status = vec![0u8; TERMICA_STATUS_TAM];
            gravar_u32(&mut status, 0, versao(2, TERMICA_STATUS_TAM));
            let codigo_status =
                self.chamar_codigo(ID_TERMICA_GET_STATUS, &mut status);
            let lido = if codigo_info == Some(0) && codigo_status == Some(0) {
                let lido = temp_limit_de_politicas(&info, &status);
                static LOG_CRU: std::sync::Once = std::sync::Once::new();
                LOG_CRU.call_once(|| {
                    crate::log(&format!(
                        "tuning temp limit politicas cru: {}; parse={lido:?}",
                        resumo_politicas_cru(&info, &status)
                    ));
                });
                lido
            } else {
                None
            };
            (lido, codigo_info, codigo_status)
        }

        /// Escreve o temp limit via SetThermalPoliciesStatus
        /// (RMW do status lido). Erro visível com código.
        fn escrever_temp_limit_politicas(&self, alvo_c: i32) -> Result<(), String> {
            let mut info = vec![0u8; TERMICA_INFO_TAM];
            gravar_u32(&mut info, 0, versao(2, TERMICA_INFO_TAM));
            self.chamar(ID_TERMICA_GET_INFO, &mut info)?;
            let mut status = vec![0u8; TERMICA_STATUS_TAM];
            gravar_u32(&mut status, 0, versao(2, TERMICA_STATUS_TAM));
            self.chamar(ID_TERMICA_GET_STATUS, &mut status)?;
            if !gravar_alvo_termico(&info, &mut status, alvo_c) {
                return Err(
                    "políticas térmicas sem entrada do controlador GPU — nada escrito"
                        .into(),
                );
            }
            self.chamar(ID_TERMICA_SET_STATUS, &mut status)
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
        let bits_mascara: u32 = mascara.iter().map(|m| m.count_ones()).sum();
        if bits_mascara == 0 || bits_mascara > 255 {
            return Err(format!(
                "layout NVAPI suspeito: máscara VF com {bits_mascara} bits — escrita recusada"
            ));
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
            // Tolerante (0.9.8): ponto incomum/outro domínio é
            // ignorado com log cru, sem abortar a curva inteira
            // — ele nunca é escrito (RMW preserva o resto da
            // tabela). Só pontos do núcleo editáveis entram.
            if tipo != 0 || voltage_based != 1 {
                if tipo > 16 || voltage_based > 1 {
                    crate::log(&format!(
                        "tuning VF: ignorando ponto {i} incomum (tipo={tipo}, voltage_based={voltage_based})"
                    ));
                }
                continue;
            }
            let item = 104 + i * 348;
            let tipo_status = ler_u32(&status, item);
            if tipo_status != 0 {
                crate::log(&format!(
                    "tuning VF: ignorando ponto {i} com tipo no status {tipo_status} (não é núcleo editável)"
                ));
                continue;
            }
            let nominal_khz = ler_u32(&status, item + 4);
            let tensao_uv = ler_u32(&status, item + 8);
            let base_khz = if base_suportada {
                ler_u32(&status, item + 12)
            } else {
                nominal_khz
            };
            let tuple_tensao_uv = ler_u32(&status, item + 16);
            let offset_khz = ler_i32(&control, 68 + i * 36 + 20);
            // Ponto do núcleo com valor implausível é layout
            // mudado/lixo: recusa em vez de pular calado e
            // escrever com base no resto.
            if !(300_000..=1_500_000).contains(&tensao_uv)
                || !(100_000..=6_000_000).contains(&nominal_khz)
                || !(100_000..=6_000_000).contains(&base_khz)
                || offset_khz.abs() > 2_000_000
                || (tuple_tensao_uv != 0
                    && !(300_000..=1_500_000).contains(&tuple_tensao_uv))
            {
                // Motivo exato no log antes de recusar: valor
                // numérico implausível em ponto do núcleo pode
                // ser layout deslocado — escrever com base no
                // resto seria pior que só leitura.
                crate::log(&format!(
                    "tuning VF: ponto {i} implausível recusado (tipo={tipo}, voltage_based={voltage_based}, tipo_status={tipo_status}, tensao_uv={tensao_uv}, nominal_khz={nominal_khz}, base_khz={base_khz}, offset_khz={offset_khz}, tuple_tensao_uv={tuple_tensao_uv})"
                ));
                return Err(format!(
                    "layout NVAPI suspeito: ponto VF {i} tensão {tensao_uv} µV nominal {nominal_khz} kHz base {base_khz} kHz offset {offset_khz} kHz — escrita recusada"
                ));
            }
            pontos.push(PontoVf {
                indice: i as u16,
                tensao_mv: tensao_uv / 1000,
                base_mhz: (base_khz / 1000) as i32,
                offset_mhz: offset_khz / 1000,
            });
        }
        pontos.sort_by_key(|p| (p.tensao_mv, p.indice));
        sanidade_pontos_vf(&pontos, bits_mascara)?;
        Ok(CurvaBruta { mascara, pontos })
    }

    /// Escreve offsets (MHz) por índice, read-modify-write da
    /// tabela inteira preservando type/rsvd, e lê de volta.
    /// Antes de escrever relê a curva e confere máscara e
    /// sanidade: layout mudado entre leitura e escrita recusa.
    /// Leitura de volta: divergência pontual pequena vira
    /// aviso (driver arredondou), 0 confirmados ou divergência
    /// grande na maioria é erro, nunca "ok" fingido.
    /// Devolve (aceitos relidos, avisos de ajuste do driver).
    fn escrever_offsets(
        nvapi: &Nvapi,
        mascara_esperada: [u32; 8],
        offsets: &[(u16, i32)],
    ) -> Result<(Vec<(u16, i32)>, Vec<String>), String> {
        if offsets.is_empty() {
            return Err("nenhum offset para escrever".into());
        }
        let curva_antes = ler_curva(nvapi)?;
        if curva_antes.mascara != mascara_esperada {
            return Err(
                "layout NVAPI mudou entre leitura e escrita (máscara VF diferente) — escrita recusada"
                    .into(),
            );
        }
        for (indice, _) in offsets {
            if !curva_antes.pontos.iter().any(|p| p.indice == *indice) {
                return Err(format!(
                    "ponto VF {indice} sumiu da curva relida — escrita recusada"
                ));
            }
        }
        let mut control = vec![0u8; VF_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, VF_CONTROL_TAM));
        for (i, item) in mascara_esperada.iter().enumerate() {
            gravar_u32(&mut control, 4 + i * 4, *item);
        }
        nvapi.chamar(ID_VF_GET_CONTROL, &mut control)?;
        for (indice, offset_mhz) in offsets {
            let i = *indice as usize;
            if i >= VF_PONTOS {
                return Err(format!("índice VF {indice} fora da tabela"));
            }
            let tipo = ler_u32(&control, 68 + i * 36);
            let offset_atual_khz = ler_i32(&control, 68 + i * 36 + 20);
            if tipo != 0 || offset_atual_khz.abs() > 2_000_000 {
                return Err(format!(
                    "layout NVAPI suspeito no controle VF {indice}: tipo {tipo} offset {offset_atual_khz} kHz — escrita recusada"
                ));
            }
            gravar_i32(
                &mut control,
                68 + i * 36 + 20,
                (*offset_mhz).clamp(-OFFSET_MAX_MHZ, OFFSET_MAX_MHZ) * 1000,
            );
        }
        nvapi.chamar(ID_VF_SET_CONTROL, &mut control)?;
        // Leitura de volta honesta e tolerante (0.9.8).
        let curva = ler_curva(nvapi)
            .map_err(|e| format!("escrito, mas a leitura de volta falhou: {e}"))?;
        let aceitos: Vec<(u16, i32)> = offsets
            .iter()
            .filter_map(|(indice, _)| {
                curva
                    .pontos
                    .iter()
                    .find(|p| p.indice == *indice)
                    .map(|p| (*indice, p.offset_mhz))
            })
            .collect();
        let avisos = avaliar_leitura_volta_vf(offsets, &aceitos)?;
        Ok((aceitos, avisos))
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
        let quantidade_bruta = ler_u32(&status, 4);
        if quantidade_bruta > 32 {
            return Err(format!(
                "layout NVAPI suspeito: {quantidade_bruta} fans no status — leitura recusada"
            ));
        }
        let quantidade = quantidade_bruta as usize;
        let mut control = vec![0u8; FAN_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, FAN_CONTROL_TAM));
        let control_ok = nvapi.chamar(ID_FAN_GET_CONTROL, &mut control).is_ok();
        let qtd_control = if control_ok {
            let bruta = ler_u32(&control, 8);
            if bruta > 32 {
                return Err(format!(
                    "layout NVAPI suspeito: {bruta} fans no controle — leitura recusada"
                ));
            }
            bruta as usize
        } else {
            0
        };
        let mut fans = Vec::new();
        for i in 0..quantidade {
            let item = 40 + i * 52;
            let id = ler_u32(&status, item);
            if fans.iter().any(|f: &FanGpu| f.id == id) {
                return Err(format!(
                    "layout NVAPI suspeito: fan {id} repetido — leitura recusada"
                ));
            }
            let rpm = ler_u32(&status, item + 4);
            let min = ler_u32(&status, item + 8);
            let max = ler_u32(&status, item + 12);
            let nivel = ler_u32(&status, item + 16);
            let (mut manual, mut nivel_controle) = (false, None);
            for j in 0..qtd_control {
                let citem = 44 + j * 44;
                if ler_u32(&control, citem) == id {
                    let modo = ler_u32(&control, citem + 8);
                    if modo > 1 {
                        return Err(format!(
                            "layout NVAPI suspeito: fan {id} modo {modo} — leitura recusada"
                        ));
                    }
                    manual = modo == 1;
                    let nivel_c = ler_u32(&control, citem + 4);
                    nivel_controle = if nivel_c <= 100 { Some(nivel_c) } else { None };
                }
            }
            let faixa_valida = min <= max && max > 0 && max <= 100;
            fans.push(FanGpu {
                id,
                rpm: Some(rpm),
                nivel_pct: if nivel <= 100 { Some(nivel) } else { None },
                nivel_controle_pct: nivel_controle,
                min_pct: if faixa_valida { Some(min) } else { None },
                max_pct: if faixa_valida { Some(max) } else { None },
                manual,
            });
        }
        Ok(fans)
    }

    /// Define nível manual (%) em todos os fans, ou volta ao
    /// automático (None). Manual exige min/max lidos de cada fan
    /// e prende o nível à faixa de cada um; automático escreve
    /// direto (só o read-modify-write do controle, sem depender
    /// de leitura de status/modo anterior). Leitura de volta
    /// confere modo e nível de controle relidos contra o pedido.
    fn escrever_fans(nvapi: &Nvapi, nivel_pct: Option<u32>) -> Result<Vec<FanGpu>, String> {
        let mut control = vec![0u8; FAN_CONTROL_TAM];
        gravar_u32(&mut control, 0, versao(1, FAN_CONTROL_TAM));
        nvapi.chamar(ID_FAN_GET_CONTROL, &mut control)?;
        let quantidade_bruta = ler_u32(&control, 8);
        if quantidade_bruta == 0 || quantidade_bruta > 32 {
            return Err(format!(
                "driver não expôs controle de fan da GPU ({quantidade_bruta} coolers)"
            ));
        }
        let quantidade = quantidade_bruta as usize;
        // Esperado por cooler, para conferir a leitura de volta.
        let mut esperado: Vec<(u32, Option<u32>)> = Vec::new();
        let status_fans = match nivel_pct {
            Some(_) => Some(ler_fans(nvapi)?),
            None => None,
        };
        for i in 0..quantidade {
            let item = 44 + i * 44;
            let id = ler_u32(&control, item);
            let modo_atual = ler_u32(&control, item + 8);
            if modo_atual > 1 {
                return Err(format!(
                    "layout NVAPI suspeito: fan {id} modo {modo_atual} — escrita recusada"
                ));
            }
            match nivel_pct {
                Some(nivel) => {
                    let fan = status_fans
                        .as_ref()
                        .and_then(|fans| fans.iter().find(|f| f.id == id))
                        .ok_or_else(|| {
                            format!("fan {id} sem status lido — escrita recusada")
                        })?;
                    let (min, max) = match (fan.min_pct, fan.max_pct) {
                        (Some(min), Some(max)) => (min, max),
                        _ => {
                            return Err(format!(
                                "fan {id} sem faixa min/max lida — nível manual desabilitado"
                            ))
                        }
                    };
                    let preso = nivel.clamp(min, max);
                    gravar_u32(&mut control, item + 4, preso);
                    gravar_u32(&mut control, item + 8, 1); // manual
                    esperado.push((id, Some(preso)));
                }
                None => {
                    gravar_u32(&mut control, item + 4, 0);
                    gravar_u32(&mut control, item + 8, 0); // auto
                    esperado.push((id, None));
                }
            }
        }
        nvapi.chamar(ID_FAN_SET_CONTROL, &mut control)?;
        let fans = ler_fans(nvapi)
            .map_err(|e| format!("escrito, mas a leitura de volta do fan falhou: {e}"))?;
        if fans.is_empty() {
            return Err(
                "leitura de volta achou 0 fans — sucesso não confirmado".into(),
            );
        }
        for (id, nivel_esperado) in &esperado {
            let Some(fan) = fans.iter().find(|f| f.id == *id) else {
                return Err(format!(
                    "fan {id} sumiu na leitura de volta — sucesso não confirmado"
                ));
            };
            match nivel_esperado {
                Some(nivel) => {
                    if !fan.manual {
                        return Err(format!(
                            "fan {id} relido em automático, pedido manual {nivel}%"
                        ));
                    }
                    match fan.nivel_controle_pct {
                        Some(relido) if relido.abs_diff(*nivel) <= 1 => {}
                        Some(relido) => {
                            return Err(format!(
                                "fan {id} relido em {relido}% no controle, pedido {nivel}%"
                            ))
                        }
                        None => {
                            return Err(format!(
                                "fan {id} sem nível de controle relido — sucesso não confirmado"
                            ))
                        }
                    }
                }
                None => {
                    if fan.manual {
                        return Err(format!(
                            "fan {id} relido em manual, pedido automático"
                        ));
                    }
                }
            }
        }
        Ok(fans)
    }

    fn descrever_fans(fans: &[FanGpu]) -> String {
        fans.iter()
            .map(|f| {
                format!(
                    "fan {}: {}%{}",
                    f.id,
                    f.nivel_controle_pct
                        .or(f.nivel_pct)
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "sem leitura".into()),
                    if f.manual { " manual" } else { " automático" }
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    // ---------------- NVML (oficial, documentada) ----------------
    type NvmlRet = i32;
    struct Nvml {
        modulo: Handle,
        aparelhos: Vec<usize>,
        aparelho: usize,
        nome: Option<String>,
        driver: Option<String>,
        /// PCI (bus, device) de cada aparelho, quando exposto.
        pci: Vec<Option<(u32, u32)>>,
        identidades: Vec<IdentidadeGpu>,
        pci_cru: Vec<String>,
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
            let modulo = carregar_system32("nvml.dll")
                .map_err(|e| format!("sem GPU NVIDIA — {e}"))?;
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
            let quantidade: u32 = match simbolo::<
                unsafe extern "system" fn(*mut u32) -> NvmlRet,
            >(modulo, "nvmlDeviceGetCount_v2")
            .or_else(|| simbolo(modulo, "nvmlDeviceGetCount"))
            {
                Some(contar) => {
                    let mut q: u32 = 0;
                    if unsafe { contar(&mut q) } != 0 || q == 0 || q > 64 {
                        unsafe { FreeLibrary(modulo) };
                        return Err("NVML não achou GPU NVIDIA".into());
                    }
                    q
                }
                None => 1,
            };
            let mut aparelhos = Vec::new();
            for indice in 0..quantidade {
                let mut aparelho: usize = 0;
                if unsafe { pegar(indice, &mut aparelho) } == 0 && aparelho != 0 {
                    aparelhos.push(aparelho);
                }
            }
            if aparelhos.is_empty() {
                unsafe { FreeLibrary(modulo) };
                return Err("NVML não achou GPU NVIDIA".into());
            }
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
            let mut nvml = Nvml {
                modulo,
                aparelho: aparelhos[0],
                aparelhos,
                nome: None,
                driver,
                pci: Vec::new(),
                identidades: Vec::new(),
                pci_cru: Vec::new(),
            };
            nvml.pci = nvml
                .aparelhos
                .iter()
                .map(|aparelho| nvml.pci_do_aparelho(*aparelho))
                .collect();
            nvml.identidades = nvml
                .aparelhos
                .iter()
                .enumerate()
                .map(|(i, aparelho)| IdentidadeGpu {
                    pci: nvml.pci.get(i).copied().flatten(),
                    nome: nvml.nome_do_aparelho(*aparelho),
                    device_id: nvml.device_id_do_aparelho(*aparelho),
                })
                .collect();
            nvml.pci_cru = nvml
                .aparelhos
                .iter()
                .enumerate()
                .map(|(i, aparelho)| format!(
                    "NVML[{i}] nome={:?} pci(bus,device)={:?} deviceId={:?} cru={}",
                    nvml.identidades[i].nome,
                    nvml.identidades[i].pci,
                    nvml.identidades[i].device_id.map(|d| format!("{d:#010x}")),
                    nvml.pci_cru_do_aparelho(*aparelho)))
                .collect();
            nvml.escolher(0);
            Ok(nvml)
        }


        fn pci_buffer(&self, aparelho: usize) -> Option<[u8; 128]> {
            let f: unsafe extern "system" fn(usize, *mut u8) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceGetPciInfo_v3")
                    .or_else(|| simbolo(self.modulo, "nvmlDeviceGetPciInfo_v2"))?;
            let mut buffer = [0u8; 128];
            if unsafe { f(aparelho, buffer.as_mut_ptr()) } != 0 { return None; }
            Some(buffer)
        }
        fn device_id_do_aparelho(&self, aparelho: usize) -> Option<u32> {
            let buffer = self.pci_buffer(aparelho)?;
            let dev = ler_u32(&buffer, 44);
            if dev != 0 { Some(dev) } else { None }
        }
        fn pci_cru_do_aparelho(&self, aparelho: usize) -> String {
            match self.pci_buffer(aparelho) {
                Some(buffer) => {
                    let fim = buffer[..32].iter().position(|b| *b == 0).unwrap_or(32);
                    format!("busId={:?} domain={} bus={} device={} pciDeviceId={:#010x} subSystemId={:#010x}",
                        String::from_utf8_lossy(&buffer[..fim]),
                        ler_u32(&buffer, 32), ler_u32(&buffer, 36),
                        ler_u32(&buffer, 40), ler_u32(&buffer, 44),
                        ler_u32(&buffer, 48))
                }
                None => "sem nvmlDeviceGetPciInfo_v3/_v2 ou recusado".into(),
            }
        }
        fn nome_do_aparelho(&self, aparelho: usize) -> Option<String> {
            simbolo::<unsafe extern "system" fn(usize, *mut u8, u32) -> NvmlRet>(
                self.modulo, "nvmlDeviceGetName")
            .and_then(|f| {
                let mut buffer = [0u8; 96];
                if unsafe { f(aparelho, buffer.as_mut_ptr(), 96) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(96);
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if texto.is_empty() { None } else { Some(texto) }
                } else { None }
            })
        }

        fn pci_do_aparelho(&self, aparelho: usize) -> Option<(u32, u32)> {
            // nvmlPciInfo v2/v3: busId[32], domain, bus, device…
            // Só _v3/_v2 têm esse layout; a v1 (busId[16]) não é
            // usada — sem _v2/_v3 o casamento fica impossível e
            // a escrita desabilita quando há NVAPI junto.
            let f: unsafe extern "system" fn(usize, *mut u8) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceGetPciInfo_v3")
                    .or_else(|| simbolo(self.modulo, "nvmlDeviceGetPciInfo_v2"))?;
            let mut buffer = [0u8; 128];
            if unsafe { f(aparelho, buffer.as_mut_ptr()) } != 0 {
                return None;
            }
            let bus = ler_u32(&buffer, 36);
            let device = ler_u32(&buffer, 40);
            if bus <= 255 && device <= 31 {
                Some((bus, device))
            } else {
                None
            }
        }

        fn escolher(&mut self, indice: usize) {
            if let Some(aparelho) = self.aparelhos.get(indice) {
                self.aparelho = *aparelho;
            }
            self.nome = simbolo::<unsafe extern "system" fn(usize, *mut u8, u32) -> NvmlRet>(
                self.modulo,
                "nvmlDeviceGetName",
            )
            .and_then(|f| {
                let mut buffer = [0u8; 96];
                if unsafe { f(self.aparelho, buffer.as_mut_ptr(), 96) } == 0 {
                    let fim = buffer.iter().position(|b| *b == 0).unwrap_or(96);
                    let texto = String::from_utf8_lossy(&buffer[..fim]).trim().to_string();
                    if texto.is_empty() { None } else { Some(texto) }
                } else {
                    None
                }
            });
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
        /// Lock real de clock NVML (0.9.8, equivalente ao
        /// Ctrl+L do Afterburner): símbolo presente?
        fn tem_lock_clock(&self) -> bool {
            simbolo::<unsafe extern "system" fn(usize, u32, u32) -> NvmlRet>(
                self.modulo,
                "nvmlDeviceSetGpuLockedClocks",
            )
            .is_some()
                && simbolo::<unsafe extern "system" fn(usize) -> NvmlRet>(
                    self.modulo,
                    "nvmlDeviceResetGpuLockedClocks",
                )
                .is_some()
        }
        fn travar_clock(&self, min_mhz: u32, max_mhz: u32) -> Result<(), String> {
            let f: unsafe extern "system" fn(usize, u32, u32) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceSetGpuLockedClocks")
                    .ok_or("driver não expõe nvmlDeviceSetGpuLockedClocks")?;
            let codigo = unsafe { f(self.aparelho, min_mhz, max_mhz) };
            if codigo == 0 {
                Ok(())
            } else {
                Err(format!(
                    "{} (lock de clock NVML; GeForce pode recusar nesta placa/driver)",
                    self.erro_texto(codigo)
                ))
            }
        }
        fn destravar_clock(&self) -> Result<(), String> {
            let f: unsafe extern "system" fn(usize) -> NvmlRet =
                simbolo(self.modulo, "nvmlDeviceResetGpuLockedClocks")
                    .ok_or("driver não expõe nvmlDeviceResetGpuLockedClocks")?;
            let codigo = unsafe { f(self.aparelho) };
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
            if unsafe { f(self.aparelho, 0, &mut temp) } == 0 {
                // >120 °C é emergência (100%), não "sem leitura".
                temp_de_leitura(temp)
            } else {
                None
            }
        }
        // Temp limit = limiar acústico NVML (enum documentado:
        // ACOUSTIC_MIN=4, ACOUSTIC_CURR=5, ACOUSTIC_MAX=6).
        fn temp_limiar(&self, tipo: u32) -> Option<i32> {
            self.temp_limiar_codigo(tipo).0
        }
        /// (valor, código cru NVML; None = símbolo ausente).
        fn temp_limiar_codigo(&self, tipo: u32) -> (Option<i32>, Option<i32>) {
            let f: unsafe extern "system" fn(usize, u32, *mut i32) -> NvmlRet =
                match simbolo(self.modulo, "nvmlDeviceGetTemperatureThreshold") {
                    Some(f) => f,
                    None => return (None, None),
                };
            let mut valor: i32 = 0;
            let codigo = unsafe { f(self.aparelho, tipo, &mut valor) };
            if codigo == 0 && (0..=120).contains(&valor) {
                (Some(valor), Some(codigo))
            } else {
                (None, Some(codigo))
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

        /// Faixa de memória lida: API nova
        /// `nvmlDeviceGetClockOffsets` (555+, a MinMaxVfOffset
        /// foi depreciada) e depois a antiga. 0..0 = sem faixa.
        fn mem_faixa_lida(&self) -> Option<(i32, i32)> {
            if let Some(f) = simbolo::<unsafe extern "system" fn(usize, *mut u8) -> NvmlRet>(
                self.modulo, "nvmlDeviceGetClockOffsets")
            {
                // nvmlClockOffset_t: version,type,pstate,offset,
                // min,max (24 B); version=(1<<24)|24; MEM=2; P0=0.
                let mut buffer = [0u8; 24];
                buffer[0..4].copy_from_slice(&((1u32 << 24) | 24).to_le_bytes());
                buffer[4..8].copy_from_slice(&2u32.to_le_bytes());
                if unsafe { f(self.aparelho, buffer.as_mut_ptr()) } == 0 {
                    let faixa = faixa_efetiva(
                        Some((ler_i32(&buffer, 16), ler_i32(&buffer, 20))),
                        MEM_OFFSET_LIMITES_MHZ);
                    if let Some(faixa) = faixa.filter(|f| *f != (0, 0)) {
                        return Some(faixa);
                    }
                }
            }
            faixa_efetiva(
                self.ler_par_i32("nvmlDeviceGetMemClkMinMaxVfOffset"),
                MEM_OFFSET_LIMITES_MHZ)
            .filter(|f| *f != (0, 0))
        }
        /// Offset atual de memoria: API nova GetClockOffsets
        /// (campo offset) e fallback a antiga. A antiga nao
        /// responde no GeForce/driver 621.61 (print 0.9.4).
        fn mem_offset_atual(&self) -> Option<i32> {
            if let Some(f) = simbolo::<unsafe extern "system" fn(usize, *mut u8) -> NvmlRet>(
                self.modulo, "nvmlDeviceGetClockOffsets")
            {
                let mut buffer = [0u8; 24];
                buffer[0..4].copy_from_slice(&((1u32 << 24) | 24).to_le_bytes());
                buffer[4..8].copy_from_slice(&2u32.to_le_bytes());
                if unsafe { f(self.aparelho, buffer.as_mut_ptr()) } == 0 {
                    return Some(ler_i32(&buffer, 12));
                }
            }
            self.ler_i32("nvmlDeviceGetMemClkVfOffset")
        }
        fn escrever_mem_offset(&self, alvo: i32) -> Result<(), String> {
            if let Some(f) = simbolo::<unsafe extern "system" fn(usize, *mut u8) -> NvmlRet>(
                self.modulo, "nvmlDeviceSetClockOffsets")
            {
                let mut buffer = [0u8; 24];
                buffer[0..4].copy_from_slice(&((1u32 << 24) | 24).to_le_bytes());
                buffer[4..8].copy_from_slice(&2u32.to_le_bytes());
                buffer[12..16].copy_from_slice(&alvo.to_le_bytes());
                let codigo = unsafe { f(self.aparelho, buffer.as_mut_ptr()) };
                if codigo == 0 {
                    return Ok(());
                }
                // Sem privilegio a nova tambem recusa: devolve o
                // erro dela (nao mascara com a antiga).
                return Err(self.erro_texto(codigo));
            }
            self.escrever_i32("nvmlDeviceSetMemClkVfOffset", alvo)
        }
        fn mem_faixa(&self) -> Option<(i32, i32)> {
            Some(faixa_ou_conservadora(self.mem_faixa_lida(),
                MEM_OFFSET_CONSERVADOR_MHZ).0)
        }
        fn temp_faixa_lida(&self) -> Option<(i32, i32)> {
            let lida = match (self.temp_limiar(4), self.temp_limiar(6)) {
                (Some(min), Some(max)) => Some((min, max)),
                _ => None,
            };
            faixa_efetiva(lida, TEMP_LIMIT_LIMITES_C)
        }
        fn temp_faixa(&self) -> Option<(i32, i32)> {
            Some(faixa_ou_conservadora(self.temp_faixa_lida(),
                TEMP_LIMIT_CONSERVADOR_C).0)
        }
        /// (padrão mW, atual mW, faixa % efetiva, faixa mW da placa)
        fn power_info(&self) -> Option<(u32, Option<u32>, (i32, i32), (u32, u32))> {
            let padrao = self.ler_u32("nvmlDeviceGetPowerManagementDefaultLimit")?;
            // Sanidade: padrão plausível de placa (10 W–2000 W).
            if !(10_000..=2_000_000).contains(&padrao) {
                return None;
            }
            let (min_mw, max_mw) =
                self.ler_par_u32("nvmlDeviceGetPowerManagementLimitConstraints")?;
            if min_mw == 0 || min_mw > max_mw || max_mw > 2_000_000 {
                return None;
            }
            let faixa_pct = faixa_efetiva(
                Some((
                    (min_mw as f64 / padrao as f64 * 100.0).round() as i32,
                    (max_mw as f64 / padrao as f64 * 100.0).round() as i32,
                )),
                POWER_LIMIT_LIMITES_PCT,
            )?;
            let atual = self.ler_u32("nvmlDeviceGetPowerManagementLimit");
            Some((padrao, atual, faixa_pct, (min_mw, max_mw)))
        }
    }

    // ---------------- Gerenciador ----------------

    /// Valores de antes do primeiro aplicar nesta sessão, para
    /// reset/fechar restaurarem o que foi mexido (incl. temp
    /// limit). `None` = ainda não guardado/não mexido.
    #[derive(Default)]
    struct Originais {
        offsets_vf: Option<Vec<(u16, i32)>>,
        mem_mhz: Option<i32>,
        power_mw: Option<u32>,
        temp_limit_c: Option<i32>,
        /// Some(None) = fan estava automático; Some(Some(pct)) =
        /// estava manual nesse nível (todos os fans iguais).
        fan: Option<Option<u32>>,
    }

    struct Interno {
        nvapi: Option<Nvapi>,
        nvml: Option<Nvml>,
        motivo: Option<String>,
        /// NVAPI e NVML presentes mas sem casamento PCI seguro:
        /// toda escrita desabilitada com este motivo.
        escrita_desabilitada: Option<String>,
        modo_fan: ModoFan,
        ultimo_pct_fan: Option<u32>,
        falhas_tick: u32,
        proxima_tentativa_tick: u64,
        tick_contador: u64,
        aviso_fan: Option<String>,
        /// Algo foi escrito (ou tentado) nesta sessão: fechar
        /// restaura. Marcado antes da escrita, para escrita
        /// parcial com leitura de volta falha também restaurar.
        aplicado: bool,
        originais: Originais,
        /// Clock travado via NVML nesta sessão (helper).
        clock_travado: Option<i32>,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum ModoAplicar {
        Aplicar,
        /// Botão Reset: padrão da placa (ou original guardado).
        Reset,
        /// Fechar: só restaura o que esta sessão mexeu.
        Fechar,
    }

    /// Cliente do helper elevado (0.9.5): pasta de sessao com
    /// pedido/resposta em arquivo + token aleatorio.
    struct HelperCliente {
        dir: std::path::PathBuf,
        token: String,
        seq: u64,
    }

    pub struct GerenciadorTuning {
        interno: Mutex<Interno>,
        /// Some = helper elevado vivo nesta sessao (UAC ja dado).
        helper: Mutex<Option<HelperCliente>>,
        /// true dentro do processo helper: escreve direto.
        local: bool,
        /// Ultimo estado relido pelo helper (memoria/temp atuais).
        cache_helper: Mutex<Option<EstadoTuning>>,
    }

    // Os handles NVAPI/NVML só são usados sob o Mutex interno;
    // compartilhar o gerenciador entre threads é seguro.
    unsafe impl Send for GerenciadorTuning {}
    unsafe impl Sync for GerenciadorTuning {}

    impl GerenciadorTuning {
        pub fn novo() -> Self {
            Self::novo_modo(false)
        }

        /// Dentro do helper elevado: escrita direta, sem UAC novo.
        pub fn novo_local() -> Self {
            Self::novo_modo(true)
        }

        fn novo_modo(local: bool) -> Self {
            let (mut nvapi, motivo_nvapi) = match Nvapi::abrir() {
                Ok(n) => (Some(n), None),
                Err(e) => (None, Some(e)),
            };
            let (mut nvml, motivo_nvml) = match Nvml::abrir() {
                Ok(n) => (Some(n), None),
                Err(e) => (None, Some(e)),
            };
            // Casamento NVAPI×NVML na mesma GPU (robusto, 0.9.4):
            // PCI exato, PCI só-bus único, ou GPU única dos dois
            // lados com mesmo nome/device id. Valores crus dos
            // dois lados sempre no log p/ diagnóstico.
            let mut escrita_desabilitada: Option<String> = None;
            if let (Some(api), Some(ml)) = (&mut nvapi, &mut nvml) {
                for linha in api.pci_cru.iter().chain(ml.pci_cru.iter()) {
                    crate::log(&format!("tuning GPU identidade: {linha}"));
                }
                match casar_gpu_robusto(&api.identidades, &ml.identidades) {
                    Some((i, j, metodo)) => {
                        api.escolher(i);
                        ml.escolher(j);
                        crate::log(&format!(
                            "tuning GPU casada ({}): {}",
                            metodo.rotulo(),
                            ml.nome.clone().unwrap_or_else(|| "?".into())
                        ));
                    }
                    None => {
                        escrita_desabilitada = Some(
                            "NVAPI e NVML não casaram na mesma GPU (PCI/nome/device id) — escrita de tuning desabilitada; valores crus no log"
                                .into(),
                        );
                        crate::log(
                            "tuning GPU: sem casamento NVAPI×NVML, escrita desabilitada",
                        );
                    }
                }
            }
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
                helper: Mutex::new(None),
                local,
                cache_helper: Mutex::new(None),
                interno: Mutex::new(Interno {
                    nvapi,
                    nvml,
                    motivo,
                    escrita_desabilitada,
                    modo_fan: ModoFan::Automatico,
                    ultimo_pct_fan: None,
                    falhas_tick: 0,
                    proxima_tentativa_tick: 0,
                    tick_contador: 0,
                    aviso_fan: None,
                    aplicado: false,
                    originais: Originais::default(),
                    clock_travado: None,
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
            estado.clock_travado_mhz = interno.clock_travado;
            let escrita_liberada = interno.escrita_desabilitada.is_none();
            if let Some(motivo) = &interno.escrita_desabilitada {
                estado.avisos.push(classificar_erro_tuning(motivo));
            }
            let mut temp_legivel = false;
            if let Some(nvml) = &interno.nvml {
                estado.gpu_nome = nvml.nome.clone();
                estado.driver = nvml.driver.clone();
                estado.mem_offset_mhz = nvml.mem_offset_atual();
                estado.mem_offset_faixa = nvml.mem_faixa();
                if nvml.mem_faixa_lida().is_none() {
                    estado.avisos.push(format!(
                        "memória: driver não expôs faixa MinMax — faixa conservadora {}..{:+} MHz (uso próprio; o driver pode recusar na escrita)",
                        MEM_OFFSET_CONSERVADOR_MHZ.0, MEM_OFFSET_CONSERVADOR_MHZ.1
                    ));
                }
                match nvml.power_info() {
                    Some((padrao, atual, faixa_pct, _)) => {
                        estado.power_padrao_w = Some(padrao as f64 / 1000.0);
                        estado.power_limit_faixa_pct = Some(faixa_pct);
                        if let Some(atual) = atual {
                            estado.power_limit_pct =
                                Some((atual as f64 / padrao as f64 * 100.0).round() as i32);
                        }
                    }
                    None => estado.avisos.push(
                        "power limit: driver não expôs padrão/faixa — controle desabilitado"
                            .into(),
                    ),
                }
                temp_legivel = nvml.temp_c().is_some();
                estado.escrita.memoria =
                    escrita_liberada && estado.mem_offset_faixa.is_some();
                estado.escrita.power_limit =
                    escrita_liberada && estado.power_limit_faixa_pct.is_some();
                estado.escrita.clock_lock =
                    escrita_liberada && nvml.tem_lock_clock();
                if escrita_liberada && !nvml.tem_lock_clock() {
                    estado.avisos.push(
                        "lock real de clock: driver não expõe nvmlDeviceSetGpuLockedClocks — botão desabilitado"
                            .into(),
                    );
                }
            } else {
                estado.avisos.push(
                    "NVML indisponível: memória, power limit, temp limit e temperatura do failsafe fora"
                        .into(),
                );
            }
            if let Some(nvapi) = &interno.nvapi {
                if estado.gpu_nome.is_none() {
                    estado.gpu_nome = nvapi.nome.clone();
                }
                match ler_curva(nvapi) {
                    Ok(curva) => {
                        estado.curva = curva.pontos;
                        estado.core_offset_faixa =
                            Some((CORE_OFFSET_MIN_MHZ, CORE_OFFSET_MAX_MHZ));
                        estado.escrita.curva_vf = escrita_liberada;
                        estado.escrita.core_offset = escrita_liberada;
                    }
                    Err(e) => estado.avisos.push(format!(
                        "curva VF só de leitura — {}",
                        classificar_erro_tuning(&e)
                    )),
                }
                estado.tensao_mv = ler_tensao_mv(nvapi);
                match ler_fans(nvapi) {
                    Ok(fans) => {
                        estado.fan_faixa_pct = faixa_fan_agregada(&fans);
                        if estado.fan_faixa_pct.is_none() {
                            estado.avisos.push(
                                "fans da GPU: sem faixa min/max lida — manual/curva desabilitados"
                                    .into(),
                            );
                        }
                        estado.fans = fans;
                    }
                    Err(e) => estado.avisos.push(format!("fans da GPU: {e}")),
                }
                estado.escrita.fan_automatico = escrita_liberada;
                let fan_com_failsafe = escrita_liberada
                    && estado.fan_faixa_pct.is_some()
                    && temp_legivel;
                estado.escrita.fan_manual = fan_com_failsafe;
                estado.escrita.curva_fan = fan_com_failsafe;
                if estado.fan_faixa_pct.is_some() && !temp_legivel {
                    estado.avisos.push(
                        "fan manual/curva desabilitados: sem leitura de temperatura para o failsafe"
                            .into(),
                    );
                }
            } else {
                estado
                    .avisos
                    .push("NVAPI indisponível: curva VF e fans da GPU fora".into());
            }
            // Temp limit (0.9.6): políticas térmicas NVAPI
            // primeiro (caminho das ferramentas de OC); limiar
            // acústico NVML depois; nenhum dos dois = controle
            // desabilitado declarado, sem faixa conservadora
            // fingindo escrita que o driver não aceita ler.
            {
                let (politicas, cod_info, cod_status) = match &interno.nvapi {
                    Some(nvapi) => nvapi.temp_limit_politicas(),
                    None => (None, None, None),
                };
                let (acustico, cod_acustico) = match &interno.nvml {
                    Some(nvml) => nvml.temp_limiar_codigo(5),
                    None => (None, None),
                };
                if let Some((atual, faixa)) = politicas {
                    estado.temp_limit_c = Some(atual);
                    estado.temp_limit_faixa = Some(faixa);
                    estado.escrita.temp_limit = escrita_liberada;
                } else if let Some(atual) = acustico {
                    estado.temp_limit_c = Some(atual);
                    estado.temp_limit_faixa =
                        interno.nvml.as_ref().and_then(|n| n.temp_faixa());
                    estado.escrita.temp_limit =
                        escrita_liberada && estado.temp_limit_faixa.is_some();
                } else if interno.nvapi.is_some() || interno.nvml.is_some() {
                    estado.temp_limit_c = None;
                    estado.temp_limit_faixa = None;
                    estado.escrita.temp_limit = false;
                    estado.avisos.push(format!(
                        "temp limit: driver não expôs leitura (políticas térmicas NVAPI info {cod_info:?}/status {cod_status:?}; limiar acústico NVML {cod_acustico:?}) — controle desabilitado"
                    ));
                    static LOG_TEMP: std::sync::Once = std::sync::Once::new();
                    LOG_TEMP.call_once(|| {
                        crate::log(&format!(
                            "tuning temp limit sem leitura: NVAPI ClientThermalPoliciesGetInfo codigo {cod_info:?}, GetStatus {cod_status:?}; NVML GetTemperatureThreshold(ACOUSTIC_CURR=5) codigo {cod_acustico:?} — controle desabilitado"
                        ));
                    });
                }
            }
            if let Some(aviso) = &interno.aviso_fan {
                estado.avisos.push(aviso.clone());
            }
            drop(interno);
            if !self.local {
                if let Ok(cache) = self.cache_helper.lock() {
                    if let Some(helper_estado) = &*cache {
                        if estado.mem_offset_mhz.is_none() {
                            estado.mem_offset_mhz = helper_estado.mem_offset_mhz;
                        }
                        if estado.temp_limit_c.is_none() {
                            estado.temp_limit_c = helper_estado.temp_limit_c;
                        }
                        // Clock travado mora no helper: o estado
                        // dele manda (travar/destravar/reset).
                        estado.clock_travado_mhz =
                            helper_estado.clock_travado_mhz;
                    }
                }
                if self.helper_ativo() {
                    estado.avisos.push(
                        "helper elevado de tuning ativo (UAC ja dado nesta sessao)"
                            .into(),
                    );
                }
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


        // ---------- Helper elevado (0.9.5) ----------
        // O driver exige administrador para escrita NVAPI/NVML.
        // Aplicar/Reset sobe o proprio exe com UAC uma vez; o
        // helper fica vivo p/ tick da curva de fan e restauracao
        // ao fechar. App principal segue sem admin.

        fn helper_ativo(&self) -> bool {
            self.helper.lock().map(|h| h.is_some()).unwrap_or(false)
        }

        fn enviar_helper(
            &self,
            acao: &str,
            perfil: Option<PerfilTuning>,
            clock_mhz: Option<i32>,
        ) -> Result<RespostaHelper, String> {
            let mut guard = self
                .helper
                .lock()
                .map_err(|_| "helper de tuning envenenado".to_string())?;
            if guard.is_none() {
                *guard = Some(subir_helper()?);
            }
            let cliente = guard.as_mut().unwrap();
            cliente.seq += 1;
            let seq = cliente.seq;
            let pedido = PedidoHelper {
                token: cliente.token.clone(),
                seq,
                acao: acao.to_string(),
                perfil,
                clock_mhz,
            };
            escrever_json_atomico(&cliente.dir.join("pedido.json"), &pedido)?;
            let _ = std::fs::write(cliente.dir.join("heartbeat.txt"), seq.to_string());
            let prazo = std::time::Instant::now()
                + std::time::Duration::from_secs(30);
            loop {
                if let Ok(texto) =
                    std::fs::read_to_string(cliente.dir.join("resposta.json"))
                {
                    if let Ok(resposta) =
                        serde_json::from_str::<RespostaHelper>(&texto)
                    {
                        if resposta.seq == seq
                            && resposta.token == cliente.token
                        {
                            if let Some(estado) = &resposta.estado {
                                if let Ok(mut cache) = self.cache_helper.lock()
                                {
                                    *cache = Some(estado.clone());
                                }
                            }
                            return Ok(resposta);
                        }
                    }
                }
                if std::time::Instant::now() > prazo {
                    return Err(
                        "helper elevado nao respondeu em 30 s (detalhe no log)"
                            .into(),
                    );
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }

        fn aplicar_via_helper(
            &self,
            acao: &str,
            perfil: Option<PerfilTuning>,
        ) -> ResultadoAplicar {
            self.aplicar_via_helper_clock(acao, perfil, None)
        }

        fn aplicar_via_helper_clock(
            &self,
            acao: &str,
            perfil: Option<PerfilTuning>,
            clock_mhz: Option<i32>,
        ) -> ResultadoAplicar {
            match self.enviar_helper(acao, perfil, clock_mhz) {
                Ok(resposta) => {
                    if let Some(erro) = resposta.erro {
                        ResultadoAplicar::novo(vec![LinhaResultado::erro(
                            "Tuning (helper elevado)",
                            acao.into(),
                            erro,
                        )])
                    } else {
                        resposta.resultado.unwrap_or_else(|| {
                            ResultadoAplicar::novo(vec![LinhaResultado::erro(
                                "Tuning (helper elevado)",
                                acao.into(),
                                "helper respondeu sem resultado".into(),
                            )])
                        })
                    }
                }
                Err(e) => {
                    crate::log(&format!("tuning helper: {e}"));
                    ResultadoAplicar::novo(vec![LinhaResultado::erro(
                        "Tuning (helper elevado)",
                        acao.into(),
                        e,
                    )])
                }
            }
        }

        pub fn aplicar(&self, perfil: &PerfilTuning) -> ResultadoAplicar {
            if self.local {
                self.aplicar_modo(perfil, ModoAplicar::Aplicar)
            } else {
                self.aplicar_via_helper(
                    "aplicar",
                    Some(perfil.clone().validado()),
                )
            }
        }

        pub fn reset(&self) -> ResultadoAplicar {
            if self.local {
                self.aplicar_modo(
                    &PerfilTuning::padrao("padrão da placa"),
                    ModoAplicar::Reset,
                )
            } else {
                self.aplicar_via_helper("reset", None)
            }
        }

        /// Lock real de clock NVML (0.9.8): min=max no ponto
        /// escolhido, pelo helper elevado (UAC uma vez).
        /// Destrava no Reset, ao fechar (salvo manter ao
        /// fechar) e se o app sumir (heartbeat do helper).
        pub fn travar_clock(&self, mhz: i32) -> ResultadoAplicar {
            if self.local {
                self.travar_clock_local(mhz)
            } else {
                self.aplicar_via_helper_clock(
                    "travar-clock",
                    None,
                    Some(mhz),
                )
            }
        }

        pub fn destravar_clock(&self) -> ResultadoAplicar {
            if self.local {
                self.destravar_clock_local(true)
            } else {
                self.aplicar_via_helper("destravar-clock", None)
            }
        }

        fn travar_clock_local(&self, mhz: i32) -> ResultadoAplicar {
            let pedido = format!("travar clock em {mhz} MHz (min=max, NVML)");
            let mut interno = self.travar();
            if let Some(motivo) = &interno.escrita_desabilitada {
                return ResultadoAplicar::novo(vec![LinhaResultado::erro(
                    "Lock de clock (NVML)",
                    pedido,
                    classificar_erro_tuning(motivo),
                )]);
            }
            // Faixa da curva lida quando houver NVAPI; sem ela,
            // só a faixa dura de validar_clock_lock.
            let faixa_curva = interno.nvapi.as_ref().and_then(|nvapi| {
                ler_curva(nvapi).ok().and_then(|curva| {
                    let min = curva.pontos.iter().map(|p| p.base_mhz).min()?;
                    let max = curva.pontos.iter().map(|p| p.base_mhz).max()?;
                    Some((min, max))
                })
            });
            let alvo = match validar_clock_lock(mhz, faixa_curva) {
                Ok(alvo) => alvo,
                Err(e) => {
                    return ResultadoAplicar::novo(vec![
                        LinhaResultado::erro("Lock de clock (NVML)", pedido, e),
                    ])
                }
            };
            let Some(nvml) = &interno.nvml else {
                return ResultadoAplicar::novo(vec![LinhaResultado::erro(
                    "Lock de clock (NVML)",
                    pedido,
                    "NVML indisponível — clock não travado".into(),
                )]);
            };
            match nvml.travar_clock(alvo as u32, alvo as u32) {
                Ok(()) => {
                    interno.clock_travado = Some(alvo);
                    interno.aplicado = true;
                    crate::log(&format!(
                        "tuning lock de clock NVML travado em {alvo} MHz"
                    ));
                    ResultadoAplicar::novo(vec![LinhaResultado::ok(
                        "Lock de clock (NVML)",
                        pedido,
                        format!(
                            "driver aceitou travar em {alvo} MHz (NVML não expõe leitura de volta do lock); destrava no Reset/fechar"
                        ),
                    )])
                }
                Err(e) => ResultadoAplicar::novo(vec![LinhaResultado::erro(
                    "Lock de clock (NVML)",
                    pedido,
                    classificar_erro_tuning(&e),
                )]),
            }
        }

        /// `forcar` = botão Destravar: chama o Reset do NVML
        /// mesmo sem lock conhecido nesta sessão (sobra de
        /// sessão que caiu). Sem forçar, só destrava o que
        /// esta sessão travou.
        fn destravar_clock_local(&self, forcar: bool) -> ResultadoAplicar {
            let pedido = "destravar clock (NVML)".to_string();
            let mut interno = self.travar();
            if interno.clock_travado.is_none() && !forcar {
                return ResultadoAplicar::novo(vec![]);
            }
            let estava = interno.clock_travado;
            let Some(nvml) = &interno.nvml else {
                return ResultadoAplicar::novo(vec![LinhaResultado::erro(
                    "Lock de clock (NVML)",
                    pedido,
                    "NVML indisponível — não consegui destravar o clock".into(),
                )]);
            };
            match nvml.destravar_clock() {
                Ok(()) => {
                    interno.clock_travado = None;
                    crate::log("tuning lock de clock NVML destravado");
                    ResultadoAplicar::novo(vec![LinhaResultado::ok(
                        "Lock de clock (NVML)",
                        pedido,
                        match estava {
                            Some(mhz) => {
                                format!("clock destravado (estava em {mhz} MHz)")
                            }
                            None => "clock destravado (nenhum lock conhecido nesta sessão)".into(),
                        },
                    )])
                }
                Err(e) => ResultadoAplicar::novo(vec![LinhaResultado::erro(
                    "Lock de clock (NVML)",
                    pedido,
                    classificar_erro_tuning(&e),
                )]),
            }
        }

        fn aplicar_modo(
            &self,
            perfil: &PerfilTuning,
            modo: ModoAplicar,
        ) -> ResultadoAplicar {
            let perfil = perfil.clone().validado();
            let mut guard = self.travar();
            // Campos disjuntos: nvapi/nvml emprestados enquanto
            // aplicado/originais/modo mudam.
            let Interno {
                nvapi,
                nvml,
                escrita_desabilitada,
                modo_fan,
                ultimo_pct_fan,
                falhas_tick,
                proxima_tentativa_tick,
                aviso_fan,
                aplicado,
                originais,
                clock_travado,
                ..
            } = &mut *guard;
            let mut linhas: Vec<LinhaResultado> = Vec::new();
            let desabilitada = escrita_desabilitada.clone();

            // 1) Curva VF + offset uniforme do núcleo (NVAPI).
            let restaurar_vf = modo != ModoAplicar::Aplicar
                && originais.offsets_vf.is_some();
            let pular_vf = modo == ModoAplicar::Fechar && !restaurar_vf;
            if !pular_vf {
                if let Some(motivo) = &desabilitada {
                    linhas.push(LinhaResultado::erro(
                        "Curva VF / núcleo",
                        "aplicar".into(),
                        motivo.clone(),
                    ));
                } else if nvapi.is_none() {
                    linhas.push(LinhaResultado::erro(
                        "Curva VF / núcleo",
                        format!("núcleo {:+} MHz", perfil.core_offset_mhz),
                        "NVAPI indisponível — curva VF não escrita".into(),
                    ));
                } else if let Some(nvapi) = nvapi.as_ref() {
                    match ler_curva(nvapi) {
                        Ok(curva) => {
                            if restaurar_vf {
                                let offsets: Vec<(u16, i32)> = originais
                                    .offsets_vf
                                    .clone()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(|(i, o)| {
                                        (i, o.clamp(-OFFSET_MAX_MHZ, OFFSET_MAX_MHZ))
                                    })
                                    .collect();
                                let pedido = format!(
                                    "restaurar offsets originais ({} pontos)",
                                    offsets.len()
                                );
                                *aplicado = true;
                                match escrever_offsets(nvapi, curva.mascara, &offsets) {
                                    Ok((aceitos, avisos)) => {
                                        originais.offsets_vf = None;
                                        linhas.push(LinhaResultado::ok(
                                            "Curva VF / núcleo",
                                            pedido,
                                            format!(
                                                "offsets originais relidos ({} pontos){}",
                                                aceitos.len(),
                                                resumir_avisos_volta(&avisos)
                                            ),
                                        ));
                                    }
                                    Err(e) => linhas.push(LinhaResultado::erro(
                                        "Curva VF / núcleo",
                                        pedido,
                                        e,
                                    )),
                                }
                            } else {
                                let editados = if perfil.curva_vf.is_empty() {
                                    Ok(Vec::new())
                                } else {
                                    validar_curva(&curva.pontos, &perfil.curva_vf)
                                };
                                match editados.and_then(|editados| {
                                    offsets_finais(
                                        &curva.pontos,
                                        &editados,
                                        perfil.core_offset_mhz,
                                    )
                                    .map(|finais| (editados, finais))
                                }) {
                                    Ok((editados, finais)) => {
                                        let nota_core = if finais.core_aplicado_mhz
                                            != perfil.core_offset_mhz
                                        {
                                            format!(
                                                " (pedido {:+} preso ao teto conservador)",
                                                perfil.core_offset_mhz
                                            )
                                        } else {
                                            String::new()
                                        };
                                        let pedido = format!(
                                            "núcleo {:+} MHz{}, {} ponto(s) da curva",
                                            finais.core_aplicado_mhz,
                                            nota_core,
                                            editados.len()
                                        );
                                        if originais.offsets_vf.is_none() {
                                            originais.offsets_vf = Some(
                                                curva
                                                    .pontos
                                                    .iter()
                                                    .map(|p| (p.indice, p.offset_mhz))
                                                    .collect(),
                                            );
                                        }
                                        // Marcado antes da escrita: parcial
                                        // com leitura de volta falha também
                                        // restaura ao fechar.
                                        *aplicado = true;
                                        match escrever_offsets(
                                            nvapi,
                                            curva.mascara,
                                            &finais.offsets,
                                        ) {
                                            Ok((aceitos, avisos)) => linhas.push(
                                                LinhaResultado::ok(
                                                    "Curva VF / núcleo",
                                                    pedido,
                                                    format!(
                                                        "curva relida como pedida ({} pontos){}",
                                                        aceitos.len(),
                                                        resumir_avisos_volta(&avisos)
                                                    ),
                                                ),
                                            ),
                                            Err(e) => linhas.push(
                                                LinhaResultado::erro(
                                                    "Curva VF / núcleo",
                                                    pedido,
                                                    e,
                                                ),
                                            ),
                                        }
                                    }
                                    Err(e) => linhas.push(LinhaResultado::erro(
                                        "Curva VF / núcleo",
                                        "curva editada".into(),
                                        e,
                                    )),
                                }
                            }
                        }
                        Err(e) => linhas.push(LinhaResultado::erro(
                            "Curva VF / núcleo",
                            format!("núcleo {:+} MHz", perfil.core_offset_mhz),
                            e,
                        )),
                    }
                }
            }

            // 2) Memória, power e temp limit (NVML oficial).
            // Pedidos por modo: aplicar usa o perfil; reset usa o
            // original guardado ou o padrão; fechar só o original.
            let mem_pedido: Option<i32> = match modo {
                ModoAplicar::Aplicar => perfil.mem_offset_mhz,
                ModoAplicar::Reset => {
                    originais.mem_mhz.or(perfil.mem_offset_mhz)
                }
                ModoAplicar::Fechar => originais.mem_mhz,
            };
            let power_mw_original: Option<u32> = if modo == ModoAplicar::Aplicar {
                None
            } else {
                originais.power_mw
            };
            let power_pedido_pct: Option<i32> = match modo {
                ModoAplicar::Aplicar => perfil.power_limit_pct,
                ModoAplicar::Reset => {
                    if power_mw_original.is_some() {
                        None
                    } else {
                        perfil.power_limit_pct
                    }
                }
                ModoAplicar::Fechar => None,
            };
            let temp_pedido: Option<i32> = match modo {
                ModoAplicar::Aplicar => perfil.temp_limit_c,
                ModoAplicar::Reset | ModoAplicar::Fechar => {
                    originais.temp_limit_c
                }
            };

            if let Some(mem) = mem_pedido {
                let pedido = format!("memória {mem:+} MHz");
                if let Some(motivo) = &desabilitada {
                    linhas.push(LinhaResultado::erro("Memória", pedido, motivo.clone()));
                } else if nvml.is_none() {
                    linhas.push(LinhaResultado::erro(
                        "Memória",
                        pedido,
                        "NVML indisponível — memória não escrita".into(),
                    ));
                } else if let Some(nvml) = nvml.as_ref() {
                    match prender_faixa(mem, nvml.mem_faixa()) {
                        None => linhas.push(LinhaResultado::erro(
                            "Memória",
                            pedido,
                            "faixa de memória inválida — nada escrito"
                                .into(),
                        )),
                        Some(alvo) => {
                            let original_guardado =
                                originais.mem_mhz.is_some();
                            let atual = nvml.mem_offset_atual();
                            if !original_guardado && atual.is_none() {
                                linhas.push(LinhaResultado::erro(
                                    "Memória",
                                    pedido,
                                    "não li o offset atual para guardar o original — nada escrito"
                                        .into(),
                                ));
                            } else {
                                if !original_guardado {
                                    originais.mem_mhz = atual;
                                }
                                *aplicado = true;
                                match nvml.escrever_mem_offset(alvo)
                                {
                                    Ok(()) => match nvml.mem_offset_atual()
                                    {
                                        Some(relido)
                                            if (relido - alvo).abs() <= 5 =>
                                        {
                                            if modo != ModoAplicar::Aplicar {
                                                originais.mem_mhz = None;
                                            }
                                            linhas.push(LinhaResultado::ok(
                                                "Memória",
                                                format!("memória {alvo:+} MHz"),
                                                format!("{relido:+} MHz (relido)"),
                                            ));
                                        }
                                        Some(relido) => linhas.push(
                                            LinhaResultado::erro(
                                                "Memória",
                                                format!("memória {alvo:+} MHz"),
                                                format!(
                                                    "leitura de volta divergiu: {relido:+} MHz"
                                                ),
                                            ),
                                        ),
                                        None => linhas.push(LinhaResultado::erro(
                                            "Memória",
                                            format!("memória {alvo:+} MHz"),
                                            "escrito, mas a leitura de volta falhou"
                                                .into(),
                                        )),
                                    },
                                    Err(e) => linhas.push(LinhaResultado::erro(
                                        "Memória",
                                        format!("memória {alvo:+} MHz"),
                                        e,
                                    )),
                                }
                            }
                        }
                    }
                }
            }

            if power_pedido_pct.is_some() || power_mw_original.is_some() {
                let pedido = match (power_pedido_pct, power_mw_original) {
                    (_, Some(mw)) => {
                        format!("restaurar power limit original ({:.0} W)", mw as f64 / 1000.0)
                    }
                    (Some(pct), None) => format!("power limit {pct}%"),
                    _ => "power limit".into(),
                };
                if let Some(motivo) = &desabilitada {
                    linhas.push(LinhaResultado::erro(
                        "Power limit",
                        pedido,
                        motivo.clone(),
                    ));
                } else if nvml.is_none() {
                    linhas.push(LinhaResultado::erro(
                        "Power limit",
                        pedido,
                        "NVML indisponível — power limit não escrito".into(),
                    ));
                } else if let Some(nvml) = nvml.as_ref() {
                    match nvml.power_info() {
                        None => linhas.push(LinhaResultado::erro(
                            "Power limit",
                            pedido,
                            "driver não expôs power padrão/faixa — controle desabilitado, nada escrito"
                                .into(),
                        )),
                        Some((padrao, atual, faixa_pct, (min_mw, max_mw))) => {
                            let alvo_mw: Option<u32> =
                                match (power_pedido_pct, power_mw_original) {
                                    (_, Some(mw)) => {
                                        // Restaurar original preso à faixa
                                        // atual da placa.
                                        Some(mw.clamp(min_mw, max_mw))
                                    }
                                    (Some(pct), None) => prender_faixa(
                                        pct,
                                        Some(faixa_pct),
                                    )
                                    .map(|alvo_pct| {
                                        ((padrao as f64 * alvo_pct as f64 / 100.0)
                                            .round()
                                            as u32)
                                            .clamp(min_mw, max_mw)
                                    }),
                                    _ => None,
                                };
                            match alvo_mw {
                                None => linhas.push(LinhaResultado::erro(
                                    "Power limit",
                                    pedido,
                                    "faixa de power limit inválida — nada escrito"
                                        .into(),
                                )),
                                Some(alvo_mw) => {
                                    let original_guardado =
                                        originais.power_mw.is_some();
                                    if !original_guardado && atual.is_none() {
                                        linhas.push(LinhaResultado::erro(
                                            "Power limit",
                                            pedido,
                                            "não li o power atual para guardar o original — nada escrito"
                                                .into(),
                                        ));
                                    } else {
                                        if !original_guardado {
                                            originais.power_mw = atual;
                                        }
                                        *aplicado = true;
                                        let pedido = format!(
                                            "power limit {}% ({:.0} W)",
                                            (alvo_mw as f64 / padrao as f64 * 100.0)
                                                .round() as i32,
                                            alvo_mw as f64 / 1000.0
                                        );
                                        match nvml.escrever_u32(
                                            "nvmlDeviceSetPowerManagementLimit",
                                            alvo_mw,
                                        ) {
                                            Ok(()) => match nvml.ler_u32(
                                                "nvmlDeviceGetPowerManagementLimit",
                                            ) {
                                                Some(relido)
                                                    if relido.abs_diff(alvo_mw)
                                                        <= (padrao / 100).max(1000) =>
                                                {
                                                    if modo != ModoAplicar::Aplicar {
                                                        originais.power_mw =
                                                            None;
                                                    }
                                                    linhas.push(LinhaResultado::ok(
                                                        "Power limit",
                                                        pedido,
                                                        format!(
                                                            "{}% ({:.0} W, relido)",
                                                            (relido as f64
                                                                / padrao as f64
                                                                * 100.0)
                                                                .round()
                                                                as i32,
                                                            relido as f64 / 1000.0
                                                        ),
                                                    ));
                                                }
                                                Some(relido) => linhas.push(
                                                    LinhaResultado::erro(
                                                        "Power limit",
                                                        pedido,
                                                        format!(
                                                            "leitura de volta divergiu: {:.0} W",
                                                            relido as f64 / 1000.0
                                                        ),
                                                    ),
                                                ),
                                                None => linhas.push(
                                                    LinhaResultado::erro(
                                                        "Power limit",
                                                        pedido,
                                                        "escrito, mas a leitura de volta falhou"
                                                            .into(),
                                                    ),
                                                ),
                                            },
                                            Err(e) => linhas.push(
                                                LinhaResultado::erro(
                                                    "Power limit",
                                                    pedido,
                                                    e,
                                                ),
                                            ),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if modo == ModoAplicar::Reset && temp_pedido.is_none() {
                linhas.push(LinhaResultado::ok(
                    "Temp limit",
                    "restaurar original".into(),
                    "não foi mexido nesta sessão — nada a restaurar".into(),
                ));
            } else if let Some(temp) = temp_pedido {
                // 0.9.6: políticas térmicas NVAPI primeiro;
                // limiar acústico NVML depois; nenhum dos dois
                // lendo = indisponível declarado (não é erro nem
                // "aplicação parcial": nada foi prometido).
                let pedido = format!("temp limit {temp} °C");
                if let Some(motivo) = &desabilitada {
                    linhas.push(LinhaResultado::erro(
                        "Temp limit",
                        pedido,
                        motivo.clone(),
                    ));
                } else {
                    let (politicas, cod_info, cod_status) = match nvapi.as_ref() {
                        Some(n) => n.temp_limit_politicas(),
                        None => (None, None, None),
                    };
                    let (acustico, cod_acustico) = match nvml.as_ref() {
                        Some(n) => n.temp_limiar_codigo(5),
                        None => (None, None),
                    };
                    let (atual, faixa, via_politicas) =
                        if let Some((atual, faixa)) = politicas {
                            (Some(atual), Some(faixa), true)
                        } else if acustico.is_some() {
                            (
                                acustico,
                                nvml.as_ref().and_then(|n| n.temp_faixa()),
                                false,
                            )
                        } else {
                            (None, None, false)
                        };
                    if atual.is_none() && originais.temp_limit_c.is_none() {
                        crate::log(&format!(
                            "tuning temp limit indisponivel no aplicar: NVAPI info {cod_info:?}/status {cod_status:?}; NVML acustico {cod_acustico:?}"
                        ));
                        linhas.push(LinhaResultado::ok(
                            "Temp limit",
                            pedido,
                            "indisponível neste driver (sem leitura pelas políticas térmicas NVAPI nem pelo limiar acústico NVML) — nada escrito, controle desabilitado"
                                .into(),
                        ));
                    } else {
                        match prender_faixa(temp, faixa) {
                            None => linhas.push(LinhaResultado::erro(
                                "Temp limit",
                                pedido,
                                "faixa de temp limit inválida — nada escrito"
                                    .into(),
                            )),
                            Some(alvo) => {
                                if originais.temp_limit_c.is_none() {
                                    originais.temp_limit_c = atual;
                                }
                                *aplicado = true;
                                let escrita = if via_politicas {
                                    nvapi
                                        .as_ref()
                                        .map(|n| {
                                            n.escrever_temp_limit_politicas(alvo)
                                        })
                                        .unwrap_or_else(|| {
                                            Err("NVAPI indisponível".into())
                                        })
                                } else {
                                    nvml.as_ref()
                                        .map(|n| n.escrever_temp_limiar(alvo))
                                        .unwrap_or_else(|| {
                                            Err("NVML indisponível".into())
                                        })
                                };
                                match escrita {
                                    Ok(()) => {
                                        let relido = if via_politicas {
                                            nvapi.as_ref().and_then(|n| {
                                                n.temp_limit_politicas()
                                                    .0
                                                    .map(|(a, _)| a)
                                            })
                                        } else {
                                            nvml.as_ref()
                                                .and_then(|n| n.temp_limiar(5))
                                        };
                                        match relido {
                                            Some(r) if (r - alvo).abs() <= 1 => {
                                                if modo != ModoAplicar::Aplicar {
                                                    originais.temp_limit_c = None;
                                                }
                                                linhas.push(LinhaResultado::ok(
                                                    "Temp limit",
                                                    format!("temp limit {alvo} °C"),
                                                    format!("{r} °C (relido)"),
                                                ));
                                            }
                                            Some(r) => linhas.push(
                                                LinhaResultado::erro(
                                                    "Temp limit",
                                                    format!("temp limit {alvo} °C"),
                                                    format!(
                                                        "leitura de volta divergiu: {r} °C"
                                                    ),
                                                ),
                                            ),
                                            None => linhas.push(
                                                LinhaResultado::erro(
                                                    "Temp limit",
                                                    format!("temp limit {alvo} °C"),
                                                    "escrito, mas a leitura de volta falhou"
                                                        .into(),
                                                ),
                                            ),
                                        }
                                    }
                                    Err(e) => linhas.push(LinhaResultado::erro(
                                        "Temp limit",
                                        format!("temp limit {alvo} °C"),
                                        e,
                                    )),
                                }
                            }
                        }
                    }
                }
            }

            // 3) Fan da GPU: curva > manual fixo > automático.
            #[derive(Clone, Copy, PartialEq)]
            enum DesejoFan {
                Automatico,
                Curva,
                Manual(i32),
                RestaurarManual(u32),
                Pular,
            }
            let desejo = match modo {
                ModoAplicar::Aplicar => {
                    if !perfil.curva_fan.is_empty() {
                        DesejoFan::Curva
                    } else if let Some(manual) = perfil.fan_manual_pct {
                        DesejoFan::Manual(manual)
                    } else {
                        DesejoFan::Automatico
                    }
                }
                ModoAplicar::Reset => match originais.fan {
                    Some(Some(pct)) => DesejoFan::RestaurarManual(pct),
                    _ => DesejoFan::Automatico,
                },
                ModoAplicar::Fechar => match originais.fan {
                    Some(Some(pct)) => DesejoFan::RestaurarManual(pct),
                    _ if *modo_fan != ModoFan::Automatico => {
                        DesejoFan::Automatico
                    }
                    _ => DesejoFan::Pular,
                },
            };
            if desejo != DesejoFan::Pular {
                let pedido_fan = match desejo {
                    DesejoFan::Automatico => "automático".to_string(),
                    DesejoFan::Curva => "curva de fan".to_string(),
                    DesejoFan::Manual(pct) => format!("fan manual {pct}%"),
                    DesejoFan::RestaurarManual(pct) => {
                        format!("restaurar fan manual original {pct}%")
                    }
                    DesejoFan::Pular => unreachable!(),
                };
                if let Some(motivo) = &desabilitada {
                    linhas.push(LinhaResultado::erro(
                        "Fan GPU",
                        pedido_fan,
                        motivo.clone(),
                    ));
                } else if nvapi.is_none() {
                    // Subsistema ausente: linha de erro visível e
                    // curva/manual NÃO gravados como ativos.
                    *modo_fan = ModoFan::Automatico;
                    *ultimo_pct_fan = None;
                    linhas.push(LinhaResultado::erro(
                        "Fan GPU",
                        pedido_fan,
                        "NVAPI indisponível — fan não escrito e curva não gravada como ativa"
                            .into(),
                    ));
                } else if let Some(nvapi) = nvapi.as_ref() {
                    // Guardar o estado original do fan ao primeiro
                    // aplicar (leitura; automático não depende dela).
                    if modo == ModoAplicar::Aplicar
                        && originais.fan.is_none()
                    {
                        if let Ok(fans) = ler_fans(nvapi) {
                            let niveis: Vec<Option<u32>> = fans
                                .iter()
                                .map(|f| {
                                    if f.manual {
                                        f.nivel_controle_pct
                                    } else {
                                        None
                                    }
                                })
                                .collect();
                            originais.fan = Some(
                                if !niveis.is_empty()
                                    && niveis.iter().all(|n| n.is_some())
                                    && niveis.iter().all(|n| *n == niveis[0])
                                {
                                    niveis[0]
                                } else {
                                    None
                                },
                            );
                        }
                    }
                    match desejo {
                        DesejoFan::Automatico => {
                            // Escreve auto direto, sem depender de
                            // leitura prévia de modo/nível.
                            if modo != ModoAplicar::Fechar {
                                *aplicado = true;
                            }
                            match escrever_fans(nvapi, None) {
                                Ok(fans) => {
                                    *modo_fan = ModoFan::Automatico;
                                    *ultimo_pct_fan = None;
                                    *falhas_tick = 0;
                                    *aviso_fan = None;
                                    if modo != ModoAplicar::Aplicar {
                                        originais.fan = None;
                                    }
                                    linhas.push(LinhaResultado::ok(
                                        "Fan GPU",
                                        pedido_fan,
                                        format!(
                                            "automático relido ({})",
                                            descrever_fans(&fans)
                                        ),
                                    ));
                                }
                                Err(e) => {
                                    *modo_fan = ModoFan::AutomaticoPendente;
                                    *ultimo_pct_fan = None;
                                    *aviso_fan = Some(format!(
                                        "fan GPU: voltar ao automático falhou ({e}); tentando de novo a cada tick"
                                    ));
                                    linhas.push(LinhaResultado::erro(
                                        "Fan GPU",
                                        pedido_fan,
                                        e,
                                    ));
                                }
                            }
                        }
                        DesejoFan::Curva
                        | DesejoFan::Manual(_)
                        | DesejoFan::RestaurarManual(_) => {
                            let temp = nvml
                                .as_ref()
                                .and_then(|n| n.temp_c());
                            let faixa = ler_fans(nvapi)
                                .ok()
                                .and_then(|fans| faixa_fan_agregada(&fans));
                            let prerequisito: Result<(f64, (i32, i32)), String> =
                                match (temp, faixa) {
                                    (None, _) => Err(
                                        "sem leitura de temperatura — curva/manual de fan não aplicado (failsafe ficaria cego)"
                                            .into(),
                                    ),
                                    (Some(_), None) => Err(
                                        "fans sem faixa min/max lida — manual/curva desabilitados, nada escrito"
                                            .into(),
                                    ),
                                    (Some(t), Some(f)) => Ok((t, f)),
                                };
                            match prerequisito {
                                Err(e) => {
                                    // Não grava curva/manual como ativo.
                                    // Se havia modo nosso ativo, volta
                                    // ao automático (seguro).
                                    let mut nota = String::new();
                                    if *modo_fan != ModoFan::Automatico {
                                        match escrever_fans(nvapi, None) {
                                            Ok(_) => {
                                                *modo_fan =
                                                    ModoFan::Automatico;
                                                *ultimo_pct_fan = None;
                                                nota = "; fan voltou ao automático"
                                                    .into();
                                            }
                                            Err(e2) => {
                                                *modo_fan =
                                                    ModoFan::AutomaticoPendente;
                                                *ultimo_pct_fan = None;
                                                nota = format!(
                                                    "; voltar ao automático falhou ({e2}), tick continua tentando"
                                                );
                                            }
                                        }
                                    }
                                    linhas.push(LinhaResultado::erro(
                                        "Fan GPU",
                                        pedido_fan,
                                        format!("{e}{nota}"),
                                    ));
                                }
                                Ok((temp, faixa)) => {
                                    let abaixo = perfil.fan_abaixo_do_piso
                                        || matches!(
                                            desejo,
                                            DesejoFan::RestaurarManual(_)
                                        );
                                    let piso = piso_fan_efetivo(faixa, abaixo);
                                    if piso > faixa.1 {
                                        linhas.push(LinhaResultado::erro(
                                            "Fan GPU",
                                            pedido_fan,
                                            format!(
                                                "piso do fan {piso}% acima do máximo da placa {}% — nada escrito",
                                                faixa.1
                                            ),
                                        ));
                                    } else {
                                        // Modo e nível inicial (failsafe
                                        // já na primeira escrita).
                                        let (modo_novo, pct_inicial, pedido) =
                                            match desejo {
                                                DesejoFan::Curva => {
                                                    match validar_curva_fan(
                                                        &perfil.curva_fan,
                                                        piso,
                                                        faixa.1,
                                                    ) {
                                                        Ok(curva) => {
                                                            let pct = if temp
                                                                >= FAN_FAILSAFE_TEMP_C
                                                            {
                                                                100
                                                            } else {
                                                                pct_fan_para_temp(
                                                                    &curva, temp,
                                                                )
                                                                .max(piso)
                                                            };
                                                            (
                                                                ModoFan::Curva {
                                                                    curva,
                                                                    piso_pct: piso,
                                                                },
                                                                pct,
                                                                format!(
                                                                    "curva de fan ativa (agora {pct}% a {temp:.0} °C)"
                                                                ),
                                                            )
                                                        }
                                                        Err(e) => {
                                                            linhas.push(
                                                                LinhaResultado::erro(
                                                                    "Fan GPU",
                                                                    pedido_fan.clone(),
                                                                    e,
                                                                ),
                                                            );
                                                            // Sai do bloco sem
                                                            // gravar modo.
                                                            (
                                                                ModoFan::Automatico,
                                                                -1,
                                                                String::new(),
                                                            )
                                                        }
                                                    }
                                                }
                                                DesejoFan::Manual(_)
                                                | DesejoFan::RestaurarManual(
                                                    _,
                                                ) => {
                                                    let pct_pedido = match desejo {
                                                        DesejoFan::Manual(p) => p,
                                                        DesejoFan::RestaurarManual(
                                                            p,
                                                        ) => p as i32,
                                                        _ => unreachable!(),
                                                    };
                                                    let pct = pct_pedido
                                                        .clamp(piso, faixa.1);
                                                    let inicial = if temp
                                                        >= FAN_FAILSAFE_TEMP_C
                                                    {
                                                        100
                                                    } else {
                                                        pct
                                                    };
                                                    (
                                                        ModoFan::Manual {
                                                            pct,
                                                            piso_pct: piso,
                                                        },
                                                        inicial,
                                                        format!(
                                                            "fan manual {pct}%{}",
                                                            if inicial != pct {
                                                                " (failsafe: 100% agora)"
                                                            } else {
                                                                ""
                                                            }
                                                        ),
                                                    )
                                                }
                                                _ => unreachable!(),
                                            };
                                        if pct_inicial >= 0 {
                                            if modo != ModoAplicar::Fechar {
                                                *aplicado = true;
                                            }
                                            match escrever_fans(
                                                nvapi,
                                                Some(pct_inicial as u32),
                                            ) {
                                                Ok(fans) => {
                                                    *modo_fan = modo_novo;
                                                    *ultimo_pct_fan =
                                                        Some(pct_inicial as u32);
                                                    *falhas_tick = 0;
                                                    *proxima_tentativa_tick = 0;
                                                    *aviso_fan = None;
                                                    if modo
                                                        != ModoAplicar::Aplicar
                                                    {
                                                        originais.fan =
                                                            None;
                                                    }
                                                    linhas.push(
                                                        LinhaResultado::ok(
                                                            "Fan GPU",
                                                            pedido,
                                                            descrever_fans(&fans),
                                                        ),
                                                    );
                                                }
                                                Err(e) => {
                                                    // Escrita parcial pode ter
                                                    // deixado fan manual: tenta
                                                    // automático já, e o tick
                                                    // continua se falhar.
                                                    let nota =
                                                        match escrever_fans(
                                                            nvapi, None,
                                                        ) {
                                                            Ok(_) => {
                                                                *modo_fan =
                                                                    ModoFan::Automatico;
                                                                "; fan voltou ao automático"
                                                                    .to_string()
                                                            }
                                                            Err(e2) => {
                                                                *modo_fan =
                                                                    ModoFan::AutomaticoPendente;
                                                                *aviso_fan =
                                                                    Some(format!(
                                                                        "fan GPU: escrita falhou e voltar ao automático também ({e2}); tentando de novo a cada tick"
                                                                    ));
                                                                format!(
                                                                    "; voltar ao automático falhou ({e2}), tick continua tentando"
                                                                )
                                                            }
                                                        };
                                                    *ultimo_pct_fan = None;
                                                    linhas.push(
                                                        LinhaResultado::erro(
                                                            "Fan GPU",
                                                            pedido,
                                                            format!("{e}{nota}"),
                                                        ),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        DesejoFan::Pular => unreachable!(),
                    }
                }
            }

            // Lock real de clock (0.9.8): Reset/fechar sempre
            // destravam o que esta sessão travou — nunca deixar
            // clock travado ao sair sem aviso (erro vira linha).
            if modo != ModoAplicar::Aplicar {
                if let Some(mhz) = *clock_travado {
                    let pedido =
                        format!("destravar clock (estava travado em {mhz} MHz)");
                    match nvml.as_ref().map(|n| n.destravar_clock()) {
                        Some(Ok(())) => {
                            *clock_travado = None;
                            crate::log(
                                "tuning lock de clock NVML destravado (reset/fechar)",
                            );
                            linhas.push(LinhaResultado::ok(
                                "Lock de clock (NVML)",
                                pedido,
                                "clock destravado".into(),
                            ));
                        }
                        Some(Err(e)) => linhas.push(LinhaResultado::erro(
                            "Lock de clock (NVML)",
                            pedido,
                            format!(
                                "ATENÇÃO: clock pode seguir travado em {mhz} MHz — {}",
                                classificar_erro_tuning(&e)
                            ),
                        )),
                        None => linhas.push(LinhaResultado::erro(
                            "Lock de clock (NVML)",
                            pedido,
                            format!(
                                "ATENÇÃO: NVML indisponível e o clock pode seguir travado em {mhz} MHz"
                            ),
                        )),
                    }
                }
            }
            // Mensagens claras por classe (0.9.8) em toda linha
            // de erro: privilégio × casamento × layout.
            for linha in &mut linhas {
                if let Some(erro) = &linha.erro {
                    linha.erro = Some(classificar_erro_tuning(erro));
                }
            }
            let resultado = ResultadoAplicar::novo(linhas);
            if modo == ModoAplicar::Reset {
                if resultado.tudo_ok {
                    *aplicado = false;
                    *originais = Originais::default();
                    if *modo_fan != ModoFan::AutomaticoPendente {
                        *modo_fan = ModoFan::Automatico;
                    }
                } else {
                    // Reset parcial: continua marcado para o
                    // fechar tentar restaurar o resto.
                    *aplicado = true;
                }
            }
            for linha in &resultado.linhas {
                crate::log(&format!(
                    "tuning {}: pedido={} aceito={:?} erro={:?}",
                    linha.funcao, linha.pedido, linha.aceito, linha.erro
                ));
            }
            resultado
        }

        /// Tick de 1 s: enforça curva/manual de fan com failsafe.
        /// Sem leitura volta ao automático; erro de escrita tem
        /// retry com backoff curto mantendo o modo; persistindo,
        /// volta ao automático e avisa. Nunca apaga a curva
        /// desistindo com o fan em manual baixo.
        pub fn tick_fan(&self) {
            if !self.local {
                // Quem enforca curva/manual e o helper elevado;
                // aqui so o heartbeat p/ ele saber que o app vive.
                if let Ok(guard) = self.helper.lock() {
                    if let Some(cliente) = &*guard {
                        let _ = std::fs::write(
                            cliente.dir.join("heartbeat.txt"),
                            cliente.seq.to_string(),
                        );
                    }
                }
                return;
            }
            let mut guard = self.travar();
            let Interno {
                nvapi,
                nvml,
                modo_fan,
                ultimo_pct_fan,
                falhas_tick,
                proxima_tentativa_tick,
                tick_contador,
                aviso_fan,
                ..
            } = &mut *guard;
            *tick_contador += 1;
            let tick = *tick_contador;
            if *modo_fan == ModoFan::Automatico
                || tick < *proxima_tentativa_tick
            {
                return;
            }
            let Some(nvapi) = nvapi.as_ref() else {
                // Sem NVAPI não há como enforçar: desativa o modo
                // com aviso (não finge curva ativa).
                *modo_fan = ModoFan::Automatico;
                *ultimo_pct_fan = None;
                *aviso_fan = Some(
                    "fan GPU: NVAPI indisponível, curva/manual desativados".into(),
                );
                crate::log("tuning fan GPU: NVAPI indisponível, modo desativado");
                return;
            };
            let temp = nvml.as_ref().and_then(|n| n.temp_c());
            let modo_atual = modo_fan.clone();
            let alvo = alvo_fan_tick(&modo_atual, temp);
            let nivel: Option<u32> = match alvo {
                AlvoFan::Nada => return,
                AlvoFan::Automatico => None,
                AlvoFan::Pct(pct) => {
                    if *ultimo_pct_fan == Some(pct as u32)
                        && *falhas_tick == 0
                    {
                        return;
                    }
                    Some(pct as u32)
                }
            };
            match escrever_fans(nvapi, nivel) {
                Ok(_) => {
                    *falhas_tick = 0;
                    *proxima_tentativa_tick = 0;
                    match nivel {
                        Some(pct) => {
                            *ultimo_pct_fan = Some(pct);
                            if temp.map(|t| t >= FAN_FAILSAFE_TEMP_C).unwrap_or(false)
                            {
                                crate::log(
                                    "tuning fan GPU: failsafe 95 °C, fan em 100%",
                                );
                            }
                        }
                        None => {
                            *ultimo_pct_fan = None;
                            let motivo = if temp.is_none()
                                && modo_atual != ModoFan::AutomaticoPendente
                            {
                                "sem leitura de temperatura — curva/manual desativados, fan no automático (reaplique quando a leitura voltar)"
                            } else {
                                "fan voltou ao automático"
                            };
                            *modo_fan = ModoFan::Automatico;
                            *aviso_fan = Some(format!("fan GPU: {motivo}"));
                            crate::log(&format!("tuning fan GPU: {motivo}"));
                        }
                    }
                }
                Err(e) if erro_de_privilegio(&e) => {
                    // Sem elevacao nao adianta tentar a cada tick:
                    // para, avisa e espera Aplicar (UAC) de novo.
                    *modo_fan = ModoFan::Automatico;
                    *ultimo_pct_fan = None;
                    *aviso_fan = Some(format!(
                        "fan GPU: driver exige administrador ({e}); curva/manual parados — clique Aplicar para dar o UAC"
                    ));
                    crate::log(&format!(
                        "tuning fan GPU: privilegio recusado, tick parado: {e}"
                    ));
                }
                Err(e) => {
                    *falhas_tick += 1;
                    *ultimo_pct_fan = None;
                    let falhas = *falhas_tick;
                    *proxima_tentativa_tick = tick + backoff_tick(falhas);
                    crate::log(&format!(
                        "tuning fan GPU: escrita falhou ({falhas}x): {e}"
                    ));
                    if falhas >= FAN_TICK_MAX_FALHAS
                        && modo_atual != ModoFan::AutomaticoPendente
                    {
                        // Persistiu: abandona curva/manual e tenta
                        // automático já; se falhar, o tick continua
                        // tentando o automático com backoff.
                        *aviso_fan = Some(format!(
                            "fan GPU: escrita falhou {falhas}x ({e}); voltando ao automático"
                        ));
                        match escrever_fans(nvapi, None) {
                            Ok(_) => {
                                *modo_fan = ModoFan::Automatico;
                                *falhas_tick = 0;
                                *proxima_tentativa_tick = 0;
                                crate::log(
                                    "tuning fan GPU: voltou ao automático após falhas persistentes",
                                );
                            }
                            Err(e2) => {
                                *modo_fan = ModoFan::AutomaticoPendente;
                                *aviso_fan = Some(format!(
                                    "fan GPU: escrita falhou {falhas}x e voltar ao automático também ({e2}); tentando de novo a cada tick"
                                ));
                                crate::log(&format!(
                                    "tuning fan GPU: voltar ao automático falhou: {e2}"
                                ));
                            }
                        }
                    } else if modo_atual == ModoFan::AutomaticoPendente {
                        *aviso_fan = Some(format!(
                            "fan GPU: voltar ao automático segue falhando ({e}); tentando de novo a cada tick"
                        ));
                    }
                }
            }
        }

        /// Fechar o programa: restaura só o que esta sessão
        /// mexeu (originais guardados + fan ao automático/original).
        /// Melhor esforço, com log de cada falha.
        pub fn restaurar_ao_fechar(&self) {
            if !self.local {
                if self.helper_ativo() {
                    crate::log(
                        "tuning: pedindo ao helper elevado restaurar e sair",
                    );
                    let resultado = self.aplicar_via_helper("fechar", None);
                    for linha in &resultado.linhas {
                        if let Some(erro) = &linha.erro {
                            crate::log(&format!(
                                "tuning restaurar (helper) {}: {erro}",
                                linha.funcao
                            ));
                        }
                    }
                    if let Ok(mut guard) = self.helper.lock() {
                        *guard = None;
                    }
                }
                return;
            }
            let (aplicado, modo_fan, clock_travado) = {
                let interno = self.travar();
                (
                    interno.aplicado,
                    interno.modo_fan.clone(),
                    interno.clock_travado,
                )
            };
            if !aplicado
                && modo_fan == ModoFan::Automatico
                && clock_travado.is_none()
            {
                return;
            }
            crate::log("tuning: restaurando o que foi mexido ao fechar");
            let resultado = self.aplicar_modo(
                &PerfilTuning::padrao("padrão da placa"),
                ModoAplicar::Fechar,
            );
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

    // ---------- Processo helper elevado ----------

    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            algoritmo: Handle,
            buffer: *mut u8,
            tamanho: u32,
            flags: u32,
        ) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> i32;
    }

    #[repr(C)]
    struct ShellExecuteInfoW {
        tamanho: u32,
        mascara: u32,
        janela: Handle,
        verbo: *const u16,
        arquivo: *const u16,
        parametros: *const u16,
        diretorio: *const u16,
        mostrar: i32,
        instancia: Handle,
        lista_id: *mut c_void,
        classe: *const u16,
        chave_classe: Handle,
        tecla: u32,
        icone_ou_monitor: Handle,
        processo: Handle,
    }

    fn aleatorio_hex(bytes: usize) -> String {
        let mut buffer = vec![0u8; bytes];
        // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x2
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                buffer.as_mut_ptr(),
                bytes as u32,
                0x2,
            )
        };
        if status != 0 {
            // Reserva fraca so p/ nao travar: tempo + pid.
            let semente = format!(
                "{}-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0),
                std::process::id()
            );
            for (i, b) in buffer.iter_mut().enumerate() {
                *b = semente.as_bytes()[i % semente.len()] ^ (i as u8).wrapping_mul(31);
            }
        }
        buffer.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn escrever_json_atomico<T: serde::Serialize>(
        destino: &std::path::Path,
        valor: &T,
    ) -> Result<(), String> {
        let texto = serde_json::to_string(valor)
            .map_err(|e| format!("serializar pedido/resposta: {e}"))?;
        let tmp = destino.with_extension("tmp");
        std::fs::write(&tmp, texto)
            .map_err(|e| format!("escrever {}: {e}", tmp.display()))?;
        let _ = std::fs::remove_file(destino);
        std::fs::rename(&tmp, destino)
            .map_err(|e| format!("renomear p/ {}: {e}", destino.display()))
    }

    /// Sobe o proprio exe elevado (UAC) em modo helper e espera
    /// o pronto.json. Erro 1223 = ele recusou o UAC.
    fn subir_helper() -> Result<HelperCliente, String> {
        let dir = crate::pasta_dados()
            .join(format!("tuning-sessao-{}", aleatorio_hex(8)));
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("criar pasta de sessao do tuning: {e}"))?;
        let token = aleatorio_hex(32);
        let exe = std::env::current_exe()
            .map_err(|e| format!("nao achei o proprio exe: {e}"))?;
        let parametros = format!(
            "--tuning-elevado \"{}\" {}",
            dir.display(),
            token
        );
        crate::log("tuning: pedindo UAC p/ helper elevado (uma vez na sessao)");
        let verbo = largo("runas");
        let arquivo = largo(&exe.display().to_string());
        let params = largo(&parametros);
        let diretorio = largo(
            &exe.parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        );
        let mut info = ShellExecuteInfoW {
            tamanho: std::mem::size_of::<ShellExecuteInfoW>() as u32,
            mascara: 0x40, // SEE_MASK_NOCLOSEPROCESS
            janela: std::ptr::null_mut(),
            verbo: verbo.as_ptr(),
            arquivo: arquivo.as_ptr(),
            parametros: params.as_ptr(),
            diretorio: diretorio.as_ptr(),
            mostrar: 0, // SW_HIDE
            instancia: std::ptr::null_mut(),
            lista_id: std::ptr::null_mut(),
            classe: std::ptr::null(),
            chave_classe: std::ptr::null_mut(),
            tecla: 0,
            icone_ou_monitor: std::ptr::null_mut(),
            processo: std::ptr::null_mut(),
        };
        let ok = unsafe { ShellExecuteExW(&mut info) };
        if ok == 0 {
            let erro = unsafe { GetLastError() };
            if erro == 1223 {
                return Err(
                    "voce recusou a permissao de administrador (UAC) — tuning nao aplicado; o resto do programa segue normal"
                        .into(),
                );
            }
            return Err(format!(
                "o Windows nao deixou abrir o helper como administrador (codigo {erro})"
            ));
        }
        // Espera o helper dizer pronto (tempo do UAC incluido).
        let prazo =
            std::time::Instant::now() + std::time::Duration::from_secs(90);
        loop {
            if let Ok(texto) = std::fs::read_to_string(dir.join("pronto.json")) {
                if let Ok(resposta) =
                    serde_json::from_str::<RespostaHelper>(&texto)
                {
                    if resposta.token == token {
                        crate::log("tuning: helper elevado pronto");
                        return Ok(HelperCliente { dir, token, seq: 0 });
                    }
                }
            }
            if std::time::Instant::now() > prazo {
                return Err(
                    "helper elevado nao ficou pronto em 90 s (detalhe no log)"
                        .into(),
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }

    /// Modo `--tuning-elevado <dir> <token>`: processo elevado
    /// persistente da sessao. Tick de fan proprio (1 s),
    /// heartbeat do app: sem sinal por 20 s, restaura e sai.
    pub fn executar_helper_elevado(dir: &str, token: &str) {
        let dir = std::path::PathBuf::from(dir);
        crate::log("tuning helper elevado iniciado");
        let gerenciador =
            std::sync::Arc::new(GerenciadorTuning::novo_local());
        let tick = gerenciador.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            tick.tick_fan();
        });
        let pronto = RespostaHelper {
            token: token.to_string(),
            seq: 0,
            resultado: None,
            estado: Some(gerenciador.estado()),
            erro: None,
        };
        if let Err(e) = escrever_json_atomico(&dir.join("pronto.json"), &pronto)
        {
            crate::log(&format!("tuning helper: pronto falhou: {e}"));
            return;
        }
        let mut ultima_seq: u64 = 0;
        let mut ultimo_heartbeat = std::time::Instant::now();
        loop {
            if let Ok(meta) = std::fs::metadata(dir.join("heartbeat.txt")) {
                if let Ok(modificado) = meta.modified() {
                    if modificado.elapsed().map(|d| d.as_secs() < 5).unwrap_or(false) {
                        ultimo_heartbeat = std::time::Instant::now();
                    }
                }
            }
            if ultimo_heartbeat.elapsed().as_secs() > 20 {
                crate::log(
                    "tuning helper: app sumiu (sem heartbeat), restaurando e saindo",
                );
                gerenciador.restaurar_ao_fechar();
                return;
            }
            let pedido: Option<PedidoHelper> =
                std::fs::read_to_string(dir.join("pedido.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok());
            if let Some(pedido) = pedido {
                if pedido.seq > ultima_seq {
                    let resposta = match validar_pedido_helper(
                        &pedido,
                        token,
                        ultima_seq,
                    ) {
                        Ok(perfil) => {
                            ultima_seq = pedido.seq;
                            let resultado = match pedido.acao.as_str() {
                                "aplicar" => perfil
                                    .as_ref()
                                    .map(|p| gerenciador.aplicar(p)),
                                "reset" => Some(gerenciador.reset()),
                                "travar-clock" => pedido
                                    .clock_mhz
                                    .map(|mhz| gerenciador.travar_clock(mhz)),
                                "destravar-clock" => {
                                    Some(gerenciador.destravar_clock())
                                }
                                "fechar" => {
                                    gerenciador.restaurar_ao_fechar();
                                    None
                                }
                                _ => None, // ping
                            };
                            RespostaHelper {
                                token: token.to_string(),
                                seq: pedido.seq,
                                resultado,
                                estado: Some(gerenciador.estado()),
                                erro: None,
                            }
                        }
                        Err(e) => {
                            crate::log(&format!(
                                "tuning helper: pedido recusado: {e}"
                            ));
                            RespostaHelper {
                                token: token.to_string(),
                                seq: pedido.seq,
                                resultado: None,
                                estado: None,
                                erro: Some(e),
                            }
                        }
                    };
                    let fechar = pedido.acao == "fechar"
                        && resposta.erro.is_none();
                    if let Err(e) = escrever_json_atomico(
                        &dir.join("resposta.json"),
                        &resposta,
                    ) {
                        crate::log(&format!(
                            "tuning helper: resposta falhou: {e}"
                        ));
                    }
                    if fechar {
                        crate::log("tuning helper: fechando a pedido do app");
                        return;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }
}

#[cfg(windows)]
pub use win::{executar_helper_elevado, GerenciadorTuning};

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

    fn fan(id: u32, min: Option<u32>, max: Option<u32>) -> FanGpu {
        FanGpu {
            id,
            rpm: Some(1000),
            nivel_pct: Some(40),
            nivel_controle_pct: Some(40),
            min_pct: min,
            max_pct: max,
            manual: true,
        }
    }

    #[test]
    fn pedido_helper_valida_token_seq_acao_e_clampa() {
        let perfil = PerfilTuning {
            core_offset_mhz: 99999,
            fan_manual_pct: Some(5),
            ..Default::default()
        };
        let pedido = PedidoHelper {
            token: "abc".into(),
            seq: 2,
            acao: "aplicar".into(),
            perfil: Some(perfil),
            clock_mhz: None,
        };
        let validado = validar_pedido_helper(&pedido, "abc", 1)
            .unwrap()
            .unwrap();
        assert!(validado.core_offset_mhz <= 1000);
        assert_eq!(validado.fan_manual_pct, Some(20));
        assert!(validar_pedido_helper(&pedido, "errado", 1).is_err());
        assert!(validar_pedido_helper(&pedido, "abc", 2).is_err());
        let desconhecida = PedidoHelper {
            acao: "apagar-tudo".into(),
            ..pedido.clone()
        };
        assert!(validar_pedido_helper(&desconhecida, "abc", 1).is_err());
        let sem_perfil = PedidoHelper { perfil: None, ..pedido };
        assert!(validar_pedido_helper(&sem_perfil, "abc", 1).is_err());
    }

    #[test]
    fn erro_de_privilegio_reconhece_driver() {
        assert!(erro_de_privilegio(
            "driver recusou: NVAPI_INVALID_USER_PRIVILEGE (código -137)"
        ));
        assert!(erro_de_privilegio(
            "driver recusou: Insufficient Permissions (código 4)"
        ));
        assert!(!erro_de_privilegio("driver recusou: NVAPI_ERROR (-1)"));
    }

    #[test]
    fn curva_prende_e_arredonda_sem_furar_teto() {
        let curva = curva_exemplo();
        let resultado = validar_curva(
            &curva,
            &[PontoEditado { indice: 5, alvo_mhz: 99999 }],
        )
        .unwrap();
        // Teto: base 2250 + 1000 = 3250; passo de 15 sem furar
        // o teto desce para 3240 (antes arredondava para 3255).
        assert_eq!(resultado[0].alvo_mhz, 3240);
        assert!(resultado[0].alvo_mhz <= 3250);
        let resultado = validar_curva(
            &curva,
            &[PontoEditado { indice: 5, alvo_mhz: 2707 }],
        )
        .unwrap();
        assert_eq!(resultado[0].alvo_mhz, 2700);
        assert_eq!(arredondar_dentro(3250, 1250, 3250), Some(3240));
        assert_eq!(arredondar_dentro(1001, 1001, 1002), None);
        assert_eq!(arredondar_dentro(50, 100, 90), None);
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
    fn lock_sobrevive_ao_core_offset_e_ao_clamp() {
        // Lock alto: o clamp por ponto cortaria os primeiros
        // pontos do lock em alturas diferentes se o core offset
        // fosse somado depois da validação. O final escrito tem
        // que continuar achatado e monotônico.
        let curva = curva_exemplo();
        let editados = achatar_a_partir_de(&curva, 6, 3300).unwrap();
        let finais = offsets_finais(&curva, &editados, 250).unwrap();
        let finais_lock: Vec<i32> = finais
            .finais
            .iter()
            .filter(|(indice, _)| *indice >= 6)
            .map(|(_, freq)| *freq)
            .collect();
        assert!(
            finais_lock.windows(2).all(|par| par[0] == par[1]),
            "lock não achatou no final: {finais_lock:?}"
        );
        assert!(finais
            .finais
            .windows(2)
            .all(|par| par[1].1 >= par[0].1));
        assert!(finais
            .offsets
            .iter()
            .all(|(_, offset)| offset.abs() <= OFFSET_MAX_MHZ));
    }

    #[test]
    fn lock_impossivel_mostra_ponto_faixa_e_minimo() {
        // Amplitude maior que 2000 MHz: achatar tudo num nível
        // baixo não cabe (piso do ponto alto > teto do baixo).
        let curva: Vec<PontoVf> = (0..10)
            .map(|i| PontoVf {
                indice: i as u16,
                tensao_mv: 700 + i as u32 * 50,
                base_mhz: 1000 + i as i32 * 300,
                offset_mhz: 0,
            })
            .collect();
        let erro = achatar_a_partir_de(&curva, 0, 1200).unwrap_err();
        assert!(erro.contains("faixa comum"), "{erro}");
        assert!(erro.contains("piso imposto pelo ponto"), "{erro}");
        assert!(erro.contains("frequência mínima aceitável"), "{erro}");
    }

    #[test]
    fn offsets_sem_core_preservam_offset_atual() {
        // 2.4: core=0, ponto não editado mantém o offset que
        // já está na placa; com core, deslocamento sobre a base.
        let mut curva = curva_exemplo();
        curva[3].offset_mhz = 120;
        let finais = offsets_finais(&curva, &[], 0).unwrap();
        assert_eq!(finais.offsets[3], (3, 120));
        let finais = offsets_finais(&curva, &[], 100).unwrap();
        assert_eq!(finais.offsets[3].1, 105); // base+100 arredondado
    }

    #[test]
    fn leitura_volta_tolerante_a_ajuste_do_driver() {
        // 2.5: divergência de 2 passos em 1 de 4 = aviso Ok;
        // 0 confirmados = Err; maioria divergente forte = Err.
        let pedidos = vec![(0, 0), (1, 100), (2, 100), (3, 100)];
        let relidos = vec![(0, 0), (1, 100), (2, 130), (3, 100)];
        let avisos = avaliar_leitura_volta_vf(&pedidos, &relidos).unwrap();
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("ponto 2"));
        assert!(avaliar_leitura_volta_vf(&pedidos, &[]).is_err());
        let relidos_ruins = vec![(0, 500), (1, 600), (2, 700), (3, 100)];
        assert!(avaliar_leitura_volta_vf(&pedidos, &relidos_ruins).is_err());
        // Um ponto sumido entre muitos confirmados: aviso.
        let relidos_falta = vec![(0, 0), (1, 100), (3, 100)];
        assert_eq!(
            avaliar_leitura_volta_vf(&pedidos, &relidos_falta)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn erro_classificado_por_classe() {
        assert!(classificar_erro_tuning(
            "driver recusou: NVAPI_INVALID_USER_PRIVILEGE (código -137)"
        )
        .starts_with("sem privilégio de administrador (UAC)"));
        assert!(classificar_erro_tuning(
            "NVAPI e NVML não casaram na mesma GPU"
        )
        .starts_with("casamento NVAPI×NVML falhou"));
        assert!(classificar_erro_tuning(
            "layout NVAPI suspeito: ponto VF 3"
        )
        .starts_with("leitura V/F rejeitada pelo layout da placa"));
        assert_eq!(classificar_erro_tuning("outro erro"), "outro erro");
    }

    #[test]
    fn clock_lock_validado_contra_curva() {
        assert_eq!(validar_clock_lock(2700, Some((1000, 3000))).unwrap(), 2700);
        assert!(validar_clock_lock(500, Some((1000, 3000))).is_err());
        assert!(validar_clock_lock(4500, Some((1000, 3000))).is_err());
        assert!(validar_clock_lock(50, None).is_err());
        // Pedido do helper revalidado lá também.
        let pedido = PedidoHelper {
            token: "t".into(),
            seq: 1,
            acao: "travar-clock".into(),
            perfil: None,
            clock_mhz: Some(2700),
        };
        assert!(validar_pedido_helper(&pedido, "t", 0).is_ok());
        let pedido_ruim = PedidoHelper {
            clock_mhz: Some(99999),
            ..pedido
        };
        assert!(validar_pedido_helper(&pedido_ruim, "t", 0).is_err());
    }

    #[test]
    fn core_offset_preso_ao_teto_conservador() {
        let curva = curva_exemplo();
        let finais = offsets_finais(&curva, &[], 1000).unwrap();
        assert_eq!(finais.core_aplicado_mhz, CORE_OFFSET_MAX_MHZ);
        let finais = offsets_finais(&curva, &[], -1000).unwrap();
        assert_eq!(finais.core_aplicado_mhz, CORE_OFFSET_MIN_MHZ);
        // Sem edição, final = base + core arredondado ao passo.
        let finais = offsets_finais(&curva, &[], 100).unwrap();
        assert_eq!(finais.finais[0], (0, 1605));
        assert_eq!(finais.offsets[0], (0, 105));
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
        // Faixa inválida recusa em vez de inventar 0..100.
        assert!(validar_curva_fan(&curva_fan_padrao(), 80, 30).is_err());
    }

    #[test]
    fn tick_sem_temperatura_volta_ao_automatico() {
        let curva = ModoFan::Curva {
            curva: curva_fan_padrao(),
            piso_pct: FAN_PISO_PCT,
        };
        assert_eq!(alvo_fan_tick(&curva, None), AlvoFan::Automatico);
        let manual = ModoFan::Manual { pct: 30, piso_pct: FAN_PISO_PCT };
        assert_eq!(alvo_fan_tick(&manual, None), AlvoFan::Automatico);
        assert_eq!(alvo_fan_tick(&manual, Some(f64::NAN)), AlvoFan::Automatico);
        assert_eq!(
            alvo_fan_tick(&ModoFan::AutomaticoPendente, Some(50.0)),
            AlvoFan::Automatico
        );
        assert_eq!(alvo_fan_tick(&ModoFan::Automatico, None), AlvoFan::Nada);
    }

    #[test]
    fn tick_emergencia_e_failsafe_no_manual() {
        let manual = ModoFan::Manual { pct: 30, piso_pct: FAN_PISO_PCT };
        assert_eq!(alvo_fan_tick(&manual, Some(94.0)), AlvoFan::Pct(30));
        assert_eq!(alvo_fan_tick(&manual, Some(95.0)), AlvoFan::Pct(100));
        // Acima de 120 °C é emergência 100%, não "sem leitura".
        assert_eq!(temp_de_leitura(125), Some(125.0));
        assert_eq!(alvo_fan_tick(&manual, temp_de_leitura(125)), AlvoFan::Pct(100));
        assert_eq!(temp_de_leitura(201), None);
        let curva = ModoFan::Curva {
            curva: curva_fan_padrao(),
            piso_pct: FAN_PISO_PCT,
        };
        assert_eq!(alvo_fan_tick(&curva, temp_de_leitura(150)), AlvoFan::Pct(100));
    }

    #[test]
    fn tick_respeita_piso_e_backoff() {
        let manual = ModoFan::Manual { pct: 0, piso_pct: FAN_PISO_PCT };
        assert_eq!(alvo_fan_tick(&manual, Some(50.0)), AlvoFan::Pct(20));
        assert_eq!(backoff_tick(1), 1);
        assert_eq!(backoff_tick(2), 2);
        assert_eq!(backoff_tick(3), 4);
        assert_eq!(backoff_tick(4), 8);
        assert_eq!(backoff_tick(99), 8);
    }

    #[test]
    fn faixa_desconhecida_desabilita() {
        assert_eq!(prender_faixa(120, Some((50, 110))), Some(110));
        assert_eq!(prender_faixa(40, Some((50, 110))), Some(50));
        // Sem faixa lida: None (recusa), nunca o valor como veio.
        assert_eq!(prender_faixa(4000, None), None);
        assert_eq!(prender_faixa(90, Some((110, 50))), None);
        assert_eq!(
            faixa_efetiva(Some((-1000, 2000)), MEM_OFFSET_LIMITES_MHZ),
            Some((-1000, 2000))
        );
        assert_eq!(faixa_efetiva(None, MEM_OFFSET_LIMITES_MHZ), None);
        // Faixa lida fora dos limites duros: lixo, desabilita.
        assert_eq!(
            faixa_efetiva(Some((5000, 9000)), MEM_OFFSET_LIMITES_MHZ),
            None
        );
        assert_eq!(
            faixa_efetiva(Some((50, 150)), POWER_LIMIT_LIMITES_PCT),
            Some((50, 150))
        );
    }

    fn fixture_termica(
        versao_info: u32,
        flags_info: u32,
        ctrl: i32,
        min: i32,
        def: i32,
        max: i32,
        atual: i32,
    ) -> (Vec<u8>, Vec<u8>) {
        let mut info = vec![0u8; TERMICA_INFO_TAM];
        info[0..4].copy_from_slice(&versao_info.to_le_bytes());
        info[4..8].copy_from_slice(&flags_info.to_le_bytes());
        info[8..12].copy_from_slice(&ctrl.to_le_bytes());
        info[16..20].copy_from_slice(&(min * 256).to_le_bytes());
        info[20..24].copy_from_slice(&(def * 256).to_le_bytes());
        info[24..28].copy_from_slice(&(max * 256).to_le_bytes());
        let mut status = vec![0u8; TERMICA_STATUS_TAM];
        status[0..4].copy_from_slice(&((2u32 << 16) | 56).to_le_bytes());
        status[4..8].copy_from_slice(&1i32.to_le_bytes());
        status[8..12].copy_from_slice(&ctrl.to_le_bytes());
        status[12..16].copy_from_slice(&(atual * 256).to_le_bytes());
        (info, status)
    }

    #[test]
    fn temp_limit_politicas_parse_e_alvo() {
        // V2 canonico (unico layout publicado): flags com
        // count no byte baixo, controlador GPU=1.
        let (info, mut status) =
            fixture_termica((2 << 16) | 104, 1, 1, 65, 83, 90, 83);
        assert_eq!(
            temp_limit_de_politicas(&info, &status),
            Some((83, (65, 90)))
        );
        // RMW do alvo preserva count/controller/flags.
        assert!(gravar_alvo_termico(&info, &mut status, 75));
        assert_eq!(
            temp_limit_de_politicas(&info, &status),
            Some((75, (65, 90)))
        );
        // Caso real 0.9.6 (print 22:18): GetInfo/GetStatus
        // sucesso, mas flags do Info fora de 1..=4 (flags=0
        // ou bits altos) — nao pode recusar.
        for flags in [0u32, 0x8000_0000, 0xFFFF_FFFF, 7] {
            let (info, status) =
                fixture_termica((2 << 16) | 104, flags, 1, 65, 83, 90, 83);
            assert_eq!(
                temp_limit_de_politicas(&info, &status),
                Some((83, (65, 90))),
                "flags={flags:#x}"
            );
        }
        // Palavra de versao V1/V3 no mesmo layout V2: o
        // driver respondeu sucesso, parser nao depende dela.
        for v in [1u32, 3] {
            let (info, status) =
                fixture_termica((v << 16) | 104, 0, 1, 65, 83, 90, 83);
            assert_eq!(
                temp_limit_de_politicas(&info, &status),
                Some((83, (65, 90))),
                "versao={v}"
            );
        }
        // Entrada unica plausivel com outro controlador.
        let (info, mut status) =
            fixture_termica((2 << 16) | 104, 0, 9, 60, 80, 88, 80);
        assert_eq!(
            temp_limit_de_politicas(&info, &status),
            Some((80, (60, 88)))
        );
        assert!(gravar_alvo_termico(&info, &mut status, 70));
        assert_eq!(
            temp_limit_de_politicas(&info, &status),
            Some((70, (60, 88)))
        );
        // Faixa larga plausivel presa aos limites duros.
        let (info, status) =
            fixture_termica((2 << 16) | 104, 0, 1, 40, 83, 110, 83);
        assert_eq!(
            temp_limit_de_politicas(&info, &status),
            Some((83, (50, 100)))
        );
        // Lixo de layout: valores implausiveis recusam.
        let (info, status) =
            fixture_termica((2 << 16) | 104, 0, 1, 0, 0, 0, 0);
        assert_eq!(temp_limit_de_politicas(&info, &status), None);
        let (info, mut status) =
            fixture_termica((2 << 16) | 104, 0, 1, 65, 83, 90, 500);
        assert_eq!(temp_limit_de_politicas(&info, &status), None);
        assert!(!gravar_alvo_termico(&info, &mut status, 70));
        // Resumo cru nomeia os campos para o log.
        let (info, status) =
            fixture_termica((2 << 16) | 104, 0, 1, 65, 83, 90, 83);
        let resumo = resumo_politicas_cru(&info, &status);
        assert!(resumo.contains("info[0] ctrl=1 min=65 def=83 max=90"));
        assert!(resumo.contains("status[0] ctrl=1 alvo=83"));
    }

    #[test]
    fn faixa_fan_agregada_e_piso() {
        let fans = vec![fan(0, Some(30), Some(100)), fan(1, Some(25), Some(90))];
        assert_eq!(faixa_fan_agregada(&fans), Some((30, 90)));
        assert_eq!(piso_fan_efetivo((30, 90), false), 30);
        assert_eq!(piso_fan_efetivo((0, 100), false), FAN_PISO_PCT);
        assert_eq!(piso_fan_efetivo((0, 100), true), 0);
        // Um fan sem faixa desabilita manual/curva.
        let fans = vec![fan(0, Some(30), Some(100)), fan(1, None, None)];
        assert_eq!(faixa_fan_agregada(&fans), None);
        assert_eq!(faixa_fan_agregada(&[]), None);
    }

    #[test]
    fn casamento_pci_mesma_gpu() {
        // Multi-GPU: NVAPI [bus1, bus2], NVML na ordem inversa:
        // casa a primeira da NVAPI com o par dela na NVML.
        assert_eq!(casar_gpu(&[(1, 0), (2, 0)], &[(2, 0), (1, 0)]), Some((0, 1)));
        // Primeira da NVAPI sem par na NVML: não troca de GPU.
        assert_eq!(casar_gpu(&[(1, 0), (2, 0)], &[(2, 0)]), None);
        // PCI repetido de um lado: ambíguo, não casa.
        assert_eq!(casar_gpu(&[(1, 0)], &[(1, 0), (1, 0)]), None);
        assert_eq!(casar_gpu(&[(1, 0)], &[(1, 0)]), Some((0, 0)));
        // Sem par: não casa.
        assert_eq!(casar_gpu(&[(1, 0)], &[(2, 0)]), None);
        assert_eq!(casar_gpu(&[], &[(1, 0)]), None);
    }

    #[test]
    fn casamento_robusto_gpu_unica_e_bus() {
        let id = |pci, nome: Option<&str>, dev| IdentidadeGpu {
            pci,
            nome: nome.map(|n| n.to_string()),
            device_id: dev,
        };
        // Slot NVAPI != device NVML, bus único: casa só-bus.
        assert_eq!(
            casar_gpu_robusto(
                &[id(Some((9, 0)), Some("NVIDIA GeForce RTX 5060"), None)],
                &[id(Some((9, 0)), Some("NVIDIA GeForce RTX 5060"), None)]
            ),
            Some((0, 0, MetodoCasamento::PciExato))
        );
        assert_eq!(
            casar_gpu_robusto(
                &[id(Some((9, 3)), None, None)],
                &[id(Some((9, 0)), None, None)]
            ),
            Some((0, 0, MetodoCasamento::PciSoBus))
        );
        // Sem PCI de um lado, GPU única, mesmo nome normalizado.
        assert_eq!(
            casar_gpu_robusto(
                &[id(None, Some("NVIDIA GeForce RTX 5060"), None)],
                &[id(Some((9, 0)), Some("GeForce RTX 5060"), None)]
            ),
            Some((0, 0, MetodoCasamento::UnicaMesmoNome))
        );
        // Mesmo device id vence nome ausente.
        assert_eq!(
            casar_gpu_robusto(
                &[id(None, None, Some(0x2C05_10DE))],
                &[id(None, None, Some(0x2C05_10DE))]
            ),
            Some((0, 0, MetodoCasamento::UnicaMesmoDeviceId))
        );
        // Nomes diferentes / multi-GPU ambíguo: não casa.
        assert_eq!(
            casar_gpu_robusto(
                &[id(None, Some("RTX 5060"), None)],
                &[id(None, Some("RTX 4060"), None)]
            ),
            None
        );
        assert_eq!(
            casar_gpu_robusto(
                &[id(Some((9, 0)), None, None), id(Some((9, 0)), None, None)],
                &[id(Some((9, 0)), None, None)]
            ),
            None
        );
        assert_eq!(normalizar_nome_gpu("NVIDIA GeForce RTX 5060"), "rtx 5060");
    }

    #[test]
    fn faixa_conservadora_quando_driver_nao_expoe() {
        assert_eq!(
            faixa_ou_conservadora(None, MEM_OFFSET_CONSERVADOR_MHZ),
            (MEM_OFFSET_CONSERVADOR_MHZ, false)
        );
        assert_eq!(
            faixa_ou_conservadora(Some((-500, 3000)), MEM_OFFSET_CONSERVADOR_MHZ),
            ((-500, 3000), true)
        );
        assert_eq!(
            faixa_ou_conservadora(None, TEMP_LIMIT_CONSERVADOR_C),
            ((65, 90), false)
        );
    }

    #[test]
    fn sanidade_layout_vf() {
        let curva = curva_exemplo();
        assert!(sanidade_pontos_vf(&curva, 10).is_ok());
        // Tensão absurda = layout mudado.
        let mut lixo = curva.clone();
        lixo[3].tensao_mv = 99999;
        assert!(sanidade_pontos_vf(&lixo, 10).is_err());
        // Base absurda.
        let mut lixo = curva.clone();
        lixo[0].base_mhz = 99999;
        assert!(sanidade_pontos_vf(&lixo, 10).is_err());
        // Máscara menor que os pontos.
        assert!(sanidade_pontos_vf(&curva, 3).is_err());
        // Poucos pontos.
        assert!(sanidade_pontos_vf(&curva[..2], 2).is_err());
        // Tensão decrescente com o índice.
        let mut lixo = curva.clone();
        lixo[5].tensao_mv = 600;
        assert!(sanidade_pontos_vf(&lixo, 10).is_err());
    }

    #[test]
    fn caminho_dll_so_system32() {
        assert_eq!(
            caminho_dll_system32(r"C:\Windows\System32", "nvml.dll").as_deref(),
            Some(r"C:\Windows\System32\nvml.dll")
        );
        assert_eq!(
            caminho_dll_system32(r"C:\Windows\System32\", "nvapi64.dll").as_deref(),
            Some(r"C:\Windows\System32\nvapi64.dll")
        );
        // Nome com caminho, separador ou vazio: recusa.
        assert_eq!(caminho_dll_system32(r"C:\Windows\System32", r"..\nvml.dll"), None);
        assert_eq!(caminho_dll_system32(r"C:\Windows\System32", r"C:\nvml.dll"), None);
        assert_eq!(caminho_dll_system32("", "nvml.dll"), None);
        assert_eq!(caminho_dll_system32(r"C:\Windows\System32", "nvml.exe"), None);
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
            fan_abaixo_do_piso: false,
            curva_fan: curva_fan_padrao(),
            curva_vf: vec![PontoEditado { indice: 80, alvo_mhz: 2700 }],
        }
        .validado();
        assert_eq!(perfil.nome, "Undervolt 900mV");
        assert_eq!(perfil.core_offset_mhz, OFFSET_MAX_MHZ);
        let json = serde_json::to_string(&perfil).unwrap();
        let volta: PerfilTuning = serde_json::from_str(&json).unwrap();
        assert_eq!(volta, perfil);
        // Perfil antigo sem a marca: padrão seguro (piso vale).
        let antigo: PerfilTuning =
            serde_json::from_str(r#"{"nome":"x","fan_manual_pct":0}"#).unwrap();
        assert!(!antigo.fan_abaixo_do_piso);
        assert_eq!(antigo.validado().fan_manual_pct, Some(FAN_PISO_PCT));
    }

    #[test]
    fn fan_manual_piso_ou_marca_explicita() {
        let sem_marca = PerfilTuning {
            fan_manual_pct: Some(0),
            ..Default::default()
        }
        .validado();
        assert_eq!(sem_marca.fan_manual_pct, Some(FAN_PISO_PCT));
        let com_marca = PerfilTuning {
            fan_manual_pct: Some(0),
            fan_abaixo_do_piso: true,
            ..Default::default()
        }
        .validado();
        assert_eq!(com_marca.fan_manual_pct, Some(0));
        // Curva também respeita o piso sem a marca.
        let curva_baixa = PerfilTuning {
            curva_fan: vec![
                PontoFan { temp_c: 30, pct: 0 },
                PontoFan { temp_c: 80, pct: 80 },
            ],
            ..Default::default()
        }
        .validado();
        assert!(curva_baixa.curva_fan.iter().all(|p| p.pct >= FAN_PISO_PCT));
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
    fn resultado_tudo_ok_honesto() {
        let ok = ResultadoAplicar::novo(vec![LinhaResultado::ok(
            "Fan GPU",
            "automático".into(),
            "automático relido".into(),
        )]);
        assert!(ok.tudo_ok);
        let parcial = ResultadoAplicar::novo(vec![
            LinhaResultado::ok("Memória", "x".into(), "y".into()),
            LinhaResultado::erro("Fan GPU", "curva".into(), "sem leitura".into()),
        ]);
        assert!(!parcial.tudo_ok);
    }
}
