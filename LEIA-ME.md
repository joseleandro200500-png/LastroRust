# Lastro Rust 0.9.15 — Edição Leandro

Monitor de hardware **universal** para Windows 10/11 de 64 bits:
lê sensores em qualquer PC, sem código feito para uma placa só.
Interface e núcleo em Rust original (tao + wry/WebView2); os
sensores completos são um componente opcional declarado — não é
"100% Rust", e está dito na tela Sobre.

**Crédito:** inspirado no [Lastro](https://github.com/murilaiooo/lastro),
de **murilaiooo**, licença Apache 2.0. Nenhum código do original foi
copiado — esta é uma recriação original.

## Novidades da 0.9.15 — Editor da curva em janela grande

A página Tuning GPU ganhou o botão **Editor da curva (janela
grande)**: editor da curva tensão×frequência ocupando a área
útil, com eixos completos (tensão ~700–1225 mV embaixo,
frequência 500–3500 MHz à esquerda), grade densa, pontos
visíveis, linha fantasma da curva da placa, ponto de operação
ao vivo e dica mV/MHz ao passar o mouse. Arrastar/teclado/lock
são os mesmos do editor pequeno; fechar não perde edições e
Aplicar continua pelo fluxo atual com leitura de volta.
Layout inspirado em editores dedicados, sem assets/marca de
terceiros.

## Novidades da 0.9.14 — Tuning CPU AMD estilo Ryzen Master

A página Tuning CPU ganhou a seção **AMD**: Curve Optimizer
todos os núcleos ou por núcleo (slots 0–7, -30..0) e boost
override (-200..+200 MHz sobre o Fmax original), pelo módulo
oficial assinado `RyzenSMU` dos PawnIO.Modules 0.2.12
(LGPL-2.1, embutido sem modificação, hash conferido) na
mailbox RSMU, com mutex Access_PCI, confirmação, pedido×aceito,
originais guardados e restauração no Reset/fechar/desativar.
Leitura: CO por slot, Fmax, PPT/TDC/EDC atuais (PM table
0x540004; outra versão = sem leitura), limites fundidos,
limite térmico e PBO scalar cru declarado. Limites
PPT/TDC/EDC e scalar continuam na BIOS — sem leitura do atual
para restaurar, não são fingidos. Nada reaplicado ao abrir;
escrita SMU vale até reiniciar.

## Novidades da 0.9.13 — correções de segurança e layout

Documento de correções aplicado item a item (backup da 0.9.12
guardado antes): autolimpeza do instalador e atalhos PowerShell
sem interpolar caminho em comando (variável de ambiente, `cmd /D`);
Tuning CPU restaura mesmo após aplicação parcial e nunca grava
`0` no limite de energia sem original lido; limpeza ETW sem
deadlock; checagem de junction fail-closed; handle do módulo
fechado em erro; PL1/PL2 rejeitam infinito; leitura de offset
confere mailbox ocupado/erro; PresentMon segurado aberto entre
hash e execução; explorer por caminho absoluto; chave privada
restrita por SID; verificador Ed25519 rejeita pontos de pequena
ordem (chave pública continua por gerar no PC do dono — até lá
a atualização confia na conta do GitHub, como declarado).
Layout: sliders quebram em tela estreita, tabelas com rolagem
própria sem quebrar o cabeçalho fixo, marca alinhada, contraste
AA, aurora sem blur caro, acessibilidade (aria-label, status,
foco visível, movimento reduzido). Limites de aviso/crítico de
temperatura de disco rotulados como limite, não como temperatura.

## Novidades da 0.9.12 — Tuning CPU estilo ThrottleStop

Página nova **Tuning CPU**: undervolt FIVR (Core/Cache/iGPU,
0 a -150 mV) e limites PL1/PL2 em processador **Intel**, pelo
módulo oficial assinado `IntelMSR` dos PawnIO.Modules 0.2.12
(LGPL-2.1, embutido sem modificação, hash conferido) carregado
no driver PawnIO pelo mesmo componente elevado (um UAC só).
A whitelist do módulo só escreve OC mailbox (0x150) e package
power limit (0x610) — é exatamente o que a página escreve, com
confirmação, leitura de volta pedido×aceito, originais
guardados e restauração no Reset/fechar/desativar. Se a BIOS
travou o undervolt (proteção Plundervolt), a leitura de volta
zerada denuncia e a página diz "travado pela BIOS". Speed
Shift EPP, BD PROCHOT e desligar turbo não estão na whitelist
do módulo: ficam fora, declarados. Em **AMD** a página é
honesta: ThrottleStop não se aplica, Curve Optimizer/PBO é na
BIOS, nenhuma escrita inventada. Nada é reaplicado ao abrir.

## Novidades da 0.9.11 — quarentena de sensores tenta de novo

Print do Leandro no notebook Dell (i5-8265U) na 0.9.10: sensores
ativos, mas "Intel Core i5-8265U (Cpu) não respondeu e foi pulada
nesta sessão" — a quarentena por categoria (0.3.2) era permanente
na sessão, então um timeout passageiro (notebook quente/lento)
matava a temperatura do CPU até reativar os sensores.

Agora a categoria quarentenada **tenta de novo a cada 30 s**, sem
bloquear o ciclo e **sem criar thread nova** se a tentativa
anterior segue pendurada (no máximo uma thread pendurada por
categoria, como antes). Se responder — mesmo atrasada — sai da
quarentena, volta ao quadro e o aviso some da página Sensores,
que agora diz "em quarentena por ora — nova tentativa automática
a cada 30 s". Cada tentativa, retorno e permanência em
quarentena vai para o log.

## Novidades da 0.9.10 — modelos de overlay

Pedido do Leandro: "incluir os modelos de overlay". Na página
Overlay, seletor com prévia e descrição curta; trocar aplica ao
vivo, sem reiniciar o overlay nem pedir UAC de novo, e fica salvo
em `dados.json` (config antiga sem o campo abre no Completo):

- **Completo** — o de sempre: jogo, API, FPS grande, frametime +
  lows, CPU/GPU/RAM/VRAM/clocks e gráfico de frametime.
- **Compacto** — bloco menor: FPS, frametime (com 1% low) e
  CPU/GPU uso+temp em linhas curtas, sem gráfico.
- **Mínimo** — só FPS, com a API gráfica pequena embaixo.
- **Barra horizontal** — faixa fina em uma linha no canto
  escolhido: FPS · frametime · CPU · GPU · RAM (e a API, se
  ligada), presa à largura do monitor do jogo.

Canto, tamanho, opacidade e atalhos continuam valendo em todos os
modelos; os toggles de métricas valem dentro de cada modelo no
que ele mostra (gráfico/VRAM/clocks só no Completo, por exemplo).
A janela nativa redimensiona por modelo sem roubar foco nem
clique, com escala por DPI × tamanho como antes.

## Novidades da 0.9.9 — API gráfica do jogo no overlay

- **Detecção sem injeção:** pelos módulos carregados do processo
  alvo (PSAPI `K32EnumProcessModulesEx`, no gerenciador que já
  conhece o PID): `d3d12.dll` → DirectX 12, `d3d11.dll` →
  DirectX 11, `vulkan-1.dll` → Vulkan, `opengl32.dll` → OpenGL.
  `dxgi.dll` sozinho não identifica (DX11 e DX12 usam).
- **Várias APIs:** aparecem juntas, principal primeiro.
  `d3d11.dll` fora do System32 + Vulkan = provável **DXVK**
  (idem VKD3D para DirectX 12, Zink para OpenGL); sem essa
  assinatura, a principal é estimativa declarada na página.
- **Onde aparece:** linha "API" no overlay e na página Overlay
  (ao vivo, com o texto completo). Liga/desliga nas métricas do
  overlay, persistido em `dados.json` (ligado por padrão).
- **Cache por identidade** (PID + nome + criação): enumera só
  quando o alvo muda; sem principal ainda, tenta de novo a cada
  5 s. Sem custo por frame.
- **Limite honesto:** jogo protegido, com anti-cheat ou elevado
  pode negar listar os módulos — aparece "API sem leitura",
  nunca um chute.

## Novidades da 0.9.8 — correções de tuning + lock real de clock

Documento de correções que o Leandro trouxe (origem Gemini),
avaliado item a item contra o código e a realidade provada na
RTX 5060 dele (curva já escreve/relê, casamento ok, UAC uma vez):

- **Leitura da curva tolerante:** ponto incomum/outro domínio é
  ignorado com log cru, sem abortar a curva; valor numérico
  implausível em ponto do núcleo segue recusando (pode ser layout
  deslocado) com o motivo exato no log.
- **Erro de lock detalhado:** ponto, base, faixa comum piso..teto
  e frequência mínima aceitável p/ achatar naquele ponto.
- **Editor com piso/teto reais:** arraste e teclado presos a
  base ±1000 MHz, igual ao backend.
- **Offsets consistentes:** sem core offset, ponto não editado
  preserva o offset atual da placa; com core, deslocamento
  uniforme explícito sobre a base.
- **Leitura de volta tolerante:** ajuste do driver em ponto
  extremo vira aviso detalhado; erro só com 0 confirmados ou
  divergência grande na maioria.
- **Erros classificados na tela:** sem privilégio (UAC) ×
  casamento NVAPI×NVML × layout V/F rejeitado, com o detalhe cru.
- **Lock real de clock (NVML):** botão "Travar clock no ponto
  (NVML)" fixa min=max na frequência do ponto selecionado pelo
  helper elevado (`nvmlDeviceSetGpuLockedClocks`), estado visível
  na página, "Destravar clock" ao lado, e Reset/fechar/heartbeat
  sempre destravam (`nvmlDeviceResetGpuLockedClocks`) — salvo
  "manter ao fechar". GeForce pode recusar: o erro aparece.

## Novidades da 0.9.7 — parser do temp limit corrigido

- **Print do Leandro (2026-12-28 22:18, 0.9.6):** "Tudo aplicado
  e relido" nos demais itens, mas o temp limit seguiu desabilitado
  com info/status `Some(0)` — ou seja, o NVAPI respondeu sucesso
  e o nosso parser recusou.
- **Causa:** no Info V2 das políticas térmicas o segundo campo é
  **flags**, não count (layout publicado: NvAPIWrapper/NVFC). A
  0.9.6 exigia 1..=4 nesse campo. A 0.9.7 pareia info×status pelo
  mesmo índice (preferência ao controlador GPU; entrada única
  plausível 40..110 °C vale com outro controlador), grava o alvo
  na entrada pareada pelo helper e loga os campos crus uma vez
  para diagnóstico.

## Novidades da 0.9.6 — temp limit pelas políticas térmicas

- **Print do Leandro (2026-12-28 21:26, 0.9.5):** helper elevado
  ativo e Aplicar aceito/relido (curva VF, memória, power, fan);
  único X era o temp limit — o limiar acústico do NVML
  (`ACOUSTIC_CURR`) não lê no GeForce/driver 621.61, nem elevado.
- **Caminho novo:** temp limit pelas **políticas térmicas NVAPI**
  (`ClientThermalPoliciesGetInfo/GetStatus/SetStatus`, o caminho
  das ferramentas de OC; IDs/layouts publicados pela comunidade,
  NvAPIWrapper LGPL-3.0 — só os números, código nosso), com
  leitura do atual/faixa, escrita RMW pelo helper elevado e
  leitura de volta. Limiar acústico NVML fica de reserva.
- **Se nenhum dos dois ler:** controle desabilitado com aviso
  honesto e códigos crus no log — sem faixa conservadora fingindo
  escrita e sem "aplicação parcial" por item indisponível.

## Novidades da 0.9.5 — helper elevado de tuning

- **Print do Leandro (2026-12-28 20:41, RTX 5060):** casamento
  NVAPI×NVML resolvido, mas o Aplicar foi parcial — curva VF e
  fan recusados com `NVAPI_INVALID_USER_PRIVILEGE (-137)`,
  power limit com NVML `Insufficient Permissions (4)`, memória
  e temp limit sem ler o valor atual. O driver exige
  administrador para escrita.
- **Helper elevado:** Aplicar/Reset pede **UAC uma vez** e sobe
  o próprio `LastroRust.exe --tuning-elevado`; o app principal
  segue sem administrador. O helper fica vivo na sessão para o
  tick da curva de fan e a restauração ao fechar, sem UAC a
  cada escrita. Pedido/resposta em arquivo de sessão com token
  aleatório + sequência; o helper revalida/clampa o perfil e
  recusa ação desconhecida. Recusar o UAC mostra o erro na
  página e o resto do programa segue normal. Sem heartbeat do
  app por 20 s, o helper restaura e sai.
- **Memória:** offset atual/escrita pela API nova
  `nvmlDeviceGet/SetClockOffsets`, com fallback à antiga.
  Temp limit lido no helper e devolvido para a página.
- **Tick de fan:** erro de privilégio para o loop com aviso,
  em vez de tentar escrita sem permissão a cada segundo.
- **Portão de release continua:** sem release até a reinspeção
  externa B1–B9 e o teste manual nos dois PCs.

## Novidades da 0.9.4 — Tuning GPU na RTX 5060 real

- **Print do Leandro (2026-12-28 20:02, PC principal):** a página
  lia a placa (RTX 5060, driver 621.61, 127 pontos VF, fan
  50%/1987 RPM, 2647 MHz, 1000 mV, 48 °C), mas três avisos
  desabilitavam a escrita.
- **Casamento NVAPI×NVML:** o PCI exato bus/device não casou
  (o "slot" do NVAPI não é necessariamente o device PCI do
  NVML, e um lado pode não expor PCI). Agora casa por PCI
  exato, PCI só-bus único, ou GPU única dos dois lados com
  mesmo nome/device id — método e valores crus dos dois lados
  sempre no log. Multi-GPU ambíguo continua sem escrever.
- **Memória/temp limit:** o driver GeForce não expôs MinMax
  de memória (tentada também a API nova
  `nvmlDeviceGetClockOffsets`) nem limiares acústicos do temp
  limit. Em vez de desabilitar, faixa conservadora dita na
  tela (memória -1000..+2000 MHz, temp limit 65..90 °C, uso
  próprio); recusa do driver na escrita aparece como erro.
- **Portão de release continua:** sem release até a reinspeção
  externa B1–B9 e o teste manual nos dois PCs.

## Novidades da 0.9.3 — correção da regressão da 0.9.2

- **Regressão da 0.9.2 (bug nosso, 2026-12-28 18:43):** a janela
  abria, mas **todos os botões estavam mortos** — clicar em
  "ativar sensores" não fazia nada, nem UAC aparecia. Causa: no
  IPC (`WebMessageReceived`) o WebView2 reporta
  `Source=about:blank` para a página embutida, não a URI
  `data:...;base64,...` da navegação; a 0.9.2 exigia a URI exata
  também no IPC e recusava todo comando da página.
- **Correção:** o IPC (app e instalador) aceita `about:blank`
  (âncora opcional) **além** da URI exata da sessão. Navegação
  continua só pela URI exata. `about:blank` sozinha não autoriza
  nada: o nonce de sessão continua obrigatório em cada comando
  (o instalador ganhou nonce + CSP nesta versão), com os limites
  de tamanho/taxa do B4 intactos.
- **Portão de release continua:** sem release até a reinspeção
  externa B1–B9 e o teste manual nos dois PCs.

## Novidades da 0.9.2 — correção da regressão da 0.9.1

- **Regressão da 0.9.1 (bug nosso, provado no log do notebook em
  2026-12-28 17:56):** a correção B4 apertou a navegação para só
  `about:blank`, supondo que era essa a origem da página embutida.
  Não é: o wry carrega o HTML com `NavigateToString`, mas o WebView2
  reporta a navegação como `data:text/html;charset=utf-8;base64,...`.
  O programa recusou a **própria página** e abriu transparente/vazio;
  o instalador idem. A 0.9.1 não abre nem instala — não use.
- **Correção:** navegação e IPC aceitam somente a URI **exata** da
  página gerada pelo app nesta sessão (HTML já com versão e nonce),
  com fragmento de âncora opcional. Qualquer outro `data:`, `http:`,
  `file:`, `about:blank` etc. continua recusado; nonce do IPC e CSP
  do B4 permanecem. Log não despeja mais URI inteira (esquema +
  começo + tamanho).
- **Bônus:** instalador enxerga o app aberto pelos mutexes `Global\`,
  `Local\` e nome antigo; manifesto Windows de verdade nos dois
  executáveis (asInvoker, DPI PerMonitorV2, longPath); panic hook
  antes do primeiro log; mensagem de instância única separa "já está
  aberto" de "não consegui criar o mutex".
- **Portão de release continua:** sem release até a reinspeção
  externa B1–B9 e o teste manual nos dois PCs.

## Novidades da 0.9.1 — correções da inspeção externa (sem função nova)

- **Crédito:** esta versão aplica o relatório de inspeção estática e o
  plano de correção produzidos pelos agentes do Leandro sobre a 0.9.0
  (bloqueantes B1–B9, regra fail-closed: sem leitura/faixa/hash/origem
  conhecida, não escreve, não executa, não anuncia sucesso).
- **B1** componente elevado extraído em pasta nova por sessão com ACL
  restrita, sem reparse point, whitelist, arquivos travados e hash
  reconferido antes do UAC; PresentMon reconferido ao ligar o overlay
  e conferido pelo próprio componente; PawnIO idem.
- **B2** atualização reconfere hash/tamanho/versão do executável ao
  aplicar, asset amarrado a este repositório/tag/versão, tag beta e
  downgrade recusados. O `.sha256` vem da mesma release: prova
  integridade contra corrupção, **não autenticidade** — enquanto a
  chave pública Ed25519 não estiver embutida, a atualização confia na
  conta do GitHub que publica a release. O verificador de manifesto
  assinado já está no programa e passa a ser obrigatório quando a
  chave pública for embutida (chave privada fora do GitHub, gerada no
  PC do dono com `publicar-release.ps1 -GerarChave`).
- **B3** instalador/desinstalador/rollback transacionais: falha no meio
  restaura a versão anterior, desinstalação só apaga arquivos
  conhecidos e confirma antes de anunciar sucesso.
- **B4** IPC com origem + nonce de sessão, CSP, navegação só interna,
  confirmação nativa nos comandos críticos, limite de tamanho/taxa.
- **B5/B6** piso/failsafe/restauração de fans impostos no componente
  elevado e no tuning GPU; sem temperatura não aplica curva, faixa
  desconhecida desabilita o controle, reset restaura inclusive o
  limite de temperatura, leitura de volta honesta, DLLs NVIDIA só do
  System32, NVAPI/NVML casados pela mesma GPU (PCI).
- **B7/B8** overlay sem loop de CPU no paint, freeze entra nos lows,
  "só com jogo" exige tela cheia/sem bordas + identidade do processo,
  atalhos só com overlay ativo; sessão de sensores com teto de 90 s
  mesmo sem o componente se apresentar.
- **B9** documentação/licenças atualizadas (`LICENSE` Apache-2.0,
  textos em `licencas/`, crates em `THIRD-PARTY-RUST.md`), versão dos
  executáveis gerada da fonte única (`Cargo.toml`).
- **Portão de release:** a 0.9.1 só vira release depois da reinspeção
  externa item a item e do teste manual nos dois PCs (RTX 5060 e Dell
  Inspiron 3583). Até lá, entregável é para teste/reinspeção.

## Novidades da 0.9.0

- **Fan do notebook estilo NotebookFanControl** (página Fans, bloco
  próprio): detecção de fabricante/modelo, veredito de suporte, curva
  temperatura×percentual editável/salvável (monotônica, piso 20%),
  percentual manual salvável, modos somente leitura/curva/manual e
  **relatório de descoberta somente leitura** para Downloads.
- **Limite honesto, pesquisado em 2026-12-28**: NBFC
  (hirschmann/nbfc) e NBFC-Linux só têm config Dell para Inspiron
  7348/7375, Vostro 3350 e XPS M1530 — **não há config para o Dell
  Inspiron 3583** nem Inspiron 15 3000. Em Dell o caminho conhecido é
  SMM via driver de terceiros (DellFanManagement, GPL-3.0), que não
  embutimos. Resultado: **nenhuma escrita em EC/SMM** nesta versão;
  failsafe desenhado (95 °C → 100%, sem leitura → automático) vale
  quando houver config verificada. Nenhum código/config GPL copiado.

## Novidades da 0.8.0

- **Liquid Glass estilo Apple** (mesma técnica da Muse Calculadora): fundo
  **acrílico real do Windows 11** atrás da janela (DWM
  `DWMSBT_TRANSIENTWINDOW`, desfoque do que está atrás), barra de título
  escura, cantos arredondados, sidebar/cartões/tabelas/banner/sliders em
  **vidro fosco** (translúcido + `backdrop-filter` blur/saturação + brilho
  especular na borda superior + sombra suave), item ativo da sidebar em
  pílula de vidro teal e **auroras teal/azul/violeta** flutuando devagar
  atrás do vidro (só transform, `prefers-reduced-motion` respeitado).
  Legibilidade primeiro: texto e números tabulares sobre vidro escuro,
  cabeçalho fixo da tabela de sensores em vidro mais fechado, blur nunca
  sobre o texto; layout denso HWiNFO/Afterburner, comandos e ids intactos,
  atualização de 1 s continua só nos nós de valor.
- **Desligável**: Configurações → Aparência → "Liquid Glass" (ligado por
  padrão, persistido em `dados.json`); desligar remove o backdrop do DWM e
  o CSS de vidro na hora, voltando ao visual opaco da 0.7.0 — saída se o
  acrílico custar desempenho na TV 4K ou num PC mais fraco. Windows antigo
  que recusar o acrílico não quebra: fica o vidro desenhado na página sobre
  o fundo escuro, e o log registra o que o Windows aceitou/recusou.

## Novidades da 0.7.0

- **Tuning GPU estilo MSI Afterburner** (funções recriadas, interface/assets/
  marca próprios): página nova com monitoramento ao vivo (clock núcleo/memória,
  tensão, temperatura, uso, potência, fan RPM/%, VRAM, mini-gráficos),
  sliders com número editável — Core Clock offset, Memory Clock offset,
  Power Limit %, Temp Limit °C, Fan Speed GPU manual/automático — cada um só
  habilitado se o driver expuser leitura e escrita, com faixa vinda da própria
  placa; **curva de tensão×frequência** arrastável (mouse e teclado), linha
  fantasma da curva atual, ponto de operação ao vivo, **lock** (achata a curva
  a partir do ponto, undervolt clássico), curva monotônica imposta;
  **curva de fan da GPU** por temperatura com failsafe 95 °C → 100%;
  **perfis 1–5 nomeáveis** salvando o conjunto, aplicar só no clique (opção
  "aplicar ao abrir" desligada por padrão), **Reset** geral ao padrão da placa.
- Como fala com a placa: curva VF e fans pela **NVAPI** do driver oficial
  (`nvapi64.dll`), memória/power/temp limit pela **NVML oficial** — sem admin,
  sem BIOS, sem driver modificado, sem contornar limite da placa. As funções
  da curva/fan da NVAPI não são documentadas pela NVIDIA; IDs e layouts são os
  publicados pela comunidade open source (LACT, MIT; LibreHardwareMonitor,
  MPL-2.0), verificados por eles em Blackwell (RTX 5090) — podem mudar entre
  drivers. Por isso: aviso antes do primeiro Aplicar, escrita
  read-modify-write com **leitura de volta** (pedido × aceito na tela), recusa
  do driver vira erro visível, fechar restaura o padrão por padrão (opção
  "manter ao fechar" desligada). A NVIDIA condiciona escrita NVML a
  administrador: sem elevação, memória/power/temp podem ser recusados — o erro
  aparece com o código e o resto continua. **Voltage offset** fica fora (a API
  não expõe offset de tensão de verdade nesta geração; undervolt é pela curva).
  Notebook sem GPU NVIDIA mostra a página honesta, sem controle inventado.
  Offset do núcleo = deslocamento uniforme sobre a curva VF, somado aos
  pontos editados ao aplicar.

## Novidades da 0.6.0

- **Sensores e Peças no layout do HWiNFO** (organização inspirada, ícones e
  visual próprios, dentro da identidade escura/teal da 0.5.1): a página
  **Sensores** vira o "Estado dos sensores" — tabela densa em árvore por
  peça, colunas **Sensor | Atual | Mínimo | Máximo | Média**, valores
  tabulares alinhados, grupo recolhível no clique, busca/filtro, expandir/
  recolher tudo e botão **Zerar estatísticas** (relógio). Mín/Máx/Média são
  da sessão (desde a ativação ou do último zerar, média simples, só na
  memória — nada gravado), para todos os sensores; valor que vira novo
  máximo destaca em vermelho, novo mínimo em azul; sensor sem leitura
  numérica mostra "sem leitura" e "—", nunca número inventado. A estrutura
  da tabela monta uma vez por conjunto de sensores e o tick de 1 segundo
  mexe só nas células — expansão, busca e rolagem sobrevivem.
- **Peças** vira a janela principal estilo HWiNFO: árvore à esquerda
  (Computador, Processador, Placa-mãe, Memória, Adaptador gráfico, Unidades
  de disco, Rede — só o que é detectado de verdade; monitor/áudio/bateria
  sem leitura ficam fora) e painel **Característica | Descrição** à direita
  com os dados reais já coletados (nome do computador, marca/modelo,
  sistema operacional, BIOS, CPU, RAM, GPU/VRAM/driver, volumes e
  temperaturas de disco, interfaces de rede).

## Novidades da 0.5.1

- **Layout modernizado:** navegação com ícones e estado de sensores/atualização
  no rodapé, Início como painel com medidores de CPU/RAM/GPU e faixa de estado
  (sensores, overlay e fans de relance), cartões/tabelas/sliders num sistema
  visual só, janela estreita com menu colapsado e tela 4K com escala maior.
  Nenhuma função mudou; a atualização de 1 segundo continua mexendo só nos
  valores, sem redesenhar a página.

## Modos

- **Normal (padrão):** sem serviço, sem administrador, sem driver.
  CPU/RAM/discos/rede/processos ao vivo, GPU NVIDIA pela
  NVML, histórico local de 7 dias, energia/custo só da GPU, alertas.
  A única rede é a verificação de atualização (abaixo), desligável.
- **Sensores completos (opcional):** página **Sensores** → botão
  "Ativar sensores completos" → o Windows pede UAC uma vez e sobe
  um componente separado (`LastroSensores.exe`, código nosso em C#
  .NET Framework 4.7.2) usando a biblioteca open source
  **LibreHardwareMonitorLib 0.9.6** (MPL-2.0, sem modificação) com o
  driver oficial assinado **PawnIO 2.2.0** (GPL-2.0). Árvore
  genérica de sensores: CPU (temperatura/potência/clocks/carga),
  placa-mãe (temperaturas, fans RPM, voltagens), GPU, memória,
  discos/NVMe, controladores. Leitura é o padrão; escrita só na
  página Fans (abaixo). Temperatura da CPU entra em Início, Temperaturas,
  Histórico (gráfico + CSV) e nos alertas. Recusar o UAC ou
  desativar volta ao modo normal, sem fechar o programa.
- **Overlay em jogo (opcional, novo na 0.3.0):** página **Overlay**
  → "Ativar overlay". Tipo RivaTuner — FPS, frametime médio com
  gráfico, 1% e 0,1% low (janela móvel de 20 s), CPU uso/temp,
  GPU uso/temp/watts, RAM, VRAM e clocks — **sem injetar nada no
  jogo, sem hook e sem limitador de FPS**. Quem mede os quadros é
  o **PresentMon oficial da Intel 2.6.1** (MIT, binário de console
  sem modificação, SHA-256 e Authenticode conferidos antes de
  rodar), lendo eventos ETW fora do processo do jogo, dentro do
  mesmo componente elevado dos sensores (um UAC só para os dois;
  ativar só o overlay também sobe o componente). A janela do
  overlay é Win32 nativa em Rust: transparente, click-through,
  sempre por cima, sem roubar foco, redesenho ~10x/s e escala por
  DPI (4K incluso). Canto (4 opções), tamanho, opacidade,
  métricas liga/desliga, atalho global mostrar/esconder (padrão
  Ctrl+Shift+O), "só com jogo em primeiro plano" e captura de
  sessão (botão ou atalho, padrão Ctrl+Shift+C; resultado com
  média/1%/0,1% low/frametime médio e máximo; CSV pt-BR para
  Downloads). Configurações em `dados.json`, salvas na mutação e
  restauradas ao reabrir. Troca de jogo é detectada pelo processo
  em primeiro plano sem reiniciar a captura ETW. Sem os sensores
  completos, mostra o que o modo normal lê (GPU NVML etc.) e
  nomeia o que falta.

- **Atualização automática (novo na 0.5.0):** ao abrir (depois que
  a janela sobe) e a cada 6 horas, consulta a release mais recente
  de `github.com/joseleandro200500-png/LastroRust` (API pública do
  GitHub, sem token, sem telemetria — é a **única** chamada de
  rede do programa e dá para desligar em **Configurações →
  Atualização**). Achando versão maior, baixa em segundo plano o
  asset do modo detectado (instalado → `LastroRust-Instalador.exe`;
  portátil → `LastroRust.exe`) junto do `.sha256` correspondente e
  **confere o SHA-256 antes de oferecer** — hash errado descarta o
  arquivo e nunca oferece. Pronta, aparece um aviso discreto
  "Atualização X.Y.Z pronta" com **Reiniciar para atualizar** e
  **Depois** (página Sobre/Configurações também mostram o estado e
  têm **Verificar agora**). Aplicar é só no clique: restaura os
  fans ao automático, encerra o componente, troca com backup da
  versão anterior e relança; se a troca falhar, o backup volta e a
  abertura seguinte avisa. **Nunca aplica sozinho, nunca fecha
  forçado.** Sem rede ou sem o repositório publicado, a
  verificação só registra no log e segue, sem popup de erro.
- **Controle de fans (opcional, novo na 0.4.0):** página **Fans**
  (exige os sensores completos ativos). Lista os controles que o
  motor expõe neste PC (placa-mãe, GPU, controladores) com nome,
  hardware, modo atual, percentual lido e RPM casado quando o
  casamento é seguro — sem casamento, mostra só o controle, sem
  RPM inventado. Slider 0–100% + número, **Aplicar** e
  **Automático** por fan e **Voltar todos ao automático**.
  Proteções: piso de 20% (abaixo só marcando explicitamente
  "permitir abaixo de 20%", com aviso); **fechar o programa,
  desativar os sensores ou encerrar a sessão restaura todos os
  fans comandados ao automático antes de sair** (o componente
  também restaura se o pipe de comandos fechar ou o app morrer);
  **failsafe térmico** — temperatura de CPU (ou GPU, no fan da
  GPU) acima de 95 °C com fan manual abaixo de 100% sobe para
  100% e avisa na página/log, voltando ao escolhido abaixo de
  90 °C; percentual aplicado fica lembrado em `dados.json`, mas
  **não é reaplicado sozinho** ao abrir — só pelo botão
  "Reaplicar salvos" ou pela opção "reaplicar ao ativar
  sensores", desligada por padrão. Se o motor não expuser nenhum
  controle (comum em notebook), a página diz isso honestamente e
  a leitura continua normal. Curva por temperatura fica fora
  desta versão (manual + automático + failsafe).

O PawnIO já vem embutido (funciona offline em outro PC) e só
instala no clique, com SHA-256 e assinatura Authenticode
conferidos antes e a janela oficial dele aparecendo — nada
silencioso, nada de site não oficial. Ele é compartilhado com
outros programas (FanControl etc.): desinstalar o Lastro Rust
**não** remove o PawnIO. Licenças, versões e hashes em
`THIRD-PARTY-NOTICES.md`.

**Correção da 0.2.1 (preservada):** a 0.2.0 matava o componente de sensores se
a abertura do motor passasse de 8 segundos (primeira execução,
Defender varrendo as DLLs, discos acordando) — bug nosso de
timeout, visto no PC do Leandro. Agora a abertura tem prazo de
90 segundos com o tempo e a etapa na tela ("abrindo os
sensores… Xs"), o componente manda sinal de vida a cada 2 s
enquanto abre, e só depois do primeiro quadro vale o heartbeat
de 15 s sem leitura. Se falhar, a página Sensores mostra a etapa
onde parou e as últimas linhas do log.

**Correção da 0.3.1:** na 0.3.0, ligar o overlay com os sensores
ativos derrubava os dois no PC do Leandro: o PresentMon capturava
quadros de todos os processos e inundava o canal único com o
componente — o quadro de sensores ficava atrás da fila, o
heartbeat de 15 s expirava e a sessão inteira era desativada.
Agora o overlay filtra na origem (só os quadros do jogo-alvo
atravessam, com um resumo leve de candidatos 1x/s para detectar o
jogo), sensores têm prioridade sobre quadros no canal, lote velho
de overlay é descartado sob pressão em vez de atrasar sensores, e
as falhas são independentes de verdade: um canal parado reinicia
só ele (até 3 tentativas, com a etapa e o trecho do log na tela) e
o outro continua; a sessão inteira só cai se o componente sumir.

**Correção da 0.3.2:** no notebook do Leandro (Intel UHD 620,
SSD SSSTC), o motor de sensores abria mas a primeira leitura
pendurava até o teto de 90 s sem nenhum quadro — algum hardware
não responde ao Update. Agora cada categoria (CPU, placa-mãe,
GPU, memória primeiro; Storage e controladores por último)
atualiza em thread própria com limite (10 s na primeira leitura,
5 s nas seguintes): quem estourar entra em quarentena, é pulada
nos ciclos seguintes (desde a 0.9.11, com nova tentativa
automática a cada 30 s) e a página Sensores avisa nomeando a
peça, enquanto o resto entrega quadro parcial normalmente. O
log registra
antes/depois de cada categoria na primeira leitura, com os ms.

**Correção da 0.3.3:** o log do notebook provou que o problema
não era sensor nem categoria: o componente enviava estado a cada
2 s e quadro a cada 1 s, mas o app só processava os dados do pipe
em rajadas a cada 15 s, quando escrevia um comando — a leitura
por PeekNamedPipe não enxergava os dados entre rajadas. Agora uma
thread leitora mantém uma leitura assíncrona permanente no pipe e
entrega os pedaços ao gerenciador por canal interno; o log de
ritmo registra bytes e linhas lidos a cada 10 s para provar o
fluxo contínuo.

**Correção da 0.3.4:** a leitura assíncrona da 0.3.3 também não
entregou no notebook (só o "olá" chegou; o comando "parar"
atravessava, os dados não). O transporte foi refeito do jeito
mais simples: dois pipes locais síncronos separados por direção
— dados (componente escreve, app lê bloqueado) e comandos (app
escreve, componente lê) — sem nenhuma operação assíncrona de
pipe. O log de ritmo agora sai a cada 10 s mesmo com zero
bytes/linhas na janela, para a falha nunca ficar muda no log.

## Limites honestos

- Placa sem mapeamento conhecido no motor pode mostrar nome
  genérico ("Temperature #3") ou faltar algum sensor. Ausência é
  "sem leitura" com motivo, nunca zero inventado.
- Sem PawnIO instalado, temperatura de CPU e sensores da
  placa-mãe podem não aparecer mesmo com UAC aprovado.
- Sensores de fonte (PSU) e bateria desligados para os sensores
  completos abrirem mais rápido em qualquer PC; CPU, placa-mãe,
  GPU, memória, discos e controladores continuam.
- Overlay funciona em janela e tela cheia sem bordas; tela cheia
  exclusiva antiga pode esconder o overlay (limite de overlay sem
  injeção). Sem injeção não é garantia contra anti-cheat — cada
  jogo tem sua regra. Sem limitador de FPS (painel da NVIDIA ou o
  do jogo resolve).
- Controle de fan só nos controles que o motor expõe; placa-mãe
  depende do mapeamento dele (a B850 AYW ainda não foi
  confirmada) e notebook pode não expor nenhum. Se o componente
  de sensores for morto à força, o último percentual pode ficar
  até reiniciar ou reabrir e clicar em Automático.
- Windows ARM fora desta versão (x64 apenas). Sem controle de
  luzes, sem curva de fan por temperatura, sem rede por programa
  (ETW), sem MCP, sem serviço em
  segundo plano (histórico só com o programa aberto) e sem
  telemetria — a única rede é a verificação de atualização no
  GitHub, desligável em Configurações.

## Arquivos

- `LastroRust.exe` — portátil (embute o componente elevado, o
  PresentMon oficial e o instalador oficial do PawnIO; extrai com
  hash conferido para pasta nova por sessão em `%LOCALAPPDATA%\LastroRust\sensores\sessao-<aleatório>\`
  só ao ativar sensores ou overlay).
- `LastroRust-Instalador.exe` — instalador completo sem admin:
  `%LOCALAPPDATA%\Programs\LastroRust`, atalhos, entrada em
  "Aplicativos instalados" e desinstalador que mantém os dados
  (apagar é opção) e não remove o PawnIO.
- Dados e log em `%LOCALAPPDATA%\LastroRust\` (`log.txt` desde a
  primeira instrução; erro vira mensagem visível + log, nunca
  fechamento silencioso).

Requer o Microsoft Edge WebView2 Runtime (já vem no Windows 11;
no Windows 10 pode precisar instalar o runtime da Microsoft).
Executáveis sem assinatura Authenticode: o SmartScreen pode avisar
na primeira abertura ("Mais informações" → "Executar assim mesmo").

## Compilar

No Linux, com `cargo-xwin`, `llvm-rc` e (para o sidecar) o .NET
SDK 8 em `~/workspace/.dotnet` ou no PATH:

```sh
./compilar-linux-cross.sh
```

Ele recompila o sidecar C# se o SDK estiver presente
(`sensores/compilar-sidecar.sh`, restore do NuGet oficial — rede
só na compilação), roda os testes da lógica pura
(`cargo test --lib`), compila o programa e depois o instalador
(que embute o programa com SHA-256 conferido). Sem o SDK, usa o
`sensores/dist/` já compilado e conferido por hash. Build
universal `x86-64-v2` + CRT estático (`.cargo/config.toml`):
roda em qualquer PC Windows 64 bits moderno.

## Estrutura

- `src/lib.rs` — lógica pura testável: configurações, histórico
  (poda/agregação/CSV), energia/custo, alertas, formatação pt-BR.
- `src/coleta.rs` — coleta sem admin atrás de `cfg(windows)`:
  GetSystemTimes, GlobalMemoryStatusEx, NVML dinâmica,
  GetIfTable2, Toolhelp/GetProcessTimes; registro somente leitura, exceto a exceção declarada do autostart opt-in (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\LastroRust`, só no clique em Configurações, removido ao desligar).
