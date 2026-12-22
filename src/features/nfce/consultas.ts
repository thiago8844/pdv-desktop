import { queryOptions } from "@tanstack/react-query";

import { lerConfiguracaoNfce, pendenciasFiscais, produtosFiscaisIncompletos, situacaoDaContingencia } from "@/lib/comandos";

// Fica no servidor: sem internet a tela avisa em vez de mostrar um valor velho.
export const consultaDaConfiguracaoNfce = queryOptions({
  queryKey: ["configuracao-nfce"],
  queryFn: lerConfiguracaoNfce,
  retry: false,
});

/** A cada 3 minutos e ao voltar ao aplicativo; o servidor também transmite sozinho a cada 10 minutos. */
export const consultaDaContingencia = queryOptions({
  queryKey: ["contingencia"],
  queryFn: situacaoDaContingencia,
  retry: false,
  refetchInterval: 3 * 60 * 1000,
  refetchOnWindowFocus: true,
});

/** Só lê o banco do computador: pode ser frequente e funciona sem internet. */
export const consultaDasPendenciasFiscais = queryOptions({
  queryKey: ["nfce", "pendencias"],
  queryFn: pendenciasFiscais,
  refetchInterval: 30 * 1000,
});

/** Cadastro fiscal dos produtos: muda pouco, por isso 10 minutos; o servidor ainda guarda 5 minutos. */
export const consultaDosProdutosIncompletos = queryOptions({
  queryKey: ["nfce", "produtos-incompletos"],
  queryFn: produtosFiscaisIncompletos,
  staleTime: 10 * 60 * 1000,
  retry: false,
});
