import { MutationCache, QueryCache, QueryClient } from "@tanstack/react-query";

import { verificarBloqueio } from "@/lib/comandos";

// Qualquer chamada que o servidor recuse com 423 (empresa bloqueada) manda conferir já, sem esperar a rodada de 10 minutos.
const aoFalhar = (erro: unknown) => {
  if ((erro as { codigo?: string } | null)?.codigo === "tenant_bloqueado") {
    void verificarBloqueio().then((situacao) => queryClient.setQueryData(["bloqueio"], situacao)).catch(() => undefined);
  }
};

// `networkMode: "always"`: os comandos são locais e precisam rodar também sem internet.
export const queryClient: QueryClient = new QueryClient({
  queryCache: new QueryCache({ onError: aoFalhar }),
  mutationCache: new MutationCache({ onError: aoFalhar }),
  defaultOptions: {
    queries: { networkMode: "always", retry: false, refetchOnWindowFocus: false },
    mutations: { networkMode: "always" },
  },
});
