// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AtalhosProvider } from "./AtalhosProvider";
import { BarraDeAtalhos } from "./BarraDeAtalhos";
import { useAtalho, type Manipulador } from "./contexto";
import type { IdDoAtalho } from "./mapa";

afterEach(cleanup);

function Ouvinte({ id, aoApertar, ativo = true, emDialogo = false }: { id: IdDoAtalho; aoApertar: Manipulador; ativo?: boolean; emDialogo?: boolean }) {
  useAtalho(id, aoApertar, { ativo, emDialogo });
  return null;
}

const montar = (ui: React.ReactNode, bloquear = false) =>
  render(
    <AtalhosProvider bloquearTeclasDoNavegador={bloquear}>
      {ui}
      <input aria-label="campo" />
      <button>botao</button>
    </AtalhosProvider>,
  );

/** Devolve `false` se alguém chamou preventDefault, como o `fireEvent` do testing-library. */
const apertar = (alvo: Element | Window, key: string, extra: KeyboardEventInit = {}) =>
  fireEvent.keyDown(alvo, { key, bubbles: true, cancelable: true, ...extra });

describe("AtalhosProvider", () => {
  it("chama o dono da ação e segura a tecla para o navegador", () => {
    const buscar = vi.fn();
    montar(<Ouvinte id="buscar" aoApertar={buscar} />);
    expect(apertar(document.body, "F2")).toBe(false);
    expect(buscar).toHaveBeenCalledTimes(1);
  });

  it("a tecla tratada não chega ao campo em foco", () => {
    const noCampo = vi.fn();
    montar(<Ouvinte id="limparVenda" aoApertar={() => undefined} />);
    const campo = screen.getByLabelText("campo");
    campo.addEventListener("keydown", noCampo);
    apertar(campo, "Delete", { ctrlKey: true });
    expect(noCampo).not.toHaveBeenCalled();
    // E o que ninguém tratou segue para o campo normalmente.
    apertar(campo, "a", { code: "KeyA" });
    expect(noCampo).toHaveBeenCalledTimes(1);
  });

  it("aceita os apelidos e as combinações pela posição da tecla", () => {
    const finalizar = vi.fn();
    const vendas = vi.fn();
    montar(
      <>
        <Ouvinte id="finalizar" aoApertar={finalizar} />
        <Ouvinte id="vendasDoCaixa" aoApertar={vendas} />
      </>,
    );
    apertar(document.body, "F12");
    apertar(document.body, "Enter", { ctrlKey: true });
    apertar(document.body, "√", { code: "KeyV", altKey: true });
    expect(finalizar).toHaveBeenCalledTimes(2);
    expect(vendas).toHaveBeenCalledTimes(1);
  });

  it("não deixa as teclas F caírem no navegador, nem sem dono", () => {
    montar(null);
    expect(apertar(document.body, "F5")).toBe(false);
    expect(apertar(document.body, "F3")).toBe(false);
    // Teclas fora da tabela seguem normalmente.
    expect(apertar(document.body, "Home")).toBe(true);
    expect(apertar(document.body, "a", { code: "KeyA" })).toBe(true);
  });

  it("teclas soltas não roubam a digitação, mas valem fora dos campos", () => {
    const remover = vi.fn();
    const mais = vi.fn();
    montar(
      <>
        <Ouvinte id="removerItem" aoApertar={remover} />
        <Ouvinte id="maisUm" aoApertar={mais} />
      </>,
    );
    const campo = screen.getByLabelText("campo");
    expect(apertar(campo, "Delete")).toBe(true);
    expect(apertar(campo, "+", { code: "Equal", shiftKey: true })).toBe(true);
    expect(remover).not.toHaveBeenCalled();
    expect(mais).not.toHaveBeenCalled();

    apertar(screen.getByText("botao"), "Delete");
    apertar(document.body, "+", { code: "NumpadAdd" });
    expect(remover).toHaveBeenCalledTimes(1);
    expect(mais).toHaveBeenCalledTimes(1);
  });

  it("teclas F e Alt valem mesmo com o foco num campo de texto", () => {
    const buscar = vi.fn();
    const sangria = vi.fn();
    montar(
      <>
        <Ouvinte id="buscar" aoApertar={buscar} />
        <Ouvinte id="sangria" aoApertar={sangria} />
      </>,
    );
    const campo = screen.getByLabelText("campo");
    apertar(campo, "F2");
    apertar(campo, "s", { code: "KeyS", altKey: true });
    expect(buscar).toHaveBeenCalledTimes(1);
    expect(sangria).toHaveBeenCalledTimes(1);
  });

  it("com um diálogo aberto só valem os atalhos feitos para diálogo", () => {
    const buscar = vi.fn();
    const imprimir = vi.fn();
    montar(
      <>
        <Ouvinte id="buscar" aoApertar={buscar} />
        <Ouvinte id="imprimir" aoApertar={imprimir} emDialogo />
        <div role="dialog" data-state="open" />
      </>,
    );
    expect(apertar(document.body, "F2")).toBe(false); // continua sem cair no navegador
    expect(buscar).not.toHaveBeenCalled();
    apertar(document.body, "p", { code: "KeyP", ctrlKey: true });
    expect(imprimir).toHaveBeenCalledTimes(1);
  });

  it("o último a se registrar vence, e devolver false passa a vez ao anterior", () => {
    const debaixo = vi.fn();
    const decide = vi.fn(() => false as const);
    montar(
      <>
        <Ouvinte id="cliente" aoApertar={debaixo} />
        <Ouvinte id="cliente" aoApertar={decide} />
      </>,
    );
    apertar(document.body, "F4");
    expect(decide).toHaveBeenCalledTimes(1);
    expect(debaixo).toHaveBeenCalledTimes(1);
  });

  it("atalho desligado ou desmontado não responde", () => {
    const buscar = vi.fn();
    const { rerender } = montar(<Ouvinte id="buscar" aoApertar={buscar} ativo={false} />);
    apertar(document.body, "F2");
    expect(buscar).not.toHaveBeenCalled();
    rerender(
      <AtalhosProvider bloquearTeclasDoNavegador={false}>
        <Ouvinte id="buscar" aoApertar={buscar} />
      </AtalhosProvider>,
    );
    apertar(document.body, "F2");
    expect(buscar).toHaveBeenCalledTimes(1);
    rerender(<AtalhosProvider bloquearTeclasDoNavegador={false}>{null}</AtalhosProvider>);
    apertar(document.body, "F2");
    expect(buscar).toHaveBeenCalledTimes(1);
  });

  it("segurar a tecla só repete as ações de subir, descer e somar", () => {
    const cliente = vi.fn();
    const descer = vi.fn();
    montar(
      <>
        <Ouvinte id="cliente" aoApertar={cliente} />
        <Ouvinte id="proximoItem" aoApertar={descer} />
      </>,
    );
    apertar(document.body, "F4");
    apertar(document.body, "F4", { repeat: true });
    apertar(document.body, "ArrowDown");
    apertar(document.body, "ArrowDown", { repeat: true });
    expect(cliente).toHaveBeenCalledTimes(1);
    expect(descer).toHaveBeenCalledTimes(2);
  });

  it("no aplicativo instalado, recarregar e imprimir a página ficam bloqueados", () => {
    montar(null, true);
    expect(apertar(document.body, "r", { code: "KeyR", ctrlKey: true })).toBe(false);
    expect(apertar(document.body, "r", { code: "KeyR", ctrlKey: true, shiftKey: true })).toBe(false);
    expect(apertar(document.body, "p", { code: "KeyP", ctrlKey: true })).toBe(false);
  });

  it("F1 abre e fecha a ajuda, em qualquer tela", () => {
    montar(null);
    expect(screen.queryByText("Atalhos do teclado")).toBeNull();
    act(() => void apertar(document.body, "F1"));
    expect(screen.getByText("Atalhos do teclado")).toBeTruthy();
    expect(screen.getByText("Finalizar a venda")).toBeTruthy();
    act(() => void apertar(document.body, "F1"));
    expect(screen.queryByText("Atalhos do teclado")).toBeNull();
  });
});

describe("BarraDeAtalhos", () => {
  it("mostra as teclas e aciona a ação ao clicar", () => {
    const buscar = vi.fn();
    montar(
      <>
        <Ouvinte id="buscar" aoApertar={buscar} />
        <BarraDeAtalhos />
      </>,
    );
    fireEvent.click(screen.getByRole("button", { name: /Buscar/ }));
    expect(buscar).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("navigation", { name: "Atalhos do teclado" }).textContent).toContain("F12");
  });
});
