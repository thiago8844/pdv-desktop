// @vitest-environment jsdom
import { describe, expect, it } from "vitest";

import { ATALHOS, IDS_DOS_ATALHOS, IDS_POR_COMBINACAO, atalhoDaForma, GRUPOS } from "./mapa";
import { combinacaoDoEvento, estaDigitando, partesNaTela, soForaDeCampo, temJanelaAberta, type EventoDeTecla } from "./teclas";

const evento = (key: string, extra: Partial<EventoDeTecla> = {}): EventoDeTecla => ({
  key,
  code: "",
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...extra,
});

describe("combinacaoDoEvento", () => {
  it("lê as teclas de função e as nomeadas", () => {
    expect(combinacaoDoEvento(evento("F2"))).toBe("F2");
    expect(combinacaoDoEvento(evento("F12"))).toBe("F12");
    expect(combinacaoDoEvento(evento("Enter", { ctrlKey: true }))).toBe("Ctrl+Enter");
    expect(combinacaoDoEvento(evento("Delete", { ctrlKey: true }))).toBe("Ctrl+Delete");
    expect(combinacaoDoEvento(evento("ArrowDown"))).toBe("ArrowDown");
    expect(combinacaoDoEvento(evento("Enter", { code: "NumpadEnter" }))).toBe("Enter");
  });

  it("lê letras e dígitos pela posição da tecla, mesmo quando o Alt troca o caractere (macOS)", () => {
    expect(combinacaoDoEvento(evento("√", { code: "KeyV", altKey: true }))).toBe("Alt+V");
    expect(combinacaoDoEvento(evento("¡", { code: "Digit1", altKey: true }))).toBe("Alt+1");
    expect(combinacaoDoEvento(evento("5", { code: "Numpad5", altKey: true }))).toBe("Alt+5");
  });

  it("trata o Command como Ctrl e mantém a ordem Ctrl, Alt, Shift", () => {
    expect(combinacaoDoEvento(evento("Enter", { metaKey: true }))).toBe("Ctrl+Enter");
    expect(combinacaoDoEvento(evento("F6", { shiftKey: true, altKey: true, ctrlKey: true }))).toBe("Ctrl+Alt+Shift+F6");
  });

  it("vale + - * pelo caractere, com ou sem Shift (no ABNT2 o + e o * pedem Shift)", () => {
    expect(combinacaoDoEvento(evento("+", { code: "Equal", shiftKey: true }))).toBe("+");
    expect(combinacaoDoEvento(evento("+", { code: "NumpadAdd" }))).toBe("+");
    expect(combinacaoDoEvento(evento("*", { code: "Digit8", shiftKey: true }))).toBe("*");
    expect(combinacaoDoEvento(evento("-", { code: "Minus" }))).toBe("-");
  });

  it("ignora o que não é atalho", () => {
    expect(combinacaoDoEvento(evento("Shift", { code: "ShiftLeft", shiftKey: true }))).toBeNull();
    expect(combinacaoDoEvento(evento("Dead", { code: "Quote" }))).toBeNull();
    expect(combinacaoDoEvento(evento("F13"))).toBeNull();
  });
});

describe("soForaDeCampo", () => {
  it("só as teclas soltas disputam com a digitação", () => {
    for (const solta of ["Delete", "ArrowUp", "ArrowDown", "+", "-"]) expect(soForaDeCampo(solta), solta).toBe(true);
    for (const livre of ["F2", "F12", "Escape", "Alt+V", "Ctrl+Enter", "Ctrl+Delete"]) expect(soForaDeCampo(livre), livre).toBe(false);
  });
});

