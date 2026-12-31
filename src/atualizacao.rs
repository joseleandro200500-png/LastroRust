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
//! Assets esperados em cada release (tag `vX.Y.Z`, só final —
//! tag `-beta` é recusada mesmo com `prerelease:false`):
//! `LastroRust-Instalador.exe` + `LastroRust-Instalador.exe.sha256`
//! e `LastroRust.exe` + `LastroRust.exe.sha256` (ver
//! `publicar-release.ps1` na raiz do código-fonte).
//!
//! Endurecimento B2/B3 (0.9.1): o estado guarda versão, nome do
//! asset, URL exata e SHA-256 esperado; a URL precisa ser
//! exatamente `.../joseleandro200500-png/LastroRust/releases/
//! download/v<versão anunciada>/<nome>` (outro repo/tag recusa);
//! o download vai para nome aleatório e fica com handle aberto
//! (share só de leitura) entre conferir e aplicar; `aplicar()`
//! recalcula o hash, confere a versão do recurso do exe baixado
//! contra a anunciada e recusa downgrade — divergência descarta
//! o arquivo e avisa, nada é executado/copiado. A troca portátil
//! é transacional e a abertura seguinte recupera um exe
//! truncado/ilegível a partir do `.old` válido (nunca apaga o
//! `.old` sem o exe atual estar válido).
//!
//! Autenticidade: o `.sha256` vem da mesma release, então ele
//! prova integridade contra corrupção, NÃO autenticidade — sem
//! assinatura, a atualização confia na conta do GitHub. O
//! verificador Ed25519 do manifesto (`manifesto.txt` +
//! `manifesto.txt.sig`) já está implementado e testado abaixo;
//! ele passa a ser EXIGIDO assim que `CHAVE_PUBLICA_ED25519`
//! deixar de ser `None` (chave gerada fora do repo pelo
//! `publicar-release.ps1 -GerarChave`, pública embutida aqui).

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
pub const ASSET_MANIFESTO: &str = "manifesto.txt";
pub const ASSET_MANIFESTO_ASSINATURA: &str = "manifesto.txt.sig";

/// Chave pública Ed25519 (32 bytes crus) que assina o manifesto
/// da release. `None` = ainda não gerada/embutida: a atualização
/// confia na conta do GitHub (declarado no LEIA-ME) e só o
/// SHA-256 da mesma release é conferido. Ao gerar a chave com
/// `publicar-release.ps1 -GerarChave` (privada fora do repo, em
/// `%USERPROFILE%\.config\lastro-rust\`), colar aqui a pública
/// em hex convertida para bytes — a partir daí o manifesto
/// assinado passa a ser obrigatório e release sem assinatura
/// válida é recusada.
pub const CHAVE_PUBLICA_ED25519: Option<[u8; 32]> = None;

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

/// Compara duas versões pelo núcleo numérico (componente
/// faltando conta zero). `None` se alguma for ilegível.
pub fn comparar_versoes(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let (partes_a, partes_b) = (analisar_versao(a)?, analisar_versao(b)?);
    let tamanho = partes_a.len().max(partes_b.len());
    for i in 0..tamanho {
        let x = partes_a.get(i).copied().unwrap_or(0);
        let y = partes_b.get(i).copied().unwrap_or(0);
        if x != y {
            return Some(x.cmp(&y));
        }
    }
    Some(std::cmp::Ordering::Equal)
}

/// Verdadeiro só quando a candidata é estritamente maior que a
/// atual. Versão igual/menor, ilegível ou pré-lançamento
/// ("-beta" etc.) nunca oferece atualização — sem downgrade e
/// sem beta disfarçado de final.
pub fn versao_mais_nova(candidata: &str, atual: &str) -> bool {
    if eh_pre_lancamento(candidata) {
        return false;
    }
    match comparar_versoes(candidata, atual) {
        Some(std::cmp::Ordering::Greater) => true,
        Some(std::cmp::Ordering::Equal) => eh_pre_lancamento(atual),
        _ => false,
    }
}

/// Tag final válida: exatamente `vX.Y.Z` (três números, sem
/// sufixo). `v0.10.0-beta` com `prerelease:false` NÃO é final.
pub fn tag_final_valida(tag: &str) -> bool {
    let tag = tag.trim();
    let Some(nucleo) = tag.strip_prefix('v') else {
        return false;
    };
    let partes: Vec<&str> = nucleo.split('.').collect();
    partes.len() == 3
        && partes
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// Versão de exibição a partir da tag final ("v0.5.0" -> "0.5.0").
/// Tag de pré-lançamento ou fora do formato devolve `None`.
pub fn versao_da_tag(tag: &str) -> Option<String> {
    if !tag_final_valida(tag) {
        return None;
    }
    Some(tag.trim().trim_start_matches('v').to_string())
}

/// URL exata esperada de um asset da release anunciada. Asset
/// de outro repositório ou de outra tag é recusado, mesmo com
/// hash válido e host do GitHub.
pub fn url_asset_esperada(versao: &str, nome: &str) -> String {
    format!(
        "https://github.com/{REPOSITORIO}/releases/download/v{versao}/{nome}"
    )
}

pub fn asset_amarrado(url: &str, versao: &str, nome: &str) -> bool {
    url == url_asset_esperada(versao, nome)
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
    // Tag "-beta" (ou qualquer sufixo) é pré-lançamento mesmo se
    // a API disser prerelease:false — nunca oferecer como final.
    let versao = versao_da_tag(&tag).ok_or_else(|| {
        format!("tag da release não é final vX.Y.Z (recusada): {tag}")
    })?;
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

/// Detecção reforçada: além do caminho (já canonizado pelo
/// chamador quando possível — resolve junction, nome 8.3 e
/// acento), um `Desinstalar.exe` ao lado numa pasta chamada
/// `LastroRust` também conta como instalado. Sem LOCALAPPDATA
/// conhecido, o desinstalador ao lado decide; sem nenhum dos
/// dois sinais, portátil só se o caminho é conhecido e fora da
/// pasta padrão — na dúvida total, instalado (o instalador sabe
/// se virar nos dois casos).
pub fn detectar_modo_completo(
    caminho_exe: &str,
    local_appdata: Option<&str>,
    tem_desinstalador_ao_lado: bool,
) -> ModoInstalacao {
    let pasta_pai = caminho_exe
        .replace('/', "\\")
        .rsplit('\\')
        .nth(1)
        .unwrap_or("")
        .to_ascii_lowercase();
    if tem_desinstalador_ao_lado && pasta_pai == "lastrorust" {
        return ModoInstalacao::Instalado;
    }
    detectar_modo(caminho_exe, local_appdata)
}

fn asset_unico<'a>(release: &'a Release, nome: &str) -> Result<&'a Asset, String> {
    let mut achados = release.assets.iter().filter(|a| a.nome == nome);
    let primeiro = achados
        .next()
        .ok_or_else(|| format!("a release {} não tem o asset {nome}", release.tag))?;
    if achados.next().is_some() {
        return Err(format!(
            "a release {} tem o asset {nome} duplicado; recusado",
            release.tag
        ));
    }
    // Amarrado ao repositório e à tag anunciada: URL exata.
    if !asset_amarrado(&primeiro.url, &release.versao, nome) {
        return Err(format!(
            "asset {nome} fora do repositório/tag esperados ({}); recusado",
            primeiro.url
        ));
    }
    Ok(primeiro)
}

/// Escolhe o asset do modo detectado + o `.sha256` dele. Sem o par
/// completo não há atualização oferecida (hash é obrigatório) e
/// cada URL precisa ser exatamente a do repositório/tag.
pub fn escolher_assets<'a>(
    release: &'a Release,
    modo: ModoInstalacao,
) -> Result<(&'a Asset, &'a Asset), String> {
    let nome = modo.asset();
    let nome_hash = format!("{nome}.sha256");
    let exe = asset_unico(release, nome)?;
    let hash = asset_unico(release, &nome_hash)?;
    Ok((exe, hash))
}

