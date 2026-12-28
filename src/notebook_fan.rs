//! Fan de notebook estilo NotebookFanControl (0.9.0).
//!
//! Pesquisa (2026-12-28): o NotebookFanControl (hirschmann/nbfc) e o
//! NBFC-Linux só têm configs Dell para Inspiron 7348, Inspiron 7375,
//! Vostro 3350 e XPS M1530 — NÃO existe config conhecida para o Dell
//! Inspiron 3583 nem para a família Inspiron 15 3000. Em Dell, o
//! caminho conhecido da comunidade não é registrador EC genérico, e
//! sim chamadas SMM ao BIOS via driver de terceiros (DellFanManagement,
//! GPL-3.0), com níveis discretos e exigência de ajuste de política
//! de assinatura — caminho que NÃO embutimos sem declarar e sem
//! prova no hardware dele.
//!
//! Por isso esta versão entrega as funções NBFC em modo seguro:
//! detecção de modelo, veredito honesto de suporte, curva
//! temperatura×percentual editável e salvável, percentual manual
//! salvável e descoberta somente leitura (relatório para mapear o
//! modelo). Nenhuma escrita em registrador EC/SMM é feita no chute:
//! `escrita_habilitada` só vira verdade com config verificada E
//! caminho de acesso provado, o que hoje não existe para nenhum
//! modelo aqui. Fatos de registradores documentados publicamente
//! seriam implementados do zero com crédito; nenhum código/config
//! GPL do NBFC foi copiado.

use serde::{Deserialize, Serialize};

