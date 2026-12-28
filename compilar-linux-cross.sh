#!/usr/bin/env bash
# Compila o Lastro Rust + instalador para Windows a partir do Linux
# (cargo-xwin). A ordem importa: o instalador embute o
# LastroRust.exe da raiz (com SHA-256 conferido no build e de novo
# na instalacao, antes de gravar).
# Build universal x86-64-v2 + CRT estatico (.cargo/config.toml):
# roda no PC de casa e no da empresa (nunca znver4).
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
for d in /usr/lib/llvm*/bin; do
  if [ -x "$d/llvm-rc" ]; then export PATH="$d:$PATH"; fi
done
export RC="${RC:-llvm-rc}"

# Sidecar C# de sensores: recompila se houver .NET SDK; senao usa
# o sensores/dist/ ja compilado (hashes conferidos no programa).
if command -v dotnet >/dev/null 2>&1 || [ -x "$HOME/workspace/.dotnet/dotnet" ]; then
  ./sensores/compilar-sidecar.sh
else
  echo "AVISO: sem .NET SDK; usando sensores/dist/ existente"
fi

cargo test --lib --locked --offline
# 1) Programa (com icone + versao embutidos via build.rs)
cargo xwin build --release --locked --offline --target x86_64-pc-windows-msvc -p lastro-rust
cp -f target/x86_64-pc-windows-msvc/release/LastroRust.exe ./LastroRust.exe
# 2) Instalador (embute o exe acima)
cargo xwin build --release --locked --offline --target x86_64-pc-windows-msvc -p lastro-rust-instalador
cp -f target/x86_64-pc-windows-msvc/release/LastroRust-Instalador.exe ./LastroRust-Instalador.exe
sha256sum ./LastroRust.exe ./LastroRust-Instalador.exe
ls -lh ./LastroRust.exe ./LastroRust-Instalador.exe
echo "Pronto: ./LastroRust.exe e ./LastroRust-Instalador.exe"
