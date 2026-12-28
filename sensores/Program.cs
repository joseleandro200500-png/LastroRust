// LastroSensores 0.5.1 — componente elevado do Lastro Rust.
//
// Código próprio (Muse, para o Leandro). Dois
// trabalhos independentes no mesmo processo (um UAC só):
//  - sensores completos: quem lê o hardware é a
//    LibreHardwareMonitorLib 0.9.6 (MPL-2.0, sem modificação),
//    com o driver oficial PawnIO quando instalado;
//  - overlay tipo RivaTuner: quem mede os quadros é o PresentMon
//    oficial da Intel 2.6.1 (MIT, binário sem modificação, hash e
//    assinatura conferidos pelo app antes), lendo eventos ETW
//    fora do processo do jogo — sem injeção, sem hook, sem
//    limitador de FPS. Este sidecar só repassa os quadros
//    validados em lotes pelo pipe.
// Este processo só sobe quando o Leandro clica em ativar e aprova
// o UAC; conversa com o app Rust por dois pipes locais síncronos
// separados por direção (dados: este processo escreve, app lê;
// comandos: app escreve, este processo lê — 0.3.4, depois de o
// pipe único overlapped falhar no notebook), com token de sessão,
// e morre junto com o app (pipe fechado ou pai morto),
// levando o PresentMon e a sessão ETW junto. Leitura é o padrão;
// escrita só nos controles de fan (0.4.0): o quadro expõe os
// sensores "Control" do motor e os comandos fan/fan-auto/
// fan-auto-todos aplicam SetSoftware/SetDefault somente neles,
// com failsafe térmico (95/90 °C) e restauração ao automático
// ao parar, desligar/reiniciar sensores, fechar o pipe de
// comandos ou o pai morrer. Se este processo for morto à força,
// o último percentual pode ficar até reiniciar/reabrir e clicar
// Automático — limite declarado na página Fans.

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Threading;
using LibreHardwareMonitor.Hardware;

namespace LastroSensores
{
    internal static class Program
    {
        private static string _logPath;
        private static volatile bool _parar;
        private static volatile bool _querSensores;
        private static volatile bool _querOverlay;
        private static volatile bool _reiniciarSensores;
        private static volatile bool _reiniciarOverlay;
        // PID do jogo-alvo informado pelo app (0 = nenhum): só os
        // quadros dele são repassados; o resto vira resumo de
        // candidatos 1x/s. Sem isso, o PresentMon capturando todos
        // os processos inundava o pipe único e o quadro de sensores
        // ficava atrás da fila (bug da 0.3.0 no PC do Leandro).
        private static volatile int _alvoPid;
        private static string _presentmonPath;
        private static int _pai;
        private static readonly object _cadeadoLog = new object();
        private static readonly object _cadeadoPipe = new object();
        private static StreamWriter _escritor;
        private static volatile string _etapa = "iniciando";
        private static volatile string _atualizandoNome;
        // Registro vivo dos controles de fan (0.4.0), refeito a
        // cada ciclo a partir das categorias não quarentenadas.
        // Toda escrita no hardware (SetSoftware/SetDefault) passa
        // por _cadeadoFans; comando com id fora da lista viva é
        // recusado sem tocar em nada.
        private static readonly object _cadeadoFans = new object();
        private static readonly Dictionary<string, ControleFan>
            _controles = new Dictionary<string, ControleFan>();
        private static bool _controlesLogados;

        private sealed class ControleFan
        {
            public string Id;
            public string Nome;
            public string HardwareNome;
            public string HardwareId;
            public string TipoHardware;
            public ISensor Sensor;
            // Percentual manual comandado por nós (null = auto).
            public double? Escolhido;
            public bool Failsafe;
        }
        private static long _atualizandoDesdeMs;
        private static readonly Stopwatch _relogio = Stopwatch.StartNew();

        private static void Log(string mensagem)
        {
            LogComTag("sensores", mensagem);
        }

        private static void LogOverlay(string mensagem)
        {
            LogComTag("overlay", mensagem);
        }

        private static void LogComTag(string tag, string mensagem)
        {
            try
            {
                if (string.IsNullOrEmpty(_logPath)) return;
                string linha = "[" + DateTime.Now.ToString("dd/MM/yyyy HH:mm:ss") +
                               "] [" + tag + "] (+" +
                               _relogio.Elapsed.TotalSeconds.ToString("0.0",
                                   CultureInfo.InvariantCulture) +
                               "s) " + mensagem + Environment.NewLine;
                lock (_cadeadoLog)
                {
                    File.AppendAllText(_logPath, linha, Encoding.UTF8);
                }
            }
            catch
            {
                // Log é melhor esforço; nunca derruba a leitura.
            }
        }

        // Escrita no pipe com prioridade (correção da 0.3.1): uma
        // thread escritora própria é a única que escreve. Mensagens
        // de sensores/estado/overlay são prioridade alta e nunca
        // esperam atrás de quadros do overlay; quadros ficam numa
        // fila baixa limitada (descarta o mais velho sob pressão).
        // Antes, quem escrevia segurava o lock durante o WriteLine
        // bloqueante: um lote gigante de quadros travava a thread
        // de sensores no lock e os quadros de sensores paravam.
        private static readonly Queue<string> _filaAlta =
            new Queue<string>();
        private static readonly List<string> _filaQuadros =
            new List<string>();
        private const int MAX_FILA_QUADROS = 2000;
        private const int MAX_LOTE_QUADROS = 500;

        private static void Enviar(string linha)
        {
            lock (_cadeadoPipe)
            {
                // Teto de segurança: estado repetido não acumula.
                if (_filaAlta.Count >= 128) _filaAlta.Dequeue();
                _filaAlta.Enqueue(linha);
                Monitor.PulseAll(_cadeadoPipe);
            }
        }

        private static void EnviarQuadros(List<string> quadros)
        {
            lock (_cadeadoPipe)
            {
                _filaQuadros.AddRange(quadros);
                if (_filaQuadros.Count > MAX_FILA_QUADROS)
                {
                    int excesso = _filaQuadros.Count - MAX_FILA_QUADROS;
                    _filaQuadros.RemoveRange(0, excesso);
                    _quadrosDescartados += excesso;
                }
                Monitor.PulseAll(_cadeadoPipe);
            }
        }

        private static void LacoEscritor()
        {
            while (!_parar)
            {
                string linha = null;
                lock (_cadeadoPipe)
                {
                    while (!_parar && _filaAlta.Count == 0 &&
                           _filaQuadros.Count == 0)
                    {
                        Monitor.Wait(_cadeadoPipe, 500);
                    }
                    if (_filaAlta.Count > 0)
                    {
                        linha = _filaAlta.Dequeue();
                    }
                    else if (_filaQuadros.Count > 0)
                    {
                        int quantidade = Math.Min(MAX_LOTE_QUADROS,
                                                  _filaQuadros.Count);
                        var sb = new StringBuilder();
                        sb.Append("{\"tipo\":\"quadros\",\"quadros\":[");
                        for (int i = 0; i < quantidade; i++)
                        {
                            if (i > 0) sb.Append(',');
                            sb.Append(_filaQuadros[i]);
                        }
                        sb.Append("]}");
                        _filaQuadros.RemoveRange(0, quantidade);
                        linha = sb.ToString();
                    }
                }
                if (linha == null) continue;
                try
                {
                    if (_escritor != null) _escritor.WriteLine(linha);
                }
                catch
                {
                    // Pipe quebrou: encerra tudo (o app mostra o erro).
                    _parar = true;
                    return;
                }
            }
        }

        private static void DefinirEtapa(string etapa)
        {
            _etapa = etapa;
            Log(etapa);
        }

