//! Atualização automática (0.5.0) via GitHub Releases — mesmo
//! desenho dos outros programas do Leandro (Muse Browser/
//! Compactador): verifica ao abrir e a cada 6 h, baixa em segundo
//! plano, confere o SHA-256 contra o arquivo `.sha256` da release
//! e só aplica no clique dele ("Reiniciar para atualizar").
//! Nunca aplica sozinho, nunca fecha forçado.
//!
//! É a ÚNICA chamada de rede do programa (consulta pública à API
//! do GitHub, sem token, sem telemetria) e pode ser desligada em
//! Configurações. Enquanto o repositório não existir/sem rede, a
//! verificação só registra no log e segue — sem popup de erro.
//!
//! Repositório alvo: github.com/joseleandro200500-png/LastroRust
//! Assets esperados em cada release (tag `vX.Y.Z`):
//! `LastroRust-Instalador.exe` + `LastroRust-Instalador.exe.sha256`
//! e `LastroRust.exe` + `LastroRust.exe.sha256` (ver
//! `publicar-release.ps1` na raiz do código-fonte).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const REPOSITORIO: &str = "joseleandro200500-png/LastroRust";
pub const INTERVALO_VERIFICACAO_SEG: u64 = 6 * 3600;
/// Espera depois de abrir antes da primeira verificação (a janela
/// sobe primeiro; atualizar nunca trava a abertura).
pub const ATRASO_INICIAL_SEG: u64 = 12;

pub const ASSET_INSTALADOR: &str = "LastroRust-Instalador.exe";
pub const ASSET_PORTATIL: &str = "LastroRust.exe";

/// Hosts aceitos em qualquer salto de redirecionamento do download
/// (GitHub serve o asset via CDN própria). Qualquer outro host é
/// recusado, mesmo vindo da API.
pub const HOSTS_PERMITIDOS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

// ---------------------------------------------------------------------
// Lógica pura (testável em qualquer sistema)
// ---------------------------------------------------------------------

/// "v0.5.0" / "0.5" -> [0, 5, 0] / [0, 5]. Pré-lançamento ("-beta")
/// fica de fora do núcleo; quem compara trata à parte.
pub fn analisar_versao(texto: &str) -> Option<Vec<u64>> {
    let texto = texto.trim().trim_start_matches(['v', 'V']);
    let nucleo = texto.split('-').next().unwrap_or("");
    if nucleo.is_empty() {
        return None;
    }
    let mut partes = Vec::new();
    for parte in nucleo.split('.') {
        if parte.is_empty() || !parte.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        partes.push(parte.parse::<u64>().ok()?);
    }
    Some(partes)
}

fn eh_pre_lancamento(versao: &str) -> bool {
    versao.trim().trim_start_matches(['v', 'V']).contains('-')
}