- `src/sensores.rs` — componente elevado: validação do quadro
  JSON (inclui controles de fan) e dos lotes de quadros, seleção
  de temperatura/potência/clock da CPU, piso/failsafe/casamento
  de RPM dos fans como lógica pura, estados, prazos da 0.2.1; no
  Windows, extração
  com hash, pipe local com token + ACL, UAC, PawnIO oficial,
  filtro do jogo em primeiro plano e captura de sessão.
- `src/overlay.rs` — lógica pura do overlay: parser CSV do
  PresentMon 2.6.1 (--v2_metrics), estatísticas de frametime
  (FPS, 1%/0,1% low), janela móvel, filtro de processo, captura
  + CSV pt-BR e configurações.
- `src/overlay_janela.rs` — janela nativa Win32 do overlay
  (transparente, click-through, DPI, atalhos globais).
- `src/sensores_hashes.rs` — SHA-256 de cada arquivo embutido do
  componente (gerado pelo script do sidecar).
- `src/main.rs` + `src/ui.rs` — janela e interface embutida pt-BR.
- `sensores/` — sidecar C# próprio (`Program.cs`, net472;
  sensores, controle de fans com failsafe/restauração e gerência
  do PresentMon) + `dist/` compilado.
  `terceiros/` — instalador oficial do PawnIO, pacote NuGet da
  LibreHardwareMonitorLib e PresentMon oficial 2.6.1, como
  baixados.
- `crates/instalador/` — instalador/desinstalador.

## Publicar uma release (atualização automática)

A atualização automática lê `releases/latest` de
`github.com/joseleandro200500-png/LastroRust`. Cada release precisa
da tag `vX.Y.Z` e dos quatro assets:
`LastroRust-Instalador.exe`, `LastroRust-Instalador.exe.sha256`,
`LastroRust.exe` e `LastroRust.exe.sha256` (os `.sha256` no formato
`<hash>  <nome>`, gerados junto do build). O script
`publicar-release.ps1` (na raiz do código-fonte) gera os `.sha256`
dos executáveis ao lado dele e imprime os comandos `gh` da
publicação — publicar continua sendo decisão manual, o script não
sobe nada sozinho sem o parâmetro `-Publicar`.