        private static int Main(string[] args)
        {
            string pipeDados = null, pipeComandos = null, token = null;
            for (int i = 0; i + 1 < args.Length; i += 2)
            {
                if (args[i] == "--pipe-dados") pipeDados = args[i + 1];
                else if (args[i] == "--pipe-comandos") pipeComandos = args[i + 1];
                else if (args[i] == "--token") token = args[i + 1];
                else if (args[i] == "--pai") int.TryParse(args[i + 1], out _pai);
                else if (args[i] == "--log") _logPath = args[i + 1];
                else if (args[i] == "--sensores") _querSensores = args[i + 1] == "1";
                else if (args[i] == "--overlay") _querOverlay = args[i + 1] == "1";
                else if (args[i] == "--presentmon") _presentmonPath = args[i + 1];
            }
            if (string.IsNullOrEmpty(pipeDados) ||
                string.IsNullOrEmpty(pipeComandos) ||
                string.IsNullOrEmpty(token) || _pai <= 0)
            {
                return 2;
            }

            Log("componente elevado iniciado (pai=" + _pai +
                ", sensores=" + _querSensores + ", overlay=" + _querOverlay + ")");
            try
            {
                // Dois pipes síncronos por direção (0.3.4): dados
                // só escreve, comandos só lê. Conecta nos dois
                // antes de se apresentar.
                using (var dados = new NamedPipeClientStream(
                           ".", pipeDados, PipeDirection.Out,
                           PipeOptions.None))
                using (var comandos = new NamedPipeClientStream(
                           ".", pipeComandos, PipeDirection.In,
                           PipeOptions.None))
                {
                    dados.Connect(15000);
                    comandos.Connect(15000);
                    var leitor = new StreamReader(comandos, Encoding.UTF8);
                    _escritor = new StreamWriter(dados, new UTF8Encoding(false));
                    _escritor.AutoFlush = true;
                    var threadEscritor = new Thread(LacoEscritor);
                    threadEscritor.IsBackground = true;
                    threadEscritor.Start();
                    DefinirEtapa("conectado aos pipes do Lastro Rust (dados+comandos)");

                    Enviar(
                        "{\"tipo\":\"ola\",\"token\":" + JsonTexto(token) +
                        ",\"versao\":\"0.5.1\",\"pid\":" +
                        Process.GetCurrentProcess().Id + "}");

                    // Comandos do app numa thread própria: parar e
                    // ligar/desligar cada desejo sem reiniciar.
                    var threadComandos = new Thread(() =>
                    {
                        try
                        {
                            string linha;
                            while ((linha = leitor.ReadLine()) != null)
                            {
                                if (linha.Length > 4096) continue;
                                if (linha.IndexOf("\"parar\"",
                                        StringComparison.Ordinal) >= 0)
                                {
                                    RestaurarTodosFans(
                                        "comando parar do app");
                                    _parar = true;
                                    return;
                                }
                                // Fans (0.4.0) antes dos desejos:
                                // "fan-auto-todos" contém "fan-auto".
                                if (linha.IndexOf("fan-auto-todos",
                                        StringComparison.Ordinal) >= 0)
                                {
                                    int restaurados = RestaurarTodosFans(
                                        "pedido da página Fans");
                                    if (restaurados == 0)
                                    {
                                        EnviarFan(true,
                                            "Nenhum fan estava em " +
                                            "manual; todos no " +
                                            "automático.");
                                    }
                                    continue;
                                }
                                if (linha.IndexOf("fan-auto",
                                        StringComparison.Ordinal) >= 0)
                                {
                                    AplicarFanAuto(
                                        ExtrairTextoJson(linha, "id"));
                                    continue;
                                }
                                if (linha.IndexOf("\"fan\"",
                                        StringComparison.Ordinal) >= 0)
                                {
                                    double percentual;
                                    if (ExtrairNumeroJson(linha,
                                            "percentual", out percentual))
                                    {
                                        AplicarFan(
                                            ExtrairTextoJson(linha, "id"),
                                            percentual);
                                    }
                                    else
                                    {
                                        EnviarFan(false,
                                            "comando de fan sem " +
                                            "percentual válido; nada " +
                                            "foi alterado.");
                                    }
                                    continue;
                                }
                                bool ligado = linha.IndexOf("\"ligado\":true",
                                    StringComparison.Ordinal) >= 0;
                                if (linha.IndexOf("reiniciar_sensores",
                                        StringComparison.Ordinal) >= 0)
                                {
                                    RestaurarTodosFans(
                                        "reinício dos sensores");
                                    _reiniciarSensores = true;
                                    Log("comando: reiniciar só os sensores");
                                }
                                else if (linha.IndexOf("reiniciar_overlay",
                                             StringComparison.Ordinal) >= 0)
                                {
                                    _reiniciarOverlay = true;
                                    LogOverlay("comando: reiniciar só o overlay");
                                }
                                else if (linha.IndexOf("\"alvo\"",
                                             StringComparison.Ordinal) >= 0)
                                {
                                    int pid = ExtrairPid(linha);
                                    if (pid != _alvoPid)
                                    {
                                        _alvoPid = pid;
                                        LogOverlay("alvo do overlay agora é pid " +
                                                   pid);
                                    }
                                }
                                else if (linha.IndexOf("\"sensores\"",
                                        StringComparison.Ordinal) >= 0)
                                {
                                    if (!ligado)
                                    {
                                        RestaurarTodosFans(
                                            "sensores desligados");
                                    }
                                    _querSensores = ligado;
                                    Log("comando: sensores=" + ligado);
                                }
                                else if (linha.IndexOf("\"overlay\"",
                                             StringComparison.Ordinal) >= 0)
                                {
                                    _querOverlay = ligado;
                                    LogOverlay("comando: overlay=" + ligado);
                                }
                            }
                        }
                        catch
                        {
                            // Pipe fechado = app fechou/desativou.
                        }
                        // Watchdog: sem pipe de comandos não há quem
                        // mande voltar ao automático depois — volta
                        // agora, antes de encerrar.
                        RestaurarTodosFans(
                            "pipe de comandos fechado");
                        _parar = true;
                    });
                    threadComandos.IsBackground = true;
                    threadComandos.Start();

                    // Thread de status: sinal de vida geral a cada
                    // 2 s, sempre. Ele NÃO renova o heartbeat dos
                    // sensores depois do primeiro quadro (esse vale
                    // sobre quadros de verdade) — serve para o app
                    // saber que o componente está vivo e distinguir
                    // "um canal parou" de "o componente sumiu".
                    // Também denuncia um Update() de hardware que
                    // esteja demorando demais, com nome e tempo.
                    var threadStatus = new Thread(() =>
                    {
                        string updateDenunciado = null;
                        while (!_parar)
                        {
                            try
                            {
                                Enviar("{\"tipo\":\"estado\",\"texto\":" +
                                    JsonTexto(_etapa + " (" +
                                        (long)_relogio.Elapsed.TotalSeconds +
                                        "s)") + "}");
                            }
                            catch
                            {
                                return;
                            }
                            string atualizando = _atualizandoNome;
                            if (atualizando != null)
                            {
                                double segundos =
                                    (_relogio.ElapsedMilliseconds -
                                     _atualizandoDesdeMs) / 1000.0;
                                if (segundos > 5.0 &&
                                    updateDenunciado != atualizando)
                                {
                                    updateDenunciado = atualizando;
                                    Log("Update de hardware demorando: " +
                                        atualizando + " há " +
                                        segundos.ToString("0.0",
                                            CultureInfo.InvariantCulture) +
                                        "s (sensores podem atrasar; " +
                                        "overlay não depende disso)");
                                }
                            }
                            else
                            {
                                updateDenunciado = null;
                            }
                            for (int i = 0; i < 20 && !_parar; i++)
                                Thread.Sleep(100);
                        }
                    });
                    threadStatus.IsBackground = true;
                    threadStatus.Start();

                    var threadSensores = new Thread(LacoSensores);
                    threadSensores.IsBackground = true;
                    threadSensores.Start();

                    var threadOverlay = new Thread(LacoOverlay);
                    threadOverlay.IsBackground = true;
                    threadOverlay.Start();

                    // Principal: espera parar ou o pai sumir.
                    while (!_parar)
                    {
                        if (!PaiVivo(_pai))
                        {
                            Log("processo pai sumiu; encerrando");
                            break;
                        }
                        Thread.Sleep(400);
                    }
                    _parar = true;
                    RestaurarTodosFans("encerrando o componente");
                    // Dá tempo de o overlay matar o PresentMon e
                    // encerrar a sessão ETW antes de sair.
                    threadOverlay.Join(8000);
                    threadSensores.Join(3000);
                }
                Log("componente elevado encerrado");
                return 0;
            }
            catch (Exception ex)
            {
                Log("ERRO no componente na etapa \"" + _etapa + "\": " +
                    ex.GetType().Name + ": " + ex.Message);
                return 3;
            }
        }