/// Verdadeiro só quando a candidata é estritamente maior que a
/// atual (componente faltando conta zero). Versão igual/menor ou
/// ilegível nunca oferece atualização — sem downgrade.
pub fn versao_mais_nova(candidata: &str, atual: &str) -> bool {
    let (Some(candidata_partes), Some(atual_partes)) =
        (analisar_versao(candidata), analisar_versao(atual))
    else {
        return false;
    };
    let tamanho = candidata_partes.len().max(atual_partes.len());
    for i in 0..tamanho {
        let a = candidata_partes.get(i).copied().unwrap_or(0);
        let b = atual_partes.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    // Núcleo igual: release final é mais nova que pré-lançamento.
    !eh_pre_lancamento(candidata) && eh_pre_lancamento(atual)
}

/// Versão de exibição a partir da tag ("v0.5.0" -> "0.5.0").
pub fn versao_da_tag(tag: &str) -> Option<String> {
    analisar_versao(tag)?;
    Some(
        tag.trim()
            .trim_start_matches(['v', 'V'])
            .to_string(),
    )
}

/// Host de uma URL, sem userinfo nem porta (google.com@evil.com é
/// evil.com, não google.com).
pub fn host_da_url(url: &str) -> String {
    let resto = url.split("://").nth(1).unwrap_or(url);
    let autoridade = resto.split(['/', '?', '#']).next().unwrap_or(resto);
    let autoridade = autoridade.rsplit('@').next().unwrap_or(autoridade);
    let host = if let Some(fim) = autoridade
        .strip_prefix('[')
        .and_then(|a| a.find(']'))
    {
        &autoridade[..fim + 2]
    } else {
        autoridade.split(':').next().unwrap_or(autoridade)
    };
    host.trim_start_matches("www.").to_ascii_lowercase()
}

pub fn url_permitida(url: &str) -> bool {
    url.to_ascii_lowercase().starts_with("https://")
        && HOSTS_PERMITIDOS.contains(&host_da_url(url).as_str())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub nome: String,
    pub url: String,
    pub tamanho: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub tag: String,
    pub versao: String,
    pub assets: Vec<Asset>,
}

/// Lê a resposta da API (`/releases/latest`). Rascunho e
/// pré-lançamento são recusados: só release publicada e final.
pub fn analisar_release(json_texto: &str) -> Result<Release, String> {
    let valor: serde_json::Value = serde_json::from_str(json_texto)
        .map_err(|e| format!("resposta do GitHub ilegível: {e}"))?;
    if valor["draft"].as_bool().unwrap_or(false) {
        return Err("a release mais recente ainda é rascunho".into());
    }
    if valor["prerelease"].as_bool().unwrap_or(false) {
        return Err("a release mais recente é pré-lançamento".into());
    }
    let tag = valor["tag_name"]
        .as_str()
        .ok_or("resposta do GitHub sem tag_name")?
        .to_string();
    let versao = versao_da_tag(&tag)
        .ok_or_else(|| format!("tag da release ilegível: {tag}"))?;
    let mut assets = Vec::new();
    if let Some(lista) = valor["assets"].as_array() {
        for item in lista {
            let (Some(nome), Some(url)) = (
                item["name"].as_str(),
                item["browser_download_url"].as_str(),
            ) else {
                continue;
            };
            assets.push(Asset {
                nome: nome.to_string(),
                url: url.to_string(),
                tamanho: item["size"].as_u64().unwrap_or(0),
            });
        }
    }
    Ok(Release {
        tag,
        versao,
        assets,
    })
}

/// Como o programa está rodando agora: instalado na pasta padrão
/// do instalador ou portátil (exe solto em qualquer pasta).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoInstalacao {
    Instalado,
    Portatil,
}

impl ModoInstalacao {
    pub fn asset(&self) -> &'static str {
        match self {
            ModoInstalacao::Instalado => ASSET_INSTALADOR,
            ModoInstalacao::Portatil => ASSET_PORTATIL,
        }
    }
}

/// Detecta o modo pelo caminho do exe: dentro de
/// `%LOCALAPPDATA%\Programs\LastroRust` é instalado; qualquer
/// outro lugar é portátil. Na dúvida (sem LOCALAPPDATA), trata
/// como instalado — o instalador sabe se virar nos dois casos.
pub fn detectar_modo(
    caminho_exe: &str,
    local_appdata: Option<&str>,
) -> ModoInstalacao {
    let Some(local) = local_appdata.filter(|s| !s.trim().is_empty())
    else {
        return ModoInstalacao::Instalado;
    };
    let normalizar = |s: &str| {
        s.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase()
    };
    let pasta_instalacao = format!(
        "{}\\programs\\lastrorust",
        normalizar(local)
    );
    let exe = normalizar(caminho_exe);
    if exe.starts_with(&format!("{pasta_instalacao}\\")) {
        ModoInstalacao::Instalado
    } else {
        ModoInstalacao::Portatil
    }
}

/// Escolhe o asset do modo detectado + o `.sha256` dele. Sem o par
/// completo não há atualização oferecida (hash é obrigatório).
pub fn escolher_assets<'a>(
    release: &'a Release,
    modo: ModoInstalacao,
) -> Result<(&'a Asset, &'a Asset), String> {
    let nome = modo.asset();
    let nome_hash = format!("{nome}.sha256");
    let exe = release
        .assets
        .iter()
        .find(|a| a.nome == nome)
        .ok_or_else(|| {
            format!("a release {} não tem o asset {nome}", release.tag)
        })?;
    let hash = release
        .assets
        .iter()
        .find(|a| a.nome == nome_hash)
        .ok_or_else(|| {
            format!(
                "a release {} não tem o asset {nome_hash} (hash é obrigatório)",
                release.tag
            )
        })?;
    if !url_permitida(&exe.url) || !url_permitida(&hash.url) {
        return Err("asset da release fora dos hosts do GitHub; recusado".into());
    }
    Ok((exe, hash))
}

