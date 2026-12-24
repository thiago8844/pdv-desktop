import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";

import { consultaDaFila } from "@/features/caixa/consultas";
import { consultaDoCatalogo } from "@/features/catalogo/consultas";
import { consultaDasFormas, consultaDosVendedores } from "@/features/venda/consultas";
import { sincronizarCatalogo, sincronizarFila } from "@/lib/comandos";

// Intervalo entre as atualizações do catálogo enquanto o PDV está aberto.
const INTERVALO_DO_CATALOGO_MS = 2 * 60_000;

/** Depois do login, em qualquer tela: envia a fila e mantém o catálogo em dia. Sem conexão, não faz nada. */
export function useSincronizacaoDoPdv() {
  const queryClient = useQueryClient();

  useEffect(() => {
    void sincronizarFila()
      .catch(() => undefined)
      .finally(() => queryClient.invalidateQueries(consultaDaFila));
  }, [queryClient]);

  useEffect(() => {
    const atualizar = () =>
      sincronizarCatalogo()
        .catch(() => undefined)
        .finally(() => {
          void queryClient.invalidateQueries(consultaDoCatalogo);
          void queryClient.invalidateQueries(consultaDasFormas);
          void queryClient.invalidateQueries(consultaDosVendedores);
          void queryClient.invalidateQueries({ queryKey: ["produtos"] });
        });
    void atualizar();
    const intervalo = window.setInterval(() => void atualizar(), INTERVALO_DO_CATALOGO_MS);
    return () => window.clearInterval(intervalo);
  }, [queryClient]);
}