        // {"cmd":"alvo","pid":1234} -> 1234 (0 se não achar).
        private static int ExtrairPid(string linha)
        {
            int i = linha.IndexOf("\"pid\"", StringComparison.Ordinal);
            if (i < 0) return 0;
            i = linha.IndexOf(':', i);
            if (i < 0) return 0;
            i++;
            while (i < linha.Length && linha[i] == ' ') i++;
            int inicio = i;
            while (i < linha.Length && char.IsDigit(linha[i])) i++;
            int pid;
            if (i == inicio ||
                !int.TryParse(linha.Substring(inicio, i - inicio), out pid))
                return 0;
            return pid;
        }

        private static bool PaiVivo(int pid)
        {
            try
            {
                using (Process.GetProcessById(pid))
                {
                    return true;
                }
            }
            catch
            {
                return false;
            }
        }

        // ---------------- Sensores completos ----------------

        private static void LacoSensores()
        {
            while (!_parar)
            {
                if (!_querSensores)
                {
                    Thread.Sleep(200);
                    continue;
                }
                try
                {
                    LerSensores();
                }
                catch (Exception ex)
                {
                    Log("ERRO nos sensores na etapa \"" + _etapa + "\": " +
                        ex.GetType().Name + ": " + ex.Message);
                    // Espera um pouco antes de tentar de novo; o app
                    // tem o prazo de abertura e mostra o erro.
                    for (int i = 0; i < 50 && !_parar && _querSensores; i++)
                        Thread.Sleep(100);
                }
            }
        }

        private static void LerSensores()
        {
            // PSU/bateria desligados de proposito (declarado no
            // Sobre/LEIA-ME): sao fonte comum de lentidao na
            // abertura e nao sao o foco; CPU, placa-mae, GPU,
            // memoria, discos e controladores continuam.
            var computador = new Computer
            {
                IsCpuEnabled = true,
                IsMotherboardEnabled = true,
                IsGpuEnabled = true,
                IsMemoryEnabled = true,
                IsStorageEnabled = true,
                IsControllerEnabled = true,
                IsPsuEnabled = false,
                IsBatteryEnabled = false,
                IsNetworkEnabled = false,
                IsPowerMonitorEnabled = false
            };
            DefinirEtapa("abrindo o motor de sensores " +
                "(CPU, placa-mae, GPU, memoria, discos, controladores)");
            computador.Open();
            DefinirEtapa("motor aberto; primeiro quadro a caminho");
            // Categorias de topo na ordem de leitura: o essencial
            // (CPU, placa-mãe, GPU, memória) primeiro; Storage e
            // controladores por último. Cada categoria atualiza em
            // thread própria com limite de tempo (0.3.2): no
            // notebook do Leandro o primeiro Accept/Update inteiro
            // pendurou até o teto de 90 s sem nenhum quadro —
            // algum hardware (suspeitos: Storage/SMART, controlador,
            // EC, SPD) não responde. Agora quem pendura entra em
            // quarentena na sessão e o resto entrega quadro parcial.
            var categorias = new List<CategoriaSensores>();
            foreach (IHardware hardware in computador.Hardware)
                categorias.Add(new CategoriaSensores(hardware));
            categorias.Sort((a, b) =>
            {
                int pa = PrioridadeCategoria(a.Tipo);
                int pb = PrioridadeCategoria(b.Tipo);
                return pa != pb ? pa.CompareTo(pb)
                                : a.Ordem.CompareTo(b.Ordem);
            });
            foreach (CategoriaSensores categoria in categorias)
            {
                Log("categoria aberta: " + categoria.Tipo +
                    " — " + categoria.Nome);
                categoria.IniciarThread();
            }

            lock (_cadeadoFans) { _controlesLogados = false; }
            long sequencia = 0;
            long ultimoQuadroMs = _relogio.ElapsedMilliseconds;
            long ultimoResumoMs = ultimoQuadroMs;
            try
            {
                while (!_parar && _querSensores)
                {
                    if (!PaiVivo(_pai))
                    {
                        Log("processo pai sumiu; encerrando sensores");
                        _parar = true;
                        break;
                    }
                    if (_reiniciarSensores)
                    {
                        // Reinício só dos sensores (pedido do app
                        // quando o heartbeat expira): fecha e reabre
                        // o motor sem tocar no overlay/PresentMon.
                        _reiniciarSensores = false;
                        Log("reiniciando só o motor de sensores");
                        break;
                    }
                    bool primeiraLeitura = sequencia == 0;
                    if (primeiraLeitura)
                        DefinirEtapa("primeira leitura dos sensores");
                    long inicioCiclo = _relogio.ElapsedMilliseconds;
                    AtualizarCategorias(categorias, primeiraLeitura);
                    // Fans (0.4.0): registro vivo dos controles e
                    // failsafe térmico a cada ciclo, antes do
                    // quadro (a página já vê o estado novo).
                    ColetarControles(categorias);
                    AvaliarFailsafeFans(categorias);
                    long updateMs =
                        _relogio.ElapsedMilliseconds - inicioCiclo;
                    sequencia++;
                    Enviar(QuadroJson(categorias, sequencia));
                    long agoraMs = _relogio.ElapsedMilliseconds;
                    if (updateMs > 2000)
                    {
                        Log("ciclo de sensores lento: Update levou " +
                            (updateMs / 1000.0).ToString("0.0",
                                CultureInfo.InvariantCulture) + "s");
                    }
                    if (agoraMs - ultimoResumoMs >= 30000)
                    {
                        ultimoResumoMs = agoraMs;
                        Log("ritmo sensores: quadro seq " + sequencia +
                            " enviado; anterior há " +
                            ((agoraMs - ultimoQuadroMs) / 1000.0)
                                .ToString("0.0",
                                    CultureInfo.InvariantCulture) + "s");
                    }
                    ultimoQuadroMs = agoraMs;
                    if (sequencia == 1)
                    {
                        _etapa = "lendo os sensores";
                        Log("primeiro quadro enviado");
                    }
                    // Espera 1 s em fatias, para responder ao
                    // "parar"/desligar sem demora.
                    for (int i = 0; i < 10 && !_parar && _querSensores; i++)
                        Thread.Sleep(100);
                }
            }
            finally
            {
                // Sair do motor (desligar, reiniciar, parar, pai
                // morto) nunca deixa fan em manual: restaura antes
                // de fechar, mesmo com categoria pendurada (a
                // escrita é no controle, não no Update travado).
                RestaurarTodosFans("fechando o motor de sensores");
                bool algumaPendurada = false;
                foreach (CategoriaSensores categoria in categorias)
                {
                    categoria.Encerrar();
                    if (categoria.Atualizando) algumaPendurada = true;
                }
                if (algumaPendurada)
                {
                    // Fechar o motor com um Update pendurado pode
                    // travar esta thread para sempre e impedir
                    // religar os sensores; melhor vazar o motor
                    // (morre com o processo) e seguir.
                    Log("motor de sensores NÃO fechado: há categoria " +
                        "pendurada em quarentena; ela morre com o " +
                        "componente");
                }
                else
                {
                    try { computador.Close(); } catch { }
                    Log("motor de sensores fechado");
                }
            }
        }

