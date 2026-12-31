//! Tuning CPU estilo ThrottleStop (0.9.12) — lógica pura.
//!
//! Caminho real pesquisado: o módulo oficial `IntelMSR` do
//! PawnIO.Modules (LGPL-2.1, assinado; escrita MSR desde a
//! release 0.2.4) expõe leitura de uma whitelist de MSRs Intel e
//! escrita só de `MSR_OC_MAILBOX` (0x150, undervolt FIVR),
//! `MSR_PKG_POWER_LIMIT` (0x610, PL1/PL2) e mailboxes de VR
//! (não usamos). O módulo embutido na LibreHardwareMonitorLib
//! 0.9.6 é antigo e só leitura, por isso embutimos o
//! `IntelMSR.bin` oficial 0.2.12 (hash fixado) e o componente
//! elevado carrega ele no driver PawnIO já instalado.
//!
//! Fora da whitelist, portanto fora daqui (declarado na página,
//! nunca fingido): Speed Shift EPP (0x774), BD PROCHOT (0x1FC)
//! e desligar turbo (0x1A0).
//!
//! AMD (0.9.14, estilo Ryzen Master): módulo oficial assinado
//! `RyzenSMU` dos mesmos PawnIO.Modules 0.2.12, mailbox RSMU.
//! IDs Raphael publicados pela comunidade (ZenStates-Core):
//! Curve Optimizer por núcleo 0x06 / todos 0x07 / ler 0xD5,
//! boost Fmax ler 0x6E / escrever 0x70, scalar ler 0x6D
//! (escala não confirmada — só leitura crua declarada),
//! limites fundidos PPT/TDC/EDC/temp 0xD9/0xDB/0xDC/0xDE e
//! valores PPT/TDC/EDC da PM table versão 0x540004. Limites
//! PPT/TDC/EDC e PBO scalar ficam na BIOS (sem leitura do
//! atual/escala), declarados — nunca fingidos.

use serde::{Deserialize, Serialize};

/// Módulo oficial assinado embutido (PawnIO.Modules 0.2.12).
pub const INTELMSR_ARQUIVO: &str = "IntelMSR.bin";
pub const INTELMSR_SHA256: &str =
    "30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12";
pub const INTELMSR_VERSAO: &str = "0.2.12";

/// Módulo oficial assinado RyzenSMU (PawnIO.Modules 0.2.12).
pub const RYZENSMU_ARQUIVO: &str = "RyzenSMU.bin";
pub const RYZENSMU_SHA256: &str =
    "301d9ca397108e09f31bfbd5ac4c9bb4f352a5de68532c32db3ba7ddcde93450";

/// Curve Optimizer conservador: só negativo ou zero.
pub const CO_MIN: i32 = -30;
pub const CO_MAX: i32 = 0;
pub const CO_SLOTS: usize = 8;
/// Boost override sobre o Fmax original (MHz).
pub const BOOST_DELTA_MIN_MHZ: i32 = -200;
pub const BOOST_DELTA_MAX_MHZ: i32 = 200;

/// Argumento SMU do CO por núcleo: slot nos bits [27:20]
/// (CCD<<8 | núcleo local, deslocado 20) e margem com sinal
/// nos 16 bits baixos — formato publicado do RSMU Raphael.
pub fn arg_co_nucleo(slot: usize, margem: i32) -> u32 {
    (((slot as u32) & 0xFF) << 20) | ((margem as u32) & 0xFFFF)
}

/// Argumento do CO todos os núcleos: só a margem.
pub fn arg_co_todos(margem: i32) -> u32 {
    (margem as u32) & 0xFFFF
}

/// Margem lida de volta (16 bits baixos com sinal).
pub fn decodificar_co(arg: u32) -> i32 {
    (arg & 0xFFFF) as u16 as i16 as i32
}

/// Pedido AMD validado da página.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PedidoAmd {
    /// true = um valor para todos; false = por núcleo.
    pub co_todos_modo: bool,
    pub co_todos: i32,
    pub co_nucleos: [i32; CO_SLOTS],
    pub boost_delta_mhz: i32,
}

