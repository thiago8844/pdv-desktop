import { describe, expect, it } from "vitest";

import type { ProdutoDoCatalogo } from "@/lib/comandos";

import {
  centavosDe,
  escalar,
  maisUm,
  menosUm,
  somarQuantidades,
  pagamentosDaVenda,
  subtotalDaLinha,
  totalDaVenda,
  valoresDasFormas,
  type Linha,
  type LinhaDePagamento,
} from "./calculos";

const produto = (extra: Partial<ProdutoDoCatalogo> = {}): ProdutoDoCatalogo => ({
  id: 12,
  nome: "Jogo de copos",
  codigo: "1001",
  codigo_barras: null,
  unidade: "JG",
  estoque_inteiro: true,
  preco: "45.90000",
  saldo: null,
  ...extra,
});
const linha = (quantidade: string, extra: Partial<ProdutoDoCatalogo> = {}, preco = ""): Linha => ({
  produto: produto(extra),
  quantidade,
  preco,
  desconto: "",
});

describe("escalar", () => {
  it("aceita vírgula e ponto, e zeros à direita além das casas", () => {
    expect(escalar("50,5", 2)).toBe(5050n);
    expect(escalar("45.90000", 5)).toBe(4_590_000n);
    expect(escalar("1.500", 2)).toBe(150n);
    expect(escalar(",5", 2)).toBe(50n);
  });

  it("recusa texto, negativo, vazio e casas demais", () => {
    for (const texto of ["", " ", "abc", "-1", "1,234", "1.2.3", ","]) expect(escalar(texto, 2)).toBeNull();
  });
});

describe("venda", () => {
  it("calcula o subtotal como o núcleo: duas unidades de 45,90 dão 91,80", () => {
    expect(subtotalDaLinha(linha("2"))).toBe(9180n);
  });

  it("arredonda a metade para cima", () => {
    // 0,5 × 0,01 = 0,005 → 1 centavo
    expect(subtotalDaLinha(linha("0,5", { estoque_inteiro: false, preco: "0.01000" }))).toBe(1n);
  });

  it("recusa quantidade fracionada em estoque inteiro, zero e produto sem preço digitado", () => {
    expect(subtotalDaLinha(linha("1,5"))).toBeNull();
    expect(subtotalDaLinha(linha("0"))).toBeNull();
    expect(subtotalDaLinha(linha("1", { preco: null }))).toBeNull();
    expect(subtotalDaLinha(linha("2", { preco: null }, "3,50"))).toBe(700n);
  });

  it("soma as linhas e fica nulo com carrinho vazio ou linha inválida", () => {
    expect(totalDaVenda([linha("2"), linha("1", { id: 13, preco: "8.20000" })])).toBe(10_000n);
    expect(totalDaVenda([])).toBeNull();
    expect(totalDaVenda([linha("2"), linha("x")])).toBeNull();
  });

  it("soma uma unidade à quantidade", () => {
    expect(maisUm("1")).toBe("2");
    expect(maisUm("1,5")).toBe("2,5");
    expect(maisUm("")).toBe("1");
    expect(somarQuantidades("3", "4")).toBe("7");
    expect(somarQuantidades("0,5", "0,75")).toBe("1,25");
    expect(somarQuantidades("abc", "2")).toBe("2");
    expect(menosUm("3")).toBe("2");
    expect(menosUm("2,5")).toBe("1,5");
    // Não passa de 1: tirar o item da venda é outra ação.
    expect(menosUm("1")).toBe("1");
    expect(menosUm("0,5")).toBe("0,5");
    expect(menosUm("abc")).toBe("abc");
  });
});

describe("formas de pagamento", () => {
  const forma = (chave: number, valor: string): LinhaDePagamento => ({ chave, forma_id: 3, condicao_id: 8, valor });

  it("a forma sem valor recebe o que falta dos itens", () => {
    expect(valoresDasFormas([forma(1, "")], 9180n)).toEqual([9180n]);
    expect(valoresDasFormas([forma(1, "31,80"), forma(2, "")], 9180n)).toEqual([3180n, 6000n]);
    expect(valoresDasFormas([forma(1, ""), forma(2, "20")], 9180n)).toEqual([7180n, 2000n]);
  });

  it("só a primeira forma vazia recebe o que falta, e valor zero ou inválido fica nulo", () => {
    expect(valoresDasFormas([forma(1, ""), forma(2, "")], 9180n)).toEqual([9180n, null]);
    expect(valoresDasFormas([forma(1, "0"), forma(2, "x")], 9180n)).toEqual([null, null]);
    expect(valoresDasFormas([forma(1, "100"), forma(2, "")], 9180n)).toEqual([10_000n, null]);
    expect(valoresDasFormas([forma(1, "")], null)).toEqual([null]);
  });

  it("monta o que vai ao núcleo só quando todas têm valor", () => {
    expect(pagamentosDaVenda([forma(1, "31,80"), forma(2, "")], [3180n, 6000n])).toEqual([
      { forma_id: 3, condicao_id: 8, valor: "31,80" },
      { forma_id: 3, condicao_id: 8, valor: "60,00" },
    ]);
    expect(pagamentosDaVenda([forma(1, "x")], [null])).toBeNull();
    expect(pagamentosDaVenda([], [])).toBeNull();
  });

  it("lê os valores do núcleo, inclusive negativos", () => {
    expect(centavosDe("12.30")).toBe(1230n);
    expect(centavosDe("-0.05")).toBe(-5n);
  });
});