        // Limites do Update por categoria: generoso na primeira
        // leitura (JIT/SPD/SMART acordando), curto nas seguintes.
        private const int LIMITE_UPDATE_PRIMEIRA_MS = 10000;
        private const int LIMITE_UPDATE_MS = 5000;

        private static int PrioridadeCategoria(string tipo)
        {
            if (tipo == "Cpu") return 0;
            if (tipo == "Motherboard" || tipo == "SuperIO") return 1;
            if (tipo.StartsWith("Gpu", StringComparison.Ordinal)) return 2;
            if (tipo == "Memory") return 3;
            if (tipo == "Storage") return 6;
            if (tipo == "Cooler" || tipo == "EmbeddedController")
                return 7;
            return 4;
        }

        private static void AtualizarCategorias(
            List<CategoriaSensores> categorias, bool primeiraLeitura)
        {
            int limiteMs = primeiraLeitura
                ? LIMITE_UPDATE_PRIMEIRA_MS : LIMITE_UPDATE_MS;
            foreach (CategoriaSensores categoria in categorias)
            {
                if (_parar || !_querSensores) return;
                if (categoria.Quarentena) continue;
                string nome = categoria.Tipo + " — " + categoria.Nome;
                _atualizandoNome = nome;
                _atualizandoDesdeMs = _relogio.ElapsedMilliseconds;
                if (primeiraLeitura)
                {
                    // Etapa visível na página (sem logar cada uma
                    // duas vezes): mostra onde a abertura está.
                    _etapa = "primeira leitura: " + nome;
                    Log("primeira leitura: atualizando " + nome + "…");
                }
                long levouMs;
                bool respondeu =
                    categoria.AtualizarComLimite(limiteMs, out levouMs);
                _atualizandoNome = null;
                if (respondeu)
                {
                    if (primeiraLeitura)
                    {
                        Log("primeira leitura: " + nome +
                            " respondeu em " + levouMs + " ms");
                    }
                    else if (levouMs > 2000)
                    {
                        Log("Update lento: " + nome + " levou " +
                            (levouMs / 1000.0).ToString("0.0",
                                CultureInfo.InvariantCulture) + "s");
                    }
                }
                else
                {
                    categoria.Quarentena = true;
                    Log("QUARENTENA: " + nome + " não respondeu em " +
                        (limiteMs / 1000) + "s e foi pulada nesta " +
                        "sessão; o resto dos sensores segue normal");
                }
            }
            if (primeiraLeitura) _etapa = "primeira leitura dos sensores";
        }

        private static void AtualizarRecursivo(IHardware hardware)
        {
            try { hardware.Update(); } catch { }
            foreach (IHardware filho in hardware.SubHardware)
                AtualizarRecursivo(filho);
        }

        // Uma categoria de topo (com sub-hardware) e sua thread
        // própria de Update. Se o Update pendurar, a thread fica
        // pendurada (background, morre com o processo), a
        // categoria entra em quarentena e nenhuma thread nova é
        // criada para ela nos ciclos seguintes: no máximo uma
        // thread pendurada por categoria.
        private sealed class CategoriaSensores
        {
            private static int _proximaOrdem;
            public readonly IHardware Hardware;
            public readonly string Nome;
            public readonly string Tipo;
            public readonly int Ordem;
            public volatile bool Quarentena;
            public volatile bool Atualizando;
            private volatile bool _encerrada;
            private readonly ManualResetEventSlim _pedido =
                new ManualResetEventSlim(false);
            private readonly ManualResetEventSlim _pronto =
                new ManualResetEventSlim(true);

            public CategoriaSensores(IHardware hardware)
            {
                Hardware = hardware;
                Nome = hardware.Name;
                Tipo = hardware.HardwareType.ToString();
                Ordem = Interlocked.Increment(ref _proximaOrdem);
            }

            public void IniciarThread()
            {
                var thread = new Thread(Laco)
                {
                    IsBackground = true,
                    Name = "sensores-" + Tipo
                };
                thread.Start();
            }

            private void Laco()
            {
                while (!_parar && !_encerrada)
                {
                    _pedido.Wait(500);
                    if (_parar || _encerrada) return;
                    if (!_pedido.IsSet) continue;
                    _pedido.Reset();
                    Atualizando = true;
                    AtualizarRecursivo(Hardware);
                    Atualizando = false;
                    _pronto.Set();
                }
            }

            public bool AtualizarComLimite(int limiteMs, out long levouMs)
            {
                _pronto.Reset();
                long inicio = _relogio.ElapsedMilliseconds;
                _pedido.Set();
                bool respondeu = _pronto.Wait(limiteMs);
                levouMs = _relogio.ElapsedMilliseconds - inicio;
                return respondeu;
            }

            public void Encerrar()
            {
                _encerrada = true;
                _pedido.Set();
            }
        }

        private static string QuadroJson(
            List<CategoriaSensores> categorias, long sequencia)
        {
            var sb = new StringBuilder();
            sb.Append("{\"tipo\":\"sensores\",\"seq\":").Append(sequencia)
              .Append(",\"hardware\":[");
            bool primeiro = true;
            foreach (CategoriaSensores categoria in categorias)
            {
                // Quarentenada fica fora do quadro (nada de valor
                // velho disfarçado de leitura) e é nomeada em
                // "puladas" para a página avisar.
                if (categoria.Quarentena) continue;
                EscreverHardware(sb, categoria.Hardware, ref primeiro);
            }
            sb.Append("],\"puladas\":[");
            bool primeiraPulada = true;
            foreach (CategoriaSensores categoria in categorias)
            {
                if (!categoria.Quarentena) continue;
                if (!primeiraPulada) sb.Append(',');
                primeiraPulada = false;
                sb.Append("{\"nome\":").Append(JsonTexto(categoria.Nome))
                  .Append(",\"tipo\":").Append(JsonTexto(categoria.Tipo))
                  .Append('}');
            }
            sb.Append("],\"controles\":[");
            lock (_cadeadoFans)
            {
                bool primeiroControle = true;
                foreach (ControleFan controle in _controles.Values)
                {
                    if (!primeiroControle) sb.Append(',');
                    primeiroControle = false;
                    string modo = "indefinido";
                    float? min = null, max = null;
                    try
                    {
                        if (controle.Sensor.Control != null)
                        {
                            string modoMotor = controle.Sensor.Control
                                .ControlMode.ToString();
                            if (modoMotor == "Default") modo = "automatico";
                            else if (modoMotor == "Software") modo = "manual";
                            min = controle.Sensor.Control.MinSoftwareValue;
                            max = controle.Sensor.Control.MaxSoftwareValue;
                        }
                    }
                    catch { }
                    sb.Append("{\"id\":").Append(JsonTexto(controle.Id))
                      .Append(",\"nome\":").Append(JsonTexto(controle.Nome))
                      .Append(",\"hardware\":")
                      .Append(JsonTexto(controle.HardwareNome))
                      .Append(",\"hardware_id\":")
                      .Append(JsonTexto(controle.HardwareId))
                      .Append(",\"tipo_hardware\":")
                      .Append(JsonTexto(controle.TipoHardware))
                      .Append(",\"percentual\":")
                      .Append(JsonNumero(controle.Sensor.Value))
                      .Append(",\"min\":").Append(JsonNumero(min))
                      .Append(",\"max\":").Append(JsonNumero(max))
                      .Append(",\"modo\":").Append(JsonTexto(modo))
                      .Append(",\"escolhido\":")
                      .Append(controle.Escolhido.HasValue
                          ? controle.Escolhido.Value.ToString("R",
                                CultureInfo.InvariantCulture)
                          : "null")
                      .Append(",\"failsafe\":")
                      .Append(controle.Failsafe ? "true" : "false")
                      .Append('}');
                }
            }
            sb.Append("]}");
            return sb.ToString();
        }