pub fn validar_pedido_amd(p: PedidoAmd) -> Result<PedidoAmd, String> {
    let faixa = |nome: &str, v: i32| -> Result<(), String> {
        if (CO_MIN..=CO_MAX).contains(&v) {
            Ok(())
        } else {
            Err(format!(
                "Curve Optimizer {nome} fora da faixa segura \
                 ({CO_MIN}..{CO_MAX}): {v} — nada aplicado."
            ))
        }
    };
    faixa("todos", p.co_todos)?;
    for (i, v) in p.co_nucleos.iter().enumerate() {
        faixa(&format!("núcleo {i}"), *v)?;
    }
    if !(BOOST_DELTA_MIN_MHZ..=BOOST_DELTA_MAX_MHZ)
        .contains(&p.boost_delta_mhz)
    {
        return Err(format!(
            "boost override fora da faixa segura \
             ({BOOST_DELTA_MIN_MHZ}..{BOOST_DELTA_MAX_MHZ} MHz): \
             {} — nada aplicado.",
            p.boost_delta_mhz
        ));
    }
    Ok(p)
}

pub fn montar_comando_cpu_amd_aplicar(
    p: PedidoAmd,
) -> Result<String, String> {
    let p = validar_pedido_amd(p)?;
    Ok(format!(
        "{}\n",
        serde_json::json!({
            "cmd": "cpu-amd-aplicar",
            "co_todos_modo": p.co_todos_modo,
            "co_todos": p.co_todos,
            "co_nucleos": p.co_nucleos,
            "boost_delta_mhz": p.boost_delta_mhz,
        })
    ))
}

/// Limites conservadores do undervolt (mV). Só negativo ou zero:
/// overvolt pela interface não existe aqui.
pub const OFFSET_MIN_MV: i32 = -150;
pub const OFFSET_MAX_MV: i32 = 0;
/// Limites conservadores de PL1/PL2 (W) para notebook/desktop
/// comum; o sidecar ainda prende ao máximo do MSR_PKG_POWER_INFO
/// quando ele é plausível.
pub const PL_MIN_W: f64 = 5.0;
pub const PL1_MAX_W: f64 = 65.0;
pub const PL2_MAX_W: f64 = 95.0;

/// Planos FIVR do MSR 0x150 que expomos.
pub const PLANO_CORE: u64 = 0;
pub const PLANO_IGPU: u64 = 1;
pub const PLANO_CACHE: u64 = 2;

/// Codifica offset em mV no payload do OC mailbox: valor de
/// 11 bits com sinal (mV × 1,024) nos bits 31:21 — formato
/// público usado por ThrottleStop/intel-undervolt.
pub fn codificar_offset_mv(mv: f64) -> u32 {
    let bruto = (mv * 1.024).round() as i32;
    let limitado = bruto.clamp(-1024, 1023);
    ((limitado as u32) & 0x7FF) << 21
}

/// Decodifica o payload lido de volta para mV.
pub fn decodificar_offset_mv(payload: u32) -> f64 {
    let bruto = ((payload >> 21) & 0x7FF) as i32;
    let com_sinal = if bruto & 0x400 != 0 {
        bruto - 0x800
    } else {
        bruto
    };
    com_sinal as f64 / 1.024
}

/// Valor completo do MSR 0x150: bit 63, plano [42:40],
/// comando [39:32] (0x10 ler offset, 0x11 escrever offset),
/// payload [31:0].
pub fn valor_oc_mailbox(plano: u64, comando: u64, payload: u32) -> u64 {
    (1u64 << 63)
        | ((plano & 0x7) << 40)
        | ((comando & 0xFF) << 32)
        | payload as u64
}

/// Unidade de potência do RAPL (MSR 0x606 bits [3:0]):
/// watts por passo = 1 / 2^n. None se implausível.
pub fn watts_por_passo(unidade_msr: u64) -> Option<f64> {
    let n = unidade_msr & 0xF;
    if n > 10 {
        return None;
    }
    Some(1.0 / (1u64 << n) as f64)
}

/// PL1/PL2 (W) de um MSR_PKG_POWER_LIMIT cru.
pub fn decodificar_pl(msr: u64, watts_passo: f64) -> (f64, f64) {
    let pl1 = (msr & 0x7FFF) as f64 * watts_passo;
    let pl2 = ((msr >> 32) & 0x7FFF) as f64 * watts_passo;
    (pl1, pl2)
}

/// Reescreve PL1/PL2 preservando todos os outros bits
/// (enable, clamp, janelas de tempo, lock).
pub fn codificar_pl(msr_atual: u64, pl1_w: f64, pl2_w: f64, watts_passo: f64) -> u64 {
    let passos = |w: f64| -> u64 {
        if watts_passo <= 0.0 {
            return 0;
        }
        (w / watts_passo).round().clamp(0.0, 0x7FFF as f64) as u64
    };
    let mut novo = msr_atual;
    novo = (novo & !0x7FFFu64) | passos(pl1_w);
    novo = (novo & !(0x7FFFu64 << 32)) | (passos(pl2_w) << 32);
    novo
}