/// Par manifesto + assinatura, se a release trouxer os dois
/// (URLs amarradas como os demais assets). `Ok(None)` = release
/// sem manifesto; quem chama decide se isso é aceitável
/// (só é, enquanto não houver chave pública embutida).
pub fn escolher_manifesto<'a>(
    release: &'a Release,
) -> Result<Option<(&'a Asset, &'a Asset)>, String> {
    let tem_manifesto = release.assets.iter().any(|a| a.nome == ASSET_MANIFESTO);
    let tem_assinatura = release
        .assets
        .iter()
        .any(|a| a.nome == ASSET_MANIFESTO_ASSINATURA);
    if !tem_manifesto && !tem_assinatura {
        return Ok(None);
    }
    if tem_manifesto != tem_assinatura {
        return Err(
            "release com manifesto sem assinatura (ou o contrário); recusada".into(),
        );
    }
    Ok(Some((
        asset_unico(release, ASSET_MANIFESTO)?,
        asset_unico(release, ASSET_MANIFESTO_ASSINATURA)?,
    )))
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

/// Nome aleatório do download (imprevisível, continua `.exe`
/// para poder executar o instalador): `LastroRust-<hex>.exe`.
/// A entropia vem do chamador (relógio + PID + contador).
pub fn nome_download_aleatorio(nome_asset: &str, entropia: u64) -> String {
    let base = nome_asset.strip_suffix(".exe").unwrap_or(nome_asset);
    format!("{base}-{entropia:016x}.exe")
}

/// Cabeçalho PE minimamente válido? Usado na recuperação do
/// `.old`: exe truncado/ilegível não passa (MZ, `e_lfanew`
/// dentro do arquivo, assinatura `PE\0\0`). `inicio` são os
/// primeiros bytes lidos; `tamanho_total` o tamanho real.
pub fn cabecalho_pe_valido(inicio: &[u8], tamanho_total: u64) -> bool {
    if tamanho_total < 4096 || inicio.len() < 64 {
        return false;
    }
    if &inicio[0..2] != b"MZ" {
        return false;
    }
    let e_lfanew = u32::from_le_bytes([
        inicio[60], inicio[61], inicio[62], inicio[63],
    ]) as u64;
    // Assinatura PE precisa caber no arquivo e no trecho lido
    // (o chamador lê pelo menos 4 KiB do início).
    if e_lfanew + 4 > tamanho_total || e_lfanew + 4 > inicio.len() as u64 {
        return false;
    }
    &inicio[e_lfanew as usize..e_lfanew as usize + 4] == b"PE\0\0"
}

/// Versão do recurso do exe (`FileVersion` a.b.c.d) confere com
/// a versão anunciada X.Y.Z? O quarto componente é ignorado
/// (costuma ser 0); os três primeiros precisam ser iguais.
pub fn versao_recurso_confere(recurso: [u16; 4], anunciada: &str) -> bool {
    let Some(partes) = analisar_versao(anunciada) else {
        return false;
    };
    if eh_pre_lancamento(anunciada) || partes.len() != 3 {
        return false;
    }
    recurso[0] as u64 == partes[0]
        && recurso[1] as u64 == partes[1]
        && recurso[2] as u64 == partes[2]
}

// ---------------------------------------------------------------------
// Manifesto assinado (Ed25519) — lógica pura
// ---------------------------------------------------------------------

/// Manifesto da release: texto estrito `chave=valor`, uma por
/// linha. Formato gerado pelo `publicar-release.ps1`:
/// ```text
/// versao=0.9.1
/// LastroRust.exe=<sha256 hex>
/// LastroRust-Instalador.exe=<sha256 hex>
/// ```
/// A assinatura Ed25519 cobre os bytes exatos deste texto.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifesto {
    pub versao: String,
    pub hashes: Vec<(String, String)>,
}

impl Manifesto {
    pub fn hash_do_asset(&self, nome: &str) -> Option<&str> {
        self.hashes
            .iter()
            .find(|(n, _)| n == nome)
            .map(|(_, h)| h.as_str())
    }
}

pub fn analisar_manifesto(texto: &str) -> Result<Manifesto, String> {
    let mut versao: Option<String> = None;
    let mut hashes: Vec<(String, String)> = Vec::new();
    for linha in texto.lines() {
        let linha = linha.trim();
        if linha.is_empty() {
            continue;
        }
        let (chave, valor) = linha
            .split_once('=')
            .ok_or_else(|| format!("linha do manifesto ilegível: {linha}"))?;
        let (chave, valor) = (chave.trim(), valor.trim());
        if chave == "versao" {
            if versao.is_some() {
                return Err("manifesto com versão duplicada".into());
            }
            if versao_da_tag(&format!("v{valor}")).as_deref() != Some(valor) {
                return Err(format!("versão do manifesto não é final: {valor}"));
            }
            versao = Some(valor.to_string());
        } else if chave == ASSET_PORTATIL || chave == ASSET_INSTALADOR {
            if hashes.iter().any(|(n, _)| n == chave) {
                return Err(format!("manifesto com {chave} duplicado"));
            }
            let hash = analisar_sha256(valor)
                .ok_or_else(|| format!("hash do manifesto ilegível para {chave}"))?;
            hashes.push((chave.to_string(), hash));
        } else {
            return Err(format!("chave desconhecida no manifesto: {chave}"));
        }
    }
    let versao = versao.ok_or("manifesto sem versão")?;
    if hashes.len() != 2 {
        return Err("manifesto precisa dos dois exes".into());
    }
    Ok(Manifesto { versao, hashes })
}

fn hex_para_bytes(texto: &str) -> Option<Vec<u8>> {
    let texto: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
    if texto.len() % 2 != 0 {
        return None;
    }
    let mut saida = Vec::with_capacity(texto.len() / 2);
    let bytes = texto.as_bytes();
    for par in bytes.chunks_exact(2) {
        let alto = (par[0] as char).to_digit(16)?;
        let baixo = (par[1] as char).to_digit(16)?;
        saida.push((alto * 16 + baixo) as u8);
    }
    Some(saida)
}

/// Confere a assinatura do manifesto: `assinatura_hex` são os 64
/// bytes crus da assinatura Ed25519 em hex (formato que o
/// `publicar-release.ps1` grava). Qualquer desvio = `false`.
pub fn assinatura_manifesto_confere(
    manifesto_bytes: &[u8],
    assinatura_hex: &str,
    chave_publica: &[u8; 32],
) -> bool {
    let Some(assinatura) = hex_para_bytes(assinatura_hex) else {
        return false;
    };
    let Ok(assinatura) = <[u8; 64]>::try_from(assinatura.as_slice()) else {
        return false;
    };
    ed25519::verificar(chave_publica, manifesto_bytes, &assinatura)
}

/// Verificação Ed25519 (RFC 8032) em Rust puro, sem crate nova
/// (o `Cargo.lock` não tem ed25519-dalek e adicionar dependência
/// está fora desta correção). Só VERIFICA — nenhuma chave
/// privada passa por aqui. Campo mod 2^255-19 em radix 2^51,
/// ponto em coordenadas afins; lento o bastante para não
/// importar (uma verificação por atualização) e conferido
/// contra vetor gerado pelo OpenSSL e vetor da RFC 8032 nos
/// testes.
///
/// Estrita (item 1.1 parcial, sem embutir chave): além de `S`
/// em `1..L`, `y` canônico e ponto na curva, `A` e `R` de
/// pequena ordem (ordem dividindo o cofator 8, ou seja
/// `[8]P` = identidade) são REJEITADOS, e a equação conferida
/// é a sem cofator `[S]B == R + [H(R,A,M)]A`. A equação só com
/// cofator (`[8][S]B == [8]R + [8][H]A`) sozinha é mais fraca
/// — aceita assinatura maleável deslocada por ponto de pequena
/// ordem —, então ela não substitui a sem cofator aqui; com a
/// rejeição de pequena ordem, a sem cofator é a leitura estrita
/// (equivalente, nesse ponto, ao `verify_strict` do dalek).
mod ed25519 {
    use sha2::{Digest, Sha512};

    type Fe = [u64; 5];
    const MASCARA51: u64 = (1 << 51) - 1;
    /// p = 2^255 - 19 em radix 2^51.
    const P: Fe = [
        (1 << 51) - 19,
        MASCARA51,
        MASCARA51,
        MASCARA51,
        MASCARA51,
    ];

    fn carregar(mut h: Fe) -> Fe {
        for _ in 0..2 {
            let mut carry = 0u64;
            for i in 0..5 {
                h[i] += carry;
                carry = h[i] >> 51;
                h[i] &= MASCARA51;
            }
            h[0] += carry * 19;
        }
        h
    }

    fn somar(a: &Fe, b: &Fe) -> Fe {
        let mut h = [0u64; 5];
        for i in 0..5 {
            h[i] = a[i] + b[i];
        }
        carregar(h)
    }

    fn subtrair(a: &Fe, b: &Fe) -> Fe {
        // a + 2p - b (nunca negativo nos usos daqui).
        let mut h = [0u64; 5];
        for i in 0..5 {
            h[i] = a[i] + 2 * P[i] - b[i];
        }
        carregar(h)
    }

    fn multiplicar(a: &Fe, b: &Fe) -> Fe {
        let mut s = [0u128; 5];
        for i in 0..5 {
            for j in 0..5 {
                let produto = a[i] as u128 * b[j] as u128;
                if i + j < 5 {
                    s[i + j] += produto;
                } else {
                    s[i + j - 5] += produto * 19;
                }
            }
        }
        let mut h = [0u64; 5];
        let mut carry: u128 = 0;
        for i in 0..5 {
            let total = s[i] + carry;
            h[i] = (total as u64) & MASCARA51;
            carry = total >> 51;
        }
        h[0] += (carry as u64) * 19;
        carregar(h)
    }

    fn elevar(a: &Fe, bit: &dyn Fn(u32) -> bool, maior_bit: u32) -> Fe {
        let mut resultado: Fe = [1, 0, 0, 0, 0];
        for i in (0..=maior_bit).rev() {
            resultado = multiplicar(&resultado, &resultado);
            if bit(i) {
                resultado = multiplicar(&resultado, a);
            }
        }
        resultado
    }

    fn inverter(a: &Fe) -> Fe {
        // a^(p-2); p-2 = 2^255-21: bits 254..=5 ligados + 3,1,0.
        elevar(a, &|i| i >= 5 || matches!(i, 0 | 1 | 3), 254)
    }

    fn canonico(a: &Fe) -> Fe {
        let mut h = carregar(*a);
        for _ in 0..2 {
            // Subtrai p se h >= p (comparação com empréstimo).
            let mut diferenca = [0u64; 5];
            let mut emprestimo: i128 = 0;
            for i in 0..5 {
                let valor = h[i] as i128 - P[i] as i128 - emprestimo;
                if valor < 0 {
                    diferenca[i] = (valor + (1i128 << 51)) as u64;
                    emprestimo = 1;
                } else {
                    diferenca[i] = valor as u64;
                    emprestimo = 0;
                }
            }
            if emprestimo == 0 {
                h = carregar(diferenca);
            } else {
                break;
            }
        }
        h
    }