        private static void EscreverHardware(
            StringBuilder sb, IHardware hardware, ref bool primeiro)
        {
            // Só entra hardware com algum sensor legível. Sensor
            // "Control" não é leitura: vai na lista "controles" do
            // quadro (página Fans), não na árvore de sensores.
            var sensores = new List<ISensor>();
            foreach (ISensor sensor in hardware.Sensors)
            {
                if (sensor.SensorType != SensorType.Control)
                    sensores.Add(sensor);
            }
            if (sensores.Count > 0)
            {
                if (!primeiro) sb.Append(',');
                primeiro = false;
                sb.Append("{\"nome\":").Append(JsonTexto(hardware.Name))
                  .Append(",\"tipo\":").Append(JsonTexto(hardware.HardwareType.ToString()))
                  .Append(",\"id\":").Append(JsonTexto(hardware.Identifier.ToString()))
                  .Append(",\"sensores\":[");
                bool primeiroSensor = true;
                foreach (ISensor sensor in sensores)
                {
                    if (!primeiroSensor) sb.Append(',');
                    primeiroSensor = false;
                    sb.Append("{\"nome\":").Append(JsonTexto(sensor.Name))
                      .Append(",\"tipo\":").Append(JsonTexto(sensor.SensorType.ToString()))
                      .Append(",\"valor\":").Append(JsonNumero(sensor.Value))
                      .Append(",\"min\":").Append(JsonNumero(sensor.Min))
                      .Append(",\"max\":").Append(JsonNumero(sensor.Max))
                      .Append('}');
                }
                sb.Append("]}");
            }
            foreach (IHardware filho in hardware.SubHardware)
                EscreverHardware(sb, filho, ref primeiro);
        }


        // ---------------- Controle de fans (0.4.0) ----------------

        private static void EnviarFan(bool ok, string texto)
        {
            try
            {
                Enviar("{\"tipo\":\"fan\",\"estado\":\"" +
                       (ok ? "ok" : "erro") + "\",\"texto\":" +
                       JsonTexto(texto) + "}");
            }
            catch
            {
                // Pipe fechado; o log já registrou o que houve.
            }
        }

        // Refeito a cada ciclo: quem o motor expõe agora, fora das
        // categorias em quarentena. Preserva escolhido/failsafe
        // por id; controle que sumiu com manual ativo recebe
        // SetDefault antes de sair do registro.
        private static void ColetarControles(
            List<CategoriaSensores> categorias)
        {
            var vistos = new HashSet<string>();
            lock (_cadeadoFans)
            {
                foreach (CategoriaSensores categoria in categorias)
                {
                    if (categoria.Quarentena) continue;
                    ColetarControlesRecursivo(categoria.Hardware, vistos);
                }
                var sumidos = new List<string>();
                foreach (string id in _controles.Keys)
                {
                    if (!vistos.Contains(id)) sumidos.Add(id);
                }
                foreach (string id in sumidos)
                {
                    ControleFan controle = _controles[id];
                    if (controle.Escolhido.HasValue)
                    {
                        try
                        {
                            controle.Sensor.Control.SetDefault();
                            Log("fan " + controle.Nome + " (" + id +
                                ") sumiu do motor; restaurado ao " +
                                "automático antes de sair do registro");
                        }
                        catch (Exception ex)
                        {
                            Log("fan " + controle.Nome + " (" + id +
                                ") sumiu e o SetDefault falhou: " +
                                ex.Message);
                        }
                    }
                    _controles.Remove(id);
                }
                if (!_controlesLogados)
                {
                    _controlesLogados = true;
                    if (_controles.Count == 0)
                    {
                        Log("controles de fan expostos: nenhum neste " +
                            "PC (a página Fans diz isso honestamente)");
                    }
                    else
                    {
                        var nomes = new List<string>();
                        foreach (ControleFan controle in _controles.Values)
                        {
                            nomes.Add(controle.Nome + " [" +
                                      controle.HardwareNome + "]");
                        }
                        Log("controles de fan expostos: " +
                            _controles.Count + " — " +
                            string.Join(", ", nomes.ToArray()));
                    }
                }
            }
        }

        private static void ColetarControlesRecursivo(
            IHardware hardware, HashSet<string> vistos)
        {
            foreach (ISensor sensor in hardware.Sensors)
            {
                if (sensor.SensorType != SensorType.Control) continue;
                if (sensor.Control == null) continue;
                string id = hardware.Identifier.ToString() + "|" +
                            sensor.Identifier.ToString();
                vistos.Add(id);
                ControleFan controle;
                if (!_controles.TryGetValue(id, out controle))
                {
                    controle = new ControleFan { Id = id };
                    _controles[id] = controle;
                }
                controle.Nome = sensor.Name;
                controle.HardwareNome = hardware.Name;
                controle.HardwareId = hardware.Identifier.ToString();
                controle.TipoHardware = hardware.HardwareType.ToString();
                controle.Sensor = sensor;
            }
            foreach (IHardware filho in hardware.SubHardware)
                ColetarControlesRecursivo(filho, vistos);
        }

        private static void AplicarFan(string id, double percentual)
        {
            lock (_cadeadoFans)
            {
                if (double.IsNaN(percentual) ||
                    double.IsInfinity(percentual) ||
                    percentual < 0.0 || percentual > 100.0)
                {
                    Log("fan: percentual recusado (" + percentual +
                        ") para id " + id);
                    EnviarFan(false,
                        "Percentual inválido; nenhum fan foi alterado.");
                    return;
                }
                ControleFan controle;
                if (string.IsNullOrEmpty(id) ||
                    !_controles.TryGetValue(id, out controle))
                {
                    Log("fan: id fora da lista viva recusado: " + id);
                    EnviarFan(false,
                        "Esse controle de fan não está exposto neste " +
                        "PC agora; nada foi alterado. Ative os " +
                        "sensores e confira a página Fans.");
                    return;
                }
                try
                {
                    controle.Sensor.Control.SetSoftware(
                        (float)percentual);
                    controle.Escolhido = percentual;
                    controle.Failsafe = false;
                    Log("fan aplicado: " + controle.Nome + " [" +
                        controle.HardwareNome + "] (" + id + ") em " +
                        percentual.ToString("0",
                            CultureInfo.InvariantCulture) +
                        "% manual");
                    EnviarFan(true,
                        controle.Nome + " (" + controle.HardwareNome +
                        ") em " + percentual.ToString("0",
                            CultureInfo.InvariantCulture) +
                        "% (manual). O RPM ao vivo está na página Fans.");
                }
                catch (Exception ex)
                {
                    Log("fan: SetSoftware falhou em " + controle.Nome +
                        " (" + id + "): " + ex.GetType().Name + ": " +
                        ex.Message);
                    EnviarFan(false,
                        "O motor recusou comandar " + controle.Nome +
                        " (" + ex.Message + "). Nada foi alterado " +
                        "neste fan.");
                }
            }
        }

