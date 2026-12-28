//! Embute icone + versao + manifesto no .exe do Windows. Fonte
//! unica de versao: `version` do Cargo.toml (CARGO_PKG_VERSION);
//! o .rc e gerado daqui, nunca editado a mao (B9: recurso dizia
//! 0.6.0 num produto 0.9.0). O manifesto (recurso type 24) nao
//! existia de verdade ate a 0.9.1 apesar do manifest_required()
//! — ele so exige que o .rc compile; quem declara o manifesto e
//! a linha `1 24 "..."` no .rc (0.9.2).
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
fn gerar_rc(versao: &str, icone: &std::path::Path, manifesto: &std::path::Path, descricao: &str, interno: &str, arquivo: &str) -> String {
    let partes: Vec<&str> = versao.split('.').collect();
    let num = |i: usize| partes.get(i).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let (a, b, c) = (num(0), num(1), num(2));
    let icone = icone.display().to_string().replace('\\', "\\\\");
    let manifesto = manifesto.display().to_string().replace('\\', "\\\\");
    format!("1 ICON \"{icone}\"\n1 24 \"{manifesto}\"\n\n1 VERSIONINFO\nFILEVERSION {a},{b},{c},0\nPRODUCTVERSION {a},{b},{c},0\nFILETYPE 0x1\nBEGIN\n    BLOCK \"StringFileInfo\"\n    BEGIN\n        BLOCK \"041604b0\"\n        BEGIN\n            VALUE \"CompanyName\", \"Muse\"\n            VALUE \"FileDescription\", \"{descricao}\"\n            VALUE \"FileVersion\", \"{versao}\"\n            VALUE \"InternalName\", \"{interno}\"\n            VALUE \"OriginalFilename\", \"{arquivo}\"\n            VALUE \"ProductName\", \"Lastro Rust\"\n            VALUE \"ProductVersion\", \"{versao}\"\n        END\n    END\n    BLOCK \"VarFileInfo\"\n    BEGIN\n        VALUE \"Translation\", 0x416, 1200\n    END\nEND\n")
}
fn main() {
    println!("cargo:rerun-if-changed=assets/icone.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let versao = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
        let raiz = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let saida = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let manifesto = saida.join("manifesto.xml");
        std::fs::write(&manifesto, MANIFESTO).expect("gerar manifesto");
        let rc = gerar_rc(&versao, &raiz.join("assets").join("icone.ico"), &manifesto,
            "Lastro Rust - monitor de hardware em Rust (Edicao Leandro, inspirado no Lastro de murilaiooo)",
            "LastroRust", "LastroRust.exe");
        let destino = saida.join("icone-gerado.rc");
        std::fs::write(&destino, rc).expect("gerar .rc da versao");
        embed_resource::compile(&destino, embed_resource::NONE)
            .manifest_required()
            .expect("embutir icone + versao + manifesto no LastroRust.exe");
    }
}
