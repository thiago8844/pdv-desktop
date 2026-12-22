// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AtalhosProvider } from "@/features/atalhos/AtalhosProvider";
import type { NotaDaVenda, VendaDoCaixa } from "@/lib/comandos";

const comandos = vi.hoisted(() => ({ vendas: vi.fn(), nota: vi.fn(), cancelar: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<typeof import("@/lib/comandos")>()),
  vendasDoCaixa: comandos.vendas,
  notaDaVenda: comandos.nota,
  cancelarVenda: comandos.cancelar,
}));
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn(), warning: vi.fn() } }));
vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });

import { VendasDoCaixa } from "./VendasDoCaixa";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const venda: VendaDoCaixa = {
  operacao_id: "V1",
  numero_local: 3,
  ocorrido_em: "2026-12-22T10:00:00-03:00",
  total: "91.80",
  formas: ["Dinheiro"],
  enviada: true,
  cancelada: false,
  pode_cancelar: true,
};

const nota = (situacao: NotaDaVenda["situacao"]) =>
  ({ venda: "V1", situacao, nfce_id: 31, numero: 500, serie: 1, chave: "3".repeat(44), imprimivel: true, codigo: null, mensagem: null, erros: [], cpf: null, email: null, tentativas: 1, atualizado_em: "" }) as NotaDaVenda;

const abrirOCancelamento = async () => {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AtalhosProvider>
        <VendasDoCaixa />
      </AtalhosProvider>
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: /Vendas/ }));
  fireEvent.click(await screen.findByRole("button", { name: "Cancelar" }));
};

describe("cancelamento da venda com NFC-e", () => {
  it("sem nota: pede só o motivo e não cancela nota", async () => {
    comandos.vendas.mockResolvedValue([venda]);
    comandos.nota.mockResolvedValue(null);
    comandos.cancelar.mockResolvedValue(undefined);
    await abrirOCancelamento();

    expect(screen.queryByRole("note")).toBeNull();
    fireEvent.change(screen.getByLabelText("Motivo"), { target: { value: "troca" } });
    fireEvent.click(screen.getByRole("button", { name: "Cancelar venda" }));
    await waitFor(() => expect(comandos.cancelar).toHaveBeenCalledWith("V1", "troca", false));
  });

  it("nota autorizada: explica os dois passos, exige 15 caracteres e cancela a nota junto", async () => {
    comandos.vendas.mockResolvedValue([venda]);
    comandos.nota.mockResolvedValue(nota("autorizada"));
    comandos.cancelar.mockResolvedValue(undefined);
    await abrirOCancelamento();

    expect(await screen.findByRole("note")).toBeTruthy();
    const motivo = screen.getByLabelText("Motivo (justificativa da NFC-e)");
    const botao = screen.getByRole("button", { name: "Cancelar NFC-e e venda" }) as HTMLButtonElement;
    fireEvent.change(motivo, { target: { value: "troca" } });
    expect(botao.disabled).toBe(true);

    fireEvent.change(motivo, { target: { value: "Cliente desistiu da compra" } });
    expect(botao.disabled).toBe(false);
    fireEvent.click(botao);
    await waitFor(() => expect(comandos.cancelar).toHaveBeenCalledWith("V1", "Cliente desistiu da compra", true));
  });

  it("nota rejeitada ou cancelada não pede justificativa", async () => {
    comandos.vendas.mockResolvedValue([venda]);
    comandos.nota.mockResolvedValue(nota("cancelada"));
    await abrirOCancelamento();
    await waitFor(() => expect(comandos.nota).toHaveBeenCalled());
    expect(screen.queryByRole("note")).toBeNull();
    expect(screen.getByRole("button", { name: "Cancelar venda" })).toBeTruthy();
  });
});