/// Modelos Dell com config pública conhecida no NBFC/NBFC-Linux.
/// Conhecer a config NÃO habilita escrita aqui: falta caminho de
/// acesso EC verificado no Windows sem driver novo não declarado.
pub const MODELOS_COM_CONFIG_CONHECIDA: &[&str] = &[
    "inspiron 7348",
    "inspiron 7375",
    "vostro 3350",
    "xps m1530",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Veredito {
    /// Modelo com config pública conhecida (escrita ainda não
    /// habilitada nesta versão — ver módulo).
    ConfigConhecida,
    /// Sem config conhecida: somente leitura/descoberta.
    SemConfig,
    /// Modelo não detectado.
    Desconhecido,
}

/// Normaliza fabricante/modelo para comparação exata: minúsculas,
/// só letras/números/espaço, espaços colapsados.
pub fn normalizar_nome(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut ultimo_espaco = true;
    for c in texto.chars() {
        if c.is_alphanumeric() {
            for minuscula in c.to_lowercase() {
                saida.push(minuscula);
            }
            ultimo_espaco = false;
        } else if !ultimo_espaco {
            saida.push(' ');
            ultimo_espaco = true;
        }
    }
    saida.trim().to_string()
}

/// Veredito exige fabricante Dell E modelo exato normalizado
/// (0.9.1). Substring não basta: "Inspiron 7348X" de outro
/// fabricante, ou modelo que apenas contém o nome conhecido, é
/// SemConfig — este veredito nunca pode virar porteira de escrita
/// por semelhança.
pub fn veredito(fabricante: Option<&str>, modelo: Option<&str>) -> Veredito {
    let modelo = modelo.map(normalizar_nome).filter(|m| !m.is_empty());
    let Some(modelo) = modelo else {
        return Veredito::Desconhecido;
    };
    // SMBIOS às vezes traz "Dell Inspiron 7348" no campo modelo.
    let modelo = modelo
        .strip_prefix("dell ")
        .unwrap_or(&modelo)
        .to_string();
    let fabricante_dell = fabricante
        .map(normalizar_nome)
        .map(|f| {
            f == "dell"
                || f.starts_with("dell ")
                || f.contains(" dell ")
        })
        .unwrap_or(false);
    if fabricante_dell
        && MODELOS_COM_CONFIG_CONHECIDA
            .iter()
            .any(|conhecido| modelo == *conhecido)
    {
        Veredito::ConfigConhecida
    } else {
        Veredito::SemConfig
    }
}

/// Escrita em EC/SMM nunca é habilitada sem config verificada e
/// caminho provado no hardware. Hoje: sempre falso, de propósito.
pub fn escrita_habilitada(_v: &Veredito) -> bool {
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PontoCurva {
    pub temp_c: f64,
    pub percentual: f64,
}

pub fn curva_padrao() -> Vec<PontoCurva> {
    vec![
        PontoCurva { temp_c: 50.0, percentual: 30.0 },
        PontoCurva { temp_c: 65.0, percentual: 50.0 },
        PontoCurva { temp_c: 75.0, percentual: 70.0 },
        PontoCurva { temp_c: 85.0, percentual: 90.0 },
        PontoCurva { temp_c: 95.0, percentual: 100.0 },
    ]
}

/// Valida e normaliza: 2–8 pontos, temperatura crescente (30–105),
/// percentual monotônico não-decrescente com piso de 20% (exceto
/// 100% no topo térmico), tudo finito.
pub fn curva_validada(pontos: Vec<PontoCurva>) -> Vec<PontoCurva> {
    let mut limpos: Vec<PontoCurva> = pontos
        .into_iter()
        .filter(|p| p.temp_c.is_finite() && p.percentual.is_finite())
        .map(|p| PontoCurva {
            temp_c: p.temp_c.clamp(30.0, 105.0).round(),
            percentual: p.percentual.clamp(20.0, 100.0).round(),
        })
        .collect();
    limpos.sort_by(|a, b| a.temp_c.partial_cmp(&b.temp_c).unwrap());
    limpos.dedup_by(|a, b| (a.temp_c - b.temp_c).abs() < 0.5);
    if limpos.len() < 2 {
        return curva_padrao();
    }
    // Reduz para 8 pontos removendo o ponto interno mais
    // redundante (menor distância de temperatura aos vizinhos),
    // NUNCA o primeiro nem o último: o topo térmico (maior
    // temperatura, maior percentual) jamais é descartado (0.9.1;
    // o truncate(8) antigo jogava fora justamente ele).
    while limpos.len() > 8 {
        let mut remover = 1usize;
        let mut menor_distancia = f64::INFINITY;
        for i in 1..limpos.len() - 1 {
            let distancia =
                (limpos[i].temp_c - limpos[i - 1].temp_c).abs()
                    + (limpos[i + 1].temp_c - limpos[i].temp_c).abs();
            if distancia < menor_distancia {
                menor_distancia = distancia;
                remover = i;
            }
        }
        limpos.remove(remover);
    }
    // Monotônica: percentual nunca desce quando a temperatura sobe.
    for i in 1..limpos.len() {
        if limpos[i].percentual < limpos[i - 1].percentual {
            limpos[i].percentual = limpos[i - 1].percentual;
        }
    }
    limpos
}

/// Percentual da curva para uma temperatura (interpolação linear,
/// preso às pontas). Sem leitura de temperatura: None — quem
/// comanda deve voltar ao automático, nunca chutar.
pub fn percentual_na_curva(curva: &[PontoCurva], temp_c: Option<f64>) -> Option<f64> {
    let temp = temp_c.filter(|t| t.is_finite())?;
    if curva.is_empty() {
        return None;
    }
    if temp <= curva[0].temp_c {
        return Some(curva[0].percentual);
    }
    for par in curva.windows(2) {
        let (a, b) = (par[0], par[1]);
        if temp <= b.temp_c {
            let fracao = (temp - a.temp_c) / (b.temp_c - a.temp_c).max(1.0);
            return Some(a.percentual + fracao * (b.percentual - a.percentual));
        }
    }
    Some(curva[curva.len() - 1].percentual)
}

/// Failsafe térmico: CPU ≥95 °C força 100%; sem leitura, automático.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decisao {
    Percentual(f64),
    Automatico,
}

pub fn decidir(curva: &[PontoCurva], temp_cpu_c: Option<f64>) -> Decisao {
    match temp_cpu_c.filter(|t| t.is_finite()) {
        None => Decisao::Automatico,
        Some(t) if t >= 95.0 => Decisao::Percentual(100.0),
        Some(t) => match percentual_na_curva(curva, Some(t)) {
            Some(p) => Decisao::Percentual(p.clamp(20.0, 100.0)),
            None => Decisao::Automatico,
        },
    }
}

pub fn percentual_manual_valido(p: f64) -> Option<f64> {
    if p.is_finite() && (20.0..=100.0).contains(&p) {
        Some(p.round())
    } else {
        None
    }
}

/// Perfil salvo (dados.json). Guardar não é aplicar: nada é
/// comandado ao abrir, e nesta versão nada é escrito no EC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotebookFanConfig {
    #[serde(default = "curva_padrao")]
    pub curva: Vec<PontoCurva>,
    #[serde(default = "manual_padrao")]
    pub percentual_manual: f64,
    /// "curva" | "manual" | "leitura" (somente leitura).
    #[serde(default = "modo_padrao")]
    pub modo: String,
}

fn manual_padrao() -> f64 {
    60.0
}
fn modo_padrao() -> String {
    "leitura".into()
}

impl Default for NotebookFanConfig {
    fn default() -> Self {
        NotebookFanConfig {
            curva: curva_padrao(),
            percentual_manual: manual_padrao(),
            modo: modo_padrao(),
        }
    }
}

