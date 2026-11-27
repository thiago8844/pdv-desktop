import { describe, expect, it } from "vitest";

import { esquemaDaAbertura } from "./esquema";

describe("abertura do caixa", () => {
  it("aceita valores em reais com vírgula ou ponto", () => {
    expect(esquemaDaAbertura.safeParse({ valor: "50", turno: "" }).success).toBe(true);
    expect(esquemaDaAbertura.safeParse({ valor: "50,5", turno: "" }).success).toBe(true);
    expect(esquemaDaAbertura.safeParse({ valor: "0.00", turno: "" }).success).toBe(true);
  });

  it("recusa negativo, mais de duas casas e texto", () => {
    expect(esquemaDaAbertura.safeParse({ valor: "-1", turno: "" }).success).toBe(false);
    expect(esquemaDaAbertura.safeParse({ valor: "1,234", turno: "" }).success).toBe(false);
    expect(esquemaDaAbertura.safeParse({ valor: "cinquenta", turno: "" }).success).toBe(false);
    expect(esquemaDaAbertura.safeParse({ valor: "", turno: "" }).success).toBe(false);
  });
});