/// Pedido validado da página (antes de ir ao componente; o
/// sidecar valida de novo com os mesmos limites).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PedidoCpu {
    pub core_mv: i32,
    pub cache_mv: i32,
    pub igpu_mv: i32,
    pub pl1_w: f64,
    pub pl2_w: f64,
}

pub fn validar_pedido(p: PedidoCpu) -> Result<PedidoCpu, String> {
    for (nome, mv) in [
        ("CPU Core", p.core_mv),
        ("CPU Cache", p.cache_mv),
        ("iGPU", p.igpu_mv),
    ] {
        if !(OFFSET_MIN_MV..=OFFSET_MAX_MV).contains(&mv) {
            return Err(format!(
                "offset {nome} fora da faixa segura \
                 ({OFFSET_MIN_MV}..{OFFSET_MAX_MV} mV): {mv} mV — nada aplicado."
            ));
        }
    }
    if !p.pl1_w.is_finite() || !p.pl2_w.is_finite() {
        return Err("PL1/PL2 inválidos — nada aplicado.".into());
    }
    let pl1 = p.pl1_w.clamp(PL_MIN_W, PL1_MAX_W);
    let pl2 = p.pl2_w.clamp(pl1, PL2_MAX_W);
    Ok(PedidoCpu {
        pl1_w: (pl1 * 10.0).round() / 10.0,
        pl2_w: (pl2 * 10.0).round() / 10.0,
        ..p
    })
}

/// Fornecedor pelo nome do processador (coleta do Windows).
/// Desconhecido não vira Intel nem AMD no chute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FornecedorCpu {
    Intel,
    Amd,
    Outro,
}

pub fn fornecedor_cpu(nome: Option<&str>) -> FornecedorCpu {
    let nome = nome.unwrap_or("").to_lowercase();
    if nome.contains("intel") {
        FornecedorCpu::Intel
    } else if nome.contains("amd") || nome.contains("ryzen") {
        FornecedorCpu::Amd
    } else {
        FornecedorCpu::Outro
    }
}

/// Estado lido pelo componente elevado (vai para a página).
/// Campo ausente = sem leitura, nunca zero inventado.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EstadoCpu {
    pub fornecedor: Option<FornecedorCpu>,
    pub nome: Option<String>,
    /// Leitura MSR funcionou (módulo carregou no PawnIO).
    pub msr_ok: bool,
    pub core_mv: Option<f64>,
    pub cache_mv: Option<f64>,
    pub igpu_mv: Option<f64>,
    pub pl1_w: Option<f64>,
    pub pl2_w: Option<f64>,
    /// TDP/térmico e máximo do MSR_PKG_POWER_INFO, se plausíveis.
    pub tdp_w: Option<f64>,
    pub pl_max_w: Option<f64>,
    pub tjmax_c: Option<f64>,
    pub turbo_max_mhz: Option<f64>,
    /// Escrita recusada/ignorada pelo firmware (leitura de volta
    /// zerada pedindo offset): undervolt travado pela BIOS.
    pub undervolt_travado: bool,
    /// Nós aplicamos algo nesta sessão (restaura ao fechar).
    pub aplicado: bool,
    /// AMD: mailbox RSMU respondeu (módulo RyzenSMU carregou).
    pub smu_ok: bool,
    /// Curve Optimizer lido por slot (null = sem leitura).
    pub co_nucleos: Vec<Option<i32>>,
    pub fmax_mhz: Option<f64>,
    /// PBO scalar cru (escala não confirmada — declarado).
    pub scalar_raw: Option<f64>,
    /// Valores atuais da PM table (só versão conhecida).
    pub ppt_w: Option<f64>,
    pub tdc_a: Option<f64>,
    pub edc_a: Option<f64>,
    /// Limites fundidos lidos da SMU.
    pub ppt_limite_w: Option<f64>,
    pub tdc_limite_a: Option<f64>,
    pub edc_limite_a: Option<f64>,
    pub temp_limite_c: Option<f64>,
    pub mensagem: Option<String>,
    pub mensagem_erro: bool,
}

