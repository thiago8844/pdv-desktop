import { describe, expect, it } from "vitest";

import { mensagemFiscalDoProduto } from "./AvisoFiscalDoProduto";

const incompletos = [{ id: 12, nome: "Café", problemas: ["Sem código NCM.", "Sem origem da mercadoria."] }];

describe("aviso fiscal do produto", () => {
  it("monta a mensagem com o que falta", () => {
    expect(mensagemFiscalDoProduto(12, incompletos)).toContain("Sem código NCM. Sem origem da mercadoria.");
    expect(mensagemFiscalDoProduto(12, incompletos)).toContain("A venda segue");
  });

  it("produto em ordem não tem aviso", () => {
    expect(mensagemFiscalDoProduto(99, incompletos)).toBeNull();
  });
});
