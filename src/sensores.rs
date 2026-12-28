//! Componente elevado opcional (0.6.0): sensores completos +
//! overlay tipo RivaTuner, um UAC só para os dois.
//!
//! A interface e o núcleo do Lastro Rust são Rust original. Para ler
//! temperatura de CPU, fans/voltages da placa-mãe e afins em
//! qualquer PC Windows (universal, sem código por placa), usa o
//! motor open source LibreHardwareMonitorLib 0.9.6 (MPL-2.0,
//! C#, sem modificação) num sidecar próprio nosso
//! (sensores/Program.cs, .NET Framework 4.7.2), com o driver
//! oficial assinado PawnIO 2.2.0 (GPL-2.0) quando instalado.
//! Nada disso roda sem o clique em "Ativar" + aprovação no UAC.
//! Leitura é o padrão; escrita só existe na página Fans (0.4.0),
//! no clique, nos controles que o motor expõe, com piso de
//! segurança, failsafe térmico e restauração ao automático ao
//! fechar/desativar. O overlay mede
//! quadros com o PresentMon oficial da Intel (MIT) via ETW, fora
//! do processo do jogo: sem injeção, sem hook, sem limitador de
//! FPS. Sensores e overlay são desejos independentes no mesmo
//! sidecar: ligar um sem o outro sobe o componente uma vez só.
//!
//! Este módulo tem a lógica pura (validação do quadro JSON,
//! seleção da temperatura da CPU, estados) testável em qualquer
//! sistema, e a parte Windows (extração com hash conferido, pipe
//! local com token + ACL, UAC, PawnIO) atrás de `cfg(windows)`.

use serde::{Deserialize, Serialize};

pub const MAX_QUADRO_BYTES: usize = 512 * 1024;
pub const MAX_HARDWARE: usize = 64;
pub const MAX_SENSORES: usize = 2000;
pub const MAX_TEXTO: usize = 200;
pub const MAX_CONTROLES_FAN: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sensor {
    pub nome: String,
    pub tipo: String,
    pub valor: Option<f64>,
    /// Mínimo/máximo/média da sessão (desde a ativação ou do
    /// último "zerar estatísticas"), calculados aqui no app —
    /// página Sensores estilo HWiNFO (0.6.0). Sem leitura
    /// numérica, tudo None e a página mostra "—".
    pub min: Option<f64>,
    pub max: Option<f64>,
    #[serde(default)]
    pub media: Option<f64>,
    /// O valor atual acabou de virar o novo mínimo/máximo da
    /// sessão (destaque na tabela). Primeira amostra não destaca.
    #[serde(default)]
    pub novo_min: bool,
    #[serde(default)]
    pub novo_max: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareSensores {
    pub nome: String,
    pub tipo: String,
    pub id: String,
    pub sensores: Vec<Sensor>,
}

/// Categoria que não respondeu ao Update dentro do limite e foi
/// pulada (quarentena) nesta sessão pelo sidecar (0.3.2). A
/// ausência é declarada e nomeada na página — nunca vira zero nem
/// valor velho disfarçado de leitura.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwarePulado {
    pub nome: String,
    pub tipo: String,
}

/// Controle de fan exposto pelo motor (sensor "Control" da
/// LibreHardwareMonitorLib), página Fans (0.4.0). `percentual` é o
/// valor atual lido; `escolhido` é o percentual manual que NÓS
/// comandamos nesta sessão (None = automático); `rpm` é casado
/// aqui, na validação, com o sensor Fan do mesmo hardware quando
/// o casamento é seguro — sem casamento, None, nunca inventado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControleFan {
    /// Id estável: identifier do hardware + "|" + identifier do
    /// sensor de controle (é a chave dos salvos em dados.json).
    pub id: String,
    pub nome: String,
    pub hardware: String,
    pub hardware_id: String,
    pub tipo_hardware: String,
    pub percentual: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// "automatico" | "manual" | "indefinido" (ControlMode do motor).
    pub modo: String,
    pub escolhido: Option<f64>,
    pub failsafe: bool,
    #[serde(default)]
    pub rpm: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quadro {
    pub seq: u64,
    pub hardware: Vec<HardwareSensores>,
    #[serde(default)]
    pub puladas: Vec<HardwarePulado>,
    /// Controles de fan expostos neste PC (0.4.0). Vazio é resposta
    /// honesta: nenhum fan controlável exposto (ex.: notebook).
    #[serde(default)]
    pub controles: Vec<ControleFan>,
}

/// Aviso visível das categorias em quarentena, para a página
/// Sensores. None quando nada foi pulado.
pub fn aviso_puladas(puladas: &[HardwarePulado]) -> Option<String> {
    if puladas.is_empty() {
        return None;
    }
    let nomes: Vec<String> = puladas
        .iter()
        .map(|p| format!("{} ({})", p.nome, p.tipo))
        .collect();
    let verbo = if puladas.len() == 1 {
        "não respondeu e foi pulada"
    } else {
        "não responderam e foram puladas"
    };
    Some(format!(
        "⚠ {} {verbo} nesta sessão — o resto dos sensores segue normal.",
        nomes.join(", ")
    ))
}

/// Estatística de sessão de um sensor (0.6.0, colunas
/// Mínimo/Máximo/Média estilo HWiNFO): média simples de todas as
/// amostras desde a ativação ou do último zerar. Só vive na
/// sessão — nada é gravado em disco.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EstatisticaSensor {
    pub min: f64,
    pub max: f64,
    pub soma: f64,
    pub amostras: u64,
}

impl EstatisticaSensor {
    pub fn media(&self) -> f64 {
        self.soma / self.amostras.max(1) as f64
    }
}

/// Acumulador das estatísticas de todos os sensores do quadro.
/// A chave é hardware + tipo + nome + ocorrência (dois sensores
/// com o mesmo nome/tipo na mesma peça não se misturam).
#[derive(Debug, Clone, Default)]
pub struct EstatisticasSensores {
    mapa: std::collections::HashMap<String, EstatisticaSensor>,
}

impl EstatisticasSensores {
    pub fn nova() -> Self {
        EstatisticasSensores::default()
    }

    /// Zera tudo (botão do relógio na página Sensores): a próxima
    /// amostra de cada sensor recomeça a estatística.
    pub fn zerar(&mut self) {
        self.mapa.clear();
    }

    pub fn quantos(&self) -> usize {
        self.mapa.len()
    }

    /// Registra o quadro inteiro e preenche min/max/media/
    /// novo_min/novo_max de cada sensor no lugar. Sensor sem
    /// leitura numérica não acumula e fica com tudo None.
    pub fn registrar_quadro(&mut self, quadro: &mut Quadro) {
        for hardware in &mut quadro.hardware {
            let mut ocorrencias: std::collections::HashMap<String, usize> =
                std::collections::HashMap::new();
            for sensor in &mut hardware.sensores {
                let base = format!(
                    "{}|{}|{}|{}",
                    hardware.id, hardware.nome, sensor.tipo, sensor.nome
                );
                let ocorrencia = {
                    let contador = ocorrencias.entry(base.clone()).or_insert(0);
                    let atual = *contador;
                    *contador += 1;
                    atual
                };
                let Some(valor) = sensor.valor.filter(|v| v.is_finite()) else {
                    sensor.min = None;
                    sensor.max = None;
                    sensor.media = None;
                    sensor.novo_min = false;
                    sensor.novo_max = false;
                    continue;
                };
                let chave = format!("{base}|{ocorrencia}");
                let estatistica =
                    self.mapa.entry(chave).or_insert(EstatisticaSensor {
                        min: valor,
                        max: valor,
                        soma: 0.0,
                        amostras: 0,
                    });
                let primeira = estatistica.amostras == 0;
                sensor.novo_min = !primeira && valor < estatistica.min;
                sensor.novo_max = !primeira && valor > estatistica.max;
                estatistica.min = estatistica.min.min(valor);
                estatistica.max = estatistica.max.max(valor);
                estatistica.soma += valor;
                estatistica.amostras += 1;
                sensor.min = Some(estatistica.min);
                sensor.max = Some(estatistica.max);
                sensor.media = Some(estatistica.media());
            }
        }
    }
}

/// Tipos de sensor aceitos na árvore de leitura (os da
/// LibreHardwareMonitorLib, menos "Control": controle não é
/// leitura e vai para a lista `controles` do quadro, página Fans).
pub const TIPOS_SENSOR: &[&str] = &[
    "Voltage",
    "Current",
    "Power",
    "Clock",
    "Temperature",
    "Load",
    "Frequency",
    "Fan",
    "Flow",
    "Level",
    "Factor",
    "Data",
    "SmallData",
    "Throughput",
    "TimeSpan",
    "Energy",
    "Noise",
    "Conductivity",
    "Humidity",
];

/// Faixa sã por tipo; fora dela o valor vira "sem leitura" (None),
/// nunca é exibido como se fosse verdade.
pub fn faixa_valida(tipo: &str, valor: f64) -> bool {
    if !valor.is_finite() {
        return false;
    }
    match tipo {
        "Temperature" => (-50.0..=200.0).contains(&valor),
        "Fan" => (0.0..=30_000.0).contains(&valor),
        "Voltage" => (0.0..=30.0).contains(&valor),
        "Current" => (0.0..=500.0).contains(&valor),
        "Power" => (0.0..=2_000.0).contains(&valor),
        "Clock" => (0.0..=12_000.0).contains(&valor),
        "Load" | "Level" | "Humidity" => (0.0..=100.0).contains(&valor),
        "Frequency" => (0.0..=1_000.0).contains(&valor),
        "Flow" => (0.0..=1_000.0).contains(&valor),
        "Factor" => (0.0..=1_000.0).contains(&valor),
        "Data" | "SmallData" => (0.0..=1_000_000.0).contains(&valor),
        "Throughput" => (0.0..=1e12).contains(&valor),
        "TimeSpan" => (0.0..=1e9).contains(&valor),
        "Energy" => (0.0..=1e9).contains(&valor),
        "Noise" => (0.0..=200.0).contains(&valor),
        "Conductivity" => (0.0..=10_000.0).contains(&valor),
        _ => false,
    }
}

fn texto_valido(texto: &str) -> Option<String> {
    let limpo: String = texto.chars().filter(|c| !c.is_control()).collect();
    let limpo = limpo.trim().to_string();
    if limpo.is_empty() || limpo.chars().count() > MAX_TEXTO {
        None
    } else {
        Some(limpo)
    }
}

fn valor_valido(tipo: &str, valor: Option<f64>) -> Option<f64> {
    valor.filter(|v| faixa_valida(tipo, *v))
}

/// Valida e limpa um quadro vindo do sidecar. Qualquer coisa fora
/// do formato (tamanho, campos, tipos, faixas) é descartada ou
/// vira erro — o app nunca confia cegamente no pipe.
pub fn validar_quadro(texto: &str) -> Result<Quadro, String> {
    if texto.len() > MAX_QUADRO_BYTES {
        return Err(format!(
            "quadro de sensores grande demais ({} bytes)",
            texto.len()
        ));
    }
    let bruto: serde_json::Value =
        serde_json::from_str(texto).map_err(|e| format!("JSON de sensores inválido: {e}"))?;
    if bruto["tipo"].as_str() != Some("sensores") {
        return Err("mensagem do sidecar não é um quadro de sensores".into());
    }
    let seq = bruto["seq"].as_u64().unwrap_or(0);
    let hardware_bruto = bruto["hardware"]
        .as_array()
        .ok_or("quadro sem lista de hardware")?;
    if hardware_bruto.len() > MAX_HARDWARE {
        return Err("quadro com hardware demais".into());
    }
    let mut total_sensores = 0usize;
    let mut hardware = Vec::new();
    for item in hardware_bruto {
        let (Some(nome), Some(tipo)) = (
            item["nome"].as_str().and_then(texto_valido),
            item["tipo"].as_str().and_then(texto_valido),
        ) else {
            continue;
        };
        let id = item["id"]
            .as_str()
            .and_then(texto_valido)
            .unwrap_or_default();
        let mut sensores = Vec::new();
        if let Some(lista) = item["sensores"].as_array() {
            for sensor in lista {
                total_sensores += 1;
                if total_sensores > MAX_SENSORES {
                    return Err("quadro com sensores demais".into());
                }
                let (Some(nome_s), Some(tipo_s)) = (
                    sensor["nome"].as_str().and_then(texto_valido),
                    sensor["tipo"].as_str().and_then(texto_valido),
                ) else {
                    continue;
                };
                if !TIPOS_SENSOR.contains(&tipo_s.as_str()) {
                    continue; // "Control" vai em `controles`, não na árvore
                }
                sensores.push(Sensor {
                    nome: nome_s,
                    valor: valor_valido(&tipo_s, sensor["valor"].as_f64()),
                    // Mín/máx do motor são ignorados: as
                    // estatísticas da página são as da sessão,
                    // calculadas em EstatisticasSensores (0.6.0),
                    // para o "zerar" valer de verdade.
                    min: None,
                    max: None,
                    media: None,
                    novo_min: false,
                    novo_max: false,
                    tipo: tipo_s,
                });
            }
        }
        if !sensores.is_empty() {
            hardware.push(HardwareSensores {
                nome,
                tipo,
                id,
                sensores,
            });
        }
    }
    // Categorias em quarentena nomeadas pelo sidecar: validadas e
    // limitadas como o resto; item inválido é descartado, excesso
    // é cortado (o aviso continua honesto sobre as primeiras).
    let mut puladas: Vec<HardwarePulado> = Vec::new();
    if let Some(lista) = bruto["puladas"].as_array() {
        for item in lista {
            if puladas.len() >= MAX_HARDWARE {
                break;
            }
            let (Some(nome), Some(tipo)) = (
                item["nome"].as_str().and_then(texto_valido),
                item["tipo"].as_str().and_then(texto_valido),
            ) else {
                continue;
            };
            let pulada = HardwarePulado { nome, tipo };
            if !puladas.contains(&pulada) {
                puladas.push(pulada);
            }
        }
    }
    // Controles de fan (0.4.0): validados/limitados como o resto,
    // deduplicados pelo id; percentual fora de 0-100 vira None.
    let pct_valido = |v: Option<f64>| {
        v.filter(|x| x.is_finite() && (0.0..=100.0).contains(x))
    };
    let mut controles: Vec<ControleFan> = Vec::new();
    if let Some(lista) = bruto["controles"].as_array() {
        for item in lista {
            if controles.len() >= MAX_CONTROLES_FAN {
                break;
            }
            let (Some(id), Some(nome), Some(hardware_nome)) = (
                item["id"].as_str().and_then(texto_valido),
                item["nome"].as_str().and_then(texto_valido),
                item["hardware"].as_str().and_then(texto_valido),
            ) else {
                continue;
            };
            if controles.iter().any(|c: &ControleFan| c.id == id) {
                continue;
            }
            let modo = match item["modo"].as_str() {
                Some("automatico") => "automatico",
                Some("manual") => "manual",
                _ => "indefinido",
            }
            .to_string();
            controles.push(ControleFan {
                id,
                nome,
                hardware: hardware_nome,
                hardware_id: item["hardware_id"]
                    .as_str()
                    .and_then(texto_valido)
                    .unwrap_or_default(),
                tipo_hardware: item["tipo_hardware"]
                    .as_str()
                    .and_then(texto_valido)
                    .unwrap_or_default(),
                percentual: pct_valido(item["percentual"].as_f64()),
                min: pct_valido(item["min"].as_f64()),
                max: pct_valido(item["max"].as_f64()),
                modo,
                escolhido: pct_valido(item["escolhido"].as_f64()),
                failsafe: item["failsafe"].as_bool().unwrap_or(false),
                rpm: None,
            });
        }
    }
    let mut quadro = Quadro {
        seq,
        hardware,
        puladas,
        controles,
    };
    // RPM casado com o sensor Fan do mesmo hardware (só quando o
    // casamento é seguro; ver casar_rpm).
    let rpms: Vec<Option<f64>> = quadro
        .controles
        .iter()
        .map(|controle| casar_rpm(controle, &quadro))
        .collect();
    for (controle, rpm) in quadro.controles.iter_mut().zip(rpms) {
        controle.rpm = rpm;
    }
    Ok(quadro)
}

/// Confere a mensagem inicial do sidecar contra o token da sessão.
pub fn validar_ola(texto: &str, token_esperado: &str) -> Result<u32, String> {
    if texto.len() > 4096 {
        return Err("mensagem inicial grande demais".into());
    }
    let bruto: serde_json::Value =
        serde_json::from_str(texto).map_err(|e| format!("mensagem inicial inválida: {e}"))?;
    if bruto["tipo"].as_str() != Some("ola") {
        return Err("sidecar não se apresentou".into());
    }
    // Comparação em tempo constante o bastante para um token local.
    let recebido = bruto["token"].as_str().unwrap_or("");
    let mut diferenca = recebido.len() ^ token_esperado.len();
    for (a, b) in recebido.bytes().zip(token_esperado.bytes()) {
        diferenca |= (a ^ b) as usize;
    }
    if diferenca != 0 {
        return Err("token do sidecar não confere; recusando a conexão".into());
    }
    Ok(bruto["pid"].as_u64().unwrap_or(0) as u32)
}

fn sensores_cpu<'a>(quadro: &'a Quadro, tipo: &'a str) -> Vec<&'a Sensor> {
    quadro
        .hardware
        .iter()
        .filter(|h| h.tipo == "Cpu")
        .flat_map(|h| h.sensores.iter())
        .filter(|s| s.tipo == tipo && s.valor.is_some())
        .collect()
}

/// Temperatura representativa da CPU: prefere Package/Tctl/Tdie/
/// Core Max; sem isso, a maior temperatura de núcleo válida.
/// Sem leitura = None, nunca zero inventado.
pub fn selecionar_temp_cpu(quadro: &Quadro) -> Option<f64> {
    let temps = sensores_cpu(quadro, "Temperature");
    const PREFERIDOS: &[&str] = &[
        "CPU Package",
        "Package",
        "Tctl/Tdie",
        "Tctl",
        "Tdie",
        "Core Max",
        "CPU Core",
        "Core Average",
    ];
    for preferido in PREFERIDOS {
        if let Some(sensor) = temps
            .iter()
            .find(|s| s.nome.eq_ignore_ascii_case(preferido))
        {
            return sensor.valor;
        }
    }
    temps
        .iter()
        .filter_map(|s| s.valor)
        .fold(None, |maior: Option<f64>, v| {
            Some(maior.map(|m| m.max(v)).unwrap_or(v))
        })
}

