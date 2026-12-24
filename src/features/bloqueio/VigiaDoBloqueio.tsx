import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";

import { verificarBloqueio } from "@/lib/comandos";

import { consultaDoBloqueio } from "./consultas";

const TRINTA_SEGUNDOS = 30 * 1000;
const DEZ_MINUTOS = 10 * 60 * 1000;

/** Confere o bloqueio com o servidor ao abrir e depois de tempos em tempos (mais rápido enquanto estiver bloqueado). */
export function VigiaDoBloqueio({ bloqueado }: { bloqueado: boolean }) {
  const queryClient = useQueryClient();

  useEffect(() => {
    let ativo = true;
    const conferir = () =>
      verificarBloqueio()
        .then((situacao) => ativo && queryClient.setQueryData(consultaDoBloqueio.queryKey, situacao))
        // Sem conexão (ou qualquer erro) não decide nada: vale o que já estava guardado.
        .catch(() => undefined);
    void conferir();
    const intervalo = window.setInterval(() => void conferir(), bloqueado ? TRINTA_SEGUNDOS : DEZ_MINUTOS);
    return () => {
      ativo = false;
      window.clearInterval(intervalo);
    };
  }, [bloqueado, queryClient]);

  return null;
}
