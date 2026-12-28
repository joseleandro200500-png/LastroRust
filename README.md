# Lastro Rust — Edição Leandro

Monitor de hardware **universal** para Windows 10/11 de 64 bits, em
Rust: temperaturas, fans, histórico, energia, rede, programas,
alertas, overlay em jogo tipo RivaTuner e controle de fans — lendo
sensores em qualquer PC, sem código feito para uma placa só.

**Crédito:** inspirado no [Lastro](https://github.com/murilaiooo/lastro),
de **murilaiooo**, licença Apache 2.0. Nenhum código do original foi
copiado — esta é uma recriação original em Rust.

## Escopo honesto

- Interface e núcleo em **Rust original** (tao + wry/WebView2).
- **Modo normal:** sem serviço, sem administrador, sem driver.
  CPU/RAM/discos/rede/processos ao vivo, GPU NVIDIA pela NVML,
  histórico local de 7 dias, energia/custo da GPU, alertas. A única
  rede é a verificação de atualização no GitHub, desligável.
- **Sensores completos (opcional, com UAC):** componente separado
  declarado usando a **LibreHardwareMonitorLib 0.9.6** (MPL-2.0, sem
  modificação) e o driver oficial assinado **PawnIO 2.2.0** — ou
  seja, não é "100% Rust", e está dito na tela Sobre do programa.
- **Overlay em jogo:** FPS/frametime/1% low via **PresentMon oficial
  da Intel 2.6.1** (MIT, sem modificação), lendo ETW fora do jogo —
  sem injeção, sem hook e sem limitador de FPS.
- **Controle de fans:** somente nos controles que o motor expõe,
  com piso de segurança, restauração ao automático ao fechar e
  failsafe térmico. Notebooks em geral não expõem controle de fan.
- **Tuning GPU estilo Afterburner:** curva de tensão×frequência com
  lock, offsets, power/temp limit, fan/curva de fan da GPU e perfis
  1–5, só pelas APIs do driver oficial NVIDIA (NVAPI/NVML), faixa da
  placa, leitura de volta e restauração ao fechar por padrão.

Detalhes, limites e instruções completas em [LEIA-ME.md](LEIA-ME.md);
componentes de terceiros em
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Download

Instalador e portátil na página de
[Releases](https://github.com/joseleandro200500-png/LastroRust/releases),
com SHA-256 ao lado. O programa verifica atualização sozinho
(desligável) e só aplica no clique do usuário.