/// Extrai o hash de um arquivo `.sha256` ("<hash>  nome.exe" ou só
/// o hash). Só aceita 64 hexadecimais.
pub fn analisar_sha256(texto: &str) -> Option<String> {
    let primeiro = texto.split_whitespace().next()?;
    let hash = primeiro.trim().to_ascii_lowercase();
    if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hash)
    } else {
        None
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn hash_confere(bytes: &[u8], esperado: &str) -> bool {
    !esperado.is_empty() && sha256_hex(bytes) == esperado.to_ascii_lowercase()
}

// ---------------------------------------------------------------------
// Estado compartilhado com a janela
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct EstadoAtualizacao {
    /// ocioso | verificando | atualizado | pronta | erro
    pub estado: String,
    pub versao_atual: String,
    /// Versão baixada e conferida, pronta para o clique dele.
    pub versao_pronta: Option<String>,
    pub mensagem: String,
    /// Ele clicou "Depois": o banner some, a página Sobre continua
    /// mostrando que há atualização pronta.
    pub adiada: bool,
    pub ultima_verificacao: Option<String>,
    /// Caminho do arquivo baixado (interno; não vai para a página).
    #[serde(skip)]
    pub caminho_baixado: Option<PathBuf>,
    #[serde(skip)]
    pub modo_baixado: Option<ModoInstalacao>,
}

impl Default for EstadoAtualizacao {
    fn default() -> Self {
        EstadoAtualizacao {
            estado: "ocioso".into(),
            versao_atual: crate::VERSAO.into(),
            versao_pronta: None,
            mensagem: "Ainda não verifiquei nesta sessão.".into(),
            adiada: false,
            ultima_verificacao: None,
            caminho_baixado: None,
            modo_baixado: None,
        }
    }
}

pub type EstadoCompartilhado = Arc<Mutex<EstadoAtualizacao>>;

pub fn novo_estado() -> EstadoCompartilhado {
    Arc::new(Mutex::new(EstadoAtualizacao::default()))
}

fn definir(estado: &EstadoCompartilhado, mutacao: impl FnOnce(&mut EstadoAtualizacao)) {
    if let Ok(mut comp) = estado.lock() {
        mutacao(&mut comp);
    }
}

/// Pasta onde a atualização baixada espera o clique dele.
pub fn pasta_atualizacao() -> PathBuf {
    crate::pasta_dados().join("atualizacao")
}

/// Arquivo de recado do instalador silencioso (sucesso/falha da
/// troca), lido e apagado na abertura seguinte.
pub fn caminho_resultado() -> PathBuf {
    crate::pasta_dados().join("atualizacao-resultado.txt")
}

// ---------------------------------------------------------------------
// Rede + aplicação (só Windows; a lógica pura acima é de todos)
// ---------------------------------------------------------------------

#[cfg(windows)]
mod rede {
    use super::*;

    const LIMITE_API: u64 = 1024 * 1024;
    const LIMITE_HASH: u64 = 4096;
    const LIMITE_EXE: u64 = 64 * 1024 * 1024;

    /// GET HTTPS com redirecionamento manual, revalidando a lista
    /// de hosts a cada salto e com teto de tamanho. Só roda em
    /// thread de fundo.
    fn baixar(url: &str, limite: u64, timeout_corpo_seg: u64) -> Result<Vec<u8>, String> {
        let agente: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(10)))
            .timeout_recv_response(Some(std::time::Duration::from_secs(20)))
            .timeout_recv_body(Some(std::time::Duration::from_secs(timeout_corpo_seg)))
            .max_redirects(0)
            .build()
            .into();
        let mut atual = url.to_string();
        for _ in 0..=5 {
            if !url_permitida(&atual) {
                return Err(format!(
                    "endereço recusado por segurança ({})",
                    host_da_url(&atual)
                ));
            }
            let mut resposta = agente
                .get(&atual)
                .header("User-Agent", &format!("LastroRust/{}", crate::VERSAO))
                .header("Accept", "application/vnd.github+json")
                .call()
                .map_err(|e| e.to_string())?;
            let codigo = resposta.status().as_u16();
            if (300..400).contains(&codigo) {
                let destino = resposta
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or("redirecionamento sem destino")?
                    .to_string();
                atual = if destino.starts_with("https://") {
                    destino
                } else if let Some(caminho) = destino.strip_prefix('/') {
                    format!("https://{}/{caminho}", host_da_url(&atual))
                } else {
                    return Err("redirecionamento estranho recusado".into());
                };
                continue;
            }
            if codigo != 200 {
                return Err(format!("o GitHub respondeu HTTP {codigo}"));
            }
            return resposta
                .body_mut()
                .with_config()
                .limit(limite)
                .read_to_vec()
                .map_err(|e| e.to_string());
        }
        Err("redirecionamentos demais".into())
    }

    fn modo_atual() -> ModoInstalacao {
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        detectar_modo(&exe, std::env::var("LOCALAPPDATA").ok().as_deref())
    }

    /// Uma verificação completa: consulta, compara, baixa e confere
    /// o hash. Erro vira estado "erro" com mensagem curta (a página
    /// Sobre mostra; nenhum popup). Hash errado descarta o arquivo
    /// e nunca oferece.
    pub fn verificar(estado: &EstadoCompartilhado) {
        definir(estado, |e| {
            e.estado = "verificando".into();
            e.mensagem = "Verificando atualização no GitHub…".into();
        });
        let resultado = verificar_interno(estado);
        definir(estado, |e| {
            e.ultima_verificacao = Some(crate::agora_texto());
            match &resultado {
                Ok(mensagem) => {
                    if e.estado == "verificando" {
                        e.estado = "atualizado".into();
                    }
                    e.mensagem = mensagem.clone();
                }
                Err(erro) => {
                    // Já havia uma pronta conferida: ela continua
                    // valendo; o erro é só desta verificação.
                    if e.versao_pronta.is_none() {
                        e.estado = "erro".into();
                    }
                    e.mensagem = erro.clone();
                }
            }
        });
        match resultado {
            Ok(mensagem) => crate::log(&format!("atualização: {mensagem}")),
            Err(erro) => crate::log(&format!(
                "atualização: verificação não concluiu ({erro}); seguindo sem popup"
            )),
        }
    }

    fn verificar_interno(estado: &EstadoCompartilhado) -> Result<String, String> {
        let url = format!(
            "https://api.github.com/repos/{REPOSITORIO}/releases/latest"
        );
        let bytes = baixar(&url, LIMITE_API, 30)
            .map_err(|e| format!("não consegui consultar o GitHub: {e}"))?;
        let texto = String::from_utf8_lossy(&bytes);
        let release = analisar_release(&texto)?;
        if !versao_mais_nova(&release.versao, crate::VERSAO) {
            definir(estado, |e| {
                e.estado = "atualizado".into();
                e.versao_pronta = None;
                e.caminho_baixado = None;
                e.modo_baixado = None;
                e.adiada = false;
            });
            return Ok(format!(
                "você já está na versão mais recente ({}; release {}).",
                crate::VERSAO,
                release.tag
            ));
        }
        let modo = modo_atual();
        let (asset_exe, asset_hash) = escolher_assets(&release, modo)?;

        // Hash primeiro: sem ele conferido, nem baixa o exe.
        let hash_bytes = baixar(&asset_hash.url, LIMITE_HASH, 30)?;
        let hash_texto = String::from_utf8_lossy(&hash_bytes);
        let hash_esperado = analisar_sha256(&hash_texto)
            .ok_or("o arquivo .sha256 da release está ilegível")?;

        let pasta = pasta_atualizacao();
        std::fs::create_dir_all(&pasta)
            .map_err(|e| format!("criar pasta de atualização: {e}"))?;
        let destino = pasta.join(asset_exe.nome.clone());

        // Já baixado e conferido nesta ou em sessão anterior?
        let ja_pronto = std::fs::read(&destino)
            .map(|bytes| hash_confere(&bytes, &hash_esperado))
            .unwrap_or(false);
        if !ja_pronto {
            crate::log(&format!(
                "atualização: baixando {} {} ({} bytes) em segundo plano",
                release.tag, asset_exe.nome, asset_exe.tamanho
            ));
            let bytes = baixar(&asset_exe.url, LIMITE_EXE, 300)?;
            if !hash_confere(&bytes, &hash_esperado) {
                let _ = std::fs::remove_file(&destino);
                return Err(format!(
                    "o SHA-256 do {} baixado não conferiu; arquivo descartado, nada foi oferecido",
                    asset_exe.nome
                ));
            }
            let temporario = destino.with_extension("exe.baixando");
            std::fs::write(&temporario, &bytes)
                .map_err(|e| format!("guardar atualização baixada: {e}"))?;
            std::fs::rename(&temporario, &destino)
                .map_err(|e| format!("guardar atualização baixada: {e}"))?;
        }
        crate::log(&format!(
            "atualização: {} pronta e conferida (SHA-256 ok) em {}; aguardando o clique dele",
            release.versao,
            destino.display()
        ));
        definir(estado, |e| {
            e.estado = "pronta".into();
            e.versao_pronta = Some(release.versao.clone());
            e.caminho_baixado = Some(destino);
            e.modo_baixado = Some(modo);
            e.adiada = false;
        });
        Ok(format!(
            "atualização {} baixada e conferida; é só clicar em \"Reiniciar para atualizar\".",
            release.versao
        ))
    }

    /// Aplica a atualização pronta. Chamado SÓ no clique dele, já
    /// com fans restaurados e componente encerrado pelo chamador.
    /// Em sucesso, este processo deve fechar em seguida (a versão
    /// nova já foi lançada esperando o PID atual sair). Em falha,
    /// nada foi trocado (ou o backup voltou) e o programa continua.
    pub fn aplicar(estado: &EstadoCompartilhado) -> Result<String, String> {
        let (versao, caminho, modo) = {
            let comp = estado
                .lock()
                .map_err(|_| "estado de atualização ilegível".to_string())?;
            (
                comp.versao_pronta.clone(),
                comp.caminho_baixado.clone(),
                comp.modo_baixado,
            )
        };
        let versao = versao.ok_or("nenhuma atualização pronta para aplicar")?;
        let caminho = caminho.ok_or("arquivo da atualização não encontrado")?;
        let modo = modo.unwrap_or_else(modo_atual);
        if !caminho.exists() {
            return Err(format!(
                "o arquivo baixado sumiu ({}); verifique de novo em Configurações",
                caminho.display()
            ));
        }
        let exe_atual = std::env::current_exe()
            .map_err(|e| format!("não achei o executável atual: {e}"))?;
        match modo {
            ModoInstalacao::Portatil => aplicar_portatil(&exe_atual, &caminho, &versao),
            ModoInstalacao::Instalado => aplicar_instalado(&exe_atual, &caminho, &versao),
        }
    }

    /// Portátil: renomeia o exe atual para `.old` (backup), põe o
    /// novo no lugar e relança esperando este processo sair
    /// (instância única). Se a cópia falhar, o backup volta.
    fn aplicar_portatil(
        exe_atual: &std::path::Path,
        baixado: &std::path::Path,
        versao: &str,
    ) -> Result<String, String> {
        let backup = exe_atual.with_extension("exe.old");
        let _ = std::fs::remove_file(&backup);
        std::fs::rename(exe_atual, &backup).map_err(|e| {
            format!("não consegui guardar a versão atual como backup: {e}")
        })?;
        let troca = std::fs::copy(baixado, exe_atual).map(|_| ());
        if let Err(erro) = troca {
            let _ = std::fs::rename(&backup, exe_atual);
            return Err(format!(
                "não consegui colocar a versão nova no lugar ({erro}); a atual foi restaurada"
            ));
        }
        crate::log(&format!(
            "atualização: portátil trocado para {versao} (backup em {}); relançando",
            backup.display()
        ));
        std::process::Command::new(exe_atual)
            .arg("--aguardar-pid")
            .arg(std::process::id().to_string())
            .spawn()
            .map_err(|e| {
                format!(
                    "a versão nova está no lugar, mas não consegui relançar: {e}. Abra o Lastro Rust de novo."
                )
            })?;
        Ok(format!("Atualizando para {versao}…"))
    }

    /// Instalado: guarda backup do exe atual e entrega a troca ao
    /// instalador baixado em modo silencioso (`--atualizar`): ele
    /// espera este processo sair, instala por cima (dados intactos),
    /// relança a versão nova e, se falhar, restaura o backup e
    /// relança a antiga deixando um recado para a próxima abertura.
    fn aplicar_instalado(
        exe_atual: &std::path::Path,
        instalador: &std::path::Path,
        versao: &str,
    ) -> Result<String, String> {
        let pasta = pasta_atualizacao();
        let _ = std::fs::create_dir_all(&pasta);
        let backup = pasta.join("LastroRust.exe.backup");
        std::fs::copy(exe_atual, &backup).map_err(|e| {
            format!("não consegui guardar o backup da versão atual: {e}")
        })?;
        crate::log(&format!(
            "atualização: entregando a troca para {versao} ao instalador silencioso (backup em {})",
            backup.display()
        ));
        std::process::Command::new(instalador)
            .arg("--atualizar")
            .arg("--aguardar-pid")
            .arg(std::process::id().to_string())
            .arg("--backup")
            .arg(&backup)
            .spawn()
            .map_err(|e| format!("não consegui abrir o instalador da atualização: {e}"))?;
        Ok(format!("Atualizando para {versao}…"))
    }

    /// Limpeza na abertura: backup `.old` da troca portátil anterior
    /// e recado de resultado do instalador silencioso. Devolve o
    /// recado para a janela mostrar (se houver).
    pub fn limpar_e_ler_resultado() -> Option<String> {
        if let Ok(exe) = std::env::current_exe() {
            let antigo = exe.with_extension("exe.old");
            if antigo.exists() && std::fs::remove_file(&antigo).is_ok() {
                crate::log("atualização: backup da versão anterior removido");
            }
        }
        let caminho = caminho_resultado();
        let texto = std::fs::read_to_string(&caminho).ok()?;
        let _ = std::fs::remove_file(&caminho);
        let texto = texto.trim().to_string();
        if texto.is_empty() {
            None
        } else {
            crate::log(&format!("atualização: recado da troca anterior: {texto}"));
            Some(texto)
        }
    }
}