describe("estaDigitando", () => {
  it("reconhece campos de texto e ignora botões, caixas de marcar e campos só de leitura", () => {
    const campo = (html: string) => {
      document.body.innerHTML = html;
      return document.body.firstElementChild;
    };
    expect(estaDigitando(campo('<input type="text" />'))).toBe(true);
    expect(estaDigitando(campo("<input />"))).toBe(true);
    expect(estaDigitando(campo("<textarea></textarea>"))).toBe(true);
    expect(estaDigitando(campo('<input type="checkbox" />'))).toBe(false);
    expect(estaDigitando(campo("<input readonly />"))).toBe(false);
    expect(estaDigitando(campo("<button>ok</button>"))).toBe(false);
    expect(estaDigitando(document.body)).toBe(false);
    expect(estaDigitando(null)).toBe(false);
  });
});

describe("temJanelaAberta", () => {
  it("só conta diálogo ou lista de seleção abertos, não os que estão fechando", () => {
    document.body.innerHTML = '<div role="dialog" data-state="closed"></div>';
    expect(temJanelaAberta()).toBe(false);
    document.body.innerHTML = '<div role="dialog" data-state="open"></div>';
    expect(temJanelaAberta()).toBe(true);
    document.body.innerHTML = '<div data-slot="select-content" data-state="open"></div>';
    expect(temJanelaAberta()).toBe(true);
    document.body.innerHTML = '<ul role="listbox"></ul>';
    expect(temJanelaAberta()).toBe(false);
  });
});

describe("partesNaTela", () => {
  it("separa as teclas e usa símbolos curtos", () => {
    expect(partesNaTela("Ctrl+Enter")).toEqual(["Ctrl", "Enter"]);
    expect(partesNaTela("ArrowUp")).toEqual(["↑"]);
    expect(partesNaTela("Ctrl+Delete")).toEqual(["Ctrl", "Del"]);
    expect(partesNaTela("+")).toEqual(["+"]);
    expect(partesNaTela("Alt+-")).toEqual(["Alt", "-"]);
  });
});

describe("a tabela de atalhos", () => {
  it("não repete combinação entre atalhos", () => {
    const todas = IDS_DOS_ATALHOS.flatMap((id) => ATALHOS[id].teclas);
    expect(new Set(todas).size).toBe(todas.length);
    expect(IDS_POR_COMBINACAO.size).toBe(todas.length);
  });

  it("só usa combinações que o leitor de teclado sabe produzir", () => {
    const gerar = (key: string, code: string, extra: Partial<EventoDeTecla>) => combinacaoDoEvento(evento(key, { code, ...extra }));
    for (const tecla of IDS_DOS_ATALHOS.flatMap((id) => ATALHOS[id].teclas)) {
      const partes = tecla.split(/\+(?=.)/);
      const principal = partes[partes.length - 1];
      const modificadores = { ctrlKey: partes.includes("Ctrl"), altKey: partes.includes("Alt"), shiftKey: partes.includes("Shift") };
      const lida = /^[A-Z]$/.test(principal)
        ? gerar(principal.toLowerCase(), `Key${principal}`, modificadores)
        : /^\d$/.test(principal)
          ? gerar(principal, `Digit${principal}`, modificadores)
          : gerar(principal, "", modificadores);
      expect(lida, tecla).toBe(tecla);
    }
  });

  it("não ocupa as teclas do sistema (Alt+F4, Ctrl+C/V/X/A/Z; F11 é a tela cheia do próprio PDV)", () => {
    const todas = new Set<string>(IDS_DOS_ATALHOS.flatMap((id) => ATALHOS[id].teclas));
    for (const reservada of ["Alt+F4", "Ctrl+C", "Ctrl+V", "Ctrl+X", "Ctrl+A", "Ctrl+Z", "Ctrl+Y"]) {
      expect(todas.has(reservada), reservada).toBe(false);
    }
  });

  it("põe cada atalho num grupo conhecido e numera as formas de pagamento de 1 a 9", () => {
    for (const id of IDS_DOS_ATALHOS) expect(GRUPOS).toContain(ATALHOS[id].grupo);
    expect(atalhoDaForma(1)).toBe("forma1");
    expect(atalhoDaForma(9)).toBe("forma9");
    expect(atalhoDaForma(0)).toBeNull();
    expect(atalhoDaForma(10)).toBeNull();
  });
});
