# Publicar uma release do Lastro Rust (atualização automática).
#
# A atualização automática lê releases/latest de
# github.com/joseleandro200500-png/LastroRust e exige:
#   LastroRust-Instalador.exe          + .sha256
#   LastroRust.exe                     + .sha256
# Sem o .sha256 correspondente o programa NÃO oferece a atualização.
# A URL de cada asset precisa ser exatamente a deste repositório e
# desta tag, a tag precisa ser final vX.Y.Z (beta é recusado pelo
# programa mesmo com prerelease:false) e a versão do recurso dos
# exes precisa ser a versão anunciada.
#
# Autenticidade (B2): com a chave privada Ed25519 fora do repo
# (gerar uma vez com -GerarChave), este script assina
# manifesto.txt (versão + SHA-256 dos dois exes) e publica
# manifesto.txt + manifesto.txt.sig junto. O programa só EXIGE a
# assinatura depois que a chave pública for embutida em
# src/atualizacao.rs (CHAVE_PUBLICA_ED25519). Sem chave, a release
# sai sem manifesto e a atualização confia na conta do GitHub —
# o script avisa alto e claro; o LEIA-ME declara o mesmo.
# A chave privada NUNCA entra no repositório nem na release.
#
# Uso (na pasta com os dois .exe do build):
#   .\publicar-release.ps1 -GerarChave               # uma vez: cria a chave fora do repo
#   .\publicar-release.ps1 -Versao 0.9.1             # valida, gera .sha256/manifesto, mostra comandos
#   .\publicar-release.ps1 -Versao 0.9.1 -Publicar   # publica via gh CLI
#
# Publicar exige a tag já criada e enviada (git tag v0.9.1 &&
# git push origin v0.9.1): a release é criada com --verify-tag.
# Se o repositório não existir, o script pede confirmação
# explícita antes de criar — nunca cria público em silêncio.
param(
    [string]$Versao,
    [switch]$Publicar,
    [switch]$GerarChave,
    [string]$ChavePrivada = (Join-Path $HOME ".config\lastro-rust\chave-ed25519.pem")
)
$ErrorActionPreference = "Stop"
$repo = "joseleandro200500-png/LastroRust"

function Achar-OpenSSL {
    $cmd = Get-Command openssl -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($candidato in @(
        "C:\Program Files\Git\usr\bin\openssl.exe",
        "C:\Program Files\OpenSSL-Win64\bin\openssl.exe"
    )) {
        if (Test-Path $candidato) { return $candidato }
    }
    return $null
}

function Chave-Fora-Do-Repo([string]$caminho) {
    $absoluto = [IO.Path]::GetFullPath($caminho)
    $pastaScript = [IO.Path]::GetFullPath($PSScriptRoot)
    $pastaAtual = [IO.Path]::GetFullPath((Get-Location).Path)
    foreach ($pasta in @($pastaScript, $pastaAtual)) {
        if ($absoluto.StartsWith($pasta + [IO.Path]::DirectorySeparatorChar,
                [StringComparison]::OrdinalIgnoreCase)) {
            throw "A chave privada NÃO pode ficar dentro do repositório/pasta do projeto: $absoluto"
        }
    }
    return $absoluto
}

function Mostrar-ChavePublica([string]$openssl, [string]$chave) {
    $der = Join-Path $env:TEMP "lastro-rust-pubkey.der"
    & $openssl pkey -in $chave -pubout -outform DER -out $der
    if ($LASTEXITCODE -ne 0) { throw "openssl pkey (pública) falhou" }
    $bytes = [IO.File]::ReadAllBytes($der)
    Remove-Item $der -Force -ErrorAction SilentlyContinue
    if ($bytes.Length -lt 32) { throw "chave pública DER inesperada" }
    $publica = $bytes[($bytes.Length - 32)..($bytes.Length - 1)]
    $hex = -join ($publica | ForEach-Object { $_.ToString("x2") })
    Write-Host "Chave PÚBLICA Ed25519 (hex): $hex"
    Write-Host "Embutir em src/atualizacao.rs (CHAVE_PUBLICA_ED25519) para o programa passar a EXIGIR manifesto assinado."
    return $hex
}