    fn para_bytes(a: &Fe) -> [u8; 32] {
        let h = canonico(a);
        let mut saida = [0u8; 32];
        let mut acumulador: u128 = 0;
        let mut bits = 0u32;
        let mut posicao = 0usize;
        for membro in h {
            acumulador |= (membro as u128) << bits;
            bits += 51;
            while bits >= 8 {
                saida[posicao] = acumulador as u8;
                acumulador >>= 8;
                bits -= 8;
                posicao += 1;
            }
        }
        if posicao < 32 {
            saida[posicao] = acumulador as u8;
        }
        saida
    }

    fn de_bytes(bytes: &[u8; 32]) -> Fe {
        let mut h = [0u64; 5];
        let mut acumulador: u128 = 0;
        let mut bits = 0u32;
        let mut posicao = 0usize;
        for membro in h.iter_mut() {
            while bits < 51 && posicao < 32 {
                acumulador |= (bytes[posicao] as u128) << bits;
                bits += 8;
                posicao += 1;
            }
            *membro = (acumulador as u64) & MASCARA51;
            acumulador >>= 51;
            bits -= 51;
        }
        h
    }

    fn eh_zero(a: &Fe) -> bool {
        para_bytes(a) == [0u8; 32]
    }

    fn igual(a: &Fe, b: &Fe) -> bool {
        para_bytes(a) == para_bytes(b)
    }

    fn constante_d() -> Fe {
        // d = -121665/121666 mod p.
        let numerador: Fe = [121665, 0, 0, 0, 0];
        let denominador: Fe = [121666, 0, 0, 0, 0];
        let fracao = multiplicar(&numerador, &inverter(&denominador));
        subtrair(&[0, 0, 0, 0, 0], &fracao)
    }

    type Ponto = (Fe, Fe);

    fn somar_pontos(p1: &Ponto, p2: &Ponto, d: &Fe) -> Ponto {
        let (x1, y1) = p1;
        let (x2, y2) = p2;
        let x1x2 = multiplicar(x1, x2);
        let y1y2 = multiplicar(y1, y2);
        let dxxyy = multiplicar(d, &multiplicar(&x1x2, &y1y2));
        let um: Fe = [1, 0, 0, 0, 0];
        let numerador_x = somar(&multiplicar(x1, y2), &multiplicar(x2, y1));
        let numerador_y = somar(&y1y2, &x1x2);
        let x3 = multiplicar(&numerador_x, &inverter(&somar(&um, &dxxyy)));
        let y3 = multiplicar(&numerador_y, &inverter(&subtrair(&um, &dxxyy)));
        (x3, y3)
    }

    fn multiplicar_escalar(ponto: &Ponto, escalar: &[u8], d: &Fe) -> Ponto {
        let mut resultado: Ponto = ([0, 0, 0, 0, 0], [1, 0, 0, 0, 0]);
        let total_bits = escalar.len() * 8;
        for i in (0..total_bits).rev() {
            resultado = somar_pontos(&resultado, &resultado, d);
            if (escalar[i / 8] >> (i % 8)) & 1 == 1 {
                resultado = somar_pontos(&resultado, ponto, d);
            }
        }
        resultado
    }

    fn recuperar_x(y: &Fe, d: &Fe) -> Option<Fe> {
        // xx = (y²-1)/(d·y²+1); x = xx^((p+3)/8), ajuste com I.
        let y2 = multiplicar(y, y);
        let um: Fe = [1, 0, 0, 0, 0];
        let numerador = subtrair(&y2, &um);
        let denominador = somar(&multiplicar(d, &y2), &um);
        let xx = multiplicar(&numerador, &inverter(&denominador));
        // (p+3)/8 = 2^252-2: bits 251..=1 ligados.
        let mut x = elevar(&xx, &|i| (1..=251).contains(&i), 251);
        if !igual(&multiplicar(&x, &x), &xx) {
            // I = 2^((p-1)/4) = 2^253-5 como expoente de 2:
            // I = 2^(2^253-5) não; I = (2)^((p-1)/4) calculado
            // elevando a base 2 ao expoente (p-1)/4 = 2^253-5
            // (bits 252..=3 e 1,0 ligados).
            let dois: Fe = [2, 0, 0, 0, 0];
            let i_const = elevar(&dois, &|i| i >= 3 || matches!(i, 0 | 1), 252);
            x = multiplicar(&x, &i_const);
            if !igual(&multiplicar(&x, &x), &xx) {
                return None;
            }
        }
        Some(x)
    }

    fn descomprimir(bytes: &[u8; 32], d: &Fe) -> Option<Ponto> {
        let sinal_x = bytes[31] >> 7;
        let mut y_bytes = *bytes;
        y_bytes[31] &= 0x7f;
        let y = de_bytes(&y_bytes);
        // y precisa ser canônico (< p): recodificar e comparar.
        if para_bytes(&y) != y_bytes {
            return None;
        }
        let mut x = recuperar_x(&y, d)?;
        let x_impar = para_bytes(&x)[0] & 1;
        if x_impar != sinal_x {
            x = subtrair(&[0, 0, 0, 0, 0], &x);
        }
        // Na curva: -x² + y² = 1 + d·x²·y².
        let x2 = multiplicar(&x, &x);
        let y2 = multiplicar(&y, &y);
        let esquerda = subtrair(&y2, &x2);
        let direita = somar(
            &[1, 0, 0, 0, 0],
            &multiplicar(d, &multiplicar(&x2, &y2)),
        );
        if !igual(&esquerda, &direita) {
            return None;
        }
        Some((x, y))
    }

    fn comprimir(ponto: &Ponto) -> [u8; 32] {
        let mut saida = para_bytes(&ponto.1);
        if para_bytes(&ponto.0)[0] & 1 == 1 {
            saida[31] |= 0x80;
        }
        saida
    }

    /// Ponto de pequena ordem: ordem dividindo o cofator 8,
    /// isto é, `[8]P` é a identidade `(0, 1)` (três duplicações
    /// pela fórmula de soma, que é completa nesta curva — vale
    /// também para identidade e pontos de ordem 2/4/8). Cobre
    /// os 8 pontos canônicos de pequena ordem e as variantes
    /// com `x = 0` e bit de sinal 1 ("zero negativo", que
    /// descomprime para identidade/`(0, -1)`), sem depender de
    /// lista negra de codificações. Quem chama já garantiu
    /// ponto na curva com `y` canônico (`descomprimir`).
    fn eh_pequena_ordem(ponto: &Ponto, d: &Fe) -> bool {
        let mut resultado = *ponto;
        for _ in 0..3 {
            resultado = somar_pontos(&resultado, &resultado, d);
        }
        eh_zero(&resultado.0) && igual(&resultado.1, &[1, 0, 0, 0, 0])
    }

    /// Só para os testes: a codificação descomprime para um
    /// ponto de pequena ordem?
    #[cfg(test)]
    pub(super) fn codificacao_pequena_ordem(bytes: &[u8; 32]) -> bool {
        let d = constante_d();
        match descomprimir(bytes, &d) {
            Some(ponto) => eh_pequena_ordem(&ponto, &d),
            None => false,
        }
    }

    fn ponto_base(d: &Fe) -> Ponto {
        // By = 4/5; Bx é a raiz par.
        let by = multiplicar(&[4, 0, 0, 0, 0], &inverter(&[5, 0, 0, 0, 0]));
        let mut bx = recuperar_x(&by, d).expect("ponto base existe");
        if para_bytes(&bx)[0] & 1 == 1 {
            bx = subtrair(&[0, 0, 0, 0, 0], &bx);
        }
        (bx, by)
    }

    /// Ordem do grupo L em little-endian (S precisa ser < L).
    const L_BYTES: [u8; 32] = [
        0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2,
        0xde, 0xf9, 0xde, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10,
    ];

    pub fn verificar(
        chave_publica: &[u8; 32],
        mensagem: &[u8],
        assinatura: &[u8; 64],
    ) -> bool {
        let r_bytes: [u8; 32] = assinatura[..32].try_into().unwrap();
        let s_bytes: [u8; 32] = assinatura[32..].try_into().unwrap();
        // S < L (comparação big-endian a partir do byte alto).
        let mut s_menor = false;
        for i in (0..32).rev() {
            if s_bytes[i] != L_BYTES[i] {
                s_menor = s_bytes[i] < L_BYTES[i];
                break;
            }
        }
        if !s_menor || s_bytes == [0u8; 32] {
            return false;
        }
        let d = constante_d();
        let Some(ponto_a) = descomprimir(chave_publica, &d) else {
            return false;
        };
        let Some(ponto_r) = descomprimir(&r_bytes, &d) else {
            return false;
        };
        // Pequena ordem em A ou em R não assina nada: sem esta
        // rejeição, chave/R de ordem 2/4/8 (não só a identidade)
        // permitiria assinatura forjável/maleável para a mesma
        // mensagem. Rejeita antes de qualquer multiplicação
        // escalar cara.
        if eh_pequena_ordem(&ponto_a, &d) || eh_pequena_ordem(&ponto_r, &d) {
            return false;
        }
        let mut hasher = Sha512::new();
        hasher.update(r_bytes);
        hasher.update(chave_publica);
        hasher.update(mensagem);
        let h = hasher.finalize();
        // [S]B == R + [H(R,A,M)]A
        let esquerda = multiplicar_escalar(&ponto_base(&d), &s_bytes, &d);
        let direita = somar_pontos(
            &ponto_r,
            &multiplicar_escalar(&ponto_a, &h, &d),
            &d,
        );
        comprimir(&esquerda) == comprimir(&direita)
    }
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
    /// Nome exato do asset baixado (interno).
    #[serde(skip)]
    pub nome_asset: Option<String>,
    /// URL exata de onde o asset veio, já amarrada a repo/tag.
    #[serde(skip)]
    pub url_asset: Option<String>,
    /// SHA-256 esperado, conferido no download e REconferido
    /// em `aplicar()` antes de copiar/executar.
    #[serde(skip)]
    pub sha256_esperado: Option<String>,
    /// Tamanho anunciado do asset (0 = API não informou).
    #[serde(skip)]
    pub tamanho_esperado: u64,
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
            nome_asset: None,
            url_asset: None,
            sha256_esperado: None,
            tamanho_esperado: 0,
        }
    }
}

