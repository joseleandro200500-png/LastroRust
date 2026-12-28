#!/usr/bin/env bash
# Compila o sidecar de sensores (C# .NET Framework 4.7.2) e copia
# o resultado para sensores/dist/, gerando src/sensores_hashes.rs
# com o SHA-256 de cada arquivo embutido no LastroRust.exe.
# Precisa do .NET SDK 8 (PATH ou ~/workspace/.dotnet) e de rede
# só na compilação (restore do NuGet oficial). O programa final
# não usa rede.
set -euo pipefail
cd "$(dirname "$0")"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
DOTNET="$(command -v dotnet || true)"
if [ -z "$DOTNET" ] && [ -x "$HOME/workspace/.dotnet/dotnet" ]; then
  DOTNET="$HOME/workspace/.dotnet/dotnet"
fi
if [ -z "$DOTNET" ]; then
  echo "ERRO: .NET SDK nao encontrado (instale em ~/workspace/.dotnet)" >&2
  exit 1
fi
"$DOTNET" build -c Release --locked-mode 2>/dev/null || "$DOTNET" build -c Release
SAIDA="bin/Release/net472/win-x64"
mkdir -p dist
rm -f dist/*.dll dist/*.exe dist/*.config
for arquivo in "$SAIDA"/*.exe "$SAIDA"/*.dll "$SAIDA"/*.config; do
  cp -f "$arquivo" dist/
done
# Hashes fixados no codigo Rust: a extracao confere cada arquivo
# antes de gravar e aborta se divergir.
{
  echo "// Gerado por sensores/compilar-sidecar.sh - nao editar a mao."
  echo "// SHA-256 de cada arquivo embutido do componente de sensores."
  echo "pub const ARQUIVOS_SENSORES: &[(&str, &[u8], &str)] = &["
  # Whitelist (B-observacao): sensores_hashes.rs so dos 15 arquivos
  # conhecidos; qualquer outro em dist/ aborta o build.
  CONHECIDOS="LastroSensores.exe LastroSensores.exe.config LibreHardwareMonitorLib.dll DiskInfoToolkit.dll RAMSPDToolkit-NDD.dll BlackSharp.Core.dll HidSharp.dll System.Buffers.dll System.CodeDom.dll System.Memory.dll System.Numerics.Vectors.dll System.Runtime.CompilerServices.Unsafe.dll System.Security.AccessControl.dll System.Security.Principal.Windows.dll System.Threading.AccessControl.dll"
  for arquivo in dist/*; do
    nome="$(basename "$arquivo")"
    case " $CONHECIDOS " in
      *" $nome "*) ;;
      *) echo "ERRO: arquivo fora da whitelist em dist/: $nome" >&2; exit 1 ;;
    esac
    hash="$(sha256sum "$arquivo" | cut -d' ' -f1)"
    echo "    (\"$nome\", include_bytes!(\"../sensores/dist/$nome\"), \"$hash\"),"
  done
  echo "];"
} > ../src/sensores_hashes.rs
ls -lh dist/
sha256sum dist/*
echo "Pronto: sensores/dist/ + src/sensores_hashes.rs"