        private static void AplicarFanAuto(string id)
        {
            lock (_cadeadoFans)
            {
                ControleFan controle;
                if (string.IsNullOrEmpty(id) ||
                    !_controles.TryGetValue(id, out controle))
                {
                    Log("fan-auto: id fora da lista viva recusado: " + id);
                    EnviarFan(false,
                        "Esse controle de fan não está exposto neste " +
                        "PC agora; nada foi alterado.");
                    return;
                }
                try
                {
                    controle.Sensor.Control.SetDefault();
                    controle.Escolhido = null;
                    controle.Failsafe = false;
                    Log("fan restaurado ao automático: " +
                        controle.Nome + " [" + controle.HardwareNome +
                        "] (" + id + ")");
                    EnviarFan(true,
                        controle.Nome + " (" + controle.HardwareNome +
                        ") voltou ao automático.");
                }
                catch (Exception ex)
                {
                    Log("fan-auto: SetDefault falhou em " +
                        controle.Nome + " (" + id + "): " +
                        ex.GetType().Name + ": " + ex.Message);
                    EnviarFan(false,
                        "O motor recusou devolver " + controle.Nome +
                        " ao automático (" + ex.Message + ").");
                }
            }
        }

        // Restaura todos os fans que NÓS comandamos. Idempotente e
        // chamado em todo caminho de saída (parar, desligar ou
        // reiniciar sensores, pipe de comandos fechado, pai morto,
        // fechar o motor). Devolve quantos estavam em manual.
        private static int RestaurarTodosFans(string motivo)
        {
            lock (_cadeadoFans)
            {
                int restaurados = 0;
                foreach (ControleFan controle in _controles.Values)
                {
                    if (!controle.Escolhido.HasValue) continue;
                    try
                    {
                        controle.Sensor.Control.SetDefault();
                        Log("fan restaurado ao automático: " +
                            controle.Nome + " [" +
                            controle.HardwareNome + "] (" +
                            controle.Id + ") — " + motivo);
                        restaurados++;
                    }
                    catch (Exception ex)
                    {
                        Log("fan: SetDefault falhou ao restaurar " +
                            controle.Nome + " (" + controle.Id +
                            ") — " + motivo + ": " + ex.Message);
                    }
                    controle.Escolhido = null;
                    controle.Failsafe = false;
                }
                if (restaurados > 0)
                {
                    Log("fans restaurados ao automático: " +
                        restaurados + " (" + motivo + ")");
                    EnviarFan(true,
                        restaurados + " fan(s) restaurado(s) ao " +
                        "automático (" + motivo + ").");
                }
                return restaurados;
            }
        }

        // Failsafe térmico, mesma regra pura do app (95/90 °C):
        // fan manual abaixo de 100% com a peça acima de 95 °C sobe
        // para 100% e avisa; abaixo de 90 °C volta ao escolhido.
        // Controle de GPU olha a GPU; o resto olha o processador.
        // Sem leitura de temperatura, não inventa nada.
        private static void AvaliarFailsafeFans(
            List<CategoriaSensores> categorias)
        {
            double? tempCpu = null, tempGpu = null;
            foreach (CategoriaSensores categoria in categorias)
            {
                if (categoria.Quarentena) continue;
                ColetarTemperaturas(categoria.Hardware,
                    ref tempCpu, ref tempGpu);
            }
            lock (_cadeadoFans)
            {
                foreach (ControleFan controle in _controles.Values)
                {
                    if (!controle.Escolhido.HasValue) continue;
                    double escolhido = controle.Escolhido.Value;
                    if (escolhido >= 100.0) continue;
                    double? temp = controle.TipoHardware.StartsWith(
                        "Gpu", StringComparison.Ordinal)
                        ? tempGpu : tempCpu;
                    if (!temp.HasValue) continue;
                    try
                    {
                        if (!controle.Failsafe && temp.Value > 95.0)
                        {
                            controle.Sensor.Control.SetSoftware(100f);
                            controle.Failsafe = true;
                            Log("FAILSAFE fan: " + controle.Nome +
                                " [" + controle.HardwareNome +
                                "] subiu para 100% (temperatura " +
                                temp.Value.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                " °C; escolhido era " +
                                escolhido.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                "%)");
                            EnviarFan(true,
                                "⚠ Failsafe: " + controle.Nome +
                                " subiu para 100% porque a " +
                                "temperatura passou de 95 °C (" +
                                temp.Value.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                " °C). Volta aos " +
                                escolhido.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                "% abaixo de 90 °C.");
                        }
                        else if (controle.Failsafe && temp.Value < 90.0)
                        {
                            controle.Sensor.Control.SetSoftware(
                                (float)escolhido);
                            controle.Failsafe = false;
                            Log("failsafe fan liberado: " +
                                controle.Nome + " [" +
                                controle.HardwareNome + "] voltou a " +
                                escolhido.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                "% (temperatura " +
                                temp.Value.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                " °C)");
                            EnviarFan(true,
                                controle.Nome + " voltou aos " +
                                escolhido.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                "% escolhidos (esfriou para " +
                                temp.Value.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                " °C).");
                        }
                    }
                    catch (Exception ex)
                    {
                        Log("failsafe fan falhou em " + controle.Nome +
                            ": " + ex.Message);
                    }
                }
            }
        }

        private static void ColetarTemperaturas(IHardware hardware,
            ref double? tempCpu, ref double? tempGpu)
        {
            string tipo = hardware.HardwareType.ToString();
            bool ehCpu = tipo == "Cpu";
            bool ehGpu = tipo.StartsWith("Gpu",
                StringComparison.Ordinal);
            if (ehCpu || ehGpu)
            {
                foreach (ISensor sensor in hardware.Sensors)
                {
                    if (sensor.SensorType != SensorType.Temperature)
                        continue;
                    if (!sensor.Value.HasValue) continue;
                    double valor = sensor.Value.Value;
                    if (double.IsNaN(valor) || valor < -50.0 ||
                        valor > 200.0)
                        continue;
                    if (ehGpu)
                    {
                        if (!tempGpu.HasValue || valor > tempGpu.Value)
                            tempGpu = valor;
                    }
                    else
                    {
                        // CPU: Package/Tctl/Tdie/Core Max mandam;
                        // sem eles, a maior temperatura válida.
                        string nome = sensor.Name;
                        bool preferido =
                            nome.IndexOf("Package",
                                StringComparison.OrdinalIgnoreCase) >= 0 ||
                            nome.IndexOf("Tctl",
                                StringComparison.OrdinalIgnoreCase) >= 0 ||
                            nome.IndexOf("Tdie",
                                StringComparison.OrdinalIgnoreCase) >= 0 ||
                            nome.IndexOf("Core Max",
                                StringComparison.OrdinalIgnoreCase) >= 0;
                        if (preferido)
                        {
                            if (!tempCpu.HasValue ||
                                valor > tempCpu.Value)
                                tempCpu = valor;
                        }
                        else if (!tempCpu.HasValue)
                        {
                            tempCpu = valor;
                        }
                        else if (valor > tempCpu.Value &&
                                 tempCpu.Value < 200.0)
                        {
                            // Só sobe pelo máximo genérico se ainda
                            // não vimos um preferido maior; o teto
                            // de 200 já filtrou leitura maluca.
                            tempCpu = Math.Max(tempCpu.Value, valor);
                        }
                    }
                }
            }
            foreach (IHardware filho in hardware.SubHardware)
                ColetarTemperaturas(filho, ref tempCpu, ref tempGpu);
        }

