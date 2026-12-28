//! Embute icone + versao no .exe do Windows. Fonte unica de
//! versao: `version` do Cargo.toml (CARGO_PKG_VERSION); o .rc e
//! gerado daqui, nunca editado a mao (B9: recurso dizia 0.6.0
//! num produto 0.9.0).
fn gerar_rc(versao: &str, icone: &std::path::Path, descricao: &str, interno: &str, arquivo: &str) -> String {
    let partes: Vec<&str> = versao.split('.').collect();
    let num = |i: usize| partes.get(i).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let (a, b, c) = (num(0), num(1), num(2));
    let icone = icone.display().to_string().replace('\\', "\\\\");
    format!("1 ICON \"{icone}\"\n\n1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nFILETYPE 0x1\nBEGIN\n    BLOCK \"StringFileInfo\"\n    BEGIN\n        BLOCK \"041604b0\"\n        BEGIN\n            VALUE \"CompanyName\", \"Muse\"\n            VALUE \"FileDescription\", \"{descricao}\"\n            VALUE \"FileVersion\", \"{versao}\"\n            VALUE \"InternalName\", \"{interno}\"\n            VALUE \"OriginalFilename\", \"{arquivo}\"\n            VALUE \"ProductName\", \"Lastro Rust\"\n            VALUE \"ProductVersion\", \"{versao}\"\n        END\n    END\n    BLOCK \"VarFileInfo\"\n    BEGIN\n        VALUE \"Translation\", 0x416, 1200\n    END\nEND\n")
}
fn main() {
    println!("cargo:rerun-if-changed=assets/icone.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let versao = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
        let raiz = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let rc = gerar_rc(&versao, &raiz.join("assets").join("icone.ico"),
            "Lastro Rust - monitor de hardware em Rust (Edicao Leandro, inspirado no Lastro de murilaiooo)",
            "LastroRust", "LastroRust.exe");
        let destino = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icone-gerado.rc");
        std::fs::write(&destino, rc).expect("gerar .rc da versao");
        embed_resource::compile(&destino, embed_resource::NONE)
            .manifest_required()
            .expect("embutir icone + versao no LastroRust.exe");
    }
}
