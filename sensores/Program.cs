// LastroSensores 0.9.0 — componente elevado do Lastro Rust.
//
// Código próprio (Muse, para o Leandro). Dois
// trabalhos independentes no mesmo processo (um UAC só):
//  - sensores completos: quem lê o hardware é a
//    LibreHardwareMonitorLib 0.9.6 (MPL-2.0, sem modificação),
//    com o driver oficial PawnIO quando instalado;
//  - overlay tipo RivaTuner: quem mede os quadros é o PresentMon
//    oficial da Intel 2.6.1 (MIT, binário sem modificação; hash e
//    assinatura conferidos pelo app e o SHA-256 embutido aqui
//    conferido de novo antes de cada execução, só da pasta da
//    sessão), lendo eventos ETW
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
// com piso de 20% imposto aqui (abaixo só com marca explícita),
// failsafe térmico (95/90 °C) em timer de 1 s, sem-temperatura
// voltando ao automático, restauração pendente com retry
// limitado e restauração ao automático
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
using System.Runtime.InteropServices;
using System.Security.Cryptography;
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
        // Motor de sensores aberto de verdade (B5): comando de fan
        // com sensores desligados ou motor fechado é recusado,
        // não aplicado numa lista velha.
        private static volatile bool _motorAberto;
        // Pasta da sessão = pasta deste exe (B1). --presentmon e
        // --log fora dela são recusados; o PresentMon só executa
        // com o SHA-256 embutido abaixo conferido na hora.
        private static string _pastaSessao;
        private const string PRESENTMON_ARQUIVO =
            "PresentMon-2.6.1-x64.exe";
        private const string PRESENTMON_SHA256 =
            "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
        // Piso de segurança imposto AQUI, no componente elevado
        // (B5): abaixo de 20% só com a marca explícita no comando.
        private const double PISO_FAN_PCT = 20.0;
        // Sem temperatura por mais de 3 ciclos do failsafe (1 s)
        // com fan manual: volta ao automático e avisa (B5).
        private const int MAX_CICLOS_SEM_TEMPERATURA = 3;
        // Restauração que falha fica pendente, com retry limitado.
        private const int MAX_TENTATIVAS_RESTAURAR = 5;
        // Escrita de hardware com watchdog: pendurou, o
        // encerramento não fica bloqueado atrás dela (B5).
        private const int TIMEOUT_ESCRITA_HW_MS = 2000;
        // Último CSV (cabeçalho ou linha válida) do PresentMon:
        // heartbeat do overlay exige CSV recente (B8).
        private static long _ultimoCsvMs;
        // Snapshot de temperaturas para o timer do failsafe (1 s,
        // independente da atualização das categorias — B5).
        private static readonly object _cadeadoTemperaturas = new object();
        private static double? _tempCpuSnapshot;
        private static double? _tempGpuSnapshot;
        private static long _tempSnapshotMs;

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
            // SetDefault falhou/pendurou: segue em manual e
            // pendente de restauração (retry limitado), nunca
            // some do registro como se estivesse no automático.
            public bool PendenteRestaurar;
            public int TentativasRestaurar;
            public long UltimaTentativaRestaurarMs;
            public int CiclosSemTemperatura;
            public long UltimaEscritaFailsafeMs;
        }

        private struct ResultadoRestauracao
        {
            public int Restaurados;
            public int Falhas;
            public List<string> NomesFalha;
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
                // Log trocado por junction/symlink não é seguido
                // pelo processo elevado (B1).
                if (File.Exists(_logPath) &&
                    (File.GetAttributes(_logPath) &
                     FileAttributes.ReparsePoint) != 0)
                    return;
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

        // ---------------- Pasta da sessão (B1) ----------------

        private static string NormalizarCaminho(string caminho)
        {
            if (string.IsNullOrEmpty(caminho)) return null;
            try
            {
                string completo = Path.GetFullPath(caminho);
                if (completo.StartsWith(@"\\?\",
                        StringComparison.Ordinal))
                    completo = completo.Substring(4);
                return completo;
            }
            catch
            {
                return null;
            }
        }

        private static bool EhReparsePoint(string caminho)
        {
            try
            {
                return (File.GetAttributes(caminho) &
                        FileAttributes.ReparsePoint) != 0;
            }
            catch
            {
                // Fail-closed: erro ao conferir recusa o caminho.
                return true;
            }
        }

        // O caminho está dentro da pasta da sessão (a pasta deste
        // exe), sem componente reparse point no caminho?
        private static bool DentroDaPastaSessao(string caminho)
        {
            string completo = NormalizarCaminho(caminho);
            if (completo == null || _pastaSessao == null) return false;
            string pasta = _pastaSessao.TrimEnd(
                Path.DirectorySeparatorChar,
                Path.AltDirectorySeparatorChar);
            if (!completo.StartsWith(pasta + Path.DirectorySeparatorChar,
                    StringComparison.OrdinalIgnoreCase))
                return false;
            // Nenhum componente entre a pasta e o arquivo pode ser
            // junction/symlink.
            string resto = completo.Substring(pasta.Length + 1);
            string atual = pasta;
            foreach (string parte in resto.Split(
                         Path.DirectorySeparatorChar))
            {
                atual = Path.Combine(atual, parte);
                if ((File.Exists(atual) || Directory.Exists(atual)) &&
                    EhReparsePoint(atual))
                    return false;
            }
            return true;
        }

        // PresentMon só executa da pasta da sessão, com o nome
        // esperado e o SHA-256 embutido conferido na hora — não
        // confia no argv (B1). Devolve o erro, ou null se confere.
        private static string ConferirPresentMon()
        {
            FileStream trava;
            string erro = ConferirPresentMon(out trava);
            if (trava != null) trava.Dispose();
            return erro;
        }

        // Igual, mas devolve o arquivo aberto com FileShare.Read
        // (sem escrita/exclusão por terceiros) para o chamador
        // segurar até o Process.Start — fecha a janela TOCTOU
        // entre conferir o hash e executar. Quem chama dispõe
        // a trava logo após o Start; em erro ela vem null.
        private static string ConferirPresentMon(out FileStream trava)
        {
            trava = null;
            if (string.IsNullOrEmpty(_presentmonPath))
                return "PresentMon não informado";
            if (!DentroDaPastaSessao(_presentmonPath))
                return "PresentMon fora da pasta da sessão recusado: " +
                       _presentmonPath;
            if (!string.Equals(Path.GetFileName(_presentmonPath),
                    PRESENTMON_ARQUIVO, StringComparison.OrdinalIgnoreCase))
                return "nome do PresentMon inesperado recusado: " +
                       _presentmonPath;
            if (!File.Exists(_presentmonPath))
                return "PresentMon não encontrado: " + _presentmonPath;
            try
            {
                trava = new FileStream(_presentmonPath,
                    FileMode.Open, FileAccess.Read,
                    FileShare.Read);
                using (var sha = SHA256.Create())
                {
                    byte[] hash = sha.ComputeHash(trava);
                    var sb = new StringBuilder(hash.Length * 2);
                    foreach (byte b in hash) sb.Append(b.ToString("x2"));
                    if (!string.Equals(sb.ToString(), PRESENTMON_SHA256,
                            StringComparison.OrdinalIgnoreCase))
                    {
                        trava.Dispose();
                        trava = null;
                        return "SHA-256 do PresentMon não confere; " +
                               "execução recusada";
                    }
                }
            }
            catch (Exception ex)
            {
                if (trava != null)
                {
                    trava.Dispose();
                    trava = null;
                }
                return "conferir o PresentMon falhou: " + ex.Message;
            }
            return null;
        }

        // ---------------- Leitura de linhas com teto ----------------

        // ReadLine sem teto no processo elevado era observação do
        // relatório: linha gigante não pode crescer sem fim.
        // Estourou o teto, descarta até o '\n' e devolve null com
        // estourou=true (a linha nunca é executada/interpretada).
        private sealed class LeitorLinhasLimitado
        {
            private readonly TextReader _leitor;
            private readonly char[] _buffer = new char[8192];
            private int _posicao;
            private int _tamanho;

            public LeitorLinhasLimitado(TextReader leitor)
            {
                _leitor = leitor;
            }

            private int LerChar()
            {
                if (_posicao >= _tamanho)
                {
                    _tamanho = _leitor.Read(_buffer, 0, _buffer.Length);
                    _posicao = 0;
                    if (_tamanho <= 0) return -1;
                }
                return _buffer[_posicao++];
            }

            public string LerLinha(int tetoCaracteres, out bool estourou)
            {
                estourou = false;
                var sb = new StringBuilder();
                bool algum = false;
                int c;
                while ((c = LerChar()) >= 0)
                {
                    algum = true;
                    if (c == '\n') break;
                    if (c == '\r') continue;
                    if (sb.Length >= tetoCaracteres)
                    {
                        estourou = true;
                        continue; // descarta o resto da linha
                    }
                    sb.Append((char)c);
                }
                if (!algum) return null;
                if (estourou) return null;
                return sb.ToString();
            }
        }

        // ---------------- JSON de verdade (comandos) ----------------
        //
        // Parser JSON mínimo e estrito para os comandos do pipe:
        // objeto na raiz, chaves texto, valores texto/número/
        // bool/null/objeto/array, profundidade e tamanho com
        // teto. Comando é despachado pelo campo "cmd" exato —
        // substring não executa mais nada (observação do relatório).

        private sealed class AnalisadorJson
        {
            private readonly string _texto;
            private int _posicao;

            public AnalisadorJson(string texto)
            {
                _texto = texto;
            }

            public Dictionary<string, object> AnalisarObjeto()
            {
                PularEspacos();
                object valor = AnalisarValor(0);
                PularEspacos();
                if (_posicao != _texto.Length) return null;
                return valor as Dictionary<string, object>;
            }

            private void PularEspacos()
            {
                while (_posicao < _texto.Length &&
                       (_texto[_posicao] == ' ' ||
                        _texto[_posicao] == '\t' ||
                        _texto[_posicao] == '\r' ||
                        _texto[_posicao] == '\n'))
                    _posicao++;
            }

            private bool Consumir(char esperado)
            {
                PularEspacos();
                if (_posicao < _texto.Length &&
                    _texto[_posicao] == esperado)
                {
                    _posicao++;
                    return true;
                }
                return false;
            }

            private object AnalisarValor(int profundidade)
            {
                if (profundidade > 8) throw new FormatException("fundo");
                PularEspacos();
                if (_posicao >= _texto.Length)
                    throw new FormatException("fim");
                char c = _texto[_posicao];
                if (c == '{') return AnalisarObjetoInterno(profundidade);
                if (c == '[') return AnalisarArray(profundidade);
                if (c == '"') return AnalisarTexto();
                if (c == 't') return AnalisarLiteral("true", true);
                if (c == 'f') return AnalisarLiteral("false", false);
                if (c == 'n') return AnalisarLiteral("null", null);
                return AnalisarNumero();
            }

            private object AnalisarLiteral(string literal, object valor)
            {
                if (_posicao + literal.Length > _texto.Length ||
                    string.CompareOrdinal(_texto, _posicao,
                        literal, 0, literal.Length) != 0)
                    throw new FormatException("literal");
                _posicao += literal.Length;
                return valor;
            }

            private Dictionary<string, object> AnalisarObjetoInterno(
                int profundidade)
            {
                var objeto = new Dictionary<string, object>();
                _posicao++; // '{'
                if (Consumir('}')) return objeto;
                while (true)
                {
                    PularEspacos();
                    if (_posicao >= _texto.Length ||
                        _texto[_posicao] != '"')
                        throw new FormatException("chave");
                    string chave = AnalisarTexto();
                    if (!Consumir(':'))
                        throw new FormatException("dois-pontos");
                    objeto[chave] = AnalisarValor(profundidade + 1);
                    if (Consumir('}')) return objeto;
                    if (!Consumir(','))
                        throw new FormatException("virgula");
                }
            }

            private List<object> AnalisarArray(int profundidade)
            {
                var lista = new List<object>();
                _posicao++; // '['
                if (Consumir(']')) return lista;
                while (true)
                {
                    lista.Add(AnalisarValor(profundidade + 1));
                    if (lista.Count > 64)
                        throw new FormatException("array grande");
                    if (Consumir(']')) return lista;
                    if (!Consumir(','))
                        throw new FormatException("virgula");
                }
            }

            private string AnalisarTexto()
            {
                var sb = new StringBuilder();
                _posicao++; // aspas
                while (_posicao < _texto.Length)
                {
                    char c = _texto[_posicao++];
                    if (c == '"') return sb.ToString();
                    if (c < 0x20) throw new FormatException("controle");
                    if (c != '\\')
                    {
                        sb.Append(c);
                        continue;
                    }
                    if (_posicao >= _texto.Length)
                        throw new FormatException("escape");
                    char e = _texto[_posicao++];
                    switch (e)
                    {
                        case '"': sb.Append('"'); break;
                        case '\\': sb.Append('\\'); break;
                        case '/': sb.Append('/'); break;
                        case 'b': sb.Append('\b'); break;
                        case 'f': sb.Append('\f'); break;
                        case 'n': sb.Append('\n'); break;
                        case 'r': sb.Append('\r'); break;
                        case 't': sb.Append('\t'); break;
                        case 'u':
                            if (_posicao + 4 > _texto.Length)
                                throw new FormatException("unicode");
                            int codigo;
                            if (!int.TryParse(
                                    _texto.Substring(_posicao, 4),
                                    NumberStyles.HexNumber,
                                    CultureInfo.InvariantCulture,
                                    out codigo))
                                throw new FormatException("unicode");
                            _posicao += 4;
                            sb.Append((char)codigo);
                            break;
                        default:
                            throw new FormatException("escape");
                    }
                }
                throw new FormatException("texto sem fim");
            }

            private double AnalisarNumero()
            {
                int inicio = _posicao;
                if (_posicao < _texto.Length && _texto[_posicao] == '-')
                    _posicao++;
                bool digito = false;
                while (_posicao < _texto.Length &&
                       char.IsDigit(_texto[_posicao]))
                {
                    _posicao++;
                    digito = true;
                }
                if (_posicao < _texto.Length && _texto[_posicao] == '.')
                {
                    _posicao++;
                    bool fracao = false;
                    while (_posicao < _texto.Length &&
                           char.IsDigit(_texto[_posicao]))
                    {
                        _posicao++;
                        fracao = true;
                    }
                    if (!fracao) throw new FormatException("numero");
                }
                if (_posicao < _texto.Length &&
                    (_texto[_posicao] == 'e' || _texto[_posicao] == 'E'))
                {
                    _posicao++;
                    if (_posicao < _texto.Length &&
                        (_texto[_posicao] == '+' ||
                         _texto[_posicao] == '-'))
                        _posicao++;
                    bool expoente = false;
                    while (_posicao < _texto.Length &&
                           char.IsDigit(_texto[_posicao]))
                    {
                        _posicao++;
                        expoente = true;
                    }
                    if (!expoente) throw new FormatException("numero");
                }
                if (!digito) throw new FormatException("numero");
                double valor;
                if (!double.TryParse(
                        _texto.Substring(inicio, _posicao - inicio),
                        NumberStyles.Float,
                        CultureInfo.InvariantCulture, out valor))
                    throw new FormatException("numero");
                return valor;
            }
        }

        private static Dictionary<string, object> AnalisarComando(
            string linha)
        {
            if (string.IsNullOrEmpty(linha) || linha.Length > 4096)
                return null;
            try
            {
                return new AnalisadorJson(linha).AnalisarObjeto();
            }
            catch
            {
                return null;
            }
        }

        private static string CampoTexto(
            Dictionary<string, object> comando, string campo)
        {
            object valor;
            if (comando != null &&
                comando.TryGetValue(campo, out valor))
                return valor as string;
            return null;
        }

        private static bool CampoNumero(
            Dictionary<string, object> comando, string campo,
            out double numero)
        {
            numero = 0;
            object valor;
            if (comando != null &&
                comando.TryGetValue(campo, out valor) &&
                valor is double)
            {
                numero = (double)valor;
                return true;
            }
            return false;
        }

        private static bool CampoBool(
            Dictionary<string, object> comando, string campo)
        {
            object valor;
            return comando != null &&
                   comando.TryGetValue(campo, out valor) &&
                   valor is bool && (bool)valor;
        }

        // Autenticação mútua do pipe: o servidor dos dois pipes
        // tem que ser o processo pai informado (o app), não outro
        // processo local que criou o pipe antes (observação).
        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetNamedPipeServerProcessId(
            IntPtr pipe, out uint pidServidor);

        private static bool ServidorDoPipeEhPai(
            NamedPipeClientStream pipe)
        {
            try
            {
                uint pid;
                return GetNamedPipeServerProcessId(
                           pipe.SafePipeHandle.DangerousGetHandle(),
                           out pid) &&
                       pid == (uint)_pai;
            }
            catch
            {
                return false;
            }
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
            // Pasta da sessão = pasta deste exe, criada pelo app
            // com ACL restritiva e arquivos travados (B1). --log
            // fora dela é recusado (processo elevado não escreve
            // log em caminho arbitrário do argv); --presentmon
            // fora dela nunca executa (ConferirPresentMon).
            try
            {
                _pastaSessao = NormalizarCaminho(Path.GetDirectoryName(
                    Process.GetCurrentProcess().MainModule.FileName));
            }
            catch
            {
                _pastaSessao = null;
            }
            if (string.IsNullOrEmpty(pipeDados) ||
                string.IsNullOrEmpty(pipeComandos) ||
                string.IsNullOrEmpty(token) || _pai <= 0 ||
                _pastaSessao == null ||
                string.IsNullOrEmpty(_logPath) ||
                !DentroDaPastaSessao(_logPath))
            {
                return 2;
            }
            _logPath = NormalizarCaminho(_logPath);
            if (!string.IsNullOrEmpty(_presentmonPath))
                _presentmonPath = NormalizarCaminho(_presentmonPath);

            TuningCpu.Log = Log;
            TuningCpu.Enviar = Enviar;
            TuningCpu.JsonTexto = JsonTexto;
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
                    // Autenticação mútua: o servidor dos pipes tem
                    // que ser o pai (o app). Outro processo local
                    // que tenha criado o pipe antes não comanda o
                    // componente elevado.
                    if (!ServidorDoPipeEhPai(dados) ||
                        !ServidorDoPipeEhPai(comandos))
                    {
                        Log("pipe recusado: servidor não é o processo " +
                            "pai " + _pai + "; encerrando sem se apresentar");
                        return 3;
                    }
                    var leitor = new LeitorLinhasLimitado(
                        new StreamReader(comandos, Encoding.UTF8));
                    _escritor = new StreamWriter(dados, new UTF8Encoding(false));
                    _escritor.AutoFlush = true;
                    var threadEscritor = new Thread(LacoEscritor);
                    threadEscritor.IsBackground = true;
                    threadEscritor.Start();
                    DefinirEtapa("conectado aos pipes do Lastro Rust (dados+comandos)");

                    Enviar(
                        "{\"tipo\":\"ola\",\"token\":" + JsonTexto(token) +
                        ",\"versao\":\"0.9.0\",\"pid\":" +
                        Process.GetCurrentProcess().Id + "}");

                    // Comandos do app numa thread própria: parar e
                    // ligar/desligar cada desejo sem reiniciar.
                    // JSON de verdade, despacho pelo "cmd" exato e
                    // leitura com teto: substring não executa nada.
                    var threadComandos = new Thread(() =>
                    {
                        try
                        {
                            while (true)
                            {
                                bool estourou;
                                string linha = leitor.LerLinha(4096,
                                    out estourou);
                                if (estourou)
                                {
                                    Log("comando maior que o teto " +
                                        "descartado sem executar");
                                    continue;
                                }
                                if (linha == null) break;
                                Dictionary<string, object> comando =
                                    AnalisarComando(linha);
                                string cmd = CampoTexto(comando, "cmd");
                                if (cmd == null)
                                {
                                    Log("comando inválido recusado " +
                                        "(JSON/campo cmd)");
                                    continue;
                                }
                                switch (cmd)
                                {
                                    case "parar":
                                        TuningCpu.Restaurar(
                                            "comando parar do app");
                                        RestaurarTodosFans(
                                            "comando parar do app", 4000);
                                        _parar = true;
                                        return;
                                    case "fan-auto-todos":
                                    {
                                        ResultadoRestauracao resultado =
                                            RestaurarTodosFans(
                                                "pedido da página Fans",
                                                10000);
                                        if (resultado.Restaurados == 0 &&
                                            resultado.Falhas == 0)
                                        {
                                            EnviarFan(true,
                                                "Nenhum fan estava em " +
                                                "manual; todos no " +
                                                "automático.");
                                        }
                                        break;
                                    }
                                    case "fan-auto":
                                        AplicarFanAuto(
                                            CampoTexto(comando, "id"));
                                        break;
                                    case "fan":
                                    {
                                        double percentual;
                                        if (CampoNumero(comando,
                                                "percentual",
                                                out percentual))
                                        {
                                            AplicarFan(
                                                CampoTexto(comando, "id"),
                                                percentual,
                                                CampoBool(comando,
                                                    "permitir_abaixo_do_piso"));
                                        }
                                        else
                                        {
                                            EnviarFan(false,
                                                "comando de fan sem " +
                                                "percentual válido; nada " +
                                                "foi alterado.");
                                        }
                                        break;
                                    }
                                    case "cpu-ler":
                                        TuningCpu.Ler(_pastaSessao);
                                        break;
                                    case "cpu-reset":
                                        TuningCpu.Reset(_pastaSessao);
                                        break;
                                    case "cpu-aplicar":
                                    {
                                        double core, cache, igpu, pl1, pl2;
                                        if (CampoNumero(comando,
                                                "core_mv", out core) &&
                                            CampoNumero(comando,
                                                "cache_mv", out cache) &&
                                            CampoNumero(comando,
                                                "igpu_mv", out igpu) &&
                                            CampoNumero(comando,
                                                "pl1_w", out pl1) &&
                                            CampoNumero(comando,
                                                "pl2_w", out pl2))
                                        {
                                            TuningCpu.Aplicar(
                                                _pastaSessao, core,
                                                cache, igpu, pl1, pl2);
                                        }
                                        else
                                        {
                                            Log("tuning cpu: comando " +
                                                "sem campos válidos " +
                                                "recusado");
                                        }
                                        break;
                                    }
                                    case "cpu-amd-aplicar":
                                    {
                                        double coTodos, boost;
                                        object listaBruta;
                                        var nucleos = new int[8];
                                        bool nucleosOk =
                                            comando.TryGetValue(
                                                "co_nucleos",
                                                out listaBruta) &&
                                            listaBruta is
                                                System.Collections.Generic.List<object> &&
                                            ((System.Collections.Generic.List<object>)listaBruta).Count == 8;
                                        if (nucleosOk)
                                        {
                                            var lista =
                                                (System.Collections.Generic.List<object>)listaBruta;
                                            for (int i = 0; i < 8; i++)
                                            {
                                                if (lista[i] is double)
                                                    nucleos[i] =
                                                        (int)(double)lista[i];
                                                else
                                                    nucleosOk = false;
                                            }
                                        }
                                        if (nucleosOk &&
                                            CampoNumero(comando,
                                                "co_todos",
                                                out coTodos) &&
                                            CampoNumero(comando,
                                                "boost_delta_mhz",
                                                out boost))
                                        {
                                            TuningCpu.AplicarAmd(
                                                _pastaSessao,
                                                CampoBool(comando,
                                                    "co_todos_modo"),
                                                (int)coTodos, nucleos,
                                                (int)boost);
                                        }
                                        else
                                        {
                                            Log("tuning cpu amd: " +
                                                "comando sem campos " +
                                                "válidos recusado");
                                        }
                                        break;
                                    }
                                    case "reiniciar_sensores":
                                        RestaurarTodosFans(
                                            "reinício dos sensores", 4000);
                                        _reiniciarSensores = true;
                                        Log("comando: reiniciar só os sensores");
                                        break;
                                    case "reiniciar_overlay":
                                        _reiniciarOverlay = true;
                                        LogOverlay("comando: reiniciar só o overlay");
                                        break;
                                    case "alvo":
                                    {
                                        double pidNumero;
                                        int pid = 0;
                                        if (CampoNumero(comando, "pid",
                                                out pidNumero) &&
                                            pidNumero >= 0 &&
                                            pidNumero <= int.MaxValue)
                                            pid = (int)pidNumero;
                                        if (pid != _alvoPid)
                                        {
                                            _alvoPid = pid;
                                            LogOverlay("alvo do overlay agora é pid " +
                                                       pid);
                                        }
                                        break;
                                    }
                                    case "sensores":
                                    {
                                        object ligadoValor;
                                        if (!comando.TryGetValue("ligado",
                                                out ligadoValor) ||
                                            !(ligadoValor is bool))
                                        {
                                            Log("comando sensores sem " +
                                                "\"ligado\" booleano recusado");
                                            break;
                                        }
                                        bool ligado = (bool)ligadoValor;
                                        if (!ligado)
                                        {
                                            TuningCpu.Restaurar(
                                                "sensores desligados");
                                            RestaurarTodosFans(
                                                "sensores desligados", 4000);
                                        }
                                        _querSensores = ligado;
                                        Log("comando: sensores=" + ligado);
                                        break;
                                    }
                                    case "overlay":
                                    {
                                        object ligadoValor;
                                        if (!comando.TryGetValue("ligado",
                                                out ligadoValor) ||
                                            !(ligadoValor is bool))
                                        {
                                            LogOverlay("comando overlay sem " +
                                                "\"ligado\" booleano recusado");
                                            break;
                                        }
                                        _querOverlay = (bool)ligadoValor;
                                        LogOverlay("comando: overlay=" +
                                                   _querOverlay);
                                        break;
                                    }
                                    default:
                                        Log("comando desconhecido recusado: " +
                                            (cmd.Length > 40
                                                ? cmd.Substring(0, 40)
                                                : cmd));
                                        break;
                                }
                            }
                        }
                        catch
                        {
                            // Pipe fechado = app fechou/desativou.
                        }
                        // Watchdog: sem pipe de comandos não há quem
                        // mande voltar ao automático depois — volta
                        // agora, antes de encerrar (com prazo total:
                        // escrita pendurada não bloqueia a saída).
                        TuningCpu.Restaurar(
                            "pipe de comandos fechado");
                        RestaurarTodosFans(
                            "pipe de comandos fechado", 4000);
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

                    // Failsafe dos fans em timer próprio de 1 s
                    // (B5), independente da atualização das
                    // categorias, que pode levar dezenas de segundos.
                    var threadFailsafe = new Thread(LacoFailsafeFans);
                    threadFailsafe.IsBackground = true;
                    threadFailsafe.Start();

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
                    // Prazo total curto: fan pendurado em manual é
                    // logado, mas não bloqueia o encerramento.
                    TuningCpu.Restaurar("encerrando o componente");
                    RestaurarTodosFans("encerrando o componente", 4000);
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
            // quarentena (com nova tentativa a cada 30 s desde a
            // 0.9.11) e o resto entrega quadro parcial.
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

            _motorAberto = true;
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
                    // Failsafe roda em timer próprio de 1 s (B5);
                    // aqui só o snapshot de temperaturas do ciclo.
                    AtualizarSnapshotTemperaturas(categorias);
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
                // Motor fechado a partir daqui: comando de fan é
                // recusado e _controles é limpo — só fica quem
                // está pendente de restauração (B5).
                _motorAberto = false;
                RestaurarTodosFans("fechando o motor de sensores", 4000);
                lock (_cadeadoFans)
                {
                    var limpar = new List<string>();
                    foreach (var par in _controles)
                    {
                        if (!par.Value.PendenteRestaurar)
                            limpar.Add(par.Key);
                    }
                    foreach (string id in limpar) _controles.Remove(id);
                    if (_controles.Count > 0)
                    {
                        Log("motor fechado com " + _controles.Count +
                            " fan(s) pendente(s) de restauração em " +
                            "manual; retry limitado segue no failsafe");
                    }
                }
                lock (_cadeadoTemperaturas)
                {
                    _tempCpuSnapshot = null;
                    _tempGpuSnapshot = null;
                    _tempSnapshotMs = 0;
                }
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
                string nome = categoria.Tipo + " — " + categoria.Nome;
                if (categoria.Quarentena)
                {
                    // 0.9.11: quarentena não é mais permanente.
                    // Tenta de novo a cada 30 s, sem bloquear o
                    // ciclo e sem thread nova se a tentativa
                    // anterior segue pendurada; se responder
                    // (mesmo atrasada), sai da quarentena e volta
                    // ao quadro já neste ciclo, e o aviso some.
                    long agoraMs = _relogio.ElapsedMilliseconds;
                    AcaoQuarentena acao = QuarentenaRetry.Decidir(
                        categoria.TentativaEmAndamento,
                        categoria.TentativaConcluiu,
                        categoria.TentativaFalhaLogada,
                        agoraMs,
                        categoria.ProximaTentativaMs,
                        categoria.TentativaInicioMs,
                        LIMITE_UPDATE_PRIMEIRA_MS);
                    if (acao == AcaoQuarentena.Respondeu)
                    {
                        long levouRetryMs =
                            categoria.ConcluirTentativa(agoraMs);
                        categoria.Quarentena = false;
                        Log("SAIU DA QUARENTENA: " + nome +
                            " respondeu (tentativa levou " +
                            (levouRetryMs / 1000.0).ToString("0.0",
                                CultureInfo.InvariantCulture) +
                            "s) e voltou ao quadro");
                    }
                    else if (acao == AcaoQuarentena.TentarAgora)
                    {
                        Log("QUARENTENA: tentando de novo " + nome +
                            "…");
                        categoria.IniciarTentativa(agoraMs);
                    }
                    else if (acao == AcaoQuarentena.SeguePendurada)
                    {
                        categoria.TentativaFalhaLogada = true;
                        categoria.ProximaTentativaMs =
                            agoraMs + QuarentenaRetry.INTERVALO_MS;
                        Log("QUARENTENA: " + nome + " segue sem " +
                            "responder; nenhuma thread nova criada " +
                            "(máx. 1 pendurada por categoria); " +
                            "nova verificação em 30s");
                    }
                    continue;
                }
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
                    // A tentativa segue em andamento na thread da
                    // categoria: se ela responder atrasada, a
                    // quarentena cai sozinha no ciclo em que o
                    // retorno for observado (0.9.11).
                    categoria.Quarentena = true;
                    categoria.TentativaFalhaLogada = true;
                    categoria.ProximaTentativaMs =
                        _relogio.ElapsedMilliseconds +
                        QuarentenaRetry.INTERVALO_MS;
                    Log("QUARENTENA: " + nome + " não respondeu em " +
                        (limiteMs / 1000) + "s e foi pulada por ora; " +
                        "nova tentativa automática em 30s (sem " +
                        "thread nova se seguir pendurada); o resto " +
                        "dos sensores segue normal");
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
        // criada para ela: no máximo uma thread pendurada por
        // categoria. Desde a 0.9.11 a quarentena tenta de novo a
        // cada 30 s reusando a mesma thread (QuarentenaRetry).
        private sealed class CategoriaSensores
        {
            private static int _proximaOrdem;
            public readonly IHardware Hardware;
            public readonly string Nome;
            public readonly string Tipo;
            public readonly int Ordem;
            public volatile bool Quarentena;
            public volatile bool Atualizando;
            // Estado da tentativa de retorno da quarentena
            // (0.9.11), mexido só pela thread do ciclo.
            public bool TentativaEmAndamento;
            public bool TentativaFalhaLogada;
            public long TentativaInicioMs;
            public long ProximaTentativaMs;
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

            // Dispara um Update na thread da categoria sem
            // bloquear. Só pode ser chamado sem tentativa em
            // andamento (garante máx. 1 thread pendurada).
            public void IniciarTentativa(long agoraMs)
            {
                _pronto.Reset();
                TentativaInicioMs = agoraMs;
                TentativaEmAndamento = true;
                TentativaFalhaLogada = false;
                _pedido.Set();
            }

            // A tentativa em andamento já terminou (a thread
            // respondeu, mesmo atrasada)?
            public bool TentativaConcluiu
            {
                get { return TentativaEmAndamento && _pronto.IsSet; }
            }

            // Fecha a tentativa concluída e devolve quanto ela
            // levou no total.
            public long ConcluirTentativa(long agoraMs)
            {
                TentativaEmAndamento = false;
                return agoraMs - TentativaInicioMs;
            }

            public bool AtualizarComLimite(int limiteMs, out long levouMs)
            {
                long inicio = _relogio.ElapsedMilliseconds;
                IniciarTentativa(inicio);
                bool respondeu = _pronto.Wait(limiteMs);
                levouMs = _relogio.ElapsedMilliseconds - inicio;
                if (respondeu) TentativaEmAndamento = false;
                // Sem resposta, TentativaEmAndamento segue true:
                // a thread continua no Update e o retorno
                // atrasado é observado pela quarentena (0.9.11).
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

        // Escrita de hardware com watchdog (B5): SetSoftware/
        // SetDefault rodam numa thread própria com prazo. Se
        // pendurar, quem chamou segue (encerramento não bloqueia)
        // e o log diz qual fan ficou em manual. A thread
        // pendurada é background e morre com o processo.
        private static bool EscreverHardware(
            ControleFan controle, Action escrita, int timeoutMs,
            out string erro, out bool pendurou)
        {
            erro = null;
            pendurou = false;
            Exception falha = null;
            using (var pronto = new ManualResetEventSlim(false))
            {
                var thread = new Thread(() =>
                {
                    try { escrita(); }
                    catch (Exception ex) { falha = ex; }
                    finally
                    {
                        try { pronto.Set(); } catch { }
                    }
                });
                thread.IsBackground = true;
                thread.Start();
                if (!pronto.Wait(timeoutMs))
                {
                    pendurou = true;
                    erro = "escrita de hardware não respondeu em " +
                           (timeoutMs / 1000.0).ToString("0.0",
                               CultureInfo.InvariantCulture) +
                           "s (watchdog)";
                    Log("fan " + controle.Nome + " (" + controle.Id +
                        "): " + erro + "; pode seguir em manual");
                    return false;
                }
            }
            if (falha != null)
            {
                erro = falha.GetType().Name + ": " + falha.Message;
                return false;
            }
            return true;
        }

        // Uma tentativa de voltar ao automático. Falhou ou
        // pendurou: controle fica marcado pendente (Escolhido
        // preservado), nunca some como se estivesse restaurado.
        // Quem chama segura _cadeadoFans.
        private static bool RestaurarControle(
            ControleFan controle, string motivo, int timeoutMs,
            out string erro)
        {
            erro = null;
            if (!controle.Escolhido.HasValue &&
                !controle.PendenteRestaurar)
                return true;
            bool pendurou;
            bool ok = EscreverHardware(controle,
                () => controle.Sensor.Control.SetDefault(),
                timeoutMs, out erro, out pendurou);
            if (ok)
            {
                controle.Escolhido = null;
                controle.Failsafe = false;
                controle.PendenteRestaurar = false;
                controle.TentativasRestaurar = 0;
                controle.CiclosSemTemperatura = 0;
                Log("fan restaurado ao automático: " + controle.Nome +
                    " [" + controle.HardwareNome + "] (" + controle.Id +
                    ") — " + motivo);
                return true;
            }
            controle.PendenteRestaurar = true;
            controle.TentativasRestaurar++;
            controle.UltimaTentativaRestaurarMs =
                _relogio.ElapsedMilliseconds;
            Log("fan " + controle.Nome + " [" + controle.HardwareNome +
                "] (" + controle.Id + ") segue em MANUAL pendente de " +
                "restauração (tentativa " + controle.TentativasRestaurar +
                "/" + MAX_TENTATIVAS_RESTAURAR + ") — " + motivo + ": " +
                erro);
            return false;
        }

        // Refeito a cada ciclo: quem o motor expõe agora, fora das
        // categorias em quarentena. Preserva escolhido/failsafe
        // por id; controle que sumiu com manual ativo recebe
        // SetDefault antes de sair do registro — se falhar, fica
        // pendente no registro (B5), não é removido em silêncio.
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
                    if (controle.Escolhido.HasValue ||
                        controle.PendenteRestaurar)
                    {
                        if (controle.TentativasRestaurar <
                            MAX_TENTATIVAS_RESTAURAR)
                        {
                            string erro;
                            if (RestaurarControle(controle,
                                    "sumiu do motor",
                                    TIMEOUT_ESCRITA_HW_MS, out erro))
                            {
                                Log("fan " + controle.Nome + " (" + id +
                                    ") sumiu do motor; restaurado ao " +
                                    "automático antes de sair do registro");
                                _controles.Remove(id);
                            }
                            else
                            {
                                Log("fan " + controle.Nome + " (" + id +
                                    ") sumiu do motor e segue pendente " +
                                    "no registro: " + erro);
                            }
                        }
                        else
                        {
                            Log("fan " + controle.Nome + " (" + id +
                                ") sumiu do motor com retry de " +
                                "restauração esgotado; segue em manual " +
                                "pendente no registro");
                        }
                    }
                    else
                    {
                        _controles.Remove(id);
                    }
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
                // Motor reaberto (sensor novo): retry de restauração
                // pendente ganha nova chance limitada.
                if (controle.Sensor != null &&
                    !object.ReferenceEquals(controle.Sensor, sensor))
                    controle.TentativasRestaurar = 0;
                controle.Nome = sensor.Name;
                controle.HardwareNome = hardware.Name;
                controle.HardwareId = hardware.Identifier.ToString();
                controle.TipoHardware = hardware.HardwareType.ToString();
                controle.Sensor = sensor;
            }
            foreach (IHardware filho in hardware.SubHardware)
                ColetarControlesRecursivo(filho, vistos);
        }

        private static void AplicarFan(
            string id, double percentual, bool permitirAbaixoDoPiso)
        {
            lock (_cadeadoFans)
            {
                // Sensores desligados ou motor fechado: recusado,
                // sem tocar em hardware nem em lista velha (B5).
                if (!_querSensores || !_motorAberto)
                {
                    Log("fan: comando recusado com sensores " +
                        "desligados/motor fechado (id " + id + ")");
                    EnviarFan(false,
                        "Sensores desligados ou motor fechado: comando " +
                        "de fan recusado; nada foi alterado. Ative os " +
                        "sensores completos e tente de novo.");
                    return;
                }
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
                // Piso imposto aqui, no elevado (B5): abaixo de
                // 20% só com a marca explícita no comando; sem a
                // marca, prende em 20% — mesmo para quem falar
                // direto com o pipe.
                bool presoNoPiso = false;
                if (percentual < PISO_FAN_PCT && !permitirAbaixoDoPiso)
                {
                    percentual = PISO_FAN_PCT;
                    presoNoPiso = true;
                    Log("fan: pedido abaixo do piso sem a marca " +
                        "explícita preso em " + PISO_FAN_PCT + "% (" +
                        controle.Nome + ", " + id + ")");
                }
                string erro;
                bool pendurou;
                float alvo = (float)percentual;
                bool ok = EscreverHardware(controle,
                    () => controle.Sensor.Control.SetSoftware(alvo),
                    TIMEOUT_ESCRITA_HW_MS, out erro, out pendurou);
                if (ok)
                {
                    controle.Escolhido = percentual;
                    controle.Failsafe = false;
                    controle.PendenteRestaurar = false;
                    controle.TentativasRestaurar = 0;
                    controle.CiclosSemTemperatura = 0;
                    Log("fan aplicado: " + controle.Nome + " [" +
                        controle.HardwareNome + "] (" + id + ") em " +
                        percentual.ToString("0",
                            CultureInfo.InvariantCulture) +
                        "% manual" +
                        (presoNoPiso ? " (preso no piso)" : ""));
                    EnviarFan(true,
                        controle.Nome + " (" + controle.HardwareNome +
                        ") em " + percentual.ToString("0",
                            CultureInfo.InvariantCulture) +
                        "% (manual)" +
                        (presoNoPiso
                            ? " — pedido abaixo do piso sem a marca " +
                              "explícita; o componente elevado prendeu " +
                              "em 20%"
                            : "") +
                        ". O RPM ao vivo está na página Fans.");
                }
                else
                {
                    Log("fan: SetSoftware falhou em " + controle.Nome +
                        " (" + id + "): " + erro);
                    if (pendurou)
                    {
                        // A escrita pode pousar depois do watchdog:
                        // registra o manual para o failsafe e a
                        // restauração saberem dele.
                        controle.Escolhido = percentual;
                        controle.Failsafe = false;
                        controle.CiclosSemTemperatura = 0;
                    }
                    EnviarFan(false,
                        "O motor não confirmou comandar " +
                        controle.Nome + " (" + erro + "). Confira a " +
                        "página Fans antes de tentar de novo.");
                }
            }
        }

        private static void AplicarFanAuto(string id)
        {
            lock (_cadeadoFans)
            {
                if (!_querSensores || !_motorAberto)
                {
                    Log("fan-auto: comando recusado com sensores " +
                        "desligados/motor fechado (id " + id + ")");
                    EnviarFan(false,
                        "Sensores desligados ou motor fechado: comando " +
                        "de fan recusado; nada foi alterado.");
                    return;
                }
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
                if (!controle.Escolhido.HasValue &&
                    !controle.PendenteRestaurar)
                {
                    EnviarFan(true,
                        controle.Nome + " (" + controle.HardwareNome +
                        ") já está no automático.");
                    return;
                }
                // Clique explícito renova o retry limitado.
                controle.TentativasRestaurar = 0;
                string erro;
                if (RestaurarControle(controle, "pedido da página Fans",
                        TIMEOUT_ESCRITA_HW_MS, out erro))
                {
                    EnviarFan(true,
                        controle.Nome + " (" + controle.HardwareNome +
                        ") voltou ao automático.");
                }
                else
                {
                    EnviarFan(false,
                        "O motor recusou devolver " + controle.Nome +
                        " ao automático (" + erro + "); ele segue em " +
                        "manual pendente de restauração.");
                }
            }
        }

        // Restaura todos os fans que NÓS comandamos, com prazo
        // total (escrita pendurada não bloqueia o encerramento).
        // Idempotente e chamado em todo caminho de saída. Falha
        // mantém o controle pendente e a resposta distingue
        // "todos no automático" de "X falharam" (B5).
        private static ResultadoRestauracao RestaurarTodosFans(
            string motivo, int prazoTotalMs)
        {
            lock (_cadeadoFans)
            {
                var resultado = new ResultadoRestauracao
                {
                    Restaurados = 0,
                    Falhas = 0,
                    NomesFalha = new List<string>()
                };
                long limiteMs = _relogio.ElapsedMilliseconds + prazoTotalMs;
                foreach (ControleFan controle in
                         new List<ControleFan>(_controles.Values))
                {
                    if (!controle.Escolhido.HasValue &&
                        !controle.PendenteRestaurar)
                        continue;
                    if (controle.TentativasRestaurar >=
                        MAX_TENTATIVAS_RESTAURAR)
                    {
                        resultado.Falhas++;
                        resultado.NomesFalha.Add(controle.Nome);
                        Log("fan " + controle.Nome + " (" + controle.Id +
                            ") segue em MANUAL: retry de restauração " +
                            "esgotado (" + motivo + ")");
                        continue;
                    }
                    long restanteMs =
                        limiteMs - _relogio.ElapsedMilliseconds;
                    if (restanteMs <= 0)
                    {
                        controle.PendenteRestaurar = true;
                        resultado.Falhas++;
                        resultado.NomesFalha.Add(controle.Nome);
                        Log("fan " + controle.Nome + " (" + controle.Id +
                            ") segue em MANUAL pendente: prazo total " +
                            "de restauração estourou (" + motivo + ")");
                        continue;
                    }
                    int timeoutMs = (int)Math.Min(
                        TIMEOUT_ESCRITA_HW_MS, restanteMs);
                    string erro;
                    if (RestaurarControle(controle, motivo, timeoutMs,
                            out erro))
                    {
                        resultado.Restaurados++;
                    }
                    else
                    {
                        resultado.Falhas++;
                        resultado.NomesFalha.Add(controle.Nome);
                    }
                }
                if (resultado.Falhas > 0)
                {
                    EnviarFan(false,
                        resultado.Restaurados + " fan(s) restaurado(s) " +
                        "ao automático; " + resultado.Falhas +
                        " falharam e seguem em manual pendente de " +
                        "restauração: " +
                        string.Join(", ", resultado.NomesFalha.ToArray()) +
                        " (" + motivo + ").");
                }
                else if (resultado.Restaurados > 0)
                {
                    EnviarFan(true,
                        resultado.Restaurados + " fan(s) restaurado(s) " +
                        "ao automático (" + motivo + ").");
                }
                return resultado;
            }
        }

        // Snapshot de temperaturas do ciclo de sensores para o
        // timer do failsafe não depender do Update das categorias.
        private static void AtualizarSnapshotTemperaturas(
            List<CategoriaSensores> categorias)
        {
            double? tempCpu = null, tempGpu = null;
            foreach (CategoriaSensores categoria in categorias)
            {
                if (categoria.Quarentena) continue;
                ColetarTemperaturas(categoria.Hardware,
                    ref tempCpu, ref tempGpu);
            }
            lock (_cadeadoTemperaturas)
            {
                _tempCpuSnapshot = tempCpu;
                _tempGpuSnapshot = tempGpu;
                _tempSnapshotMs = _relogio.ElapsedMilliseconds;
            }
        }

        // Failsafe em timer próprio de 1 s (B5): 95/90 °C como
        // antes, mais sem-temperatura e retry de pendentes —
        // independente de categoria lenta/quarentenada.
        private static void LacoFailsafeFans()
        {
            while (!_parar)
            {
                Thread.Sleep(1000);
                if (_parar) break;
                try
                {
                    AvaliarFailsafeFans();
                }
                catch (Exception ex)
                {
                    Log("failsafe de fans falhou: " +
                        ex.GetType().Name + ": " + ex.Message);
                }
            }
        }

        private static void AvaliarFailsafeFans()
        {
            double? tempCpu, tempGpu;
            long snapshotMs;
            lock (_cadeadoTemperaturas)
            {
                tempCpu = _tempCpuSnapshot;
                tempGpu = _tempGpuSnapshot;
                snapshotMs = _tempSnapshotMs;
            }
            long agoraMs = _relogio.ElapsedMilliseconds;
            // Snapshot velho (ciclo de sensores travado por mais
            // de 10 s) conta como sem leitura, não como
            // temperatura conhecida. Temperatura nula no snapshot
            // fresco (categoria em quarentena) conta na hora.
            if (snapshotMs <= 0 || agoraMs - snapshotMs > 10000)
            {
                tempCpu = null;
                tempGpu = null;
            }
            lock (_cadeadoFans)
            {
                foreach (ControleFan controle in
                         new List<ControleFan>(_controles.Values))
                {
                    // Retry limitado e espaçado de restauração
                    // pendente.
                    if (controle.PendenteRestaurar)
                    {
                        if (controle.TentativasRestaurar <
                                MAX_TENTATIVAS_RESTAURAR &&
                            agoraMs -
                                controle.UltimaTentativaRestaurarMs >= 5000)
                        {
                            string erroRetry;
                            if (RestaurarControle(controle,
                                    "retry de restauração pendente",
                                    TIMEOUT_ESCRITA_HW_MS, out erroRetry))
                            {
                                EnviarFan(true,
                                    controle.Nome +
                                    " voltou ao automático (restauração " +
                                    "pendente concluída).");
                            }
                            else if (controle.TentativasRestaurar >=
                                     MAX_TENTATIVAS_RESTAURAR)
                            {
                                EnviarFan(false,
                                    "⚠ " + controle.Nome + " segue em " +
                                    "manual: restauração falhou " +
                                    MAX_TENTATIVAS_RESTAURAR +
                                    " vezes (" + erroRetry + "). Use o " +
                                    "botão Automático na página Fans.");
                            }
                        }
                        continue;
                    }
                    if (!controle.Escolhido.HasValue) continue;
                    double escolhido = controle.Escolhido.Value;
                    double? temp = controle.TipoHardware != null &&
                        controle.TipoHardware.StartsWith(
                            "Gpu", StringComparison.Ordinal)
                        ? tempGpu : tempCpu;
                    if (!temp.HasValue)
                    {
                        // Sem temperatura com fan manual nunca fica
                        // em silêncio (B5): >3 ciclos do timer e
                        // volta ao automático, com aviso.
                        controle.CiclosSemTemperatura++;
                        if (controle.CiclosSemTemperatura >
                            MAX_CICLOS_SEM_TEMPERATURA)
                        {
                            controle.CiclosSemTemperatura = 0;
                            Log("FAILSAFE fan: " + controle.Nome +
                                " [" + controle.HardwareNome +
                                "] sem leitura de temperatura por " +
                                "mais de " + MAX_CICLOS_SEM_TEMPERATURA +
                                " ciclos com manual em " +
                                escolhido.ToString("0",
                                    CultureInfo.InvariantCulture) +
                                "%; voltando ao automático");
                            string erroSemTemp;
                            bool restaurou = RestaurarControle(controle,
                                "sem leitura de temperatura",
                                TIMEOUT_ESCRITA_HW_MS, out erroSemTemp);
                            if (restaurou)
                            {
                                EnviarFan(false,
                                    "⚠ " + controle.Nome + " voltou ao " +
                                    "automático: sem leitura de " +
                                    "temperatura por mais de " +
                                    MAX_CICLOS_SEM_TEMPERATURA +
                                    " ciclos com o fan em manual (" +
                                    escolhido.ToString("0",
                                        CultureInfo.InvariantCulture) +
                                    "%). Sem failsafe térmico, manual " +
                                    "não fica.");
                            }
                            else
                            {
                                EnviarFan(false,
                                    "⚠ " + controle.Nome + " sem " +
                                    "leitura de temperatura e a volta " +
                                    "ao automático falhou (" +
                                    erroSemTemp + "); segue em manual " +
                                    "pendente de restauração.");
                            }
                        }
                        continue;
                    }
                    controle.CiclosSemTemperatura = 0;
                    if (escolhido >= 100.0) continue;
                    bool subir = !controle.Failsafe && temp.Value > 95.0;
                    bool voltar = controle.Failsafe && temp.Value < 90.0;
                    if (!subir && !voltar) continue;
                    // Escrita que falhou/pendurou não é repetida a
                    // cada segundo: espaça 5 s entre tentativas.
                    if (agoraMs - controle.UltimaEscritaFailsafeMs < 5000)
                        continue;
                    controle.UltimaEscritaFailsafeMs = agoraMs;
                    float alvo = subir ? 100f : (float)escolhido;
                    string erro;
                    bool pendurou;
                    bool ok = EscreverHardware(controle,
                        () => controle.Sensor.Control.SetSoftware(alvo),
                        TIMEOUT_ESCRITA_HW_MS, out erro, out pendurou);
                    if (!ok)
                    {
                        Log("failsafe fan falhou em " + controle.Nome +
                            ": " + erro);
                        continue;
                    }
                    if (subir)
                    {
                        controle.Failsafe = true;
                        Log("FAILSAFE fan: " + controle.Nome +
                            " [" + controle.HardwareNome +
                            "] subiu para 100% (temperatura " +
                            temp.Value.ToString("0",
                                CultureInfo.InvariantCulture) +
                            " °C; escolhido era " +
                            escolhido.ToString("0",
                                CultureInfo.InvariantCulture) + "%)");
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
                    else
                    {
                        controle.Failsafe = false;
                        Log("failsafe fan liberado: " +
                            controle.Nome + " [" +
                            controle.HardwareNome + "] voltou a " +
                            escolhido.ToString("0",
                                CultureInfo.InvariantCulture) +
                            "% (temperatura " +
                            temp.Value.ToString("0",
                                CultureInfo.InvariantCulture) + " °C)");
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

        // ---------------- Overlay (PresentMon) ----------------

        private static string NomeSessaoEtw()
        {
            return "LastroRustOverlay" + _pai;
        }

        // Espera em laço de erro do overlay atendendo também
        // reiniciar_overlay (B8), não só desligar/parar. Devolve
        // true se foi o reinício que acordou a espera.
        private static bool EsperarOverlayErro()
        {
            while (!_parar && _querOverlay)
            {
                if (_reiniciarOverlay)
                {
                    _reiniciarOverlay = false;
                    LogOverlay("reiniciar_overlay atendido na espera " +
                               "de erro; tentando de novo");
                    return true;
                }
                Thread.Sleep(200);
            }
            return false;
        }

        private static void LacoOverlay()
        {
            int falhasSeguidas = 0;
            while (!_parar)
            {
                if (!_querOverlay)
                {
                    falhasSeguidas = 0;
                    _reiniciarOverlay = false;
                    Thread.Sleep(200);
                    continue;
                }
                // Hash embutido + pasta da sessão conferidos antes
                // de cada execução do PresentMon (B1): argv não
                // manda, arquivo trocado não roda elevado.
                string erroPresentMon = ConferirPresentMon();
                if (erroPresentMon != null)
                {
                    EnviarOverlay("erro",
                        "o PresentMon oficial não conferiu (" +
                        erroPresentMon + "); o overlay não foi " +
                        "ativado e nada foi executado. Desative e " +
                        "ative de novo.");
                    LogOverlay("PresentMon recusado: " + erroPresentMon);
                    EsperarOverlayErro();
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
                        LogOverlay("3 falhas seguidas; aguardando " +
                                   "desligar/ligar ou reiniciar_overlay");
                        EsperarOverlayErro();
                        falhasSeguidas = 0;
                    }
                    else
                    {
                        for (int i = 0; i < 20 && !_parar &&
                             _querOverlay; i++)
                        {
                            if (_reiniciarOverlay)
                            {
                                _reiniciarOverlay = false;
                                LogOverlay("reiniciar_overlay atendido " +
                                           "na espera de erro; tentando " +
                                           "de novo");
                                break;
                            }
                            Thread.Sleep(100);
                        }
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
            // CSV de execução anterior não renova heartbeat (B8).
            Interlocked.Exchange(ref _ultimoCsvMs, 0);
            FileStream travaPresentMon;
            string erroConferencia =
                ConferirPresentMon(out travaPresentMon);
            if (erroConferencia != null)
                throw new InvalidOperationException(
                    "PresentMon recusado: " + erroConferencia);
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
            Process processoIniciado;
            try
            {
                // Trava (FileShare.Read) segurada até o Start:
                // ninguém troca o exe entre o hash e a execução.
                processoIniciado = Process.Start(inicio);
            }
            finally
            {
                travaPresentMon.Dispose();
            }
            using (var processo = processoIniciado)
            {
                if (processo == null)
                    throw new InvalidOperationException(
                        "o Windows não abriu o PresentMon");
                LogOverlay("PresentMon rodando (pid " + processo.Id + ")");

                var threadErros = new Thread(() =>
                {
                    try
                    {
                        var leitorErros = new LeitorLinhasLimitado(
                            processo.StandardError);
                        int contadas = 0;
                        while (true)
                        {
                            bool estourou;
                            string linha = leitorErros.LerLinha(4096,
                                out estourou);
                            if (linha == null && !estourou) break;
                            if (linha != null && contadas++ < 20 &&
                                linha.Length <= 500)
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
                // Limpeza também executa o PresentMon: mesmo
                // hash/pasta conferidos, ou não executa (B1).
                FileStream travaPresentMon;
                string erroConferencia =
                    ConferirPresentMon(out travaPresentMon);
                if (erroConferencia != null)
                {
                    LogOverlay("limpeza da sessão ETW recusada: " +
                               erroConferencia);
                    return;
                }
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
                Process limpezaIniciada;
                try
                {
                    limpezaIniciada = Process.Start(inicio);
                }
                finally
                {
                    travaPresentMon.Dispose();
                }
                using (var limpeza = limpezaIniciada)
                {
                    if (limpeza != null)
                    {
                        // Drena stdout/stderr (descartando): sem
                        // leitura, saída maior que o buffer do
                        // pipe travaria o filho até o timeout.
                        // O redirect fica: sem ele o filho
                        // herdaria o stdout do sidecar (pipe
                        // JSON para o app).
                        limpeza.OutputDataReceived +=
                            (remetente, evento) => { };
                        limpeza.ErrorDataReceived +=
                            (remetente, evento) => { };
                        limpeza.BeginOutputReadLine();
                        limpeza.BeginErrorReadLine();
                        if (!limpeza.WaitForExit(5000))
                        {
                            try { limpeza.Kill(); } catch { }
                        }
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
            // Heartbeat do overlay exige CSV/cabeçalho recente
            // (B8): resumo sozinho não prova captura viva.
            long ultimoCsv = Interlocked.Read(ref _ultimoCsvMs);
            long idadeCsvMs = ultimoCsv > 0
                ? _relogio.ElapsedMilliseconds - ultimoCsv : -1;
            bool csvRecente = idadeCsvMs >= 0 && idadeCsvMs <= 5000;
            var sb = new StringBuilder();
            sb.Append("{\"tipo\":\"candidatos\",\"csv_recente\":")
              .Append(csvRecente ? "true" : "false")
              .Append(",\"csv_idade_ms\":").Append(idadeCsvMs)
              .Append(",\"lista\":[");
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
                var leitorCsv = new LeitorLinhasLimitado(
                    processo.StandardOutput);
                bool cabecalhoEstourou;
                string cabecalho = leitorCsv.LerLinha(4096,
                    out cabecalhoEstourou);
                if (cabecalho == null)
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
                Interlocked.Exchange(ref _ultimoCsvMs,
                    _relogio.ElapsedMilliseconds);
                while (true)
                {
                    bool estourou;
                    string linha = leitorCsv.LerLinha(4096, out estourou);
                    if (linha == null && !estourou) break;
                    if (linha == null || linha.Length == 0) continue;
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
                    Interlocked.Exchange(ref _ultimoCsvMs,
                        _relogio.ElapsedMilliseconds);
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
