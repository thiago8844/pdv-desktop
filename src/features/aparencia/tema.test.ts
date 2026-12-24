// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";

import { aplicarTema, temaSalvo } from "./tema";

afterEach(() => {
  localStorage.clear();
  document.documentElement.classList.remove("dark");
});

describe("tema do PDV", () => {
  it("o escuro (preto e verde) liga a classe dark e fica guardado; o claro (branco e verde) desliga", () => {
    aplicarTema("escuro");
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(temaSalvo()).toBe("escuro");
    aplicarTema("claro");
    expect(document.documentElement.classList.contains("dark")).toBe(false);
    expect(temaSalvo()).toBe("claro");
  });

  it("aplicar sem guardar não muda a escolha salva", () => {
    aplicarTema("claro");
    aplicarTema("escuro", false);
    expect(temaSalvo()).toBe("claro");
  });
});