impl NotebookFanConfig {
    pub fn validada(mut self) -> Self {
        self.curva = curva_validada(self.curva);
        self.percentual_manual =
            percentual_manual_valido(self.percentual_manual).unwrap_or(60.0);
        if !["curva", "manual", "leitura"].contains(&self.modo.as_str()) {
            self.modo = modo_padrao();
        }
        self
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn inspiron_3583_sem_config_conhecida() {
        assert_eq!(
            veredito(Some("Dell Inc."), Some("Inspiron 3583")),
            Veredito::SemConfig
        );
        assert_eq!(
            veredito(Some("Dell Inc."), Some("Inspiron 7348")),
            Veredito::ConfigConhecida
        );
        assert_eq!(veredito(None, None), Veredito::Desconhecido);
        // Escrita nunca habilitada no chute, nem com config conhecida.
        assert!(!escrita_habilitada(&Veredito::ConfigConhecida));
        assert!(!escrita_habilitada(&Veredito::SemConfig));
    }

    #[test]
    fn curva_monotonica_e_interpolacao() {
        let curva = curva_validada(vec![
            PontoCurva { temp_c: 80.0, percentual: 40.0 },
            PontoCurva { temp_c: 50.0, percentual: 60.0 },
            PontoCurva { temp_c: 95.0, percentual: 100.0 },
        ]);
        assert_eq!(curva[0].temp_c, 50.0);
        assert!(curva.windows(2).all(|p| p[1].percentual >= p[0].percentual));
        assert_eq!(percentual_na_curva(&curva, Some(40.0)), Some(60.0));
        assert_eq!(percentual_na_curva(&curva, None), None);
        let meio = percentual_na_curva(&curva_padrao(), Some(70.0)).unwrap();
        assert!((50.0..70.0).contains(&meio));
    }

    #[test]
    fn failsafe_e_sem_leitura() {
        let curva = curva_padrao();
        assert_eq!(decidir(&curva, Some(98.0)), Decisao::Percentual(100.0));
        assert_eq!(decidir(&curva, None), Decisao::Automatico);
        assert_eq!(percentual_manual_valido(10.0), None);
        assert_eq!(percentual_manual_valido(60.4), Some(60.0));
    }

    #[test]
    fn config_padrao_segura() {
        let c = NotebookFanConfig::default().validada();
        assert_eq!(c.modo, "leitura");
        assert!(c.curva.len() >= 2);
        let ruim = NotebookFanConfig {
            curva: vec![],
            percentual_manual: f64::NAN,
            modo: "x".into(),
        }
        .validada();
        assert_eq!(ruim.modo, "leitura");
        assert_eq!(ruim.percentual_manual, 60.0);
    }

    #[test]
    fn veredito_exige_fabricante_e_modelo_exato() {
        // Dell + modelo exato (com ruído de caixa/pontuação).
        assert_eq!(
            veredito(Some("Dell Inc."), Some("Inspiron 7348")),
            Veredito::ConfigConhecida
        );
        assert_eq!(
            veredito(Some("DELL"), Some("dell  inspiron-7348")),
            Veredito::ConfigConhecida
        );
        // Outro fabricante com o mesmo nome de modelo: não.
        assert_eq!(
            veredito(Some("Positivo"), Some("Inspiron 7348")),
            Veredito::SemConfig
        );
        // Sem fabricante não dá para afirmar: não.
        assert_eq!(
            veredito(None, Some("Inspiron 7348")),
            Veredito::SemConfig
        );
        // Substring/variação do modelo: não (era o furo antigo).
        assert_eq!(
            veredito(Some("Dell Inc."), Some("Inspiron 7348X")),
            Veredito::SemConfig
        );
        assert_eq!(
            veredito(Some("Dell Inc."), Some("Inspiron 15 7348")),
            Veredito::SemConfig
        );
        assert_eq!(veredito(Some("Dell Inc."), Some("  ")), Veredito::Desconhecido);
    }

    #[test]
    fn curva_longa_preserva_topo_termico() {
        let pontos: Vec<PontoCurva> = (0..12)
            .map(|i| PontoCurva {
                temp_c: 40.0 + i as f64 * 5.0,
                percentual: 20.0 + i as f64 * 7.0,
            })
            .collect();
        let curva = curva_validada(pontos);
        assert_eq!(curva.len(), 8);
        // Topo (95 °C, maior percentual) continua lá.
        let topo = curva.last().unwrap();
        assert_eq!(topo.temp_c, 95.0);
        assert_eq!(topo.percentual, 97.0);
        assert_eq!(curva.first().unwrap().temp_c, 40.0);
        assert!(curva
            .windows(2)
            .all(|p| p[1].temp_c > p[0].temp_c
                && p[1].percentual >= p[0].percentual));
    }
}
