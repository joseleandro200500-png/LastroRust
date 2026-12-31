# Componentes de terceiros — Lastro Rust 0.9.5

A interface e o núcleo do Lastro Rust são código original em Rust
(inspirado no Lastro de murilaiooo, Apache 2.0 — nenhum código do
original foi copiado). Os sensores completos e o overlay
(opcionais, só no clique + UAC) usam os componentes abaixo,
**sem modificação**, embutidos no `LastroRust.exe` e extraídos
com SHA-256 conferido para uma pasta nova por sessão
(`%LOCALAPPDATA%\LastroRust\sensores\sessao-<aleatório>\`, ACL só
dono/SYSTEM/Administradores, arquivos travados e reconferidos
antes de executar). Textos completos das licenças em `licencas/`
(MIT, MPL-2.0, GPL-2.0, LGPL-2.1, Unicode-3.0, Unlicense) e
`LICENSE` (Apache-2.0, licença do nosso código). Crates Rust:
`THIRD-PARTY-RUST.md`.

## LibreHardwareMonitorLib 0.9.6 — MPL-2.0

Motor open source de sensores (CPU, placa-mãe, GPU, memória,
discos, controladores). Projeto:
<https://github.com/LibreHardwareMonitor/LibreHardwareMonitor>
(commit do pacote NuGet oficial:
`3d331e3370efb858411f19511373eff65a218701`).
Pacote `librehardwaremonitorlib.0.9.6.nupkg` do NuGet oficial,
SHA-256 `60db5e0d9135f4658b385cae139d3b9eaeac0a8e867d322d20b5dbe4c4039197`.
DLL usada (`runtimes/win-x64/lib/net472/LibreHardwareMonitorLib.dll`),
SHA-256 `6ebc194316536ba61af5be24508ad9fcbb2ecc685e716c12e787c79530f66bf0`.
Código-fonte correspondente: o repositório acima, na tag v0.9.6.
Licença: Mozilla Public License 2.0
(<https://www.mozilla.org/MPL/2.0/>).

Dependências que acompanham a biblioteca (NuGet oficial, sem
modificação):

| Arquivo | Pacote | Licença | SHA-256 |
|---|---|---|---|
| DiskInfoToolkit.dll | DiskInfoToolkit 1.1.2 (Blacktempel) | MPL-2.0 | `1acbf51b3c10c51c986cf43021680d34a2e38d9a5ba652bcfa9a1b5f7fc09800` |
| RAMSPDToolkit-NDD.dll | RAMSPDToolkit-NDD 1.4.2 (Blacktempel) | MPL-2.0 | `b6882354c7c8ec186617e421507743dbfae09c5c1fc24cef76a1d0c0c26651de` |
| BlackSharp.Core.dll | BlackSharp.Core (dependência transitiva) | MPL-2.0 | `cafb93afcc8d8a367e21f619673d05c06887d8964867fed1371f02ded1cd3e23` |
| HidSharp.dll | HidSharp 2.6.4 (James F. Bellinger) | Apache-2.0 | `d86690efde30ea9179f669320f39148853793b743a98b531afeaf30598e22f54` |
| System.Memory.dll | System.Memory 4.6.3 (Microsoft) | MIT | `d5e8e4866f9cfa66f7765660f84b210198893e55335487afe5ebda342c0e913d` |
| System.Buffers.dll | Microsoft | MIT | `2d78d770c9cb997199154ae8c018b9f1d1efbc86729f7264dde6dbad2a12cac3` |
| System.Numerics.Vectors.dll | Microsoft | MIT | `20c2fa81b8c70d651099d762954f285fd4f942e63b2d7217c145dab8d4b2f4c9` |
| System.Runtime.CompilerServices.Unsafe.dll | Microsoft | MIT | `08cbd7278b66f1e68425a82d4b97181a4130d93e3dd91831407aba7212ccdacf` |
| System.CodeDom.dll | Microsoft | MIT | `adab61ffc51ef97ad6f3da0af3aa6fa4324db70f817e6d31fc765f53dc3d2881` |
| System.Threading.AccessControl.dll | System.Threading.AccessControl 10.0.3 (Microsoft) | MIT | `5e3a3902f04f840c0fc1f9c2f249f804f6cfdf7901b2e06778bc2a4603ae4694` |
| System.Security.AccessControl.dll | Microsoft | MIT | `ff14c5f628b9a6798d173aefbba0a43d61e66f715108e2576ac0d3dfab9071d0` |
| System.Security.Principal.Windows.dll | Microsoft | MIT | `b4d8e15adc235d0e858e39b5133e5d00a4baa8c94f4f39e3b5e791b0f9c0c806` |

## PawnIO 2.2.0 — GPL-2.0 (módulos LGPL-2.1)

Driver oficial assinado de acesso a hardware, de namazso:
<https://pawnio.eu/> · fonte <https://github.com/namazso/PawnIO> ·
módulos <https://github.com/namazso/PawnIO.Modules>.
Instalador oficial `PawnIO_setup.exe` (release 2.2.0 do
PawnIO.Setup), embutido sem modificação, SHA-256
`1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032`
(o mesmo do manifesto oficial do winget `namazso.PawnIO`).
Ele só é executado no clique do usuário, depois de conferir
SHA-256 e assinatura Authenticode, com a janela oficial dele
aparecendo. Código-fonte correspondente: os repositórios acima.
Licença: GNU GPL v2 ou posterior (driver, com exceção de
interface IOCTL) e GNU LGPL v2.1 (módulos/biblioteca de usuário).
O PawnIO é compartilhado com outros programas; desinstalar o
Lastro Rust não o remove.

Módulo `IntelMSR.bin` da release oficial **0.2.12** dos
PawnIO.Modules (LGPL-2.1), embutido sem modificação em
`terceiros/IntelMSR.bin`, 5.452 bytes, SHA-256
`30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12`
(zip oficial `release_0_2_12.zip` SHA-256
`09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d`).
É ele que a página Tuning CPU carrega no driver para ler MSRs
Intel e escrever só a whitelist do módulo (OC mailbox 0x150 e
package power limit 0x610); hash conferido antes de carregar.

Módulo `RyzenSMU.bin` da mesma release oficial **0.2.12** dos
PawnIO.Modules (LGPL-2.1), embutido sem modificação em
`terceiros/RyzenSMU.bin`, 50.764 bytes, SHA-256
`301d9ca397108e09f31bfbd5ac4c9bb4f352a5de68532c32db3ba7ddcde93450`.
É ele que a página Tuning CPU carrega no driver em AMD para
falar com a mailbox RSMU (Curve Optimizer, boost Fmax, PM
table); hash conferido antes de carregar.
Texto da licença em `licencas/PawnIO-Modulos-COPYING.txt` e
`licencas/LGPL-2.1.txt`; fonte no repositório acima.

## PresentMon 2.6.1 — MIT

Ferramenta oficial da Intel para medir quadros de aplicações via
ETW (fora do processo do jogo, sem injeção). Projeto:
<https://github.com/GameTechDev/PresentMon> (tag v2.6.1).
Binário de console oficial `PresentMon-2.6.1-x64.exe` da release
v2.6.1, embutido sem modificação, 980.320 bytes, SHA-256
`809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a`.
Ele só roda quando o usuário ativa o overlay, depois de conferir
SHA-256 e assinatura Authenticode, como processo filho do nosso
componente elevado, com sessão ETW nomeada própria encerrada ao
desligar. Flags usadas (documentação oficial do app de console):
`--output_stdout --no_console_stats --v2_metrics --session_name
--stop_existing_session --exclude` (e
`--terminate_existing_session` na limpeza).
Código-fonte correspondente: o repositório acima, na tag v2.6.1.
Licença: MIT (<https://opensource.org/licenses/MIT>) —
Copyright (c) Intel Corporation. O aviso de copyright e a
licença acompanham o código-fonte correspondente.

## Nosso componente

`LastroSensores.exe` é código nosso (`sensores/Program.cs`,
incluído no zip de código-fonte), .NET Framework 4.7.2. Lê os
sensores e, desde a 0.4.0, **escreve fans** — só no clique do
usuário na página Fans, com piso de 20% imposto no próprio
componente (abaixo só com marca explícita), failsafe térmico e
restauração ao automático ao fechar/desativar/cair.
SHA-256 desta build: ver `src/sensores_hashes.rs` (conferido na
extração, arquivo a arquivo).

## Layouts NVAPI da curva VF e dos fans da GPU — LACT (MIT) e LibreHardwareMonitor (MPL-2.0)

A página Tuning GPU fala com o driver oficial NVIDIA pela NVAPI
(`nvapi64.dll`) e pela NVML. As funções da curva de
tensão×frequência (`ClkVfPointsGetInfo/GetStatus/GetControl/SetControl`)
e dos fans da GPU (`ClientFanCoolersGetStatus/GetControl/SetControl`)
não são documentadas pela NVIDIA. Os IDs de função e os layouts de
estrutura usados são fatos publicados pela comunidade open source:
LACT (<https://github.com/ilya-zlobintsev/LACT>, licença MIT, issue
#936 e código do daemon) e LibreHardwareMonitor
(<https://github.com/LibreHardwareMonitor/LibreHardwareMonitor>,
MPL-2.0, `NvApi.cs`). Nenhum código desses projetos foi copiado; a
implementação em `src/tuning.rs` é original, escrita a partir dos
IDs/layouts publicados, com crédito aqui e no LEIA-ME. O temp
limit (0.9.6) usa as políticas térmicas NVAPI
(`ClientThermalPoliciesGetInfo/GetStatus/SetStatus`); IDs e
layouts publicados pelo NvAPIWrapper
(<https://github.com/falahati/NvAPIWrapper>, LGPL-3.0) — só os
números, nenhum código copiado. Nenhum binário
deles é distribuído. MSI Afterburner é marca da MSI; nenhuma
interface, asset ou marca dele foi copiada — só as funções foram
recriadas.

## NotebookFanControl / NBFC-Linux — pesquisa, nenhum código copiado

As funções de fan de notebook (0.9.0) são recriação inspirada no
NotebookFanControl de Stefan Hirschmann
(<https://github.com/hirschmann/nbfc>, GPL) e no NBFC-Linux
(<https://github.com/nbfc-linux/nbfc-linux>). Nenhum código nem
arquivo de configuração deles foi copiado ou é distribuído; a
pesquisa só constatou quais modelos Dell têm config pública
(Inspiron 7348/7375, Vostro 3350, XPS M1530) e que o Inspiron 3583
não tem. NotebookFanControl é nome do projeto original; nenhuma
interface, asset ou marca foi copiada.
