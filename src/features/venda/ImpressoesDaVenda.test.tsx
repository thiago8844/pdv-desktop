// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AtalhosProvider } from "@/features/atalhos/AtalhosProvider";

const imprimir = vi.hoisted(() => vi.fn());
const termico = vi.hoisted(() => vi.fn());
vi.mock("./impressao", () => ({ imprimirDocumento: imprimir }));
vi.mock("@/lib/comandos", async (original) => ({ ...(await original<object>()), imprimirTermico: termico }));

import type { ReciboDaVenda } from "./Comprovante";
import { ImpressoesDaVenda } from "./ImpressoesDaVenda";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.useRealTimers();
});

const recibo = (aPrazo: boolean): ReciboDaVenda =>
  ({
    operacao_id: "V1",
    numero_local: 7,
    ocorrido_em: "2026-12-22T10:00:00-03:00",
    itens: [],
    bruto: "100.00",
    descontos: "0.00",
    acrescimos: "0.00",
    vendedor: null,
    observacao: null,
    total: "100.00",
    pagamentos: [
      aPrazo
        ? { forma: "Crediário", valor: "100.00", parcelas: 2, a_prazo: true, parcelas_detalhe: [{ numero: 1, valor: "50.00", vencimento: "2027-01-22" }, { numero: 2, valor: "50.00", vencimento: "2027-02-22" }] }
        : { forma: "Dinheiro", valor: "100.00", parcelas: 1, a_prazo: false, parcelas_detalhe: [{ numero: 1, valor: "100.00", vencimento: "2026-12-22" }] },
    ],
    entregue: null,
    troco: null,
    cliente: "Maria",
    clienteDocumento: "52998224725",
    operador: "João",
    empresa: "Loja",
    documento: "11222333000181",
  }) as ReciboDaVenda;

const montar = (r: ReciboDaVenda, comprovante: "DESATIVADO" | "CLIQUE" | "AUTOMATICA", promissoria: "DESATIVADO" | "CLIQUE") =>
  render(
    <AtalhosProvider>
      <ImpressoesDaVenda recibo={r} comprovante={comprovante} promissoria={promissoria} />
    </AtalhosProvider>,
  );

describe("o que imprimir depois da venda", () => {
  it("não imprimir: nada na tela e nada impresso", () => {
    const { container } = montar(recibo(false), "DESATIVADO", "DESATIVADO");
    expect(container.textContent).toBe("");
    expect(imprimir).not.toHaveBeenCalled();
  });

  it("perguntar: só imprime se o operador pedir, e pode dizer não", () => {
    montar(recibo(false), "CLIQUE", "DESATIVADO");
    expect(screen.getByText("Imprimir o comprovante?")).toBeTruthy();
    expect(imprimir).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: /^Imprimir/ }));
    expect(imprimir).toHaveBeenCalledWith("comprovante");
    expect(screen.getByText(/enviado para a impressão/)).toBeTruthy();
    cleanup();
    montar(recibo(false), "CLIQUE", "DESATIVADO");
    fireEvent.click(screen.getByRole("button", { name: "Não" }));
    expect(screen.queryByText("Imprimir o comprovante?")).toBeNull();
  });

  it("automático: imprime sozinho uma vez", () => {
    vi.useFakeTimers();
    montar(recibo(false), "AUTOMATICA", "DESATIVADO");
    vi.advanceTimersByTime(500);
    expect(imprimir).toHaveBeenCalledTimes(1);
    expect(imprimir).toHaveBeenCalledWith("comprovante");
  });

  it("nota promissória: só pergunta quando há parcela a prazo e a configuração permite", () => {
    montar(recibo(false), "DESATIVADO", "CLIQUE");
    expect(screen.queryByText(/nota promissória/)).toBeNull();
    cleanup();
    montar(recibo(true), "DESATIVADO", "DESATIVADO");
    expect(screen.queryByText(/nota promissória/)).toBeNull();
    cleanup();
    montar(recibo(true), "DESATIVADO", "CLIQUE");
    fireEvent.click(screen.getByRole("button", { name: /^Imprimir/ }));
    expect(imprimir).toHaveBeenCalledWith("promissoria");
    expect(document.body.textContent).toContain("NOTA PROMISSÓRIA");
    expect(document.body.textContent).toContain("22/02/2027");
  });

  it("com impressora térmica: manda o texto à impressora e não abre a impressão do sistema", () => {
    termico.mockResolvedValue(undefined);
    render(
      <AtalhosProvider>
        <ImpressoesDaVenda
          recibo={recibo(false)}
          comprovante="CLIQUE"
          promissoria="DESATIVADO"
          termica={{ conexao: { tipo: "rede", endereco: "10.0.0.5", porta: 9100 }, colunas: 32, cortar: true, abrir_gaveta: "nunca", pino_da_gaveta: 0, pagina_de_codigos: 2 }}
        />
      </AtalhosProvider>,
    );
    fireEvent.click(screen.getByRole("button", { name: /^Imprimir/ }));
    expect(imprimir).not.toHaveBeenCalled();
    expect(termico).toHaveBeenCalledTimes(1);
    const linhas = termico.mock.calls[0][0] as { texto: string }[];
    expect(linhas.length).toBeGreaterThan(5);
    expect(linhas.every((l) => l.texto.length <= 32)).toBe(true);
  });
});
