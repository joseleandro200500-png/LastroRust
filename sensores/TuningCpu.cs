// Tuning CPU estilo ThrottleStop (0.9.12) — componente elevado.
//
// Caminho real: módulo oficial assinado IntelMSR do
// PawnIO.Modules 0.2.12 (LGPL-2.1, sem modificação; SHA-256
// conferido aqui antes de carregar, só da pasta da sessão),
// carregado no driver PawnIO oficial já instalado. A whitelist
// do módulo permite ler MSRs Intel e escrever só
// MSR_OC_MAILBOX (0x150, undervolt FIVR) e
// MSR_PKG_POWER_LIMIT (0x610, PL1/PL2) — é exatamente o que
// esta página escreve, com limites conservadores validados
// aqui de novo, leitura de volta pedido×aceito, originais
// guardados antes da primeira escrita e restauração no
// reset/parar/pipe fechado/pai morto. Speed Shift EPP (0x774),
// BD PROCHOT (0x1FC) e desligar turbo (0x1A0) NÃO estão na
// whitelist: ficam fora, declarados na página. AMD: nenhuma
// escrita — ThrottleStop é Intel; Curve Optimizer/PBO é BIOS.

using System;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Win32;

namespace LastroSensores
{
    internal static class TuningCpu
    {
        public static Action<string> Log;
        public static Action<string> Enviar;
        public static Func<string, string> JsonTexto;

        private const string MODULO_ARQUIVO = "IntelMSR.bin";
        private const string MODULO_SHA256 =
            "30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12";

        private const uint MSR_OC_MAILBOX = 0x150;
        private const uint MSR_TEMP_TARGET = 0x1A2;
        private const uint MSR_TURBO_RATIO = 0x1AD;
        private const uint MSR_RAPL_UNIT = 0x606;
        private const uint MSR_PKG_POWER_LIMIT = 0x610;
        private const uint MSR_PKG_POWER_INFO = 0x614;

        private const int OFFSET_MIN_MV = -150;
        private const int OFFSET_MAX_MV = 0;
        private const double PL_MIN_W = 5.0;
        private const double PL1_MAX_W = 65.0;
        private const double PL2_MAX_W = 95.0;

