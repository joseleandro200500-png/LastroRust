//! Interface embutida (HTML/CSS/JS) do Lastro Rust. Sem nenhum
//! recurso externo: nada de rede, fonte ou script de fora.

pub const HTML: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">
<title>Lastro Rust __VERSAO__ — Edição Leandro</title>
<style>
  *{box-sizing:border-box;margin:0;padding:0}
  :root{
    --fundo:#070d16;--fundo2:#0a1322;--painel:#101b2d;--painel2:#15243c;
    --painel3:#0c1626;--borda:#213451;--borda-suave:#1a2a44;
    --texto:#edf4fb;--fraco:#a7b8cc;--fraco2:#92a7c0;--teal:#2dd4bf;
    --teal-escuro:#04241f;--ambar:#fbbf24;--vermelho:#fb7185;--azul:#38bdf8;
    --raio:16px;--raio-p:11px;--sombra:0 14px 34px rgba(0,0,0,.24);
  }
  html{color-scheme:dark}
  body{background:
      radial-gradient(900px 480px at 88% -10%,rgba(45,212,191,.10),transparent 60%),
      radial-gradient(760px 520px at -10% 110%,rgba(56,189,248,.07),transparent 60%),
      linear-gradient(180deg,var(--fundo2),var(--fundo));
    color:var(--texto);font-family:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;
    font-size:14px;display:flex;height:100vh;overflow:hidden;-webkit-font-smoothing:antialiased}
  ::selection{background:rgba(45,212,191,.35)}
  button,input,select{font:inherit}
  button:focus-visible,input:focus-visible,select:focus-visible,a:focus-visible{
    outline:2px solid var(--teal);outline-offset:2px}
  /* ---------- navegação ---------- */
  nav{width:222px;flex:0 0 222px;background:rgba(9,17,30,.88);
    border-right:1px solid var(--borda-suave);padding:20px 14px 16px;
    display:flex;flex-direction:column;gap:3px;overflow-y:auto}
  .marca-linha{display:flex;align-items:center;gap:11px;padding:2px 8px 16px}
  .marca-texto{display:flex;flex-direction:column;gap:1px;min-width:0}
  .marca-icone{width:36px;height:36px;flex:0 0 36px;border-radius:11px;
    background:linear-gradient(145deg,#134e4a,#0f766e);display:grid;place-items:center;
    box-shadow:inset 0 1px 0 rgba(255,255,255,.16),0 8px 18px rgba(0,0,0,.28)}
  .marca-icone svg{width:21px;height:21px;stroke:#ccfbf1}
  nav .marca{font-size:19px;font-weight:750;letter-spacing:-.02em;line-height:1.1}
  nav .marca span{color:var(--teal)}
  nav .sub{color:var(--fraco2);font-size:11px;padding:0;margin:0}
  nav button{display:flex;align-items:center;gap:11px;background:none;border:1px solid transparent;
    color:var(--fraco);text-align:left;padding:9px 11px;border-radius:12px;
    font-size:14px;cursor:pointer;transition:background .16s,color .16s,border-color .16s}
  nav button svg{width:18px;height:18px;flex:0 0 18px;stroke:currentColor;fill:none;
    stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  nav button:hover{background:rgba(21,36,60,.75);color:var(--texto)}
  nav button.ativo{background:linear-gradient(90deg,rgba(45,212,191,.16),rgba(45,212,191,.05));
    border-color:rgba(45,212,191,.32);color:#99f6e4;font-weight:650;
    box-shadow:inset 3px 0 0 var(--teal)}
  nav .rodape{margin-top:auto;padding:14px 9px 2px;border-top:1px solid var(--borda-suave);
    color:var(--fraco2);font-size:11.5px;line-height:1.65}
  nav .rodape b{color:var(--fraco);font-weight:650}
  .ponto{display:inline-block;width:7px;height:7px;border-radius:50%;background:#64748b;
    margin-right:6px;vertical-align:1px}
  .ponto.on{background:var(--teal);box-shadow:0 0 0 3px rgba(45,212,191,.16)}
  .ponto.alerta{background:var(--ambar);box-shadow:0 0 0 3px rgba(251,191,36,.16)}
  /* ---------- conteúdo ---------- */
  main{flex:1;overflow-y:auto;padding:28px clamp(20px,3.2vw,44px) 48px;scrollbar-color:#2b4264 transparent}
  main::-webkit-scrollbar,nav::-webkit-scrollbar{width:10px}
  main::-webkit-scrollbar-thumb,nav::-webkit-scrollbar-thumb{background:#243a5c;border-radius:99px;
    border:2px solid var(--fundo)}
  .pagina{display:none;max-width:1240px;margin:0 auto}
  .pagina.ativa{display:block;animation:entrar .22s ease-out}
  @keyframes entrar{from{opacity:0;transform:translateY(5px)}to{opacity:1;transform:none}}
  h1{font-size:clamp(25px,2.4vw,34px);font-weight:760;letter-spacing:-.03em;margin-bottom:6px}
  h2{font-size:16px;font-weight:700;letter-spacing:-.01em;margin:26px 0 12px}
  .descricao{color:var(--fraco);line-height:1.6;max-width:860px;margin-bottom:18px}
  .frase{font-size:17px;color:#cbd8e8;margin:2px 0 18px}
  #banner,#aviso,#banner-atualizacao{display:none;border-radius:14px;padding:13px 16px;
    margin:0 auto 16px;max-width:1240px;line-height:1.5}
  #banner{background:rgba(251,113,133,.12);border:1px solid rgba(251,113,133,.55);color:#ffe4e6}
  #aviso{background:rgba(45,212,191,.11);border:1px solid rgba(45,212,191,.5);
    color:#ccfbf1;white-space:pre-wrap}
  #aviso.erro{background:rgba(251,113,133,.12);border-color:rgba(251,113,133,.55);color:#ffe4e6}
  #banner-atualizacao{background:linear-gradient(90deg,rgba(45,212,191,.16),rgba(56,189,248,.08));
    border:1px solid rgba(45,212,191,.5);color:#e6fff9;align-items:center;gap:12px;flex-wrap:wrap;
    box-shadow:var(--sombra)}
  #banner-atualizacao .texto{flex:1;min-width:230px}
  /* faixa de estado do Início */
  .estado-faixa{display:flex;flex-wrap:wrap;gap:10px;margin:0 0 18px}
  .estado-pill{display:flex;align-items:center;gap:8px;background:rgba(16,27,45,.82);
    border:1px solid var(--borda-suave);border-radius:999px;padding:8px 14px;
    color:var(--fraco);font-size:12.5px}
  .estado-pill b{color:var(--texto);font-weight:650}
  /* ---------- cartões e medidores ---------- */
  .grade{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:16px}
  .cartao{position:relative;background:linear-gradient(180deg,rgba(24,40,64,.92),rgba(14,25,42,.96));
    border:1px solid var(--borda-suave);border-radius:var(--raio);padding:18px;
    box-shadow:0 10px 26px rgba(0,0,0,.18);overflow:hidden}
  .cartao::before{content:"";position:absolute;inset:0 0 auto;height:1px;
    background:linear-gradient(90deg,transparent,rgba(153,246,228,.28),transparent)}
  .cartao .rotulo{color:var(--fraco2);font-size:11px;font-weight:700;
    text-transform:uppercase;letter-spacing:.11em;margin-bottom:7px}
  .cartao .valor{font-size:34px;font-weight:780;letter-spacing:-.035em;line-height:1.05;
    font-variant-numeric:tabular-nums}
  .cartao .valor small{font-size:15px;color:var(--fraco);font-weight:550;letter-spacing:0}
  .cartao .detalhe{color:var(--fraco);font-size:12.5px;margin-top:7px;line-height:1.55;
    overflow-wrap:anywhere}
  .cartao canvas{width:100%;height:46px;margin-top:12px;display:block}
  .barra{height:8px;background:#0a1526;border:1px solid rgba(255,255,255,.04);
    border-radius:99px;overflow:hidden;margin-top:12px}
  .barra>div{height:100%;width:0;background:linear-gradient(90deg,#0d9488,var(--teal));
    border-radius:99px;transition:width .55s ease,background .3s}
  .barra>div.quente{background:linear-gradient(90deg,#d97706,var(--ambar))}
  .barra>div.critico{background:linear-gradient(90deg,#e11d48,var(--vermelho))}
  /* ---------- tabelas / árvore ---------- */
  table{width:100%;border-collapse:separate;border-spacing:0;background:rgba(13,24,40,.92);
    border:1px solid var(--borda-suave);border-radius:14px;overflow:hidden}
  th,td{text-align:left;padding:9px 13px;border-bottom:1px solid rgba(33,52,81,.65)}
  th{color:var(--fraco2);font-size:11px;font-weight:700;text-transform:uppercase;
    letter-spacing:.09em;background:rgba(21,36,60,.55)}
  tbody tr{transition:background .14s}
  tbody tr:nth-child(even){background:rgba(255,255,255,.018)}
  tbody tr:hover{background:rgba(45,212,191,.055)}
  tr:last-child td{border-bottom:none}
  td.num,th.num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
  .tabela-scroll{overflow-x:auto;border-radius:14px;border:1px solid var(--borda-suave)}
  .tabela-scroll table{display:table;width:100%;border:none;border-radius:0}
  /* ---------- Sensores estilo HWiNFO (0.6.0) ---------- */
  .sensores-barra{display:flex;gap:10px;align-items:center;flex-wrap:wrap;margin:20px 0 12px}
  .sensores-barra input[type=search]{margin:0;flex:1;min-width:210px}
  .sensores-barra .conta{color:var(--fraco2);font-size:12.5px;white-space:nowrap}
  button.icone{display:inline-flex;align-items:center;gap:8px}
  button.icone svg{width:16px;height:16px;stroke:currentColor;fill:none;stroke-width:1.9;
    stroke-linecap:round;stroke-linejoin:round}
  .tabela-sensores{min-height:280px;max-height:calc(100vh - 250px);overflow:auto;border:1px solid var(--borda-suave);
    border-radius:14px;background:rgba(11,20,35,.94);box-shadow:var(--sombra)}
  .tabela-sensores table{border:none;border-radius:0;background:transparent}
  .tabela-sensores thead th{position:sticky;top:0;z-index:3;background:#14243e;
    box-shadow:0 1px 0 var(--borda)}
  .tabela-sensores th,.tabela-sensores td{padding:5px 12px;font-size:13px;line-height:1.45}
  .tabela-sensores td.num{font-variant-numeric:tabular-nums;white-space:nowrap}
  .tabela-sensores td.atual{font-weight:700;color:#e6fff9}
  .tabela-sensores td.novo-max{color:#fda4af;background:rgba(251,113,133,.14)}
  .tabela-sensores td.novo-min{color:#7dd3fc;background:rgba(56,189,248,.13)}
  .tabela-sensores td.estat{color:var(--fraco)}
  tr.grupo-hardware td{background:linear-gradient(90deg,rgba(45,212,191,.13),rgba(21,36,60,.45));
    border-top:1px solid var(--borda);border-bottom:1px solid var(--borda-suave);
    padding:8px 12px;cursor:pointer;user-select:none}
  tr.grupo-hardware:hover td{background:linear-gradient(90deg,rgba(45,212,191,.18),rgba(21,36,60,.55))}
  tr.grupo-hardware .seta{display:inline-block;width:16px;color:var(--teal);
    transition:transform .15s}
  tr.grupo-hardware.fechado .seta{transform:rotate(-90deg)}
  tr.grupo-hardware .nome-hw{font-weight:750;font-size:13.5px;letter-spacing:-.01em}
  tr.grupo-hardware .tipo-hw{color:var(--fraco2);font-size:11.5px;margin-left:9px}
  tr.grupo-tipo td{color:var(--fraco2);font-size:11px;font-weight:700;text-transform:uppercase;
    letter-spacing:.09em;padding:9px 12px 3px;border-bottom:none;background:transparent}
  tr.linha-sensor td:first-child{padding-left:34px;color:#d7e3f1}
  .tipo-ponto{display:inline-block;width:7px;height:7px;border-radius:50%;margin-right:8px;
    vertical-align:1px;background:#64748b}
  /* ---------- Peças estilo HWiNFO (0.6.0) ---------- */
  .pecas-layout{display:grid;grid-template-columns:290px 1fr;gap:16px;align-items:start}
  .pecas-arvore{background:rgba(13,24,40,.92);border:1px solid var(--borda-suave);
    border-radius:14px;padding:10px;box-shadow:var(--sombra)}
  .pecas-arvore .raiz{display:flex;align-items:center;gap:9px;padding:8px 10px;
    font-weight:750;font-size:13.5px;overflow-wrap:anywhere}
  .pecas-arvore .raiz svg,.pecas-arvore button svg{width:17px;height:17px;flex:0 0 17px;
    stroke:var(--teal);fill:none;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .pecas-arvore button{display:flex;align-items:center;gap:9px;width:100%;background:none;
    border:1px solid transparent;color:var(--fraco);text-align:left;padding:8px 10px 8px 34px;
    border-radius:10px;font-size:13.5px;cursor:pointer;position:relative;
    transition:background .15s,color .15s}
  .pecas-arvore button::before{content:"";position:absolute;left:20px;top:-4px;bottom:50%;
    border-left:1px solid #2b4264}
  .pecas-arvore button::after{content:"";position:absolute;left:20px;top:50%;width:9px;
    border-top:1px solid #2b4264}
  .pecas-arvore button:hover{background:rgba(21,36,60,.75);color:var(--texto)}
  .pecas-arvore button.ativo{background:linear-gradient(90deg,rgba(45,212,191,.16),rgba(45,212,191,.05));
    border-color:rgba(45,212,191,.32);color:#99f6e4;font-weight:650}
  .pecas-detalhe table td:first-child{color:var(--fraco);width:38%;vertical-align:top}
  .pecas-detalhe table td:last-child{font-weight:600;overflow-wrap:anywhere}
  .pecas-detalhe tr.secao td{background:linear-gradient(90deg,rgba(45,212,191,.13),rgba(21,36,60,.45));
    font-weight:750;color:var(--texto)}
  @media (max-width:980px){.pecas-layout{grid-template-columns:1fr}
    .tabela-sensores{max-height:none}}
  .nota{color:var(--fraco);font-size:12.5px;line-height:1.65;margin-top:12px;max-width:900px}
  .sem{color:var(--ambar)}
  .duas{display:grid;grid-template-columns:1fr 1fr;gap:16px}
  .estado-vazio{background:rgba(16,27,45,.7);border:1px dashed #2b4264;border-radius:var(--raio);
    padding:22px;color:var(--fraco);line-height:1.6;margin-top:14px}
  .estado-vazio b{color:var(--texto)}
  /* ---------- controles ---------- */
  button.acao{background:linear-gradient(180deg,#5eead4,var(--teal));color:var(--teal-escuro);
    border:1px solid rgba(153,246,228,.65);border-radius:11px;padding:9px 17px;
    font-size:14px;font-weight:700;cursor:pointer;box-shadow:0 7px 18px rgba(13,148,136,.22);
    transition:filter .15s,transform .15s,opacity .15s}
  button.acao:hover:not(:disabled){filter:brightness(1.07)}
  button.acao:active:not(:disabled){transform:translateY(1px)}
  button.acao:disabled{opacity:.48;cursor:wait;box-shadow:none}
  button.secundario{background:var(--painel2);color:var(--texto);border-color:var(--borda);
    box-shadow:none}
  button.perigo{background:rgba(251,113,133,.13);color:#fecdd3;border-color:rgba(251,113,133,.55);
    box-shadow:none}
  button.periodo.ativo{background:linear-gradient(180deg,#5eead4,var(--teal));
    color:var(--teal-escuro);border-color:rgba(153,246,228,.65)}
  .linha-botoes{display:flex;gap:10px;flex-wrap:wrap;margin:14px 0}
  label.campo{display:block;margin:17px 0 6px;color:var(--fraco);font-size:13px;font-weight:600}
  input[type=number],input[type=text],input[type=search],select{
    background:#0a1526;border:1px solid var(--borda);color:var(--texto);
    border-radius:11px;padding:10px 13px;font-size:14px;width:230px;max-width:100%;
    transition:border-color .15s,box-shadow .15s}
  input[type=search]{width:360px;margin-bottom:13px}
  select{width:275px}
  input:focus,select:focus{border-color:rgba(45,212,191,.7);
    box-shadow:0 0 0 3px rgba(45,212,191,.13);outline:none}
  .interruptor{display:flex;align-items:flex-start;gap:11px;margin:17px 0;cursor:pointer;
    color:#d7e3f1;line-height:1.5;max-width:820px}
  .interruptor input,.metricas input{width:18px;height:18px;flex:0 0 18px;
    accent-color:var(--teal);margin-top:1px;cursor:pointer}
  .grafico-grande{width:100%;height:160px;display:block}
  ul.lista{margin:8px 0 8px 20px;line-height:1.8;color:var(--fraco);max-width:920px}
  ul.lista b{color:var(--texto)}
  a{color:var(--azul);text-underline-offset:3px}
  .mono{font-family:"Cascadia Mono",Consolas,monospace;font-size:12.5px;color:var(--fraco);
    word-break:break-all}
  input[type=range]{-webkit-appearance:none;appearance:none;height:8px;border-radius:99px;
    background:linear-gradient(90deg,#0d9488,var(--teal));cursor:pointer}
  input[type=range]::-webkit-slider-thumb{-webkit-appearance:none;width:21px;height:21px;
    border-radius:50%;background:#ecfeff;border:3px solid #0f766e;
    box-shadow:0 3px 10px rgba(0,0,0,.38);cursor:grab}
  input[type=range]::-webkit-slider-thumb:active{cursor:grabbing;transform:scale(1.08)}
  input[type=range]::-moz-range-thumb{width:17px;height:17px;border-radius:50%;
    background:#ecfeff;border:3px solid #0f766e;box-shadow:0 3px 10px rgba(0,0,0,.38)}
  .metricas{display:flex;flex-wrap:wrap;gap:9px 24px;margin:9px 0}
  .metricas label{display:flex;align-items:center;gap:8px;cursor:pointer;color:#d7e3f1}
  .modelos-overlay{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));
    gap:12px;margin:9px 0 4px;max-width:980px}
  .modelo-overlay{text-align:left;background:rgba(13,25,44,.72);
    border:1px solid var(--borda);border-radius:14px;padding:13px 14px;cursor:pointer;
    color:var(--texto);transition:border-color .15s,box-shadow .15s}
  .modelo-overlay:hover{border-color:rgba(45,212,191,.55)}
  .modelo-overlay.ativo{border-color:var(--teal);
    box-shadow:0 0 0 3px rgba(45,212,191,.16)}
  .modelo-overlay .modelo-nome{font-weight:750;font-size:14.5px}
  .modelo-overlay .modelo-desc{color:var(--fraco);font-size:12.5px;
    line-height:1.5;margin-top:4px}
  .modelo-previa{margin-top:10px;background:#0c0e12;border:1px solid #46505f;
    border-radius:6px;padding:8px 10px;font-family:Consolas,monospace;
    font-size:11px;line-height:1.55;color:#ebf0f5;white-space:pre;overflow:hidden}
  .modelo-previa .fps{color:#6ee7a0;font-weight:700;font-size:15px}
  .modelo-previa .rot{color:#96a2b2}
  .fan-cartao{margin-bottom:16px}
  .fan-linha{display:flex;align-items:center;gap:14px;flex-wrap:wrap;margin-top:14px}
  .fan-linha input[type=range]{flex:1 1 160px;min-width:120px;width:auto}
  .fan-linha input[type=number]{width:88px;text-align:right;font-variant-numeric:tabular-nums}
  .fan-rpm{font-size:21px;font-weight:760;letter-spacing:-.02em;min-width:118px;
    font-variant-numeric:tabular-nums}
  .fan-aviso{background:rgba(251,191,36,.10);border:1px solid rgba(251,191,36,.5);
    color:#fde68a;border-radius:12px;padding:11px 14px;margin:12px 0;display:none;line-height:1.55}
  /* ---------- responsivo ---------- */
  @media (max-width:980px){.duas{grid-template-columns:1fr}}
  @media (max-width:760px){
    nav{width:70px;flex-basis:70px;padding:16px 10px}
    nav .marca-texto,nav button span,nav .rodape .rodape-texto{display:none}
    .marca-linha{justify-content:center;padding:0 0 14px}
    nav button{justify-content:center;padding:11px 0}
    nav .rodape{text-align:center}
    main{padding:22px 16px 40px}
    .grade{grid-template-columns:1fr}
    .cartao .valor{font-size:30px}
  }
  @media (min-width:1800px){
    body{font-size:15px}.pagina{max-width:1380px}
    .grade{grid-template-columns:repeat(auto-fit,minmax(280px,1fr))}
    .cartao .valor{font-size:38px}
  }
  @media (prefers-reduced-motion:reduce){
    *,*::before,*::after{animation:none!important;transition:none!important;scroll-behavior:auto!important}
  }

  .tu-editor{width:100%;height:320px;display:block;touch-action:none;cursor:crosshair}
  .tu-editor:focus{outline:2px solid rgba(45,212,191,.6);outline-offset:2px}
  .tu-modal{position:fixed;inset:0;z-index:60;background:rgba(3,7,14,.78);
    display:none;align-items:stretch;justify-content:center;padding:18px}
  .tu-modal.aberto{display:flex}
  .tu-modal-caixa{flex:1;max-width:1500px;display:flex;flex-direction:column;
    background:var(--painel);border:1px solid var(--borda);border-radius:18px;
    padding:18px 20px;box-shadow:0 30px 80px rgba(0,0,0,.55)}
  .tu-modal-topo{display:flex;align-items:center;gap:14px;flex-wrap:wrap}
  .tu-modal-topo h2{margin:0;font-size:19px}
  .tu-modal-topo .detalhe{flex:1;min-width:220px}
  .tu-curva-grande{flex:1;width:100%;min-height:340px;display:block;
    touch-action:none;cursor:crosshair}
  .tu-curva-grande:focus{outline:2px solid rgba(45,212,191,.6);outline-offset:2px}
  .tu-dica{position:fixed;z-index:70;pointer-events:none;display:none;
    background:#0b1626;border:1px solid var(--borda);border-radius:9px;
    padding:5px 9px;font-size:12.5px;color:var(--texto);
    box-shadow:0 8px 24px rgba(0,0,0,.45)}
  .tu-slider{padding:12px 0;border-bottom:1px solid var(--borda-suave)}
  .tu-slider:last-child{border-bottom:none}
  .tu-slider-cab{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;
    font-weight:650;font-size:14px}
  .tu-slider-faixa{color:var(--fraco2);font-size:12px;font-weight:550;
    font-variant-numeric:tabular-nums}
  .tu-slider-linha{display:flex;align-items:center;flex-wrap:wrap;gap:10px 12px;margin-top:8px}
  .tu-slider-linha input[type=range]{flex:1 1 160px;min-width:120px;width:auto}
  .tu-slider-linha input[type=number]{width:96px;text-align:right;
    font-variant-numeric:tabular-nums}
  .tu-unidade{color:var(--fraco);font-size:12.5px;min-width:34px}
  .tu-fan-auto{display:flex;align-items:center;gap:7px;color:var(--fraco);
    font-size:13px;cursor:pointer}
  .tu-perfil{display:flex;align-items:center;gap:10px;flex-wrap:wrap;
    padding:10px 0;border-bottom:1px solid var(--borda-suave)}
  .tu-perfil:last-child{border-bottom:none}
  .tu-perfil input[type=text]{flex:1 1 180px;min-width:150px;max-width:260px}
  /* ---------- Liquid Glass (0.8.0) ----------
     Vidro de verdade: acrílico do Windows 11 atrás da janela
     (DWM, main.rs), superfícies translúcidas com desfoque +
     saturação, brilho especular na borda superior e auroras
     teal/azul/violeta flutuando atrás do vidro — mesma técnica
     da Muse Calculadora. Tudo sob body:not(.sem-vidro): desligar
     em Configurações devolve o visual opaco da 0.7.0, sem tocar
     em layout, ids nem comandos. Legibilidade manda: texto e
     números ficam sobre vidro escuro o bastante, blur só atrás
     das superfícies, nunca sobre o texto. */
  body:not(.sem-vidro){
    background:
      radial-gradient(980px 540px at 90% -12%,rgba(45,212,191,.20),transparent 62%),
      radial-gradient(840px 580px at -12% 112%,rgba(139,92,246,.16),transparent 62%),
      radial-gradient(700px 460px at 45% 55%,rgba(56,189,248,.10),transparent 66%),
      linear-gradient(165deg,rgba(10,22,38,.80),rgba(6,12,22,.86));
    position:relative}
  body:not(.sem-vidro)::before,body:not(.sem-vidro)::after{
    content:"";position:fixed;border-radius:50%;
    pointer-events:none;z-index:0;will-change:transform}
  body:not(.sem-vidro)::before{width:680px;height:680px;top:-260px;right:-180px;
    background:radial-gradient(circle,rgba(45,212,191,.22) 0%,rgba(45,212,191,.06) 42%,transparent 70%);
    animation:aurora-flutuar 26s ease-in-out infinite alternate}
  body:not(.sem-vidro)::after{width:720px;height:720px;bottom:-300px;left:-200px;
    background:radial-gradient(circle,rgba(139,92,246,.20) 0%,rgba(139,92,246,.05) 42%,transparent 70%);
    animation:aurora-flutuar 32s ease-in-out infinite alternate-reverse}
  @keyframes aurora-flutuar{
    from{transform:translate(0,0) scale(1)}
    to{transform:translate(-46px,54px) scale(1.12)}}
  body:not(.sem-vidro) nav,body:not(.sem-vidro) main{position:relative;z-index:1}
  /* superfícies de vidro fosco */
  body:not(.sem-vidro) nav{
    background:linear-gradient(180deg,rgba(255,255,255,.07),rgba(255,255,255,.02) 40%,rgba(10,20,36,.34));
    -webkit-backdrop-filter:blur(22px) saturate(175%);
    backdrop-filter:blur(22px) saturate(175%);
    border-right:1px solid rgba(255,255,255,.13);
    box-shadow:inset -1px 0 0 rgba(255,255,255,.05),18px 0 44px rgba(0,0,0,.22)}
  body:not(.sem-vidro) .cartao,body:not(.sem-vidro) table,
  body:not(.sem-vidro) .tabela-sensores,body:not(.sem-vidro) .tabela-scroll,
  body:not(.sem-vidro) .pecas-arvore,
  body:not(.sem-vidro) .estado-vazio,body:not(.sem-vidro) .estado-pill{
    background:linear-gradient(180deg,rgba(255,255,255,.10),rgba(255,255,255,.035) 46%,rgba(12,24,42,.42));
    -webkit-backdrop-filter:blur(18px) saturate(170%);
    backdrop-filter:blur(18px) saturate(170%);
    border:1px solid rgba(255,255,255,.15);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.30),
      inset 0 -14px 24px rgba(255,255,255,.035),0 16px 38px rgba(0,0,0,.30)}
  body:not(.sem-vidro) .tabela-sensores table,
  body:not(.sem-vidro) .tabela-scroll table{background:transparent;
    -webkit-backdrop-filter:none;backdrop-filter:none;border:none;box-shadow:none}
  /* cabeçalho fixo da tabela densa: vidro mais fechado para o
     texto rolar por baixo sem perder leitura */
  body:not(.sem-vidro) .tabela-sensores thead th{background:rgba(15,29,50,.90);
    -webkit-backdrop-filter:blur(14px) saturate(160%);
    backdrop-filter:blur(14px) saturate(160%);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.20),0 1px 0 rgba(255,255,255,.12)}
  body:not(.sem-vidro) th{background:rgba(255,255,255,.05)}
  body:not(.sem-vidro) tbody tr:nth-child(even){background:rgba(255,255,255,.030)}
  body:not(.sem-vidro) tbody tr:hover{background:rgba(45,212,191,.09)}
  body:not(.sem-vidro) tr.grupo-hardware td{
    background:linear-gradient(90deg,rgba(45,212,191,.20),rgba(255,255,255,.045))}
  body:not(.sem-vidro) .pecas-detalhe tr.secao td{
    background:linear-gradient(90deg,rgba(45,212,191,.20),rgba(255,255,255,.045))}
  /* pílula de vidro teal no item ativo */
  body:not(.sem-vidro) nav button{border-radius:999px}
  body:not(.sem-vidro) nav button:hover{background:rgba(255,255,255,.09)}
  body:not(.sem-vidro) nav button.ativo{
    background:linear-gradient(160deg,rgba(94,234,212,.34),rgba(45,212,191,.14));
    -webkit-backdrop-filter:blur(14px) saturate(180%);
    backdrop-filter:blur(14px) saturate(180%);
    border-color:rgba(153,246,228,.45);color:#ccfbf1;
    box-shadow:inset 0 1px 0 rgba(255,255,255,.45),
      inset 0 -8px 14px rgba(4,36,31,.25),0 8px 22px rgba(13,148,136,.35)}
  body:not(.sem-vidro) .pecas-arvore button.ativo{
    background:linear-gradient(160deg,rgba(94,234,212,.30),rgba(45,212,191,.12));
    border-color:rgba(153,246,228,.42);color:#ccfbf1;
    box-shadow:inset 0 1px 0 rgba(255,255,255,.40),0 6px 18px rgba(13,148,136,.30)}
  body:not(.sem-vidro) .marca-icone{
    background:linear-gradient(145deg,rgba(94,234,212,.55),rgba(15,118,110,.75));
    border:1px solid rgba(255,255,255,.35);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.55),0 10px 24px rgba(13,148,136,.40)}
  /* banners e avisos no mesmo material */
  body:not(.sem-vidro) #banner,body:not(.sem-vidro) #aviso,
  body:not(.sem-vidro) #banner-atualizacao{
    -webkit-backdrop-filter:blur(18px) saturate(175%);
    backdrop-filter:blur(18px) saturate(175%);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.30),0 16px 38px rgba(0,0,0,.30)}
  body:not(.sem-vidro) #banner-atualizacao{
    background:linear-gradient(100deg,rgba(45,212,191,.26),rgba(56,189,248,.13));
    border-color:rgba(153,246,228,.50)}
  /* controles de vidro */
  body:not(.sem-vidro) button.acao{
    background:linear-gradient(165deg,#7ef0da,var(--teal) 58%,#14b8a6);
    border-color:rgba(255,255,255,.50);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.70),
      inset 0 -10px 16px rgba(4,36,31,.22),0 10px 26px rgba(20,184,166,.38)}
  body:not(.sem-vidro) button.secundario{
    background:linear-gradient(180deg,rgba(255,255,255,.15),rgba(255,255,255,.05));
    -webkit-backdrop-filter:blur(14px) saturate(170%);
    backdrop-filter:blur(14px) saturate(170%);
    border-color:rgba(255,255,255,.22);color:var(--texto);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.35),0 8px 20px rgba(0,0,0,.24)}
  body:not(.sem-vidro) button.secundario:hover:not(:disabled){
    background:linear-gradient(180deg,rgba(255,255,255,.22),rgba(255,255,255,.08))}
  body:not(.sem-vidro) button.perigo{
    -webkit-backdrop-filter:blur(14px) saturate(160%);
    backdrop-filter:blur(14px) saturate(160%);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.25)}
  body:not(.sem-vidro) input[type=number],body:not(.sem-vidro) input[type=text],
  body:not(.sem-vidro) input[type=search],body:not(.sem-vidro) select{
    background:linear-gradient(180deg,rgba(255,255,255,.11),rgba(255,255,255,.045));
    -webkit-backdrop-filter:blur(12px) saturate(160%);
    backdrop-filter:blur(12px) saturate(160%);
    border-color:rgba(255,255,255,.20);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.22),inset 0 2px 8px rgba(0,0,0,.18)}
  body:not(.sem-vidro) .barra{background:rgba(4,12,22,.55);
    box-shadow:inset 0 1px 3px rgba(0,0,0,.45),inset 0 -1px 0 rgba(255,255,255,.10)}
  body:not(.sem-vidro) input[type=range]{
    background:linear-gradient(90deg,rgba(13,148,136,.85),rgba(45,212,191,.85));
    box-shadow:inset 0 1px 3px rgba(0,0,0,.40),inset 0 -1px 0 rgba(255,255,255,.16)}
  body:not(.sem-vidro) input[type=range]::-webkit-slider-thumb{
    background:linear-gradient(180deg,#ffffff,#ccfbf1);
    box-shadow:inset 0 1px 0 rgba(255,255,255,.9),0 4px 14px rgba(0,0,0,.40)}
  body:not(.sem-vidro) main::-webkit-scrollbar-thumb,
  body:not(.sem-vidro) nav::-webkit-scrollbar-thumb{
    background:rgba(153,246,228,.28);border-color:transparent}
  body:not(.sem-vidro) h1{text-shadow:0 2px 22px rgba(45,212,191,.22)}
</style>
</head>
<body>
<nav>
  <div class="marca-linha">
    <div class="marca-icone"><svg viewBox="0 0 24 24" fill="none" stroke-width="1.9" stroke-linecap="round"><path d="M4 17c3-1 4-8 8-8s5 7 8 8"/><path d="M4 20h16"/></svg></div>
    <div class="marca-texto">
      <div class="marca">Lastro <span>Rust</span></div>
      <div class="sub">Edição Leandro · __VERSAO__</div>
    </div>
  </div>
  <button data-pagina="inicio" class="ativo" title="Início" aria-label="Início"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 11.5 12 4l8 7.5"/><path d="M6.5 10v9h11v-9"/></svg><span>Início</span></button>
  <button data-pagina="temperaturas" title="Temperaturas" aria-label="Temperaturas"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M10 4a2 2 0 0 1 4 0v9.3a4.5 4.5 0 1 1-4 0Z"/><path d="M12 9v7"/></svg><span>Temperaturas</span></button>
  <button data-pagina="sensores" title="Sensores" aria-label="Sensores"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 14a8 8 0 1 1 16 0"/><path d="M12 14l4-4"/><circle cx="12" cy="14" r="1.4"/></svg><span>Sensores</span></button>
  <button data-pagina="fans" title="Fans" aria-label="Fans"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="2"/><path d="M12 10c-1-3 .5-6 3.5-6C17 7 15 10 12 10ZM14 12c3-1 6 .5 6 3.5C17 17 14 15 14 12ZM12 14c1 3-.5 6-3.5 6C7 17 9 14 12 14ZM10 12c-3 1-6-.5-6-3.5C7 7 10 9 10 12Z"/></svg><span>Fans</span></button>
  <button data-pagina="tuning" title="Tuning GPU" aria-label="Tuning GPU"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 17c4-9 8-11 16-11"/><path d="M4 21h16"/><circle cx="9" cy="13.5" r="1.6"/><circle cx="15" cy="8.5" r="1.6"/></svg><span>Tuning GPU</span></button>
  <button data-pagina="tuning-cpu" title="Tuning CPU" aria-label="Tuning CPU"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/><path d="M9.5 15.5 12 9l2.5 6.5"/></svg><span>Tuning CPU</span></button>
  <button data-pagina="overlay" title="Overlay" aria-label="Overlay"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="5" width="18" height="13" rx="2"/><path d="M7 15l3-4 2.5 2.5L15 10l2 3"/></svg><span>Overlay</span></button>
  <button data-pagina="pecas" title="Peças" aria-label="Peças"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2"/><rect x="10" y="10" width="4" height="4"/><path d="M9 6V3M15 6V3M9 21v-3M15 21v-3M6 9H3M6 15H3M21 9h-3M21 15h-3"/></svg><span>Peças</span></button>
  <button data-pagina="energia" title="Energia" aria-label="Energia"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M13 2 4.5 13.5H11L9.5 22 19 10h-6.5Z"/></svg><span>Energia</span></button>
  <button data-pagina="internet" title="Internet" aria-label="Internet"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg><span>Internet</span></button>
  <button data-pagina="programas" title="Programas" aria-label="Programas"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><rect x="13" y="13" width="7" height="7" rx="1.5"/></svg><span>Programas</span></button>
  <button data-pagina="historico" title="Histórico" aria-label="Histórico"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5v14h16"/><path d="M7 15l4-5 3 3 5-6"/></svg><span>Histórico</span></button>
  <button data-pagina="config" title="Configurações" aria-label="Configurações"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3"/><path d="M12 2.8v3M12 18.2v3M2.8 12h3M18.2 12h3M5.5 5.5l2.1 2.1M16.4 16.4l2.1 2.1M18.5 5.5l-2.1 2.1M7.6 16.4l-2.1 2.1"/></svg><span>Configurações</span></button>
  <button data-pagina="sobre" title="Sobre" aria-label="Sobre"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/></svg><span>Sobre<span id="menu-atualizacao" style="display:none;color:var(--teal)"> ●</span></span></button>
  <div class="rodape">
    <div><span class="ponto" id="nav-sensores-ponto"></span><span class="rodape-texto">Sensores: <b id="nav-sensores-estado">desligados</b></span></div>
    <div><span class="ponto" id="nav-atualizacao-ponto"></span><span class="rodape-texto">Atualização: <b id="nav-atualizacao-estado">—</b></span></div>
    <div class="rodape-texto" style="margin-top:7px">Modo normal sem admin.<br>Sensores, fans e overlay:<br>só no clique + UAC.</div>
  </div>
</nav>
<main>
  <div id="banner" role="alert"></div>
  <div id="banner-atualizacao">
    <div class="texto" id="banner-atualizacao-texto"></div>
    <button class="acao" id="btn-atualizar-agora">Reiniciar para atualizar</button>
    <button class="acao secundario" id="btn-atualizar-depois">Depois</button>
  </div>
  <div id="aviso" role="status" aria-live="polite"></div>

  <!-- INÍCIO -->
  <section class="pagina ativa" id="pg-inicio">
    <h1>Início</h1>
    <p class="frase" id="frase">Medindo o PC…</p>
    <div class="estado-faixa">
      <div class="estado-pill"><span class="ponto" id="inicio-sensores-ponto"></span>Sensores completos <b id="inicio-sensores">desligados</b></div>
      <div class="estado-pill"><span class="ponto" id="inicio-overlay-ponto"></span>Overlay <b id="inicio-overlay">desligado</b></div>
      <div class="estado-pill"><span class="ponto" id="inicio-fans-ponto"></span>Fans <b id="inicio-fans">sem controle ativo</b></div>
    </div>
    <div class="grade">
      <div class="cartao"><div class="rotulo">Processador</div>
        <div class="valor" id="c-cpu">—</div><div class="detalhe" id="c-cpu-d"></div>
        <div class="barra"><div id="c-cpu-barra"></div></div>
        <canvas id="g-cpu"></canvas></div>
      <div class="cartao"><div class="rotulo">Memória RAM</div>
        <div class="valor" id="c-ram">—</div><div class="detalhe" id="c-ram-d"></div>
        <div class="barra"><div id="c-ram-barra"></div></div>
        <canvas id="g-ram"></canvas></div>
      <div class="cartao"><div class="rotulo">Placa de vídeo</div>
        <div class="valor" id="c-gpu">—</div><div class="detalhe" id="c-gpu-d"></div>
        <div class="barra"><div id="c-gpu-barra"></div></div>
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
    <h1>Estado dos sensores</h1>
    <p class="descricao">Tabela densa estilo HWiNFO: cada sensor com
      <b>Atual, Mínimo, Máximo e Média</b> da sessão (desde a ativação ou do
      último zerar). Leitura universal de hardware — funciona em qualquer PC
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
    <div class="sensores-barra">
      <input type="search" id="s-busca" placeholder="Filtrar sensor ou peça… (ex.: temperatura, fan, voltagem)">
      <button class="acao secundario icone" id="s-zerar" title="Zerar Mínimo, Máximo e Média de todos os sensores">
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 2.5M9 2.5h6"/></svg>
        Zerar estatísticas</button>
      <button class="acao secundario" id="s-expandir">Expandir tudo</button>
      <button class="acao secundario" id="s-recolher">Recolher tudo</button>
      <span class="conta" id="s-conta"></span>
    </div>
    <div id="s-arvore"></div>
    <p class="nota">Valor atual em <span style="color:#fda4af"><b>vermelho</b></span>
      acabou de virar o novo máximo da sessão; em
      <span style="color:#7dd3fc"><b>azul</b></span>, o novo mínimo. Clica no nome
      da peça para recolher/expandir. Sensor sem leitura numérica mostra
      “sem leitura” e “—” nas estatísticas — nunca número inventado.</p>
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
    <h2>Fan do notebook (estilo NotebookFanControl)</h2>
    <div class="cartao">
      <div class="rotulo">Modelo detectado</div>
      <div class="valor" style="font-size:20px" id="nb-modelo">lendo…</div>
      <div class="detalhe" id="nb-veredito" style="font-size:13.5px;white-space:pre-line">…</div>
      <div class="detalhe" style="font-size:13px;margin-top:8px">
        Curva temperatura × percentual (editável e salvável) e percentual
        manual ficam guardados neste PC. <b>Nada é escrito no controlador
        do notebook</b> sem config verificada para o modelo exato — escrever
        registrador no chute pode travar o fan. Failsafe desenhado: CPU a
        95&nbsp;°C força 100%; sem leitura de temperatura, volta ao automático.</div>
      <div id="nb-curva" style="margin-top:10px"></div>
      <label class="interruptor">Percentual manual
        <input type="range" id="nb-manual" min="20" max="100" step="1" value="60">
        <b id="nb-manual-valor">60%</b></label>
      <label class="interruptor">Modo
        <select id="nb-modo">
          <option value="leitura">Somente leitura (observar)</option>
          <option value="curva">Curva por temperatura</option>
          <option value="manual">Manual</option>
        </select></label>
      <div class="linha-botoes">
        <button class="acao" id="nb-salvar">Salvar perfil</button>
        <button class="acao secundario" id="nb-descoberta">Gerar relatório de descoberta (somente leitura)</button>
      </div>
      <div class="detalhe" style="font-size:13px">O relatório vai para a pasta
        Downloads com modelo/placa/BIOS detectados, sem escrever nada no
        hardware — é o que permite mapear o modelo com segurança.</div>
    </div>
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

  <!-- TUNING GPU -->
  <section class="pagina" id="pg-tuning">
    <h1>Tuning GPU</h1>
    <p class="descricao">Funções estilo MSI Afterburner, recriadas do nosso jeito:
      curva de tensão×frequência, offsets, power/temp limit, fan da GPU e perfis —
      só pelas APIs do driver oficial NVIDIA, sem BIOS e sem driver modificado.</p>
    <div class="cartao">
      <div class="rotulo">Placa</div>
      <div class="valor" style="font-size:20px" id="tu-gpu">lendo…</div>
      <div class="detalhe" id="tu-estado" style="font-size:13.5px;white-space:pre-line">…</div>
      <div class="linha-botoes">
        <button class="acao" id="tu-aplicar">Aplicar</button>
        <button class="acao secundario" id="tu-reset">Reset — padrão da placa</button>
        <button class="acao secundario" id="tu-reler">Reler da placa</button>
      </div>
      <div id="tu-resultado" class="detalhe" style="font-size:13.5px;white-space:pre-line"></div>
    </div>

    <h2>Monitoramento</h2>
    <div class="grade">
      <div class="cartao"><div class="rotulo">Clock núcleo</div>
        <div class="valor" id="tu-m-clock">—</div><div class="detalhe" id="tu-m-clock-d"></div>
        <canvas id="tu-g-clock"></canvas></div>
      <div class="cartao"><div class="rotulo">Tensão</div>
        <div class="valor" id="tu-m-tensao">—</div><div class="detalhe">ponto de operação ao vivo</div>
        <canvas id="tu-g-tensao"></canvas></div>
      <div class="cartao"><div class="rotulo">Temperatura</div>
        <div class="valor" id="tu-m-temp">—</div><div class="detalhe" id="tu-m-temp-d"></div>
        <canvas id="tu-g-temp"></canvas></div>
      <div class="cartao"><div class="rotulo">Uso / potência</div>
        <div class="valor" id="tu-m-uso">—</div><div class="detalhe" id="tu-m-uso-d"></div>
        <canvas id="tu-g-watts"></canvas></div>
      <div class="cartao"><div class="rotulo">Fan GPU</div>
        <div class="valor" id="tu-m-fan">—</div><div class="detalhe" id="tu-m-fan-d"></div>
        <canvas id="tu-g-fan"></canvas></div>
      <div class="cartao"><div class="rotulo">VRAM</div>
        <div class="valor" id="tu-m-vram">—</div><div class="detalhe" id="tu-m-vram-d"></div>
        <canvas id="tu-g-vram"></canvas></div>
    </div>

    <h2>Sliders</h2>
    <div class="cartao" id="tu-sliders"></div>
    <p class="nota">Cada slider só habilita se o driver expuser leitura <b>e</b> escrita
      na tua placa, e a faixa vem da própria placa — nada inventado. O offset do
      núcleo é um deslocamento uniforme sobre a curva VF (o mesmo efeito do
      “core clock” do Afterburner), somado aos pontos editados ao aplicar.
      Memória, power limit e temp limit vão pela NVML oficial: a NVIDIA pede
      administrador para escrita NVML, então sem elevação o driver pode recusar —
      se recusar, o erro aparece aqui com o código, sem fingir sucesso.
      <b>Voltage offset</b> fica fora: a API não expõe um offset de tensão de
      verdade nesta geração — undervolt é pela curva VF abaixo.</p>

    <h2>Curva de tensão × frequência</h2>
    <div class="cartao">
      <canvas id="tu-curva" class="tu-editor" tabindex="0"
        aria-label="Editor da curva tensão frequência. Arraste os pontos ou use as setas do teclado."></canvas>
      <div class="detalhe" id="tu-curva-info" style="font-size:13.5px">Lendo a curva da placa…</div>
      <div class="linha-botoes">
        <button class="acao" id="tu-curva-editor">Editor da curva (janela grande)</button>
        <button class="acao secundario" id="tu-curva-travar">Travar ponto selecionado (lock)</button>
        <button class="acao secundario" id="tu-clock-travar">Travar clock no ponto (NVML)</button>
        <button class="acao secundario" id="tu-clock-destravar">Destravar clock</button>
        <button class="acao secundario" id="tu-curva-desfazer">Desfazer edição</button>
        <button class="acao secundario" id="tu-curva-limpar">Limpar edição</button>
      </div>
      <div class="detalhe" id="tu-clock-estado" style="font-size:13.5px"></div>
      <p class="nota">Arraste um ponto para cima/baixo (ou selecione e use ↑/↓,
        passo de 15 MHz; ←/→ troca de ponto). A linha fantasma é a curva como
        está na placa agora; o ponto pulsante é onde a GPU está operando ao vivo.
        <b>Travar</b> achata a curva a partir do ponto: os de tensão maior ficam
        na mesma frequência, então a placa não sobe de tensão atrás de clock —
        é o undervolt clássico (ex.: 2700 MHz travado em 900 mV). A curva é
        monotônica: ponto de tensão maior nunca fica abaixo do anterior.
        Aplicar escreve os offsets e <b>lê de volta</b> o que o driver aceitou.
        <b>Travar clock no ponto (NVML)</b> é o lock real estilo Ctrl+L:
        fixa min=max na frequência do ponto selecionado pelo helper elevado
        (UAC uma vez) e <b>destrava no Reset e ao fechar</b> (salvo “manter ao
        fechar”); GeForce pode recusar — o erro aparece aqui, sem fingir.</p>
    </div>

    <div class="tu-modal" id="tu-modal-curva" role="dialog" aria-modal="true"
      aria-label="Editor da curva tensão frequência em janela grande">
      <div class="tu-modal-caixa">
        <div class="tu-modal-topo">
          <h2>Editor da Curva Tensão/Frequência</h2>
          <div class="detalhe" id="tu-curva-info-grande" style="font-size:13.5px"></div>
          <button class="acao secundario" id="tu-modal-fechar">Fechar (Esc)</button>
        </div>
        <canvas id="tu-curva-grande" class="tu-curva-grande" tabindex="0"
          aria-label="Editor grande da curva tensão frequência. Arraste os pontos ou use as setas do teclado."></canvas>
        <div class="linha-botoes">
          <button class="acao" id="tu-modal-aplicar">Aplicar</button>
          <button class="acao secundario" id="tu-modal-travar">Travar ponto selecionado (lock)</button>
          <button class="acao secundario" id="tu-modal-desfazer">Desfazer edição</button>
          <button class="acao secundario" id="tu-modal-limpar">Limpar edição</button>
        </div>
        <p class="nota" style="margin:8px 0 0">Eixo de baixo: tensão (mV) ·
          eixo da esquerda: frequência (MHz). Linha fantasma: curva como está
          na placa; anel rosa: ponto de operação ao vivo. Arraste os pontos
          (↑/↓ ajusta 15 MHz, ←/→ troca de ponto); fechar não perde as
          edições — Aplicar escreve pelo mesmo fluxo, com leitura de volta.</p>
      </div>
    </div>
    <div class="tu-dica" id="tu-curva-dica"></div>

    <h2>Curva de fan da GPU</h2>
    <div class="cartao">
      <canvas id="tu-fancurva" class="tu-editor" tabindex="0"
        aria-label="Editor da curva de fan por temperatura. Arraste os pontos."></canvas>
      <div class="detalhe" id="tu-fancurva-info" style="font-size:13.5px"></div>
      <label class="interruptor"><input type="checkbox" id="tu-fancurva-ativa">
        Usar curva de fan (desligado: vale o slider Fan GPU / automático)</label>
      <label class="interruptor"><input type="checkbox" id="tu-fan-abaixo-piso">
        Permitir fan abaixo do piso de 20% (marca explícita
        <b>fan_abaixo_do_piso</b>, salva no perfil; sem ela o piso de 20%
        vale no slider manual e na curva, mesmo que a placa aceite menos)</label>
      <p class="nota">Arraste os pontos temperatura × %. Com a curva ativa, o
        programa ajusta o fan a cada segundo pela temperatura da GPU, com
        <b>failsafe: 95 °C ou mais → 100%</b>, e devolve ao automático ao fechar
        (salvo a opção “manter ao fechar” abaixo). Se o driver não expuser
        escrita de fan nesta placa, a página mostra RPM/% lidos e declara o limite.</p>
    </div>

    <h2>Perfis</h2>
    <div class="cartao">
      <div id="tu-perfis"></div>
      <label class="campo" for="tu-aplicar-abrir">Aplicar ao abrir o programa</label>
      <select id="tu-aplicar-abrir">
        <option value="">Nenhum (padrão — tuning só no clique)</option>
        <option value="0">Perfil 1</option><option value="1">Perfil 2</option>
        <option value="2">Perfil 3</option><option value="3">Perfil 4</option>
        <option value="4">Perfil 5</option>
      </select>
      <label class="interruptor"><input type="checkbox" id="tu-manter-fechar">
        Manter o tuning ao fechar o programa (padrão: desligado — fechar
        restaura o padrão da placa)</label>
    </div>

    <p class="nota"><b>Proteções, sem letra miúda:</b> antes do primeiro Aplicar
      aparece um aviso de risco; faixa sempre da placa; leitura de volta de cada
      valor (pedido × aceito); erro do driver visível; fechar restaura o padrão
      por padrão; perfil nunca aplicado sozinho sem a opção acima. Curva agressiva
      pode travar o driver/jogo — teste em jogo e, se cair, <b>Reset</b> volta ao
      padrão. As funções da curva/fan da NVAPI não são documentadas pela NVIDIA
      (IDs/layouts publicados pela comunidade open source — LACT e
      LibreHardwareMonitor — e verificados por eles em Blackwell); um driver
      futuro pode mudar isso, e aí a página mostra a recusa em vez de fingir.
      Notebook sem GPU NVIDIA mostra esta página honesta, sem controle inventado.</p>
  </section>

  <!-- OVERLAY -->
  <!-- TUNING CPU -->
  <section class="pagina" id="pg-tuning-cpu">
    <h1>Tuning CPU</h1>
    <p class="descricao">Funções estilo ThrottleStop (Intel) e Ryzen Master
      (AMD), recriadas do nosso jeito: undervolt FIVR e PL1/PL2 em
      <b>Intel</b>; Curve Optimizer e boost override em <b>AMD</b> —
      pelos módulos oficiais assinados do PawnIO, só no teu clique, com
      leitura de volta e restauração ao fechar.</p>
    <div class="cartao">
      <div class="rotulo">Processador</div>
      <div class="valor" style="font-size:20px" id="tc-nome">lendo…</div>
      <div class="detalhe" id="tc-estado" style="font-size:13.5px;white-space:pre-line">…</div>
      <div class="linha-botoes">
        <button class="acao" id="tc-ativar">Ativar sensores completos</button>
        <button class="acao secundario" id="tc-ler">Reler da CPU</button>
      </div>
    </div>
    <div class="cartao" id="tc-controles" style="margin-top:14px">
      <div class="rotulo">Undervolt FIVR (offset de tensão)</div>
      <div class="fan-linha"><span style="min-width:110px">CPU Core</span>
        <input type="range" id="tc-core" min="-150" max="0" step="5" value="0">
        <b id="tc-core-valor">0 mV</b></div>
      <div class="fan-linha"><span style="min-width:110px">CPU Cache</span>
        <input type="range" id="tc-cache" min="-150" max="0" step="5" value="0">
        <b id="tc-cache-valor">0 mV</b></div>
      <div class="fan-linha"><span style="min-width:110px">iGPU</span>
        <input type="range" id="tc-igpu" min="-150" max="0" step="5" value="0">
        <b id="tc-igpu-valor">0 mV</b></div>
      <div class="rotulo" style="margin-top:18px">Limites de potência do pacote</div>
      <div class="fan-linha"><span style="min-width:110px">PL1 (sustentado)</span>
        <input type="range" id="tc-pl1" min="5" max="65" step="1" value="15">
        <b id="tc-pl1-valor">15 W</b></div>
      <div class="fan-linha"><span style="min-width:110px">PL2 (turbo curto)</span>
        <input type="range" id="tc-pl2" min="5" max="95" step="1" value="25">
        <b id="tc-pl2-valor">25 W</b></div>
      <div class="linha-botoes">
        <button class="acao" id="tc-aplicar">Aplicar</button>
        <button class="acao secundario" id="tc-reset">Reset — valores originais</button>
      </div>
      <div class="fan-aviso" style="display:block">⚠ Undervolt demais pode
        travar ou reiniciar o PC — sem dano permanente: reiniciou, voltou ao
        padrão. Comece com <b>-50 mV</b> em Core e Cache iguais, use o PC,
        e desça de 10 em 10. Notebook quente ganha temperatura e silêncio;
        se a BIOS travou o undervolt (proteção Plundervolt), a leitura de
        volta mostra e nada é fingido.</div>
    </div>
    <div class="cartao" id="tc-amd" style="margin-top:14px;display:none">
      <div class="rotulo">Curve Optimizer (AMD)</div>
      <label class="campo"><input type="checkbox" id="tc-co-todos-modo" checked>
        Um valor para todos os núcleos</label>
      <div class="fan-linha"><span style="min-width:110px">Todos</span>
        <input type="range" id="tc-co-todos" min="-30" max="0" step="1" value="0">
        <b id="tc-co-todos-valor">0</b></div>
      <div id="tc-co-nucleos"></div>
      <div class="rotulo" style="margin-top:18px">Boost override</div>
      <div class="fan-linha"><span style="min-width:110px">Fmax ±</span>
        <input type="range" id="tc-boost" min="-200" max="200" step="25" value="0">
        <b id="tc-boost-valor">0 MHz</b></div>
      <div class="linha-botoes">
        <button class="acao" id="tc-amd-aplicar">Aplicar</button>
        <button class="acao secundario" id="tc-amd-reset">Reset — valores originais</button>
      </div>
      <div class="fan-aviso" style="display:block">⚠ Curve Optimizer negativo
        demais pode travar ou reiniciar o PC — sem dano permanente: reiniciou,
        voltou ao padrão da BIOS. Comece com <b>-10 ou -20</b> em todos, use o
        PC, e desça aos poucos. Slots de núcleo desligado de fábrica podem
        ler 0 e ignorar escrita.</div>
    </div>
    <p class="nota"><b>Proteções:</b> só offset negativo até -150 mV, PL1/PL2
      presos a faixas conservadoras e ao máximo que a própria CPU declara;
      confirmação antes de aplicar; <b>fechar o programa, desativar os
      sensores ou Reset restaura os valores originais</b> de antes da
      primeira aplicação; nada é reaplicado sozinho ao abrir. Se o
      componente for morto à força, o último valor pode ficar até
      reiniciar o PC.</p>
    <p class="nota"><b>Limites honestos:</b> Speed Shift EPP, BD PROCHOT e
      desligar o turbo não estão na lista permitida do módulo oficial do
      PawnIO, então ficam fora em vez de fingidos. Em <b>AMD</b>, limites
      PPT/TDC/EDC e PBO scalar ficam na BIOS (sem leitura confiável do
      valor atual/escala para restaurar) — a página lê PPT/TDC/EDC atuais
      e limites fundidos, e escreve só Curve Optimizer e boost.</p>
  </section>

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
    <p class="nota"><b>API gráfica do jogo:</b> detectada pelos módulos carregados
      do processo alvo (d3d11/d3d12/vulkan-1/opengl32), sem injetar nada. Várias
      APIs carregadas aparecem juntas, com a principal primeiro; d3d11 fora do
      sistema + Vulkan é marcado como provável DXVK. Jogo protegido, com
      anti-cheat ou elevado pode negar a leitura — aí aparece “API sem leitura”,
      nunca um chute.</p>
    <p class="nota">Sem os sensores completos ativos, o overlay mostra o que o modo
      normal já lê (GPU pela NVML, uso de CPU/RAM) e nomeia o que falta — temperatura
      e clock da CPU pedem os sensores completos. Número ausente aparece como
      “sem leitura”, nunca zero inventado.</p>

    <h2>Aparência e comportamento</h2>
    <label class="campo">Modelo do overlay</label>
    <div class="modelos-overlay" id="o-modelos">
      <button type="button" class="modelo-overlay" data-modelo="completo"
        aria-pressed="true">
        <div class="modelo-nome">Completo</div>
        <div class="modelo-desc">O de sempre: jogo, API, FPS grande,
          frametime + lows, CPU/GPU/RAM/VRAM/clocks e gráfico.</div>
        <div class="modelo-previa"><b>lichii.exe</b>
<span class="fps">60 FPS</span>
<span class="rot">Frametime</span> 16,67 ms
<span class="rot">CPU</span> 6% · 46 °C
<span class="rot">GPU</span> 18% · 43 °C</div>
      </button>
      <button type="button" class="modelo-overlay" data-modelo="compacto"
        aria-pressed="false">
        <div class="modelo-nome">Compacto</div>
        <div class="modelo-desc">Bloco menor: FPS, frametime e
          CPU/GPU uso+temp em linhas curtas, sem gráfico.</div>
        <div class="modelo-previa"><b>lichii.exe</b>
<span class="fps">60 FPS</span>
<span class="rot">CPU</span> 6% · 46 °C
<span class="rot">GPU</span> 18% · 43 °C</div>
      </button>
      <button type="button" class="modelo-overlay" data-modelo="minimo"
        aria-pressed="false">
        <div class="modelo-nome">Mínimo</div>
        <div class="modelo-desc">Só o FPS, com a API gráfica pequena
          embaixo. O mais discreto no canto.</div>
        <div class="modelo-previa"><span class="fps">60 FPS</span>
<span class="rot">Vulkan</span></div>
      </button>
      <button type="button" class="modelo-overlay" data-modelo="barra"
        aria-pressed="false">
        <div class="modelo-nome">Barra horizontal</div>
        <div class="modelo-desc">Faixa fina em uma linha no canto
          escolhido: FPS · frametime · CPU · GPU · RAM.</div>
        <div class="modelo-previa"><span class="fps">60 FPS</span> · 16,67 ms ·
CPU 6% 46°C · GPU 18%</div>
      </button>
    </div>
    <p class="nota">Trocar de modelo aplica na hora, sem reiniciar o
      overlay nem pedir UAC de novo. As métricas ligadas/desligadas
      abaixo valem dentro de cada modelo no que ele mostra — gráfico,
      VRAM e clocks só existem no Completo, por exemplo.</p>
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
      <label><input type="checkbox" id="o-m-api"> API gráfica do jogo</label>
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
    <div class="pecas-layout">
      <div class="pecas-arvore" id="pecas-arvore"></div>
      <div class="pecas-detalhe" id="pecas-detalhe"></div>
    </div>
    <p class="nota">Só aparece o que o Windows e os sensores realmente entregam
      neste PC — monitor, áudio e bateria sem leitura detectada ficam fora da
      árvore em vez de virar enfeite. Temperatura, fans e voltagens ao vivo
      estão na página <b>Sensores</b>.</p>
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
    <div class="tabela-scroll"><table><thead><tr><th>Interface</th><th class="num">Baixando</th><th class="num">Enviando</th>
      <th class="num">Sessão ↓</th><th class="num">Sessão ↑</th><th class="num">Link</th></tr></thead>
      <tbody id="i-interfaces"></tbody></table></div>
  </section>

  <!-- PROGRAMAS -->
  <section class="pagina" id="pg-programas">
    <h1>Programas</h1>
    <p class="descricao">Quem está usando o PC agora e o que está instalado.
      Encerrar processo fica fora desta versão — aqui é só olhar.</p>
    <div class="duas">
      <div><h2>Mais CPU agora</h2>
        <div class="tabela-scroll"><table><thead><tr><th>Programa</th><th class="num">PID</th><th class="num">CPU</th></tr></thead>
        <tbody id="p-cpu"></tbody></table></div></div>
      <div><h2>Mais RAM agora</h2>
        <div class="tabela-scroll"><table><thead><tr><th>Programa</th><th class="num">PID</th><th class="num">RAM</th></tr></thead>
        <tbody id="p-ram"></tbody></table></div></div>
    </div>
    <h2>Instalados <span class="nota" id="p-instalados-conta"></span></h2>
    <input type="search" id="p-busca" placeholder="Buscar programa instalado…">
    <div class="tabela-scroll"><table><thead><tr><th>Nome</th><th>Versão</th><th>Editora</th>
      <th class="num">Tamanho</th><th>Instalado em</th></tr></thead>
      <tbody id="p-instalados"></tbody></table></div>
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
    <h2>Aparência</h2>
    <p class="nota"><b>Liquid Glass</b>: fundo acrílico do Windows 11 atrás da
      janela, painéis de vidro fosco com brilho na borda e auroras coloridas
      atrás do vidro. Se pesar na tua tela (TV 4K, PC mais fraco), desliga aqui
      e volta na hora ao visual opaco anterior — nada de função muda.</p>
    <label class="interruptor"><input type="checkbox" id="cfg-vidro-liquid">
      Liquid Glass (vidro acrílico estilo Apple)</label>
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
      <li><b>Fan do notebook estilo NotebookFanControl</b> (0.9.0): detecção
        de modelo, curva temperatura×percentual e percentual manual salváveis,
        modo somente leitura e relatório de descoberta. Pesquisa de
        2026-12-28: não há config conhecida para Dell Inspiron 3583 no
        NBFC/NBFC-Linux, então <b>nenhum registrador é escrito no chute</b>;</li>
      <li><b>Liquid Glass</b> (0.8.0): fundo acrílico do Windows 11 e painéis de
        vidro fosco com auroras atrás; desligável em Configurações → Aparência,
        voltando ao visual opaco anterior. Windows sem acrílico mantém o vidro
        desenhado na página, sem quebrar;</li>
      <li>CPU, RAM, discos, rede e processos ao vivo, só com leitura;</li>
      <li>GPU NVIDIA pela NVML do próprio driver (temperatura, uso, potência, VRAM, clocks, fan);</li>
      <li>histórico local de 7 dias com gráficos e exportação CSV;</li>
      <li>energia e custo só da GPU, com preço do kWh configurável;</li>
      <li>alertas de CPU/GPU quente e disco quase cheio na própria janela;</li>
      <li><b>sensores completos universais</b> (opcional): tabela densa estilo
        HWiNFO de qualquer PC — CPU, placa-mãe, GPU, memória, discos e
        controladores, cada sensor com Atual/Mínimo/Máximo/Média da sessão,
        busca, grupos recolhíveis e botão para zerar as estatísticas;
        página Peças em árvore + Característica/Descrição;</li>
      <li><b>controle de fans</b> (opcional, página Fans): percentual manual ou
        automático só nos controles que o motor expõe, com piso de 20% (abaixo
        só com marca explícita), failsafe térmico 95/90&nbsp;°C e restauração
        ao automático ao fechar/desativar. Curva por temperatura fica fora;</li>
      <li><b>atualização automática</b>: verifica as releases do GitHub ao
        abrir e a cada 6 horas (desligável em Configurações), baixa em segundo
        plano com SHA-256 conferido e só aplica no teu clique, com backup da
        versão anterior;</li>
      <li><b>tuning da GPU estilo Afterburner</b> (página Tuning GPU): curva de
        tensão×frequência arrastável com lock, offsets de núcleo/memória,
        power/temp limit, fan manual e curva de fan da GPU, perfis 1–5 e
        monitoramento — só APIs do driver oficial, faixa da placa, leitura de
        volta e restauração ao fechar por padrão;</li>
      <li><b>overlay tipo RivaTuner</b> (opcional): FPS, frametime com gráfico,
        1%/0,1% low, CPU/GPU/RAM/VRAM/clocks, API gráfica do jogo
        (DirectX 11/12, Vulkan, OpenGL pelos módulos do processo, sem
        injeção), atalhos globais e captura de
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
        conferidos. O módulo oficial <b>IntelMSR 0.2.12</b> (LGPL-2.1, assinado,
        hash conferido) e o <b>RyzenSMU 0.2.12</b> (idem) são o que a página Tuning CPU carrega nele, em Intel e AMD.
        <a href="#" id="sobre-pawnio">Site oficial</a>.</li>
      <li><b>PresentMon 2.6.1</b> (MIT) — ferramenta oficial da Intel que mede
        quadros via ETW, binário de console sem modificação, embutido com
        SHA-256 e assinatura conferidos antes de rodar.
        <a href="#" id="sobre-presentmon">Projeto oficial</a>.</li>
      <li>Licenças e hashes completos em <span class="mono">THIRD-PARTY-NOTICES.md</span>
        no código-fonte.</li>
    </ul>
    <h2>O que a __VERSAO__ NÃO faz</h2>
    <ul class="lista">
      <li><b>Controlar luzes</b> — fora desta versão. Curva de fan por
        temperatura existe para a <b>GPU</b> (página Tuning GPU); fans da
        placa-mãe continuam manual + automático + failsafe;</li>
      <li><b>Voltage offset</b> — a API não expõe offset de tensão de verdade
        nesta geração; undervolt é pela curva VF. Memória/power/temp limit vão
        pela NVML oficial, que a NVIDIA condiciona a administrador: sem
        elevação o driver pode recusar e a página mostra o erro;</li>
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
// Nonce de sessão gerado no Rust e injetado nesta página (0.9.1):
// todo comando IPC leva o nonce; sem ele o Rust ignora e registra.
const NONCE_IPC = "__NONCE_IPC__";
function enviar(obj){
  if(window.ipc) window.ipc.postMessage(JSON.stringify(Object.assign({}, obj, {nonce: NONCE_IPC})));
}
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
    if(botao.dataset.pagina==="tuning-cpu") enviar({cmd:"cpu-ler"});
    enviar({cmd:"tuning-pagina",ativa:botao.dataset.pagina==="tuning"});
    if(botao.dataset.pagina==="tuning"){ tuDesenharCurva(); tuDesenharFan(); tuMonitoramento(); }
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

function definirBarra(id, pct){
  const barra=$(id); if(!barra) return;
  const valor=(pct===null||pct===undefined||!isFinite(pct))?0:Math.max(0,Math.min(100,pct));
  barra.style.width=valor+"%";
  barra.className = valor>=92 ? "critico" : valor>=78 ? "quente" : "";
}
function definirPonto(id, classe){
  const ponto=$(id); if(ponto) ponto.className="ponto"+(classe?" "+classe:"");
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
  definirBarra("c-cpu-barra",L.cpu_pct);
  definirBarra("c-ram-barra",L.ram_pct);
  definirBarra("c-gpu-barra",G.uso_pct);
  const sensoresAtivos=SEN.estado==="ativo";
  const overlayInfo=SEN.overlay||{estado:"desligado"};
  const controles=(SEN.quadro&&SEN.quadro.controles)||[];
  const fansManuais=controles.filter(c=>c.modo==="manual"||c.failsafe).length;
  $("inicio-sensores").textContent=sensoresAtivos?"ativos":(SEN.estado||"desligados");
  definirPonto("inicio-sensores-ponto",sensoresAtivos?"on":SEN.estado==="erro"?"alerta":"");
  $("inicio-overlay").textContent=overlayInfo.estado==="ativo"?"ativo":(overlayInfo.estado||"desligado");
  definirPonto("inicio-overlay-ponto",overlayInfo.estado==="ativo"?"on":overlayInfo.estado==="erro"?"alerta":"");
  $("inicio-fans").textContent=!sensoresAtivos?"sem controle ativo":
    !controles.length?"nenhum controlável exposto":
    fansManuais?fansManuais+" em manual":controles.length+" no automático";
  definirPonto("inicio-fans-ponto",fansManuais?"alerta":controles.length?"on":"");
  $("nav-sensores-estado").textContent=sensoresAtivos?"ativos":(SEN.estado||"desligados");
  definirPonto("nav-sensores-ponto",sensoresAtivos?"on":SEN.estado==="erro"?"alerta":"");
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
      // Limites de aviso/crítico ("Warning/Critical Temperature")
      // não são temperatura atual: fora desta lista (aparecem
      // rotulados como limite na página Peças).
      if(sen.tipo==="Temperature" && sen.valor!==null &&
         !/warning|critical/i.test(String(sen.nome||"")))
        discosTemp.push(hw.nome+": "+num(sen.valor,0)+" °C");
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
  renderTuningCpu(SEN, L);
  renderNotebookFan(e.config.notebook_fan);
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

  renderPecas();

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
  // Liquid Glass (0.8.0): classe no body liga/desliga o vidro no
  // CSS; o backdrop acrílico do DWM acompanha pelo núcleo.
  document.body.classList.toggle("sem-vidro", e.config.vidro_liquid===false);
  if(document.activeElement!==$("cfg-vidro-liquid"))
    $("cfg-vidro-liquid").checked = e.config.vidro_liquid!==false;
  $("nav-atualizacao-estado").textContent=pronta?"versão "+ATU.versao_pronta+" pronta":
    ATU.estado==="verificando"?"verificando…":ATU.ultima_verificacao?"em dia":"—";
  definirPonto("nav-atualizacao-ponto",pronta?"alerta":"");
  $("cfg-pasta").textContent=e.pasta_dados;
  $("sobre-log").textContent=e.caminho_log;

  desenharTudo();
};

window.__estatico = function(s){
  ultimoEstatico=s;
  $("pecas-sistema").textContent = [s.sistema, s.computador].filter(Boolean).join(" · ") ||
      "Sistema sem leitura no registro.";
  renderPecas(true);
  renderNotebookFan(ultimoEstado&&ultimoEstado.config?ultimoEstado.config.notebook_fan:null);
};
let nbPreenchido=false;
function renderNotebookFan(CFG){
  const s=ultimoEstatico||{};
  const modelo=[s.sistema_fabricante,s.sistema_modelo].filter(Boolean).join(" ");
  $("nb-modelo").textContent=modelo||"sem leitura de modelo";
  const conhecidos=["inspiron 7348","inspiron 7375","vostro 3350","xps m1530"];
  const m=(s.sistema_modelo||"").toLowerCase();
  $("nb-veredito").textContent=!m
    ? "Modelo não detectado: somente leitura, nenhuma escrita."
    : conhecidos.some(c=>m.includes(c))
      ? "Existe config pública conhecida para este modelo na comunidade NBFC, mas a escrita ainda não está habilitada nesta versão (falta caminho de acesso verificado sem driver novo). Curva e perfil podem ser preparados e salvos."
      : "Sem config conhecida para este modelo no NotebookFanControl/NBFC-Linux (conferido em 2026-12-28: só Inspiron 7348/7375, Vostro 3350 e XPS M1530 têm config Dell). Por segurança: somente leitura e descoberta — nenhum registrador é escrito no chute.";
  if(CFG&&!nbPreenchido){
    nbPreenchido=true;
    $("nb-manual").value=CFG.percentual_manual||60;
    $("nb-manual-valor").textContent=Math.round(CFG.percentual_manual||60)+"%";
    $("nb-modo").value=CFG.modo||"leitura";
    $("nb-curva").innerHTML=(CFG.curva||[]).map((p,i)=>
      '<label class="interruptor">Ponto '+(i+1)+
      ' <input type="number" class="nb-temp" min="30" max="105" value="'+p.temp_c+'"> °C → '+
      '<input type="number" class="nb-pct" min="20" max="100" value="'+p.percentual+'"> %</label>'
    ).join("");
  }
}
$("nb-manual").addEventListener("input",e=>{$("nb-manual-valor").textContent=e.target.value+"%";});
$("nb-salvar").addEventListener("click",()=>{
  const temps=[...document.querySelectorAll(".nb-temp")];
  const pcts=[...document.querySelectorAll(".nb-pct")];
  enviar({cmd:"notebook-fan-salvar",notebook_fan:{
    curva:temps.map((t,i)=>({temp_c:Number(t.value),percentual:Number(pcts[i].value)})),
    percentual_manual:Number($("nb-manual").value),
    modo:$("nb-modo").value}});
});
$("nb-descoberta").addEventListener("click",()=>enviar({cmd:"notebook-fan-descoberta"}));

// ---- peças estilo HWiNFO: árvore à esquerda, Característica|Descrição ----
// Só entra categoria com dado real detectado; sem leitura, fora da árvore.
const PECAS_ICONES={
  computador:'<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M9 20h6M12 16v4"/>',
  processador:'<rect x="6" y="6" width="12" height="12" rx="2"/><rect x="10" y="10" width="4" height="4"/><path d="M9 6V3M15 6V3M9 21v-3M15 21v-3M6 9H3M6 15H3M21 9h-3M21 15h-3"/>',
  placa:'<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M7 9h4M7 13h7M16 15h2"/>',
  memoria:'<rect x="3" y="8" width="18" height="7" rx="1.5"/><path d="M7 15v3M11 15v3M15 15v3M19 15v3M7 8v7M12 8v7M17 8v7"/>',
  gpu:'<rect x="2.5" y="7" width="19" height="10" rx="2"/><circle cx="8" cy="12" r="2.6"/><path d="M15 10.5h4M15 13.5h4"/>',
  discos:'<ellipse cx="12" cy="6" rx="7" ry="3"/><path d="M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6"/><path d="M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3"/>',
  rede:'<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>'
};
let pecasSelecionada="computador";
let pecasAssinatura="";
function pecasCategorias(){
  const s=ultimoEstatico||{};
  const L=ultimoEstado?ultimoEstado.leitura:null;
  const G=L?L.gpu:null;
  const SEN=ultimoEstado?(ultimoEstado.sensores||{}):{};
  const cats=[];
  const linha=(caracteristica,descricao)=>descricao===null||descricao===undefined||descricao===""?null:[caracteristica,String(descricao)];
  const secao=titulo=>["§",titulo];
  // Computador
  cats.push({id:"computador",nome:"Computador",linhas:[
    secao("Computador atual"),
    linha("Nome do computador",s.computador),
    linha("Placa-mãe (marca/modelo)",s.placa_mae),
    secao("Sistema operacional"),
    linha("Sistema operacional",s.sistema),
    linha("BIOS",s.bios),
  ].filter(Boolean)});
  if(s.cpu_nome) cats.push({id:"processador",nome:"Processador",linhas:[
    secao("Processador"),
    linha("Nome",s.cpu_nome),
    linha("Núcleos físicos",s.cpu_nucleos),
    linha("Threads",s.cpu_threads),
    linha("Uso agora",L&&L.cpu_pct!==null?num(L.cpu_pct,1)+"%":null),
    linha("Temperatura do pacote",SEN.cpu_temp!==null&&SEN.cpu_temp!==undefined?num(SEN.cpu_temp,0)+" °C (sensores completos)":null),
    linha("Potência do pacote",SEN.cpu_watts!==null&&SEN.cpu_watts!==undefined?num(SEN.cpu_watts,1)+" W":null),
    linha("Clock",SEN.cpu_clock_mhz?num(SEN.cpu_clock_mhz,0)+" MHz":null),
  ].filter(Boolean)});
  if(s.placa_mae||s.bios) cats.push({id:"placa",nome:"Placa-mãe",linhas:[
    secao("Placa-mãe"),
    linha("Marca/modelo",s.placa_mae),
    linha("BIOS",s.bios),
    linha("Sensores da placa","temperaturas, fans e voltagens na página Sensores (com os sensores completos ativos)"),
  ].filter(Boolean)});
  if(s.ram_total||(L&&L.ram_total)) cats.push({id:"memoria",nome:"Memória",linhas:[
    secao("Memória física"),
    linha("Total instalada",bytes(s.ram_total||L.ram_total)),
    linha("Em uso agora",L&&L.ram_usada?bytes(L.ram_usada)+(L.ram_pct!==null?" ("+num(L.ram_pct,1)+"%)":""):null),
    linha("Livre agora",L&&L.ram_total&&L.ram_usada!==null?bytes(L.ram_total-L.ram_usada):null),
  ].filter(Boolean)});
  if(G&&(G.nome||G.motivo)) cats.push({id:"gpu",nome:"Adaptador gráfico",linhas:[
    secao("Adaptador gráfico"),
    linha("Nome",G.nome),
    linha("Leitura",G.motivo),
    linha("VRAM total",G.vram_total?bytes(G.vram_total):null),
    linha("VRAM em uso",G.vram_usada?bytes(G.vram_usada):null),
    linha("Temperatura",G.temp_c!==null?num(G.temp_c,0)+" °C":null),
    linha("Uso",G.uso_pct!==null?num(G.uso_pct,0)+"%":null),
    linha("Potência",G.watts!==null?num(G.watts,1)+" W"+(G.limite_watts?" de "+num(G.limite_watts,0)+" W de limite":""):null),
    linha("Clock gráfico",G.clock_grafico_mhz?num(G.clock_grafico_mhz,0)+" MHz":null),
    linha("Clock da memória",G.clock_memoria_mhz?num(G.clock_memoria_mhz,0)+" MHz":null),
    linha("Fan",G.fan_pct!==null?num(G.fan_pct,0)+"%":null),
    linha("Driver NVIDIA",G.driver),
  ].filter(Boolean)});
  if(L&&L.volumes&&L.volumes.length){
    const linhas=[secao("Volumes")];
    for(const v of L.volumes){
      const usado=v.total?(v.total-v.livre)/v.total*100:0;
      linhas.push(linha(v.letra+" "+(v.rotulo||""),
        v.tipo+" · "+v.sistema_arquivos+" · livre "+bytes(v.livre)+" de "+
        bytes(v.total)+" · usado "+num(usado,1)+"%"));
    }
    // Temperaturas de disco dos sensores completos, quando houver.
    // O nome do sensor (LibreHardwareMonitor) distingue a leitura
    // comum dos limites: "Warning Temperature" é o limite de aviso
    // e "Critical Temperature" o limite crítico do disco — nunca
    // rotular limite como temperatura comum.
    if(SEN.quadro) for(const hw of SEN.quadro.hardware)
      if(hw.tipo==="Storage") for(const sen of hw.sensores)
        if(sen.tipo==="Temperature"&&sen.valor!==null){
          const nomeSen=String(sen.nome||"");
          const rotulo=/warning/i.test(nomeSen)
            ? "Limite de aviso de temperatura — "+hw.nome
            : /critical/i.test(nomeSen)
              ? "Limite crítico de temperatura — "+hw.nome
              : nomeSen&&!/^temperature$/i.test(nomeSen)
                ? "Temperatura ("+nomeSen+") — "+hw.nome
                : "Temperatura — "+hw.nome;
          linhas.push(linha(rotulo,num(sen.valor,0)+" °C"));
        }
    cats.push({id:"discos",nome:"Unidades de disco",linhas:linhas.filter(Boolean)});
  }
  if(L&&L.rede&&L.rede.length){
    const linhas=[secao("Interfaces ativas")];
    for(const r of L.rede)
      linhas.push(linha(r.nome,(r.descricao?r.descricao+" · ":"")+
        "↓ "+taxa(r.down_bps)+" · ↑ "+taxa(r.up_bps)+
        (r.link_bps?" · link "+num(r.link_bps/1e6,0)+" Mbps":"")+
        " · sessão ↓ "+bytes(r.sessao_down)+" ↑ "+bytes(r.sessao_up)));
    cats.push({id:"rede",nome:"Rede",linhas:linhas.filter(Boolean)});
  }
  return cats;
}
function renderPecas(forcar){
  if(!$("pg-pecas").classList.contains("ativa")&&!forcar) return;
  const cats=pecasCategorias();
  if(!cats.some(c=>c.id===pecasSelecionada)) pecasSelecionada=cats.length?cats[0].id:"computador";
  const assinatura=cats.map(c=>c.id).join("|")+"#"+pecasSelecionada;
  const s=ultimoEstatico||{};
  if(forcar||assinatura!==pecasAssinatura){
    pecasAssinatura=assinatura;
    $("pecas-arvore").innerHTML=
      '<div class="raiz"><svg viewBox="0 0 24 24" aria-hidden="true">'+PECAS_ICONES.computador+"</svg>"+
      esc(s.computador||"Este computador")+"</div>"+
      cats.map(c=>'<button data-peca="'+c.id+'" class="'+(c.id===pecasSelecionada?"ativo":"")+
        '"><svg viewBox="0 0 24 24" aria-hidden="true">'+(PECAS_ICONES[c.id]||PECAS_ICONES.computador)+
        "</svg>"+esc(c.nome)+"</button>").join("");
    $("pecas-arvore").querySelectorAll("button[data-peca]").forEach(b=>{
      b.addEventListener("click",()=>{ pecasSelecionada=b.dataset.peca; renderPecas(true); });
    });
  }
  const cat=cats.find(c=>c.id===pecasSelecionada);
  if(!cat){ $("pecas-detalhe").innerHTML='<div class="estado-vazio"><b>Sem leitura ainda.</b><br>As peças aparecem aqui conforme o Windows responde.</div>'; return; }
  // Detalhe reconstrói só com a página aberta (valores ao vivo);
  // a árvore à esquerda só muda quando o conjunto muda.
  $("pecas-detalhe").innerHTML=
    '<div class="tabela-scroll"><table><thead><tr><th>Característica</th><th>Descrição</th></tr></thead><tbody>'+
    cat.linhas.map(([a,b])=>a==="§"
      ? '<tr class="secao"><td colspan="2">'+esc(b)+"</td></tr>"
      : "<tr><td>"+esc(a)+"</td><td>"+esc(b)+"</td></tr>").join("")+
    "</tbody></table></div>";
}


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
    '<tr><td colspan="5"><b>Nada encontrado.</b> Ajusta a busca ou atualiza a lista.</td></tr>';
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
    atualizacao_automatica:$("cfg-atualizacao-automatica").checked,
    vidro_liquid:$("cfg-vidro-liquid").checked});
});
$("cfg-atualizacao-automatica").addEventListener("change", ()=>{
  enviar({cmd:"salvar-config",
    preco_kwh:Number($("cfg-preco").value),
    alerta_gpu_c:Number($("cfg-gpu").value),
    alerta_cpu_c:Number($("cfg-cpu").value),
    alerta_disco_pct:Number($("cfg-disco").value),
    atualizacao_automatica:$("cfg-atualizacao-automatica").checked,
    vidro_liquid:$("cfg-vidro-liquid").checked});
});
$("cfg-vidro-liquid").addEventListener("change", ()=>{
  // Troca o vidro na hora na página; o núcleo troca o backdrop
  // acrílico do Windows ao salvar.
  document.body.classList.toggle("sem-vidro", !$("cfg-vidro-liquid").checked);
  enviar({cmd:"salvar-config",
    preco_kwh:Number($("cfg-preco").value),
    alerta_gpu_c:Number($("cfg-gpu").value),
    alerta_cpu_c:Number($("cfg-cpu").value),
    alerta_disco_pct:Number($("cfg-disco").value),
    atualizacao_automatica:$("cfg-atualizacao-automatica").checked,
    vidro_liquid:$("cfg-vidro-liquid").checked});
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
  // Confirmação nativa no Rust antes de apagar (0.9.1).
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
let ultimoEstadoSensores="";
// Tabela densa estilo HWiNFO (0.6.0): estrutura montada uma vez
// por conjunto de sensores; a atualização de 1 s mexe só nas
// células de valor. Expansão e busca sobrevivem ao tick.
let sensoresEstrutura="";       // assinatura do conjunto atual
let sensoresCelulas=new Map();  // chave -> {atual,min,max,media,linha,grupo,tipoLinha,busca}
let sensoresGrupos=new Map();   // chave hardware -> {linhaGrupo,linhas:[],tipos:[]}
let sensoresRecolhidos=new Set();
const CORES_TIPO={Temperature:"#fb7185",Fan:"#38bdf8",Voltage:"#fbbf24",
  Power:"#f472b6",Clock:"#a78bfa",Load:"#2dd4bf",Level:"#34d399",
  Current:"#fbbf24",Data:"#94a3b8",SmallData:"#94a3b8",Throughput:"#38bdf8"};
function casasSensor(tipo){
  return (tipo==="Fan"||tipo==="Clock")?0:tipo==="Voltage"?3:1;
}
function valorComUnidade(tipo,valor){
  if(valor===null||valor===undefined) return "—";
  return num(valor,casasSensor(tipo))+" "+(UNIDADES[tipo]||"");
}
function chaveSensor(hw,sen,ocorrencia){
  return hw.id+"|"+hw.nome+"|"+sen.tipo+"|"+sen.nome+"|"+ocorrencia;
}
function montarTabelaSensores(quadro){
  sensoresCelulas=new Map(); sensoresGrupos=new Map();
  let html='<div class="tabela-sensores"><table><thead><tr>'+
    "<th>Sensor</th><th class='num'>Atual</th><th class='num'>Mínimo</th>"+
    "<th class='num'>Máximo</th><th class='num'>Média</th></tr></thead><tbody>";
  for(const hw of quadro.hardware){
    const chaveHw=hw.id+"|"+hw.nome;
    const recolhido=sensoresRecolhidos.has(chaveHw);
    html+='<tr class="grupo-hardware'+(recolhido?" fechado":"")+'" data-grupo="'+esc(chaveHw)+'">'+
      '<td colspan="5"><span class="seta">▾</span><span class="nome-hw">'+esc(hw.nome)+
      '</span><span class="tipo-hw">'+esc(hw.tipo)+" · "+hw.sensores.length+" sensores</span></td></tr>";
    const porTipo={};
    for(const sen of hw.sensores){ (porTipo[sen.tipo]=porTipo[sen.tipo]||[]).push(sen); }
    for(const tipo of Object.keys(porTipo)){
      html+='<tr class="grupo-tipo" data-grupo="'+esc(chaveHw)+'"><td colspan="5">'+
        esc(TIPOS_PT[tipo]||tipo)+"</td></tr>";
      const ocorrencias={};
      for(const sen of porTipo[tipo]){
        const base=sen.tipo+"|"+sen.nome;
        const ocorrencia=ocorrencias[base]||0; ocorrencias[base]=ocorrencia+1;
        const chave=chaveSensor(hw,sen,ocorrencia);
        html+='<tr class="linha-sensor" data-grupo="'+esc(chaveHw)+'" data-chave="'+esc(chave)+'">'+
          '<td><span class="tipo-ponto" style="background:'+(CORES_TIPO[sen.tipo]||"#64748b")+'"></span>'+
          esc(sen.nome)+'</td><td class="num atual"></td><td class="num estat"></td>'+
          '<td class="num estat"></td><td class="num estat"></td></tr>';
      }
    }
  }
  html+="</tbody></table></div>";
  $("s-arvore").innerHTML=html;
  // Referências das células + busca pré-montada por linha.
  const ocorrenciasGlobais={};
  for(const hw of quadro.hardware){
    const chaveHw=hw.id+"|"+hw.nome;
    const grupo={linhaGrupo:null,linhas:[],tipos:[]};
    sensoresGrupos.set(chaveHw,grupo);
    for(const sen of hw.sensores){
      const base=chaveHw+"|"+sen.tipo+"|"+sen.nome;
      const ocorrencia=ocorrenciasGlobais[base]||0; ocorrenciasGlobais[base]=ocorrencia+1;
      const chave=chaveSensor(hw,sen,ocorrencia);
      sensoresCelulas.set(chave,{busca:(hw.nome+" "+sen.nome+" "+(TIPOS_PT[sen.tipo]||sen.tipo)).toLowerCase()});
    }
  }
  $("s-arvore").querySelectorAll("tr.grupo-hardware").forEach(tr=>{
    const grupo=sensoresGrupos.get(tr.dataset.grupo);
    if(grupo) grupo.linhaGrupo=tr;
    tr.addEventListener("click",()=>{
      const chave=tr.dataset.grupo;
      if(sensoresRecolhidos.has(chave)) sensoresRecolhidos.delete(chave);
      else sensoresRecolhidos.add(chave);
      aplicarVisibilidadeSensores();
    });
  });
  $("s-arvore").querySelectorAll("tr.grupo-tipo").forEach(tr=>{
    const grupo=sensoresGrupos.get(tr.dataset.grupo);
    if(grupo) grupo.tipos.push(tr);
  });
  $("s-arvore").querySelectorAll("tr.linha-sensor").forEach(tr=>{
    const celula=sensoresCelulas.get(tr.dataset.chave);
    const grupo=sensoresGrupos.get(tr.dataset.grupo);
    if(celula){
      celula.linha=tr;
      celula.atual=tr.children[1]; celula.min=tr.children[2];
      celula.max=tr.children[3]; celula.media=tr.children[4];
    }
    if(grupo) grupo.linhas.push(tr);
  });
  aplicarVisibilidadeSensores();
}
function aplicarVisibilidadeSensores(){
  const busca=($("s-busca").value||"").trim().toLowerCase();
  let visiveis=0,total=0;
  for(const [chaveHw,grupo] of sensoresGrupos){
    const recolhido=sensoresRecolhidos.has(chaveHw)&&!busca;
    if(grupo.linhaGrupo) grupo.linhaGrupo.classList.toggle("fechado",sensoresRecolhidos.has(chaveHw));
    let algumVisivel=false;
    for(const tr of grupo.linhas){
      total++;
      const celula=sensoresCelulas.get(tr.dataset.chave);
      const casa=!busca||(celula&&celula.busca.includes(busca));
      const mostrar=casa&&!recolhido;
      tr.style.display=mostrar?"":"none";
      if(mostrar){ visiveis++; algumVisivel=true; }
    }
    for(const tr of grupo.tipos) tr.style.display=(!recolhido&&algumVisivel)?"":"none";
    if(grupo.linhaGrupo) grupo.linhaGrupo.style.display=(!busca||algumVisivel)?"":"none";
  }
  $("s-conta").textContent=total?(visiveis===total?total+" sensores":visiveis+" de "+total+" sensores"):"";
}
function atualizarTabelaSensores(quadro){
  const ocorrencias={};
  for(const hw of quadro.hardware){
    for(const sen of hw.sensores){
      const base=hw.id+"|"+hw.nome+"|"+sen.tipo+"|"+sen.nome;
      const ocorrencia=ocorrencias[base]||0; ocorrencias[base]=ocorrencia+1;
      const celula=sensoresCelulas.get(chaveSensor(hw,sen,ocorrencia));
      if(!celula||!celula.atual) continue;
      celula.atual.textContent=sen.valor===null||sen.valor===undefined
        ?"sem leitura":valorComUnidade(sen.tipo,sen.valor);
      celula.atual.className="num atual"+(sen.novo_max?" novo-max":sen.novo_min?" novo-min":"");
      celula.atual.title=sen.novo_max?"Novo máximo da sessão":sen.novo_min?"Novo mínimo da sessão":"";
      celula.min.textContent=valorComUnidade(sen.tipo,sen.min);
      celula.max.textContent=valorComUnidade(sen.tipo,sen.max);
      celula.media.textContent=valorComUnidade(sen.tipo,sen.media);
    }
  }
}
function assinaturaQuadro(quadro){
  return quadro.hardware.map(hw=>hw.id+"|"+hw.nome+"|"+
    hw.sensores.map(s=>s.tipo+":"+s.nome).join(",")).join(";");
}
$("s-busca").addEventListener("input",aplicarVisibilidadeSensores);
$("s-zerar").addEventListener("click",()=>{
  enviar({cmd:"zerar-estatisticas-sensores"});
  window.__aviso({texto:"Estatísticas zeradas — Mínimo, Máximo e Média recomeçam da próxima leitura.",erro:false});
});
$("s-expandir").addEventListener("click",()=>{
  sensoresRecolhidos.clear(); aplicarVisibilidadeSensores();
});
$("s-recolher").addEventListener("click",()=>{
  for(const chave of sensoresGrupos.keys()) sensoresRecolhidos.add(chave);
  aplicarVisibilidadeSensores();
});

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
  // Tabela só atualiza com a página aberta; estrutura monta uma
  // vez por conjunto de sensores e o tick mexe só nas células.
  if(!$("pg-sensores").classList.contains("ativa")) return;
  if(!SEN.quadro){
    if(ultimoEstadoSensores!=="sem-quadro"){
      ultimoEstadoSensores="sem-quadro";
      sensoresEstrutura="";
      $("s-arvore").innerHTML = '<div class="estado-vazio"><b>Nenhum sensor lido ainda.</b><br>Ative os sensores completos acima para montar a tabela deste PC.</div>';
      $("s-conta").textContent="";
    }
    return;
  }
  ultimoEstadoSensores="com-quadro";
  const assinatura=assinaturaQuadro(SEN.quadro);
  if(assinatura!==sensoresEstrutura){
    sensoresEstrutura=assinatura;
    montarTabelaSensores(SEN.quadro);
  }
  atualizarTabelaSensores(SEN.quadro);
}
$("s-ativar").addEventListener("click", ()=>enviar({cmd:"ativar-sensores"}));
$("s-desativar").addEventListener("click", ()=>enviar({cmd:"desativar-sensores"}));
$("s-pawnio-btn").addEventListener("click", ()=>{
  // Confirmação nativa no Rust antes de instalar (0.9.1).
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

// Tuning CPU estilo ThrottleStop (0.9.12)
let tcPreenchido=false;
function tcSlider(id, rotulo, unidade){
  const el=$(id);
  const mostrar=()=>{ $(rotulo).textContent = el.value+" "+unidade; };
  el.addEventListener("input", mostrar); mostrar();
}
tcSlider("tc-core","tc-core-valor","mV");
tcSlider("tc-cache","tc-cache-valor","mV");
tcSlider("tc-igpu","tc-igpu-valor","mV");
tcSlider("tc-pl1","tc-pl1-valor","W");
tcSlider("tc-pl2","tc-pl2-valor","W");
$("tc-ativar").addEventListener("click",()=>enviar({cmd:"ativar-sensores"}));
$("tc-ler").addEventListener("click",()=>enviar({cmd:"cpu-ler"}));
$("tc-reset").addEventListener("click",()=>enviar({cmd:"cpu-reset"}));
tcSlider("tc-co-todos","tc-co-todos-valor","");
tcSlider("tc-boost","tc-boost-valor","MHz");
(function(){
  let html="";
  for(let i=0;i<8;i++){
    html+='<div class="fan-linha"><span style="min-width:110px">Núcleo '+i+'</span>'+
      '<input type="range" id="tc-co-'+i+'" min="-30" max="0" step="1" value="0">'+
      '<b id="tc-co-'+i+'-valor">0</b></div>';
  }
  $("tc-co-nucleos").innerHTML=html;
  for(let i=0;i<8;i++) tcSlider("tc-co-"+i,"tc-co-"+i+"-valor","");
  const alternar=()=>{
    const todos=$("tc-co-todos-modo").checked;
    $("tc-co-todos").disabled=!todos;
    for(let i=0;i<8;i++) $("tc-co-"+i).disabled=todos;
  };
  $("tc-co-todos-modo").addEventListener("change",alternar); alternar();
})();
$("tc-amd-aplicar").addEventListener("click",()=>{
  const nucleos=[];
  for(let i=0;i<8;i++) nucleos.push(parseInt($("tc-co-"+i).value,10));
  enviar({cmd:"cpu-amd-aplicar",
    co_todos_modo:$("tc-co-todos-modo").checked,
    co_todos:parseInt($("tc-co-todos").value,10),
    co_nucleos:nucleos,
    boost_delta_mhz:parseInt($("tc-boost").value,10)});
});
$("tc-amd-reset").addEventListener("click",()=>enviar({cmd:"cpu-reset"}));
$("tc-aplicar").addEventListener("click",()=>enviar({cmd:"cpu-aplicar",
  core_mv:parseInt($("tc-core").value,10),
  cache_mv:parseInt($("tc-cache").value,10),
  igpu_mv:parseInt($("tc-igpu").value,10),
  pl1_w:parseFloat($("tc-pl1").value),
  pl2_w:parseFloat($("tc-pl2").value)}));
function renderTuningCpu(SEN, L){
  const nomeCpu=(L&&L.cpu_nome)||null;
  const tc=SEN.cpu_tuning||null;
  $("tc-nome").textContent=(tc&&tc.nome)||nomeCpu||"sem leitura";
  const ativo=SEN.estado==="ativo";
  $("tc-ativar").style.display=ativo?"none":"";
  const nome=(nomeCpu||"").toLowerCase();
  const amd = (tc&&tc.fornecedor==="amd") || nome.includes("amd") || nome.includes("ryzen");
  const intel = (tc&&tc.fornecedor==="intel") || nome.includes("intel");
  let texto="";
  if(amd && !ativo){
    texto="Ative os sensores completos (um UAC só, mesmo componente) para ler "+
      "Curve Optimizer/boost da SMU e aplicar no clique.";
  } else if(amd && !tc){
    texto="Sensores ativos. Clique em Reler da CPU.";
  } else if(amd && tc && tc.mensagem){
    texto=(tc.mensagem_erro?"⚠ ":"")+tc.mensagem;
  } else if(!ativo){
    texto="Ative os sensores completos (um UAC só, mesmo componente) para ler "+
      "undervolt e PL1/PL2 da CPU e aplicar no clique.";
  } else if(!tc){
    texto="Sensores ativos. Clique em Reler da CPU.";
  } else if(tc.mensagem){
    texto=(tc.mensagem_erro?"⚠ ":"")+tc.mensagem;
  }
  if(tc && tc.msr_ok){
    const partes=[];
    if(tc.core_mv!==null&&tc.core_mv!==undefined) partes.push("Core "+num(tc.core_mv,1)+" mV");
    if(tc.cache_mv!==null&&tc.cache_mv!==undefined) partes.push("Cache "+num(tc.cache_mv,1)+" mV");
    if(tc.igpu_mv!==null&&tc.igpu_mv!==undefined) partes.push("iGPU "+num(tc.igpu_mv,1)+" mV");
    if(tc.pl1_w!==null&&tc.pl1_w!==undefined) partes.push("PL1 "+num(tc.pl1_w,1)+" W");
    if(tc.pl2_w!==null&&tc.pl2_w!==undefined) partes.push("PL2 "+num(tc.pl2_w,1)+" W");
    if(tc.tdp_w) partes.push("TDP "+num(tc.tdp_w,0)+" W");
    if(tc.tjmax_c) partes.push("TjMax "+num(tc.tjmax_c,0)+" °C");
    if(tc.turbo_max_mhz) partes.push("turbo máx "+num(tc.turbo_max_mhz,0)+" MHz");
    if(tc.aplicado) partes.push("aplicado nesta sessão (restaura ao fechar)");
    if(partes.length) texto=(texto?texto+"\n":"")+"Lido da CPU: "+partes.join(" · ");
    if(!tcPreenchido){
      tcPreenchido=true;
      const por=(id,v,passo)=>{ if(v!==null&&v!==undefined){
        const el=$(id); el.value=Math.round(v/passo)*passo;
        el.dispatchEvent(new Event("input")); } };
      por("tc-core",tc.core_mv,5); por("tc-cache",tc.cache_mv,5);
      por("tc-igpu",tc.igpu_mv,5); por("tc-pl1",tc.pl1_w,1);
      por("tc-pl2",tc.pl2_w,1);
    }
  }
  if(tc && tc.smu_ok){
    const partes=[];
    if(tc.co_nucleos) partes.push("CO "+tc.co_nucleos.map(v=>v===null||v===undefined?"?":v).join("/"));
    if(tc.fmax_mhz) partes.push("Fmax "+num(tc.fmax_mhz,0)+" MHz");
    if(tc.ppt_w!==null&&tc.ppt_w!==undefined) partes.push("PPT "+num(tc.ppt_w,1)+" W"+(tc.ppt_limite_w?" / limite "+num(tc.ppt_limite_w,0)+" W":""));
    if(tc.tdc_a!==null&&tc.tdc_a!==undefined) partes.push("TDC "+num(tc.tdc_a,1)+" A"+(tc.tdc_limite_a?" / limite "+num(tc.tdc_limite_a,0)+" A":""));
    if(tc.edc_a!==null&&tc.edc_a!==undefined) partes.push("EDC "+num(tc.edc_a,1)+" A"+(tc.edc_limite_a?" / limite "+num(tc.edc_limite_a,0)+" A":""));
    if(tc.temp_limite_c) partes.push("limite térmico "+num(tc.temp_limite_c,0)+" °C");
    if(tc.scalar_raw!==null&&tc.scalar_raw!==undefined) partes.push("scalar cru "+num(tc.scalar_raw,0)+" (escala não confirmada)");
    if(tc.aplicado) partes.push("aplicado nesta sessão (restaura ao fechar)");
    if(partes.length) texto=(texto?texto+"\n":"")+"Lido da SMU: "+partes.join(" · ");
    if(!tcPreenchido && tc.co_nucleos){
      tcPreenchido=true;
      tc.co_nucleos.forEach((v,i)=>{
        if(v!==null&&v!==undefined&&i<8){
          const el=$("tc-co-"+i); el.value=Math.max(-30,Math.min(0,v));
          el.dispatchEvent(new Event("input"));
        }
      });
    }
  }
  $("tc-estado").textContent=texto||"…";
  $("tc-controles").style.display=amd?"none":"";
  $("tc-amd").style.display=amd?"":"none";
  $("tc-amd-aplicar").disabled=!ativo||!amd;
  $("tc-amd-reset").disabled=!ativo||!amd;
  $("tc-aplicar").disabled=!ativo||!intel;
  $("tc-reset").disabled=!ativo||!intel;
  $("tc-ler").disabled=!ativo;
}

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
      $("f-lista").innerHTML = '<div class="estado-vazio"><b>Sensores completos desligados.</b><br>'+
        'Nenhum fan é lido nem comandado neste estado.</div>';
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
let modeloOverlay="completo";
function marcarModeloOverlay(){
  document.querySelectorAll(".modelo-overlay").forEach(botao=>{
    const ativo=botao.dataset.modelo===modeloOverlay;
    botao.classList.toggle("ativo", ativo);
    botao.setAttribute("aria-pressed", ativo?"true":"false");
  });
}
document.querySelectorAll(".modelo-overlay").forEach(botao=>{
  botao.addEventListener("click", ()=>{
    modeloOverlay=botao.dataset.modelo;
    marcarModeloOverlay();
    salvarOverlay();
  });
});
function configOverlayAtual(){
  return {
    modelo:modeloOverlay,
    canto:$("o-canto").value, tamanho:$("o-tamanho").value,
    opacidade:Number($("o-opacidade").value)/100,
    metricas:{ fps:$("o-m-fps").checked, frametime:$("o-m-frametime").checked,
      grafico:$("o-m-grafico").checked, cpu:$("o-m-cpu").checked,
      gpu:$("o-m-gpu").checked, ram:$("o-m-ram").checked,
      vram:$("o-m-vram").checked, clocks:$("o-m-clocks").checked,
      api_grafica:$("o-m-api").checked },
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
 "o-m-vram","o-m-clocks","o-m-api"].forEach(id=>{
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
        " · 1% low "+num(OV.low_1_fps,0)+" · 0,1% low "+num(OV.low_01_fps,0))+
      (OV.api_grafica ? " · API: "+OV.api_grafica.texto : "")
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
      " · frametime máximo "+num(st.frametime_max_ms,2)+" ms"+
      (st.freezes ? " · "+num(st.freezes,0)+" freeze(s) acima de 1 s incluído(s)" : "")+
      ((r.descartados||st.descartados) ? " · "+num(r.descartados||st.descartados,0)+" quadro(s) descartado(s) por sanidade (>10 s)" : "");
  }
  if(CFG && !overlayPreenchido){
    overlayPreenchido=true;
    modeloOverlay=["completo","compacto","minimo","barra"]
      .includes(CFG.modelo)?CFG.modelo:"completo";
    marcarModeloOverlay();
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
    $("o-m-api").checked=m.api_grafica!==false;
  }
}
$("sobre-presentmon").addEventListener("click", e=>{ e.preventDefault(); enviar({cmd:"abrir-credito-presentmon"}); });

// ---------- Tuning GPU (0.7.0) ----------
let tuEstado=null, tuConfig=null, tuVivo={tensao_mv:null,fans:[]};
let tuEditados={}; // indice -> alvo_mhz
let tuSelecionado=null, tuArrastando=null;
let tuFanPontos=[{temp_c:30,pct:30},{temp_c:50,pct:40},{temp_c:65,pct:55},
  {temp_c:75,pct:70},{temp_c:85,pct:90},{temp_c:95,pct:100}];
let tuFanSelecionado=0, tuFanArrastando=null;
const tuSeries={clock:[],tensao:[],temp:[],watts:[],fan:[],vram:[]};
function tuEmpurrar(nome,valor){ tuSeries[nome].push(valor===undefined?null:valor);
  if(tuSeries[nome].length>90) tuSeries[nome].shift(); }

// Capacidade de escrita por controle (EstadoTuning.escrita):
// false/ausente = desabilitado fail-closed; o motivo vem em
// estado.avisos. Sem estado ainda, nada escreve.
function tuEscrita(){ return (tuEstado&&tuEstado.escrita)||{}; }
function tuPodeEscrever(campo){
  return !!(tuEstado&&tuEstado.disponivel&&tuEscrita()[campo]===true);
}
function tuAlgumaEscrita(){
  return ["curva_vf","core_offset","memoria","power_limit","temp_limit",
    "fan_manual","curva_fan","fan_automatico","clock_lock"].some(c=>tuPodeEscrever(c));
}
function tuFanAbaixoDoPiso(){ return $("tu-fan-abaixo-piso").checked; }
// Piso efetivo do fan: maior entre o min da placa e 20%
// (20% só cai com a marca fan_abaixo_do_piso).
function tuPisoFan(){
  const faixa=tuEstado&&tuEstado.fan_faixa_pct;
  return Math.max(faixa?faixa[0]:0, tuFanAbaixoDoPiso()?0:20);
}
function tuFaixaFanEfetiva(){
  const faixa=tuEstado&&tuEstado.fan_faixa_pct;
  if(!faixa) return null;
  const piso=tuPisoFan();
  return piso<=faixa[1]?[piso,faixa[1]]:null;
}
const tuSliders=[
  {id:"core",rotulo:"Core Clock offset",unidade:"MHz",passo:5,escrita:"core_offset",
   faixa:()=>tuEstado&&tuEstado.core_offset_faixa,
   valor:()=>0, nota:"deslocamento uniforme sobre a curva VF"},
  {id:"mem",rotulo:"Memory Clock offset",unidade:"MHz",passo:5,escrita:"memoria",
   faixa:()=>tuEstado&&tuEstado.mem_offset_faixa, valor:()=>tuEstado&&tuEstado.mem_offset_mhz},
  {id:"power",rotulo:"Power Limit",unidade:"%",passo:1,escrita:"power_limit",
   faixa:()=>tuEstado&&tuEstado.power_limit_faixa_pct, valor:()=>tuEstado&&tuEstado.power_limit_pct},
  {id:"temp",rotulo:"Temp Limit",unidade:"°C",passo:1,escrita:"temp_limit",
   faixa:()=>tuEstado&&tuEstado.temp_limit_faixa, valor:()=>tuEstado&&tuEstado.temp_limit_c},
  {id:"fan",rotulo:"Fan Speed GPU (manual)",unidade:"%",passo:1,escrita:"fan_manual",
   faixa:()=>tuFaixaFanEfetiva(),
   // Valor pedido no controle (relido), não a rotação medida.
   valor:()=>{ const f=tuEstado&&tuEstado.fans&&tuEstado.fans[0];
     if(!f||!f.manual) return null;
     return f.nivel_controle_pct!==null&&f.nivel_controle_pct!==undefined
       ?f.nivel_controle_pct:f.nivel_pct; },
   manual:()=>{ const f=tuEstado&&tuEstado.fans&&tuEstado.fans[0];
     return !!(f&&f.manual); },
   nota:"automático quando desmarcado; piso de 20% sem a marca abaixo do piso"},
];
function tuMontarSliders(){
  const caixa=$("tu-sliders"); caixa.innerHTML="";
  for(const s of tuSliders){
    const faixaBruta=s.faixa?s.faixa():null;
    const faixa=(faixaBruta&&faixaBruta[0]<=faixaBruta[1])?faixaBruta:null;
    const atual=s.valor?s.valor():null;
    const podeEscrever=tuPodeEscrever(s.escrita);
    const manualMarcado=s.id==="fan"&&s.manual();
    // Slider só habilita com escrita liberada E faixa lida;
    // o do fan, só com "manual" marcado.
    const habilitado=!!(podeEscrever&&faixa&&(s.id!=="fan"||manualMarcado));
    // Checkbox manual: marcar exige fan_manual; desmarcar
    // (voltar ao automático) exige fan_automatico.
    const manualHabilitado=s.id==="fan"&&!!faixa&&
      (podeEscrever||(manualMarcado&&tuPodeEscrever("fan_automatico")));
    const linha=document.createElement("div"); linha.className="tu-slider";
    let valorInicial=atual!==null&&atual!==undefined?atual:
      (s.id==="power"?100:s.id==="fan"?50:0);
    if(faixa) valorInicial=Math.max(faixa[0],Math.min(faixa[1],valorInicial));
    const faixaTexto=faixa
      ?faixa[0]+" … "+faixa[1]+" "+s.unidade+(podeEscrever?"":" · escrita desabilitada")
      :"sem leitura/escrita no driver";
    linha.innerHTML=
      '<div class="tu-slider-cab"><span>'+esc(s.rotulo)+'</span>'+
      '<span class="tu-slider-faixa" id="tu-faixa-'+s.id+'">'+esc(faixaTexto)+'</span></div>'+
      '<div class="tu-slider-linha">'+
      (s.id==="fan"?'<label class="tu-fan-auto"><input type="checkbox" id="tu-fan-manual" '+
        (manualMarcado?"checked ":"")+(manualHabilitado?"":"disabled")+'> manual</label>':"")+
      '<input type="range" id="tu-sl-'+s.id+'" min="'+(faixa?faixa[0]:0)+'" max="'+(faixa?faixa[1]:100)+
        '" step="'+s.passo+'" value="'+valorInicial+'" '+(habilitado?"":"disabled")+'>'+
      '<input type="number" id="tu-num-'+s.id+'" min="'+(faixa?faixa[0]:0)+'" max="'+(faixa?faixa[1]:100)+
        '" step="'+s.passo+'" value="'+valorInicial+'" '+(habilitado?"":"disabled")+'>'+
      '<span class="tu-unidade">'+s.unidade+'</span></div>'+
      (s.nota?'<div class="detalhe">'+esc(s.nota)+'</div>':"");
    caixa.appendChild(linha);
    const range=linha.querySelector("#tu-sl-"+s.id), numero=linha.querySelector("#tu-num-"+s.id);
    range.addEventListener("input",()=>{ numero.value=range.value; });
    numero.addEventListener("change",()=>{
      let v=parseInt(numero.value,10); if(!isFinite(v)) v=parseInt(range.value,10);
      v=Math.max(parseInt(range.min,10),Math.min(parseInt(range.max,10),v));
      numero.value=v; range.value=v;
    });
    if(s.id==="fan"){
      const manual=linha.querySelector("#tu-fan-manual");
      manual.addEventListener("change",()=>{
        const ligado=manual.checked&&tuPodeEscrever("fan_manual")&&!!tuFaixaFanEfetiva();
        range.disabled=!ligado; numero.disabled=!ligado;
      });
    }
  }
}
function tuValorSlider(id){
  const el=$("tu-num-"+id); if(!el||el.disabled) return null;
  const v=parseInt(el.value,10); return isFinite(v)?v:null;
}
function tuPerfilAtual(nome){
  const fanManual=$("tu-fan-manual")&&$("tu-fan-manual").checked&&
    tuPodeEscrever("fan_manual");
  const faixaFan=tuFaixaFanEfetiva();
  const curvaFanAtiva=$("tu-fancurva-ativa").checked&&
    tuPodeEscrever("curva_fan")&&!!faixaFan;
  return {
    nome:nome||"",
    // Sem escrita do núcleo, offset 0 e nenhum ponto VF:
    // o perfil não pede o que a página desabilitou.
    core_offset_mhz:tuPodeEscrever("core_offset")?(tuValorSlider("core")||0):0,
    mem_offset_mhz:tuValorSlider("mem"),
    power_limit_pct:tuValorSlider("power"),
    temp_limit_c:tuValorSlider("temp"),
    fan_manual_pct:fanManual?tuValorSlider("fan"):null,
    fan_abaixo_do_piso:tuFanAbaixoDoPiso(),
    curva_fan:curvaFanAtiva?tuFanPontos.map(p=>({temp_c:p.temp_c,
      pct:Math.max(faixaFan[0],Math.min(faixaFan[1],p.pct))})):[],
    curva_vf:tuPodeEscrever("curva_vf")
      ?Object.keys(tuEditados).map(i=>({indice:parseInt(i,10),alvo_mhz:tuEditados[i]}))
      :[],
  };
}
// Botões conforme estado.escrita: Aplicar/Reset só com alguma
// escrita liberada; Reler é leitura, sempre pode. Travar
// ponto é edição da curva VF; desfazer/limpar são locais.
function tuAtualizarBotoes(){
  const alguma=tuAlgumaEscrita();
  $("tu-aplicar").disabled=!alguma;
  $("tu-reset").disabled=!alguma;
  $("tu-curva-travar").disabled=!tuPodeEscrever("curva_vf");
  $("tu-clock-travar").disabled=!tuPodeEscrever("clock_lock");
  $("tu-clock-destravar").disabled=!tuPodeEscrever("clock_lock");
  const travado=tuEstado&&tuEstado.clock_travado_mhz;
  $("tu-clock-estado").textContent=travado
    ?"🔒 Clock travado via NVML em "+travado+" MHz nesta sessão — destrava no Reset, no botão Destravar e ao fechar (salvo “manter ao fechar”)."
    :(tuPodeEscrever("clock_lock")
      ?"Clock destravado. Selecione um ponto da curva e use “Travar clock no ponto (NVML)” p/ fixar min=max nele."
      :"");
  $("tu-fancurva-ativa").disabled=!tuPodeEscrever("curva_fan");
  $("tu-fan-abaixo-piso").disabled=
    !(tuPodeEscrever("fan_manual")||tuPodeEscrever("curva_fan"));
}
function tuAplicarComAviso(perfil, acao){
  // Aviso/aceite do tuning é confirmado em janela nativa no Rust
  // na primeira aplicação (0.9.1); aqui só envia.
  acao(perfil);
}
$("tu-aplicar").addEventListener("click",()=>{
  tuAplicarComAviso(tuPerfilAtual(""), p=>enviar({cmd:"tuning-aplicar",perfil:p}));
});
$("tu-reset").addEventListener("click",()=>{ enviar({cmd:"tuning-reset"}); });
$("tu-reler").addEventListener("click",()=>{ enviar({cmd:"tuning-estado"}); });
$("tu-curva-limpar").addEventListener("click",()=>{ tuEditados={}; tuDesenharCurva(); tuInfoCurva(); });
$("tu-curva-desfazer").addEventListener("click",()=>{
  const chaves=Object.keys(tuEditados);
  if(chaves.length) delete tuEditados[chaves[chaves.length-1]];
  tuDesenharCurva(); tuInfoCurva();
});
$("tu-curva-travar").addEventListener("click",()=>{
  if(!tuPodeEscrever("curva_vf")||!tuEstado||!tuEstado.curva.length||tuSelecionado===null) return;
  const ponto=tuEstado.curva.find(p=>p.indice===tuSelecionado);
  if(!ponto) return;
  const alvo=tuEditados[ponto.indice]!==undefined?tuEditados[ponto.indice]
    :ponto.base_mhz+ponto.offset_mhz;
  for(const p of tuEstado.curva)
    if(p.tensao_mv>=ponto.tensao_mv) tuEditados[p.indice]=alvo;
  tuDesenharCurva(); tuInfoCurva();
});
$("tu-clock-travar").addEventListener("click",()=>{
  if(!tuPodeEscrever("clock_lock")||!tuEstado||!tuEstado.curva.length) return;
  const ponto=tuEstado.curva.find(p=>p.indice===tuSelecionado)
    ||tuEstado.curva[Math.floor(tuEstado.curva.length/2)];
  if(!ponto) return;
  const alvo=tuEditados[ponto.indice]!==undefined?tuEditados[ponto.indice]
    :ponto.base_mhz+ponto.offset_mhz;
  enviar({cmd:"tuning-clock",acao:"travar",mhz:alvo});
});
$("tu-clock-destravar").addEventListener("click",()=>{
  if(!tuPodeEscrever("clock_lock")) return;
  enviar({cmd:"tuning-clock",acao:"destravar"});
});
$("tu-fancurva-ativa").addEventListener("change",tuDesenharFan);
$("tu-fan-abaixo-piso").addEventListener("change",()=>{
  // Reajusta slider e curva ao novo piso sem remontar a
  // página (não perde os outros sliders editados).
  const faixa=tuFaixaFanEfetiva();
  const range=$("tu-sl-fan"), numero=$("tu-num-fan"),
    manual=$("tu-fan-manual"), rotulo=$("tu-faixa-fan");
  if(range&&numero){
    if(faixa){
      range.min=faixa[0]; range.max=faixa[1];
      numero.min=faixa[0]; numero.max=faixa[1];
      const v=Math.max(faixa[0],Math.min(faixa[1],
        parseInt(numero.value,10)||faixa[0]));
      range.value=v; numero.value=v;
      const ligado=!!(manual&&manual.checked&&tuPodeEscrever("fan_manual"));
      range.disabled=!ligado; numero.disabled=!ligado;
      if(manual) manual.disabled=
        !(tuPodeEscrever("fan_manual")||
          (manual.checked&&tuPodeEscrever("fan_automatico")));
      if(rotulo) rotulo.textContent=faixa[0]+" … "+faixa[1]+" %"+
        (tuPodeEscrever("fan_manual")?"":" · escrita desabilitada");
    }else{
      range.disabled=true; numero.disabled=true;
      if(manual) manual.disabled=true;
      if(rotulo) rotulo.textContent="sem leitura/escrita no driver";
    }
  }
  // Pontos da curva abaixo do novo piso sobem para o piso.
  const piso=tuPisoFan();
  tuFanPontos.forEach(p=>{ if(p.pct<piso) p.pct=piso; });
  tuDesenharFan();
});
tuAtualizarBotoes();
$("tu-manter-fechar").addEventListener("change",e=>{
  enviar({cmd:"tuning-config",manter_ao_fechar:e.target.checked});
});
$("tu-aplicar-abrir").addEventListener("change",e=>{
  enviar({cmd:"tuning-config",
    aplicar_ao_abrir:e.target.value===""?null:parseInt(e.target.value,10)});
});

function tuMontarPerfis(){
  const caixa=$("tu-perfis"); caixa.innerHTML="";
  const perfis=(tuConfig&&tuConfig.perfis)||[null,null,null,null,null];
  perfis.forEach((perfil,i)=>{
    const linha=document.createElement("div"); linha.className="tu-perfil";
    linha.innerHTML='<b>'+(i+1)+'</b>'+
      '<input type="text" id="tu-perfil-nome-'+i+'" placeholder="Nome do perfil '+(i+1)+'" value="'+
        esc(perfil?perfil.nome:"")+'">'+
      '<button class="acao secundario" data-acao="salvar">Salvar atual</button>'+
      '<button class="acao secundario" data-acao="aplicar" '+
        (perfil&&tuAlgumaEscrita()?"":"disabled")+'>Aplicar</button>'+
      '<button class="acao secundario" data-acao="excluir" '+(perfil?"":"disabled")+'>Excluir</button>'+
      '<span class="detalhe">'+(perfil?esc(tuResumoPerfil(perfil)):"vazio")+'</span>';
    caixa.appendChild(linha);
    linha.querySelectorAll("button").forEach(botao=>{
      botao.addEventListener("click",()=>{
        const acao=botao.dataset.acao;
        if(acao==="salvar"){
          const nome=$("tu-perfil-nome-"+i).value.trim()||("Perfil "+(i+1));
          enviar({cmd:"tuning-perfil",acao:"salvar",indice:i,perfil:tuPerfilAtual(nome)});
        }else if(acao==="aplicar"){
          tuAplicarComAviso(null,()=>enviar({cmd:"tuning-perfil",acao:"aplicar",indice:i}));
        }else{
          enviar({cmd:"tuning-perfil",acao:"excluir",indice:i});
        }
      });
    });
  });
}
function tuResumoPerfil(p){
  const partes=[];
  if(p.core_offset_mhz) partes.push("núcleo "+(p.core_offset_mhz>0?"+":"")+p.core_offset_mhz+" MHz");
  if(p.mem_offset_mhz) partes.push("memória "+(p.mem_offset_mhz>0?"+":"")+p.mem_offset_mhz+" MHz");
  if(p.power_limit_pct&&p.power_limit_pct!==100) partes.push("power "+p.power_limit_pct+"%");
  if(p.temp_limit_c) partes.push("temp "+p.temp_limit_c+" °C");
  if(p.fan_manual_pct!==null&&p.fan_manual_pct!==undefined) partes.push("fan "+p.fan_manual_pct+"%");
  if(p.curva_fan&&p.curva_fan.length) partes.push("curva de fan");
  if(p.fan_abaixo_do_piso) partes.push("fan abaixo do piso de 20%");
  if(p.curva_vf&&p.curva_vf.length) partes.push(p.curva_vf.length+" ponto(s) VF");
  return partes.length?partes.join(" · "):"padrão";
}

// --- editor da curva VF ---
function tuEscalaCurva(canvas,expandido){
  const curva=tuEstado?tuEstado.curva:[];
  const tensoes=curva.map(p=>p.tensao_mv);
  const freqs=curva.map(p=>Math.max(p.base_mhz+p.offset_mhz,
    tuEditados[p.indice]||0));
  let minT=Math.min.apply(null,tensoes), maxT=Math.max.apply(null,tensoes);
  let minF=Math.max(0,Math.min.apply(null,freqs)-200);
  let maxF=Math.max.apply(null,freqs)+200;
  if(expandido){
    // Eixos completos estilo editor dedicado: tensão ~700-1225 mV,
    // frequência 500-3500 MHz, alargando só se a placa passar disso.
    minT=Math.min(700,Math.floor(minT/25)*25);
    maxT=Math.max(1225,Math.ceil(maxT/25)*25);
    minF=Math.min(500,Math.floor(minF/250)*250);
    maxF=Math.max(3500,Math.ceil(maxF/250)*250);
  }
  const margem=expandido?{e:58,d:18,t:22,b:38}:{e:52,d:14,t:14,b:30};
  const w=canvas.clientWidth,h=canvas.clientHeight;
  return {minT,maxT,minF,maxF,margem,w,h,
    x:t=>margem.e+(t-minT)/Math.max(1,(maxT-minT))*(w-margem.e-margem.d),
    y:f=>h-margem.b-(f-minF)/Math.max(1,(maxF-minF))*(h-margem.t-margem.b),
    freqDeY:y=>minF+(h-margem.b-y)/Math.max(1,(h-margem.t-margem.b))*(maxF-minF)};
}
function tuDesenharCurva(){
  tuDesenharCurvaEm($("tu-curva"),false);
  if($("tu-modal-curva").classList.contains("aberto"))
    tuDesenharCurvaEm($("tu-curva-grande"),true);
}
function tuDesenharCurvaEm(canvas,expandido){
  if(!canvas||canvas.offsetParent===null) return;
  const dpr=window.devicePixelRatio||1;
  canvas.width=canvas.clientWidth*dpr; canvas.height=canvas.clientHeight*dpr;
  const ctx=canvas.getContext("2d"); ctx.scale(dpr,dpr);
  const w=canvas.clientWidth,h=canvas.clientHeight;
  ctx.clearRect(0,0,w,h);
  if(!tuEstado||!tuEstado.curva||!tuEstado.curva.length){
    ctx.fillStyle="#8fb0d8"; ctx.font="13px Segoe UI";
    ctx.fillText(tuEstado&&!tuEstado.disponivel
      ?"Sem GPU NVIDIA — curva indisponível neste PC."
      :"Curva ainda não lida da placa.",16,28);
    return;
  }
  const esc2=tuEscalaCurva(canvas,expandido), curva=tuEstado.curva;
  ctx.fillStyle="#8fb0d8"; ctx.font="11px Segoe UI";
  if(expandido){
    // Grade densa: frequência a cada 250 MHz (rótulo a cada 500),
    // tensão a cada 25 mV (rótulo a cada 50).
    for(let f=Math.ceil(esc2.minF/250)*250;f<=esc2.maxF;f+=250){
      const y=esc2.y(f), rotulo=f%500===0;
      ctx.strokeStyle=rotulo?"#26395c":"rgba(34,51,79,.55)"; ctx.lineWidth=1;
      ctx.beginPath(); ctx.moveTo(esc2.margem.e,y); ctx.lineTo(w-esc2.margem.d,y); ctx.stroke();
      if(rotulo){ ctx.textAlign="right"; ctx.fillText(f+"",esc2.margem.e-7,y+4); }
    }
    for(let t=Math.ceil(esc2.minT/25)*25;t<=esc2.maxT;t+=25){
      const x=esc2.x(t), rotulo=t%50===0;
      ctx.strokeStyle=rotulo?"#26395c":"rgba(34,51,79,.55)"; ctx.lineWidth=1;
      ctx.beginPath(); ctx.moveTo(x,esc2.margem.t); ctx.lineTo(x,h-esc2.margem.b); ctx.stroke();
      if(rotulo){ ctx.textAlign="center"; ctx.fillText(t+"",x,h-esc2.margem.b+16); }
    }
    ctx.textAlign="left"; ctx.font="bold 11.5px Segoe UI"; ctx.fillStyle="#a7b8cc";
    ctx.fillText("MHz",8,14);
    ctx.textAlign="right"; ctx.fillText("mV",w-esc2.margem.d,h-8);
    ctx.textAlign="left";
  }else{
    ctx.strokeStyle="#22334f";
    for(let i=0;i<=4;i++){
      const f=esc2.minF+(esc2.maxF-esc2.minF)*i/4, y=esc2.y(f);
      ctx.beginPath(); ctx.moveTo(esc2.margem.e,y); ctx.lineTo(w-esc2.margem.d,y); ctx.stroke();
      ctx.fillText(Math.round(f)+"",8,y+4);
      const t=esc2.minT+(esc2.maxT-esc2.minT)*i/4, x=esc2.x(t);
      ctx.fillText(Math.round(t)+" mV",x-16,h-10);
    }
  }
  // fantasma: curva como está na placa
  ctx.strokeStyle="rgba(143,176,216,.55)"; ctx.lineWidth=1.6; ctx.beginPath();
  curva.forEach((p,i)=>{ const x=esc2.x(p.tensao_mv),y=esc2.y(p.base_mhz+p.offset_mhz);
    if(i===0)ctx.moveTo(x,y); else ctx.lineTo(x,y); });
  ctx.stroke();
  // editada
  ctx.strokeStyle="#2dd4bf"; ctx.lineWidth=2.2; ctx.beginPath();
  curva.forEach((p,i)=>{
    const alvo=tuEditados[p.indice]!==undefined?tuEditados[p.indice]:p.base_mhz+p.offset_mhz;
    const x=esc2.x(p.tensao_mv),y=esc2.y(alvo);
    if(i===0)ctx.moveTo(x,y); else ctx.lineTo(x,y); });
  ctx.stroke();
  // pontos
  for(const p of curva){
    const alvo=tuEditados[p.indice]!==undefined?tuEditados[p.indice]:p.base_mhz+p.offset_mhz;
    const x=esc2.x(p.tensao_mv),y=esc2.y(alvo);
    ctx.beginPath(); ctx.arc(x,y,p.indice===tuSelecionado?(expandido?7:6):
      (expandido?4.5:3.5),0,Math.PI*2);
    ctx.fillStyle=p.indice===tuSelecionado?"#fbbf24":
      (tuEditados[p.indice]!==undefined?"#5eead4":"#2dd4bf");
    ctx.fill();
    if(expandido&&p.indice===tuHover){
      ctx.beginPath(); ctx.arc(x,y,9,0,Math.PI*2);
      ctx.strokeStyle="rgba(251,191,36,.85)"; ctx.lineWidth=1.8; ctx.stroke();
    }
  }
  // ponto de operação ao vivo
  const tensao=tuVivo.tensao_mv||tuEstado.tensao_mv;
  const clock=ultimoEstado&&ultimoEstado.leitura.gpu.clock_grafico_mhz;
  if(tensao&&clock){
    const x=esc2.x(tensao),y=esc2.y(clock);
    ctx.beginPath(); ctx.arc(x,y,7,0,Math.PI*2);
    ctx.strokeStyle="#f472b6"; ctx.lineWidth=2.4; ctx.stroke();
    ctx.fillStyle="#f472b6"; ctx.font="bold 11px Segoe UI";
    ctx.fillText(clock+" MHz · "+tensao+" mV",Math.min(x+10,w-130),Math.max(y-10,14));
  }
}
function tuInfoCurva(){
  const info=$("tu-curva-info"), infoGrande=$("tu-curva-info-grande");
  if(!tuEstado||!tuEstado.curva||!tuEstado.curva.length){
    const texto0=tuEstado&&!tuEstado.disponivel
      ?"Sem GPU NVIDIA neste PC — nada para editar aqui."
      :"Lendo a curva da placa…";
    info.textContent=texto0; if(infoGrande)infoGrande.textContent=texto0;
    return;
  }
  const editados=Object.keys(tuEditados).length;
  let texto=tuEstado.curva.length+" pontos lidos da placa · "+
    editados+" editado(s) ainda não aplicado(s)."+
    (tuPodeEscrever("curva_vf")?"":" Escrita da curva VF desabilitada — editor só de leitura (motivo nos avisos acima).");
  const sel=tuEstado.curva.find(p=>p.indice===tuSelecionado);
  if(sel){
    const alvo=tuEditados[sel.indice]!==undefined?tuEditados[sel.indice]
      :sel.base_mhz+sel.offset_mhz;
    texto+=" Selecionado: "+sel.tensao_mv+" mV → "+alvo+" MHz (base "+
      sel.base_mhz+" MHz, offset atual "+(sel.offset_mhz>=0?"+":"")+sel.offset_mhz+").";
  }
  info.textContent=texto;
  if(infoGrande)infoGrande.textContent=texto;
}
function tuPontoPerto(canvas,evento,expandido){
  if(!tuEstado||!tuEstado.curva.length) return null;
  const ret=canvas.getBoundingClientRect(), esc2=tuEscalaCurva(canvas,expandido);
  const mx=evento.clientX-ret.left, my=evento.clientY-ret.top;
  let melhor=null,dist=1e9;
  for(const p of tuEstado.curva){
    const alvo=tuEditados[p.indice]!==undefined?tuEditados[p.indice]:p.base_mhz+p.offset_mhz;
    const d=Math.hypot(esc2.x(p.tensao_mv)-mx,esc2.y(alvo)-my);
    if(d<dist){dist=d;melhor=p;}
  }
  return dist<(expandido?34:26)?melhor:null;
}
let tuHover=null;
function tuLigarEditorCurva(canvas,expandido){
  const dica=$("tu-curva-dica");
  canvas.addEventListener("pointerdown",e=>{
    const ponto=tuPontoPerto(canvas,e,expandido); if(!ponto) return;
    tuSelecionado=ponto.indice; tuArrastando=ponto.indice;
    canvas.setPointerCapture(e.pointerId);
    tuDesenharCurva(); tuInfoCurva();
  });
  canvas.addEventListener("pointermove",e=>{
    if(tuArrastando!==null&&tuEstado&&tuPodeEscrever("curva_vf")){
      const ponto=tuEstado.curva.find(p=>p.indice===tuArrastando); if(!ponto) return;
      const ret=canvas.getBoundingClientRect(), esc2=tuEscalaCurva(canvas,expandido);
      // Mesmo piso/teto do backend: base ±1000 MHz — nada de
      // montar lock impossível na tela p/ descobrir no Aplicar.
      const pisoPonto=Math.max(1,ponto.base_mhz-1000);
      const tetoPonto=ponto.base_mhz+1000;
      let alvo=Math.round(esc2.freqDeY(e.clientY-ret.top)/15)*15;
      alvo=Math.max(pisoPonto,Math.min(tetoPonto,alvo));
      tuEditados[ponto.indice]=alvo;
      tuDesenharCurva(); tuInfoCurva();
    }
    if(expandido){
      const ponto=tuPontoPerto(canvas,e,true);
      const novoHover=ponto?ponto.indice:null;
      if(novoHover!==tuHover){ tuHover=novoHover; tuDesenharCurva(); }
      if(ponto){
        const alvo=tuEditados[ponto.indice]!==undefined?tuEditados[ponto.indice]
          :ponto.base_mhz+ponto.offset_mhz;
        dica.textContent=ponto.tensao_mv+" mV → "+alvo+" MHz"+
          (tuEditados[ponto.indice]!==undefined?" (editado)":"");
        dica.style.display="block";
        dica.style.left=Math.min(e.clientX+14,window.innerWidth-190)+"px";
        dica.style.top=(e.clientY+16)+"px";
      }else dica.style.display="none";
    }
  });
  canvas.addEventListener("pointerleave",()=>{
    if(tuHover!==null){ tuHover=null; tuDesenharCurva(); }
    dica.style.display="none";
  });
  const soltar=()=>{ tuArrastando=null; };
  canvas.addEventListener("pointerup",soltar);
  canvas.addEventListener("pointercancel",soltar);
  canvas.addEventListener("keydown",e=>{
    if(!tuEstado||!tuEstado.curva.length) return;
    const ordenada=tuEstado.curva.slice().sort((a,b)=>a.tensao_mv-b.tensao_mv);
    let pos=ordenada.findIndex(p=>p.indice===tuSelecionado);
    if(pos<0) pos=Math.floor(ordenada.length/2);
    if(e.key==="ArrowLeft") pos=Math.max(0,pos-1);
    else if(e.key==="ArrowRight") pos=Math.min(ordenada.length-1,pos+1);
    else if(e.key==="ArrowUp"||e.key==="ArrowDown"){
      if(!tuPodeEscrever("curva_vf")) return;
      const ponto=ordenada[pos];
      const atual=tuEditados[ponto.indice]!==undefined?tuEditados[ponto.indice]
        :ponto.base_mhz+ponto.offset_mhz;
      const pisoPonto=Math.max(1,ponto.base_mhz-1000);
      const tetoPonto=ponto.base_mhz+1000;
      tuEditados[ponto.indice]=Math.max(pisoPonto,Math.min(tetoPonto,
        atual+(e.key==="ArrowUp"?15:-15)));
    } else return;
    tuSelecionado=ordenada[pos].indice;
    e.preventDefault(); tuDesenharCurva(); tuInfoCurva();
  });
}
tuLigarEditorCurva($("tu-curva"),false);
tuLigarEditorCurva($("tu-curva-grande"),true);
// Modal grande: abrir/fechar não toca nas edições — fechar só
// esconde; Aplicar continua pelo fluxo atual (helper elevado).
function tuAbrirEditorCurva(){
  $("tu-modal-curva").classList.add("aberto");
  tuDesenharCurva(); tuInfoCurva();
  $("tu-curva-grande").focus();
}
function tuFecharEditorCurva(){
  $("tu-modal-curva").classList.remove("aberto");
  $("tu-curva-dica").style.display="none"; tuHover=null;
  tuDesenharCurva(); tuInfoCurva();
}
$("tu-curva-editor").addEventListener("click",tuAbrirEditorCurva);
$("tu-modal-fechar").addEventListener("click",tuFecharEditorCurva);
$("tu-modal-curva").addEventListener("pointerdown",e=>{
  if(e.target===$("tu-modal-curva")) tuFecharEditorCurva();
});
document.addEventListener("keydown",e=>{
  if(e.key==="Escape"&&$("tu-modal-curva").classList.contains("aberto"))
    tuFecharEditorCurva();
});
$("tu-modal-aplicar").addEventListener("click",()=>$("tu-aplicar").click());
$("tu-modal-travar").addEventListener("click",()=>$("tu-curva-travar").click());
$("tu-modal-desfazer").addEventListener("click",()=>$("tu-curva-desfazer").click());
$("tu-modal-limpar").addEventListener("click",()=>$("tu-curva-limpar").click());

// --- editor da curva de fan ---
function tuEscalaFan(canvas){
  const margem={e:44,d:14,t:14,b:30}, w=canvas.clientWidth,h=canvas.clientHeight;
  return {margem,w,h,
    x:t=>margem.e+(t-20)/80*(w-margem.e-margem.d),
    y:p=>h-margem.b-p/100*(h-margem.t-margem.b),
    tempDeX:x=>20+(x-margem.e)/Math.max(1,(w-margem.e-margem.d))*80,
    pctDeY:y=>(h-margem.b-y)/Math.max(1,(h-margem.t-margem.b))*100};
}
function tuDesenharFan(){
  const canvas=$("tu-fancurva");
  if(!canvas||canvas.offsetParent===null) return;
  const dpr=window.devicePixelRatio||1;
  canvas.width=canvas.clientWidth*dpr; canvas.height=canvas.clientHeight*dpr;
  const ctx=canvas.getContext("2d"); ctx.scale(dpr,dpr);
  const w=canvas.clientWidth,h=canvas.clientHeight;
  ctx.clearRect(0,0,w,h);
  const esc2=tuEscalaFan(canvas);
  ctx.strokeStyle="#22334f"; ctx.fillStyle="#8fb0d8"; ctx.font="11px Segoe UI";
  for(let i=0;i<=4;i++){
    const p=i*25,y=esc2.y(p);
    ctx.beginPath(); ctx.moveTo(esc2.margem.e,y); ctx.lineTo(w-esc2.margem.d,y); ctx.stroke();
    ctx.fillText(p+"%",10,y+4);
    const t=20+i*20,x=esc2.x(t);
    ctx.fillText(t+" °C",x-14,h-10);
  }
  const ativa=$("tu-fancurva-ativa").checked;
  ctx.strokeStyle=ativa?"#2dd4bf":"rgba(143,176,216,.5)"; ctx.lineWidth=2.2;
  ctx.beginPath();
  tuFanPontos.forEach((p,i)=>{ const x=esc2.x(p.temp_c),y=esc2.y(p.pct);
    if(i===0)ctx.moveTo(x,y); else ctx.lineTo(x,y); });
  ctx.stroke();
  tuFanPontos.forEach((p,i)=>{
    ctx.beginPath(); ctx.arc(esc2.x(p.temp_c),esc2.y(p.pct),i===tuFanSelecionado?6:4,0,Math.PI*2);
    ctx.fillStyle=i===tuFanSelecionado?"#fbbf24":"#2dd4bf"; ctx.fill();
  });
  const temp=ultimoEstado&&ultimoEstado.leitura.gpu.temp_c;
  if(temp!==null&&temp!==undefined){
    const x=esc2.x(Math.max(20,Math.min(100,temp)));
    ctx.strokeStyle="#f472b6"; ctx.lineWidth=1.6;
    ctx.beginPath(); ctx.moveTo(x,esc2.margem.t); ctx.lineTo(x,h-esc2.margem.b); ctx.stroke();
  }
  const sel=tuFanPontos[tuFanSelecionado];
  const faixaFan=tuFaixaFanEfetiva();
  $("tu-fancurva-info").textContent=
    (!tuPodeEscrever("curva_fan")
      ?"Curva de fan desabilitada — sem escrita liberada (motivo nos avisos acima). "
      :ativa?"Curva ativa ao aplicar. ":"Curva desligada (vale o slider). ")+
    "Ponto selecionado: "+sel.temp_c+" °C → "+sel.pct+"%. "+
    (faixaFan?"Faixa efetiva "+faixaFan[0]+"–"+faixaFan[1]+"%"+
      (tuFanAbaixoDoPiso()?" (abaixo do piso permitido pela marca). "
        :" (piso de 20%). "):"")+
    "Failsafe: 95 °C ou mais → 100% sempre.";
}
(function(){
  const canvas=$("tu-fancurva");
  canvas.addEventListener("pointerdown",e=>{
    const ret=canvas.getBoundingClientRect(), esc2=tuEscalaFan(canvas);
    const mx=e.clientX-ret.left,my=e.clientY-ret.top;
    let melhor=-1,dist=1e9;
    tuFanPontos.forEach((p,i)=>{
      const d=Math.hypot(esc2.x(p.temp_c)-mx,esc2.y(p.pct)-my);
      if(d<dist){dist=d;melhor=i;}
    });
    if(dist<28){ tuFanSelecionado=melhor; tuFanArrastando=melhor;
      canvas.setPointerCapture(e.pointerId); tuDesenharFan(); }
  });
  canvas.addEventListener("pointermove",e=>{
    if(tuFanArrastando===null||!tuPodeEscrever("curva_fan")) return;
    const ret=canvas.getBoundingClientRect(), esc2=tuEscalaFan(canvas);
    const ponto=tuFanPontos[tuFanArrastando];
    const anterior=tuFanPontos[tuFanArrastando-1], proximo=tuFanPontos[tuFanArrastando+1];
    const faixaFan=tuFaixaFanEfetiva();
    const pctMin=faixaFan?faixaFan[0]:tuPisoFan();
    const pctMax=faixaFan?faixaFan[1]:100;
    ponto.temp_c=Math.round(Math.max(anterior?anterior.temp_c+1:20,
      Math.min(proximo?proximo.temp_c-1:100,esc2.tempDeX(e.clientX-ret.left))));
    ponto.pct=Math.round(Math.max(pctMin,Math.min(pctMax,esc2.pctDeY(e.clientY-ret.top))));
    // monotônica visual
    for(let i=1;i<tuFanPontos.length;i++)
      if(tuFanPontos[i].pct<tuFanPontos[i-1].pct) tuFanPontos[i].pct=tuFanPontos[i-1].pct;
    tuDesenharFan();
  });
  const soltar=()=>{ tuFanArrastando=null; };
  canvas.addEventListener("pointerup",soltar);
  canvas.addEventListener("pointercancel",soltar);
})();

// --- monitoramento + estado ---
function tuMonitoramento(){
  if(!ultimoEstado) return;
  const G=ultimoEstado.leitura.gpu;
  $("tu-m-clock").innerHTML=G.clock_grafico_mhz?num(G.clock_grafico_mhz,0)+"<small> MHz</small>":"sem leitura";
  $("tu-m-clock-d").textContent=G.clock_memoria_mhz?"memória "+num(G.clock_memoria_mhz,0)+" MHz":"";
  const tensao=tuVivo.tensao_mv||(tuEstado&&tuEstado.tensao_mv);
  $("tu-m-tensao").innerHTML=tensao?num(tensao,0)+"<small> mV</small>":"sem leitura";
  $("tu-m-temp").innerHTML=G.temp_c===null?"sem leitura":num(G.temp_c,0)+"<small> °C</small>";
  $("tu-m-temp-d").textContent=tuEstado&&tuEstado.temp_limit_c?
    "temp limit lido: "+tuEstado.temp_limit_c+" °C":"";
  $("tu-m-uso").innerHTML=G.uso_pct===null?"sem leitura":num(G.uso_pct,0)+"<small>%</small>";
  $("tu-m-uso-d").textContent=G.watts!==null&&G.watts!==undefined?
    num(G.watts,0)+" W"+(G.limite_watts?" de "+num(G.limite_watts,0)+" W":""):"";
  const fan=(tuVivo.fans&&tuVivo.fans[0])||(tuEstado&&tuEstado.fans&&tuEstado.fans[0]);
  $("tu-m-fan").innerHTML=fan&&fan.nivel_pct!==null&&fan.nivel_pct!==undefined?
    num(fan.nivel_pct,0)+"<small>%</small>":
    (G.fan_pct!==null&&G.fan_pct!==undefined?num(G.fan_pct,0)+"<small>%</small>":"sem leitura");
  $("tu-m-fan-d").textContent=fan?
    (fan.rpm!==null&&fan.rpm!==undefined?num(fan.rpm,0)+" RPM":"")+
    (fan.nivel_controle_pct!==null&&fan.nivel_controle_pct!==undefined
      ?" · controle pedido "+num(fan.nivel_controle_pct,0)+"%":"")+
    (fan.manual?" · manual":" · automático"):"";
  $("tu-m-vram").innerHTML=G.vram_total?num(G.vram_usada/G.vram_total*100,0)+"<small>%</small>":"sem leitura";
  $("tu-m-vram-d").textContent=G.vram_total?bytes(G.vram_usada)+" de "+bytes(G.vram_total):"";
  tuEmpurrar("clock",G.clock_grafico_mhz); tuEmpurrar("tensao",tensao);
  tuEmpurrar("temp",G.temp_c); tuEmpurrar("watts",G.watts);
  tuEmpurrar("fan",fan?fan.nivel_pct:G.fan_pct);
  tuEmpurrar("vram",G.vram_total?G.vram_usada/G.vram_total*100:null);
  desenhar($("tu-g-clock"),[tuSeries.clock]);
  desenhar($("tu-g-tensao"),[tuSeries.tensao]);
  desenhar($("tu-g-temp"),[tuSeries.temp],110);
  desenhar($("tu-g-watts"),[tuSeries.watts]);
  desenhar($("tu-g-fan"),[tuSeries.fan],100);
  desenhar($("tu-g-vram"),[tuSeries.vram],100);
  tuDesenharCurva(); tuDesenharFan();
}
window.__tuning=function(m){
  if(m.tipo==="vivo"){
    tuVivo={tensao_mv:m.tensao_mv,fans:m.fans||[]};
    if($("pg-tuning").classList.contains("ativa")) tuMonitoramento();
    return;
  }
  tuEstado=m.estado; tuConfig=m.config;
  const E=tuEstado;
  $("tu-gpu").textContent=E.disponivel?(E.gpu_nome||"GPU NVIDIA"):"sem GPU NVIDIA";
  let estado="";
  if(!E.disponivel) estado=(E.motivo||"sem GPU NVIDIA")+
    "\nEsta página só controla GPU NVIDIA; neste PC ela fica só de leitura honesta.";
  else{
    estado=(E.driver?"Driver "+E.driver+" · ":"")+
      E.curva.length+" pontos da curva VF · "+E.fans.length+" fan(s) da GPU"+
      (E.tensao_mv?" · tensão atual "+E.tensao_mv+" mV":" · tensão: sem leitura");
    if(E.fans&&E.fans.length) estado+="\n"+E.fans.map(f=>
      "Fan "+f.id+": "+
      (f.nivel_pct!==null&&f.nivel_pct!==undefined?f.nivel_pct+"% medido":"sem leitura")+
      (f.nivel_controle_pct!==null&&f.nivel_controle_pct!==undefined
        ?" · controle pedido "+f.nivel_controle_pct+"%":"")+
      (f.rpm!==null&&f.rpm!==undefined?" · "+f.rpm+" RPM":"")+
      (f.min_pct!==null&&f.min_pct!==undefined&&
       f.max_pct!==null&&f.max_pct!==undefined
        ?" · faixa "+f.min_pct+"–"+f.max_pct+"%":"")+
      (f.manual?" · manual":" · automático")).join("\n");
    if(E.fan_faixa_pct) estado+="\nFaixa agregada dos fans: "+
      E.fan_faixa_pct[0]+"–"+E.fan_faixa_pct[1]+"%";
  }
  // Avisos sempre visíveis, disponível ou não: é neles que
  // mora o motivo de cada controle desabilitado.
  if(E.avisos&&E.avisos.length) estado+="\n⚠ "+E.avisos.join("\n⚠ ");
  $("tu-estado").textContent=estado;
  tuAtualizarBotoes();
  if(m.resultado&&m.resultado.linhas){
    const cabecalho=!m.resultado.linhas.length
      ?"Nada para aplicar nesta vez."
      :m.resultado.tudo_ok
        ?"✓ Tudo aplicado e relido da placa."
        :"✗ Aplicação parcial — nem tudo foi aceito; ver as linhas abaixo.";
    $("tu-resultado").textContent=cabecalho+"\n"+m.resultado.linhas.map(l=>
      (l.erro?"✗ ":"✓ ")+l.funcao+": pedido "+l.pedido+
      (l.erro?" — "+l.erro:" → aceito "+l.aceito)).join("\n");
    // Só limpa a edição da curva se tudo entrou; parcial
    // mantém os pontos para corrigir e tentar de novo.
    if(m.resultado.tudo_ok) tuEditados={};
  }
  if(tuConfig){
    $("tu-manter-fechar").checked=!!tuConfig.manter_ao_fechar;
    $("tu-aplicar-abrir").value=
      tuConfig.aplicar_ao_abrir===null||tuConfig.aplicar_ao_abrir===undefined
        ?"":String(tuConfig.aplicar_ao_abrir);
  }
  tuMontarSliders(); tuMontarPerfis();
  tuDesenharCurva(); tuInfoCurva(); tuDesenharFan(); tuMonitoramento();
};

window.addEventListener("resize", ()=>{ desenharTudo(); tuDesenharCurva(); tuDesenharFan(); });
enviar({cmd:"pronto"});
</script>
</body>
</html>
"##;