        // {"cmd":"fan","id":"...","percentual":50} -> campo texto.
        private static string ExtrairTextoJson(string linha, string campo)
        {
            string chave = "\"" + campo + "\"";
            int i = linha.IndexOf(chave, StringComparison.Ordinal);
            if (i < 0) return null;
            i = linha.IndexOf(':', i + chave.Length);
            if (i < 0) return null;
            i++;
            while (i < linha.Length && linha[i] == ' ') i++;
            if (i >= linha.Length || linha[i] != '"') return null;
            i++;
            var sb = new StringBuilder();
            while (i < linha.Length)
            {
                char c = linha[i++];
                if (c == '"') return sb.ToString();
                if (c == '\\' && i < linha.Length)
                {
                    char e = linha[i++];
                    if (e == 'n') sb.Append('\n');
                    else if (e == 'r') sb.Append('\r');
                    else if (e == 't') sb.Append('\t');
                    else sb.Append(e);
                }
                else
                {
                    sb.Append(c);
                }
            }
            return null;
        }

        private static bool ExtrairNumeroJson(string linha,
            string campo, out double valor)
        {
            valor = 0;
            string chave = "\"" + campo + "\"";
            int i = linha.IndexOf(chave, StringComparison.Ordinal);
            if (i < 0) return false;
            i = linha.IndexOf(':', i + chave.Length);
            if (i < 0) return false;
            i++;
            while (i < linha.Length && linha[i] == ' ') i++;
            int inicio = i;
            while (i < linha.Length &&
                   (char.IsDigit(linha[i]) || linha[i] == '.' ||
                    linha[i] == '-' || linha[i] == '+'))
                i++;
            if (i == inicio) return false;
            return double.TryParse(
                linha.Substring(inicio, i - inicio),
                NumberStyles.Float, CultureInfo.InvariantCulture,
                out valor);
        }

        // ---------------- Overlay (PresentMon) ----------------

        private static string NomeSessaoEtw()
        {
            return "LastroRustOverlay" + _pai;
        }

        private static void LacoOverlay()
        {
            int falhasSeguidas = 0;
            while (!_parar)
            {
                if (!_querOverlay)
                {
                    falhasSeguidas = 0;
                    Thread.Sleep(200);
                    continue;
                }
                if (string.IsNullOrEmpty(_presentmonPath) ||
                    !File.Exists(_presentmonPath))
                {
                    EnviarOverlay("erro",
                        "o PresentMon oficial não foi encontrado junto " +
                        "do componente; desative e ative o overlay de novo.");
                    LogOverlay("PresentMon não encontrado: " + _presentmonPath);
                    while (!_parar && _querOverlay) Thread.Sleep(300);
                    continue;
                }
                try
                {
                    RodarPresentMon();
                    falhasSeguidas = 0;
                }
                catch (Exception ex)
                {
                    falhasSeguidas++;
                    LogOverlay("ERRO no PresentMon: " + ex.GetType().Name +
                               ": " + ex.Message);
                    EnviarOverlay("erro",
                        "a captura de quadros falhou (" + ex.Message +
                        "). Veja o log; o resto do programa continua.");
                    if (falhasSeguidas >= 3)
                    {
                        LogOverlay("3 falhas seguidas; aguardando desligar/ligar");
                        while (!_parar && _querOverlay) Thread.Sleep(300);
                        falhasSeguidas = 0;
                    }
                    else
                    {
                        for (int i = 0; i < 20 && !_parar && _querOverlay; i++)
                            Thread.Sleep(100);
                    }
                }
            }
        }

        private static void EnviarOverlay(string estado, string texto)
        {
            try
            {
                Enviar("{\"tipo\":\"overlay\",\"estado\":" +
                       JsonTexto(estado) + ",\"texto\":" +
                       JsonTexto(texto) + "}");
            }
            catch
            {
                // Pipe fechado; a thread principal encerra tudo.
            }
        }

        // Quadros do alvo já validados, em JSON, esperando o lote
        // (vão para a fila baixa do escritor, com prioridade dos
        // sensores). Candidatos: contagem por processo no último
        // segundo, para o app escolher o jogo sem receber todos os
        // quadros de todos os processos.
        private static readonly object _cadeadoQuadros = new object();
        private static readonly List<string> _quadrosPendentes =
            new List<string>();
        private static readonly Dictionary<int, KeyValuePair<string, long>>
            _candidatos = new Dictionary<int, KeyValuePair<string, long>>();
        private static long _quadrosDescartados;
        private static long _quadrosLidos;
        private static long _quadrosRepassados;
        private static long _quadrosForaAlvo;

        private static void RodarPresentMon()
        {
            // Flags oficiais do PresentMon 2.6.1 (README do app de
            // console): CSV no stdout, métricas v2 (FrameTime),
            // sessão ETW nomeada nossa, encerra sessão anterior
            // com o mesmo nome e exclui o sistema/nós mesmos.
            string argumentos =
                "--output_stdout --no_console_stats --v2_metrics " +
                "--session_name " + NomeSessaoEtw() + " " +
                "--stop_existing_session " +
                "--exclude dwm.exe --exclude LastroRust.exe " +
                "--exclude LastroSensores.exe " +
                "--exclude PresentMon-2.6.1-x64.exe";
            LogOverlay("iniciando PresentMon 2.6.1: " + argumentos);
            var inicio = new ProcessStartInfo
            {
                FileName = _presentmonPath,
                Arguments = argumentos,
                UseShellExecute = false,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                CreateNoWindow = true,
                WorkingDirectory = Path.GetDirectoryName(_presentmonPath)
            };
            using (var processo = Process.Start(inicio))
            {
                if (processo == null)
                    throw new InvalidOperationException(
                        "o Windows não abriu o PresentMon");
                LogOverlay("PresentMon rodando (pid " + processo.Id + ")");

                var threadErros = new Thread(() =>
                {
                    try
                    {
                        string linha;
                        int contadas = 0;
                        while ((linha = processo.StandardError.ReadLine()) != null)
                        {
                            if (contadas++ < 20 && linha.Length <= 500)
                                LogOverlay("PresentMon: " + linha);
                        }
                    }
                    catch { }
                });
                threadErros.IsBackground = true;
                threadErros.Start();

                var threadLeitura = new Thread(() =>
                    LerQuadrosPresentMon(processo));
                threadLeitura.IsBackground = true;
                threadLeitura.Start();

                EnviarOverlay("ativo",
                    "Overlay ativo: abra um jogo em janela ou tela " +
                    "cheia sem bordas.");

                try
                {
                    long ultimoCandidatosMs = _relogio.ElapsedMilliseconds;
                    long ultimoRitmoMs = ultimoCandidatosMs;
                    long lidosAntes = 0, repassadosAntes = 0,
                         foraAntes = 0, descartadosAntes = 0;
                    while (!_parar && _querOverlay && PaiVivo(_pai))
                    {
                        if (_reiniciarOverlay)
                        {
                            _reiniciarOverlay = false;
                            LogOverlay("reiniciando só a captura de quadros");
                            break;
                        }
                        if (processo.HasExited)
                        {
                            throw new InvalidOperationException(
                                "o PresentMon fechou sozinho (código " +
                                processo.ExitCode + ")");
                        }
                        EnviarLoteQuadros();
                        long agoraMs = _relogio.ElapsedMilliseconds;
                        if (agoraMs - ultimoCandidatosMs >= 1000)
                        {
                            ultimoCandidatosMs = agoraMs;
                            EnviarCandidatos();
                        }
                        if (agoraMs - ultimoRitmoMs >= 10000)
                        {
                            double janela =
                                (agoraMs - ultimoRitmoMs) / 1000.0;
                            ultimoRitmoMs = agoraMs;
                            LogOverlay("ritmo overlay: lidos " +
                                ((_quadrosLidos - lidosAntes) / janela)
                                    .ToString("0", CultureInfo.InvariantCulture) +
                                "/s, repassados (alvo pid " + _alvoPid + ") " +
                                ((_quadrosRepassados - repassadosAntes) / janela)
                                    .ToString("0", CultureInfo.InvariantCulture) +
                                "/s, fora do alvo " +
                                ((_quadrosForaAlvo - foraAntes) / janela)
                                    .ToString("0", CultureInfo.InvariantCulture) +
                                "/s, descartados por fila " +
                                (_quadrosDescartados - descartadosAntes));
                            lidosAntes = _quadrosLidos;
                            repassadosAntes = _quadrosRepassados;
                            foraAntes = _quadrosForaAlvo;
                            descartadosAntes = _quadrosDescartados;
                        }
                        Thread.Sleep(50);
                    }
                }
                finally
                {
                    // Filho morre junto, sem órfão, e a sessão ETW
                    // nomeada é encerrada explicitamente.
                    try
                    {
                        if (!processo.HasExited)
                        {
                            processo.Kill();
                            processo.WaitForExit(3000);
                        }
                    }
                    catch { }
                    EncerrarSessaoEtw();
                    lock (_cadeadoQuadros) { _quadrosPendentes.Clear(); }
                    LogOverlay("PresentMon encerrado e sessão ETW fechada");
                }
            }
        }

