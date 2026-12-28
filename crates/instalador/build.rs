//! Build do instalador:
//! - embute icone + versao no .exe (Windows);
//! - calcula o SHA-256 do LastroRust.exe que vai embutido e
//!   entrega como HASH_PROGRAMA: na instalacao, o instalador
//!   confere o hash antes de gravar qualquer arquivo.

use sha2::{Digest, Sha256};

fn main() {
    let exe = std::path::Path::new("../../LastroRust.exe");
    println!("cargo:rerun-if-changed=../../LastroRust.exe");
    println!("cargo:rerun-if-changed=assets/instalador.rc");
    println!("cargo:rerun-if-changed=../../assets/icone.ico");

    let alvo_windows = std::env::var("TARGET")
        .map(|t| t.contains("windows"))
        .unwrap_or(false);

    match std::fs::read(exe) {
        Ok(bytes) => {
            let hash = format!("{:x}", Sha256::digest(&bytes));
            println!("cargo:rustc-env=HASH_PROGRAMA={hash}");
            println!("cargo:rustc-env=TAMANHO_PROGRAMA={}", bytes.len());
        }
        Err(erro) => {
            if alvo_windows {
                panic!(
                    "LastroRust.exe nao encontrado na raiz do projeto \
                     (compile o programa antes do instalador): {erro}"
                );
            }
            println!("cargo:rustc-env=HASH_PROGRAMA=");
            println!("cargo:rustc-env=TAMANHO_PROGRAMA=0");
            println!("cargo:warning=LastroRust.exe ausente: {erro}");
        }
    }

    if alvo_windows {
        embed_resource::compile("assets/instalador.rc", embed_resource::NONE)
            .manifest_required()
            .expect("embutir icone + versao no instalador");
    }
}