#[cfg(windows)]
pub use rede::{aplicar, limpar_e_ler_resultado, verificar};

// ---------------------------------------------------------------------
// Testes da lógica pura
// ---------------------------------------------------------------------

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn comparacao_de_versao() {
        assert!(versao_mais_nova("v0.5.0", "0.4.0"));
        assert!(versao_mais_nova("0.4.1", "0.4.0"));
        assert!(versao_mais_nova("1.0.0", "0.9.9"));
        assert!(versao_mais_nova("v0.5", "0.4.9"));
        // Igual ou menor: nunca oferece (sem downgrade).
        assert!(!versao_mais_nova("v0.4.0", "0.4.0"));
        assert!(!versao_mais_nova("v0.3.9", "0.4.0"));
        assert!(!versao_mais_nova("lixo", "0.4.0"));
        assert!(!versao_mais_nova("v0.5.0", "lixo"));
        assert!(!versao_mais_nova("", "0.4.0"));
        // Final ganha de pré-lançamento do mesmo núcleo.
        assert!(versao_mais_nova("v0.5.0", "0.5.0-beta"));
        assert!(!versao_mais_nova("v0.5.0-beta", "0.5.0"));
        assert_eq!(versao_da_tag("v0.5.0").as_deref(), Some("0.5.0"));
        assert_eq!(versao_da_tag("release-final"), None);
    }

    fn release_exemplo() -> Release {
        analisar_release(
            r#"{
              "tag_name": "v0.5.0",
              "draft": false,
              "prerelease": false,
              "assets": [
                {"name": "LastroRust-Instalador.exe", "size": 10800000,
                 "browser_download_url": "https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust-Instalador.exe"},
                {"name": "LastroRust-Instalador.exe.sha256", "size": 90,
                 "browser_download_url": "https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust-Instalador.exe.sha256"},
                {"name": "LastroRust.exe", "size": 9600000,
                 "browser_download_url": "https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust.exe"},
                {"name": "LastroRust.exe.sha256", "size": 80,
                 "browser_download_url": "https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust.exe.sha256"}
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn parse_da_release_e_escolha_de_asset() {
        let release = release_exemplo();
        assert_eq!(release.versao, "0.5.0");
        assert_eq!(release.assets.len(), 4);
        let (exe, hash) =
            escolher_assets(&release, ModoInstalacao::Instalado).unwrap();
        assert_eq!(exe.nome, "LastroRust-Instalador.exe");
        assert_eq!(hash.nome, "LastroRust-Instalador.exe.sha256");
        let (exe, hash) =
            escolher_assets(&release, ModoInstalacao::Portatil).unwrap();
        assert_eq!(exe.nome, "LastroRust.exe");
        assert_eq!(hash.nome, "LastroRust.exe.sha256");
        // Rascunho/pré-lançamento/ilegível: recusado.
        assert!(analisar_release(
            r#"{"tag_name":"v0.5.0","draft":true,"assets":[]}"#
        )
        .is_err());
        assert!(analisar_release(
            r#"{"tag_name":"v0.5.0","prerelease":true,"assets":[]}"#
        )
        .is_err());
        assert!(analisar_release("{quebrado").is_err());
        assert!(analisar_release(r#"{"assets":[]}"#).is_err());
        // Sem o .sha256 não oferece (hash é obrigatório).
        let sem_hash = analisar_release(
            r#"{"tag_name":"v0.5.0","assets":[
              {"name":"LastroRust.exe","size":1,
               "browser_download_url":"https://github.com/x/y/releases/download/v0.5.0/LastroRust.exe"}
            ]}"#,
        )
        .unwrap();
        assert!(escolher_assets(&sem_hash, ModoInstalacao::Portatil).is_err());
        // Asset fora do GitHub: recusado mesmo com hash.
        let fora = analisar_release(
            r#"{"tag_name":"v0.5.0","assets":[
              {"name":"LastroRust.exe","size":1,
               "browser_download_url":"https://exemplo.com/LastroRust.exe"},
              {"name":"LastroRust.exe.sha256","size":1,
               "browser_download_url":"https://exemplo.com/LastroRust.exe.sha256"}
            ]}"#,
        )
        .unwrap();
        assert!(escolher_assets(&fora, ModoInstalacao::Portatil).is_err());
    }

    #[test]
    fn deteccao_de_modo() {
        let local = Some(r"C:\Users\LEANDRO\AppData\Local");
        assert_eq!(
            detectar_modo(
                r"C:\Users\LEANDRO\AppData\Local\Programs\LastroRust\LastroRust.exe",
                local
            ),
            ModoInstalacao::Instalado
        );
        assert_eq!(
            detectar_modo(r"C:\Users\LEANDRO\Downloads\LastroRust.exe", local),
            ModoInstalacao::Portatil
        );
        // Pasta parecida não é a pasta de instalação.
        assert_eq!(
            detectar_modo(
                r"C:\Users\LEANDRO\AppData\Local\Programs\LastroRust2\LastroRust.exe",
                local
            ),
            ModoInstalacao::Portatil
        );
        // Na dúvida (sem LOCALAPPDATA): instalador.
        assert_eq!(
            detectar_modo(r"D:\ferramentas\LastroRust.exe", None),
            ModoInstalacao::Instalado
        );
    }

    #[test]
    fn hash_do_arquivo_sha256() {
        let bytes = b"lastro rust";
        let hash = sha256_hex(bytes);
        assert_eq!(hash.len(), 64);
        assert!(hash_confere(bytes, &hash));
        assert!(hash_confere(bytes, &hash.to_ascii_uppercase()));
        assert!(!hash_confere(b"outra coisa", &hash));
        assert!(!hash_confere(bytes, ""));
        // Formato do sha256sum e formato puro.
        assert_eq!(
            analisar_sha256(&format!("{hash}  LastroRust.exe\n")).as_deref(),
            Some(hash.as_str())
        );
        assert_eq!(analisar_sha256(&hash).as_deref(), Some(hash.as_str()));
        assert_eq!(analisar_sha256("curto demais"), None);
        assert_eq!(analisar_sha256(&"z".repeat(64)), None);
    }

    #[test]
    fn hosts_permitidos() {
        assert!(url_permitida(
            "https://api.github.com/repos/joseleandro200500-png/LastroRust/releases/latest"
        ));
        assert!(url_permitida(
            "https://objects.githubusercontent.com/github-production-release-asset/x"
        ));
        assert!(!url_permitida("http://github.com/x"));
        assert!(!url_permitida("https://github.com.exemplo.com/x"));
        assert!(!url_permitida("https://api.github.com@exemplo.com/x"));
        assert_eq!(host_da_url("https://www.github.com/x"), "github.com");
    }
}
