//! Origem da página embutida (regressões da 0.9.1 e da 0.9.2).
//!
//! O wry carrega o HTML com `NavigateToString`, mas o WebView2
//! reporta essa navegação como URI
//! `data:text/html;charset=utf-8;base64,<html em base64>` — não
//! como `about:blank`, como a correção B4 da 0.9.1 supôs. O app
//! recusou a própria página e abriu transparente/vazio no
//! notebook do Leandro (log de 2026-12-28 17:56).
//!
//! Correção fail-closed da 0.9.2: a única URI de NAVEGAÇÃO
//! aceita é a da página EXATA gerada pelo app nesta sessão
//! (HTML já com versão e nonce injetados), opcionalmente
//! seguida de fragmento de âncora (`#`, `#secao`).
//!
//! Regressão da 0.9.2 (log de 2026-12-28 18:43): no
//! `WebMessageReceived` (IPC) o WebView2 reporta
//! `Source=about:blank` para documento `NavigateToString`,
//! não a URI `data:`. Exigir a URI exata também no IPC
//! recusou todo comando da página — botões mortos, sem UAC.
//! Correção da 0.9.3: o IPC aceita `about:blank` (âncora
//! opcional) ALÉM da URI exata. `about:blank` sozinha não
//! autoriza nada: o nonce de sessão continua obrigatório no
//! corpo de cada comando, com CSP e limites do B4 intactos.
//! Navegação continua só pela URI exata.

/// Base64 padrão (RFC 4648, com padding), sem dependência nova:
/// é o formato que o WebView2 usa ao reportar o NavigateToString.
fn base64_padrao(dados: &[u8]) -> String {
    const ALFABETO: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut saida = String::with_capacity(dados.len().div_ceil(3) * 4);
    for pedaco in dados.chunks(3) {
        let b = [
            pedaco[0] as u32,
            *pedaco.get(1).unwrap_or(&0) as u32,
            *pedaco.get(2).unwrap_or(&0) as u32,
        ];
        let trio = (b[0] << 16) | (b[1] << 8) | b[2];
        saida.push(ALFABETO[(trio >> 18) as usize & 63] as char);
        saida.push(ALFABETO[(trio >> 12) as usize & 63] as char);
        saida.push(if pedaco.len() > 1 {
            ALFABETO[(trio >> 6) as usize & 63] as char
        } else {
            '='
        });
        saida.push(if pedaco.len() > 2 {
            ALFABETO[trio as usize & 63] as char
        } else {
            '='
        });
    }
    saida
}

/// URI que o WebView2 reporta para a página embutida `html`
/// (a mesma string passada ao `with_html` do wry).
pub fn uri_pagina_embutida(html: &str) -> String {
    format!(
        "data:text/html;charset=utf-8;base64,{}",
        base64_padrao(html.as_bytes())
    )
}

/// Verdadeiro somente para a página embutida exata desta sessão
/// (`uri_esperada`, de [`uri_pagina_embutida`]), com fragmento de
/// âncora opcional. Comparação é exata (base64 é sensível a
/// maiúsculas); fragmento aceito: vazio ou `[A-Za-z0-9-_]+`.
pub fn origem_pagina_valida(uri: &str, uri_esperada: &str) -> bool {
    if uri == uri_esperada {
        return true;
    }
    match uri.strip_prefix(uri_esperada) {
        Some(fragmento) => match fragmento.strip_prefix('#') {
            Some(ancora) => ancora
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
            None => false,
        },
        None => false,
    }
}

/// Origem aceita no IPC: a página exata da sessão OU
/// `about:blank` (âncora opcional), que é o `Source` que o
/// WebView2 reporta no `WebMessageReceived` de documento
/// `NavigateToString`. Isto NÃO autoriza comando algum por
/// si só — quem autoriza é o nonce de sessão conferido no
/// corpo da mensagem (B4). Navegação NÃO usa esta função:
/// continua só pela URI exata ([`origem_pagina_valida`]).
pub fn origem_ipc_valida(uri: &str, uri_esperada: &str) -> bool {
    if origem_pagina_valida(uri, uri_esperada) {
        return true;
    }
    match uri.strip_prefix("about:blank") {
        Some("") => true,
        Some(fragmento) => match fragmento.strip_prefix('#') {
            Some(ancora) => ancora
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
            None => false,
        },
        None => false,
    }
}

