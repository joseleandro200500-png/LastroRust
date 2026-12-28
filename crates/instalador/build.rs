//! Build do instalador: icone + versao (gerados da versao do
//! Cargo.toml da raiz — fonte unica, B9) e SHA-256 do
//! LastroRust.exe embutido (HASH_PROGRAMA, conferido na
//! instalacao antes de gravar).
use sha2::{Digest, Sha256};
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
        let rc = format!("1 ICON \"{icone}\"\n\n1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nFILETYPE 0x1\nBEGIN\n    BLOCK \"StringFileInfo\"\n    BEGIN\n        BLOCK \"041604b0\"\n        BEGIN\n            VALUE \"CompanyName\", \"Muse\"\n            VALUE \"FileDescription\", \"Instalador do Lastro Rust (Edicao Leandro)\"\n            VALUE \"FileVersion\", \"{versao}\"\n            VALUE \"InternalName\", \"LastroRust-Instalador\"\n            VALUE \"OriginalFilename\", \"LastroRust-Instalador.exe\"\n            VALUE \"ProductName\", \"Lastro Rust\"\n            VALUE \"ProductVersion\", \"{versao}\"\n        END\n    END\n    BLOCK \"VarFileInfo\"\n    BEGIN\n        VALUE \"Translation\", 0x416, 1200\n    END\nEND\n");
        let destino = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("instalador-gerado.rc");
        std::fs::write(&destino, rc).expect("gerar .rc do instalador");
        embed_resource::compile(&destino, embed_resource::NONE)
            .manifest_required()
            .expect("embutir icone + versao no instalador");
    }
}
