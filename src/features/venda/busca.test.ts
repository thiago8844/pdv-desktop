import { describe, expect, it } from "vitest";

import { analisarBusca } from "./busca";

describe("analisarBusca", () => {
  it("sem multiplicador, busca o texto como está", () => {
    expect(analisarBusca("  copo  ")).toEqual({ quantidade: null, termo: "copo" });
    expect(analisarBusca("7896603440960")).toEqual({ quantidade: null, termo: "7896603440960" });
    expect(analisarBusca("")).toEqual({ quantidade: null, termo: "" });
  });

  it("separa a quantidade do que vem depois do asterisco", () => {
    expect(analisarBusca("3*7896603440960")).toEqual({ quantidade: "3", termo: "7896603440960" });
    expect(analisarBusca(" 12 * copo americano ")).toEqual({ quantidade: "12", termo: "copo americano" });
    expect(analisarBusca("2,5*1001")).toEqual({ quantidade: "2,5", termo: "1001" });
    expect(analisarBusca("0.350*1001")).toEqual({ quantidade: "0.350", termo: "1001" });
  });

  it("enquanto só há a quantidade, espera o produto", () => {
    expect(analisarBusca("3*")).toEqual({ quantidade: "3", termo: "" });
  });

  it("não confunde com nome de produto nem aceita quantidade inválida", () => {
    expect(analisarBusca("2x4")).toEqual({ quantidade: null, termo: "2x4" });
    expect(analisarBusca("0*copo")).toEqual({ quantidade: null, termo: "0*copo" });
    expect(analisarBusca("*copo")).toEqual({ quantidade: null, termo: "*copo" });
    expect(analisarBusca("1,2345*copo")).toEqual({ quantidade: null, termo: "1,2345*copo" });
  });
});