/// Potência do pacote da CPU, quando o sensor existe.
pub fn selecionar_potencia_cpu(quadro: &Quadro) -> Option<f64> {
    let potencias = sensores_cpu(quadro, "Power");
    for preferido in ["CPU Package", "Package", "CPU Cores", "CPU"] {
        if let Some(sensor) = potencias
            .iter()
            .find(|s| s.nome.eq_ignore_ascii_case(preferido))
        {
            return sensor.valor;
        }
    }
    potencias.first().and_then(|s| s.valor)
}

/// Maior clock de núcleo da CPU (MHz), quando há leitura.
pub fn selecionar_clock_cpu(quadro: &Quadro) -> Option<f64> {
    sensores_cpu(quadro, "Clock")
        .iter()
        .filter_map(|s| s.valor)
        .fold(None, |maior: Option<f64>, v| {
            Some(maior.map(|m| m.max(v)).unwrap_or(v))
        })
}

/// Valida um lote de quadros do PresentMon vindo do sidecar:
/// {"tipo":"quadros","quadros":[[app,pid,frame_ms,exibido_ms|null,modo],...]}
/// Tudo limitado e limpo; item inválido é descartado, lote
/// gigante é recusado inteiro.
pub fn validar_lote_quadros(
    texto: &str,
) -> Option<Vec<crate::overlay::QuadroPresente>> {
    if texto.len() > MAX_QUADRO_BYTES {
        return None;
    }
    let bruto: serde_json::Value = serde_json::from_str(texto).ok()?;
    if bruto["tipo"].as_str() != Some("quadros") {
        return None;
    }
    let lista = bruto["quadros"].as_array()?;
    if lista.len() > crate::overlay::MAX_QUADROS_LOTE {
        return None;
    }
    let mut quadros = Vec::new();
    for item in lista {
        let Some(campos) = item.as_array() else { continue };
        if campos.len() < 4 {
            continue;
        }
        let (Some(aplicativo), Some(pid), Some(frame_ms)) = (
            campos[0].as_str().and_then(|t| texto_valido(t)),
            campos[1].as_u64(),
            campos[2].as_f64(),
        ) else {
            continue;
        };
        if pid == 0 || pid > u32::MAX as u64
            || !crate::overlay::frame_ms_valido(frame_ms)
            || aplicativo.chars().count() > 120
        {
            continue;
        }
        quadros.push(crate::overlay::QuadroPresente {
            aplicativo,
            pid: pid as u32,
            tempo_s: 0.0,
            frame_ms,
            exibido_ms: campos[3]
                .as_f64()
                .filter(|v| crate::overlay::frame_ms_valido(*v)),
            modo: campos
                .get(4)
                .and_then(|v| v.as_str())
                .and_then(texto_valido)
                .unwrap_or_default(),
        });
    }
    Some(quadros)
}

/// Resumo de candidatos do sidecar (1x/s): quem está apresentando
/// quadros, sem repassar todos os quadros de todos os processos.
/// {"tipo":"candidatos","lista":[[app,pid,quadros_no_segundo],...]}
pub fn validar_candidatos(texto: &str) -> Option<Vec<(String, u32, u64)>> {
    if texto.len() > 64 * 1024 {
        return None;
    }
    let bruto: serde_json::Value = serde_json::from_str(texto).ok()?;
    if bruto["tipo"].as_str() != Some("candidatos") {
        return None;
    }
    let lista = bruto["lista"].as_array()?;
    let mut candidatos = Vec::new();
    for item in lista.iter().take(32) {
        let Some(campos) = item.as_array() else { continue };
        if campos.len() < 3 {
            continue;
        }
        let (Some(aplicativo), Some(pid), Some(quadros)) = (
            campos[0].as_str().and_then(|t| texto_valido(t)),
            campos[1].as_u64(),
            campos[2].as_u64(),
        ) else {
            continue;
        };
        if pid == 0 || pid > u32::MAX as u64 || quadros > 100_000 {
            continue;
        }
        candidatos.push((aplicativo, pid as u32, quadros));
    }
    Some(candidatos)
}

/// Teto de lotes de quadros processados por ciclo de leitura.
/// Sob inundação, lote velho de overlay é descartado (contado e
/// logado) em vez de atrasar o quadro de sensores — foi a
/// inundação do pipe único que derrubou a 0.3.0 no PC do Leandro.
pub const MAX_LOTES_QUADROS_CICLO: usize = 4;

/// Separa as linhas do pipe em prioridade alta (sensores, estado,
/// candidatos, overlay) e lotes de quadros, descartando os lotes
/// mais velhos além do teto do ciclo. Devolve
/// (altas, lotes_a_processar, lotes_descartados).
pub fn priorizar_linhas(
    linhas: Vec<String>,
) -> (Vec<String>, Vec<String>, usize) {
    let mut altas = Vec::new();
    let mut lotes = Vec::new();
    for linha in linhas {
        if linha.contains("\"tipo\":\"quadros\"") {
            lotes.push(linha);
        } else {
            altas.push(linha);
        }
    }
    let descartados = lotes.len().saturating_sub(MAX_LOTES_QUADROS_CICLO);
    if descartados > 0 {
        lotes.drain(..descartados);
    }
    (altas, lotes, descartados)
}

/// Silêncio total do componente (nenhum sinal de nenhum canal)
/// acima disto = sessão morta. Canal parado sozinho reinicia só
/// ele; só o silêncio geral (ou pipe quebrado/processo morto)
/// derruba os dois.
pub const SILENCIO_GERAL_MS: u64 = 30_000;
/// Tentativas de reinício por canal antes de marcar erro final
/// naquele canal (o outro continua).
pub const MAX_REINICIOS_CANAL: u8 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AcoesFalha {
    pub reiniciar_sensores: bool,
    pub erro_final_sensores: bool,
    pub reiniciar_overlay: bool,
    pub erro_final_overlay: bool,
    pub matar_sessao: bool,
}

/// Decisão pura de falhas independentes (0.3.1): sensores e
/// overlay são desejos independentes de verdade — um parado
/// reinicia só ele (até o teto) e depois vira erro só dele; o
/// outro continua. Sessão inteira só morre com processo morto ou
/// silêncio geral.
#[allow(clippy::too_many_arguments)]
pub fn decidir_falhas(
    quer_sensores: bool,
    sensores_expirado: bool,
    tentativas_sensores: u8,
    quer_overlay: bool,
    silencio_overlay_ms: u64,
    tentativas_overlay: u8,
    silencio_geral_ms: u64,
    processo_morto: bool,
) -> AcoesFalha {
    let mut acoes = AcoesFalha::default();
    if processo_morto || silencio_geral_ms > SILENCIO_GERAL_MS {
        acoes.matar_sessao = true;
        return acoes;
    }
    if quer_sensores && sensores_expirado {
        if tentativas_sensores < MAX_REINICIOS_CANAL {
            acoes.reiniciar_sensores = true;
        } else {
            acoes.erro_final_sensores = true;
        }
    }
    if quer_overlay && silencio_overlay_ms > HEARTBEAT_MS {
        if tentativas_overlay < MAX_REINICIOS_CANAL {
            acoes.reiniciar_overlay = true;
        } else {
            acoes.erro_final_overlay = true;
        }
    }
    acoes
}

/// Estado do overlay que a página e a janela nativa leem.
#[derive(Debug, Clone, Serialize)]
pub struct OverlayVisivel {
    pub estado: crate::overlay::EstadoOverlay,
    pub mensagem: String,
    pub jogo: Option<String>,
    pub pid: Option<u32>,
    pub fps: Option<f64>,
    pub frametime_ms: Option<f64>,
    pub low_1_fps: Option<f64>,
    pub low_01_fps: Option<f64>,
    pub grafico: Vec<f64>,
    pub captura_ativa: bool,
    pub captura_quadros: usize,
    pub captura_resultado: Option<crate::overlay::ResultadoCaptura>,
}

impl Default for OverlayVisivel {
    fn default() -> Self {
        OverlayVisivel {
            estado: crate::overlay::EstadoOverlay::Desligado,
            mensagem: "Overlay desligado.".into(),
            jogo: None,
            pid: None,
            fps: None,
            frametime_ms: None,
            low_1_fps: None,
            low_01_fps: None,
            grafico: Vec::new(),
            captura_ativa: false,
            captura_quadros: 0,
            captura_resultado: None,
        }
    }
}

/// Mínimo/máximo da sessão para um valor ao vivo.
#[derive(Debug, Clone, Copy, Default)]
pub struct MinMax {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl MinMax {
    pub fn registrar(&mut self, valor: Option<f64>) {
        if let Some(v) = valor.filter(|v| v.is_finite()) {
            self.min = Some(self.min.map(|m| m.min(v)).unwrap_or(v));
            self.max = Some(self.max.map(|m| m.max(v)).unwrap_or(v));
        }
    }
}

/// Estado visível do componente de sensores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EstadoSensores {
    Desligado,
    AguardandoUac,
    InstalandoPawnIo,
    Ativando,
    Ativo,
    Erro,
}

impl EstadoSensores {
    pub fn texto(&self) -> &'static str {
        match self {
            EstadoSensores::Desligado => "desligado",
            EstadoSensores::AguardandoUac => "aguardando aprovação no Windows (UAC)",
            EstadoSensores::InstalandoPawnIo => "instalando o driver PawnIO oficial",
            EstadoSensores::Ativando => "ativando os sensores",
            EstadoSensores::Ativo => "ativo",
            EstadoSensores::Erro => "erro",
        }
    }
    /// Transições permitidas; o resto é ignorado (não quebra a UI).
    pub fn pode_ir_para(&self, novo: &EstadoSensores) -> bool {
        use EstadoSensores::*;
        matches!(
            (self, novo),
            (Desligado, AguardandoUac)
                | (Desligado, Ativando)
                | (Desligado, InstalandoPawnIo)
                | (Erro, AguardandoUac)
                | (Erro, Ativando)
                | (Erro, InstalandoPawnIo)
                | (Erro, Desligado)
                | (AguardandoUac, Ativando)
                | (AguardandoUac, Erro)
                | (AguardandoUac, Desligado)
                | (InstalandoPawnIo, Desligado)
                | (InstalandoPawnIo, Erro)
                | (Ativando, AguardandoUac)
                | (Ativando, Ativo)
                | (Ativando, Erro)
                | (Ativando, Desligado)
                | (Ativo, Desligado)
                | (Ativo, Erro)
        )
    }
}

/// Prazo total para o primeiro quadro de sensores chegar. Abrir o
/// LibreHardwareMonitorLib na primeira vez (JIT, Defender varrendo
/// as DLLs recém-extraídas, discos acordando) pode levar bem mais
/// que alguns segundos; matar o sidecar nessa hora foi o bug da
/// 0.2.0 no PC do Leandro.
pub const PRAZO_INICIALIZACAO_MS: u64 = 90_000;
/// Depois do primeiro quadro, silêncio maior que isto = caiu.
pub const HEARTBEAT_MS: u64 = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotivoExpiracao {
    /// Primeiro quadro não chegou dentro do prazo de abertura.
    Inicializacao,
    /// Já lia, mas ficou tempo demais sem nenhum sinal.
    Heartbeat,
}

/// Relógio da sessão de sensores, em milissegundos monotônicos
/// quaisquer (lógica pura, testável sem Windows nem relógio real).
///
/// Antes do primeiro quadro vale o prazo de inicialização contado
/// da conexão — mensagens "estado" são sinal de vida e atualizam o
/// progresso, mas não estendem o teto total (senão um Open()
/// travado com a thread de status viva nunca expiraria). Depois do
/// primeiro quadro, qualquer sinal (quadro ou estado) renova o
/// heartbeat.
#[derive(Debug, Clone, Copy)]
pub struct PrazosSensores {
    inicio_ms: u64,
    ultimo_sinal_ms: u64,
    primeiro_quadro: bool,
}

impl PrazosSensores {
    pub fn novo(agora_ms: u64) -> PrazosSensores {
        PrazosSensores {
            inicio_ms: agora_ms,
            ultimo_sinal_ms: agora_ms,
            primeiro_quadro: false,
        }
    }
    pub fn registrar_estado(&mut self, agora_ms: u64) {
        self.ultimo_sinal_ms = agora_ms;
    }
    pub fn registrar_quadro(&mut self, agora_ms: u64) {
        self.ultimo_sinal_ms = agora_ms;
        self.primeiro_quadro = true;
    }
    pub fn primeiro_quadro_recebido(&self) -> bool {
        self.primeiro_quadro
    }
    pub fn decorrido_ms(&self, agora_ms: u64) -> u64 {
        agora_ms.saturating_sub(self.inicio_ms)
    }
    pub fn expirado(&self, agora_ms: u64) -> Option<MotivoExpiracao> {
        if !self.primeiro_quadro {
            if self.decorrido_ms(agora_ms) > PRAZO_INICIALIZACAO_MS {
                return Some(MotivoExpiracao::Inicializacao);
            }
            return None;
        }
        if agora_ms.saturating_sub(self.ultimo_sinal_ms) > HEARTBEAT_MS {
            return Some(MotivoExpiracao::Heartbeat);
        }
        None
    }
}

/// Texto de progresso de uma mensagem {"tipo":"estado",...} do
/// sidecar, limpo e limitado. None se não for mensagem de estado.
pub fn texto_estado(texto: &str) -> Option<String> {
    if texto.len() > 4096 {
        return None;
    }
    let bruto: serde_json::Value = serde_json::from_str(texto).ok()?;
    if bruto["tipo"].as_str() != Some("estado") {
        return None;
    }
    bruto["texto"].as_str().and_then(texto_valido)
}

/// Últimas linhas [sensores]/[overlay] do log, limpas e limitadas, para a
/// mensagem de erro mostrar evidência em vez de texto genérico.
pub fn trecho_log_sensores(log: &str, max_linhas: usize) -> String {
    let mut linhas: Vec<String> = log
        .lines()
        .filter(|linha| {
            linha.contains("[sensores]") || linha.contains("[overlay]")
        })
        .map(|linha| {
            let limpa: String = linha.chars().filter(|c| !c.is_control()).collect();
            let limpa = limpa.trim();
            if limpa.chars().count() > 240 {
                let cortada: String = limpa.chars().take(237).collect();
                format!("{cortada}…")
            } else {
                limpa.to_string()
            }
        })
        .filter(|linha| !linha.is_empty())
        .collect();
    if linhas.len() > max_linhas {
        linhas.drain(..linhas.len() - max_linhas);
    }
    let mut trecho = linhas.join("\n");
    if trecho.chars().count() > 1500 {
        trecho = trecho.chars().rev().take(1500).collect::<String>()
            .chars().rev().collect();
    }
    trecho
}

/// Mensagem de erro com a etapa onde parou e o trecho do log.
pub fn mensagem_erro_diagnostico(base: &str, etapa: &str, trecho_log: &str) -> String {
    let mut mensagem = format!("{base} Etapa em que parou: {etapa}.");
    if !trecho_log.trim().is_empty() {
        mensagem.push_str("\nÚltimas linhas do log:\n");
        mensagem.push_str(trecho_log.trim());
    }
    mensagem.push_str(
        "\nO modo normal continua funcionando. Se acontecer de novo, \
         me manda um print desta página ou o arquivo log.txt.",
    );
    mensagem
}