if ($GerarChave) {
    $chave = Chave-Fora-Do-Repo $ChavePrivada
    if (Test-Path $chave) {
        throw "Já existe chave em $chave — não sobrescrevo. Apague manualmente só se tiver certeza (releases antigas foram assinadas com ela)."
    }
    $openssl = Achar-OpenSSL
    if (-not $openssl) {
        throw "Não achei o openssl (instale o Git for Windows ou o OpenSSL). Sem ele não gero nem assino."
    }
    $pastaChave = Split-Path $chave -Parent
    New-Item -ItemType Directory -Force $pastaChave | Out-Null
    & $openssl genpkey -algorithm ED25519 -out $chave
    if ($LASTEXITCODE -ne 0) { throw "openssl genpkey falhou" }
    # Permissão restrita: só o teu usuário lê a chave privada.
    # Pelo SID, não pelo nome: nome com espaço/domínio pode
    # resolver para outra conta ou falhar no icacls.
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    & icacls $chave /inheritance:r /grant:r "*$($sid):F" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "icacls não restringiu a permissão de $chave — confira manualmente quem pode ler esse arquivo."
    }
    Write-Host "Chave privada criada FORA do repo: $chave"
    Write-Host "Faça backup dela fora do PC (pendrive/cofre). Se perder, releases futuras não assinam com a mesma chave e o programa vai recusar manifesto de outra chave."
    Mostrar-ChavePublica $openssl $chave | Out-Null
    exit 0
}

if (-not $Versao) {
    throw "Informe -Versao X.Y.Z (ou -GerarChave para criar a chave de assinatura)."
}
if ($Versao -notmatch '^\d+\.\d+\.\d+$') {
    throw "Versão inválida: '$Versao'. Só final X.Y.Z (o programa recusa -beta e afins)."
}
$tag = "v$Versao"
$arquivos = @("LastroRust-Instalador.exe", "LastroRust.exe")
$hashes = @{}

foreach ($arquivo in $arquivos) {
    if (-not (Test-Path $arquivo)) {
        throw "Não achei $arquivo nesta pasta. Rode o build antes (compilar-linux-cross.sh) e copie os dois .exe para cá."
    }
    $item = Get-Item $arquivo
    if ($item.Length -lt 100000) {
        throw "$arquivo tem só $($item.Length) bytes — não parece o exe do build."
    }
    $inicio = [IO.File]::ReadAllBytes($item.FullName)[0..1]
    if ($inicio[0] -ne 0x4D -or $inicio[1] -ne 0x5A) {
        throw "$arquivo não começa com MZ — não é um executável Windows válido."
    }
    # Versão do recurso precisa ser a anunciada (o programa
    # confere no download e ao aplicar; divergência = recusa).
    $versaoRecurso = $item.VersionInfo.FileVersion
    if (-not $versaoRecurso) {
        throw "$arquivo não tem versão de recurso (FileVersion). Corrija o .rc/build antes de publicar."
    }
    $partes = $versaoRecurso.Split(".")
    $recursoXYZ = ($partes[0..2] -join ".")
    if ($recursoXYZ -ne $Versao) {
        throw "$arquivo tem FileVersion $versaoRecurso, mas a release anunciada é $Versao. Recompile com a versão certa — o programa recusaria esta atualização."
    }
    $hash = (Get-FileHash $arquivo -Algorithm SHA256).Hash.ToLower()
    $hashes[$arquivo] = $hash
    # Formato sha256sum: "<hash>  <nome>" — é o que o programa lê.
    "$hash  $arquivo" | Out-File -Encoding ascii "$arquivo.sha256"
    Write-Host "$arquivo  FileVersion $versaoRecurso  SHA-256 $hash"
}

# Manifesto assinado, se houver chave fora do repo.
$assets = @(
    "LastroRust-Instalador.exe", "LastroRust-Instalador.exe.sha256",
    "LastroRust.exe", "LastroRust.exe.sha256"
)
$chave = Chave-Fora-Do-Repo $ChavePrivada
if (Test-Path $chave) {
    $openssl = Achar-OpenSSL
    if (-not $openssl) {
        throw "Há chave em $chave mas não achei o openssl para assinar. Instale o Git for Windows/OpenSSL ou remova a chave conscientemente."
    }
    # Formato exato que o programa lê (LF, ASCII, sem BOM):
    $manifesto = "versao=$Versao`n" +
        "LastroRust.exe=$($hashes['LastroRust.exe'])`n" +
        "LastroRust-Instalador.exe=$($hashes['LastroRust-Instalador.exe'])`n"
    [IO.File]::WriteAllText(
        (Join-Path (Get-Location) "manifesto.txt"),
        $manifesto,
        [Text.Encoding]::ASCII)
    $sigBin = Join-Path $env:TEMP "lastro-rust-manifesto.sig.bin"
    & $openssl pkeyutl -sign -inkey $chave -rawin -in manifesto.txt -out $sigBin
    if ($LASTEXITCODE -ne 0) { throw "assinatura do manifesto falhou" }
    # Confere a própria assinatura antes de publicar qualquer coisa.
    $pubPem = Join-Path $env:TEMP "lastro-rust-pubkey.pem"
    & $openssl pkey -in $chave -pubout -out $pubPem
    if ($LASTEXITCODE -ne 0) { throw "openssl pkey (pública) falhou" }
    & $openssl pkeyutl -verify -pubin -inkey $pubPem -rawin -in manifesto.txt -sigfile $sigBin | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "a assinatura gerada NÃO conferiu na verificação local — nada publicado" }
    Remove-Item $pubPem -Force -ErrorAction SilentlyContinue
    $sigBytes = [IO.File]::ReadAllBytes($sigBin)
    Remove-Item $sigBin -Force -ErrorAction SilentlyContinue
    if ($sigBytes.Length -ne 64) { throw "assinatura com $($sigBytes.Length) bytes (esperado 64)" }
    $sigHex = -join ($sigBytes | ForEach-Object { $_.ToString("x2") })
    [IO.File]::WriteAllText(
        (Join-Path (Get-Location) "manifesto.txt.sig"),
        $sigHex + "`n",
        [Text.Encoding]::ASCII)
    $assets += @("manifesto.txt", "manifesto.txt.sig")
    Write-Host "Manifesto assinado (Ed25519) e verificado localmente."
    Mostrar-ChavePublica $openssl $chave | Out-Null
} else {
    Write-Warning "SEM ASSINATURA: não há chave em $chave."
    Write-Warning "A release sai só com SHA-256 da mesma release: isso prova integridade, NÃO autenticidade — a atualização confia na conta do GitHub."
    Write-Warning "Para assinar: .\publicar-release.ps1 -GerarChave (uma vez), embuta a chave pública no programa e publique de novo."
    # Manifesto velho sem assinatura quebraria a escolha de assets
    # do programa; não deixa sobrar na pasta como se fosse desta.
    Remove-Item manifesto.txt, manifesto.txt.sig -Force -ErrorAction SilentlyContinue
}

