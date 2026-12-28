//! Build do instalador: icone + versao (gerados da versao do
//! Cargo.toml da raiz — fonte unica, B9) e SHA-256 do
//! LastroRust.exe embutido (HASH_PROGRAMA, conferido na
//! instalacao antes de gravar).
use sha2::{Digest, Sha256};
// Manifesto de verdade (recurso type 24, 0.9.2): espelho do
// build.rs da raiz — asInvoker, DPI PerMonitorV2, longPath.
const MANIFESTO: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" name="LastroRust"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#;

fn versao_raiz() -> String {
    let texto = std::fs::read_to_string("../../Cargo.toml").expect("ler Cargo.toml da raiz");
    for linha in texto.lines() {
        let l = linha.trim();
        if let Some(resto) = l.strip_prefix("version") {
            if let Some(v) = resto.trim().strip_prefix('=').map(|s| s.trim().trim_matches('"')) {
                return v.to_string();
            }
        }
    }
    panic!("version nao encontrada no Cargo.toml da raiz");
}
fn main() {
    let exe = std::path::Path::new("../../LastroRust.exe");
    println!("cargo:rerun-if-changed=../../LastroRust.exe");
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    println!("cargo:rerun-if-changed=../../assets/icone.ico");
    let alvo_windows = std::env::var("TARGET").map(|t| t.contains("windows")).unwrap_or(false);
    match std::fs::read(exe) {
        Ok(bytes) => {
            println!("cargo:rustc-env=HASH_PROGRAMA={:x}", Sha256::digest(&bytes));
            println!("cargo:rustc-env=TAMANHO_PROGRAMA={}", bytes.len());
        }
        Err(erro) => {
            if alvo_windows {
                panic!("LastroRust.exe nao encontrado na raiz (compile o programa antes): {erro}");
            }
            println!("cargo:rustc-env=HASH_PROGRAMA=");
            println!("cargo:rustc-env=TAMANHO_PROGRAMA=0");
            println!("cargo:warning=LastroRust.exe ausente: {erro}");
        }
    }
    if alvo_windows {
        let versao = versao_raiz();
        let propria = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        assert_eq!(versao, propria, "versao do instalador diverge da raiz");
        let partes: Vec<&str> = versao.split('.').collect();
        let num = |i: usize| partes.get(i).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        let (a, b, c) = (num(0), num(1), num(2));
        let raiz = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("../..").canonicalize().expect("raiz do projeto");
        let icone = raiz.join("assets").join("icone.ico").display().to_string().replace('\\', "\\\\");
        let saida = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let manifesto_caminho = saida.join("manifesto.xml");
        std::fs::write(&manifesto_caminho, MANIFESTO).expect("gerar manifesto do instalador");
        let manifesto = manifesto_caminho.display().to_string().replace('\\', "\\\\");
        let rc = format!("1 ICON \"{icone}\"\n1 24 \"{manifesto}\"\n\n1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nFILETYPE 0x1\nBEGIN\n    BLOCK \"StringFileInfo\"\n    BEGIN\n        BLOCK \"041604b0\"\n        BEGIN\n            VALUE \"CompanyName\", \"Muse\"\n            VALUE \"FileDescription\", \"Instalador do Lastro Rust (Edicao Leandro)\"\n            VALUE \"FileVersion\", \"{versao}\"\n            VALUE \"InternalName\", \"LastroRust-Instalador\"\n            VALUE \"OriginalFilename\", \"LastroRust-Instalador.exe\"\n            VALUE \"ProductName\", \"Lastro Rust\"\n            VALUE \"ProductVersion\", \"{versao}\"\n        END\n    END\n    BLOCK \"VarFileInfo\"\n    BEGIN\n        VALUE \"Translation\", 0x416, 1200\n    END\nEND\n");
        let destino = saida.join("instalador-gerado.rc");
        std::fs::write(&destino, rc).expect("gerar .rc do instalador");
        embed_resource::compile(&destino, embed_resource::NONE)
            .manifest_required()
            .expect("embutir icone + versao + manifesto no instalador");
    }
}