pub type EstadoCompartilhado = Arc<Mutex<EstadoAtualizacao>>;

pub fn novo_estado() -> EstadoCompartilhado {
    Arc::new(Mutex::new(EstadoAtualizacao::default()))
}

#[cfg(windows)]
fn definir(estado: &EstadoCompartilhado, mutacao: impl FnOnce(&mut EstadoAtualizacao)) {
    if let Ok(mut comp) = estado.lock() {
        mutacao(&mut comp);
    }
}

/// Pasta de dados unificada app/instalador (B3 item 5): mesma
/// regra nos dois lados — `SHGetKnownFolderPath(LocalAppData)`
/// primeiro (não confia em variável de ambiente), depois
/// `LOCALAPPDATA`/`APPDATA` somente se absolutos, por fim o
/// fallback histórico do app. NUNCA caminho relativo solto.
/// INTEGRAÇÃO PENDENTE (outro arquivo): `crate::pasta_dados()`
/// em `src/lib.rs` deve adotar esta mesma função; até lá, no
/// caso normal (ambiente íntegro) os dois caminhos coincidem, e
/// atualização/recado já usam esta regra dos dois lados.
pub fn pasta_dados_unificada() -> PathBuf {
    #[cfg(windows)]
    if let Some(local) = rede::pasta_conhecida_local_appdata() {
        return local.join("LastroRust");
    }
    for variavel in ["LOCALAPPDATA", "APPDATA"] {
        if let Ok(valor) = std::env::var(variavel) {
            let caminho = PathBuf::from(valor.trim());
            if caminho.is_absolute() {
                return caminho.join("LastroRust");
            }
        }
    }
    crate::pasta_dados()
}

/// Pasta onde a atualização baixada espera o clique dele.
pub fn pasta_atualizacao() -> PathBuf {
    pasta_dados_unificada().join("atualizacao")
}

