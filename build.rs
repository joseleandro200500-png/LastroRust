//! Embute o icone (e as informacoes de versao) no .exe do Windows.
//! Fora do Windows, nao faz nada.

fn main() {
    println!("cargo:rerun-if-changed=assets/icone.rc");
    println!("cargo:rerun-if-changed=assets/icone.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/icone.rc", embed_resource::NONE)
            .manifest_required()
            .expect("embutir icone + versao no LastroRust.exe");
    }
}