/// Linha do componente: {"tipo":"cpu","estado":{...}} ou
/// {"tipo":"cpu","erro":"..."}. Valida faixas antes de mostrar.
pub fn mensagem_cpu(texto: &str) -> Option<EstadoCpu> {
    let bruto: serde_json::Value = serde_json::from_str(texto).ok()?;
    if bruto["tipo"].as_str() != Some("cpu") {
        return None;
    }
    if let Some(erro) = bruto["erro"].as_str() {
        let limpo: String = erro.chars().take(400).collect();
        return Some(EstadoCpu {
            mensagem: Some(limpo),
            mensagem_erro: true,
            ..EstadoCpu::default()
        });
    }
    let mut estado: EstadoCpu =
        serde_json::from_value(bruto["estado"].clone()).ok()?;
    let faixa = |v: Option<f64>, min: f64, max: f64| {
        v.filter(|x| x.is_finite() && *x >= min && *x <= max)
    };
    estado.core_mv = faixa(estado.core_mv, -300.0, 100.0);
    estado.cache_mv = faixa(estado.cache_mv, -300.0, 100.0);
    estado.igpu_mv = faixa(estado.igpu_mv, -300.0, 100.0);
    estado.pl1_w = faixa(estado.pl1_w, 0.0, 500.0);
    estado.pl2_w = faixa(estado.pl2_w, 0.0, 500.0);
    estado.tdp_w = faixa(estado.tdp_w, 1.0, 500.0);
    estado.pl_max_w = faixa(estado.pl_max_w, 1.0, 500.0);
    estado.tjmax_c = faixa(estado.tjmax_c, 50.0, 120.0);
    estado.turbo_max_mhz = faixa(estado.turbo_max_mhz, 500.0, 9000.0);
    estado.co_nucleos.truncate(CO_SLOTS);
    for v in estado.co_nucleos.iter_mut() {
        *v = v.filter(|x| (-60..=60).contains(x));
    }
    estado.fmax_mhz = faixa(estado.fmax_mhz, 500.0, 9000.0);
    estado.scalar_raw = faixa(estado.scalar_raw, 0.0, 1e9);
    estado.ppt_w = faixa(estado.ppt_w, 0.0, 1000.0);
    estado.tdc_a = faixa(estado.tdc_a, 0.0, 1000.0);
    estado.edc_a = faixa(estado.edc_a, 0.0, 1000.0);
    estado.ppt_limite_w = faixa(estado.ppt_limite_w, 1.0, 1000.0);
    estado.tdc_limite_a = faixa(estado.tdc_limite_a, 1.0, 1000.0);
    estado.edc_limite_a = faixa(estado.edc_limite_a, 1.0, 1000.0);
    estado.temp_limite_c = faixa(estado.temp_limite_c, 30.0, 130.0);
    if let Some(m) = &estado.mensagem {
        estado.mensagem = Some(m.chars().take(600).collect());
    }
    if let Some(n) = &estado.nome {
        estado.nome = Some(n.chars().take(120).collect());
    }
    Some(estado)
}

pub fn montar_comando_cpu_ler() -> String {
    "{\"cmd\":\"cpu-ler\"}\n".into()
}

pub fn montar_comando_cpu_reset() -> String {
    "{\"cmd\":\"cpu-reset\"}\n".into()
}