$assetsTexto = $assets -join " "

if (-not $Publicar) {
    Write-Host ""
    Write-Host "Validação ok. Arquivos gerados: $($assets -join ', ')"
    Write-Host "Para publicar (decisão manual), com a tag já enviada:"
    Write-Host "  git tag $tag; git push origin $tag"
    Write-Host "  gh release create $tag $assetsTexto --repo $repo --verify-tag --title `"Lastro Rust $Versao`" --notes `"Versão $Versao do Lastro Rust — Edição Leandro.`""
    Write-Host "Ou rode de novo com -Publicar."
    exit 0
}

# Repositório: nunca criar público sem confirmação explícita.
# (Sondas gh com EAP Continue: no PS 5.1, stderr de exe nativo
# com EAP Stop viraria erro terminante antes do $LASTEXITCODE.)
$ErrorActionPreference = "Continue"
gh repo view $repo --json visibility --jq .visibility *> $null
$codigoRepo = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($codigoRepo -ne 0) {
    Write-Warning "O repositório $repo não existe (ou o gh não está autenticado)."
    $resposta = Read-Host "Criar o repositório PÚBLICO $repo agora? Digite CRIAR para confirmar"
    if ($resposta -ne "CRIAR") {
        throw "Publicação abortada: repositório não criado."
    }
    gh repo create $repo --public --description "Lastro Rust — monitor de hardware universal para Windows (Edição Leandro)"
    if ($LASTEXITCODE -ne 0) { throw "gh repo create falhou" }
} else {
    $visibilidade = gh repo view $repo --json visibility --jq .visibility
    if ($LASTEXITCODE -ne 0) { throw "gh repo view falhou" }
    if ($visibilidade -ne "PUBLIC") {
        throw "O repositório $repo está $visibilidade: a atualização automática (sem login) não enxerga release privada. Torne público ou não publique."
    }
}

# Tag precisa existir no remoto; --verify-tag amarra a release a ela.
$ErrorActionPreference = "Continue"
gh api "repos/$repo/git/ref/tags/$tag" *> $null
$codigoTag = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($codigoTag -ne 0) {
    throw "A tag $tag não existe no GitHub. Crie e envie antes: git tag $tag; git push origin $tag"
}
$ErrorActionPreference = "Continue"
gh release view $tag --repo $repo *> $null
$codigoRelease = $LASTEXITCODE
$ErrorActionPreference = "Stop"
if ($codigoRelease -eq 0) {
    throw "Já existe release $tag em $repo — não sobrescrevo. Suba a versão ou apague a release manualmente."
}

gh release create $tag $assets --repo $repo --verify-tag `
    --title "Lastro Rust $Versao" `
    --notes "Versão $Versao do Lastro Rust — Edição Leandro. Atualização automática confere SHA-256, versão do exe e (com chave embutida) manifesto assinado antes de oferecer."
if ($LASTEXITCODE -ne 0) { throw "gh release create falhou" }
Write-Host "Release $tag publicada em https://github.com/$repo/releases/tag/$tag"
Write-Host "Confira os assets na página antes de anunciar: $($assets -join ', ')"
