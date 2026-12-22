import { createContext, useContext, useEffect, useRef } from "react";

import type { IdDoAtalho } from "./mapa";

/** Devolver `false` diz "isto não é comigo agora": a tecla segue seu caminho normal. */
export type Manipulador = (evento?: KeyboardEvent) => void | false;

export type Registro = { id: IdDoAtalho; executar: Manipulador; emDialogo: boolean };

export type Atalhos = {
  registrar: (registro: Registro) => () => void;
  /** Faz o que a tecla faria, para os botões da tela. `false` se ninguém trata o atalho agora. */
  acionar: (id: IdDoAtalho) => boolean;
};

export const ContextoDeAtalhos = createContext<Atalhos | null>(null);

type Opcoes = {
  /** Desliga o atalho sem desmontar o componente (botão desabilitado, recurso não liberado). */
  ativo?: boolean;
  /** Vale mesmo com um diálogo aberto. Por padrão, um diálogo aberto segura todos os atalhos. */
  emDialogo?: boolean;
};

/** O componente dono da ação registra o que a tecla faz; a tecla em si mora em `mapa.ts`. */
export function useAtalho(id: IdDoAtalho, manipulador: Manipulador, { ativo = true, emDialogo = false }: Opcoes = {}) {
  const contexto = useContext(ContextoDeAtalhos);
  const ultimo = useRef(manipulador);
  useEffect(() => {
    ultimo.current = manipulador;
  });
  useEffect(() => {
    if (!contexto || !ativo) return;
    return contexto.registrar({ id, executar: (evento) => ultimo.current(evento), emDialogo });
  }, [contexto, id, ativo, emDialogo]);
}

export function useAcionar(): (id: IdDoAtalho) => boolean {
  const contexto = useContext(ContextoDeAtalhos);
  return contexto?.acionar ?? (() => false);
}
