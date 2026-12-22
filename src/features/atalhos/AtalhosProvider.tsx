import { useCallback, useEffect, useMemo, useRef, type ReactNode } from "react";

import { AjudaDeAtalhos } from "./AjudaDeAtalhos";
import { ContextoDeAtalhos, type Atalhos, type Registro } from "./contexto";
import { IDS_POR_COMBINACAO, PODE_REPETIR, type IdDoAtalho } from "./mapa";
import { combinacaoDoEvento, estaDigitando, soForaDeCampo, temJanelaAberta } from "./teclas";

/** Teclas do navegador que, no aplicativo instalado, só atrapalham: recarregar perderia a venda em andamento. */
const DO_NAVEGADOR = new Set(["Ctrl+R", "Ctrl+Shift+R", "Ctrl+P", "Ctrl+S", "Ctrl+U"]);

// Um único ouvinte para o aplicativo todo: acha o atalho da tecla e entrega ao componente que o registrou por último
// (a tela de cima). Com um diálogo aberto, só valem os atalhos feitos para diálogo.
export function AtalhosProvider({ children, bloquearTeclasDoNavegador = import.meta.env.PROD }: { children: ReactNode; bloquearTeclasDoNavegador?: boolean }) {
  const registros = useRef<Registro[]>([]);

  const registrar = useCallback((registro: Registro) => {
    registros.current.push(registro);
    return () => {
      registros.current = registros.current.filter((atual) => atual !== registro);
    };
  }, []);

  const executar = useCallback((id: IdDoAtalho, evento: KeyboardEvent | undefined, respeitarJanelas: boolean) => {
    const emJanela = respeitarJanelas && temJanelaAberta();
    for (let indice = registros.current.length - 1; indice >= 0; indice--) {
      const registro = registros.current[indice];
      if (registro.id !== id || (emJanela && !registro.emDialogo)) continue;
      if (registro.executar(evento) !== false) return true;
    }
    return false;
  }, []);

  const acionar = useCallback((id: IdDoAtalho) => executar(id, undefined, true), [executar]);

  useEffect(() => {
    const aoApertar = (evento: KeyboardEvent) => {
      if (evento.isComposing) return;
      const combinacao = combinacaoDoEvento(evento);
      if (!combinacao) return;

      const id = IDS_POR_COMBINACAO.get(combinacao);
      const doNavegador = bloquearTeclasDoNavegador && DO_NAVEGADOR.has(combinacao);
      if (!id) {
        if (doNavegador) evento.preventDefault();
        return;
      }
      if (soForaDeCampo(combinacao) && estaDigitando(evento.target)) return;

      // Segurar a tecla não repete ação de abrir tela ou finalizar, mas também não deixa o navegador agir.
      const tratado = evento.repeat && !PODE_REPETIR.has(id) ? true : executar(id, evento, true);
      // As teclas F não podem cair no navegador (F5 recarrega, F3 procura, F6 vai para o endereço) nem sem ação.
      if (tratado || doNavegador || /^F\d+$/.test(combinacao)) evento.preventDefault();
      // Tecla tratada aqui não chega ao campo em foco: Ctrl+Delete limpa a venda, não apaga letra nem remove item.
      if (tratado) evento.stopPropagation();
    };
    window.addEventListener("keydown", aoApertar, true);
    return () => window.removeEventListener("keydown", aoApertar, true);
  }, [executar, bloquearTeclasDoNavegador]);

  const valor = useMemo<Atalhos>(() => ({ registrar, acionar }), [registrar, acionar]);
  return (
    <ContextoDeAtalhos.Provider value={valor}>
      {children}
      <AjudaDeAtalhos />
    </ContextoDeAtalhos.Provider>
  );
}
