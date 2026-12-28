//! Interface embutida (HTML/CSS/JS) do Lastro Rust. Sem nenhum
//! recurso externo: nada de rede, fonte ou script de fora.

pub const HTML: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<title>Lastro Rust __VERSAO__ — Edição Leandro</title>
<style>
  * { box-sizing: border-box; margin: 0; padding: 0; }
  :root {
    --fundo:#0b1220; --painel:#121c2e; --painel2:#16233a; --borda:#22334f;
    --texto:#e2e8f0; --fraco:#94a3b8; --teal:#2dd4bf; --ambar:#fbbf24;
    --vermelho:#f87171; --azul:#38bdf8;
  }
  body { background:var(--fundo); color:var(--texto);
         font-family:"Segoe UI", system-ui, sans-serif; font-size:14px;
         display:flex; height:100vh; overflow:hidden; }
  nav { width:196px; flex:0 0 196px; background:#0d1626; border-right:1px solid var(--borda);
        padding:18px 12px; display:flex; flex-direction:column; gap:4px; }
  nav .marca { font-size:19px; font-weight:700; padding:2px 10px 2px; }
  nav .marca span { color:var(--teal); }
  nav .sub { color:var(--fraco); font-size:11px; padding:0 10px 14px; }
  nav button { background:none; border:none; color:var(--fraco); text-align:left;
        padding:9px 12px; border-radius:9px; font-size:14px; cursor:pointer; }
  nav button:hover { background:var(--painel); color:var(--texto); }
  nav button.ativo { background:var(--painel2); color:var(--teal); font-weight:600; }
  nav .rodape { margin-top:auto; color:var(--fraco); font-size:11px; padding:10px; line-height:1.5; }
  main { flex:1; overflow-y:auto; padding:22px 26px 40px; }
  h1 { font-size:22px; margin-bottom:4px; }
  h2 { font-size:16px; margin:20px 0 10px; }
  .descricao { color:var(--fraco); margin-bottom:16px; }
  .pagina { display:none; }
  .pagina.ativa { display:block; }
  #banner { display:none; background:#3b1d1d; border:1px solid var(--vermelho);
        color:#fecaca; border-radius:10px; padding:11px 14px; margin-bottom:14px; }
  #aviso { display:none; background:#12312b; border:1px solid var(--teal);
        color:#ccfbf1; border-radius:10px; padding:11px 14px; margin-bottom:14px;
        white-space:pre-wrap; }
  #aviso.erro { background:#3b1d1d; border-color:var(--vermelho); color:#fecaca; }
  #banner-atualizacao { display:none; background:#12312b; border:1px solid var(--teal);
        color:#ccfbf1; border-radius:10px; padding:11px 14px; margin-bottom:14px;
        align-items:center; gap:12px; flex-wrap:wrap; }
  #banner-atualizacao .texto { flex:1; min-width:220px; }
  .grade { display:grid; grid-template-columns:repeat(auto-fit,minmax(215px,1fr)); gap:14px; }
  .cartao { background:var(--painel); border:1px solid var(--borda); border-radius:14px;
        padding:15px 16px; }
  .cartao .rotulo { color:var(--fraco); font-size:12px; text-transform:uppercase;
        letter-spacing:.06em; margin-bottom:5px; }
  .cartao .valor { font-size:27px; font-weight:700; line-height:1.15; }
  .cartao .valor small { font-size:14px; color:var(--fraco); font-weight:400; }
  .cartao .detalhe { color:var(--fraco); font-size:12px; margin-top:5px; line-height:1.5; }
  .cartao canvas { width:100%; height:44px; margin-top:9px; display:block; }
  .frase { font-size:17px; margin:2px 0 16px; }
  .barra { height:9px; background:#0d1626; border-radius:99px; overflow:hidden; margin-top:9px; }
  .barra > div { height:100%; background:var(--teal); border-radius:99px; transition:width .5s; }
  .barra > div.quente { background:var(--ambar); }
  .barra > div.critico { background:var(--vermelho); }
  table { width:100%; border-collapse:collapse; background:var(--painel);
        border:1px solid var(--borda); border-radius:12px; overflow:hidden; }
  th, td { text-align:left; padding:8px 12px; border-bottom:1px solid var(--borda); }
  th { color:var(--fraco); font-size:12px; text-transform:uppercase; letter-spacing:.05em; }
  tr:last-child td { border-bottom:none; }
  td.num, th.num { text-align:right; font-variant-numeric:tabular-nums; }
  .nota { color:var(--fraco); font-size:12.5px; line-height:1.6; margin-top:10px; }
  .sem { color:var(--ambar); }
  .duas { display:grid; grid-template-columns:1fr 1fr; gap:14px; }
  @media (max-width:900px){ .duas{grid-template-columns:1fr;} }
  button.acao { background:var(--teal); color:#04241f; border:none; border-radius:9px;
        padding:9px 16px; font-size:14px; font-weight:600; cursor:pointer; }
  button.acao:hover { filter:brightness(1.1); }
  button.secundario { background:var(--painel2); color:var(--texto);
        border:1px solid var(--borda); }
  button.perigo { background:#3b1d1d; color:#fecaca; border:1px solid var(--vermelho); }
  button.periodo.ativo { background:var(--teal); color:#04241f; border-color:var(--teal); }
  .linha-botoes { display:flex; gap:9px; flex-wrap:wrap; margin:12px 0; }
  label.campo { display:block; margin:14px 0 5px; color:var(--fraco); font-size:13px; }
  input[type=number], input[type=text], input[type=search] {
        background:#0d1626; border:1px solid var(--borda); color:var(--texto);
        border-radius:9px; padding:9px 12px; font-size:14px; width:220px; }
  input[type=search] { width:340px; max-width:100%; margin-bottom:12px; }
  .interruptor { display:flex; align-items:center; gap:10px; margin:16px 0; cursor:pointer; }
  .interruptor input { width:18px; height:18px; accent-color:var(--teal); }
  .grafico-grande { width:100%; height:150px; display:block; }
  ul.lista { margin:8px 0 8px 20px; line-height:1.75; color:var(--fraco); }
  ul.lista b { color:var(--texto); }
  a { color:var(--azul); }
  .mono { font-family:Consolas, monospace; font-size:12.5px; color:var(--fraco);
        word-break:break-all; }
  select { background:#0d1626; border:1px solid var(--borda); color:var(--texto);
        border-radius:9px; padding:9px 12px; font-size:14px; width:260px; }
  input[type=range] { width:260px; accent-color:var(--teal); }
  .metricas { display:flex; flex-wrap:wrap; gap:6px 22px; margin:8px 0; }
  .metricas label { display:flex; align-items:center; gap:8px; cursor:pointer; }
  .metricas input { width:17px; height:17px; accent-color:var(--teal); }
  .fan-cartao { margin-bottom:14px; }
  .fan-linha { display:flex; align-items:center; gap:14px; flex-wrap:wrap; margin-top:10px; }
  .fan-linha input[type=range] { flex:1; min-width:180px; width:auto; }
  .fan-linha input[type=number] { width:84px; }
  .fan-rpm { font-size:20px; font-weight:700; }
  .fan-aviso { background:#2e2410; border:1px solid var(--ambar); color:#fde68a;
        border-radius:10px; padding:10px 13px; margin:12px 0; display:none; }
</style>
</head>
<body>
<nav>
  <div class="marca">Lastro <span>Rust</span></div>
  <div class="sub">Edição Leandro · __VERSAO__</div>
  <button data-pagina="inicio" class="ativo">Início</button>
  <button data-pagina="temperaturas">Temperaturas</button>
  <button data-pagina="sensores">Sensores</button>
  <button data-pagina="fans">Fans</button>
  <button data-pagina="overlay">Overlay</button>
  <button data-pagina="pecas">Peças</button>
  <button data-pagina="energia">Energia</button>
  <button data-pagina="internet">Internet</button>
  <button data-pagina="programas">Programas</button>
  <button data-pagina="historico">Histórico</button>
  <button data-pagina="config">Configurações</button>
  <button data-pagina="sobre">Sobre<span id="menu-atualizacao" style="display:none;color:var(--teal)"> ●</span></button>
  <div class="rodape">Modo normal sem admin.<br>Sensores, fans e overlay:<br>só no clique + UAC.</div>
</nav>
<main>
  <div id="banner"></div>
  <div id="banner-atualizacao">
    <div class="texto" id="banner-atualizacao-texto"></div>
    <button class="acao" id="btn-atualizar-agora">Reiniciar para atualizar</button>
    <button class="acao secundario" id="btn-atualizar-depois">Depois</button>
  </div>
  <div id="aviso"></div>

  <!-- INÍCIO -->
  <section class="pagina ativa" id="pg-inicio">
    <h1>Início</h1>
    <p class="frase" id="frase">Medindo o PC…</p>
    <div class="grade">
      <div class="cartao"><div class="rotulo">Processador</div>
        <div class="valor" id="c-cpu">—</div><div class="detalhe" id="c-cpu-d"></div>
        <canvas id="g-cpu"></canvas></div>
      <div class="cartao"><div class="rotulo">Memória RAM</div>
        <div class="valor" id="c-ram">—</div><div class="detalhe" id="c-ram-d"></div>
        <canvas id="g-ram"></canvas></div>
      <div class="cartao"><div class="rotulo">Placa de vídeo</div>
        <div class="valor" id="c-gpu">—</div><div class="detalhe" id="c-gpu-d"></div>
        <canvas id="g-gpu"></canvas></div>
      <div class="cartao"><div class="rotulo">Disco principal</div>
        <div class="valor" id="c-disco">—</div><div class="detalhe" id="c-disco-d"></div>
        <div class="barra"><div id="c-disco-barra" style="width:0%"></div></div></div>
      <div class="cartao"><div class="rotulo">Internet agora</div>
        <div class="valor" id="c-rede">—</div><div class="detalhe" id="c-rede-d"></div>
        <canvas id="g-rede"></canvas></div>
      <div class="cartao"><div class="rotulo">Energia da GPU (sessão)</div>
        <div class="valor" id="c-energia">—</div><div class="detalhe" id="c-energia-d"></div>
        <canvas id="g-watts"></canvas></div>
    </div>
    <p class="nota">Atualiza a cada segundo. Temperatura do processador, fans e
      voltagens da placa-mãe ficam na página <b>Sensores</b> (controle de fans na
      página <b>Fans</b>) — componente opcional que só liga no teu clique, com
      aprovação do Windows (UAC).</p>
  </section>

  <!-- TEMPERATURAS -->
  <section class="pagina" id="pg-temperaturas">
    <h1>Temperaturas</h1>
    <p class="descricao">GPU sem administrador; processador e discos com os sensores completos ativos.</p>
    <div class="grade">
      <div class="cartao"><div class="rotulo">GPU</div>
        <div class="valor" id="t-gpu">—</div><div class="detalhe" id="t-gpu-d"></div>
        <canvas id="g-temp"></canvas></div>
      <div class="cartao"><div class="rotulo">Processador</div>
        <div class="valor" id="t-cpu"><span class="sem">sem leitura</span></div>
        <div class="detalhe" id="t-cpu-d">Ative os sensores completos na página
          Sensores para ler a temperatura do processador. Sem isso, não invento número.</div>
        <canvas id="g-temp-cpu"></canvas></div>
      <div class="cartao"><div class="rotulo">Discos</div>
        <div class="valor" id="t-discos"><span class="sem">sem leitura</span></div>
        <div class="detalhe" id="t-discos-d">Temperatura SMART/NVMe aparece aqui com os
          sensores completos ativos. O espaço de cada volume está na tela Peças.</div></div>
    </div>
    <h2>Detalhes da GPU</h2>
    <div class="cartao"><div class="detalhe" id="t-detalhes" style="font-size:13.5px">—</div></div>
  </section>


  <!-- SENSORES -->
  <section class="pagina" id="pg-sensores">
    <h1>Sensores completos</h1>
    <p class="descricao">Leitura universal de hardware — funciona em qualquer PC
      Windows 10/11 de 64 bits, sem código feito para uma placa só: temperatura e
      potência do processador, temperaturas/fans/voltagens da placa-mãe, GPU,
      memória, discos/NVMe e controladores.</p>
    <div class="cartao">
      <div class="rotulo">Estado</div>
      <div class="valor" style="font-size:20px" id="s-estado">desligado</div>
      <div class="detalhe" id="s-mensagem" style="font-size:13.5px;white-space:pre-line">…</div>
      <div class="detalhe" id="s-pawnio"></div>
      <div class="linha-botoes">
        <button class="acao" id="s-ativar">Ativar sensores completos</button>
        <button class="acao secundario" id="s-desativar" style="display:none">Desativar</button>
        <button class="acao secundario" id="s-pawnio-btn" style="display:none">Instalar driver PawnIO oficial</button>
      </div>
    </div>
    <p class="nota"><b>Como funciona, sem letra miúda:</b> ao ativar, o Windows pede
      permissão de administrador (UAC) uma vez e sobe um componente separado de
      sensores (código nosso em C#, usando a biblioteca open source
      LibreHardwareMonitorLib, MPL-2.0, sem modificação). Ele <b>lê</b> os
      sensores e, só na página <b>Fans</b> e no teu clique, escreve o percentual
      nos controles que o motor expõe — conversa com esta janela por canais
      locais protegidos e fecha junto com o programa, devolvendo os fans ao
      automático. Recusar o UAC não quebra nada: o modo
      normal continua.</p>
    <p class="nota"><b>Driver PawnIO:</b> para temperatura do processador e sensores
      da placa-mãe, o Windows exige um driver. Usamos o PawnIO oficial e assinado
      (open source, GPL-2.0), que já vem embutido aqui e só instala no teu clique,
      com a janela oficial dele aparecendo — nada silencioso, nada de site estranho.
      Ele é compartilhado com outros programas (FanControl, Libre Hardware Monitor),
      então desinstalar o Lastro Rust <b>não</b> remove o PawnIO.</p>
    <p class="nota">Placa sem mapeamento conhecido pode mostrar nome genérico
      (“Temperature #3”) ou faltar algum sensor — isso é limite do hardware/motor,
      não número inventado. Windows ARM fica fora desta versão.</p>
    <div id="s-arvore"></div>
  </section>



  <!-- FANS -->
  <section class="pagina" id="pg-fans">
    <h1>Controle de fans</h1>
    <p class="descricao">Percentual manual ou automático nos fans que o motor de
      sensores expõe neste PC — placa-mãe, GPU e controladores. É a única parte do
      programa que <b>escreve</b> no hardware, e só no teu clique.</p>
    <div class="cartao">
      <div class="rotulo">Estado</div>
      <div class="valor" style="font-size:20px" id="f-estado">desligado</div>
      <div class="detalhe" id="f-mensagem" style="font-size:13.5px;white-space:pre-line">…</div>
      <div class="linha-botoes">
        <button class="acao" id="f-ativar">Ativar sensores completos</button>
        <button class="acao secundario" id="f-auto-todos">Voltar todos ao automático</button>
        <button class="acao secundario" id="f-reaplicar">Reaplicar salvos</button>
      </div>
      <label class="interruptor"><input type="checkbox" id="f-permitir-abaixo">
        Permitir abaixo de 20% (risco: fan devagar demais pode esquentar a peça)</label>
      <div class="fan-aviso" id="f-aviso-abaixo">⚠ Abaixo de 20% o fan pode nem
        girar em alguns modelos. O failsafe térmico continua valendo: acima de
        95&nbsp;°C o fan manual sobe para 100% sozinho e volta ao escolhido
        abaixo de 90&nbsp;°C.</div>
      <label class="interruptor"><input type="checkbox" id="f-reaplicar-ativar">
        Reaplicar os percentuais salvos ao ativar os sensores (padrão: desligado —
        fan só muda no clique)</label>
    </div>
    <div id="f-lista" style="margin-top:14px"></div>
    <p class="nota"><b>Proteções, sem letra miúda:</b> o slider não desce abaixo de
      20% sem a marca acima; <b>fechar o programa, desativar os sensores ou
      encerrar a sessão devolve todos os fans comandados ao automático</b> antes
      de sair; se a temperatura do processador (ou da GPU, no fan da GPU) passar
      de 95&nbsp;°C com fan manual abaixo de 100%, ele sobe para 100% e avisa
      aqui e no log, voltando ao percentual escolhido abaixo de 90&nbsp;°C.
      Percentual aplicado fica lembrado neste PC, mas <b>não é reaplicado
      sozinho</b> ao abrir — só pelo botão “Reaplicar salvos” ou pela opção
      acima.</p>
    <p class="nota"><b>Limites honestos:</b> só dá para comandar o que o motor
      expõe — notebook pode não expor nenhum fan controlável, e placa-mãe depende
      do mapeamento do motor (a B850 AYW, por exemplo, ainda não foi confirmada;
      se ela não expuser, esta página diz isso em vez de inventar controle). Se o
      componente de sensores for <b>morto à força</b> (Gerenciador de Tarefas),
      o último percentual pode ficar até reiniciar ou reabrir o programa e
      clicar em Automático. Curva por temperatura fica fora desta versão:
      manual + automático + failsafe.</p>
  </section>

  <!-- OVERLAY -->
  <section class="pagina" id="pg-overlay">
    <h1>Overlay em jogo</h1>
    <p class="descricao">Tipo RivaTuner, do nosso jeito: FPS, frametime com gráfico,
      1% e 0,1% low, CPU/GPU/RAM/VRAM e clocks por cima do jogo — <b>sem injetar
      nada no jogo, sem hook e sem limitador de FPS</b>. Quem mede os quadros é o
      PresentMon oficial da Intel (open source, MIT), lendo eventos do Windows
      (ETW) fora do processo do jogo.</p>
    <div class="cartao">
      <div class="rotulo">Estado</div>
      <div class="valor" style="font-size:20px" id="o-estado">desligado</div>
      <div class="detalhe" id="o-mensagem" style="font-size:13.5px;white-space:pre-line">…</div>
      <div class="detalhe" id="o-ao-vivo" style="font-size:13.5px"></div>
      <div class="linha-botoes">
        <button class="acao" id="o-ativar">Ativar overlay</button>
        <button class="acao secundario" id="o-desativar" style="display:none">Desativar</button>
      </div>
    </div>
    <p class="nota"><b>Como funciona, sem letra miúda:</b> ao ativar, o Windows pede
      permissão de administrador (UAC) uma vez — é o mesmo componente dos sensores
      completos; se ele já estiver ligado, não pede de novo. O overlay é uma janela
      transparente que não rouba clique nem foco. Funciona em <b>janela</b> e em
      <b>tela cheia sem bordas</b>; <b>tela cheia exclusiva</b> antiga pode esconder
      o overlay (limite de qualquer overlay sem injeção). Sem injeção não é garantia
      contra anti-cheat — cada jogo tem sua regra; se um anti-cheat implicar, desative.
      Limitador de FPS fica fora: usa o painel da NVIDIA ou o do próprio jogo.</p>
    <p class="nota">Sem os sensores completos ativos, o overlay mostra o que o modo
      normal já lê (GPU pela NVML, uso de CPU/RAM) e nomeia o que falta — temperatura
      e clock da CPU pedem os sensores completos. Número ausente aparece como
      “sem leitura”, nunca zero inventado.</p>

    <h2>Aparência e comportamento</h2>
    <label class="campo" for="o-canto">Canto da tela</label>
    <select id="o-canto">
      <option value="superior-esquerdo">Superior esquerdo</option>
      <option value="superior-direito">Superior direito</option>
      <option value="inferior-esquerdo">Inferior esquerdo</option>
      <option value="inferior-direito">Inferior direito</option>
    </select>
    <label class="campo" for="o-tamanho">Tamanho</label>
    <select id="o-tamanho">
      <option value="pequeno">Pequeno</option>
      <option value="medio">Médio</option>
      <option value="grande">Grande</option>
    </select>
    <label class="campo" for="o-opacidade">Opacidade do fundo: <span id="o-opacidade-valor"></span></label>
    <input type="range" id="o-opacidade" min="30" max="100" step="1">
    <label class="campo">Métricas no overlay</label>
    <div class="metricas">
      <label><input type="checkbox" id="o-m-fps"> FPS</label>
      <label><input type="checkbox" id="o-m-frametime"> Frametime + lows</label>
      <label><input type="checkbox" id="o-m-grafico"> Gráfico de frametime</label>
      <label><input type="checkbox" id="o-m-cpu"> CPU uso/temp</label>
      <label><input type="checkbox" id="o-m-gpu"> GPU uso/temp/watts</label>
      <label><input type="checkbox" id="o-m-ram"> RAM</label>
      <label><input type="checkbox" id="o-m-vram"> VRAM</label>
      <label><input type="checkbox" id="o-m-clocks"> Clocks</label>
    </div>
    <label class="campo" for="o-atalho">Atalho global mostrar/esconder</label>
    <select id="o-atalho">
      <option>Ctrl+Shift+O</option><option>Ctrl+Alt+O</option>
      <option>Ctrl+Shift+F12</option><option>Alt+Shift+O</option>
    </select>
    <label class="campo" for="o-atalho-captura">Atalho global iniciar/parar captura</label>
    <select id="o-atalho-captura">
      <option>Ctrl+Shift+C</option><option>Ctrl+Alt+C</option>
      <option>Ctrl+Shift+F11</option><option>Alt+Shift+C</option>
    </select>
    <label class="interruptor"><input type="checkbox" id="o-so-jogo">
      Só mostrar com jogo em primeiro plano</label>
    <p class="nota">Tudo salva na hora e volta como estava ao reabrir o programa.
      Se um atalho já estiver em uso por outro programa, o log avisa — troca aqui.</p>

    <h2>Captura de sessão</h2>
    <p class="descricao">Grava os quadros do jogo em primeiro plano e resume:
      média, 1% low, 0,1% low, frametime médio e máximo. Exporta CSV (pt-BR)
      para Downloads.</p>
    <div class="linha-botoes">
      <button class="acao" id="o-captura-iniciar">Iniciar captura</button>
      <button class="acao secundario" id="o-captura-parar" style="display:none">Parar captura</button>
      <button class="acao secundario" id="o-captura-exportar">Exportar CSV da captura</button>
    </div>
    <div class="cartao"><div class="detalhe" id="o-captura-resultado"
      style="font-size:13.5px">Nenhuma captura ainda nesta sessão.</div></div>
  </section>

  <!-- PEÇAS -->
  <section class="pagina" id="pg-pecas">
    <h1>Peças</h1>
    <p class="descricao" id="pecas-sistema">Lendo o registro do Windows (somente leitura)…</p>
    <div class="grade" id="pecas-grade"></div>
    <h2>Volumes</h2>
    <table><thead><tr><th>Volume</th><th>Tipo</th><th>Sistema</th>
      <th class="num">Livre</th><th class="num">Total</th><th class="num">Usado</th></tr></thead>
      <tbody id="pecas-volumes"></tbody></table>
  </section>

  <!-- ENERGIA -->
  <section class="pagina" id="pg-energia">
    <h1>Energia</h1>
    <p class="descricao">Só a <b>placa de vídeo</b> entra nesta conta — é a única peça com
      leitura de potência sem driver. Processador e o resto do PC ficam de fora,
      então o custo real do PC inteiro é maior que o daqui.</p>
    <div class="grade">
      <div class="cartao"><div class="rotulo">GPU agora</div>
        <div class="valor" id="e-agora">—</div><div class="detalhe" id="e-agora-d"></div>
        <canvas id="g-energia"></canvas></div>
      <div class="cartao"><div class="rotulo">Nesta sessão</div>
        <div class="valor" id="e-sessao">—</div><div class="detalhe" id="e-sessao-d"></div></div>
      <div class="cartao"><div class="rotulo">No histórico gravado</div>
        <div class="valor" id="e-historico">—</div><div class="detalhe" id="e-historico-d"></div></div>
    </div>
    <p class="nota" id="e-preco"></p>
    <p class="nota">O histórico só grava com o programa aberto (amostra a cada 5 segundos,
      retenção de 7 dias). Tempo com o programa fechado não entra na conta.</p>
  </section>

  <!-- INTERNET -->
  <section class="pagina" id="pg-internet">
    <h1>Internet</h1>
    <p class="descricao">Velocidade pelas interfaces de rede do Windows. Quanto cada
      programa usa (ETW) fica fora desta versão.</p>
    <div class="grade">
      <div class="cartao"><div class="rotulo">Baixando</div>
        <div class="valor" id="i-down">—</div><div class="detalhe" id="i-down-d"></div></div>
      <div class="cartao"><div class="rotulo">Enviando</div>
        <div class="valor" id="i-up">—</div><div class="detalhe" id="i-up-d"></div></div>
    </div>
    <h2>Últimos segundos</h2>
    <div class="cartao"><canvas class="grafico-grande" id="g-internet"></canvas>
      <div class="detalhe"><span style="color:var(--teal)">■</span> download &nbsp;
      <span style="color:var(--ambar)">■</span> upload</div></div>
    <h2>Interfaces ativas</h2>
    <table><thead><tr><th>Interface</th><th class="num">Baixando</th><th class="num">Enviando</th>
      <th class="num">Sessão ↓</th><th class="num">Sessão ↑</th><th class="num">Link</th></tr></thead>
      <tbody id="i-interfaces"></tbody></table>
  </section>

  <!-- PROGRAMAS -->
  <section class="pagina" id="pg-programas">
    <h1>Programas</h1>
    <p class="descricao">Quem está usando o PC agora e o que está instalado.
      Encerrar processo fica fora desta versão — aqui é só olhar.</p>
    <div class="duas">
      <div><h2>Mais CPU agora</h2>
        <table><thead><tr><th>Programa</th><th class="num">PID</th><th class="num">CPU</th></tr></thead>
        <tbody id="p-cpu"></tbody></table></div>
      <div><h2>Mais RAM agora</h2>
        <table><thead><tr><th>Programa</th><th class="num">PID</th><th class="num">RAM</th></tr></thead>
        <tbody id="p-ram"></tbody></table></div>
    </div>
    <h2>Instalados <span class="nota" id="p-instalados-conta"></span></h2>
    <input type="search" id="p-busca" placeholder="Buscar programa instalado…">
    <table><thead><tr><th>Nome</th><th>Versão</th><th>Editora</th>
      <th class="num">Tamanho</th><th>Instalado em</th></tr></thead>
      <tbody id="p-instalados"></tbody></table>
    <div class="linha-botoes">
      <button class="acao secundario" id="p-atualizar">Atualizar lista de instalados</button>
    </div>
  </section>

  <!-- HISTÓRICO -->
  <section class="pagina" id="pg-historico">
    <h1>Histórico</h1>
    <p class="descricao">Amostra a cada 5 segundos, guardada neste PC por até 7 dias.
      Só grava com o programa aberto — sem serviço em segundo plano.</p>
    <div class="linha-botoes">
      <button class="acao secundario periodo" data-periodo="3600">Última hora</button>
      <button class="acao secundario periodo ativo" data-periodo="86400">24 horas</button>
      <button class="acao secundario periodo" data-periodo="604800">7 dias</button>
      <button class="acao" id="h-exportar">Exportar CSV para Downloads</button>
    </div>
    <p class="nota" id="h-resumo">Carregando…</p>
    <h2>CPU e RAM (%)</h2>
    <div class="cartao"><canvas class="grafico-grande" id="g-h-cpu"></canvas>
      <div class="detalhe" id="h-cpu-stats"></div></div>
    <h2>Temperatura do processador (°C)</h2>
    <div class="cartao"><canvas class="grafico-grande" id="g-h-temp-cpu"></canvas>
      <div class="detalhe" id="h-temp-cpu-stats"></div></div>
    <h2>Temperatura da GPU (°C)</h2>
    <div class="cartao"><canvas class="grafico-grande" id="g-h-temp"></canvas>
      <div class="detalhe" id="h-temp-stats"></div></div>
    <h2>Potência da GPU (W)</h2>
    <div class="cartao"><canvas class="grafico-grande" id="g-h-watts"></canvas>
      <div class="detalhe" id="h-watts-stats"></div></div>
    <h2>Rede (download e upload)</h2>
    <div class="cartao"><canvas class="grafico-grande" id="g-h-rede"></canvas>
      <div class="detalhe" id="h-rede-stats"></div></div>
  </section>

  <!-- CONFIGURAÇÕES -->
  <section class="pagina" id="pg-config">
    <h1>Configurações</h1>
    <p class="descricao">Guardadas em <span class="mono" id="cfg-pasta">…</span>,
      salvas na hora em que tu mudas.</p>
    <label class="campo" for="cfg-preco">Preço do kWh (R$) — põe a tua tarifa real</label>
    <input type="number" id="cfg-preco" step="0.01" min="0" max="100">
    <label class="campo" for="cfg-gpu">Alertar quando a GPU passar de (°C)</label>
    <input type="number" id="cfg-gpu" step="1" min="40" max="110">
    <label class="campo" for="cfg-cpu">Alertar quando o processador passar de (°C, sensores completos)</label>
    <input type="number" id="cfg-cpu" step="1" min="50" max="120">
    <label class="campo" for="cfg-disco">Alertar quando um disco passar de (% usado)</label>
    <input type="number" id="cfg-disco" step="1" min="50" max="99">
    <div class="linha-botoes"><button class="acao" id="cfg-salvar">Salvar</button></div>
    <label class="interruptor"><input type="checkbox" id="cfg-iniciar">
      Abrir o Lastro Rust junto com o Windows (só para o teu usuário, sem admin)</label>
    <h2>Atualização</h2>
    <p class="nota">Versão atual <b>__VERSAO__</b>. A verificação consulta as
      releases públicas do GitHub (é a única chamada de rede do programa, sem
      conta nem telemetria), baixa a versão nova em segundo plano e confere o
      SHA-256. <b>Aplicar é sempre no teu clique</b> — nunca sozinho.</p>
    <label class="interruptor"><input type="checkbox" id="cfg-atualizacao-automatica">
      Verificar atualização automaticamente (ao abrir e a cada 6 horas)</label>
    <p class="nota" id="cfg-atualizacao-estado">Ainda não verifiquei nesta sessão.</p>
    <div class="linha-botoes">
      <button class="acao secundario" id="cfg-verificar-atualizacao">Verificar agora</button>
      <button class="acao" id="cfg-aplicar-atualizacao" style="display:none">Reiniciar para atualizar</button>
    </div>
    <h2>Dados</h2>
    <p class="nota">Histórico, configurações e log ficam na pasta acima.
      Apagar o histórico não mexe nas configurações.</p>
    <div class="linha-botoes">
      <button class="acao secundario" id="cfg-abrir-pasta">Abrir pasta de dados</button>
      <button class="acao perigo" id="cfg-apagar">Apagar histórico</button>
    </div>
  </section>

  <!-- SOBRE -->
  <section class="pagina" id="pg-sobre">
    <h1>Sobre</h1>
    <p class="descricao"><b>Lastro Rust __VERSAO__ — Edição Leandro.</b> Monitor de
      hardware universal para Windows 10/11 de 64 bits. Interface e núcleo em Rust
      original; sensores completos são um componente opcional declarado (abaixo),
      então não é “100% Rust” — e está tudo bem, desde que dito.</p>
    <p class="nota">Inspirado no <b>Lastro</b>, de
      <a href="#" id="sobre-credito">murilaiooo/lastro</a> (licença Apache 2.0) —
      crédito ao autor pela ideia. Nenhum código do original foi copiado;
      esta é uma recriação original. O modo normal não pede serviço,
      administrador nem driver; os sensores completos pedem, só no clique.</p>
    <h2>O que esta versão faz</h2>
    <ul class="lista">
      <li>CPU, RAM, discos, rede e processos ao vivo, só com leitura;</li>
      <li>GPU NVIDIA pela NVML do próprio driver (temperatura, uso, potência, VRAM, clocks, fan);</li>
      <li>histórico local de 7 dias com gráficos e exportação CSV;</li>
      <li>energia e custo só da GPU, com preço do kWh configurável;</li>
      <li>alertas de CPU/GPU quente e disco quase cheio na própria janela;</li>
      <li><b>sensores completos universais</b> (opcional): árvore genérica de
        sensores de qualquer PC — CPU, placa-mãe, GPU, memória, discos e
        controladores;</li>
      <li><b>controle de fans</b> (opcional, página Fans): percentual manual ou
        automático só nos controles que o motor expõe, com piso de 20% (abaixo
        só com marca explícita), failsafe térmico 95/90&nbsp;°C e restauração
        ao automático ao fechar/desativar. Curva por temperatura fica fora;</li>
      <li><b>atualização automática</b>: verifica as releases do GitHub ao
        abrir e a cada 6 horas (desligável em Configurações), baixa em segundo
        plano com SHA-256 conferido e só aplica no teu clique, com backup da
        versão anterior;</li>
      <li><b>overlay tipo RivaTuner</b> (opcional): FPS, frametime com gráfico,
        1%/0,1% low, CPU/GPU/RAM/VRAM/clocks, atalhos globais e captura de
        sessão com CSV — sem injeção no jogo e sem limitador de FPS.</li>
    </ul>
    <h2>Componentes de terceiros (declarados)</h2>
    <ul class="lista">
      <li><b>LibreHardwareMonitorLib 0.9.6</b> (MPL-2.0) — motor open source de
        sensores, sem modificação, usado pelo nosso componente
        <span class="mono">LastroSensores.exe</span> (C# .NET Framework 4.7.2,
        código-fonte incluído no zip).
        <a href="#" id="sobre-lhm">Projeto oficial</a>.</li>
      <li><b>PawnIO 2.2.0</b> (GPL-2.0; módulos LGPL-2.1) — driver oficial assinado,
        embutido sem modificação, instalado só no teu clique com hash e assinatura
        conferidos. <a href="#" id="sobre-pawnio">Site oficial</a>.</li>
      <li><b>PresentMon 2.6.1</b> (MIT) — ferramenta oficial da Intel que mede
        quadros via ETW, binário de console sem modificação, embutido com
        SHA-256 e assinatura conferidos antes de rodar.
        <a href="#" id="sobre-presentmon">Projeto oficial</a>.</li>
      <li>Licenças e hashes completos em <span class="mono">THIRD-PARTY-NOTICES.md</span>
        no código-fonte.</li>
    </ul>
    <h2>O que a __VERSAO__ NÃO faz</h2>
    <ul class="lista">
      <li><b>Controlar luzes</b> e <b>curva de fan por temperatura</b> — fora
        desta versão (fans: manual + automático + failsafe);</li>
      <li><b>Sensores de fonte (PSU) e bateria</b> — desligados para os sensores
        completos abrirem mais rápido em qualquer PC; CPU, placa-mãe, GPU,
        memória, discos e controladores continuam;</li>
      <li><b>Rede por programa</b> (ETW), <b>limitador de FPS</b> e
        <b>overlay em tela cheia exclusiva</b> antiga (janela e tela cheia
        sem bordas funcionam); sem injeção não é garantia contra anti-cheat;</li>
      <li><b>MCP</b> e <b>serviço em segundo plano</b> — o histórico só grava com o programa aberto;</li>
      <li><b>Windows ARM</b> — esta versão é para Windows x64;</li>
      <li>telemetria e conta: nenhuma. A <b>única</b> chamada de rede é a
        verificação de atualização no GitHub (sem token), desligável em
        Configurações — desligada, o programa volta a ser 100% offline
        (o PawnIO já vem embutido).</li>
    </ul>
    <h2>Atualização</h2>
    <p class="nota">Versão atual <b>__VERSAO__</b> ·
      <span id="sobre-atualizacao-estado">ainda não verifiquei nesta sessão.</span></p>
    <div class="linha-botoes">
      <button class="acao secundario" id="sobre-verificar-atualizacao">Verificar agora</button>
      <button class="acao" id="sobre-aplicar-atualizacao" style="display:none">Reiniciar para atualizar</button>
    </div>
    <p class="nota">Log em <span class="mono" id="sobre-log">…</span> — se algo der
      errado, é esse arquivo que mostra onde parou.</p>
  </section>
</main>
<script>
"use strict";
const $ = id => document.getElementById(id);
function enviar(obj){ if(window.ipc) window.ipc.postMessage(JSON.stringify(obj)); }
function num(v, casas){ if(v===null||v===undefined||!isFinite(v)) return "sem leitura";
  return v.toLocaleString("pt-BR",{minimumFractionDigits:casas,maximumFractionDigits:casas}); }
function bytes(b){ if(b===null||b===undefined) return "sem leitura";
  const u=["B","KB","MB","GB","TB"]; let i=0, v=b;
  while(v>=1024 && i<u.length-1){ v/=1024; i++; }
  return i===0 ? b+" B" : num(v,1)+" "+u[i]; }
function taxa(bps){ if(bps===null||bps===undefined) return "medindo…"; return bytes(Math.round(bps))+"/s"; }
function reais(v){ return "R$ "+num(v,2); }
function kwhTexto(k){ return k<0.01 ? num(k*1000,1)+" Wh" : num(k,3)+" kWh"; }
function esc(s){ return String(s??"").replace(/[&<>"']/g, c =>
  ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c])); }

// navegação
document.querySelectorAll("nav button[data-pagina]").forEach(botao=>{
  botao.addEventListener("click", ()=>{
    document.querySelectorAll("nav button").forEach(b=>b.classList.remove("ativo"));
    botao.classList.add("ativo");
    document.querySelectorAll(".pagina").forEach(p=>p.classList.remove("ativa"));
    $("pg-"+botao.dataset.pagina).classList.add("ativa");
    if(botao.dataset.pagina==="historico") pedirHistorico();
    desenharTudo();
  });
});

// séries ao vivo (últimos ~90 segundos)
const series = {cpu:[],ram:[],gpu:[],temp:[],tempCpu:[],watts:[],down:[],up:[]};
function empurrar(nome, valor){
  series[nome].push(valor===undefined?null:valor);
  if(series[nome].length>90) series[nome].shift();
}
function desenhar(canvas, listas, maximoFixo){
  if(!canvas || canvas.offsetParent===null) return;
  const dpr = window.devicePixelRatio||1;
  const largura = canvas.clientWidth, altura = canvas.clientHeight;
  if(!largura || !altura) return;
  canvas.width = largura*dpr; canvas.height = altura*dpr;
  const ctx = canvas.getContext("2d"); ctx.scale(dpr,dpr);
  ctx.clearRect(0,0,largura,altura);
  let maximo = maximoFixo||0;
  if(!maximoFixo){ for(const lista of listas) for(const v of lista)
    if(v!==null && v!==undefined && isFinite(v)) maximo=Math.max(maximo,v);
    maximo = maximo>0 ? maximo*1.15 : 1; }
  ctx.strokeStyle="#22334f"; ctx.lineWidth=1;
  ctx.beginPath(); ctx.moveTo(0,altura-1); ctx.lineTo(largura,altura-1); ctx.stroke();
  const cores=["#2dd4bf","#fbbf24","#38bdf8"];
  listas.forEach((lista,li)=>{
    ctx.strokeStyle=cores[li%cores.length]; ctx.lineWidth=1.8; ctx.beginPath();
    let comecou=false;
    lista.forEach((v,i)=>{
      if(v===null||v===undefined||!isFinite(v)){ comecou=false; return; }
      const x = lista.length>1 ? i/(lista.length-1)*largura : largura;
      const y = altura-3 - Math.min(v/maximo,1)*(altura-8);
      if(!comecou){ ctx.moveTo(x,y); comecou=true; } else ctx.lineTo(x,y);
    });
    ctx.stroke();
  });
}
function desenharTudo(){
  desenhar($("g-cpu"),[series.cpu],100);
  desenhar($("g-ram"),[series.ram],100);
  desenhar($("g-gpu"),[series.gpu],100);
  desenhar($("g-temp"),[series.temp],110);
  desenhar($("g-temp-cpu"),[series.tempCpu],120);
  desenhar($("g-watts"),[series.watts]);
  desenhar($("g-energia"),[series.watts]);
  desenhar($("g-rede"),[series.down,series.up]);
  desenhar($("g-internet"),[series.down,series.up]);
  if(ultimoHistorico) desenharHistorico(ultimoHistorico);
}

let ultimoEstado=null, ultimoEstatico=null, instalados=[], ultimoHistorico=null;
let periodoHistorico=86400;

window.__aviso = function(a){
  const caixa=$("aviso");
  caixa.textContent=a.texto; caixa.className = a.erro ? "erro" : "";
  caixa.style.display="block";
  clearTimeout(window.__avisoTimer);
  window.__avisoTimer=setTimeout(()=>{ caixa.style.display="none"; }, 9000);
};

window.__estado = function(e){
  ultimoEstado=e;
  const L=e.leitura, G=L.gpu;
  empurrar("cpu",L.cpu_pct); empurrar("ram",L.ram_pct);
  empurrar("gpu",G.uso_pct); empurrar("temp",G.temp_c); empurrar("watts",G.watts);
  const SEN = e.sensores || {estado:"desligado",mensagem:"",pawnio_instalado:false,cpu_temp:null,cpu_watts:null,quadro:null};
  empurrar("tempCpu",SEN.cpu_temp);
  empurrar("down",L.rede_down_bps); empurrar("up",L.rede_up_bps);

  const banner=$("banner");
  if(e.alertas && e.alertas.length){
    banner.textContent="⚠ "+e.alertas.join(" · ");
    banner.style.display="block";
  } else banner.style.display="none";
  $("frase").textContent=e.frase;

  $("c-cpu").innerHTML = L.cpu_pct===null ? "medindo…" : num(L.cpu_pct,0)+"<small>%</small>";
  $("c-cpu-d").textContent = (ultimoEstatico && ultimoEstatico.cpu_nome ? ultimoEstatico.cpu_nome : "") +
    (SEN.cpu_temp!==null && SEN.cpu_temp!==undefined ? " · "+num(SEN.cpu_temp,0)+" °C" :
     " · temperatura: sem leitura (página Sensores)");
  $("c-ram").innerHTML = L.ram_pct===null ? "sem leitura" : num(L.ram_pct,0)+"<small>%</small>";
  $("c-ram-d").textContent = L.ram_total ? bytes(L.ram_usada)+" de "+bytes(L.ram_total) : "";
  $("c-gpu").innerHTML = G.temp_c===null ? '<span class="sem">sem leitura</span>'
      : num(G.temp_c,0)+"<small> °C</small>";
  $("c-gpu-d").textContent = G.motivo ? G.motivo :
      (G.nome||"")+" · uso "+(G.uso_pct===null?"sem leitura":num(G.uso_pct,0)+"%")+
      " · "+(G.watts===null?"sem leitura":num(G.watts,0)+" W");
  const disco = L.volumes.find(v=>v.letra==="C:") || L.volumes[0];
  if(disco){
    const usado = disco.total ? (disco.total-disco.livre)/disco.total*100 : 0;
    $("c-disco").innerHTML = num(usado,0)+"<small>% usado</small>";
    $("c-disco-d").textContent = disco.letra+" "+(disco.rotulo||"")+" · livre "+
      bytes(disco.livre)+" de "+bytes(disco.total);
    const barra=$("c-disco-barra");
    barra.style.width=usado+"%";
    barra.className = usado>=95 ? "critico" : usado>=85 ? "quente" : "";
  } else { $("c-disco").textContent="sem leitura"; }
  $("c-rede").innerHTML = L.rede_down_bps===null ? "medindo…"
      : "↓ "+taxa(L.rede_down_bps);
  $("c-rede-d").textContent = "↑ "+taxa(L.rede_up_bps)+" · sessão ↓ "+
      bytes(L.sessao_down)+" ↑ "+bytes(L.sessao_up);
  $("c-energia").textContent = kwhTexto(e.sessao_kwh);
  $("c-energia-d").textContent = reais(e.sessao_custo)+" nesta sessão (só a GPU)";

  // temperaturas
  $("t-gpu").innerHTML = G.temp_c===null ? '<span class="sem">sem leitura</span>'
      : num(G.temp_c,0)+"<small> °C</small>";
  $("t-gpu-d").textContent = G.motivo || (G.nome||"");
  const partes=[];
  if(G.uso_pct!==null) partes.push("Uso: <b>"+num(G.uso_pct,0)+"%</b>");
  if(G.watts!==null) partes.push("Potência: <b>"+num(G.watts,1)+" W</b>"+
      (G.limite_watts? " de "+num(G.limite_watts,0)+" W de limite":""));
  if(G.vram_total) partes.push("VRAM: <b>"+bytes(G.vram_usada)+" de "+bytes(G.vram_total)+"</b>");
  if(G.clock_grafico_mhz) partes.push("Clock gráfico: <b>"+num(G.clock_grafico_mhz,0)+" MHz</b>");
  if(G.clock_memoria_mhz) partes.push("Clock da memória: <b>"+num(G.clock_memoria_mhz,0)+" MHz</b>");
  if(G.fan_pct!==null) partes.push("Fan: <b>"+num(G.fan_pct,0)+"%</b>");
  if(G.driver) partes.push("Driver NVIDIA: <b>"+esc(G.driver)+"</b>");
  $("t-detalhes").innerHTML = partes.length ? partes.join(" · ") :
      esc(G.motivo||"sem leitura");

  // temperaturas: processador e discos (sensores completos)
  if(SEN.cpu_temp!==null && SEN.cpu_temp!==undefined){
    $("t-cpu").innerHTML = num(SEN.cpu_temp,0)+"<small> °C</small>";
    $("t-cpu-d").textContent = "Pelos sensores completos" +
      (SEN.cpu_watts!==null && SEN.cpu_watts!==undefined ? " · pacote "+num(SEN.cpu_watts,1)+" W" : "");
  } else {
    $("t-cpu").innerHTML = '<span class="sem">sem leitura</span>';
    $("t-cpu-d").textContent = SEN.estado==="ativo"
      ? "Sensores ativos, mas este PC não expôs temperatura do processador (falta o driver PawnIO?)."
      : "Ative os sensores completos na página Sensores para ler a temperatura do processador.";
  }
  const discosTemp = [];
  if(SEN.quadro) for(const hw of SEN.quadro.hardware)
    if(hw.tipo==="Storage") for(const sen of hw.sensores)
      if(sen.tipo==="Temperature" && sen.valor!==null) discosTemp.push(hw.nome+": "+num(sen.valor,0)+" °C");
  if(discosTemp.length){
    $("t-discos").innerHTML = discosTemp.length+"<small> disco(s)</small>";
    $("t-discos-d").textContent = discosTemp.join(" · ");
  } else {
    $("t-discos").innerHTML = '<span class="sem">sem leitura</span>';
    $("t-discos-d").textContent = SEN.estado==="ativo"
      ? "Sensores ativos, mas nenhum disco expôs temperatura neste PC."
      : "Temperatura SMART/NVMe aparece aqui com os sensores completos ativos.";
  }
  renderSensores(SEN);
  renderFans(SEN, e.config.fans);
  renderOverlay(SEN.overlay, e.config.overlay);

  // energia
  $("e-agora").innerHTML = G.watts===null ? '<span class="sem">sem leitura</span>'
      : num(G.watts,1)+"<small> W</small>";
  $("e-agora-d").textContent = G.motivo || (G.nome||"");
  $("e-sessao").textContent = kwhTexto(e.sessao_kwh);
  $("e-sessao-d").textContent = reais(e.sessao_custo)+" desde que o programa abriu";
  $("e-historico").textContent = kwhTexto(e.historico_kwh);
  $("e-historico-d").textContent = reais(e.historico_custo)+" em "+
      num(e.amostras_historico,0)+" amostras gravadas";
  $("e-preco").textContent = "Preço usado na conta: "+reais(e.config.preco_kwh)+
      " por kWh (muda em Configurações).";

  // internet
  $("i-down").textContent = taxa(L.rede_down_bps);
  $("i-down-d").textContent = "Sessão: "+bytes(L.sessao_down)+" baixados";
  $("i-up").textContent = taxa(L.rede_up_bps);
  $("i-up-d").textContent = "Sessão: "+bytes(L.sessao_up)+" enviados";
  $("i-interfaces").innerHTML = L.rede.length ? L.rede.map(r=>
    "<tr><td>"+esc(r.nome)+'<div class="nota">'+esc(r.descricao)+"</div></td>"+
    '<td class="num">'+taxa(r.down_bps)+'</td><td class="num">'+taxa(r.up_bps)+"</td>"+
    '<td class="num">'+bytes(r.sessao_down)+'</td><td class="num">'+bytes(r.sessao_up)+"</td>"+
    '<td class="num">'+(r.link_bps? num(r.link_bps/1e6,0)+" Mbps":"—")+"</td></tr>").join("")
    : '<tr><td colspan="6">Nenhuma interface ativa encontrada.</td></tr>';

  // peças: volumes ao vivo
  $("pecas-volumes").innerHTML = L.volumes.map(v=>{
    const usado=v.total?(v.total-v.livre)/v.total*100:0;
    return "<tr><td><b>"+esc(v.letra)+"</b> "+esc(v.rotulo)+"</td><td>"+esc(v.tipo)+
      "</td><td>"+esc(v.sistema_arquivos)+'</td><td class="num">'+bytes(v.livre)+
      '</td><td class="num">'+bytes(v.total)+'</td><td class="num">'+num(usado,1)+"%</td></tr>";
  }).join("");

  // processos (chegam a cada 2 s)
  if(e.processos_atualizados){
    const porCpu=[...L.processos].filter(p=>p.cpu_pct!==null)
      .sort((a,b)=>b.cpu_pct-a.cpu_pct).slice(0,12);
    const porRam=[...L.processos].filter(p=>p.ram_bytes!==null)
      .sort((a,b)=>b.ram_bytes-a.ram_bytes).slice(0,12);
    $("p-cpu").innerHTML = porCpu.length ? porCpu.map(p=>
      "<tr><td>"+esc(p.nome)+'</td><td class="num">'+p.pid+'</td><td class="num">'+
      num(p.cpu_pct,1)+"%</td></tr>").join("")
      : '<tr><td colspan="3">Medindo…</td></tr>';
    $("p-ram").innerHTML = porRam.length ? porRam.map(p=>
      "<tr><td>"+esc(p.nome)+'</td><td class="num">'+p.pid+'</td><td class="num">'+
      bytes(p.ram_bytes)+"</td></tr>").join("")
      : '<tr><td colspan="3">Sem leitura.</td></tr>';
  }

  // configurações (sem atropelar o que ele está digitando)
  if(document.activeElement!==$("cfg-preco")) $("cfg-preco").value=e.config.preco_kwh;
  if(document.activeElement!==$("cfg-gpu")) $("cfg-gpu").value=e.config.alerta_gpu_c;
  if(document.activeElement!==$("cfg-cpu")) $("cfg-cpu").value=e.config.alerta_cpu_c;
  if(document.activeElement!==$("cfg-disco")) $("cfg-disco").value=e.config.alerta_disco_pct;
  if(document.activeElement!==$("cfg-iniciar")) $("cfg-iniciar").checked=!!e.iniciar_windows;
  if(ultimoEstatico && (G.nome || G.motivo) && !window.__pecasGpuOk){
    window.__pecasGpuOk=true; window.__estatico(ultimoEstatico);
  }
  // atualização automática (banner discreto + estado nas páginas)
  const ATU = e.atualizacao || {};
  const pronta = ATU.estado==="pronta" && ATU.versao_pronta;
  const bannerAtu = $("banner-atualizacao");
  if(pronta && !ATU.adiada){
    $("banner-atualizacao-texto").textContent =
      "Atualização "+ATU.versao_pronta+" pronta (baixada e conferida). "+
      "Reiniciar aplica com backup da versão atual; os dados ficam.";
    bannerAtu.style.display="flex";
  } else bannerAtu.style.display="none";
  $("menu-atualizacao").style.display = pronta ? "inline" : "none";
  const textoAtu = (ATU.mensagem||"") +
    (ATU.ultima_verificacao ? " (última verificação: "+ATU.ultima_verificacao+")" : "");
  $("cfg-atualizacao-estado").textContent = textoAtu;
  $("sobre-atualizacao-estado").textContent = textoAtu;
  $("cfg-aplicar-atualizacao").style.display = pronta ? "" : "none";
  $("sobre-aplicar-atualizacao").style.display = pronta ? "" : "none";
  if(document.activeElement!==$("cfg-atualizacao-automatica"))
    $("cfg-atualizacao-automatica").checked = e.config.atualizacao_automatica!==false;
  $("cfg-pasta").textContent=e.pasta_dados;
  $("sobre-log").textContent=e.caminho_log;

  desenharTudo();
};

window.__estatico = function(s){
  ultimoEstatico=s;
  $("pecas-sistema").textContent = [s.sistema, s.computador].filter(Boolean).join(" · ") ||
      "Sistema sem leitura no registro.";
  const cartao=(rotulo,valor,detalhe)=>'<div class="cartao"><div class="rotulo">'+rotulo+
    '</div><div class="valor" style="font-size:19px">'+esc(valor||"sem leitura")+
    '</div><div class="detalhe">'+esc(detalhe||"")+"</div></div>";
  const gpu = ultimoEstado ? ultimoEstado.leitura.gpu : null;
  $("pecas-grade").innerHTML =
    cartao("Processador", s.cpu_nome,
      (s.cpu_nucleos? s.cpu_nucleos+" núcleos":"")+
      (s.cpu_threads? " · "+s.cpu_threads+" threads":"")) +
    cartao("Memória RAM", s.ram_total?bytes(s.ram_total):null, "total instalada (física)") +
    cartao("Placa de vídeo", gpu?gpu.nome:null,
      gpu ? (gpu.motivo || ((gpu.vram_total?bytes(gpu.vram_total)+" de VRAM":"")+
             (gpu.driver?" · driver "+gpu.driver:""))) : "medindo…") +
    cartao("Placa-mãe", s.placa_mae, "") +
    cartao("BIOS", s.bios, "");
};

window.__instalados = function(lista){
  instalados=lista;
  $("p-instalados-conta").textContent="("+lista.length+" encontrados no registro)";
  mostrarInstalados();
};
function mostrarInstalados(){
  const busca=$("p-busca").value.toLowerCase();
  const filtrados=instalados.filter(i=>!busca ||
    i.nome.toLowerCase().includes(busca) ||
    (i.editora||"").toLowerCase().includes(busca));
  $("p-instalados").innerHTML = filtrados.slice(0,300).map(i=>
    "<tr><td>"+esc(i.nome)+"</td><td>"+esc(i.versao||"—")+"</td><td>"+
    esc(i.editora||"—")+'</td><td class="num">'+
    (i.tamanho_kb?bytes(i.tamanho_kb*1024):"—")+"</td><td>"+
    esc(i.data||"—")+"</td></tr>").join("") ||
    '<tr><td colspan="5">Nada encontrado.</td></tr>';
}
$("p-busca").addEventListener("input", mostrarInstalados);
$("p-atualizar").addEventListener("click", ()=>enviar({cmd:"atualizar-instalados"}));

function pedirHistorico(){ enviar({cmd:"historico", periodo:periodoHistorico}); }
document.querySelectorAll("button.periodo").forEach(b=>{
  b.addEventListener("click", ()=>{
    document.querySelectorAll("button.periodo").forEach(x=>x.classList.remove("ativo"));
    b.classList.add("ativo");
    periodoHistorico=Number(b.dataset.periodo);
    pedirHistorico();
  });
});
$("h-exportar").addEventListener("click", ()=>enviar({cmd:"exportar-csv"}));

function statsTexto(rotulo, stats, unidade, casas){
  if(!stats) return rotulo+": sem leitura no período.";
  return rotulo+": mín "+num(stats[0],casas)+unidade+" · média "+
    num(stats[1],casas)+unidade+" · máx "+num(stats[2],casas)+unidade;
}
function desenharHistorico(h){
  const p=h.pontos;
  desenhar($("g-h-cpu"),[p.map(x=>x.cpu),p.map(x=>x.ram)],100);
  desenhar($("g-h-temp-cpu"),[p.map(x=>x.cpu_temp)]);
  desenhar($("g-h-temp"),[p.map(x=>x.gpu_temp)]);
  desenhar($("g-h-watts"),[p.map(x=>x.gpu_w)]);
  desenhar($("g-h-rede"),[p.map(x=>x.rede_down),p.map(x=>x.rede_up)]);
}
window.__historico = function(h){
  ultimoHistorico=h;
  $("h-resumo").textContent = h.amostras===0
    ? "Ainda não há amostras neste período — o histórico grava a cada 5 segundos com o programa aberto."
    : num(h.amostras,0)+" amostras no período · energia da GPU no período: "+
      kwhTexto(h.kwh)+" ("+reais(h.custo)+")";
  $("h-cpu-stats").textContent =
    statsTexto("CPU",h.stats.cpu,"%",1)+"  ·  "+statsTexto("RAM",h.stats.ram,"%",1);
  $("h-temp-cpu-stats").textContent = statsTexto("CPU",h.stats.cpu_temp," °C",0) +
    (h.stats.cpu_temp ? "" : " (só grava com os sensores completos ativos)");
  $("h-temp-stats").textContent = statsTexto("GPU",h.stats.gpu_temp," °C",0);
  $("h-watts-stats").textContent = statsTexto("GPU",h.stats.gpu_w," W",1);
  $("h-rede-stats").textContent =
    "Download máx: "+(h.stats.rede_down?taxa(h.stats.rede_down[2]):"sem leitura")+
    " · Upload máx: "+(h.stats.rede_up?taxa(h.stats.rede_up[2]):"sem leitura");
  desenharHistorico(h);
};

$("cfg-salvar").addEventListener("click", ()=>{
  enviar({cmd:"salvar-config",
    preco_kwh:Number($("cfg-preco").value),
    alerta_gpu_c:Number($("cfg-gpu").value),
    alerta_cpu_c:Number($("cfg-cpu").value),
    alerta_disco_pct:Number($("cfg-disco").value),
    atualizacao_automatica:$("cfg-atualizacao-automatica").checked});
});
$("cfg-atualizacao-automatica").addEventListener("change", ()=>{
  enviar({cmd:"salvar-config",
    preco_kwh:Number($("cfg-preco").value),
    alerta_gpu_c:Number($("cfg-gpu").value),
    alerta_cpu_c:Number($("cfg-cpu").value),
    alerta_disco_pct:Number($("cfg-disco").value),
    atualizacao_automatica:$("cfg-atualizacao-automatica").checked});
});
$("btn-atualizar-agora").addEventListener("click", ()=>enviar({cmd:"aplicar-atualizacao"}));
$("btn-atualizar-depois").addEventListener("click", ()=>enviar({cmd:"adiar-atualizacao"}));
$("cfg-verificar-atualizacao").addEventListener("click", ()=>enviar({cmd:"verificar-atualizacao"}));
$("sobre-verificar-atualizacao").addEventListener("click", ()=>enviar({cmd:"verificar-atualizacao"}));
$("cfg-aplicar-atualizacao").addEventListener("click", ()=>enviar({cmd:"aplicar-atualizacao"}));
$("sobre-aplicar-atualizacao").addEventListener("click", ()=>enviar({cmd:"aplicar-atualizacao"}));
$("cfg-iniciar").addEventListener("change", e=>{
  enviar({cmd:"iniciar-windows", ligado:e.target.checked});
});
$("cfg-abrir-pasta").addEventListener("click", ()=>enviar({cmd:"abrir-pasta-dados"}));
$("cfg-apagar").addEventListener("click", ()=>{
  if(confirm("Apagar todo o histórico gravado? As configurações ficam."))
    enviar({cmd:"apagar-historico"});
});
$("sobre-credito").addEventListener("click", e=>{
  e.preventDefault(); enviar({cmd:"abrir-credito"});
});
// ---- sensores completos ----
const UNIDADES = {Temperature:"°C",Fan:"RPM",Voltage:"V",Current:"A",Power:"W",
  Clock:"MHz",Load:"%",Level:"%",Humidity:"%",Frequency:"Hz",Flow:"L/h",
  Factor:"",Data:"GB",SmallData:"MB",Throughput:"B/s",TimeSpan:"s",
  Energy:"mWh",Noise:"dBA",Conductivity:"µS/cm"};
const TIPOS_PT = {Temperature:"Temperaturas",Fan:"Fans",Voltage:"Voltagens",
  Current:"Correntes",Power:"Potência",Clock:"Clocks",Load:"Carga",
  Level:"Nível",Data:"Dados",SmallData:"Dados",Throughput:"Vazão",
  Frequency:"Frequência",Flow:"Fluxo",Factor:"Fatores",TimeSpan:"Tempos",
  Energy:"Energia",Noise:"Ruído",Conductivity:"Condutividade",Humidity:"Umidade"};
function valorSensor(sen){
  if(sen.valor===null||sen.valor===undefined) return "sem leitura";
  const casas = (sen.tipo==="Fan"||sen.tipo==="Clock") ? 0 :
    sen.tipo==="Voltage" ? 3 : 1;
  return num(sen.valor,casas)+" "+(UNIDADES[sen.tipo]||"");
}
let ultimoEstadoSensores="";
function renderSensores(SEN){
  const estados={desligado:"desligado","aguardando-uac":"aguardando aprovação no Windows (UAC)",
    "instalando-pawn-io":"instalando o driver PawnIO oficial",ativando:"ativando…",
    ativo:"ativo",erro:"erro — veja a mensagem"};
  $("s-estado").textContent = estados[SEN.estado]||SEN.estado;
  $("s-mensagem").textContent = SEN.mensagem||"";
  $("s-pawnio").textContent = SEN.pawnio_instalado
    ? "Driver PawnIO: instalado neste PC."
    : "Driver PawnIO: não instalado — necessário para temperatura do processador e sensores da placa-mãe.";
  const ocupado = ["aguardando-uac","instalando-pawn-io","ativando"].includes(SEN.estado);
  $("s-ativar").style.display = SEN.estado==="ativo" ? "none" : "";
  $("s-ativar").disabled = ocupado;
  $("s-ativar").textContent = ocupado ? "Aguarde…" : "Ativar sensores completos";
  $("s-desativar").style.display = SEN.estado==="ativo" ? "" : "none";
  $("s-pawnio-btn").style.display = SEN.pawnio_instalado ? "none" : "";
  $("s-pawnio-btn").disabled = ocupado;
  // Árvore só redesenha com a página aberta (payload a cada 1 s).
  if(!$("pg-sensores").classList.contains("ativa")) return;
  if(!SEN.quadro){
    if(ultimoEstadoSensores!=="sem-quadro"){
      ultimoEstadoSensores="sem-quadro";
      $("s-arvore").innerHTML = '<p class="nota">Nenhum sensor lido ainda — ative acima.</p>';
    }
    return;
  }
  ultimoEstadoSensores="com-quadro";
  $("s-arvore").innerHTML = SEN.quadro.hardware.map(hw=>{
    const porTipo={};
    for(const sen of hw.sensores){ (porTipo[sen.tipo]=porTipo[sen.tipo]||[]).push(sen); }
    const grupos = Object.keys(porTipo).map(tipo=>
      "<h2>"+esc(TIPOS_PT[tipo]||tipo)+"</h2>"+
      "<table><thead><tr><th>Sensor</th><th class='num'>Valor</th>"+
      "<th class='num'>Mín</th><th class='num'>Máx</th></tr></thead><tbody>"+
      porTipo[tipo].map(sen=>"<tr><td>"+esc(sen.nome)+"</td><td class='num'>"+
        valorSensor(sen)+"</td><td class='num'>"+
        (sen.min===null?"—":num(sen.min,1))+"</td><td class='num'>"+
        (sen.max===null?"—":num(sen.max,1))+"</td></tr>").join("")+
      "</tbody></table>").join("");
    return "<h2 style='margin-top:26px'>"+esc(hw.nome)+
      ' <span class="nota">'+esc(hw.tipo)+" · "+esc(hw.id)+"</span></h2>"+grupos;
  }).join("");
}
$("s-ativar").addEventListener("click", ()=>enviar({cmd:"ativar-sensores"}));
$("s-desativar").addEventListener("click", ()=>enviar({cmd:"desativar-sensores"}));
$("s-pawnio-btn").addEventListener("click", ()=>{
  if(confirm("Instalar o driver PawnIO oficial e assinado?\n\n"+
    "Ele já vem embutido no Lastro Rust (hash e assinatura conferidos antes de abrir) "+
    "e a janela oficial dele vai aparecer para você confirmar. "+
    "É o driver que programas como FanControl e Libre Hardware Monitor usam para ler sensores."))
    enviar({cmd:"instalar-pawnio"});
});
$("sobre-lhm").addEventListener("click", e=>{ e.preventDefault(); enviar({cmd:"abrir-credito-lhm"}); });
$("sobre-pawnio").addEventListener("click", e=>{ e.preventDefault(); enviar({cmd:"abrir-credito-pawnio"}); });


// ---- fans ----
let fansPreenchido=false;
let fansDom={};        // id -> elementos do cartão
let fansIdsAtuais="";  // assinatura do conjunto de controles
function fansPermitirAbaixo(){ return $("f-permitir-abaixo").checked; }
function fansSalvarConfig(){
  $("f-aviso-abaixo").style.display = fansPermitirAbaixo() ? "block" : "none";
  enviar({cmd:"fan-config",
    reaplicar_ao_ativar:$("f-reaplicar-ativar").checked,
    permitir_abaixo_do_piso:fansPermitirAbaixo()});
  // Piso do slider acompanha a marca na hora.
  for(const id in fansDom){
    const d=fansDom[id];
    d.slider.min = fansPermitirAbaixo() ? 0 : 20;
    d.numero.min = fansPermitirAbaixo() ? 0 : 20;
    if(!fansPermitirAbaixo() && Number(d.slider.value)<20){
      d.slider.value=20; d.numero.value=20;
    }
  }
}
$("f-permitir-abaixo").addEventListener("change", fansSalvarConfig);
$("f-reaplicar-ativar").addEventListener("change", fansSalvarConfig);
$("f-ativar").addEventListener("click", ()=>enviar({cmd:"ativar-sensores"}));
$("f-auto-todos").addEventListener("click", ()=>enviar({cmd:"fan-auto-todos"}));
$("f-reaplicar").addEventListener("click", ()=>enviar({cmd:"fan-reaplicar-salvos",
  permitir_abaixo_do_piso:fansPermitirAbaixo()}));

function renderFans(SEN, CFG){
  if(!CFG) CFG={salvos:{},reaplicar_ao_ativar:false,permitir_abaixo_do_piso:false};
  if(!fansPreenchido){
    fansPreenchido=true;
    $("f-permitir-abaixo").checked=!!CFG.permitir_abaixo_do_piso;
    $("f-reaplicar-ativar").checked=!!CFG.reaplicar_ao_ativar;
    $("f-aviso-abaixo").style.display =
      CFG.permitir_abaixo_do_piso ? "block" : "none";
  }
  const estados={desligado:"desligado","aguardando-uac":"aguardando aprovação no Windows (UAC)",
    "instalando-pawn-io":"instalando o driver PawnIO oficial",ativando:"ativando…",
    ativo:"ativo",erro:"erro — veja a página Sensores"};
  $("f-estado").textContent = estados[SEN.estado]||SEN.estado;
  // Último resultado de fan tem prioridade na mensagem; senão, o
  // estado dos sensores explica o que falta.
  if(SEN.fan_aviso){
    $("f-mensagem").textContent = (SEN.fan_aviso_erro ? "⚠ " : "") + SEN.fan_aviso;
  } else if(SEN.estado!=="ativo"){
    $("f-mensagem").textContent =
      "Controle de fans exige os sensores completos ativos (mesmo componente, "+
      "um UAC só). Ative abaixo ou na página Sensores.";
  } else {
    $("f-mensagem").textContent = SEN.mensagem||"";
  }
  const ativo = SEN.estado==="ativo";
  $("f-ativar").style.display = ativo ? "none" : "";
  $("f-auto-todos").disabled = !ativo;
  $("f-reaplicar").disabled = !ativo;
  if(!$("pg-fans").classList.contains("ativa")) return;

  const controles = (ativo && SEN.quadro && SEN.quadro.controles) || [];
  const assinatura = controles.map(c=>c.id).join("|")+"#"+(ativo?"1":"0");
  if(assinatura!==fansIdsAtuais){
    fansIdsAtuais=assinatura;
    fansDom={};
    if(!ativo){
      $("f-lista").innerHTML = '<p class="nota">Sensores completos desligados — '+
        'nenhum fan é lido nem comandado neste estado.</p>';
      return;
    }
    if(!controles.length){
      $("f-lista").innerHTML = '<div class="cartao"><div class="valor" '+
        'style="font-size:19px">Nenhum fan controlável exposto neste PC</div>'+
        '<div class="detalhe" style="font-size:13.5px">Os sensores estão '+
        'ativos e a leitura continua normal (página Sensores), mas o motor '+
        'não expôs nenhum controle de fan aqui — comum em notebook e em '+
        'placa sem mapeamento conhecido. Não é erro do programa e nenhum '+
        'controle foi inventado.</div></div>';
      return;
    }
    $("f-lista").innerHTML = controles.map(c=>{
      const salvo = CFG.salvos ? CFG.salvos[c.id] : undefined;
      const inicial = c.escolhido!==null && c.escolhido!==undefined ? c.escolhido
        : salvo!==undefined ? salvo
        : c.percentual!==null && c.percentual!==undefined ? Math.round(c.percentual)
        : 50;
      const piso = fansPermitirAbaixo() ? 0 : 20;
      const valor = Math.max(piso, Math.min(100, Math.round(inicial)));
      return '<div class="cartao fan-cartao" data-fan="'+esc(c.id)+'">'+
        '<div class="rotulo">'+esc(c.hardware)+'</div>'+
        '<div class="valor" style="font-size:20px">'+esc(c.nome)+'</div>'+
        '<div class="detalhe" data-fan-detalhe style="font-size:13px"></div>'+
        '<div class="fan-linha">'+
          '<span class="fan-rpm" data-fan-rpm>—</span>'+
          '<input type="range" min="'+piso+'" max="100" step="1" value="'+valor+'" data-fan-slider>'+
          '<input type="number" min="'+piso+'" max="100" step="1" value="'+valor+'" data-fan-numero>'+
          '<span>%</span>'+
          '<button class="acao" data-fan-aplicar>Aplicar</button>'+
          '<button class="acao secundario" data-fan-auto>Automático</button>'+
        '</div></div>';
    }).join("");
    // Liga os eventos de cada cartão uma vez (o DOM só é refeito
    // quando o conjunto de controles muda, para o slider não
    // resetar no meio do arraste a cada segundo).
    document.querySelectorAll("[data-fan]").forEach(cartao=>{
      const id=cartao.getAttribute("data-fan");
      const d={ cartao:cartao,
        detalhe:cartao.querySelector("[data-fan-detalhe]"),
        rpm:cartao.querySelector("[data-fan-rpm]"),
        slider:cartao.querySelector("[data-fan-slider]"),
        numero:cartao.querySelector("[data-fan-numero]"),
        sujo:false };
      fansDom[id]=d;
      d.slider.addEventListener("input", ()=>{
        d.numero.value=d.slider.value; d.sujo=true;
      });
      d.numero.addEventListener("input", ()=>{
        d.slider.value=d.numero.value; d.sujo=true;
      });
      cartao.querySelector("[data-fan-aplicar]").addEventListener("click", ()=>{
        const percentual=Number(d.numero.value);
        d.sujo=false;
        enviar({cmd:"fan-aplicar", id:id, percentual:percentual,
          permitir_abaixo_do_piso:fansPermitirAbaixo()});
      });
      cartao.querySelector("[data-fan-auto]").addEventListener("click", ()=>{
        d.sujo=false;
        enviar({cmd:"fan-auto", id:id});
      });
    });
  }
  // Atualização ao vivo: RPM, modo e percentual atual. Slider e
  // número só acompanham se ele não estiver mexendo (sujo).
  for(const c of controles){
    const d=fansDom[c.id];
    if(!d) continue;
    d.rpm.textContent = c.rpm!==null && c.rpm!==undefined
      ? num(c.rpm,0)+" RPM" : "RPM sem leitura";
    const modo = c.failsafe ? "FAILSAFE (100% por temperatura)"
      : c.modo==="manual" ? "manual" : c.modo==="automatico" ? "automático"
      : "modo não informado pelo motor";
    const salvo = CFG.salvos ? CFG.salvos[c.id] : undefined;
    d.detalhe.textContent = "Modo atual: "+modo+
      " · percentual lido: "+(c.percentual===null||c.percentual===undefined
        ? "sem leitura" : num(c.percentual,0)+"%")+
      (c.escolhido!==null && c.escolhido!==undefined
        ? " · escolhido: "+num(c.escolhido,0)+"%" : "")+
      (salvo!==undefined ? " · salvo: "+num(salvo,0)+"%" : "")+
      (c.min!==null && c.min!==undefined && c.max!==null && c.max!==undefined
        ? " · faixa do controle: "+num(c.min,0)+"–"+num(c.max,0)+"%" : "");
    if(!d.sujo && document.activeElement!==d.slider &&
       document.activeElement!==d.numero &&
       c.escolhido!==null && c.escolhido!==undefined){
      d.slider.value=Math.round(c.escolhido);
      d.numero.value=Math.round(c.escolhido);
    }
  }
}

// ---- overlay ----
function configOverlayAtual(){
  return {
    canto:$("o-canto").value, tamanho:$("o-tamanho").value,
    opacidade:Number($("o-opacidade").value)/100,
    metricas:{ fps:$("o-m-fps").checked, frametime:$("o-m-frametime").checked,
      grafico:$("o-m-grafico").checked, cpu:$("o-m-cpu").checked,
      gpu:$("o-m-gpu").checked, ram:$("o-m-ram").checked,
      vram:$("o-m-vram").checked, clocks:$("o-m-clocks").checked },
    atalho:$("o-atalho").value, atalho_captura:$("o-atalho-captura").value,
    so_jogo:$("o-so-jogo").checked
  };
}
function salvarOverlay(){
  $("o-opacidade-valor").textContent=$("o-opacidade").value+"%";
  enviar({cmd:"salvar-overlay", overlay:configOverlayAtual()});
}
["o-canto","o-tamanho","o-opacidade","o-atalho","o-atalho-captura","o-so-jogo",
 "o-m-fps","o-m-frametime","o-m-grafico","o-m-cpu","o-m-gpu","o-m-ram",
 "o-m-vram","o-m-clocks"].forEach(id=>{
  $(id).addEventListener("change", salvarOverlay);
});
$("o-opacidade").addEventListener("input", ()=>{
  $("o-opacidade-valor").textContent=$("o-opacidade").value+"%";
});
$("o-ativar").addEventListener("click", ()=>enviar({cmd:"ativar-overlay"}));
$("o-desativar").addEventListener("click", ()=>enviar({cmd:"desativar-overlay"}));
$("o-captura-iniciar").addEventListener("click", ()=>enviar({cmd:"iniciar-captura"}));
$("o-captura-parar").addEventListener("click", ()=>enviar({cmd:"parar-captura"}));
$("o-captura-exportar").addEventListener("click", ()=>enviar({cmd:"exportar-captura-csv"}));
let overlayPreenchido=false;
function renderOverlay(OV, CFG){
  if(!OV) OV={estado:"desligado",mensagem:"Overlay desligado."};
  const estados={desligado:"desligado","aguardando-uac":"aguardando aprovação no Windows (UAC)",
    ativando:"ativando…",ativo:"ativo",erro:"erro — veja a mensagem"};
  $("o-estado").textContent = estados[OV.estado]||OV.estado;
  $("o-mensagem").textContent = OV.mensagem||"";
  $("o-ao-vivo").textContent = OV.jogo
    ? OV.jogo+" · "+(OV.fps===null||OV.fps===undefined?"medindo…":
        num(OV.fps,0)+" FPS · frametime "+num(OV.frametime_ms,2)+" ms"+
        " · 1% low "+num(OV.low_1_fps,0)+" · 0,1% low "+num(OV.low_01_fps,0))
    : "";
  const ocupado=["aguardando-uac","ativando"].includes(OV.estado);
  $("o-ativar").style.display = OV.estado==="ativo" ? "none" : "";
  $("o-ativar").disabled = ocupado;
  $("o-ativar").textContent = ocupado ? "Aguarde…" : "Ativar overlay";
  $("o-desativar").style.display = OV.estado==="ativo" ? "" : "none";
  $("o-captura-iniciar").style.display = OV.captura_ativa ? "none" : "";
  $("o-captura-parar").style.display = OV.captura_ativa ? "" : "none";
  if(OV.captura_ativa){
    $("o-captura-resultado").textContent =
      "Capturando… "+num(OV.captura_quadros||0,0)+" quadros. "+
      "Para pelo botão ou pelo atalho de captura.";
  } else if(OV.captura_resultado){
    const r=OV.captura_resultado, st=r.estatisticas;
    $("o-captura-resultado").textContent =
      r.aplicativo+" · "+num(r.duracao_seg,1)+" s · "+num(st.quadros,0)+" quadros"+
      " · média "+num(st.fps_medio,1)+" FPS"+
      " · 1% low "+num(st.low_1_fps,1)+" FPS"+
      " · 0,1% low "+num(st.low_01_fps,1)+" FPS"+
      " · frametime médio "+num(st.frametime_medio_ms,2)+" ms"+
      " · frametime máximo "+num(st.frametime_max_ms,2)+" ms";
  }
  if(CFG && !overlayPreenchido){
    overlayPreenchido=true;
    $("o-canto").value=CFG.canto; $("o-tamanho").value=CFG.tamanho;
    $("o-opacidade").value=Math.round(CFG.opacidade*100);
    $("o-opacidade-valor").textContent=$("o-opacidade").value+"%";
    $("o-atalho").value=CFG.atalho;
    $("o-atalho-captura").value=CFG.atalho_captura;
    $("o-so-jogo").checked=!!CFG.so_jogo;
    const m=CFG.metricas||{};
    $("o-m-fps").checked=m.fps!==false;
    $("o-m-frametime").checked=m.frametime!==false;
    $("o-m-grafico").checked=m.grafico!==false;
    $("o-m-cpu").checked=m.cpu!==false;
    $("o-m-gpu").checked=m.gpu!==false;
    $("o-m-ram").checked=m.ram!==false;
    $("o-m-vram").checked=m.vram!==false;
    $("o-m-clocks").checked=m.clocks!==false;
  }
}
$("sobre-presentmon").addEventListener("click", e=>{ e.preventDefault(); enviar({cmd:"abrir-credito-presentmon"}); });

window.addEventListener("resize", desenharTudo);
enviar({cmd:"pronto"});
</script>
</body>
</html>
"##;
