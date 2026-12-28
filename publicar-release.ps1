# Publicar uma release do Lastro Rust (atualização automática 0.5.0).
#
# A atualização automática lê releases/latest de
# github.com/joseleandro200500-png/LastroRust e exige quatro assets:
#   LastroRust-Instalador.exe          + .sha256
#   LastroRust.exe                     + .sha256
# Sem o .sha256 correspondente o programa NÃO oferece a atualização.
#
# Uso (na pasta com os dois .exe do build):
#   .\publicar-release.ps1 -Versao 0.5.0            # só gera os .sha256 e mostra os comandos
#   .\publicar-release.ps1 -Versao 0.5.0 -Publicar  # gera e publica via gh CLI
#
# Publicar é decisão manual: sem -Publicar, nada sobe.
param(
    [Parameter(Mandatory = $true)][string]$Versao,
    [switch]$Publicar
)
$ErrorActionPreference = "Stop"
$repo = "joseleandro200500-png/LastroRust"
$tag = "v$Versao"
$arquivos = @("LastroRust-Instalador.exe", "LastroRust.exe")

foreach ($arquivo in $arquivos) {
    if (-not (Test-Path $arquivo)) {
        throw "Não achei $arquivo nesta pasta. Rode o build antes (compilar-linux-cross.sh) e copie os dois .exe para cá."
    }
    $hash = (Get-FileHash $arquivo -Algorithm SHA256).Hash.ToLower()
    # Formato sha256sum: "<hash>  <nome>" — é o que o programa lê.
    "$hash  $arquivo" | Out-File -Encoding ascii "$arquivo.sha256"
    Write-Host "$arquivo  SHA-256 $hash"
}

$assets = @(
    "LastroRust-Instalador.exe", "LastroRust-Instalador.exe.sha256",
    "LastroRust.exe", "LastroRust.exe.sha256"
) -join " "

if (-not $Publicar) {
    Write-Host ""
    Write-Host "Arquivos .sha256 gerados. Para publicar (decisão manual):"
    Write-Host "  gh repo create $repo --public   # só na primeira vez, se ainda não existir"
    Write-Host "  gh release create $tag $assets --repo $repo --title `"Lastro Rust $Versao`" --notes `"Versão $Versao do Lastro Rust — Edição Leandro.`""
    Write-Host "Ou rode de novo com -Publicar."
    exit 0
}

# Cria o repositório se ainda não existir (primeira publicação).
gh repo view $repo *> $null
if ($LASTEXITCODE -ne 0) {
    Write-Host "Repositório $repo não existe; criando público..."
    gh repo create $repo --public --description "Lastro Rust — monitor de hardware universal para Windows (Edição Leandro)"
    if ($LASTEXITCODE -ne 0) { throw "gh repo create falhou" }
}
gh release create $tag ($assets -split " ") --repo $repo `
    --title "Lastro Rust $Versao" `
    --notes "Versão $Versao do Lastro Rust — Edição Leandro. Atualização automática confere o SHA-256 antes de oferecer."
if ($LASTEXITCODE -ne 0) { throw "gh release create falhou" }
Write-Host "Release $tag publicada em https://github.com/$repo/releases/tag/$tag"
