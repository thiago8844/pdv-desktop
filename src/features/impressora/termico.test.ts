import { describe, expect, it } from "vitest";

import type { ReciboDaVenda } from "@/features/venda/Comprovante";

import { deveAbrirAGaveta, duasColunas, linhasDaPromissoria, linhasDoComprovante, quebrar } from "./termico";

const recibo = (extra: Partial<ReciboDaVenda> = {}): ReciboDaVenda =>
  ({
    operacao_id: "V1",
    numero_local: 7,
    ocorrido_em: "2026-12-22T10:00:00-03:00",
    itens: [
      { nome: "Café torrado e moído premium 500g", quantidade: "2", unidade: "UN", valor_unitario: "22.50", desconto: "5.00", subtotal: "40.00" },
    ],
    bruto: "45.00",
    descontos: "5.00",
    acrescimos: "0.00",
    vendedor: null,
    observacao: null,
    total: "40.00",
    pagamentos: [{ forma: "Dinheiro", valor: "40.00", parcelas: 1, a_prazo: false, parcelas_detalhe: [] }],
    entregue: "50.00",
    troco: "10.00",
    cliente: null,
    clienteDocumento: null,
    operador: "Maria",
    empresa: "Loja do Zé",
    documento: "11.222.333/0001-81",
    ...extra,
  }) as ReciboDaVenda;

describe("texto da impressora térmica", () => {
  it("quebra nas palavras e corta palavra maior que a linha", () => {
    expect(quebrar("Café torrado e moído premium 500g", 16)).toEqual(["Café torrado e", "moído premium", "500g"]);
    expect(quebrar("ABCDEFGHIJKL", 5)).toEqual(["ABCDE", "FGHIJ", "KL"]);
    expect(quebrar("", 10)).toEqual([""]);
  });

  it("alinha o valor à direita e nunca corta o valor", () => {
    expect(duasColunas("TOTAL", "R$ 40,00", 20)).toBe("TOTAL       R$ 40,00");
    expect(duasColunas("Descrição muito comprida mesmo", "R$ 40,00", 20)).toHaveLength(20);
    expect(duasColunas("Descrição muito comprida mesmo", "R$ 40,00", 20).endsWith("R$ 40,00")).toBe(true);
  });

  it("monta o comprovante com todas as linhas na largura da impressora", () => {
    const linhas = linhasDoComprovante(recibo(), 32);
    expect(linhas.every((l) => l.texto.length <= 32)).toBe(true);
    const texto = linhas.map((l) => l.texto).join("\n");
    expect(texto).toContain("Loja do Zé");
    expect(texto).toContain("Não é documento fiscal");
    expect(texto).toContain("Venda nº 7");
    expect(texto).toMatch(/2 UN x 22,50\s+R\$ 45,00/);
    expect(texto).toMatch(/desconto\s+- R\$ 5,00/);
    expect(texto).toMatch(/TOTAL\s+R\$ 40,00/);
    expect(texto).toMatch(/Troco\s+R\$ 10,00/);
    expect(linhas.find((l) => l.texto.startsWith("TOTAL"))?.negrito).toBe(true);
    expect(texto).not.toContain("\u00a0");
  });

  it("sem dinheiro não há troco; a prazo aparece como a receber", () => {
    const texto = linhasDoComprovante(
      recibo({ entregue: null, troco: null, pagamentos: [{ forma: "Crediário", valor: "40.00", parcelas: 2, a_prazo: true, parcelas_detalhe: [] }] }),
      48,
    )
      .map((l) => l.texto)
      .join("\n");
    expect(texto).not.toContain("Troco");
    expect(texto).toContain("Crediário 2x (a receber)");
  });

  it("monta a promissória com as parcelas e o espaço da assinatura", () => {
    const aPrazo = recibo({
      pagamentos: [
        { forma: "Crediário", valor: "100.00", parcelas: 2, a_prazo: true, parcelas_detalhe: [{ numero: 1, valor: "50.00", vencimento: "2027-01-22" }, { numero: 2, valor: "50.00", vencimento: "2027-02-22" }] },
      ],
      cliente: "Maria",
      clienteDocumento: "52998224725",
    });
    const texto = linhasDaPromissoria(aPrazo, 42).map((l) => l.texto).join("\n");
    expect(texto).toContain("NOTA PROMISSÓRIA");
    expect(texto).toMatch(/Parcela 1\/2 venc. 22\/01\/2027\s+R\$ 50,00/);
    expect(texto).toContain("Devedor: Maria");
    expect(texto).toContain("Assinatura do devedor");
    expect(linhasDaPromissoria(aPrazo, 42).every((l) => l.texto.length <= 42)).toBe(true);
  });

  it("decide quando a gaveta abre", () => {
    expect(deveAbrirAGaveta("nunca", recibo())).toBe(false);
    expect(deveAbrirAGaveta("sempre", recibo({ entregue: null, troco: null }))).toBe(true);
    expect(deveAbrirAGaveta("dinheiro", recibo())).toBe(true);
    expect(deveAbrirAGaveta("dinheiro", recibo({ entregue: null, troco: null }))).toBe(false);
  });
});
