import { describe, expect, it } from "vitest";

import { esquemaDaAtivacao } from "./esquema";

describe("esquema da ativação", () => {
  it("remove espaços e quebras de linha da chave colada", () => {
    expect(esquemaDaAtivacao.parse({ chave: " CFPDV1.abc\n def " }).chave).toBe("CFPDV1.abcdef");
  });

  it("recusa campo vazio e texto que não é chave", () => {
    expect(esquemaDaAtivacao.safeParse({ chave: "  " }).success).toBe(false);
    expect(esquemaDaAtivacao.safeParse({ chave: "K7QF-3MZP" }).success).toBe(false);
  });
});