        private static readonly object Cadeado = new object();
        private static IntPtr _dispositivo = IntPtr.Zero;
        private static bool _moduloCarregado;
        private static string _erroAbertura;
        // Originais de antes da primeira escrita desta sessão.
        private static bool _temOriginais;
        private static double _origCoreMv, _origCacheMv, _origIgpuMv;
        private static ulong _origPlMsr;
        // _origPlMsr só vale se a leitura de PL conferiu; sem
        // isso Restaurar não escreve MSR_PKG_POWER_LIMIT (nunca
        // gravar 0 por leitura que falhou).
        private static bool _temOrigPlMsr;
        private static bool _plAlterado;
        private static bool _aplicado;
        private static bool _travado;

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode,
            SetLastError = true)]
        private static extern IntPtr CreateFileW(string nome,
            uint acesso, uint compartilhamento, IntPtr seguranca,
            uint criacao, uint atributos, IntPtr modelo);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool DeviceIoControl(IntPtr dispositivo,
            uint codigo, byte[] entrada, int tamanhoEntrada,
            byte[] saida, int tamanhoSaida, out int retornados,
            IntPtr overlapped);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr handle);

        [DllImport("kernel32.dll")]
        private static extern IntPtr GetCurrentThread();

        [DllImport("kernel32.dll")]
        private static extern UIntPtr SetThreadAffinityMask(
            IntPtr thread, UIntPtr mascara);

        // CTL_CODE(41394, funcao, METHOD_BUFFERED, FILE_ANY_ACCESS)
        private static uint CodigoIoctl(uint funcao)
        {
            return (41394u << 16) | (funcao << 2);
        }

        private static string NomeCpu(out string fornecedor)
        {
            fornecedor = "outro";
            try
            {
                using (RegistryKey chave = Registry.LocalMachine
                    .OpenSubKey(@"HARDWARE\DESCRIPTION\System\" +
                                @"CentralProcessor\0"))
                {
                    if (chave == null) return null;
                    string nome = chave.GetValue(
                        "ProcessorNameString") as string;
                    string vendor = chave.GetValue(
                        "VendorIdentifier") as string;
                    if (vendor != null &&
                        vendor.IndexOf("Intel",
                            StringComparison.OrdinalIgnoreCase) >= 0)
                        fornecedor = "intel";
                    else if (vendor != null &&
                        vendor.IndexOf("AMD",
                            StringComparison.OrdinalIgnoreCase) >= 0)
                        fornecedor = "amd";
                    else if (nome != null &&
                        nome.IndexOf("Intel",
                            StringComparison.OrdinalIgnoreCase) >= 0)
                        fornecedor = "intel";
                    else if (nome != null &&
                        (nome.IndexOf("AMD",
                            StringComparison.OrdinalIgnoreCase) >= 0 ||
                         nome.IndexOf("Ryzen",
                            StringComparison.OrdinalIgnoreCase) >= 0))
                        fornecedor = "amd";
                    return nome != null ? nome.Trim() : null;
                }
            }
            catch
            {
                return null;
            }
        }

        private static bool AbrirModulo(string pastaSessao)
        {
            if (_moduloCarregado) return true;
            if (_erroAbertura != null) return false;
            try
            {
                string caminho = Path.Combine(pastaSessao,
                    MODULO_ARQUIVO);
                byte[] modulo = File.ReadAllBytes(caminho);
                using (SHA256 sha = SHA256.Create())
                {
                    string hash = BitConverter.ToString(
                        sha.ComputeHash(modulo))
                        .Replace("-", "").ToLowerInvariant();
                    if (hash != MODULO_SHA256)
                    {
                        _erroAbertura = "o módulo IntelMSR da sessão " +
                            "não confere no SHA-256; nada foi carregado.";
                        Log("tuning cpu: " + _erroAbertura);
                        return false;
                    }
                }
                // PawnIO não cria link DOS; o caminho GLOBALROOT é
                // o documentado pela comunidade do driver.
                _dispositivo = CreateFileW(
                    @"\\.\GLOBALROOT\Device\PawnIO",
                    0xC0000000, // GENERIC_READ | GENERIC_WRITE
                    0, IntPtr.Zero, 3, // OPEN_EXISTING
                    0, IntPtr.Zero);
                if (_dispositivo == IntPtr.Zero ||
                    _dispositivo == new IntPtr(-1))
                {
                    _erroAbertura = "driver PawnIO não respondeu " +
                        "(erro " + Marshal.GetLastWin32Error() +
                        "); instale o PawnIO oficial na página " +
                        "Sensores e ative de novo.";
                    Log("tuning cpu: " + _erroAbertura);
                    return false;
                }
                int retornados;
                if (!DeviceIoControl(_dispositivo,
                        CodigoIoctl(0x821), modulo, modulo.Length,
                        null, 0, out retornados, IntPtr.Zero))
                {
                    int erro = Marshal.GetLastWin32Error();
                    CloseHandle(_dispositivo);
                    _dispositivo = IntPtr.Zero;
                    _erroAbertura = "o PawnIO recusou o módulo " +
                        "IntelMSR (erro " + erro + ").";
                    Log("tuning cpu: " + _erroAbertura);
                    return false;
                }
                _moduloCarregado = true;
                Log("tuning cpu: módulo IntelMSR oficial 0.2.12 " +
                    "carregado no PawnIO (hash conferido)");
                return true;
            }
            catch (Exception ex)
            {
                if (!_moduloCarregado &&
                    _dispositivo != IntPtr.Zero &&
                    _dispositivo != new IntPtr(-1))
                {
                    CloseHandle(_dispositivo);
                    _dispositivo = IntPtr.Zero;
                }
                _erroAbertura = "falha ao abrir o Tuning CPU: " +
                    ex.Message;
                Log("tuning cpu: " + _erroAbertura);
                return false;
            }
        }

        private static bool Executar(string funcao, ulong[] parametros,
            ulong[] saida)
        {
            // PIO_EXEC_INPUT: char Fn[32] + ULONG64 Params[]
            byte[] entrada = new byte[32 + parametros.Length * 8];
            byte[] nome = Encoding.ASCII.GetBytes(funcao);
            Array.Copy(nome, entrada,
                Math.Min(nome.Length, 31));
            for (int i = 0; i < parametros.Length; i++)
                Array.Copy(BitConverter.GetBytes(parametros[i]), 0,
                    entrada, 32 + i * 8, 8);
            byte[] bufferSaida = saida != null
                ? new byte[saida.Length * 8] : null;
            int retornados;
            bool ok = DeviceIoControl(_dispositivo,
                CodigoIoctl(0x841), entrada, entrada.Length,
                bufferSaida,
                bufferSaida != null ? bufferSaida.Length : 0,
                out retornados, IntPtr.Zero);
            if (!ok) return false;
            if (saida != null)
                for (int i = 0; i < saida.Length; i++)
                    saida[i] = BitConverter.ToUInt64(
                        bufferSaida, i * 8);
            return true;
        }

        private static bool LerMsr(uint msr, out ulong valor)
        {
            var saida = new ulong[1];
            bool ok = Executar("ioctl_read_msr",
                new ulong[] { msr }, saida);
            valor = ok ? saida[0] : 0;
            return ok;
        }

        private static bool EscreverMsr(uint msr, ulong valor)
        {
            return Executar("ioctl_write_msr",
                new ulong[] { msr, valor }, null);
        }

        // MSR é por CPU lógica; OC mailbox/PL são do pacote.
        // Afinidade na CPU 0 deixa a leitura determinística.
        private static T NaCpu0<T>(Func<T> acao)
        {
            UIntPtr anterior = SetThreadAffinityMask(
                GetCurrentThread(), new UIntPtr(1));
            try { return acao(); }
            finally
            {
                if (anterior != UIntPtr.Zero)
                    SetThreadAffinityMask(GetCurrentThread(),
                        anterior);
            }
        }

        private static uint CodificarOffset(double mv)
        {
            int bruto = (int)Math.Round(mv * 1.024);
            if (bruto < -1024) bruto = -1024;
            if (bruto > 1023) bruto = 1023;
            return (uint)(bruto & 0x7FF) << 21;
        }

        private static double DecodificarOffset(uint payload)
        {
            int bruto = (int)((payload >> 21) & 0x7FF);
            if ((bruto & 0x400) != 0) bruto -= 0x800;
            return bruto / 1.024;
        }

        private static ulong Mailbox(ulong plano, ulong comando,
            uint payload)
        {
            return (1UL << 63) | ((plano & 0x7) << 40) |
                   ((comando & 0xFF) << 32) | payload;
        }

        private static bool LerOffset(ulong plano, out double mv)
        {
            mv = 0;
            if (!EscreverMsr(MSR_OC_MAILBOX,
                    Mailbox(plano, 0x10, 0)))
                return false;
            // Resposta válida: bit ocupado (63) limpo e código
            // de erro do mailbox (bits 39:32) zero. Espera curta
            // o comando terminar em vez de decodificar payload
            // velho/ocupado.
            ulong resposta = 0;
            for (int tentativa = 0; tentativa < 100; tentativa++)
            {
                if (!LerMsr(MSR_OC_MAILBOX, out resposta))
                    return false;
                if ((resposta & (1UL << 63)) == 0) break;
                if (tentativa == 99) return false;
            }
            if (((resposta >> 32) & 0xFF) != 0)
                return false;
            mv = DecodificarOffset((uint)(resposta & 0xFFFFFFFF));
            return true;
        }

        private static bool EscreverOffset(ulong plano, double mv)
        {
            return EscreverMsr(MSR_OC_MAILBOX,
                Mailbox(plano, 0x11, CodificarOffset(mv)));
        }

        private sealed class Leitura
        {
            public bool MsrOk;
            public double? CoreMv, CacheMv, IgpuMv;
            public double? Pl1W, Pl2W, TdpW, PlMaxW;
            public double? TjmaxC, TurboMaxMhz;
            public ulong PlMsr;
            public double WattsPasso;
        }

        private static Leitura LerTudo()
        {
            return NaCpu0(() =>
            {
                var leitura = new Leitura();
                double mv;
                if (LerOffset(0, out mv)) leitura.CoreMv = mv;
                if (LerOffset(2, out mv)) leitura.CacheMv = mv;
                if (LerOffset(1, out mv)) leitura.IgpuMv = mv;
                ulong unidade, pl, info, alvo, turbo;
                if (LerMsr(MSR_RAPL_UNIT, out unidade) &&
                    (unidade & 0xF) <= 10)
                {
                    leitura.WattsPasso =
                        1.0 / (1 << (int)(unidade & 0xF));
                    if (LerMsr(MSR_PKG_POWER_LIMIT, out pl))
                    {
                        leitura.PlMsr = pl;
                        leitura.Pl1W = (pl & 0x7FFF) *
                            leitura.WattsPasso;
                        leitura.Pl2W = ((pl >> 32) & 0x7FFF) *
                            leitura.WattsPasso;
                    }
                    if (LerMsr(MSR_PKG_POWER_INFO, out info))
                    {
                        double tdp = (info & 0x7FFF) *
                            leitura.WattsPasso;
                        double maximo = ((info >> 32) & 0x7FFF) *
                            leitura.WattsPasso;
                        if (tdp >= 1 && tdp <= 500)
                            leitura.TdpW = tdp;
                        if (maximo >= 1 && maximo <= 500)
                            leitura.PlMaxW = maximo;
                    }
                }
                if (LerMsr(MSR_TEMP_TARGET, out alvo))
                {
                    double tj = (alvo >> 16) & 0xFF;
                    if (tj >= 50 && tj <= 120)
                        leitura.TjmaxC = tj;
                }
                if (LerMsr(MSR_TURBO_RATIO, out turbo))
                {
                    double ratio = turbo & 0xFF;
                    if (ratio >= 10 && ratio <= 90)
                        leitura.TurboMaxMhz = ratio * 100;
                }
                leitura.MsrOk = leitura.CoreMv.HasValue ||
                    leitura.Pl1W.HasValue;
                return leitura;
            });
        }

        private static string Numero(double? valor)
        {
            return valor.HasValue
                ? valor.Value.ToString("0.0",
                    CultureInfo.InvariantCulture)
                : "null";
        }

        private static void EnviarEstado(string pastaSessao,
            string mensagem, bool erro)
        {
            string fornecedor;
            string nome = NomeCpu(out fornecedor);
            var sb = new StringBuilder();
            sb.Append("{\"tipo\":\"cpu\",\"estado\":{");
            sb.Append("\"fornecedor\":").Append(JsonTexto(fornecedor));
            sb.Append(",\"nome\":").Append(JsonTexto(nome));
            Leitura leitura = null;
            if (fornecedor == "intel" && AbrirModulo(pastaSessao))
                leitura = LerTudo();
            sb.Append(",\"msr_ok\":")
                .Append(leitura != null && leitura.MsrOk
                    ? "true" : "false");
            sb.Append(",\"core_mv\":")
                .Append(Numero(leitura != null
                    ? leitura.CoreMv : null));
            sb.Append(",\"cache_mv\":")
                .Append(Numero(leitura != null
                    ? leitura.CacheMv : null));
            sb.Append(",\"igpu_mv\":")
                .Append(Numero(leitura != null
                    ? leitura.IgpuMv : null));
            sb.Append(",\"pl1_w\":")
                .Append(Numero(leitura != null
                    ? leitura.Pl1W : null));
            sb.Append(",\"pl2_w\":")
                .Append(Numero(leitura != null
                    ? leitura.Pl2W : null));
            sb.Append(",\"tdp_w\":")
                .Append(Numero(leitura != null
                    ? leitura.TdpW : null));
            sb.Append(",\"pl_max_w\":")
                .Append(Numero(leitura != null
                    ? leitura.PlMaxW : null));
            sb.Append(",\"tjmax_c\":")
                .Append(Numero(leitura != null
                    ? leitura.TjmaxC : null));
            sb.Append(",\"turbo_max_mhz\":")
                .Append(Numero(leitura != null
                    ? leitura.TurboMaxMhz : null));
            sb.Append(",\"undervolt_travado\":")
                .Append(_travado ? "true" : "false");
            sb.Append(",\"aplicado\":")
                .Append(_aplicado ? "true" : "false");
            string texto = mensagem;
            bool textoErro = erro;
            if (texto == null && fornecedor == "intel" &&
                _erroAbertura != null)
            {
                texto = _erroAbertura;
                textoErro = true;
            }
            sb.Append(",\"mensagem\":").Append(JsonTexto(texto));
            sb.Append(",\"mensagem_erro\":")
                .Append(textoErro ? "true" : "false");
            sb.Append("}}");
            Enviar(sb.ToString());
        }

        public static void Ler(string pastaSessao)
        {
            lock (Cadeado)
            {
                EnviarEstado(pastaSessao, null, false);
            }
        }

        public static void Aplicar(string pastaSessao,
            double coreMv, double cacheMv, double igpuMv,
            double pl1W, double pl2W)
        {
            lock (Cadeado)
            {
                string fornecedor;
                NomeCpu(out fornecedor);
                if (fornecedor != "intel")
                {
                    EnviarEstado(pastaSessao,
                        "ThrottleStop é Intel — neste PC nada foi " +
                        "escrito.", true);
                    return;
                }
                // Limites de novo aqui, no componente elevado.
                foreach (double mv in new[] { coreMv, cacheMv, igpuMv })
                {
                    if (double.IsNaN(mv) || mv < OFFSET_MIN_MV ||
                        mv > OFFSET_MAX_MV)
                    {
                        EnviarEstado(pastaSessao,
                            "offset fora da faixa segura (" +
                            OFFSET_MIN_MV + ".." + OFFSET_MAX_MV +
                            " mV); nada aplicado.", true);
                        return;
                    }
                }
                if (double.IsNaN(pl1W) || double.IsInfinity(pl1W) ||
                    double.IsNaN(pl2W) || double.IsInfinity(pl2W))
                {
                    EnviarEstado(pastaSessao,
                        "PL1/PL2 inválidos; nada aplicado.", true);
                    return;
                }
                pl1W = Math.Max(PL_MIN_W,
                    Math.Min(PL1_MAX_W, pl1W));
                pl2W = Math.Max(pl1W, Math.Min(PL2_MAX_W, pl2W));
                if (!AbrirModulo(pastaSessao))
                {
                    EnviarEstado(pastaSessao, _erroAbertura, true);
                    return;
                }
                Leitura antes = LerTudo();
                if (!antes.MsrOk)
                {
                    EnviarEstado(pastaSessao,
                        "não li os MSRs deste processador; nada " +
                        "foi escrito.", true);
                    return;
                }
                if (antes.PlMaxW.HasValue)
                {
                    pl1W = Math.Min(pl1W, antes.PlMaxW.Value);
                    pl2W = Math.Max(pl1W,
                        Math.Min(pl2W, antes.PlMaxW.Value));
                }
                if (!_temOriginais)
                {
                    _origCoreMv = antes.CoreMv ?? 0;
                    _origCacheMv = antes.CacheMv ?? 0;
                    _origIgpuMv = antes.IgpuMv ?? 0;
                    _temOriginais = true;
                    Log("tuning cpu: originais guardados core=" +
                        _origCoreMv.ToString("0.0",
                            CultureInfo.InvariantCulture) +
                        " cache=" + _origCacheMv.ToString("0.0",
                            CultureInfo.InvariantCulture) +
                        " igpu=" + _origIgpuMv.ToString("0.0",
                            CultureInfo.InvariantCulture) +
                        " pl_msr=0x" +
                        antes.PlMsr.ToString("X16"));
                }
                // Original do PL só com leitura que conferiu, e
                // só enquanto ainda não escrevemos PL nesta
                // sessão (senão guardaria valor já alterado).
                if (!_temOrigPlMsr && !_plAlterado &&
                    antes.WattsPasso > 0 && antes.Pl1W.HasValue)
                {
                    _origPlMsr = antes.PlMsr;
                    _temOrigPlMsr = true;
                }
                bool algumaEscrita = false;
                bool escreveu = NaCpu0(() =>
                {
                    bool okCore = EscreverOffset(0, coreMv);
                    bool okCache = EscreverOffset(2, cacheMv);
                    bool okIgpu = EscreverOffset(1, igpuMv);
                    bool okPl = true;
                    if (antes.WattsPasso > 0)
                    {
                        ulong novo = antes.PlMsr;
                        ulong p1 = (ulong)Math.Round(
                            pl1W / antes.WattsPasso);
                        ulong p2 = (ulong)Math.Round(
                            pl2W / antes.WattsPasso);
                        if (p1 > 0x7FFF) p1 = 0x7FFF;
                        if (p2 > 0x7FFF) p2 = 0x7FFF;
                        novo = (novo & ~0x7FFFUL) | p1;
                        novo = (novo & ~(0x7FFFUL << 32)) |
                               (p2 << 32);
                        okPl = EscreverMsr(MSR_PKG_POWER_LIMIT,
                            novo);
                        algumaEscrita |= okPl;
                        _plAlterado |= okPl;
                    }
                    algumaEscrita |= okCore || okCache || okIgpu;
                    return okCore && okCache && okIgpu && okPl;
                });
                Leitura depois = LerTudo();
                // Firmware que trava undervolt (Plundervolt) aceita
                // a escrita e devolve zero na leitura.
                _travado =
                    (coreMv < -5 && depois.CoreMv.HasValue &&
                     Math.Abs(depois.CoreMv.Value) < 2) ||
                    (cacheMv < -5 && depois.CacheMv.HasValue &&
                     Math.Abs(depois.CacheMv.Value) < 2);
                // Falha parcial também conta: o que escreveu
                // precisa ser restaurado depois. E aplicar de
                // novo sem escrever nada não apaga um aplicado
                // anterior ainda vigente.
                _aplicado = _aplicado || algumaEscrita;
                string resumo =
                    "Pedido × aceito — Core " +
                    coreMv.ToString("0", CultureInfo.InvariantCulture) +
                    " → " + Numero(depois.CoreMv) + " mV · Cache " +
                    cacheMv.ToString("0",
                        CultureInfo.InvariantCulture) +
                    " → " + Numero(depois.CacheMv) + " mV · iGPU " +
                    igpuMv.ToString("0",
                        CultureInfo.InvariantCulture) +
                    " → " + Numero(depois.IgpuMv) + " mV · PL1 " +
                    pl1W.ToString("0.0",
                        CultureInfo.InvariantCulture) +
                    " → " + Numero(depois.Pl1W) + " W · PL2 " +
                    pl2W.ToString("0.0",
                        CultureInfo.InvariantCulture) +
                    " → " + Numero(depois.Pl2W) + " W.";
                if (_travado)
                    resumo += " ⚠ A leitura de volta zerou: " +
                        "undervolt travado pela BIOS/firmware " +
                        "(proteção Plundervolt) — nenhum software " +
                        "move isso; PL1/PL2 continuam valendo.";
                Log("tuning cpu aplicado: " + resumo);
                EnviarEstado(pastaSessao, resumo, _travado);
            }
        }

        // Restaura originais (reset/fechar/pipe/pai). Idempotente.
        public static void Restaurar(string motivo)
        {
            lock (Cadeado)
            {
                if (!_aplicado || !_temOriginais ||
                    !_moduloCarregado)
                    return;
                bool ok = NaCpu0(() =>
                {
                    bool r = EscreverOffset(0, _origCoreMv);
                    r = EscreverOffset(2, _origCacheMv) && r;
                    r = EscreverOffset(1, _origIgpuMv) && r;
                    if (_temOrigPlMsr)
                        r = EscreverMsr(MSR_PKG_POWER_LIMIT,
                            _origPlMsr) && r;
                    return r;
                });
                Log("tuning cpu restaurado aos originais (" +
                    motivo + "): " + (ok ? "ok" : "FALHOU"));
                if (ok)
                {
                    _aplicado = false;
                    _plAlterado = false;
                    _travado = false;
                }
            }
        }

        public static void Reset(string pastaSessao)
        {
            Restaurar("reset da página Tuning CPU");
            lock (Cadeado)
            {
                EnviarEstado(pastaSessao,
                    "Tuning CPU restaurado aos valores de antes " +
                    "da primeira aplicação desta sessão.", false);
            }
        }
    }
}