/// Arquivo de recado do instalador silencioso (sucesso/falha da
/// troca), lido e apagado na abertura seguinte.
pub fn caminho_resultado() -> PathBuf {
    pasta_dados_unificada().join("atualizacao-resultado.txt")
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

    /// `SHGetKnownFolderPath(FOLDERID_LocalAppData)` — caminho
    /// real do Windows, sem confiar em `LOCALAPPDATA` do ambiente.
    pub fn pasta_conhecida_local_appdata() -> Option<PathBuf> {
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
            return None;
        }
        let mut tamanho = 0usize;
        while unsafe { *bruto.add(tamanho) } != 0 {
            tamanho += 1;
            if tamanho > 32_768 {
                break;
            }
        }
        let unidades =
            unsafe { std::slice::from_raw_parts(bruto, tamanho) }.to_vec();
        unsafe { CoTaskMemFree(bruto as *mut std::ffi::c_void) };
        let caminho = PathBuf::from(String::from_utf16_lossy(&unidades));
        if caminho.is_absolute() {
            Some(caminho)
        } else {
            None
        }
    }

    fn modo_atual() -> ModoInstalacao {
        let exe = std::env::current_exe().unwrap_or_default();
        // Canonizar resolve junction, nome 8.3 e acento; sem
        // canonização, cai no caminho cru (detecção reforçada
        // ainda olha o Desinstalar.exe ao lado).
        let exe_canonico = std::fs::canonicalize(&exe).unwrap_or_else(|_| exe.clone());
        let local = pasta_conhecida_local_appdata()
            .and_then(|p| std::fs::canonicalize(&p).ok().or(Some(p)))
            .map(|p| p.display().to_string())
            .or_else(|| std::env::var("LOCALAPPDATA").ok());
        let tem_desinstalador = exe
            .parent()
            .map(|pasta| pasta.join("Desinstalar.exe").exists())
            .unwrap_or(false);
        detectar_modo_completo(
            &exe_canonico.display().to_string(),
            local.as_deref(),
            tem_desinstalador,
        )
    }

    /// Entropia para nomes aleatórios (relógio + PID + contador).
    fn entropia() -> u64 {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CONTADOR: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut valor = nanos
            ^ ((std::process::id() as u64) << 32)
            ^ CONTADOR.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
        // xorshift64* para espalhar os bits.
        valor ^= valor >> 12;
        valor ^= valor << 25;
        valor ^= valor >> 27;
        valor.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Versão do recurso (`FileVersion`) de um exe, via API do
    /// Windows. `None` = sem recurso/ilegível (fail-closed em
    /// quem chama: atualização sem versão conferível não aplica).
    fn versao_recurso_exe(caminho: &std::path::Path) -> Option<[u16; 4]> {
        #[repr(C)]
        struct InfoFixa {
            assinatura: u32,
            versao_estrutura: u32,
            versao_arquivo_ms: u32,
            versao_arquivo_ls: u32,
            versao_produto_ms: u32,
            versao_produto_ls: u32,
            mascara_flags: u32,
            flags: u32,
            sistema: u32,
            tipo: u32,
            subtipo: u32,
            data_ms: u32,
            data_ls: u32,
        }
        #[link(name = "version")]
        extern "system" {
            fn GetFileVersionInfoSizeW(
                arquivo: *const u16,
                handle: *mut u32,
            ) -> u32;
            fn GetFileVersionInfoW(
                arquivo: *const u16,
                handle: u32,
                tamanho: u32,
                dados: *mut std::ffi::c_void,
            ) -> i32;
            fn VerQueryValueW(
                bloco: *const std::ffi::c_void,
                sub_bloco: *const u16,
                buffer: *mut *mut std::ffi::c_void,
                tamanho: *mut u32,
            ) -> i32;
        }
        let largo: Vec<u16> = caminho
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let tamanho =
            unsafe { GetFileVersionInfoSizeW(largo.as_ptr(), std::ptr::null_mut()) };
        if tamanho == 0 || tamanho > 1024 * 1024 {
            return None;
        }
        let mut dados = vec![0u8; tamanho as usize];
        let ok = unsafe {
            GetFileVersionInfoW(
                largo.as_ptr(),
                0,
                tamanho,
                dados.as_mut_ptr() as *mut std::ffi::c_void,
            )
        };
        if ok == 0 {
            return None;
        }
        let raiz: Vec<u16> = "\\".encode_utf16().chain(std::iter::once(0)).collect();
        let mut buffer: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut tamanho_buffer: u32 = 0;
        let ok = unsafe {
            VerQueryValueW(
                dados.as_ptr() as *const std::ffi::c_void,
                raiz.as_ptr(),
                &mut buffer,
                &mut tamanho_buffer,
            )
        };
        if ok == 0 || buffer.is_null() || (tamanho_buffer as usize) < 52 {
            return None;
        }
        let info = unsafe { &*(buffer as *const InfoFixa) };
        if info.assinatura != 0xFEEF_04BD {
            return None;
        }
        Some([
            (info.versao_arquivo_ms >> 16) as u16,
            (info.versao_arquivo_ms & 0xFFFF) as u16,
            (info.versao_arquivo_ls >> 16) as u16,
            (info.versao_arquivo_ls & 0xFFFF) as u16,
        ])
    }

    /// Handle do arquivo baixado, aberto com share SÓ de leitura
    /// entre conferir e aplicar: outro processo do mesmo usuário
    /// não consegue escrever/apagar/renomear o arquivo enquanto
    /// ele espera o clique. Guardado fora do estado (que é
    /// clonável/serializável).
    static ARQUIVO_TRAVADO: Mutex<Option<(PathBuf, std::fs::File)>> =
        Mutex::new(None);

    fn travar_arquivo(caminho: &std::path::Path) -> Result<(), String> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        let arquivo = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(caminho)
            .map_err(|e| format!("travar atualização baixada: {e}"))?;
        if let Ok(mut guardado) = ARQUIVO_TRAVADO.lock() {
            *guardado = Some((caminho.to_path_buf(), arquivo));
        }
        Ok(())
    }

    fn destravar_arquivo() {
        if let Ok(mut guardado) = ARQUIVO_TRAVADO.lock() {
            *guardado = None;
        }
    }

    /// Lê os bytes pelo handle travado (não pelo caminho: o que
    /// foi conferido é o que será copiado/executado).
    fn ler_arquivo_travado(caminho: &std::path::Path) -> Result<Vec<u8>, String> {
        use std::io::{Read, Seek, SeekFrom};
        let mut guardado = ARQUIVO_TRAVADO
            .lock()
            .map_err(|_| "handle da atualização ilegível".to_string())?;
        match guardado.as_mut() {
            Some((guardado_caminho, arquivo)) if guardado_caminho == caminho => {
                arquivo
                    .seek(SeekFrom::Start(0))
                    .map_err(|e| format!("ler atualização baixada: {e}"))?;
                let mut bytes = Vec::new();
                arquivo
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("ler atualização baixada: {e}"))?;
                Ok(bytes)
            }
            _ => {
                // Handle perdido (ex.: estado montado sem passar
                // pelo download): trava agora e lê pelo handle.
                drop(guardado);
                travar_arquivo(caminho)?;
                ler_arquivo_travado(caminho)
            }
        }
    }

    /// Grava com criação exclusiva + `sync_all` (nunca sobrescreve
    /// arquivo plantado com o mesmo nome).
    fn gravar_exclusivo(
        caminho: &std::path::Path,
        bytes: &[u8],
    ) -> Result<(), String> {
        use std::io::Write;
        let mut arquivo = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(caminho)
            .map_err(|e| format!("gravar {}: {e}", caminho.display()))?;
        arquivo
            .write_all(bytes)
            .and_then(|()| arquivo.sync_all())
            .map_err(|e| format!("gravar {}: {e}", caminho.display()))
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
            destravar_arquivo();
            definir(estado, |e| {
                e.estado = "atualizado".into();
                e.versao_pronta = None;
                e.caminho_baixado = None;
                e.modo_baixado = None;
                e.nome_asset = None;
                e.url_asset = None;
                e.sha256_esperado = None;
                e.tamanho_esperado = 0;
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

        // Autenticidade: com chave pública embutida, o manifesto
        // assinado é obrigatório e o hash dele manda. Sem chave
        // (estado atual, declarado), confia na conta do GitHub —
        // mas se a release trouxer manifesto, ele é conferido
        // contra o .sha256 para pegar troca parcial de assets.
        match (CHAVE_PUBLICA_ED25519, escolher_manifesto(&release)?) {
            (Some(chave), Some((asset_manifesto, asset_assinatura))) => {
                let manifesto_bytes = baixar(&asset_manifesto.url, 16 * 1024, 30)?;
                let assinatura_bytes =
                    baixar(&asset_assinatura.url, 4096, 30)?;
                let assinatura_texto =
                    String::from_utf8_lossy(&assinatura_bytes);
                if !assinatura_manifesto_confere(
                    &manifesto_bytes,
                    &assinatura_texto,
                    &chave,
                ) {
                    return Err(
                        "a assinatura do manifesto da release não conferiu; atualização recusada"
                            .into(),
                    );
                }
                let manifesto = analisar_manifesto(
                    &String::from_utf8_lossy(&manifesto_bytes),
                )?;
                if manifesto.versao != release.versao
                    || manifesto.hash_do_asset(&asset_exe.nome)
                        != Some(hash_esperado.as_str())
                {
                    return Err(
                        "o manifesto assinado não bate com a release/hash; atualização recusada"
                            .into(),
                    );
                }
                crate::log(
                    "atualização: manifesto assinado (Ed25519) conferido",
                );
            }
            (Some(_), None) => {
                return Err(
                    "a release não tem manifesto assinado; atualização recusada (autenticidade exigida)"
                        .into(),
                );
            }
            (None, manifesto_presente) => {
                // Sem chave, manifesto não prova autenticidade,
                // mas se ele veio, o conteúdo precisa bater com
                // versão/hash (pega troca parcial de assets).
                if let Some((asset_manifesto, _)) = manifesto_presente {
                    let manifesto_bytes =
                        baixar(&asset_manifesto.url, 16 * 1024, 30)?;
                    let manifesto = analisar_manifesto(
                        &String::from_utf8_lossy(&manifesto_bytes),
                    )?;
                    if manifesto.versao != release.versao
                        || manifesto.hash_do_asset(&asset_exe.nome)
                            != Some(hash_esperado.as_str())
                    {
                        return Err(
                            "o manifesto da release não bate com a versão/hash; atualização recusada"
                                .into(),
                        );
                    }
                }
                crate::log(
                    "atualização: sem chave pública embutida — o SHA-256 prova integridade, não autenticidade; confiando na conta do GitHub (ver LEIA-ME)",
                );
            }
        }

        // Já pronta e travada nesta sessão, com o mesmo hash?
        // Reconfere pelo handle e não baixa de novo.
        let ja_pronta = {
            let comp = estado.lock().ok();
            comp.and_then(|e| {
                if e.versao_pronta.as_deref() == Some(release.versao.as_str())
                    && e.sha256_esperado.as_deref()
                        == Some(hash_esperado.as_str())
                    && e.nome_asset.as_deref() == Some(asset_exe.nome.as_str())
                {
                    e.caminho_baixado.clone()
                } else {
                    None
                }
            })
        };
        if let Some(caminho) = ja_pronta {
            if let Ok(bytes) = ler_arquivo_travado(&caminho) {
                if hash_confere(&bytes, &hash_esperado) {
                    definir(estado, |e| {
                        e.estado = "pronta".into();
                    });
                    return Ok(format!(
                        "atualização {} já baixada e conferida; é só clicar \
                         em \"Reiniciar para atualizar\".",
                        release.versao
                    ));
                }
            }
            destravar_arquivo();
        }

        let pasta = pasta_atualizacao();
        std::fs::create_dir_all(&pasta)
            .map_err(|e| format!("criar pasta de atualização: {e}"))?;
        // Nome aleatório: caminho previsível não recebe o exe.
        let destino = pasta.join(nome_download_aleatorio(
            &asset_exe.nome,
            entropia(),
        ));

        crate::log(&format!(
            "atualização: baixando {} {} ({} bytes) em segundo plano",
            release.tag, asset_exe.nome, asset_exe.tamanho
        ));
        let bytes = baixar(&asset_exe.url, LIMITE_EXE, 300)?;
        if asset_exe.tamanho > 0 && bytes.len() as u64 != asset_exe.tamanho {
            return Err(format!(
                "o {} baixado veio com tamanho diferente do anunciado; descartado, nada foi oferecido",
                asset_exe.nome
            ));
        }
        if !hash_confere(&bytes, &hash_esperado) {
            return Err(format!(
                "o SHA-256 do {} baixado não conferiu; arquivo descartado, nada foi oferecido",
                asset_exe.nome
            ));
        }
        // Grava exclusivo, trava com share só de leitura e
        // reconfere o hash a partir do disco/handle.
        gravar_exclusivo(&destino, &bytes)?;
        if let Err(erro) = travar_arquivo(&destino) {
            let _ = std::fs::remove_file(&destino);
            return Err(erro);
        }
        let relido = ler_arquivo_travado(&destino)?;
        if !hash_confere(&relido, &hash_esperado) {
            destravar_arquivo();
            let _ = std::fs::remove_file(&destino);
            return Err(
                "o arquivo gravado não conferiu no SHA-256; descartado".into(),
            );
        }
        // Versão do recurso do exe baixado = anunciada (fail-closed;
        // depende do recurso correto — B9). Divergiu: descarta.
        match versao_recurso_exe(&destino) {
            Some(recurso) if versao_recurso_confere(recurso, &release.versao) => {}
            Some(recurso) => {
                destravar_arquivo();
                let _ = std::fs::remove_file(&destino);
                return Err(format!(
                    "a versão do exe baixado ({}.{}.{}) não é a anunciada ({}); arquivo descartado, nada foi oferecido",
                    recurso[0], recurso[1], recurso[2], release.versao
                ));
            }
            None => {
                destravar_arquivo();
                let _ = std::fs::remove_file(&destino);
                return Err(
                    "o exe baixado não tem versão de recurso legível; arquivo descartado, nada foi oferecido"
                        .into(),
                );
            }
        }
        limpar_downloads_antigos(&pasta, &destino);
        crate::log(&format!(
            "atualização: {} pronta e conferida (SHA-256 + versão do exe ok) em {}; aguardando o clique dele",
            release.versao,
            destino.display()
        ));
        let nome_asset = asset_exe.nome.clone();
        let url_asset = asset_exe.url.clone();
        let tamanho_esperado = asset_exe.tamanho;
        definir(estado, |e| {
            e.estado = "pronta".into();
            e.versao_pronta = Some(release.versao.clone());
            e.caminho_baixado = Some(destino);
            e.modo_baixado = Some(modo);
            e.nome_asset = Some(nome_asset);
            e.url_asset = Some(url_asset);
            e.sha256_esperado = Some(hash_esperado);
            e.tamanho_esperado = tamanho_esperado;
            e.adiada = false;
        });
        Ok(format!(
            "atualização {} baixada e conferida; é só clicar em \"Reiniciar para atualizar\".",
            release.versao
        ))
    }

    /// Remove downloads antigos conhecidos da pasta de atualização
    /// (nomes aleatórios de verificações anteriores e o nome fixo
    /// antigo), nunca o atual nem o backup da versão instalada.
    fn limpar_downloads_antigos(
        pasta: &std::path::Path,
        manter: &std::path::Path,
    ) {
        let Ok(entradas) = std::fs::read_dir(pasta) else {
            return;
        };
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            if caminho == manter {
                continue;
            }
            let nome = entrada.file_name().to_string_lossy().to_string();
            let conhecido = (nome.starts_with("LastroRust")
                && nome.ends_with(".exe"))
                || nome.ends_with(".exe.baixando");
            if conhecido
                && entrada
                    .file_type()
                    .map(|t| t.is_file() && !t.is_symlink())
                    .unwrap_or(false)
            {
                let _ = std::fs::remove_file(&caminho);
            }
        }
    }

    /// Descarta a atualização pronta (arquivo + estado) e devolve
    /// o erro para mostrar. Usado quando a reconferência em
    /// `aplicar()` diverge: nada é copiado/executado.
    fn descartar_pronta(
        estado: &EstadoCompartilhado,
        caminho: &std::path::Path,
        erro: String,
    ) -> String {
        destravar_arquivo();
        let _ = std::fs::remove_file(caminho);
        definir(estado, |e| {
            e.estado = "erro".into();
            e.versao_pronta = None;
            e.caminho_baixado = None;
            e.modo_baixado = None;
            e.nome_asset = None;
            e.url_asset = None;
            e.sha256_esperado = None;
            e.tamanho_esperado = 0;
            e.mensagem = erro.clone();
        });
        crate::log(&format!("atualização: DESCARTADA ao aplicar: {erro}"));
        erro
    }

    /// Aplica a atualização pronta. Chamado SÓ no clique dele, já
    /// com fans restaurados e componente encerrado pelo chamador.
    /// Antes de copiar/executar qualquer coisa, reconfere TUDO
    /// (B2): versão maior que a atual (sem downgrade), nome/URL
    /// amarrados a repo/tag, tamanho e SHA-256 recalculado a
    /// partir do handle travado, versão do recurso do exe igual
    /// à anunciada. Divergência descarta o arquivo e avisa.
    /// Em sucesso, este processo deve fechar em seguida (a versão
    /// nova já foi lançada esperando o PID atual sair).
    pub fn aplicar(estado: &EstadoCompartilhado) -> Result<String, String> {
        let (versao, caminho, modo, nome_asset, url_asset, sha, tamanho) = {
            let comp = estado
                .lock()
                .map_err(|_| "estado de atualização ilegível".to_string())?;
            (
                comp.versao_pronta.clone(),
                comp.caminho_baixado.clone(),
                comp.modo_baixado,
                comp.nome_asset.clone(),
                comp.url_asset.clone(),
                comp.sha256_esperado.clone(),
                comp.tamanho_esperado,
            )
        };
        let versao = versao.ok_or("nenhuma atualização pronta para aplicar")?;
        let caminho = caminho.ok_or("arquivo da atualização não encontrado")?;
        let modo = modo.unwrap_or_else(modo_atual);
        let nome_asset =
            nome_asset.ok_or("atualização sem nome de asset registrado")?;
        let url_asset =
            url_asset.ok_or("atualização sem URL registrada")?;
        let sha = sha.ok_or("atualização sem SHA-256 esperado registrado")?;

        if !versao_mais_nova(&versao, crate::VERSAO) {
            return Err(descartar_pronta(
                estado,
                &caminho,
                format!(
                    "a versão pronta ({versao}) não é maior que a atual \
                     ({}); downgrade recusado, arquivo descartado",
                    crate::VERSAO
                ),
            ));
        }
        if nome_asset != modo.asset()
            || !asset_amarrado(&url_asset, &versao, &nome_asset)
        {
            return Err(descartar_pronta(
                estado,
                &caminho,
                "o asset pronto não está amarrado ao repositório/tag \
                 anunciados; arquivo descartado, nada foi executado"
                    .into(),
            ));
        }
        let bytes = ler_arquivo_travado(&caminho).map_err(|erro| {
            descartar_pronta(
                estado,
                &caminho,
                format!(
                    "não consegui reler o arquivo baixado ({erro}); \
                     descartado, verifique de novo em Configurações"
                ),
            )
        })?;
        if tamanho > 0 && bytes.len() as u64 != tamanho {
            return Err(descartar_pronta(
                estado,
                &caminho,
                "o arquivo baixado mudou de tamanho desde a conferência; \
                 descartado, nada foi executado"
                    .into(),
            ));
        }
        if !hash_confere(&bytes, &sha) {
            return Err(descartar_pronta(
                estado,
                &caminho,
                "o SHA-256 do arquivo baixado não confere mais (foi \
                 alterado depois do download); descartado, nada foi \
                 executado. Verifique de novo em Configurações."
                    .into(),
            ));
        }
        match versao_recurso_exe(&caminho) {
            Some(recurso) if versao_recurso_confere(recurso, &versao) => {}
            _ => {
                return Err(descartar_pronta(
                    estado,
                    &caminho,
                    format!(
                        "a versão do exe baixado não confere com a \
                         anunciada ({versao}); descartado, nada foi executado"
                    ),
                ));
            }
        }
        let exe_atual = std::env::current_exe()
            .map_err(|e| format!("não achei o executável atual: {e}"))?;
        match modo {
            ModoInstalacao::Portatil => {
                aplicar_portatil(&exe_atual, &bytes, &versao)
            }
            ModoInstalacao::Instalado => {
                aplicar_instalado(&exe_atual, &caminho, &versao)
            }
        }
    }

    /// Exe válido para fins de recuperação: cabeçalho PE íntegro
    /// e tamanho plausível (truncado não passa).
    fn exe_valido(caminho: &std::path::Path) -> bool {
        use std::io::Read;
        let Ok(mut arquivo) = std::fs::File::open(caminho) else {
            return false;
        };
        let tamanho = arquivo
            .metadata()
            .map(|m| m.len())
            .unwrap_or(0);
        let mut inicio = vec![0u8; 4096];
        let lidos = arquivo.read(&mut inicio).unwrap_or(0);
        inicio.truncate(lidos);
        tamanho >= 100_000 && cabecalho_pe_valido(&inicio, tamanho)
    }

    /// Portátil transacional (B3): grava `.novo-<aleatório>` ao
    /// lado + confere hash → atual vira `.old` → novo entra no
    /// lugar → relança. O `.old` só é apagado na abertura
    /// seguinte, com o exe novo válido (ver
    /// `limpar_e_ler_resultado`). Erro em qualquer etapa restaura
    /// o `.old` e o recado só afirma o que realmente aconteceu.
    fn aplicar_portatil(
        exe_atual: &std::path::Path,
        bytes_novos: &[u8],
        versao: &str,
    ) -> Result<String, String> {
        let pasta = exe_atual
            .parent()
            .ok_or("não achei a pasta do executável atual")?;
        let nome_exe = exe_atual
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "LastroRust.exe".into());
        let novo = pasta.join(format!("{nome_exe}.novo-{:016x}", entropia()));
        let antigo = exe_atual.with_extension("exe.old");
        // `.old` de uma troca anterior ainda presente: guarda à
        // parte (nunca apaga sem o desfecho desta troca) e só
        // descarta depois do relançamento.
        let antigo_anterior = if antigo.exists() {
            let guardado =
                pasta.join(format!("{nome_exe}.old.anterior-{:016x}", entropia()));
            std::fs::rename(&antigo, &guardado).map_err(|e| {
                format!("não consegui guardar o backup anterior: {e}")
            })?;
            Some(guardado)
        } else {
            None
        };
        let desfazer_anterior = |antigo_anterior: &Option<PathBuf>| {
            if let Some(guardado) = antigo_anterior {
                if !antigo.exists() {
                    let _ = std::fs::rename(guardado, &antigo);
                }
            }
        };

        if let Err(erro) = gravar_exclusivo(&novo, bytes_novos) {
            desfazer_anterior(&antigo_anterior);
            return Err(format!(
                "não consegui gravar a versão nova ao lado ({erro}); \
                 nada foi trocado"
            ));
        }
        let hash_novo = sha256_hex(bytes_novos);
        let gravado_ok = std::fs::read(&novo)
            .map(|bytes| hash_confere(&bytes, &hash_novo))
            .unwrap_or(false);
        if !gravado_ok {
            let _ = std::fs::remove_file(&novo);
            desfazer_anterior(&antigo_anterior);
            return Err(
                "a versão nova gravada não conferiu no SHA-256; \
                 nada foi trocado"
                    .into(),
            );
        }
        if let Err(erro) = std::fs::rename(exe_atual, &antigo) {
            let _ = std::fs::remove_file(&novo);
            desfazer_anterior(&antigo_anterior);
            return Err(format!(
                "não consegui guardar a versão atual como backup ({erro}); \
                 nada foi trocado"
            ));
        }
        if let Err(erro) = std::fs::rename(&novo, exe_atual) {
            let restaurou = std::fs::rename(&antigo, exe_atual).is_ok();
            let _ = std::fs::remove_file(&novo);
            desfazer_anterior(&antigo_anterior);
            return Err(if restaurou {
                format!(
                    "não consegui colocar a versão nova no lugar ({erro}); \
                     a versão atual foi restaurada e continua funcionando"
                )
            } else {
                format!(
                    "não consegui colocar a versão nova no lugar ({erro}) \
                     NEM restaurar o backup automaticamente. O backup está \
                     em {} — renomeie para {} para voltar.",
                    antigo.display(),
                    nome_exe
                )
            });
        }
        crate::log(&format!(
            "atualização: portátil trocado para {versao} (backup em {}); relançando",
            antigo.display()
        ));
        match std::process::Command::new(exe_atual)
            .arg("--aguardar-pid")
            .arg(std::process::id().to_string())
            .spawn()
        {
            Ok(_) => {
                if let Some(guardado) = &antigo_anterior {
                    let _ = std::fs::remove_file(guardado);
                }
                Ok(format!("Atualizando para {versao}…"))
            }
            Err(erro) => {
                // Novo no lugar mas não subiu: tenta voltar o
                // backup para ele não ficar sem programa.
                let falhou =
                    pasta.join(format!("{nome_exe}.falhou-{:016x}", entropia()));
                let restaurou = std::fs::rename(exe_atual, &falhou).is_ok()
                    && std::fs::rename(&antigo, exe_atual).is_ok();
                Err(if restaurou {
                    format!(
                        "a versão nova não conseguiu abrir ({erro}); a \
                         versão anterior foi restaurada. Feche e abra o \
                         Lastro Rust de novo."
                    )
                } else {
                    format!(
                        "a versão nova está no lugar, mas não consegui \
                         relançar ({erro}) nem restaurar o backup. Backup \
                         em {}; abra o Lastro Rust de novo ou renomeie o \
                         backup para {nome_exe}.",
                        antigo.display()
                    )
                })
            }
        }
    }

    /// Instalado: guarda backup conferido (hash) do exe atual e
    /// entrega a troca ao instalador baixado em modo silencioso
    /// (`--atualizar`, com `--backup-sha256` e
    /// `--versao-esperada`): ele espera este processo sair,
    /// recusa downgrade, instala transacionalmente, relança a
    /// versão nova e, se falhar, restaura o backup validado e
    /// relança a antiga deixando um recado honesto.
    fn aplicar_instalado(
        exe_atual: &std::path::Path,
        instalador: &std::path::Path,
        versao: &str,
    ) -> Result<String, String> {
        let pasta = pasta_atualizacao();
        std::fs::create_dir_all(&pasta)
            .map_err(|e| format!("criar pasta de atualização: {e}"))?;
        let bytes_atuais = std::fs::read(exe_atual).map_err(|e| {
            format!("não consegui ler o executável atual para backup: {e}")
        })?;
        let hash_backup = sha256_hex(&bytes_atuais);
        let backup = pasta.join("LastroRust.exe.backup");
        let temporario =
            pasta.join(format!("LastroRust.exe.backup-{:016x}", entropia()));
        gravar_exclusivo(&temporario, &bytes_atuais)?;
        let gravado_ok = std::fs::read(&temporario)
            .map(|bytes| hash_confere(&bytes, &hash_backup))
            .unwrap_or(false);
        if !gravado_ok {
            let _ = std::fs::remove_file(&temporario);
            return Err(
                "o backup da versão atual não conferiu no SHA-256; \
                 atualização não aplicada"
                    .into(),
            );
        }
        // Troca o backup antigo pelo novo sem janela sem backup:
        // antigo sai para nome aleatório, novo entra, antigo some.
        let backup_anterior =
            pasta.join(format!("LastroRust.exe.backup-antigo-{:016x}", entropia()));
        let tinha_anterior = backup.exists()
            && std::fs::rename(&backup, &backup_anterior).is_ok();
        if let Err(erro) = std::fs::rename(&temporario, &backup) {
            if tinha_anterior {
                let _ = std::fs::rename(&backup_anterior, &backup);
            }
            let _ = std::fs::remove_file(&temporario);
            return Err(format!(
                "não consegui guardar o backup da versão atual: {erro}"
            ));
        }
        if tinha_anterior {
            let _ = std::fs::remove_file(&backup_anterior);
        }
        crate::log(&format!(
            "atualização: entregando a troca para {versao} ao instalador \
             silencioso (backup em {}, sha256 {}…)",
            backup.display(),
            &hash_backup[..16]
        ));
        std::process::Command::new(instalador)
            .arg("--atualizar")
            .arg("--aguardar-pid")
            .arg(std::process::id().to_string())
            .arg("--backup")
            .arg(&backup)
            .arg("--backup-sha256")
            .arg(&hash_backup)
            .arg("--versao-esperada")
            .arg(versao)
            .spawn()
            .map_err(|e| {
                format!("não consegui abrir o instalador da atualização: {e}")
            })?;
        Ok(format!("Atualizando para {versao}…"))
    }

    /// Abertura: recuperação da troca portátil + recado do
    /// instalador silencioso. O `.old` NUNCA é apagado
    /// incondicionalmente: só sai se o exe atual estiver válido;
    /// se o atual estiver truncado/ilegível (ou sumido) e o
    /// `.old` válido, o `.old` volta para o lugar e o recado
    /// avisa para fechar e reabrir. Se os dois estiverem ruins,
    /// o `.old` fica e o recado diz a verdade.
    pub fn limpar_e_ler_resultado() -> Option<String> {
        let mut recados: Vec<String> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            let antigo = exe.with_extension("exe.old");
            if antigo.exists() {
                let tamanho_exe =
                    std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
                let tamanho_antigo = std::fs::metadata(&antigo)
                    .map(|m| m.len())
                    .unwrap_or(0);
                let atual_ok =
                    exe_valido(&exe) && tamanho_exe * 2 >= tamanho_antigo;
                if atual_ok {
                    if std::fs::remove_file(&antigo).is_ok() {
                        crate::log(
                            "atualização: exe atual válido; backup da \
                             versão anterior removido",
                        );
                    } else {
                        crate::log(
                            "atualização: não consegui remover o backup \
                             antigo; ele fica para a próxima abertura",
                        );
                    }
                } else if exe_valido(&antigo) {
                    // Atual quebrado, backup bom: restaura.
                    let pasta = exe.parent().map(|p| p.to_path_buf());
                    let quebrado = pasta.as_ref().map(|p| {
                        p.join(format!(
                            "{}.quebrado-{:016x}",
                            exe.file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| "LastroRust.exe".into()),
                            entropia()
                        ))
                    });
                    let afastou = match &quebrado {
                        Some(quebrado) if exe.exists() => {
                            std::fs::rename(&exe, quebrado).is_ok()
                        }
                        _ => !exe.exists(),
                    };
                    if afastou && std::fs::rename(&antigo, &exe).is_ok() {
                        crate::log(
                            "atualização: exe atual estava inválido; \
                             backup .old restaurado",
                        );
                        recados.push(
                            "A troca da atualização anterior não tinha \
                             completado e o programa estava quebrado: \
                             restaurei a versão anterior do backup. Feche \
                             e abra o Lastro Rust de novo para usá-la."
                                .into(),
                        );
                    } else {
                        crate::log(
                            "atualização: exe atual inválido e não \
                             consegui restaurar o .old automaticamente",
                        );
                        recados.push(format!(
                            "O programa atual parece quebrado e não \
                             consegui restaurar o backup sozinho. O \
                             backup está em {} — renomeie para o nome \
                             do programa para voltar à versão anterior.",
                            antigo.display()
                        ));
                    }
                } else {
                    crate::log(
                        "atualização: exe atual e backup .old inválidos; \
                         backup mantido, nada apagado",
                    );
                    recados.push(format!(
                        "Achei um backup de atualização ({}) mas ele \
                         também parece inválido; não apaguei nada. Se o \
                         programa estiver estranho, baixe a versão \
                         portátil de novo.",
                        antigo.display()
                    ));
                }
            }
            // Temporários `.novo-*` de troca interrompida: conhecidos
            // e descartáveis (o exe atual já foi julgado acima).
            if let Some(pasta) = exe.parent() {
                if let Ok(entradas) = std::fs::read_dir(pasta) {
                    let prefixo = format!(
                        "{}.novo-",
                        exe.file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "LastroRust.exe".into())
                    );
                    for entrada in entradas.flatten() {
                        if entrada
                            .file_name()
                            .to_string_lossy()
                            .starts_with(&prefixo)
                            && entrada
                                .file_type()
                                .map(|t| t.is_file() && !t.is_symlink())
                                .unwrap_or(false)
                        {
                            let _ = std::fs::remove_file(entrada.path());
                        }
                    }
                }
            }
        }
        let caminho = caminho_resultado();
        if let Ok(texto) = std::fs::read_to_string(&caminho) {
            let _ = std::fs::remove_file(&caminho);
            let texto = texto.trim().to_string();
            if !texto.is_empty() {
                crate::log(&format!(
                    "atualização: recado da troca anterior: {texto}"
                ));
                recados.push(texto);
            }
        }
        if recados.is_empty() {
            None
        } else {
            Some(recados.join("\n\n"))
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
    fn beta_e_downgrade_recusados() {
        // Tag -beta com prerelease:false NÃO é final.
        assert!(!tag_final_valida("v0.10.0-beta"));
        assert_eq!(versao_da_tag("v0.10.0-beta"), None);
        assert!(analisar_release(
            r#"{"tag_name":"v0.10.0-beta","draft":false,"prerelease":false,"assets":[]}"#
        )
        .is_err());
        assert!(tag_final_valida("v0.10.0"));
        assert!(!tag_final_valida("0.10.0"));
        assert!(!tag_final_valida("v0.10"));
        assert!(!tag_final_valida("v0.10.0.1"));
        // Beta nunca é "mais nova", nem de versão menor.
        assert!(!versao_mais_nova("0.10.0-beta", "0.9.0"));
        assert!(!versao_mais_nova("0.9.0", "0.9.1"));
        assert!(!versao_mais_nova("0.9.1", "0.9.1"));
        assert!(versao_mais_nova("0.9.1", "0.9.0"));
    }

    #[test]
    fn asset_amarrado_a_repo_e_tag() {
        let release = release_exemplo();
        let (exe, _) =
            escolher_assets(&release, ModoInstalacao::Portatil).unwrap();
        assert!(asset_amarrado(&exe.url, "0.5.0", "LastroRust.exe"));
        assert!(!asset_amarrado(&exe.url, "0.5.1", "LastroRust.exe"));
        // Outro repo com hash válido: recusa.
        let outro_repo = analisar_release(
            r#"{"tag_name":"v0.5.0","assets":[
              {"name":"LastroRust.exe","size":1,
               "browser_download_url":"https://github.com/outro/LastroRust/releases/download/v0.5.0/LastroRust.exe"},
              {"name":"LastroRust.exe.sha256","size":1,
               "browser_download_url":"https://github.com/outro/LastroRust/releases/download/v0.5.0/LastroRust.exe.sha256"}
            ]}"#,
        )
        .unwrap();
        assert!(
            escolher_assets(&outro_repo, ModoInstalacao::Portatil).is_err()
        );
        // Outra tag: recusa.
        let outra_tag = analisar_release(
            r#"{"tag_name":"v0.5.0","assets":[
              {"name":"LastroRust.exe","size":1,
               "browser_download_url":"https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.4.0/LastroRust.exe"},
              {"name":"LastroRust.exe.sha256","size":1,
               "browser_download_url":"https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.4.0/LastroRust.exe.sha256"}
            ]}"#,
        )
        .unwrap();
        assert!(escolher_assets(&outra_tag, ModoInstalacao::Portatil).is_err());
        // Asset duplicado: recusa.
        let duplicado = analisar_release(
            r#"{"tag_name":"v0.5.0","assets":[
              {"name":"LastroRust.exe","size":1,
               "browser_download_url":"https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust.exe"},
              {"name":"LastroRust.exe","size":1,
               "browser_download_url":"https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust.exe"},
              {"name":"LastroRust.exe.sha256","size":1,
               "browser_download_url":"https://github.com/joseleandro200500-png/LastroRust/releases/download/v0.5.0/LastroRust.exe.sha256"}
            ]}"#,
        )
        .unwrap();
        assert!(escolher_assets(&duplicado, ModoInstalacao::Portatil).is_err());
    }

    #[test]
    fn manifesto_e_assinatura_ed25519() {
        // Vetor gerado com OpenSSL 3.0 (chave descartável, apagada):
        // mensagem "versao=0.9.1\nLastroRust.exe=abc\n".
        let chave = hex_para_bytes(
            "4294dce9a565c673297192d9fccbb65b0674ea17421c303215e28d638aaab6bb",
        )
        .unwrap();
        let chave: [u8; 32] = chave.try_into().unwrap();
        let assinatura = "df8aec30853c8a6c32bb8a98fde9d12cc7d09baed3b7ab277c3f31f43a4aacd79f56aadb731e9ad88f6c040f425d2e6a7adcbc1441e1df49614c65cdc5382809";
        let mensagem = b"versao=0.9.1\nLastroRust.exe=abc\n";
        assert!(assinatura_manifesto_confere(
            mensagem,
            assinatura,
            &chave
        ));
        // Mensagem adulterada, assinatura adulterada, hex lixo.
        assert!(!assinatura_manifesto_confere(
            b"versao=0.9.2\nLastroRust.exe=abc\n",
            assinatura,
            &chave
        ));
        let mut adulterada = assinatura.to_string();
        adulterada.replace_range(0..2, "00");
        assert!(!assinatura_manifesto_confere(
            mensagem,
            &adulterada,
            &chave
        ));
        assert!(!assinatura_manifesto_confere(mensagem, "zz", &chave));
        assert!(!assinatura_manifesto_confere(mensagem, "abcd", &chave));

        // Parse estrito do manifesto.
        let h1 = "a".repeat(64);
        let h2 = "b".repeat(64);
        let texto = format!(
            "versao=0.9.1\nLastroRust.exe={h1}\nLastroRust-Instalador.exe={h2}\n"
        );
        let manifesto = analisar_manifesto(&texto).unwrap();
        assert_eq!(manifesto.versao, "0.9.1");
        assert_eq!(manifesto.hash_do_asset("LastroRust.exe"), Some(h1.as_str()));
        assert!(analisar_manifesto("versao=0.9.1-beta\n").is_err());
        assert!(analisar_manifesto(&format!("versao=0.9.1\nLastroRust.exe={h1}\n")).is_err());
        assert!(analisar_manifesto(&format!(
            "versao=0.9.1\nLastroRust.exe={h1}\nLastroRust.exe={h2}\nLastroRust-Instalador.exe={h2}\n"
        ))
        .is_err());
        assert!(analisar_manifesto(&format!(
            "versao=0.9.1\nOutro.exe={h1}\nLastroRust.exe={h1}\nLastroRust-Instalador.exe={h2}\n"
        ))
        .is_err());
    }

    #[test]
    fn ed25519_vetor_rfc8032_e_pequena_ordem() {
        // RFC 8032, seção 7.1, TEST 1: mensagem vazia.
        let chave_rfc: [u8; 32] = hex_para_bytes(
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
        )
        .unwrap()
        .try_into()
        .unwrap();
        let assinatura_rfc = "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b";
        assert!(assinatura_manifesto_confere(
            b"",
            assinatura_rfc,
            &chave_rfc
        ));
        // A e R honestos NÃO são de pequena ordem (o teste de
        // rejeição abaixo não pode ser um "rejeita tudo").
        let r_rfc: [u8; 32] =
            hex_para_bytes(&assinatura_rfc[..64]).unwrap().try_into().unwrap();
        assert!(!ed25519::codificacao_pequena_ordem(&chave_rfc));
        assert!(!ed25519::codificacao_pequena_ordem(&r_rfc));

        // Os 8 pontos canônicos de pequena ordem (ordens 1, 2,
        // 4 e 8; conferidos por aritmética independente da
        // curva: [8]P = identidade em todos) mais as variantes
        // "zero negativo" (x = 0 com bit de sinal 1), que
        // descomprimem para identidade/(0, -1).
        let pequena_ordem = [
            // identidade (ordem 1) e zero negativo dela
            "0100000000000000000000000000000000000000000000000000000000000000",
            "0100000000000000000000000000000000000000000000000000000000000080",
            // (0, -1), ordem 2, e zero negativo dele
            "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
            "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            // y = 0, ordem 4 (dois sinais de x)
            "0000000000000000000000000000000000000000000000000000000000000000",
            "0000000000000000000000000000000000000000000000000000000000000080",
            // ordem 8 (quatro pontos)
            "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
            "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa",
            "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
            "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85",
        ];
        for codificacao in pequena_ordem {
            let bytes: [u8; 32] =
                hex_para_bytes(codificacao).unwrap().try_into().unwrap();
            assert!(
                ed25519::codificacao_pequena_ordem(&bytes),
                "não detectou pequena ordem: {codificacao}"
            );
            // Como chave pública A (assinatura RFC intacta):
            // rejeitado, mesmo a equação nem sendo alcançada.
            assert!(
                !assinatura_manifesto_confere(b"", assinatura_rfc, &bytes),
                "aceitou A de pequena ordem: {codificacao}"
            );
            // Como R (S da RFC mantido, chave honesta):
            // rejeitado idem.
            let assinatura_r_pequeno =
                format!("{codificacao}{}", &assinatura_rfc[64..]);
            assert!(
                !assinatura_manifesto_confere(
                    b"",
                    &assinatura_r_pequeno,
                    &chave_rfc
                ),
                "aceitou R de pequena ordem: {codificacao}"
            );
        }
    }

    #[test]
    fn pe_e_versao_de_recurso() {
        let mut inicio = vec![0u8; 4096];
        inicio[0] = b'M';
        inicio[1] = b'Z';
        inicio[60..64].copy_from_slice(&128u32.to_le_bytes());
        inicio[128..132].copy_from_slice(b"PE\0\0");
        assert!(cabecalho_pe_valido(&inicio, 1_000_000));
        // Truncado, sem MZ, e_lfanew fora do arquivo.
        assert!(!cabecalho_pe_valido(&inicio, 100));
        assert!(!cabecalho_pe_valido(&vec![0u8; 4096], 1_000_000));
        let mut fora = inicio.clone();
        fora[60..64].copy_from_slice(&999_999u32.to_le_bytes());
        assert!(!cabecalho_pe_valido(&fora, 1_000_000));

        assert!(versao_recurso_confere([0, 9, 1, 0], "0.9.1"));
        assert!(!versao_recurso_confere([0, 6, 0, 0], "0.9.1"));
        assert!(!versao_recurso_confere([0, 9, 1, 0], "0.9.1-beta"));
        assert_eq!(
            nome_download_aleatorio("LastroRust.exe", 0x1234),
            "LastroRust-0000000000001234.exe"
        );
    }

    #[test]
    fn deteccao_reforcada() {
        let local = Some(r"C:\Users\LEANDRO\AppData\Local");
        // Desinstalador ao lado em pasta LastroRust = instalado,
        // mesmo fora do caminho padrão (junction/movido).
        assert_eq!(
            detectar_modo_completo(r"D:\Apps\LastroRust\LastroRust.exe", local, true),
            ModoInstalacao::Instalado
        );
        assert_eq!(
            detectar_modo_completo(r"D:\Apps\LastroRust\LastroRust.exe", local, false),
            ModoInstalacao::Portatil
        );
        assert_eq!(
            detectar_modo_completo(r"C:\Users\LEANDRO\Downloads\LastroRust.exe", local, true),
            ModoInstalacao::Portatil
        );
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