/// Divide o buffer do pipe em linhas completas (terminadas em
/// \n), deixando o resto parcial no buffer para o próximo pedaço.
/// Linha vazia é descartada; \r final (CRLF) é aparado.
pub fn dividir_linhas_completas(buffer: &mut Vec<u8>) -> Vec<String> {
    let Some(ultimo_nl) = buffer.iter().rposition(|b| *b == b'\n') else {
        return Vec::new();
    };
    let completas: Vec<u8> = buffer.drain(..=ultimo_nl).collect();
    completas
        .split(|b| *b == b'\n')
        .map(|l| String::from_utf8_lossy(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}


// =====================================================================
// Controle de fans (0.4.0) — lógica pura
// =====================================================================

/// Piso de segurança do slider: abaixo disto só com o Leandro
/// marcando explicitamente "permitir abaixo de 20%" na página
/// Fans. Fan parado/devagar demais é risco térmico, não estética.
pub const PISO_SEGURANCA_FAN_PCT: f64 = 20.0;
/// Failsafe térmico: acima disto, fan manual abaixo de 100% sobe
/// para 100%; volta ao percentual escolhido abaixo do retorno.
pub const FAILSAFE_FAN_LIGA_C: f64 = 95.0;
pub const FAILSAFE_FAN_DESLIGA_C: f64 = 90.0;

/// Valida o percentual pedido para um fan. Fora de 0-100, não
/// finito ou abaixo do piso sem a marca explícita = erro visível,
/// nunca ajuste silencioso. Devolve o percentual inteiro.
pub fn validar_percentual_fan(
    percentual: f64,
    permitir_abaixo_do_piso: bool,
) -> Result<f64, String> {
    if !percentual.is_finite() || !(0.0..=100.0).contains(&percentual) {
        return Err(format!(
            "percentual de fan inválido ({percentual}); use de 0 a 100%."
        ));
    }
    let inteiro = percentual.round();
    if inteiro < PISO_SEGURANCA_FAN_PCT && !permitir_abaixo_do_piso {
        return Err(format!(
            "abaixo de {}% só com a marca \"permitir abaixo de {}%\" \
             na página Fans — fan devagar demais pode esquentar a peça.",
            PISO_SEGURANCA_FAN_PCT as u32, PISO_SEGURANCA_FAN_PCT as u32
        ));
    }
    Ok(inteiro)
}

fn id_fan_valido(id: &str) -> Result<String, String> {
    texto_valido(id)
        .ok_or_else(|| "controle de fan sem identificação válida.".to_string())
}

/// Linha de comando para o pipe de comandos do sidecar:
/// {"cmd":"fan","id":"...","percentual":N}. O sidecar confere o
/// id contra a lista viva de controles antes de escrever no
/// hardware; aqui validamos formato, faixa e piso.
pub fn montar_comando_fan(
    id: &str,
    percentual: f64,
    permitir_abaixo_do_piso: bool,
) -> Result<String, String> {
    let id = id_fan_valido(id)?;
    let percentual = validar_percentual_fan(percentual, permitir_abaixo_do_piso)?;
    Ok(format!(
        "{}\n",
        serde_json::json!({
            "cmd": "fan",
            "id": id,
            "percentual": percentual as u32,
        })
    ))
}

/// {"cmd":"fan-auto","id":"..."} — devolve um fan ao automático.
pub fn montar_comando_fan_auto(id: &str) -> Result<String, String> {
    let id = id_fan_valido(id)?;
    Ok(format!(
        "{}\n",
        serde_json::json!({ "cmd": "fan-auto", "id": id })
    ))
}

/// {"cmd":"fan-auto-todos"} — restaura todos os fans comandados.
/// Vai antes de parar/desativar/reiniciar os sensores, sempre.
pub const COMANDO_FAN_AUTO_TODOS: &str = "{\"cmd\":\"fan-auto-todos\"}\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcaoFailsafeFan {
    Nada,
    /// Temperatura crítica: subir para 100% agora.
    SubirPara100,
    /// Esfriou: voltar ao percentual escolhido pelo Leandro.
    VoltarAoEscolhido,
}

/// Decisão pura do failsafe térmico (o sidecar executa a mesma
/// regra a cada ciclo, mesmo com a janela ocupada). Sem leitura
/// de temperatura ou sem percentual manual, não inventa nada;
/// manual já em 100% não precisa de failsafe.
pub fn decidir_failsafe_fan(
    temperatura_c: Option<f64>,
    escolhido_pct: Option<f64>,
    failsafe_ativo: bool,
) -> AcaoFailsafeFan {
    let (Some(temp), Some(escolhido)) = (temperatura_c, escolhido_pct)
    else {
        return AcaoFailsafeFan::Nada;
    };
    if !temp.is_finite() || escolhido >= 100.0 {
        return AcaoFailsafeFan::Nada;
    }
    if !failsafe_ativo && temp > FAILSAFE_FAN_LIGA_C {
        AcaoFailsafeFan::SubirPara100
    } else if failsafe_ativo && temp < FAILSAFE_FAN_DESLIGA_C {
        AcaoFailsafeFan::VoltarAoEscolhido
    } else {
        AcaoFailsafeFan::Nada
    }
}

/// Mensagem de resultado de fan vinda do sidecar:
/// {"tipo":"fan","estado":"ok"|"erro","texto":"..."}. Devolve
/// (deu_certo, texto limpo) para a página Fans mostrar.
pub fn mensagem_fan(texto: &str) -> Option<(bool, String)> {
    if texto.len() > 4096 {
        return None;
    }
    let bruto: serde_json::Value = serde_json::from_str(texto).ok()?;
    if bruto["tipo"].as_str() != Some("fan") {
        return None;
    }
    let ok = bruto["estado"].as_str() == Some("ok");
    let mensagem = bruto["texto"].as_str().and_then(texto_valido)?;
    Some((ok, mensagem))
}

/// Normaliza nome de fan/controle para casamento: minúsculas, sem
/// as palavras "fan"/"control"/"controle" e sem pontuação/espaço.
/// "Fan Control #2" e "Fan #2" viram os dois "#2" -> "2".
fn normalizar_nome_fan(nome: &str) -> String {
    nome.to_lowercase()
        .replace("control", " ")
        .replace("controle", " ")
        .replace("fan", " ")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Casa o controle com o RPM do sensor Fan correspondente, só
/// quando é seguro: mesmo hardware (pelo id, ou pelo nome se o id
/// faltar) e (nome normalizado igual/contido, ou único fan e
/// único controle naquele hardware). Sem casamento seguro, None —
/// a página mostra só o controle, sem RPM inventado.
pub fn casar_rpm(controle: &ControleFan, quadro: &Quadro) -> Option<f64> {
    let hardware = quadro.hardware.iter().find(|h| {
        (!controle.hardware_id.is_empty() && h.id == controle.hardware_id)
            || h.nome == controle.hardware
    })?;
    let fans: Vec<&Sensor> = hardware
        .sensores
        .iter()
        .filter(|s| s.tipo == "Fan" && s.valor.is_some())
        .collect();
    if fans.is_empty() {
        return None;
    }
    let alvo = normalizar_nome_fan(&controle.nome);
    if !alvo.is_empty() {
        let casados: Vec<&&Sensor> = fans
            .iter()
            .filter(|s| {
                let nome = normalizar_nome_fan(&s.nome);
                !nome.is_empty()
                    && (nome == alvo
                        || nome.contains(&alvo)
                        || alvo.contains(&nome))
            })
            .collect();
        if casados.len() == 1 {
            return casados[0].valor;
        }
        if casados.len() > 1 {
            return None;
        }
    }
    // Sem nome que case: só vale o óbvio (1 fan, 1 controle).
    let controles_no_hardware = quadro
        .controles
        .iter()
        .filter(|c| {
            (!c.hardware_id.is_empty() && c.hardware_id == hardware.id)
                || c.hardware == hardware.nome
        })
        .count();
    if fans.len() == 1 && controles_no_hardware == 1 {
        return fans[0].valor;
    }
    None
}

// =====================================================================
// Windows: extração, pipe, UAC, PawnIO
// =====================================================================

#[cfg(windows)]
pub use win::{EstadoCompartilhado, Gerenciador};

#[cfg(windows)]
mod win {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::ffi::c_void;
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::sync::mpsc::{
        Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError,
    };
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    type Handle = *mut c_void;
    const INVALID_HANDLE: Handle = -1isize as Handle;

    pub const PAWNIO_INSTALADOR: &[u8] = include_bytes!("../terceiros/PawnIO_setup.exe");
    pub const PAWNIO_SHA256: &str =
        "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";
    /// PresentMon oficial da Intel (MIT), binário de console
    /// 2.6.1 sem modificação; hash fixado e conferido na extração.
    pub const PRESENTMON: &[u8] =
        include_bytes!("../terceiros/PresentMon-2.6.1-x64.exe");

    #[derive(Debug, Clone, Serialize)]
    pub struct EstadoCompartilhado {
        pub estado: EstadoSensores,
        pub mensagem: String,
        pub pawnio_instalado: bool,
        pub cpu_temp: Option<f64>,
        pub cpu_watts: Option<f64>,
        pub cpu_clock_mhz: Option<f64>,
        pub quadro: Option<Quadro>,
        /// Estatísticas Mín/Máx/Média da sessão (0.6.0); não vai
        /// para a página — os valores já vão dentro do quadro.
        #[serde(skip)]
        pub estatisticas: EstatisticasSensores,
        /// Último resultado de comando de fan (página Fans).
        pub fan_aviso: Option<String>,
        pub fan_aviso_erro: bool,
        pub overlay: OverlayVisivel,
        /// Quadros da captura (não vai para a página; só o resumo).
        #[serde(skip)]
        pub captura: Option<crate::overlay::Captura>,
    }

    impl Default for EstadoCompartilhado {
        fn default() -> Self {
            EstadoCompartilhado {
                estado: EstadoSensores::Desligado,
                mensagem: "Sensores completos desligados. O modo normal \
                           (sem administrador) está funcionando."
                    .into(),
                pawnio_instalado: false,
                cpu_temp: None,
                cpu_watts: None,
                cpu_clock_mhz: None,
                quadro: None,
                estatisticas: EstatisticasSensores::nova(),
                fan_aviso: None,
                fan_aviso_erro: false,
                overlay: OverlayVisivel::default(),
                captura: None,
            }
        }
    }

    enum Comando {
        DefinirSensores(bool),
        DefinirOverlay(bool),
        ConfigOverlay(crate::overlay::ConfigOverlay),
        IniciarCaptura,
        PararCaptura,
        AlternarCaptura,
        InstalarPawnIo,
        Fan {
            id: String,
            percentual: f64,
            permitir_abaixo_do_piso: bool,
        },
        FanAuto {
            id: String,
        },
        FanAutoTodos,
        /// Encerra e confirma quando terminou: fechar a janela
        /// espera a restauração dos fans + "parar" saírem pelo
        /// pipe antes de o processo morrer.
        Encerrar(Sender<()>),
    }

    pub struct Gerenciador {
        tx: Sender<Comando>,
        pub estado: Arc<Mutex<EstadoCompartilhado>>,
    }

    impl Gerenciador {
        pub fn novo() -> Gerenciador {
            let (tx, rx) = std::sync::mpsc::channel::<Comando>();
            let estado = Arc::new(Mutex::new(EstadoCompartilhado {
                pawnio_instalado: pawnio_instalado(),
                ..EstadoCompartilhado::default()
            }));
            let estado_thread = estado.clone();
            let resultado = std::thread::Builder::new()
                .name("sensores".into())
                .stack_size(8 * 1024 * 1024)
                .spawn(move || thread_gerenciador(rx, estado_thread));
            if let Err(erro) = resultado {
                crate::log(&format!("falha ao criar thread de sensores: {erro}"));
            }
            Gerenciador { tx, estado }
        }
        pub fn ativar(&self) {
            let _ = self.tx.send(Comando::DefinirSensores(true));
        }
        pub fn desativar(&self) {
            let _ = self.tx.send(Comando::DefinirSensores(false));
        }
        pub fn definir_overlay(&self, ligado: bool) {
            let _ = self.tx.send(Comando::DefinirOverlay(ligado));
        }
        pub fn config_overlay(&self, config: crate::overlay::ConfigOverlay) {
            let _ = self.tx.send(Comando::ConfigOverlay(config));
        }
        pub fn iniciar_captura(&self) {
            let _ = self.tx.send(Comando::IniciarCaptura);
        }
        pub fn parar_captura(&self) {
            let _ = self.tx.send(Comando::PararCaptura);
        }
        pub fn alternar_captura(&self) {
            let _ = self.tx.send(Comando::AlternarCaptura);
        }
        pub fn instalar_pawnio(&self) {
            let _ = self.tx.send(Comando::InstalarPawnIo);
        }
        pub fn fan(
            &self,
            id: String,
            percentual: f64,
            permitir_abaixo_do_piso: bool,
        ) {
            let _ = self.tx.send(Comando::Fan {
                id,
                percentual,
                permitir_abaixo_do_piso,
            });
        }
        pub fn fan_auto(&self, id: String) {
            let _ = self.tx.send(Comando::FanAuto { id });
        }
        pub fn fan_auto_todos(&self) {
            let _ = self.tx.send(Comando::FanAutoTodos);
        }
        /// Zera Mín/Máx/Média da sessão (botão na página
        /// Sensores). O quadro atual também perde as estatísticas
        /// para a tela não mostrar número velho até o próximo.
        pub fn zerar_estatisticas(&self) {
            if let Ok(mut comp) = self.estado.lock() {
                comp.estatisticas.zerar();
                if let Some(quadro) = comp.quadro.as_mut() {
                    for hardware in &mut quadro.hardware {
                        for sensor in &mut hardware.sensores {
                            sensor.min = None;
                            sensor.max = None;
                            sensor.media = None;
                            sensor.novo_min = false;
                            sensor.novo_max = false;
                        }
                    }
                }
            }
            crate::log("sensores: estatísticas da sessão zeradas pelo usuário");
        }
        pub fn encerrar(&self) {
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            if self.tx.send(Comando::Encerrar(tx)).is_ok() {
                // Teto curto: restaurar fans + parar leva ~600 ms;
                // se algo travar, o watchdog do sidecar (pai morto)
                // restaura do mesmo jeito.
                let _ = rx.recv_timeout(Duration::from_secs(3));
            }
        }
    }

    fn definir(
        estado: &Arc<Mutex<EstadoCompartilhado>>,
        novo: EstadoSensores,
        mensagem: impl Into<String>,
    ) {
        if let Ok(mut comp) = estado.lock() {
            if comp.estado == novo || comp.estado.pode_ir_para(&novo) {
                comp.estado = novo;
            } else {
                crate::log(&format!(
                    "sensores: transição ignorada {:?} -> {:?}",
                    comp.estado, novo
                ));
                comp.estado = novo;
            }
            comp.mensagem = mensagem.into();
            if comp.estado != EstadoSensores::Ativo {
                comp.cpu_temp = None;
                comp.cpu_watts = None;
                comp.cpu_clock_mhz = None;
                if comp.estado == EstadoSensores::Desligado
                    || comp.estado == EstadoSensores::Erro
                {
                    comp.quadro = None;
                    // Sessão acabou: estatística não atravessa
                    // para a próxima ativação.
                    comp.estatisticas.zerar();
                }
            }
        }
    }

    fn definir_overlay(
        estado: &Arc<Mutex<EstadoCompartilhado>>,
        novo: crate::overlay::EstadoOverlay,
        mensagem: impl Into<String>,
    ) {
        if let Ok(mut comp) = estado.lock() {
            comp.overlay.estado = novo;
            comp.overlay.mensagem = mensagem.into();
            if comp.overlay.estado != crate::overlay::EstadoOverlay::Ativo {
                comp.overlay.jogo = None;
                comp.overlay.pid = None;
                comp.overlay.fps = None;
                comp.overlay.frametime_ms = None;
                comp.overlay.low_1_fps = None;
                comp.overlay.low_01_fps = None;
                comp.overlay.grafico.clear();
            }
        }
    }

    fn hash_hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn pasta_sensores() -> PathBuf {
        crate::pasta_dados()
            .join("sensores")
            .join(crate::VERSAO)
    }

    /// Extrai sidecar + DLLs embutidos conferindo o SHA-256 de cada
    /// arquivo antes de gravar e depois de gravar. Divergiu, aborta.
    fn extrair_sensores() -> Result<PathBuf, String> {
        let pasta = pasta_sensores();
        std::fs::create_dir_all(&pasta)
            .map_err(|e| format!("criar pasta de sensores: {e}"))?;
        for (nome, bytes, hash_esperado) in crate::sensores_hashes::ARQUIVOS_SENSORES {
            if hash_hex(bytes) != *hash_esperado {
                return Err(format!(
                    "arquivo embutido {nome} não confere no SHA-256; \
                     sensores não ativados. Baixe o Lastro Rust de novo."
                ));
            }
            let destino = pasta.join(nome);
            let ja_confere = std::fs::read(&destino)
                .map(|gravado| hash_hex(&gravado) == *hash_esperado)
                .unwrap_or(false);
            if ja_confere {
                continue;
            }
            let temporario = pasta.join(format!("{nome}.novo"));
            std::fs::write(&temporario, bytes)
                .map_err(|e| format!("extrair {nome}: {e}"))?;
            let gravado = std::fs::read(&temporario)
                .map_err(|e| format!("conferir {nome}: {e}"))?;
            if hash_hex(&gravado) != *hash_esperado {
                let _ = std::fs::remove_file(&temporario);
                return Err(format!(
                    "a cópia extraída de {nome} não conferiu no SHA-256; \
                     nada foi executado."
                ));
            }
            if destino.exists() {
                let _ = std::fs::remove_file(&destino);
            }
            std::fs::rename(&temporario, &destino)
                .map_err(|e| format!("instalar {nome}: {e}"))?;
        }
        // PresentMon oficial embutido, mesmo ritual de hash.
        if hash_hex(PRESENTMON) != crate::overlay::PRESENTMON_SHA256 {
            return Err(
                "o PresentMon embutido não confere no SHA-256; nada                  foi executado. Baixe o Lastro Rust de novo."
                    .into(),
            );
        }
        let destino = pasta.join(crate::overlay::PRESENTMON_ARQUIVO);
        let ja_confere = std::fs::read(&destino)
            .map(|gravado| {
                hash_hex(&gravado) == crate::overlay::PRESENTMON_SHA256
            })
            .unwrap_or(false);
        if !ja_confere {
            let temporario =
                pasta.join(format!("{}.novo", crate::overlay::PRESENTMON_ARQUIVO));
            std::fs::write(&temporario, PRESENTMON)
                .map_err(|e| format!("extrair PresentMon: {e}"))?;
            let gravado = std::fs::read(&temporario)
                .map_err(|e| format!("conferir PresentMon: {e}"))?;
            if hash_hex(&gravado) != crate::overlay::PRESENTMON_SHA256 {
                let _ = std::fs::remove_file(&temporario);
                return Err(
                    "a cópia extraída do PresentMon não conferiu no                      SHA-256; nada foi executado."
                        .into(),
                );
            }
            if destino.exists() {
                let _ = std::fs::remove_file(&destino);
            }
            std::fs::rename(&temporario, &destino)
                .map_err(|e| format!("instalar PresentMon: {e}"))?;
        }
        Ok(pasta)
    }

    // ---------------- FFI mínima ----------------

    fn largo(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain(std::iter::once(0)).collect()
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateNamedPipeW(
            nome: *const u16,
            modo_abertura: u32,
            modo_pipe: u32,
            max_instancias: u32,
            buffer_saida: u32,
            buffer_entrada: u32,
            timeout_ms: u32,
            seguranca: *mut c_void,
        ) -> Handle;
        fn ConnectNamedPipe(pipe: Handle, overlapped: *mut c_void) -> i32;
        fn DisconnectNamedPipe(pipe: Handle) -> i32;
        fn ReadFile(
            arquivo: Handle,
            buffer: *mut u8,
            tamanho: u32,
            lidos: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn WriteFile(
            arquivo: Handle,
            buffer: *const u8,
            tamanho: u32,
            escritos: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn WaitForSingleObject(handle: Handle, timeout_ms: u32) -> u32;
        fn CreateFileW(
            nome: *const u16,
            acesso: u32,
            compartilhamento: u32,
            seguranca: *mut c_void,
            disposicao: u32,
            flags: u32,
            modelo: Handle,
        ) -> Handle;
        fn GetLastError() -> u32;
        fn GetCurrentProcessId() -> u32;
        fn GetExitCodeProcess(processo: Handle, codigo: *mut u32) -> i32;
        fn OpenProcess(acesso: u32, herdar: i32, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(
            processo: Handle,
            flags: u32,
            buffer: *mut u16,
            tamanho: *mut u32,
        ) -> i32;
        fn LocalFree(memoria: *mut c_void) -> *mut c_void;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl: *const u16,
            revisao: u32,
            descritor: *mut *mut c_void,
            tamanho: *mut u32,
        ) -> i32;
        fn RegOpenKeyExW(
            chave: Handle,
            subchave: *const u16,
            opcoes: u32,
            acesso: u32,
            resultado: *mut Handle,
        ) -> i32;
        fn RegCloseKey(chave: Handle) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> Handle;
        fn GetWindowThreadProcessId(janela: Handle, pid: *mut u32) -> u32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> i32;
    }

    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            algoritmo: *mut c_void,
            buffer: *mut u8,
            tamanho: u32,
            flags: u32,
        ) -> i32;
    }

    #[link(name = "wintrust")]
    extern "system" {
        fn WinVerifyTrust(
            janela: Handle,
            acao: *const Guid,
            dados: *mut WinTrustData,
        ) -> i32;
    }

    #[repr(C)]
    struct Guid {
        dados1: u32,
        dados2: u16,
        dados3: u16,
        dados4: [u8; 8],
    }

    #[repr(C)]
    struct WinTrustFileInfo {
        tamanho: u32,
        caminho: *const u16,
        arquivo: Handle,
        assunto: *mut Guid,
    }

    #[repr(C)]
    struct WinTrustData {
        tamanho: u32,
        callback: *mut c_void,
        dados_sip: *mut c_void,
        ui_escolha: u32,
        revogacao: u32,
        escolha_uniao: u32,
        arquivo: *mut WinTrustFileInfo,
        acao_estado: u32,
        estado: Handle,
        url_referencia: *const u16,
        flags_provedor: u32,
        contexto_ui: u32,
        configuracao_assinatura: *mut c_void,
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

    #[repr(C)]
    struct SecurityAttributes {
        tamanho: u32,
        descritor: *mut c_void,
        herdar: i32,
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
            // Plano B (não deveria acontecer): tempo + pid + contador.
            let semente = format!(
                "{}-{}-{:p}",
                crate::agora_unix(),
                std::process::id(),
                &buffer
            );
            let hash = Sha256::digest(semente.as_bytes());
            buffer.copy_from_slice(&hash[..bytes.min(32)]);
        }
        buffer.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Executa elevado (verbo runas = UAC). Erro 1223 = ele recusou.
    fn executar_elevado(
        arquivo: &PathBuf,
        parametros: &str,
        mostrar: i32,
    ) -> Result<Handle, String> {
        let verbo = largo("runas");
        let arquivo_largo = largo(&arquivo.display().to_string());
        let parametros_largo = largo(parametros);
        let diretorio_largo = largo(
            &arquivo
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        );
        let mut info = ShellExecuteInfoW {
            tamanho: std::mem::size_of::<ShellExecuteInfoW>() as u32,
            mascara: 0x40, // SEE_MASK_NOCLOSEPROCESS
            janela: std::ptr::null_mut(),
            verbo: verbo.as_ptr(),
            arquivo: arquivo_largo.as_ptr(),
            parametros: if parametros.is_empty() {
                std::ptr::null()
            } else {
                parametros_largo.as_ptr()
            },
            diretorio: diretorio_largo.as_ptr(),
            mostrar,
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
                    "Você recusou a permissão de administrador (UAC). \
                     Sem problema: o modo normal continua funcionando."
                        .into(),
                );
            }
            return Err(format!(
                "o Windows não deixou abrir como administrador (código {erro})"
            ));
        }
        Ok(info.processo)
    }

    /// Escrita síncrona no pipe de comandos (handle sem
    /// FILE_FLAG_OVERLAPPED, 0.3.4). Comandos são linhas curtas e
    /// raras e o sidecar lê continuamente; se ele morreu, o
    /// WriteFile falha com código e devolvemos false.
    fn escrever_pipe(pipe: Handle, dados: &[u8]) -> bool {
        let mut restante = dados;
        while !restante.is_empty() {
            let mut escritos: u32 = 0;
            let ok = unsafe {
                WriteFile(
                    pipe,
                    restante.as_ptr(),
                    restante.len() as u32,
                    &mut escritos,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 || escritos == 0 {
                return false;
            }
            restante = &restante[escritos as usize..];
        }
        true
    }

    /// O que a thread leitora do pipe de dados entrega ao
    /// gerenciador.
    enum EventoPipe {
        Dados(Vec<u8>),
        /// EOF ou erro de leitura: falha fatal, com o código.
        Erro(String),
    }

    /// Handle do pipe de dados compartilhado entre gerenciador e
    /// thread leitora. A leitora é dona do fechamento: ao sair,
    /// retira o handle daqui e fecha. O gerenciador, ao encerrar,
    /// só chama DisconnectNamedPipe se o handle ainda estiver
    /// aqui (segurando o cadeado), o que acorda a leitura
    /// bloqueante com erro — sem fechar por baixo dela e sem
    /// tocar em handle já fechado/reutilizado.
    type PipeDados = Arc<Mutex<Option<usize>>>;

    /// Thread leitora do pipe de dados (0.3.4): ReadFile
    /// BLOQUEANTE síncrono, o transporte mais simples que existe.
    ///
    /// Histórico nesta máquina (notebook do Leandro): pipe único
    /// duplex overlapped falhou em três desenhos — PeekNamedPipe
    /// (0.3.2, rajadas a cada 15 s), overlapped por ciclo e
    /// overlapped persistente (0.3.3, nada além do olá chegou,
    /// embora o comando "parar" atravessasse no sentido
    /// contrário). A 0.3.4 abandona o overlapped: dois pipes
    /// separados por direção, handles síncronos. Dados:
    /// sidecar escreve, esta thread lê bloqueada e entrega
    /// pedaços ao gerenciador por canal mpsc limitado
    /// (contrapressão: gerenciador lento segura a leitora, que
    /// segura o pipe; o sidecar descarta lote velho de overlay
    /// na fila baixa dele). Comandos: gerenciador escreve
    /// síncrono no outro pipe, sidecar lê.
    fn thread_leitora(pipe_dados: PipeDados, tx: SyncSender<EventoPipe>) {
        let pipe = {
            let guarda = pipe_dados.lock().unwrap();
            match *guarda {
                Some(handle) => handle as Handle,
                None => return,
            }
        };
        let mut buffer = vec![0u8; 64 * 1024];
        let erro_fatal = loop {
            let mut lidos: u32 = 0;
            let ok = unsafe {
                ReadFile(
                    pipe,
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                    &mut lidos,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                let erro = unsafe { GetLastError() };
                // 109 = ERROR_BROKEN_PIPE: o sidecar fechou o
                // lado dele (EOF).
                break if erro == 109 {
                    "o componente fechou a conexão (EOF no pipe de dados)"
                        .to_string()
                } else {
                    format!(
                        "a conexão com o componente caiu (código {erro})"
                    )
                };
            }
            if lidos == 0 {
                break "o componente fechou a conexão (EOF no pipe de dados)"
                    .to_string();
            }
            let pedaco = buffer[..lidos as usize].to_vec();
            if tx.send(EventoPipe::Dados(pedaco)).is_err() {
                // Gerenciador sumiu (sessão trocada): encerra sem
                // reportar erro a ninguém.
                fechar_pipe_dados(&pipe_dados);
                return;
            }
        };
        fechar_pipe_dados(&pipe_dados);
        let _ = tx.send(EventoPipe::Erro(erro_fatal));
    }

    /// Retira o handle de dados do compartilhado e fecha (só a
    /// leitora chama; uma vez só, quem retirar é o dono).
    fn fechar_pipe_dados(pipe_dados: &PipeDados) {
        let handle = {
            let mut guarda = pipe_dados.lock().unwrap();
            guarda.take()
        };
        if let Some(handle) = handle {
            unsafe { CloseHandle(handle as Handle) };
        }
    }

    /// Sobe a thread leitora e devolve o canal de eventos.
    fn iniciar_leitora(pipe_dados: PipeDados) -> Receiver<EventoPipe> {
        // 64 pedaços de até 64 KB = teto de ~4 MB em trânsito.
        let (tx, rx) = std::sync::mpsc::sync_channel::<EventoPipe>(64);
        std::thread::spawn(move || thread_leitora(pipe_dados, tx));
        rx
    }

    fn processo_terminou(processo: Handle) -> Option<u32> {
        if processo.is_null() {
            return Some(0);
        }
        // WAIT_OBJECT_0 = 0
        if unsafe { WaitForSingleObject(processo, 0) } == 0 {
            let mut codigo: u32 = 0;
            unsafe { GetExitCodeProcess(processo, &mut codigo) };
            Some(codigo)
        } else {
            None
        }
    }

    /// PawnIO já instalado? Serviço registrado ou driver no System32.
    pub fn pawnio_instalado() -> bool {
        const HKLM: Handle = 0x8000_0002usize as Handle;
        const KEY_READ: u32 = 0x0002_0019;
        let mut chave: Handle = std::ptr::null_mut();
        let codigo = unsafe {
            RegOpenKeyExW(
                HKLM,
                largo(r"SYSTEM\CurrentControlSet\Services\PawnIO").as_ptr(),
                0,
                KEY_READ,
                &mut chave,
            )
        };
        if codigo == 0 && !chave.is_null() {
            unsafe { RegCloseKey(chave) };
            return true;
        }
        if let Ok(raiz) = std::env::var("SystemRoot") {
            if PathBuf::from(raiz)
                .join(r"System32\drivers\PawnIO.sys")
                .exists()
            {
                return true;
            }
        }
        false
    }

    /// Authenticode válido (WinVerifyTrust, sem rede: revogação
    /// desligada e só cache). Assinatura inválida = não executa.
    fn authenticode_valido(caminho: &PathBuf) -> bool {
        // WINTRUST_ACTION_GENERIC_VERIFY_V2
        let acao = Guid {
            dados1: 0x00aa_c56b,
            dados2: 0xcd44,
            dados3: 0x11d0,
            dados4: [0x8c, 0xc2, 0x00, 0xc0, 0x4f, 0xc2, 0x95, 0xee],
        };
        let caminho_largo = largo(&caminho.display().to_string());
        let mut arquivo = WinTrustFileInfo {
            tamanho: std::mem::size_of::<WinTrustFileInfo>() as u32,
            caminho: caminho_largo.as_ptr(),
            arquivo: std::ptr::null_mut(),
            assunto: std::ptr::null_mut(),
        };
        let mut dados = WinTrustData {
            tamanho: std::mem::size_of::<WinTrustData>() as u32,
            callback: std::ptr::null_mut(),
            dados_sip: std::ptr::null_mut(),
            ui_escolha: 2,      // WTD_UI_NONE
            revogacao: 0,       // WTD_REVOKE_NONE
            escolha_uniao: 1,   // WTD_CHOICE_FILE
            arquivo: &mut arquivo,
            acao_estado: 1,     // WTD_STATEACTION_VERIFY
            estado: std::ptr::null_mut(),
            url_referencia: std::ptr::null(),
            // WTD_REVOCATION_CHECK_NONE | WTD_CACHE_ONLY_URL_RETRIEVAL
            flags_provedor: 0x10 | 0x1000,
            contexto_ui: 0,
            configuracao_assinatura: std::ptr::null_mut(),
        };
        let resultado = unsafe {
            WinVerifyTrust(std::ptr::null_mut(), &acao, &mut dados)
        };
        dados.acao_estado = 2; // WTD_STATEACTION_CLOSE
        unsafe {
            WinVerifyTrust(std::ptr::null_mut(), &acao, &mut dados);
        }
        resultado == 0
    }

    fn instalar_pawnio(estado: &Arc<Mutex<EstadoCompartilhado>>) -> Result<(), String> {
        definir(
            estado,
            EstadoSensores::InstalandoPawnIo,
            "Preparando o instalador oficial do PawnIO (conferindo \
             SHA-256 e assinatura)…",
        );
        if hash_hex(PAWNIO_INSTALADOR) != PAWNIO_SHA256 {
            return Err(
                "o instalador do PawnIO embutido não confere no SHA-256; \
                 nada foi executado. Baixe o Lastro Rust de novo."
                    .into(),
            );
        }
        let pasta = pasta_sensores();
        std::fs::create_dir_all(&pasta)
            .map_err(|e| format!("criar pasta de sensores: {e}"))?;
        let destino = pasta.join("PawnIO_setup.exe");
        let ja_confere = std::fs::read(&destino)
            .map(|gravado| hash_hex(&gravado) == PAWNIO_SHA256)
            .unwrap_or(false);
        if !ja_confere {
            std::fs::write(&destino, PAWNIO_INSTALADOR)
                .map_err(|e| format!("extrair instalador do PawnIO: {e}"))?;
            let gravado =
                std::fs::read(&destino).map_err(|e| format!("conferir PawnIO: {e}"))?;
            if hash_hex(&gravado) != PAWNIO_SHA256 {
                let _ = std::fs::remove_file(&destino);
                return Err(
                    "a cópia do instalador do PawnIO não conferiu no \
                     SHA-256; nada foi executado."
                        .into(),
                );
            }
        }
        if !authenticode_valido(&destino) {
            crate::log("PawnIO: assinatura Authenticode NÃO validou; abortando");
            return Err(
                "a assinatura digital do instalador do PawnIO não \
                 validou neste Windows; por segurança, nada foi \
                 executado. Você pode instalar o PawnIO pelo site \
                 oficial pawnio.eu e tentar de novo."
                    .into(),
            );
        }
        crate::log("PawnIO: hash e assinatura conferidos; abrindo instalador oficial");
        definir(
            estado,
            EstadoSensores::InstalandoPawnIo,
            "Instalador oficial do PawnIO aberto — conclua a instalação \
             na janela dele. O Lastro Rust espera aqui.",
        );
        // Sem parâmetros: a janela oficial do PawnIO aparece para ele
        // ver e confirmar. Nada silencioso.
        let processo = executar_elevado(&destino, "", 1)?;
        // Espera terminar (sem travar para sempre: teto de 10 min).
        let limite = Instant::now() + Duration::from_secs(600);
        loop {
            if let Some(codigo) = processo_terminou(processo) {
                crate::log(&format!("instalador do PawnIO terminou (código {codigo})"));
                break;
            }
            if Instant::now() > limite {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        if !processo.is_null() {
            unsafe { CloseHandle(processo) };
        }
        if pawnio_instalado() {
            if let Ok(mut comp) = estado.lock() {
                comp.pawnio_instalado = true;
            }
            Ok(())
        } else {
            Err(
                "o instalador do PawnIO fechou, mas o driver não apareceu \
                 instalado. Se você cancelou, tudo bem: dá para tentar \
                 de novo quando quiser."
                    .into(),
            )
        }
    }

    struct Sessao {
        /// Pipe de dados (sidecar -> app), compartilhado com a
        /// thread leitora, dona do fechamento.
        pipe_dados: PipeDados,
        /// Pipe de comandos (app -> sidecar), do gerenciador.
        pipe_comandos: Handle,
        /// Canal da thread leitora (dados + erro fatal do pipe).
        rx_pipe: Receiver<EventoPipe>,
        processo: Handle,
        buffer: Vec<u8>,
        inicio: Instant,
        prazos: PrazosSensores,
        ola_recebido: bool,
        token: String,
        ultima_etapa: String,
        ultimo_aviso_progresso: Instant,
        quer_sensores: bool,
        quer_overlay: bool,
        /// Último sinal qualquer do sidecar (ms da sessão).
        ultimo_sinal_ms: u64,
        /// Último sinal do canal overlay (candidatos/quadros/msg).
        ultimo_sinal_overlay_ms: u64,
        /// Último quadro de sensores recebido (ms da sessão).
        ultimo_quadro_sensores_ms: Option<u64>,
        /// Candidatos do último resumo do sidecar (app, pid, quadros/s).
        candidatos: Vec<(String, u32, u64)>,
        /// PID alvo já informado ao sidecar (filtro na origem).
        alvo_enviado: Option<u32>,
        tentativas_sensores: u8,
        tentativas_overlay: u8,
        /// Ritmo de leitura para o log (quadros processados e
        /// lotes descartados desde o último resumo).
        ritmo_quadros: u64,
        ritmo_lotes_descartados: u64,
        /// Bytes e linhas lidos do pipe desde o último resumo:
        /// prova de fluxo contínuo no log (0.3.3/0.3.4).
        ritmo_bytes: u64,
        ritmo_linhas: u64,
        ultimo_log_ritmo: Instant,
        /// Janelas de quadros por processo apresentando.
        janelas: std::collections::HashMap<
            u32,
            (String, crate::overlay::JanelaQuadros),
        >,
        alvo: Option<(u32, String)>,
        captura_pid: Option<u32>,
    }

    /// Processo em primeiro plano (pid + nome do .exe), sem
    /// privilégio: PROCESS_QUERY_LIMITED_INFORMATION basta.
    fn processo_primeiro_plano() -> Option<(u32, String)> {
        unsafe {
            let janela = GetForegroundWindow();
            if janela.is_null() {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(janela, &mut pid);
            if pid == 0 {
                return None;
            }
            let processo = OpenProcess(0x1000, 0, pid);
            if processo.is_null() {
                return Some((pid, String::new()));
            }
            let mut buffer = vec![0u16; 1024];
            let mut tamanho = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(
                processo,
                0,
                buffer.as_mut_ptr(),
                &mut tamanho,
            );
            CloseHandle(processo);
            if ok == 0 {
                return Some((pid, String::new()));
            }
            let caminho =
                String::from_utf16_lossy(&buffer[..tamanho as usize]);
            let nome = caminho
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or("")
                .to_string();
            Some((pid, nome))
        }
    }

    impl Sessao {
        fn agora_ms(&self) -> u64 {
            self.inicio.elapsed().as_millis() as u64
        }
    }

    impl Sessao {
        fn fechar(&mut self, avisar: bool) {
            if avisar && !self.pipe_comandos.is_null() {
                // Fans primeiro (0.4.0): nenhum fan comandado fica
                // em manual porque o app fechou. O sidecar também
                // restaura ao receber "parar"/pipe fechado — aqui
                // é a primeira das camadas, com espera para ele
                // aplicar antes de encerrar.
                escrever_pipe(
                    self.pipe_comandos,
                    COMANDO_FAN_AUTO_TODOS.as_bytes(),
                );
                std::thread::sleep(Duration::from_millis(300));
                escrever_pipe(
                    self.pipe_comandos,
                    b"{\"cmd\":\"parar\"}\n",
                );
                std::thread::sleep(Duration::from_millis(300));
            }
            // Acorda a leitora bloqueada no pipe de dados: ela
            // sai com erro, retira o handle e fecha. Se ela já
            // saiu (EOF), o compartilhado está vazio e não
            // tocamos em handle fechado.
            if let Ok(guarda) = self.pipe_dados.lock() {
                if let Some(handle) = *guarda {
                    unsafe { DisconnectNamedPipe(handle as Handle) };
                }
            }
            if !self.pipe_comandos.is_null() {
                unsafe { CloseHandle(self.pipe_comandos) };
                self.pipe_comandos = std::ptr::null_mut();
            }
            if !self.processo.is_null() {
                unsafe { CloseHandle(self.processo) };
                self.processo = std::ptr::null_mut();
            }
        }
    }

    /// Cria um pipe de sessão síncrono (sem overlapped, 0.3.4).
    /// `entrada` = servidor só lê (dados sidecar -> app);
    /// senão servidor só escreve (comandos app -> sidecar).
    /// ACL restritiva: dono, SYSTEM e administradores locais.
    /// Rede recusada (PIPE_REJECT_REMOTE_CLIENTS), modo byte.
    fn criar_pipe(nome: &str, entrada: bool) -> Result<Handle, String> {
        let mut descritor: *mut c_void = std::ptr::null_mut();
        let sddl = largo("D:P(A;;GA;;;OW)(A;;GA;;;SY)(A;;GA;;;BA)");
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descritor,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || descritor.is_null() {
            return Err("não consegui montar a ACL do pipe de sensores".into());
        }
        let mut atributos = SecurityAttributes {
            tamanho: std::mem::size_of::<SecurityAttributes>() as u32,
            descritor,
            herdar: 0,
        };
        // PIPE_ACCESS_INBOUND=0x1, PIPE_ACCESS_OUTBOUND=0x2,
        // FILE_FLAG_FIRST_PIPE_INSTANCE=0x0008_0000.
        let modo_abertura =
            (if entrada { 0x1 } else { 0x2 }) | 0x0008_0000;
        let pipe = unsafe {
            CreateNamedPipeW(
                largo(nome).as_ptr(),
                modo_abertura,
                0x8, // REJECT_REMOTE_CLIENTS (byte mode)
                1,
                256 * 1024,
                256 * 1024,
                0,
                &mut atributos as *mut SecurityAttributes as *mut c_void,
            )
        };
        unsafe { LocalFree(descritor) };
        if pipe.is_null() || pipe == INVALID_HANDLE {
            let erro = unsafe { GetLastError() };
            return Err(format!(
                "não consegui criar o pipe de sensores (código {erro})"
            ));
        }
        Ok(pipe)
    }

    /// Espera o sidecar conectar nos DOIS pipes (dados e
    /// comandos), com teto de 30 s e de olho no processo dele.
    /// ConnectNamedPipe síncrono bloqueia, então cada pipe ganha
    /// uma thread conectora que reporta por canal. Em falha,
    /// acorda as conectoras ainda bloqueadas conectando um
    /// cliente descartável nosso em cada pipe pendente, junta as
    /// threads e fecha os dois handles — sem vazar thread nem
    /// handle. Sucesso: os handles seguem abertos com o chamador.
    fn esperar_conexoes(
        pipe_dados: Handle,
        nome_dados: &str,
        pipe_comandos: Handle,
        nome_comandos: &str,
        processo: Handle,
    ) -> Result<(), String> {
        let (tx, rx) =
            std::sync::mpsc::channel::<(bool, Result<(), u32>)>();
        for (eh_dados, pipe) in
            [(true, pipe_dados), (false, pipe_comandos)]
        {
            let tx = tx.clone();
            let pipe_usize = pipe as usize;
            std::thread::spawn(move || {
                let ok = unsafe {
                    ConnectNamedPipe(
                        pipe_usize as Handle,
                        std::ptr::null_mut(),
                    )
                };
                // 535 = ERROR_PIPE_CONNECTED: o cliente conectou
                // antes do ConnectNamedPipe; é sucesso.
                let resultado = if ok != 0 {
                    Ok(())
                } else {
                    let erro = unsafe { GetLastError() };
                    if erro == 535 {
                        Ok(())
                    } else {
                        Err(erro)
                    }
                };
                let _ = tx.send((eh_dados, resultado));
            });
        }
        drop(tx);

        let limite = Instant::now() + Duration::from_secs(30);
        let mut conectados = 0usize;
        let mut falha: Option<String> = None;
        while conectados < 2 && falha.is_none() {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok((eh_dados, Ok(()))) => {
                    conectados += 1;
                    crate::log(&format!(
                        "componente elevado conectou no pipe de {}",
                        if eh_dados { "dados" } else { "comandos" }
                    ));
                }
                Ok((eh_dados, Err(codigo))) => {
                    falha = Some(format!(
                        "conexão do componente no pipe de {} falhou                          (código {codigo})",
                        if eh_dados { "dados" } else { "comandos" }
                    ));
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(codigo) = processo_terminou(processo) {
                        falha = Some(format!(
                            "o componente de sensores fechou antes de                              conectar (código {codigo}). Veja o log."
                        ));
                    } else if Instant::now() > limite {
                        falha = Some(
                            "o componente de sensores não conectou em                              30 segundos"
                                .to_string(),
                        );
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    falha = Some(
                        "a espera de conexão do componente encerrou                          sem conectar"
                            .to_string(),
                    );
                }
            }
        }
        if let Some(erro) = falha {
            // Acorda conectoras bloqueadas com um cliente nosso
            // descartável em cada pipe (acesso compatível com a
            // direção: dados=escrever, comandos=ler), espera as
            // duas reportarem e fecha tudo.
            for (nome, acesso) in
                [(nome_dados, 0x4000_0000u32), (nome_comandos, 0x8000_0000)]
            {
                let cliente = unsafe {
                    CreateFileW(
                        largo(nome).as_ptr(),
                        acesso,
                        0,
                        std::ptr::null_mut(),
                        3, // OPEN_EXISTING
                        0,
                        std::ptr::null_mut(),
                    )
                };
                if !cliente.is_null() && cliente != INVALID_HANDLE {
                    unsafe { CloseHandle(cliente) };
                }
            }
            // Drena os relatórios restantes com teto curto; as
            // threads são de vida curta e o canal fecha com elas.
            let teto = Instant::now() + Duration::from_secs(5);
            while conectados < 2 && Instant::now() < teto {
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(_) => conectados += 1,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => break,
                }
            }
            unsafe {
                CloseHandle(pipe_dados);
                CloseHandle(pipe_comandos);
            }
            return Err(erro);
        }
        Ok(())
    }

    /// Sobe o componente elevado uma vez, com os desejos iniciais
    /// (sensores e/ou overlay). Um UAC só para os dois.
    fn ativar(
        estado: &Arc<Mutex<EstadoCompartilhado>>,
        quer_sensores: bool,
        quer_overlay: bool,
    ) -> Result<Sessao, String> {
        if quer_sensores {
            definir(
                estado,
                EstadoSensores::Ativando,
                "Extraindo o componente (hash conferido)…",
            );
        }
        if quer_overlay {
            definir_overlay(
                estado,
                crate::overlay::EstadoOverlay::Ativando,
                "Extraindo o componente e o PresentMon oficial                  (hash conferido)…",
            );
        }
        let pasta = extrair_sensores()?;
        if quer_overlay {
            let presentmon = pasta.join(crate::overlay::PRESENTMON_ARQUIVO);
            if !authenticode_valido(&presentmon) {
                crate::log(
                    "PresentMon: assinatura Authenticode NÃO validou;                      overlay abortado",
                );
                return Err(
                    "a assinatura digital do PresentMon oficial não                      validou neste Windows; por segurança, o overlay                      não foi ativado. Baixe o Lastro Rust de novo."
                        .into(),
                );
            }
            crate::log(&format!(
                "PresentMon {} conferido (SHA-256 {}…, Authenticode ok)",
                crate::overlay::PRESENTMON_VERSAO,
                &crate::overlay::PRESENTMON_SHA256[..12]
            ));
        }
        let sidecar = pasta.join("LastroSensores.exe");
        let token = aleatorio_hex(32);
        // Dois pipes síncronos separados por direção (0.3.4):
        // dados (sidecar -> app) e comandos (app -> sidecar).
        let sufixo = format!(
            "{}-{}",
            std::process::id(),
            aleatorio_hex(8)
        );
        let nome_dados =
            format!(r"\\.\pipe\LastroRustDados-{sufixo}");
        let nome_comandos =
            format!(r"\\.\pipe\LastroRustComandos-{sufixo}");
        let pipe_dados = criar_pipe(&nome_dados, true)?;
        let pipe_comandos = match criar_pipe(&nome_comandos, false) {
            Ok(pipe) => pipe,
            Err(erro) => {
                unsafe { CloseHandle(pipe_dados) };
                return Err(erro);
            }
        };
        let parametros = format!(
            "--pipe-dados \"{}\" --pipe-comandos \"{}\" --token {} \
             --pai {} --log \"{}\" --sensores {} --overlay {} \
             --presentmon \"{}\"",
            nome_dados.trim_start_matches(r"\\.\pipe\"),
            nome_comandos.trim_start_matches(r"\\.\pipe\"),
            token,
            unsafe { GetCurrentProcessId() },
            crate::caminho_log().display(),
            if quer_sensores { 1 } else { 0 },
            if quer_overlay { 1 } else { 0 },
            pasta.join(crate::overlay::PRESENTMON_ARQUIVO).display()
        );
        let quem = match (quer_sensores, quer_overlay) {
            (true, true) => "sensores completos e overlay",
            (true, false) => "sensores completos",
            _ => "overlay",
        };
        if quer_sensores {
            definir(
                estado,
                EstadoSensores::AguardandoUac,
                format!(
                    "O Windows vai pedir permissão de administrador                      (UAC) — é para {quem}. Sem aprovar, o modo                      normal continua."
                ),
            );
        }
        if quer_overlay {
            definir_overlay(
                estado,
                crate::overlay::EstadoOverlay::AguardandoUac,
                format!(
                    "O Windows vai pedir permissão de administrador                      (UAC) — é para {quem}. Sem aprovar, o modo                      normal continua."
                ),
            );
        }
        crate::log(&format!("componente elevado: pedindo UAC ({quem})"));
        let processo = match executar_elevado(&sidecar, &parametros, 0) {
            Ok(processo) => processo,
            Err(erro) => {
                unsafe {
                    CloseHandle(pipe_dados);
                    CloseHandle(pipe_comandos);
                }
                return Err(erro);
            }
        };
        if quer_sensores {
            definir(
                estado,
                EstadoSensores::Ativando,
                "Componente abrindo e lendo o hardware…",
            );
        }
        if quer_overlay {
            definir_overlay(
                estado,
                crate::overlay::EstadoOverlay::Ativando,
                "Componente abrindo a captura de quadros (ETW)…",
            );
        }
        if let Err(erro) = esperar_conexoes(
            pipe_dados,
            &nome_dados,
            pipe_comandos,
            &nome_comandos,
            processo,
        ) {
            // esperar_conexoes já fechou os dois pipes na falha.
            if !processo.is_null() {
                unsafe { CloseHandle(processo) };
            }
            return Err(erro);
        }
        crate::log("componente elevado conectado aos pipes (dados+comandos)");
        let pipe_dados: PipeDados =
            Arc::new(Mutex::new(Some(pipe_dados as usize)));
        let rx_pipe = iniciar_leitora(Arc::clone(&pipe_dados));
        Ok(Sessao {
            pipe_dados,
            pipe_comandos,
            rx_pipe,
            processo,
            buffer: Vec::new(),
            inicio: Instant::now(),
            prazos: PrazosSensores::novo(0),
            ola_recebido: false,
            token,
            ultima_etapa: "conectado; aguardando o componente se apresentar".into(),
            ultimo_aviso_progresso: Instant::now()
                .checked_sub(Duration::from_secs(2))
                .unwrap_or_else(Instant::now),
            quer_sensores,
            quer_overlay,
            ultimo_sinal_ms: 0,
            ultimo_sinal_overlay_ms: 0,
            ultimo_quadro_sensores_ms: None,
            candidatos: Vec::new(),
            alvo_enviado: None,
            tentativas_sensores: 0,
            tentativas_overlay: 0,
            ritmo_quadros: 0,
            ritmo_lotes_descartados: 0,
            ritmo_bytes: 0,
            ritmo_linhas: 0,
            ultimo_log_ritmo: Instant::now(),
            janelas: std::collections::HashMap::new(),
            alvo: None,
            captura_pid: None,
        })
    }

    /// Lê o que chegou do pipe e processa linhas completas, com
    /// prioridade: sensores/estado/candidatos antes dos lotes de
    /// quadros, e orçamento por ciclo (lote velho de overlay é
    /// descartado sob inundação, nunca atrasa sensores — 0.3.1).
    /// Devolve Err só se o pipe quebrou.
    fn bombear(
        sessao: &mut Sessao,
        estado: &Arc<Mutex<EstadoCompartilhado>>,
    ) -> Result<(), String> {
        // Drena o canal da thread leitora com orçamento por
        // ciclo (64 pedaços de até 64 KB): a leitura em si é
        // bloqueante síncrona na leitora (0.3.4); aqui só se
        // consome o que já chegou.
        let mut erro_fatal: Option<String> = None;
        for _ in 0..64 {
            match sessao.rx_pipe.try_recv() {
                Ok(EventoPipe::Dados(pedaco)) => {
                    sessao.ritmo_bytes += pedaco.len() as u64;
                    sessao.buffer.extend_from_slice(&pedaco);
                    if sessao.buffer.len() > MAX_QUADRO_BYTES * 4 {
                        // Pressão extrema: processa o que há
                        // (priorizando sensores e descartando lotes
                        // velhos) em vez de matar a sessão.
                        break;
                    }
                }
                Ok(EventoPipe::Erro(erro)) => {
                    erro_fatal = Some(erro);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    erro_fatal = Some(
                        "a conexão com o componente caiu (leitora do \
                         pipe encerrou)"
                            .into(),
                    );
                    break;
                }
            }
        }

        // Divide em linhas completas de uma vez; o resto parcial
        // fica no buffer para o próximo pedaço.
        let mut linhas = dividir_linhas_completas(&mut sessao.buffer);
        sessao.ritmo_linhas += linhas.len() as u64;
        if linhas.is_empty() {
            if sessao.buffer.len() > MAX_QUADRO_BYTES {
                // Linha gigante sem fim: descarta e segue (o canal
                // de sensores se recupera no próximo quadro).
                crate::log(
                    "pipe: linha gigante sem fim descartada para \
                     destravar o canal",
                );
                sessao.buffer.clear();
            }
            // Ritmo sai mesmo sem linhas (0.3.4): janela zerada
            // no log é a prova de que o fluxo parou — antes o
            // retorno antecipado pulava o resumo e o log ficava
            // mudo justamente na falha.
            registrar_ritmo_pipe(sessao);
            return match erro_fatal {
                Some(erro) => Err(erro),
                None => Ok(()),
            };
        }

        // Primeira linha da sessão é o "olá" com token.
        if !sessao.ola_recebido {
            if linhas.is_empty() {
                return Ok(());
            }
            let primeira = linhas.remove(0);
            match validar_ola(&primeira, &sessao.token) {
                Ok(pid) => {
                    sessao.ola_recebido = true;
                    let agora = sessao.agora_ms();
                    sessao.prazos.registrar_estado(agora);
                    sessao.ultimo_sinal_ms = agora;
                    sessao.ultimo_sinal_overlay_ms = agora;
                    sessao.ultima_etapa = "conectado; abrindo".into();
                    crate::log(&format!(
                        "componente elevado se apresentou (pid {pid})"
                    ));
                    if sessao.quer_sensores {
                        definir(
                            estado,
                            EstadoSensores::Ativando,
                            "abrindo os sensores… 0s — componente conectado",
                        );
                    }
                }
                Err(erro) => return Err(erro),
            }
        }

        let (altas, lotes, descartados) = priorizar_linhas(linhas);
        sessao.ritmo_lotes_descartados += descartados as u64;
        for texto in &altas {
            processar_linha_alta(sessao, estado, texto);
        }
        for texto in &lotes {
            processar_lote_quadros(sessao, estado, texto);
        }

        registrar_ritmo_pipe(sessao);
        // EOF/erro da leitora é fatal, mas só depois de processar
        // as linhas que já tinham chegado neste ciclo.
        match erro_fatal {
            Some(erro) => Err(erro),
            None => Ok(()),
        }
    }

    /// Resumo de ritmo do pipe no log a cada 10 s, SEM exceção:
    /// mesmo com zero bytes/linhas na janela, a linha sai (é a
    /// prova de fluxo — ou da falta dele).
    fn registrar_ritmo_pipe(sessao: &mut Sessao) {
        if sessao.ultimo_log_ritmo.elapsed() < Duration::from_secs(10) {
            return;
        }
        let agora = sessao.agora_ms();
        let ultimo_sensor = sessao
            .ultimo_quadro_sensores_ms
            .map(|t| format!("{}s", agora.saturating_sub(t) / 1000))
            .unwrap_or_else(|| "nunca".into());
        crate::log(&format!(
            "ritmo pipe: {} bytes e {} linhas lidos, {} quadros \
             de overlay processados, {} lotes descartados sob \
             pressão, buffer {} bytes, último quadro de \
             sensores há {ultimo_sensor}",
            sessao.ritmo_bytes,
            sessao.ritmo_linhas,
            sessao.ritmo_quadros,
            sessao.ritmo_lotes_descartados,
            sessao.buffer.len()
        ));
        sessao.ritmo_bytes = 0;
        sessao.ritmo_linhas = 0;
        sessao.ritmo_quadros = 0;
        sessao.ritmo_lotes_descartados = 0;
        sessao.ultimo_log_ritmo = Instant::now();
    }

    /// Linha de prioridade alta: estado, candidatos, overlay ou
    /// quadro de sensores.
    fn processar_linha_alta(
        sessao: &mut Sessao,
        estado: &Arc<Mutex<EstadoCompartilhado>>,
        texto: &str,
    ) {
        if let Some(progresso) = texto_estado(texto) {
            // Sinal de vida geral + progresso na abertura. Depois do
            // primeiro quadro, "estado" NÃO renova o heartbeat dos
            // sensores (vale sobre quadros de verdade).
            let agora = sessao.agora_ms();
            sessao.ultimo_sinal_ms = agora;
            if !sessao.prazos.primeiro_quadro_recebido() {
                sessao.prazos.registrar_estado(agora);
                sessao.ultima_etapa = progresso.clone();
                if sessao.quer_sensores {
                    definir(
                        estado,
                        EstadoSensores::Ativando,
                        format!(
                            "abrindo os sensores… {}s — {progresso}",
                            sessao.prazos.decorrido_ms(agora) / 1000
                        ),
                    );
                    sessao.ultimo_aviso_progresso = Instant::now();
                }
            }
            return;
        }
        if let Some((ok, mensagem)) = mensagem_fan(texto) {
            sessao.ultimo_sinal_ms = sessao.agora_ms();
            crate::log(&format!(
                "fan: {} — {mensagem}",
                if ok { "ok" } else { "erro" }
            ));
            if let Ok(mut comp) = estado.lock() {
                comp.fan_aviso = Some(mensagem);
                comp.fan_aviso_erro = !ok;
            }
            return;
        }
        if let Some(candidatos) = validar_candidatos(texto) {
            let agora = sessao.agora_ms();
            sessao.ultimo_sinal_ms = agora;
            sessao.ultimo_sinal_overlay_ms = agora;
            sessao.tentativas_overlay = 0;
            sessao.candidatos = candidatos;
            return;
        }
        if texto.contains("\"tipo\":\"overlay\"") {
            let agora = sessao.agora_ms();
            sessao.ultimo_sinal_ms = agora;
            sessao.ultimo_sinal_overlay_ms = agora;
            if let Ok(bruto) =
                serde_json::from_str::<serde_json::Value>(texto)
            {
                let texto_msg = bruto["texto"]
                    .as_str()
                    .and_then(texto_valido)
                    .unwrap_or_default();
                match bruto["estado"].as_str() {
                    Some("ativo") => {
                        sessao.tentativas_overlay = 0;
                        definir_overlay(
                            estado,
                            crate::overlay::EstadoOverlay::Ativo,
                            if texto_msg.is_empty() {
                                "Overlay ativo: abra um jogo em janela \
                                 ou tela cheia sem bordas."
                                    .to_string()
                            } else {
                                texto_msg
                            },
                        );
                    }
                    Some("erro") => {
                        definir_overlay(
                            estado,
                            crate::overlay::EstadoOverlay::Erro,
                            if texto_msg.is_empty() {
                                "a captura de quadros falhou; veja o log"
                                    .to_string()
                            } else {
                                texto_msg
                            },
                        );
                    }
                    _ => {}
                }
            }
            return;
        }
        match validar_quadro(texto) {
            Ok(mut quadro) => {
                let agora = sessao.agora_ms();
                let primeiro = !sessao.prazos.primeiro_quadro_recebido();
                sessao.prazos.registrar_quadro(agora);
                sessao.ultimo_sinal_ms = agora;
                sessao.ultimo_quadro_sensores_ms = Some(agora);
                sessao.tentativas_sensores = 0;
                sessao.ultima_etapa = "lendo os sensores".into();
                if primeiro {
                    crate::log(&format!(
                        "sensores: primeiro quadro chegou após {}s",
                        sessao.prazos.decorrido_ms(agora) / 1000
                    ));
                }
                let cpu_temp = selecionar_temp_cpu(&quadro);
                let cpu_watts = selecionar_potencia_cpu(&quadro);
                let cpu_clock = selecionar_clock_cpu(&quadro);
                let aviso = aviso_puladas(&quadro.puladas);
                if primeiro {
                    if let Some(aviso) = &aviso {
                        crate::log(&format!("sensores: {aviso}"));
                    }
                }
                if let Ok(mut comp) = estado.lock() {
                    let primeira = comp.estado != EstadoSensores::Ativo;
                    if primeira {
                        // Estatística é da sessão: ativação nova
                        // começa do zero (0.6.0).
                        comp.estatisticas.zerar();
                    }
                    comp.estatisticas.registrar_quadro(&mut quadro);
                    comp.estado = EstadoSensores::Ativo;
                    comp.mensagem = format!(
                        "Sensores completos ativos: {} peças lidas, \
                         {} controle(s) de fan exposto(s) (página \
                         Fans). Leitura é o padrão; fan só muda no \
                         teu clique.",
                        quadro.hardware.len(),
                        quadro.controles.len()
                    );
                    if let Some(aviso) = aviso {
                        comp.mensagem.push('\n');
                        comp.mensagem.push_str(&aviso);
                    }
                    comp.cpu_temp = cpu_temp;
                    comp.cpu_watts = cpu_watts;
                    comp.cpu_clock_mhz = cpu_clock;
                    comp.quadro = Some(quadro);
                    if primeira {
                        crate::log(&format!(
                            "sensores ativos: CPU temp={:?} W={:?}",
                            cpu_temp, cpu_watts
                        ));
                    }
                }
            }
            Err(erro) => {
                crate::log(&format!("quadro de sensores recusado: {erro}"));
            }
        }
    }

    /// Lote de quadros do overlay (já filtrado pelo alvo no
    /// sidecar; aqui só valida e registra).
    fn processar_lote_quadros(
        sessao: &mut Sessao,
        estado: &Arc<Mutex<EstadoCompartilhado>>,
        texto: &str,
    ) {
        let Some(quadros) = validar_lote_quadros(texto) else {
            return;
        };
        let agora = sessao.agora_ms();
        sessao.ultimo_sinal_ms = agora;
        sessao.ultimo_sinal_overlay_ms = agora;
        sessao.ritmo_quadros += quadros.len() as u64;
        for quadro in quadros {
            if sessao.captura_pid == Some(quadro.pid) {
                if let Ok(mut comp) = estado.lock() {
                    if let Some(captura) = comp.captura.as_mut() {
                        captura.registrar(
                            agora,
                            quadro.frame_ms,
                            quadro.exibido_ms,
                        );
                        comp.overlay.captura_quadros =
                            captura.quadros.len();
                    }
                }
            }
            if crate::overlay::eh_candidato_jogo(&quadro.aplicativo) {
                let entrada = sessao
                    .janelas
                    .entry(quadro.pid)
                    .or_insert_with(|| {
                        (
                            quadro.aplicativo.clone(),
                            crate::overlay::JanelaQuadros::nova(),
                        )
                    });
                entrada.0 = quadro.aplicativo;
                entrada.1.registrar(agora, quadro.frame_ms);
            }
        }
    }

    /// Atualiza o alvo do overlay (jogo em primeiro plano) e as
    /// estatísticas visíveis. Troca de jogo só troca a janela de
    /// quadros — a captura ETW não reinicia.
    fn atualizar_alvo_overlay(
        sessao: &mut Sessao,
        estado: &Arc<Mutex<EstadoCompartilhado>>,
        so_jogo: bool,
    ) {
        if !sessao.quer_overlay {
            return;
        }
        let agora = sessao.agora_ms();
        // Poda janelas de processos que pararam de apresentar.
        sessao.janelas.retain(|_, (_, janela)| {
            janela.podar(agora);
            janela
                .ultimo_chegada_ms()
                .map(|chegada| agora.saturating_sub(chegada) <= 5000)
                .unwrap_or(false)
        });
        // Candidatos vêm do resumo 1x/s do sidecar (filtro na
        // origem: só quadros do alvo atravessam o pipe).
        let recentes: Vec<(u32, String, u64)> = sessao
            .candidatos
            .iter()
            .map(|(nome, pid, _)| (*pid, nome.clone(), agora))
            .collect();
        let frente = processo_primeiro_plano();
        let alvo = crate::overlay::escolher_alvo(
            frente
                .as_ref()
                .map(|(pid, nome)| (*pid, nome.as_str())),
            &recentes,
            agora,
            so_jogo,
        );
        if alvo != sessao.alvo {
            if let Some((pid, nome)) = &alvo {
                crate::log(&format!("overlay: alvo agora é {nome} (pid {pid})"));
            }
            sessao.alvo = alvo.clone();
        }
        // Informa o alvo ao sidecar para filtrar na origem.
        let alvo_pid = sessao.alvo.as_ref().map(|(pid, _)| *pid);
        if alvo_pid != sessao.alvo_enviado {
            sessao.alvo_enviado = alvo_pid;
            escrever_pipe(
                sessao.pipe_comandos,
                format!(
                    "{{\"cmd\":\"alvo\",\"pid\":{}}}\n",
                    alvo_pid.unwrap_or(0)
                )
                .as_bytes(),
            );
        }
        if let Ok(mut comp) = estado.lock() {
            if comp.overlay.estado != crate::overlay::EstadoOverlay::Ativo {
                return;
            }
            match &sessao.alvo {
                Some((pid, nome)) => {
                    let stats = sessao
                        .janelas
                        .get(pid)
                        .and_then(|(_, janela)| janela.estatisticas());
                    comp.overlay.jogo = Some(nome.clone());
                    comp.overlay.pid = Some(*pid);
                    comp.overlay.fps = stats.map(|s| s.fps_medio);
                    comp.overlay.frametime_ms =
                        stats.map(|s| s.frametime_medio_ms);
                    comp.overlay.low_1_fps = stats.map(|s| s.low_1_fps);
                    comp.overlay.low_01_fps = stats.map(|s| s.low_01_fps);
                    comp.overlay.grafico = sessao
                        .janelas
                        .get(pid)
                        .map(|(_, janela)| janela.grafico(120))
                        .unwrap_or_default();
                    comp.overlay.mensagem = format!(
                        "Overlay ativo sobre {nome}. Atalho mostra/esconde; \
                         captura na página Overlay."
                    );
                }
                None => {
                    comp.overlay.jogo = None;
                    comp.overlay.pid = None;
                    comp.overlay.fps = None;
                    comp.overlay.frametime_ms = None;
                    comp.overlay.low_1_fps = None;
                    comp.overlay.low_01_fps = None;
                    comp.overlay.grafico.clear();
                    comp.overlay.mensagem = if so_jogo {
                        "Overlay ativo, aguardando um jogo em primeiro \
                         plano (janela ou tela cheia sem bordas)."
                            .into()
                    } else {
                        "Overlay ativo, aguardando um programa \
                         apresentando quadros."
                            .into()
                    };
                }
            }
        }
    }

    fn thread_gerenciador(
        rx: Receiver<Comando>,
        estado: Arc<Mutex<EstadoCompartilhado>>,
    ) {
        let mut sessao: Option<Sessao> = None;
        // Desejos independentes; o componente sobe se qualquer um
        // estiver ligado e só fecha quando os dois desligam.
        let mut quer_sensores = false;
        let mut quer_overlay = false;
        let mut config_overlay = crate::overlay::ConfigOverlay::default();
        loop {
            let comando = match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(comando) => Some(comando),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => {
                    let (tx, _rx) = std::sync::mpsc::channel::<()>();
                    Some(Comando::Encerrar(tx))
                }
            };
            let mut reconciliar = false;
            match comando {
                Some(Comando::DefinirSensores(ligado)) => {
                    quer_sensores = ligado;
                    reconciliar = true;
                }
                Some(Comando::DefinirOverlay(ligado)) => {
                    quer_overlay = ligado;
                    reconciliar = true;
                }
                Some(Comando::ConfigOverlay(config)) => {
                    config_overlay = config.validada();
                }
                Some(Comando::IniciarCaptura)
                | Some(Comando::PararCaptura)
                | Some(Comando::AlternarCaptura) => {
                    let ativa = estado
                        .lock()
                        .map(|comp| comp.overlay.captura_ativa)
                        .unwrap_or(false);
                    let iniciar = match comando {
                        Some(Comando::IniciarCaptura) => true,
                        Some(Comando::PararCaptura) => false,
                        _ => !ativa,
                    };
                    if iniciar && !ativa {
                        match sessao.as_mut() {
                            Some(atual) if atual.alvo.is_some() => {
                                let (pid, nome) =
                                    atual.alvo.clone().unwrap();
                                atual.captura_pid = Some(pid);
                                let agora = atual.agora_ms();
                                if let Ok(mut comp) = estado.lock() {
                                    comp.captura = Some(
                                        crate::overlay::Captura::iniciar(
                                            &nome, agora,
                                        ),
                                    );
                                    comp.overlay.captura_ativa = true;
                                    comp.overlay.captura_quadros = 0;
                                    comp.overlay.captura_resultado = None;
                                }
                                crate::log(&format!(
                                    "captura de quadros iniciada ({nome})"
                                ));
                            }
                            _ => {
                                if let Ok(mut comp) = estado.lock() {
                                    comp.overlay.mensagem =
                                        "Para capturar, ative o overlay e \
                                         deixe o jogo em primeiro plano \
                                         apresentando quadros."
                                            .into();
                                }
                            }
                        }
                    } else if !iniciar && ativa {
                        let agora = sessao
                            .as_ref()
                            .map(|atual| atual.agora_ms())
                            .unwrap_or(0);
                        if let Some(atual) = sessao.as_mut() {
                            atual.captura_pid = None;
                        }
                        if let Ok(mut comp) = estado.lock() {
                            let resultado = comp
                                .captura
                                .as_mut()
                                .and_then(|captura| captura.parar(agora));
                            comp.overlay.captura_ativa = false;
                            if let Some(resultado) = resultado {
                                crate::log(&format!(
                                    "captura encerrada: {} quadros, média \
                                     {:.1} FPS, 1% low {:.1}, 0,1% low {:.1}",
                                    resultado.estatisticas.quadros,
                                    resultado.estatisticas.fps_medio,
                                    resultado.estatisticas.low_1_fps,
                                    resultado.estatisticas.low_01_fps
                                ));
                                comp.overlay.captura_resultado =
                                    Some(resultado);
                            }
                        }
                    }
                }
                Some(Comando::InstalarPawnIo) => {
                    if sessao.is_some() {
                        crate::log(
                            "PawnIO: instalação ignorada com o componente \
                             ativo; desative antes",
                        );
                    } else if pawnio_instalado() {
                        if let Ok(mut comp) = estado.lock() {
                            comp.pawnio_instalado = true;
                        }
                        definir(
                            &estado,
                            EstadoSensores::Desligado,
                            "O driver PawnIO já está instalado neste PC. \
                             Agora é só ativar os sensores completos.",
                        );
                    } else {
                        match instalar_pawnio(&estado) {
                            Ok(()) => {
                                crate::log("PawnIO instalado");
                                definir(
                                    &estado,
                                    EstadoSensores::Desligado,
                                    "Driver PawnIO instalado. Agora clique em \
                                     \"Ativar sensores completos\".",
                                );
                            }
                            Err(erro) => {
                                crate::log(&format!("instalar PawnIO falhou: {erro}"));
                                definir(&estado, EstadoSensores::Erro, erro);
                            }
                        }
                    }
                }
                Some(Comando::Fan {
                    id,
                    percentual,
                    permitir_abaixo_do_piso,
                }) => {
                    // Valida formato/faixa/piso aqui; o sidecar
                    // confere o id contra a lista viva antes de
                    // escrever no hardware e responde na página.
                    match montar_comando_fan(
                        &id,
                        percentual,
                        permitir_abaixo_do_piso,
                    ) {
                        Ok(linha) => match sessao.as_mut() {
                            Some(atual) if atual.quer_sensores => {
                                crate::log(&format!(
                                    "fan: comandando {id} em \
                                     {percentual:.0}% (manual)"
                                ));
                                escrever_pipe(
                                    atual.pipe_comandos,
                                    linha.as_bytes(),
                                );
                            }
                            _ => {
                                if let Ok(mut comp) = estado.lock() {
                                    comp.fan_aviso = Some(
                                        "Ative os sensores completos \
                                         para controlar fans."
                                            .into(),
                                    );
                                    comp.fan_aviso_erro = true;
                                }
                            }
                        },
                        Err(erro) => {
                            crate::log(&format!(
                                "fan: comando recusado: {erro}"
                            ));
                            if let Ok(mut comp) = estado.lock() {
                                comp.fan_aviso = Some(erro);
                                comp.fan_aviso_erro = true;
                            }
                        }
                    }
                }
                Some(Comando::FanAuto { id }) => {
                    match montar_comando_fan_auto(&id) {
                        Ok(linha) => match sessao.as_mut() {
                            Some(atual) if atual.quer_sensores => {
                                crate::log(&format!(
                                    "fan: devolvendo {id} ao automático"
                                ));
                                escrever_pipe(
                                    atual.pipe_comandos,
                                    linha.as_bytes(),
                                );
                            }
                            _ => {
                                if let Ok(mut comp) = estado.lock() {
                                    comp.fan_aviso = Some(
                                        "Ative os sensores completos \
                                         para controlar fans."
                                            .into(),
                                    );
                                    comp.fan_aviso_erro = true;
                                }
                            }
                        },
                        Err(erro) => {
                            if let Ok(mut comp) = estado.lock() {
                                comp.fan_aviso = Some(erro);
                                comp.fan_aviso_erro = true;
                            }
                        }
                    }
                }
                Some(Comando::FanAutoTodos) => {
                    if let Some(atual) = sessao.as_mut() {
                        if atual.quer_sensores {
                            crate::log(
                                "fan: voltando todos ao automático",
                            );
                            escrever_pipe(
                                atual.pipe_comandos,
                                COMANDO_FAN_AUTO_TODOS.as_bytes(),
                            );
                        }
                    }
                }
                Some(Comando::Encerrar(confirmacao)) => {
                    if let Some(mut atual) = sessao.take() {
                        atual.fechar(true);
                    }
                    let _ = confirmacao.send(());
                    break;
                }
                None => {}
            }

            if reconciliar {
                if !quer_sensores && !quer_overlay {
                    if let Some(mut atual) = sessao.take() {
                        atual.fechar(true);
                    }
                    crate::log("componente elevado desligado (sensores e overlay)");
                    definir(
                        &estado,
                        EstadoSensores::Desligado,
                        "Sensores completos desligados. O modo normal \
                         (sem administrador) continua funcionando.",
                    );
                    definir_overlay(
                        &estado,
                        crate::overlay::EstadoOverlay::Desligado,
                        "Overlay desligado.",
                    );
                    if let Ok(mut comp) = estado.lock() {
                        comp.overlay.captura_ativa = false;
                        if let Some(captura) = comp.captura.as_mut() {
                            captura.cancelar();
                        }
                    }
                } else if sessao.is_none() {
                    match ativar(&estado, quer_sensores, quer_overlay) {
                        Ok(nova) => sessao = Some(nova),
                        Err(erro) => {
                            crate::log(&format!(
                                "ativar componente falhou: {erro}"
                            ));
                            if quer_sensores {
                                definir(
                                    &estado,
                                    EstadoSensores::Erro,
                                    erro.clone(),
                                );
                            }
                            if quer_overlay {
                                definir_overlay(
                                    &estado,
                                    crate::overlay::EstadoOverlay::Erro,
                                    erro,
                                );
                            }
                            quer_sensores = false;
                            quer_overlay = false;
                        }
                    }
                } else if let Some(atual) = sessao.as_mut() {
                    // Componente já de pé: só muda o desejo, sem novo
                    // UAC e sem reiniciar o que já está rodando.
                    if atual.quer_sensores != quer_sensores {
                        if !quer_sensores {
                            // Desativar sensores restaura os fans
                            // antes (o sidecar também restaura ao
                            // receber o desligamento).
                            escrever_pipe(
                                atual.pipe_comandos,
                                COMANDO_FAN_AUTO_TODOS.as_bytes(),
                            );
                        }
                        escrever_pipe(
                            atual.pipe_comandos,
                            format!(
                                "{{\"cmd\":\"sensores\",\"ligado\":{}}}\n",
                                quer_sensores
                            )
                            .as_bytes(),
                        );
                        atual.quer_sensores = quer_sensores;
                        if quer_sensores {
                            let agora = atual.agora_ms();
                            atual.prazos = PrazosSensores::novo(agora);
                            atual.ultima_etapa =
                                "abrindo os sensores".into();
                            definir(
                                &estado,
                                EstadoSensores::Ativando,
                                "abrindo os sensores… 0s",
                            );
                            crate::log("sensores ligados no componente ativo");
                        } else {
                            definir(
                                &estado,
                                EstadoSensores::Desligado,
                                "Sensores completos desligados. O overlay \
                                 continua no mesmo componente.",
                            );
                            crate::log("sensores desligados; overlay continua");
                        }
                    }
                    if atual.quer_overlay != quer_overlay {
                        escrever_pipe(
                            atual.pipe_comandos,
                            format!(
                                "{{\"cmd\":\"overlay\",\"ligado\":{}}}\n",
                                quer_overlay
                            )
                            .as_bytes(),
                        );
                        atual.quer_overlay = quer_overlay;
                        if quer_overlay {
                            // Carência para a captura subir (ETW pode
                            // levar segundos) sem parecer travamento.
                            atual.ultimo_sinal_overlay_ms = atual.agora_ms();
                            atual.tentativas_overlay = 0;
                            definir_overlay(
                                &estado,
                                crate::overlay::EstadoOverlay::Ativando,
                                "Abrindo a captura de quadros (ETW)…",
                            );
                            crate::log("overlay ligado no componente ativo");
                        } else {
                            atual.alvo = None;
                            atual.alvo_enviado = None;
                            atual.candidatos.clear();
                            atual.janelas.clear();
                            atual.captura_pid = None;
                            definir_overlay(
                                &estado,
                                crate::overlay::EstadoOverlay::Desligado,
                                "Overlay desligado. Os sensores continuam \
                                 no mesmo componente.",
                            );
                            if let Ok(mut comp) = estado.lock() {
                                comp.overlay.captura_ativa = false;
                                if let Some(captura) = comp.captura.as_mut() {
                                    captura.cancelar();
                                }
                            }
                            crate::log("overlay desligado; sensores continuam");
                        }
                    }
                }
            }

            if let Some(atual) = sessao.as_mut() {
                // Falha fatal (pipe quebrado) mata a sessão; o resto
                // é tratado por canal, independente (0.3.1).
                let mut falha_fatal: Option<String> = None;
                if let Err(erro) = bombear(atual, &estado) {
                    falha_fatal = Some(erro);
                } else {
                    atualizar_alvo_overlay(
                        atual,
                        &estado,
                        config_overlay.so_jogo,
                    );
                    // Tempo decorrido visível enquanto os sensores
                    // abrem (pode levar dezenas de segundos na 1ª vez).
                    if atual.quer_sensores
                        && !atual.prazos.primeiro_quadro_recebido()
                        && atual.ultimo_aviso_progresso.elapsed()
                            >= Duration::from_secs(1)
                    {
                        definir(
                            &estado,
                            EstadoSensores::Ativando,
                            format!(
                                "abrindo os sensores… {}s — {}",
                                atual.prazos.decorrido_ms(atual.agora_ms())
                                    / 1000,
                                atual.ultima_etapa
                            ),
                        );
                        atual.ultimo_aviso_progresso = Instant::now();
                    }

                    let agora = atual.agora_ms();
                    let expirado = if atual.quer_sensores && atual.ola_recebido {
                        atual.prazos.expirado(agora)
                    } else {
                        None
                    };
                    let silencio_overlay = if atual.ola_recebido {
                        agora.saturating_sub(atual.ultimo_sinal_overlay_ms)
                    } else {
                        0
                    };
                    let silencio_geral = if atual.ola_recebido {
                        agora.saturating_sub(atual.ultimo_sinal_ms)
                    } else {
                        0
                    };
                    let codigo_morte = processo_terminou(atual.processo);
                    let acoes = decidir_falhas(
                        atual.quer_sensores,
                        expirado.is_some(),
                        atual.tentativas_sensores,
                        atual.quer_overlay,
                        silencio_overlay,
                        atual.tentativas_overlay,
                        silencio_geral,
                        codigo_morte.is_some(),
                    );

                    if acoes.matar_sessao {
                        falha_fatal = Some(match codigo_morte {
                            Some(codigo) => format!(
                                "o componente elevado fechou sozinho \
                                 (código {codigo})."
                            ),
                            None => format!(
                                "o componente parou de responder por \
                                 completo ({} segundos sem nenhum sinal).",
                                SILENCIO_GERAL_MS / 1000
                            ),
                        });
                    }

                    // --- Canal sensores: reinicia só ele ---
                    if acoes.reiniciar_sensores {
                        atual.tentativas_sensores += 1;
                        let tentativa = atual.tentativas_sensores;
                        let ultimo = atual
                            .ultimo_quadro_sensores_ms
                            .map(|t| {
                                format!("{}s", agora.saturating_sub(t) / 1000)
                            })
                            .unwrap_or_else(|| "nunca".into());
                        crate::log(&format!(
                            "sensores pararam (último quadro há {ultimo}, \
                             etapa: {}); reiniciando só os sensores \
                             (tentativa {tentativa}/{MAX_REINICIOS_CANAL}); \
                             overlay continua",
                            atual.ultima_etapa
                        ));
                        escrever_pipe(
                            atual.pipe_comandos,
                            COMANDO_FAN_AUTO_TODOS.as_bytes(),
                        );
                        escrever_pipe(
                            atual.pipe_comandos,
                            b"{\"cmd\":\"reiniciar_sensores\"}\n",
                        );
                        atual.prazos = PrazosSensores::novo(agora);
                        atual.ultima_etapa =
                            "reiniciando os sensores".into();
                        definir(
                            &estado,
                            EstadoSensores::Ativando,
                            format!(
                                "os sensores pararam de responder; \
                                 reiniciando só os sensores (tentativa \
                                 {tentativa}/{MAX_REINICIOS_CANAL}) — o \
                                 overlay continua."
                            ),
                        );
                    } else if acoes.erro_final_sensores {
                        let trecho =
                            std::fs::read_to_string(crate::caminho_log())
                                .map(|log| trecho_log_sensores(&log, 6))
                                .unwrap_or_default();
                        let mensagem = mensagem_erro_diagnostico(
                            "os sensores pararam de responder e não \
                             voltaram após os reinícios automáticos. \
                             O overlay continua funcionando.",
                            &atual.ultima_etapa.clone(),
                            &trecho,
                        );
                        crate::log(
                            "sensores em erro final; overlay continua",
                        );
                        escrever_pipe(
                            atual.pipe_comandos,
                            COMANDO_FAN_AUTO_TODOS.as_bytes(),
                        );
                        escrever_pipe(
                            atual.pipe_comandos,
                            b"{\"cmd\":\"sensores\",\"ligado\":false}\n",
                        );
                        atual.quer_sensores = false;
                        atual.tentativas_sensores = 0;
                        quer_sensores = false;
                        definir(&estado, EstadoSensores::Erro, mensagem);
                    }

                    // --- Canal overlay: reinicia só ele ---
                    if acoes.reiniciar_overlay {
                        atual.tentativas_overlay += 1;
                        let tentativa = atual.tentativas_overlay;
                        crate::log(&format!(
                            "overlay parou ({}s sem sinal); reiniciando \
                             só a captura de quadros (tentativa \
                             {tentativa}/{MAX_REINICIOS_CANAL}); sensores \
                             continuam",
                            silencio_overlay / 1000
                        ));
                        escrever_pipe(
                            atual.pipe_comandos,
                            b"{\"cmd\":\"reiniciar_overlay\"}\n",
                        );
                        // Carência para a captura subir de novo.
                        atual.ultimo_sinal_overlay_ms = agora;
                        definir_overlay(
                            &estado,
                            crate::overlay::EstadoOverlay::Ativando,
                            format!(
                                "a captura de quadros parou; reiniciando \
                                 só o overlay (tentativa \
                                 {tentativa}/{MAX_REINICIOS_CANAL}) — os \
                                 sensores continuam."
                            ),
                        );
                    } else if acoes.erro_final_overlay {
                        let trecho =
                            std::fs::read_to_string(crate::caminho_log())
                                .map(|log| trecho_log_sensores(&log, 6))
                                .unwrap_or_default();
                        let mensagem = mensagem_erro_diagnostico(
                            "o overlay parou de responder e não voltou \
                             após os reinícios automáticos. Os sensores \
                             continuam funcionando.",
                            "captura de quadros (PresentMon)",
                            &trecho,
                        );
                        crate::log(
                            "overlay em erro final; sensores continuam",
                        );
                        escrever_pipe(
                            atual.pipe_comandos,
                            b"{\"cmd\":\"overlay\",\"ligado\":false}\n",
                        );
                        atual.quer_overlay = false;
                        atual.tentativas_overlay = 0;
                        atual.alvo = None;
                        atual.alvo_enviado = None;
                        quer_overlay = false;
                        definir_overlay(
                            &estado,
                            crate::overlay::EstadoOverlay::Erro,
                            mensagem,
                        );
                        if let Ok(mut comp) = estado.lock() {
                            comp.overlay.captura_ativa = false;
                            if let Some(captura) = comp.captura.as_mut() {
                                captura.cancelar();
                            }
                        }
                    }
                }
                if let Some(erro) = falha_fatal {
                    // Diagnóstico com evidência: etapa + últimas
                    // linhas [sensores]/[overlay] do log, na tela.
                    let etapa = atual.ultima_etapa.clone();
                    let decorrido = atual.inicio.elapsed().as_secs();
                    let trecho = std::fs::read_to_string(crate::caminho_log())
                        .map(|log| trecho_log_sensores(&log, 6))
                        .unwrap_or_default();
                    crate::log(&format!(
                        "sessão do componente encerrada após {decorrido}s; \
                         etapa: {etapa}; motivo: {erro}"
                    ));
                    let mensagem =
                        mensagem_erro_diagnostico(&erro, &etapa, &trecho);
                    let tinha_sensores = atual.quer_sensores;
                    let tinha_overlay = atual.quer_overlay;
                    if let Some(mut atual) = sessao.take() {
                        atual.fechar(false);
                    }
                    quer_sensores = false;
                    quer_overlay = false;
                    if tinha_sensores {
                        definir(
                            &estado,
                            EstadoSensores::Erro,
                            mensagem.clone(),
                        );
                    }
                    if tinha_overlay {
                        definir_overlay(
                            &estado,
                            crate::overlay::EstadoOverlay::Erro,
                            mensagem,
                        );
                    }
                    if let Ok(mut comp) = estado.lock() {
                        comp.overlay.captura_ativa = false;
                        if let Some(captura) = comp.captura.as_mut() {
                            captura.cancelar();
                        }
                    }
                }
            }
        }
    }

    // Mantém Read/Write importados para o futuro sem warning.
    #[allow(dead_code)]
    fn _marcador(_: &dyn Read, _: &dyn Write) {}
}

#[cfg(test)]
mod testes {
    use super::*;

    fn quadro_exemplo() -> Quadro {
        validar_quadro(
            r#"{"tipo":"sensores","seq":7,"hardware":[
              {"nome":"AMD Ryzen 5 7600","tipo":"Cpu","id":"/amdcpu/0","sensores":[
                {"nome":"Core #1","tipo":"Temperature","valor":61.5,"min":40,"max":80},
                {"nome":"CPU Package","tipo":"Temperature","valor":64.0,"min":42,"max":85},
                {"nome":"CPU Package","tipo":"Power","valor":88.2,"min":20,"max":110},
                {"nome":"Fan Control","tipo":"Control","valor":50,"min":0,"max":100},
                {"nome":"Maluco","tipo":"Temperature","valor":9999,"min":null,"max":null}
              ]},
              {"nome":"Nuvoton NCT6701D","tipo":"SuperIO","id":"/lpc/nct6701d","sensores":[
                {"nome":"CPU Fan","tipo":"Fan","valor":1230,"min":900,"max":2100},
                {"nome":"+12V","tipo":"Voltage","valor":12.1,"min":11.9,"max":12.2}
              ]}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn quadro_valido_e_limpo() {
        let quadro = quadro_exemplo();
        assert_eq!(quadro.seq, 7);
        assert_eq!(quadro.hardware.len(), 2);
        // Control fora da árvore (vai em controles), valor maluco vira None.
        let cpu = &quadro.hardware[0];
        assert_eq!(cpu.sensores.len(), 4);
        assert!(cpu.sensores.iter().all(|s| s.tipo != "Control"));
        assert_eq!(cpu.sensores[3].valor, None);
        assert_eq!(selecionar_temp_cpu(&quadro), Some(64.0));
        assert_eq!(selecionar_potencia_cpu(&quadro), Some(88.2));
    }

    #[test]
    fn estatisticas_min_max_media_e_destaque() {
        let mut stats = EstatisticasSensores::nova();
        let mut quadro = quadro_exemplo();
        // Primeira amostra: min=max=média=valor, sem destaque.
        stats.registrar_quadro(&mut quadro);
        let pacote = &quadro.hardware[0].sensores[1];
        assert_eq!(pacote.min, Some(64.0));
        assert_eq!(pacote.max, Some(64.0));
        assert_eq!(pacote.media, Some(64.0));
        assert!(!pacote.novo_min && !pacote.novo_max);
        // Sensor sem leitura numérica não inventa estatística.
        let maluco = &quadro.hardware[0].sensores[3];
        assert_eq!(maluco.min, None);
        assert_eq!(maluco.media, None);
        // Sobe: novo máximo destacado, média simples da sessão.
        quadro.hardware[0].sensores[1].valor = Some(80.0);
        stats.registrar_quadro(&mut quadro);
        let pacote = &quadro.hardware[0].sensores[1];
        assert_eq!(pacote.min, Some(64.0));
        assert_eq!(pacote.max, Some(80.0));
        assert_eq!(pacote.media, Some(72.0));
        assert!(pacote.novo_max && !pacote.novo_min);
        // Desce abaixo do mínimo: novo mínimo destacado.
        quadro.hardware[0].sensores[1].valor = Some(50.0);
        stats.registrar_quadro(&mut quadro);
        let pacote = &quadro.hardware[0].sensores[1];
        assert_eq!(pacote.min, Some(50.0));
        assert_eq!(pacote.max, Some(80.0));
        assert!((pacote.media.unwrap() - 194.0 / 3.0).abs() < 1e-9);
        assert!(pacote.novo_min && !pacote.novo_max);
        // Valor dentro da faixa não destaca.
        quadro.hardware[0].sensores[1].valor = Some(60.0);
        stats.registrar_quadro(&mut quadro);
        let pacote = &quadro.hardware[0].sensores[1];
        assert!(!pacote.novo_min && !pacote.novo_max);
    }

    #[test]
    fn estatisticas_zerar_recomeca_e_nomes_iguais_nao_misturam() {
        let mut stats = EstatisticasSensores::nova();
        let mut quadro = validar_quadro(
            r#"{"tipo":"sensores","seq":1,"hardware":[
              {"nome":"Placa","tipo":"SuperIO","id":"/lpc/0","sensores":[
                {"nome":"Temperature #1","tipo":"Temperature","valor":40},
                {"nome":"Temperature #1","tipo":"Temperature","valor":90}
              ]}]}"#,
        )
        .unwrap();
        stats.registrar_quadro(&mut quadro);
        assert_eq!(stats.quantos(), 2);
        assert_eq!(quadro.hardware[0].sensores[0].media, Some(40.0));
        assert_eq!(quadro.hardware[0].sensores[1].media, Some(90.0));
        // Zerar: próxima amostra é a primeira de novo.
        stats.zerar();
        assert_eq!(stats.quantos(), 0);
        quadro.hardware[0].sensores[0].valor = Some(55.0);
        stats.registrar_quadro(&mut quadro);
        let primeiro = &quadro.hardware[0].sensores[0];
        assert_eq!(primeiro.min, Some(55.0));
        assert_eq!(primeiro.max, Some(55.0));
        assert_eq!(primeiro.media, Some(55.0));
        assert!(!primeiro.novo_min && !primeiro.novo_max);
    }

    #[test]
    fn puladas_validadas_e_aviso_nomeia() {
        // Quadro parcial do notebook: Storage pendurou, foi para
        // a quarentena e vem nomeada; o resto segue no quadro.
        let quadro = validar_quadro(
            r#"{"tipo":"sensores","seq":1,"hardware":[
              {"nome":"Intel Core","tipo":"Cpu","id":"/intelcpu/0","sensores":[
                {"nome":"CPU Package","tipo":"Temperature","valor":55.0,"min":40,"max":70}
              ]}
            ],"puladas":[
              {"nome":"SSSTC CL1-4D256","tipo":"Storage"},
              {"nome":"SSSTC CL1-4D256","tipo":"Storage"},
              {"nome":"","tipo":"Storage"},
              {"nome":"Sem tipo"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(quadro.hardware.len(), 1);
        assert_eq!(
            quadro.puladas,
            vec![HardwarePulado {
                nome: "SSSTC CL1-4D256".into(),
                tipo: "Storage".into(),
            }]
        );
        let aviso = aviso_puladas(&quadro.puladas).unwrap();
        assert!(aviso.contains("SSSTC CL1-4D256 (Storage)"));
        assert!(aviso.contains("foi pulada nesta sessão"));
        // Quadro antigo sem "puladas" continua válido, sem aviso.
        let antigo = quadro_exemplo();
        assert!(antigo.puladas.is_empty());
        assert_eq!(aviso_puladas(&antigo.puladas), None);
        // Excesso de puladas é cortado no teto, não derruba o quadro.
        let muitas = (0..MAX_HARDWARE + 10)
            .map(|i| format!(r#"{{"nome":"HW{i}","tipo":"Storage"}}"#))
            .collect::<Vec<_>>()
            .join(",");
        let quadro = validar_quadro(&format!(
            r#"{{"tipo":"sensores","seq":2,"hardware":[],"puladas":[{muitas}]}}"#
        ))
        .unwrap();
        assert_eq!(quadro.puladas.len(), MAX_HARDWARE);
    }

    #[test]
    fn lote_de_quadros_validado() {
        let lote = validar_lote_quadros(
            r#"{"tipo":"quadros","quadros":[
              ["Jogo.exe",4242,16.667,16.7,"Hardware: Independent Flip"],
              ["Jogo.exe",4242,8.333,null,""],
              ["Maluco.exe",0,16.0,null,""],
              ["Maluco.exe",7,99999,null,""],
              ["",7,16.0,null,""]
            ]}"#,
        )
        .unwrap();
        assert_eq!(lote.len(), 2);
        assert_eq!(lote[0].pid, 4242);
        assert_eq!(lote[1].exibido_ms, None);
        assert!(validar_lote_quadros(r#"{"tipo":"sensores"}"#).is_none());
        assert!(validar_lote_quadros("lixo").is_none());
    }

    #[test]
    fn quadro_recusado() {
        assert!(validar_quadro("não é json").is_err());
        assert!(validar_quadro(r#"{"tipo":"outra","hardware":[]}"#).is_err());
        assert!(validar_quadro(&"x".repeat(MAX_QUADRO_BYTES + 1)).is_err());
        // Sem CPU = sem temperatura inventada.
        let vazio = validar_quadro(r#"{"tipo":"sensores","seq":1,"hardware":[]}"#).unwrap();
        assert_eq!(selecionar_temp_cpu(&vazio), None);
    }

    #[test]
    fn temp_cpu_sem_package_usa_maior_nucleo() {
        let quadro = validar_quadro(
            r#"{"tipo":"sensores","seq":1,"hardware":[
              {"nome":"Intel Core i5","tipo":"Cpu","id":"/intelcpu/0","sensores":[
                {"nome":"CPU Core #1","tipo":"Temperature","valor":55,"min":null,"max":null},
                {"nome":"CPU Core #2","tipo":"Temperature","valor":63,"min":null,"max":null}
              ]}]}"#,
        )
        .unwrap();
        assert_eq!(selecionar_temp_cpu(&quadro), Some(63.0));
    }

    #[test]
    fn linhas_completas_preservam_resto_parcial() {
        let mut buffer = b"{\"a\":1}\n{\"b\":2}\r\n{\"c\":".to_vec();
        let linhas = dividir_linhas_completas(&mut buffer);
        assert_eq!(linhas, vec!["{\"a\":1}", "{\"b\":2}"]);
        assert_eq!(buffer, b"{\"c\":".to_vec());
        // Pedaço seguinte completa a linha pendente.
        buffer.extend_from_slice(b"3}\n\n");
        let linhas = dividir_linhas_completas(&mut buffer);
        assert_eq!(linhas, vec!["{\"c\":3}"]);
        assert!(buffer.is_empty());
        // Sem quebra de linha, nada sai e nada se perde.
        let mut buffer = b"sem fim".to_vec();
        assert!(dividir_linhas_completas(&mut buffer).is_empty());
        assert_eq!(buffer, b"sem fim".to_vec());
    }

    #[test]
    fn ola_exige_token() {
        let ok = validar_ola(
            r#"{"tipo":"ola","token":"abc123","versao":"0.2.1","pid":42}"#,
            "abc123",
        )
        .unwrap();
        assert_eq!(ok, 42);
        assert!(validar_ola(
            r#"{"tipo":"ola","token":"errado","pid":42}"#,
            "abc123"
        )
        .is_err());
        assert!(validar_ola(r#"{"tipo":"sensores"}"#, "abc123").is_err());
    }

    #[test]
    fn estados_e_minmax() {
        use EstadoSensores::*;
        assert!(Desligado.pode_ir_para(&AguardandoUac));
        assert!(AguardandoUac.pode_ir_para(&Ativando));
        assert!(Ativando.pode_ir_para(&Ativo));
        assert!(Ativo.pode_ir_para(&Desligado));
        assert!(!Desligado.pode_ir_para(&Ativo));
        let mut mm = MinMax::default();
        mm.registrar(None);
        mm.registrar(Some(60.0));
        mm.registrar(Some(45.0));
        mm.registrar(Some(f64::NAN));
        assert_eq!(mm.min, Some(45.0));
        assert_eq!(mm.max, Some(60.0));
    }

    #[test]
    fn abertura_lenta_nao_expira_antes_do_prazo() {
        // Regressão da 0.2.0: Open() passando de 8 s matava o sidecar.
        let mut prazos = PrazosSensores::novo(0);
        prazos.registrar_estado(2_000);
        prazos.registrar_estado(20_000);
        assert_eq!(prazos.expirado(30_000), None);
        assert_eq!(prazos.expirado(PRAZO_INICIALIZACAO_MS), None);
        // Estado renova o sinal, mas não estende o teto de abertura.
        prazos.registrar_estado(PRAZO_INICIALIZACAO_MS);
        assert_eq!(
            prazos.expirado(PRAZO_INICIALIZACAO_MS + 1),
            Some(MotivoExpiracao::Inicializacao)
        );
    }

    #[test]
    fn heartbeat_so_depois_do_primeiro_quadro() {
        let mut prazos = PrazosSensores::novo(0);
        prazos.registrar_quadro(45_000);
        assert!(prazos.primeiro_quadro_recebido());
        assert_eq!(prazos.expirado(45_000 + HEARTBEAT_MS), None);
        // Estado também é sinal de vida depois de ativo.
        prazos.registrar_estado(55_000);
        assert_eq!(prazos.expirado(55_000 + HEARTBEAT_MS), None);
        assert_eq!(
            prazos.expirado(55_000 + HEARTBEAT_MS + 1),
            Some(MotivoExpiracao::Heartbeat)
        );
        // Quadro novo renova de novo.
        prazos.registrar_quadro(80_000);
        assert_eq!(prazos.expirado(80_000 + HEARTBEAT_MS), None);
    }

    #[test]
    fn estado_e_diagnostico_limpos() {
        assert_eq!(
            texto_estado(r#"{"tipo":"estado","texto":"abrindo… (3s)"}"#),
            Some("abrindo… (3s)".to_string())
        );
        assert_eq!(texto_estado(r#"{"tipo":"sensores"}"#), None);
        assert_eq!(texto_estado("não é json"), None);
        let log = "[x] outra coisa\n\
                   [28/12/2026 08:08:01] [sensores] sidecar iniciado\n\
                   [28/12/2026 08:08:02] [sensores] abrindo o motor\n\
                   [28/12/2026 08:08:10] [sensores] ainda abrindo\n";
        let trecho = trecho_log_sensores(log, 2);
        assert!(!trecho.contains("sidecar iniciado"));
        assert!(trecho.contains("ainda abrindo"));
        let mensagem = mensagem_erro_diagnostico(
            "os sensores não abriram em 90 segundos.",
            "abrindo o motor",
            &trecho,
        );
        assert!(mensagem.contains("Etapa em que parou: abrindo o motor"));
        assert!(mensagem.contains("Últimas linhas do log:"));
        assert!(mensagem.contains("print desta página"));
    }

    #[test]
    fn prioridade_sensores_antes_dos_quadros() {
        // Regressão da 0.3.0: inundação de lotes de quadros de
        // todos os processos atrasava o quadro de sensores até o
        // heartbeat matar a sessão inteira.
        let mut linhas = Vec::new();
        for i in 0..10 {
            linhas.push(format!(
                "{{\"tipo\":\"quadros\",\"quadros\":[[\"Jogo.exe\",1,16.0,null,\"\"]]}}"
            ));
            let _ = i;
        }
        linhas.push(
            "{\"tipo\":\"sensores\",\"seq\":9,\"hardware\":[]}".to_string(),
        );
        linhas.push(
            "{\"tipo\":\"candidatos\",\"lista\":[[\"Jogo.exe\",1,60]]}"
                .to_string(),
        );
        let (altas, lotes, descartados) = priorizar_linhas(linhas);
        assert_eq!(altas.len(), 2);
        assert!(altas[0].contains("\"sensores\""));
        assert_eq!(lotes.len(), MAX_LOTES_QUADROS_CICLO);
        assert_eq!(descartados, 10 - MAX_LOTES_QUADROS_CICLO);
    }

    #[test]
    fn candidatos_validados_e_limitados() {
        let candidatos = validar_candidatos(
            r#"{"tipo":"candidatos","lista":[
              ["PathOfExile.exe",4242,120],
              ["dwm.exe",100,60],
              ["Maluco.exe",0,10],
              ["",7,10]
            ]}"#,
        )
        .unwrap();
        assert_eq!(candidatos.len(), 2);
        assert_eq!(candidatos[0].1, 4242);
        assert!(validar_candidatos(r#"{"tipo":"quadros"}"#).is_none());
        assert!(validar_candidatos("lixo").is_none());
    }

    #[test]
    fn falhas_independentes_por_canal() {
        // Sensores expirados com overlay saudável: reinicia só os
        // sensores, sessão vive (era o caso do print da 0.3.0).
        let acoes = decidir_falhas(true, true, 0, true, 0, 0, 0, false);
        assert!(acoes.reiniciar_sensores);
        assert!(!acoes.matar_sessao);
        assert!(!acoes.reiniciar_overlay);
        // Overlay parado com sensores saudáveis: só o overlay.
        let acoes = decidir_falhas(
            true,
            false,
            0,
            true,
            HEARTBEAT_MS + 1,
            0,
            0,
            false,
        );
        assert!(acoes.reiniciar_overlay);
        assert!(!acoes.matar_sessao);
        assert!(!acoes.reiniciar_sensores);
        // Teto de tentativas: erro final só daquele canal.
        let acoes = decidir_falhas(
            true,
            true,
            MAX_REINICIOS_CANAL,
            true,
            0,
            0,
            0,
            false,
        );
        assert!(acoes.erro_final_sensores);
        assert!(!acoes.matar_sessao);
        // Silêncio geral ou processo morto: aí sim a sessão morre.
        let acoes = decidir_falhas(
            true,
            true,
            0,
            true,
            HEARTBEAT_MS + 1,
            0,
            SILENCIO_GERAL_MS + 1,
            false,
        );
        assert!(acoes.matar_sessao);
        let acoes = decidir_falhas(false, false, 0, true, 0, 0, 0, true);
        assert!(acoes.matar_sessao);
        // Tudo saudável: nenhuma ação.
        assert_eq!(
            decidir_falhas(true, false, 0, true, 1000, 0, 1000, false),
            AcoesFalha::default()
        );
    }

    #[test]
    fn faixas() {
        assert!(faixa_valida("Temperature", 64.0));
        assert!(!faixa_valida("Temperature", 9999.0));
        assert!(faixa_valida("Fan", 0.0)); // fan parada é leitura válida
        assert!(!faixa_valida("Fan", -1.0));
        assert!(!faixa_valida("Control", 50.0));
    }
    #[test]
    fn controles_de_fan_validados_e_rpm_casado() {
        let quadro = validar_quadro(
            r#"{"tipo":"sensores","seq":3,"hardware":[
              {"nome":"Nuvoton NCT6701D","tipo":"SuperIO","id":"/lpc/nct6701d","sensores":[
                {"nome":"Fan #1","tipo":"Fan","valor":1230,"min":900,"max":2100},
                {"nome":"Fan #2","tipo":"Fan","valor":800,"min":0,"max":1500}
              ]},
              {"nome":"NVIDIA GeForce RTX 5060","tipo":"GpuNvidia","id":"/gpu-nvidia/0","sensores":[
                {"nome":"GPU Fan","tipo":"Fan","valor":1500,"min":0,"max":3000}
              ]}
            ],"controles":[
              {"id":"/lpc/nct6701d|/lpc/nct6701d/control/0","nome":"Fan Control #1",
               "hardware":"Nuvoton NCT6701D","hardware_id":"/lpc/nct6701d",
               "tipo_hardware":"SuperIO","percentual":45,"min":0,"max":100,
               "modo":"manual","escolhido":45,"failsafe":false},
              {"id":"/lpc/nct6701d|/lpc/nct6701d/control/1","nome":"Fan Control #2",
               "hardware":"Nuvoton NCT6701D","hardware_id":"/lpc/nct6701d",
               "tipo_hardware":"SuperIO","percentual":null,"min":0,"max":100,
               "modo":"automatico","escolhido":null,"failsafe":false},
              {"id":"/gpu-nvidia/0|/gpu-nvidia/0/control/0","nome":"GPU Fan Control",
               "hardware":"NVIDIA GeForce RTX 5060","hardware_id":"/gpu-nvidia/0",
               "tipo_hardware":"GpuNvidia","percentual":150,"min":null,"max":null,
               "modo":"estranho","escolhido":null,"failsafe":true},
              {"id":"/lpc/nct6701d|/lpc/nct6701d/control/0","nome":"Duplicado",
               "hardware":"Nuvoton NCT6701D","hardware_id":"/lpc/nct6701d",
               "tipo_hardware":"SuperIO","percentual":10,"min":0,"max":100,
               "modo":"manual","escolhido":10,"failsafe":false},
              {"id":"","nome":"Sem id","hardware":"X","hardware_id":"",
               "tipo_hardware":"","percentual":10,"min":0,"max":100,
               "modo":"manual","escolhido":10,"failsafe":false}
            ]}"#,
        )
        .unwrap();
        // Duplicado e sem id fora; resto limpo e limitado.
        assert_eq!(quadro.controles.len(), 3);
        let cpu_fan = &quadro.controles[0];
        assert_eq!(cpu_fan.modo, "manual");
        assert_eq!(cpu_fan.escolhido, Some(45.0));
        // "Fan Control #1" casa com "Fan #1" do mesmo hardware.
        assert_eq!(cpu_fan.rpm, Some(1230.0));
        assert_eq!(quadro.controles[1].rpm, Some(800.0));
        let gpu = &quadro.controles[2];
        // Percentual maluco vira None, modo estranho vira indefinido.
        assert_eq!(gpu.percentual, None);
        assert_eq!(gpu.modo, "indefinido");
        assert!(gpu.failsafe);
        // Único fan + único controle na GPU: casa mesmo sem número.
        assert_eq!(gpu.rpm, Some(1500.0));
        // Quadro antigo sem "controles": lista vazia, sem erro.
        assert!(quadro_exemplo().controles.is_empty());
    }

    #[test]
    fn rpm_sem_casamento_seguro_fica_none() {
        // Dois fans, controle sem número: ambíguo, não inventa.
        let quadro = validar_quadro(
            r#"{"tipo":"sensores","seq":1,"hardware":[
              {"nome":"SuperIO X","tipo":"SuperIO","id":"/lpc/x","sensores":[
                {"nome":"Fan #1","tipo":"Fan","valor":1000,"min":null,"max":null},
                {"nome":"Fan #2","tipo":"Fan","valor":900,"min":null,"max":null}
              ]}
            ],"controles":[
              {"id":"/lpc/x|/lpc/x/control/0","nome":"Fan Control",
               "hardware":"SuperIO X","hardware_id":"/lpc/x",
               "tipo_hardware":"SuperIO","percentual":50,"min":0,"max":100,
               "modo":"automatico","escolhido":null,"failsafe":false}
            ]}"#,
        )
        .unwrap();
        assert_eq!(quadro.controles[0].rpm, None);
    }

    #[test]
    fn piso_de_seguranca_e_comandos_de_fan() {
        assert_eq!(validar_percentual_fan(50.0, false), Ok(50.0));
        assert_eq!(validar_percentual_fan(20.0, false), Ok(20.0));
        // Abaixo do piso sem a marca explícita: recusado.
        assert!(validar_percentual_fan(19.0, false).is_err());
        assert!(validar_percentual_fan(0.0, false).is_err());
        // Com a marca, até 0% é escolha dele.
        assert_eq!(validar_percentual_fan(0.0, true), Ok(0.0));
        assert_eq!(validar_percentual_fan(10.0, true), Ok(10.0));
        // Fora da faixa/não finito: sempre recusado.
        assert!(validar_percentual_fan(101.0, true).is_err());
        assert!(validar_percentual_fan(-1.0, true).is_err());
        assert!(validar_percentual_fan(f64::NAN, true).is_err());

        let comando = montar_comando_fan("/lpc/x|/lpc/x/control/0", 50.0, false)
            .unwrap();
        let bruto: serde_json::Value =
            serde_json::from_str(comando.trim()).unwrap();
        assert_eq!(bruto["cmd"], "fan");
        assert_eq!(bruto["id"], "/lpc/x|/lpc/x/control/0");
        assert_eq!(bruto["percentual"], 50);
        assert!(comando.ends_with('\n'));
        assert!(montar_comando_fan("", 50.0, false).is_err());
        assert!(montar_comando_fan("/lpc/x|/c/0", 5.0, false).is_err());

        let auto = montar_comando_fan_auto("/lpc/x|/lpc/x/control/0").unwrap();
        let bruto: serde_json::Value =
            serde_json::from_str(auto.trim()).unwrap();
        assert_eq!(bruto["cmd"], "fan-auto");
        assert!(montar_comando_fan_auto("").is_err());
        let todos: serde_json::Value =
            serde_json::from_str(COMANDO_FAN_AUTO_TODOS.trim()).unwrap();
        assert_eq!(todos["cmd"], "fan-auto-todos");
    }

    #[test]
    fn failsafe_termico_sobe_e_volta() {
        use AcaoFailsafeFan::*;
        // Manual abaixo de 100% e temperatura crítica: sobe.
        assert_eq!(decidir_failsafe_fan(Some(96.0), Some(40.0), false), SubirPara100);
        assert_eq!(decidir_failsafe_fan(Some(95.0), Some(40.0), false), Nada);
        // Já em failsafe: segura até esfriar abaixo de 90.
        assert_eq!(decidir_failsafe_fan(Some(94.0), Some(40.0), true), Nada);
        assert_eq!(decidir_failsafe_fan(Some(89.0), Some(40.0), true), VoltarAoEscolhido);
        // Sem leitura ou sem manual: não inventa.
        assert_eq!(decidir_failsafe_fan(None, Some(40.0), false), Nada);
        assert_eq!(decidir_failsafe_fan(Some(99.0), None, false), Nada);
        // Manual já em 100%: nada a fazer.
        assert_eq!(decidir_failsafe_fan(Some(99.0), Some(100.0), false), Nada);
        assert_eq!(decidir_failsafe_fan(Some(f64::NAN), Some(40.0), false), Nada);
    }

    #[test]
    fn mensagem_de_fan_do_sidecar() {
        let (ok, texto) = mensagem_fan(
            r#"{"tipo":"fan","estado":"ok","texto":"Fan #1 em 50% (manual)."}"#,
        )
        .unwrap();
        assert!(ok);
        assert!(texto.contains("50%"));
        let (ok, _) = mensagem_fan(
            r#"{"tipo":"fan","estado":"erro","texto":"controle não existe"}"#,
        )
        .unwrap();
        assert!(!ok);
        assert!(mensagem_fan(r#"{"tipo":"estado","texto":"x"}"#).is_none());
        assert!(mensagem_fan("lixo").is_none());
    }

}