        private static void EncerrarSessaoEtw()
        {
            try
            {
                var inicio = new ProcessStartInfo
                {
                    FileName = _presentmonPath,
                    Arguments = "--session_name " + NomeSessaoEtw() +
                                " --terminate_existing_session",
                    UseShellExecute = false,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                    CreateNoWindow = true
                };
                using (var limpeza = Process.Start(inicio))
                {
                    if (limpeza != null && !limpeza.WaitForExit(5000))
                    {
                        try { limpeza.Kill(); } catch { }
                    }
                }
            }
            catch (Exception ex)
            {
                LogOverlay("limpeza da sessão ETW falhou: " + ex.Message);
            }
        }

        private static void EnviarLoteQuadros()
        {
            List<string> lote = null;
            lock (_cadeadoQuadros)
            {
                if (_quadrosPendentes.Count == 0) return;
                lote = new List<string>(_quadrosPendentes);
                _quadrosPendentes.Clear();
            }
            // Fila baixa do escritor: sensores passam na frente.
            EnviarQuadros(lote);
        }

        // Resumo leve 1x/s: quem está apresentando quadros (app,
        // pid, quadros no segundo), no máximo 32 processos.
        private static void EnviarCandidatos()
        {
            var lista = new List<KeyValuePair<int, KeyValuePair<string, long>>>();
            lock (_cadeadoQuadros)
            {
                foreach (var par in _candidatos) lista.Add(par);
                _candidatos.Clear();
            }
            lista.Sort((a, b) => b.Value.Value.CompareTo(a.Value.Value));
            var sb = new StringBuilder();
            sb.Append("{\"tipo\":\"candidatos\",\"lista\":[");
            int limite = Math.Min(32, lista.Count);
            for (int i = 0; i < limite; i++)
            {
                if (i > 0) sb.Append(',');
                sb.Append('[').Append(JsonTexto(lista[i].Value.Key))
                  .Append(',').Append(lista[i].Key)
                  .Append(',').Append(lista[i].Value.Value).Append(']');
            }
            sb.Append("]}");
            Enviar(sb.ToString());
        }

        // Lê o CSV do PresentMon 2.6.1 (--v2_metrics), guiado pelo
        // cabeçalho real, validando/limitando cada linha.
        private static void LerQuadrosPresentMon(Process processo)
        {
            try
            {
                string cabecalho = processo.StandardOutput.ReadLine();
                if (cabecalho == null || cabecalho.Length > 4096)
                {
                    LogOverlay("PresentMon não mandou cabeçalho CSV");
                    return;
                }
                string[] colunas = cabecalho.Split(',');
                int iApp = Array.IndexOf(colunas, "Application");
                int iPid = Array.IndexOf(colunas, "ProcessID");
                int iFrame = Array.IndexOf(colunas, "FrameTime");
                int iExibido = Array.IndexOf(colunas, "DisplayedTime");
                int iModo = Array.IndexOf(colunas, "PresentMode");
                if (iApp < 0 || iPid < 0 || iFrame < 0)
                {
                    LogOverlay("cabeçalho CSV inesperado: " + cabecalho);
                    return;
                }
                LogOverlay("CSV do PresentMon ok (" + colunas.Length +
                           " colunas)");
                string linha;
                while ((linha = processo.StandardOutput.ReadLine()) != null)
                {
                    if (linha.Length == 0 || linha.Length > 4096) continue;
                    string[] campos = linha.Split(',');
                    if (campos.Length != colunas.Length) continue;
                    string aplicativo = campos[iApp].Trim();
                    if (aplicativo.Length == 0 || aplicativo.Length > 120)
                        continue;
                    int pid;
                    if (!int.TryParse(campos[iPid].Trim(), out pid) || pid <= 0)
                        continue;
                    double frameMs;
                    if (!NumeroCsv(campos[iFrame], out frameMs) ||
                        frameMs < 0.01 || frameMs > 1000.0)
                        continue;
                    string exibido = "null";
                    if (iExibido >= 0)
                    {
                        double exibidoMs;
                        if (NumeroCsv(campos[iExibido], out exibidoMs) &&
                            exibidoMs >= 0.01 && exibidoMs <= 1000.0)
                        {
                            exibido = exibidoMs.ToString("R",
                                CultureInfo.InvariantCulture);
                        }
                    }
                    string modo = iModo >= 0 ? campos[iModo].Trim() : "";
                    if (modo.Length > 80) modo = modo.Substring(0, 80);
                    _quadrosLidos++;
                    lock (_cadeadoQuadros)
                    {
                        KeyValuePair<string, long> atual;
                        long contagem = _candidatos.TryGetValue(pid, out atual)
                            ? atual.Value + 1 : 1;
                        _candidatos[pid] =
                            new KeyValuePair<string, long>(aplicativo, contagem);
                    }
                    // Filtro na origem: só o alvo é repassado. O
                    // resto já contou como candidato acima.
                    if (pid != _alvoPid)
                    {
                        _quadrosForaAlvo++;
                        continue;
                    }
                    string item = "[" + JsonTexto(aplicativo) + "," + pid +
                        "," + frameMs.ToString("R",
                            CultureInfo.InvariantCulture) +
                        "," + exibido + "," + JsonTexto(modo) + "]";
                    lock (_cadeadoQuadros)
                    {
                        if (_quadrosPendentes.Count >= MAX_FILA_QUADROS)
                        {
                            // Descarta o mais velho: frametime velho
                            // não vale travar o canal.
                            _quadrosPendentes.RemoveAt(0);
                            _quadrosDescartados++;
                        }
                        _quadrosPendentes.Add(item);
                        _quadrosRepassados++;
                    }
                }
            }
            catch
            {
                // Processo morto fecha o stdout; o laço principal
                // decide o que fazer.
            }
        }

        private static bool NumeroCsv(string texto, out double valor)
        {
            valor = 0;
            if (texto == null) return false;
            texto = texto.Trim();
            if (texto.Length == 0 || texto == "NA") return false;
            return double.TryParse(texto, NumberStyles.Float,
                       CultureInfo.InvariantCulture, out valor) &&
                   !double.IsNaN(valor) && !double.IsInfinity(valor);
        }

        private static string JsonNumero(float? valor)
        {
            if (!valor.HasValue || float.IsNaN(valor.Value) ||
                float.IsInfinity(valor.Value))
                return "null";
            return valor.Value.ToString("R", CultureInfo.InvariantCulture);
        }

        private static string JsonTexto(string texto)
        {
            if (texto == null) return "null";
            var sb = new StringBuilder();
            sb.Append('"');
            foreach (char c in texto)
            {
                switch (c)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (c < 0x20)
                            sb.Append("\\u").Append(((int)c).ToString("x4"));
                        else
                            sb.Append(c);
                        break;
                }
            }
            sb.Append('"');
            return sb.ToString();
        }
    }
}