/// Resumo seguro de URI para o log: esquema + começo + tamanho.
/// Nunca despeja a URI inteira (a da página embutida tem
/// centenas de KB e carrega o nonce da sessão em base64).
pub fn resumir_uri_log(uri: &str) -> String {
    let esquema = uri
        .split(':')
        .next()
        .filter(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
        .unwrap_or("sem-esquema");
    let comeco: String = uri.chars().take(80).collect();
    format!("{esquema}: {comeco}… ({} caracteres)", uri.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_vetores_conhecidos() {
        assert_eq!(base64_padrao(b""), "");
        assert_eq!(base64_padrao(b"f"), "Zg==");
        assert_eq!(base64_padrao(b"fo"), "Zm8=");
        assert_eq!(base64_padrao(b"foo"), "Zm9v");
        assert_eq!(base64_padrao(b"foob"), "Zm9vYg==");
        assert_eq!(base64_padrao(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_padrao(b"foobar"), "Zm9vYmFy");
        // Começo real do log do Leandro (2026-12-28 17:56):
        // "<!DOCTYPE html>\n<html lang=\"pt-BR\">\n<head>\n<meta..."
        assert_eq!(
            base64_padrao(b"<!DOCTYPE html>\n<html lang=\"pt-BR\">\n<head>\n<meta"),
            "PCFET0NUWVBFIGh0bWw+CjxodG1sIGxhbmc9InB0LUJSIj4KPGhlYWQ+CjxtZXRh"
        );
    }

    #[test]
    fn aceita_somente_a_pagina_exata_da_sessao() {
        let html = "<!DOCTYPE html><html><body>nonce-abc</body></html>";
        let esperada = uri_pagina_embutida(html);
        assert!(origem_pagina_valida(&esperada, &esperada));
        // Âncora na própria página (links href="#..." do Sobre).
        assert!(origem_pagina_valida(&format!("{esperada}#"), &esperada));
        assert!(origem_pagina_valida(
            &format!("{esperada}#sobre-credito"),
            &esperada
        ));
        // data: estranho, mesmo bem formado.
        let estranha = uri_pagina_embutida("<html>outra pagina</html>");
        assert!(!origem_pagina_valida(&estranha, &esperada));
        // Um caractere trocado no base64 já recusa.
        let mut adulterada = esperada.clone();
        adulterada.replace_range(40..41, "A");
        if adulterada == esperada {
            adulterada.replace_range(40..41, "B");
        }
        assert!(!origem_pagina_valida(&adulterada, &esperada));
        // Fragmento com caractere fora da lista recusa.
        assert!(!origem_pagina_valida(
            &format!("{esperada}#a/b"),
            &esperada
        ));
        assert!(!origem_pagina_valida(
            &format!("{esperada}extra"),
            &esperada
        ));
    }

    #[test]
    fn recusa_outros_esquemas_e_about_blank() {
        let esperada = uri_pagina_embutida("<html>pagina</html>");
        for uri in [
            "about:blank",
            "about:blank#secao",
            "http://exemplo.com/",
            "https://exemplo.com/",
            "file:///C:/Windows/win.ini",
            "data:text/html,<script>alert(1)</script>",
            "data:text/html;charset=utf-8;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==",
            "",
        ] {
            assert!(!origem_pagina_valida(uri, &esperada), "aceitou {uri:?}");
        }
    }

    #[test]
    fn ipc_aceita_about_blank_e_pagina_exata() {
        // Regressão 0.9.2: Source do WebMessageReceived é
        // about:blank; sem aceitá-lo, todo botão morre. O
        // nonce (conferido no corpo) é quem autoriza.
        let esperada = uri_pagina_embutida("<html>pagina</html>");
        assert!(origem_ipc_valida("about:blank", &esperada));
        assert!(origem_ipc_valida("about:blank#", &esperada));
        assert!(origem_ipc_valida("about:blank#secao", &esperada));
        assert!(origem_ipc_valida(&esperada, &esperada));
        assert!(origem_ipc_valida(&format!("{esperada}#sobre"), &esperada));
        for uri in [
            "about:config",
            "about:blankextra",
            "about:blank#a/b",
            "http://exemplo.com/",
            "https://exemplo.com/",
            "file:///C:/Windows/win.ini",
            "data:text/html,<script>alert(1)</script>",
        ] {
            assert!(!origem_ipc_valida(uri, &esperada), "aceitou {uri:?}");
        }
        let estranha = uri_pagina_embutida("<html>outra</html>");
        assert!(!origem_ipc_valida(&estranha, &esperada));
        // Navegação continua recusando about:blank.
        assert!(!origem_pagina_valida("about:blank", &esperada));
        assert!(!origem_pagina_valida("about:blank#secao", &esperada));
    }

    #[test]
    fn resumo_de_uri_nao_despeja_a_pagina() {
        let esperada = uri_pagina_embutida(&"<html>".repeat(10_000));
        let resumo = resumir_uri_log(&esperada);
        assert!(resumo.starts_with("data: data:text/html"));
        assert!(resumo.chars().count() < 140, "{resumo}");
        assert!(resumo.contains(&esperada.chars().count().to_string()));
        assert_eq!(
            resumir_uri_log("https://exemplo.com/x"),
            "https: https://exemplo.com/x… (21 caracteres)"
        );
    }
}