pub fn montar_comando_cpu_aplicar(p: PedidoCpu) -> Result<String, String> {
    let p = validar_pedido(p)?;
    Ok(format!(
        "{}\n",
        serde_json::json!({
            "cmd": "cpu-aplicar",
            "core_mv": p.core_mv,
            "cache_mv": p.cache_mv,
            "igpu_mv": p.igpu_mv,
            "pl1_w": p.pl1_w,
            "pl2_w": p.pl2_w,
        })
    ))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn offset_ida_e_volta() {
        for mv in [0.0, -10.0, -50.0, -80.0, -100.0, -125.0, -150.0] {
            let volta = decodificar_offset_mv(codificar_offset_mv(mv));
            assert!((volta - mv).abs() < 1.0, "{mv} -> {volta}");
        }
        // Exemplo público: 0xF9A00000 = -49,8 mV.
        assert!((decodificar_offset_mv(0xF9A0_0000) + 49.8).abs() < 0.1);
        assert_eq!(codificar_offset_mv(0.0), 0);
    }

    #[test]
    fn mailbox_monta_bits() {
        let v = valor_oc_mailbox(PLANO_CACHE, 0x11, codificar_offset_mv(-80.0));
        assert_eq!(v >> 63, 1);
        assert_eq!((v >> 40) & 0x7, 2);
        assert_eq!((v >> 32) & 0xFF, 0x11);
    }

    #[test]
    fn pl_ida_e_volta_preservando_bits() {
        // Unidade típica: 1/8 W por passo (n=3).
        let passo = watts_por_passo(3).unwrap();
        assert_eq!(passo, 0.125);
        // MSR com enable+clamp+janela ligados fora dos campos PL.
        let atual: u64 = 0x8000_0000_00DC_8000 | (120) | (200u64 << 32);
        let (pl1, pl2) = decodificar_pl(atual, passo);
        assert_eq!((pl1, pl2), (15.0, 25.0));
        let novo = codificar_pl(atual, 20.0, 35.0, passo);
        assert_eq!(decodificar_pl(novo, passo), (20.0, 35.0));
        // Bits fora de PL1/PL2 intactos.
        assert_eq!(novo & !0x7FFF_0000_7FFFu64, atual & !0x7FFF_0000_7FFFu64);
        assert!(watts_por_passo(15).is_none());
    }

    #[test]
    fn pedido_clampa_e_recusa() {
        let ok = validar_pedido(PedidoCpu {
            core_mv: -80,
            cache_mv: -80,
            igpu_mv: 0,
            pl1_w: 200.0,
            pl2_w: 10.0,
        })
        .unwrap();
        assert_eq!(ok.pl1_w, PL1_MAX_W);
        assert!(ok.pl2_w >= ok.pl1_w);
        assert!(validar_pedido(PedidoCpu {
            core_mv: 10,
            cache_mv: 0,
            igpu_mv: 0,
            pl1_w: 15.0,
            pl2_w: 25.0,
        })
        .is_err());
        assert!(validar_pedido(PedidoCpu {
            core_mv: -200,
            cache_mv: 0,
            igpu_mv: 0,
            pl1_w: 15.0,
            pl2_w: 25.0,
        })
        .is_err());
    }

    #[test]
    fn fornecedor_e_mensagem() {
        assert_eq!(
            fornecedor_cpu(Some("Intel(R) Core(TM) i5-8265U")),
            FornecedorCpu::Intel
        );
        assert_eq!(
            fornecedor_cpu(Some("AMD Ryzen 5 7600")),
            FornecedorCpu::Amd
        );
        assert_eq!(fornecedor_cpu(None), FornecedorCpu::Outro);
        let e = mensagem_cpu(
            r#"{"tipo":"cpu","estado":{"fornecedor":"intel","msr_ok":true,"core_mv":-79.1,"pl1_w":15.0,"pl2_w":9999.0,"undervolt_travado":false,"aplicado":true}}"#,
        )
        .unwrap();
        assert_eq!(e.core_mv, Some(-79.1));
        assert_eq!(e.pl2_w, None); // implausível some, não vira número
        assert!(mensagem_cpu(r#"{"tipo":"fan"}"#).is_none());
        let erro = mensagem_cpu(r#"{"tipo":"cpu","erro":"sem PawnIO"}"#).unwrap();
        assert!(erro.mensagem_erro);
    }

    #[test]
    fn co_codifica_e_decodifica() {
        assert_eq!(arg_co_todos(-20), 0xFFEC);
        assert_eq!(arg_co_nucleo(0, -20), 0xFFEC);
        assert_eq!(arg_co_nucleo(7, -30), (7 << 20) | 0xFFE2);
        assert_eq!(decodificar_co(0xFFEC), -20);
        assert_eq!(decodificar_co(arg_co_nucleo(3, 0)), 0);
    }

    #[test]
    fn pedido_amd_valida() {
        let ok = PedidoAmd {
            co_todos_modo: true,
            co_todos: -20,
            co_nucleos: [-10; CO_SLOTS],
            boost_delta_mhz: 200,
        };
        assert!(validar_pedido_amd(ok).is_ok());
        assert!(montar_comando_cpu_amd_aplicar(ok)
            .unwrap()
            .contains("cpu-amd-aplicar"));
        for ruim in [
            PedidoAmd { co_todos: -31, ..ok },
            PedidoAmd { co_todos: 1, ..ok },
            PedidoAmd {
                co_nucleos: [0, 0, 0, 0, 0, 0, 0, -40],
                ..ok
            },
            PedidoAmd { boost_delta_mhz: 201, ..ok },
            PedidoAmd { boost_delta_mhz: -201, ..ok },
        ] {
            assert!(validar_pedido_amd(ruim).is_err());
        }
        let e = mensagem_cpu(
            r#"{"tipo":"cpu","estado":{"fornecedor":"amd","smu_ok":true,"co_nucleos":[-20,-20,null,-99],"fmax_mhz":5150,"ppt_w":88.0,"temp_limite_c":95}}"#,
        )
        .unwrap();
        assert_eq!(e.co_nucleos, vec![Some(-20), Some(-20), None, None]);
        assert_eq!(e.fmax_mhz, Some(5150.0));
    }
}
