// Lastro Rust - componente de sensores.
// Logica pura da quarentena com nova tentativa (0.9.11).
//
// Ate a 0.9.10 a quarentena por categoria (0.3.2) era permanente
// na sessao: um timeout passageiro (notebook quente/lento) matava
// a temperatura do CPU ate reativar os sensores. Agora a categoria
// quarentenada tenta de novo periodicamente, sem nunca criar uma
// segunda thread: se a tentativa anterior segue pendurada, apenas
// se espera (e se loga) ate ela responder; quando responde -
// mesmo atrasada - a categoria sai da quarentena e volta ao
// quadro. No maximo uma thread pendurada por categoria, como
// antes.
namespace LastroSensores
{
    internal enum AcaoQuarentena
    {
        // Ainda nao e hora da nova tentativa.
        Esperar,
        // Hora de disparar uma nova tentativa (nao-bloqueante).
        TentarAgora,
        // Tentativa em andamento dentro do limite: so aguardar.
        AguardandoResposta,
        // A tentativa (mesmo a pendurada) respondeu: sair da
        // quarentena e voltar ao quadro.
        Respondeu,
        // Tentativa estourou o limite (ou segue pendurada na
        // verificacao periodica): logar e reagendar, sem thread
        // nova.
        SeguePendurada
    }

    internal static class QuarentenaRetry
    {
        // Intervalo entre verificacoes/novas tentativas.
        public const long INTERVALO_MS = 30000;

        // Decide o que fazer com uma categoria em quarentena neste
        // ciclo. Funcao pura (tempos em ms monotonicos) para ser
        // testavel fora do Windows.
        public static AcaoQuarentena Decidir(
            bool tentativaEmAndamento,
            bool tentativaConcluiu,
            bool falhaJaLogada,
            long agoraMs,
            long proximaTentativaMs,
            long tentativaInicioMs,
            long limiteMs)
        {
            if (tentativaEmAndamento)
            {
                // Respondeu (mesmo atrasada): recupera na hora,
                // sem esperar o proximo intervalo.
                if (tentativaConcluiu)
                    return AcaoQuarentena.Respondeu;
                // Estourou o limite pela primeira vez, ou chegou a
                // verificacao periodica e segue pendurada: logar e
                // reagendar. Nunca disparar outra tentativa com a
                // anterior pendurada (max. 1 thread por categoria).
                if (!falhaJaLogada &&
                    agoraMs - tentativaInicioMs >= limiteMs)
                    return AcaoQuarentena.SeguePendurada;
                if (falhaJaLogada && agoraMs >= proximaTentativaMs)
                    return AcaoQuarentena.SeguePendurada;
                return AcaoQuarentena.AguardandoResposta;
            }
            if (agoraMs >= proximaTentativaMs)
                return AcaoQuarentena.TentarAgora;
            return AcaoQuarentena.Esperar;
        }
    }
}
