// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AtalhosProvider } from "@/features/atalhos/AtalhosProvider";
import type { PendenciaFiscal } from "@/lib/comandos";

const comandos = vi.hoisted(() => ({ lista: vi.fn(), emitir: vi.fn(), reenviar: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<typeof import("@/lib/comandos")>()),
  pendenciasFiscais: comandos.lista,
  emitirNfce: comandos.emitir,
  reenviarNfcePendentes: comandos.reenviar,
}));
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn(), warning: vi.fn() } }));
vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });

import { FaixaDePendencias, ehUrgente, orientacaoDaPendencia, textoDaIdade, textoDasPendencias } from "./CentralDePendencias";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const pendencia = (extra: Partial<PendenciaFiscal>): PendenciaFiscal => ({
  venda: "V1",
  numero_local: 7,
  ocorrido_em: "2026-12-22T10:00:00-03:00",
  total: "10.00",
  motivo: "nao_saiu",
  codigo: null,
  mensagem: null,
  erros: [],
  tentativas: 1,
  cpf: null,
  email: null,
  atualizado_em: "2026-12-22T10:01:00-03:00",
  horas: 1,
  pode_tentar_de_novo: true,
  ...extra,
});

const montar = () =>
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AtalhosProvider>
        <FaixaDePendencias />
      </AtalhosProvider>
    </QueryClientProvider>,
  );

describe("central de pendências fiscais", () => {
  it("textos de aviso", () => {
    expect(textoDasPendencias(1)).toBe("1 NFC-e precisa de atenção.");
    expect(textoDasPendencias(3)).toBe("3 NFC-e precisam de atenção.");
  });

  it("sem pendência a faixa não aparece", async () => {
    comandos.lista.mockResolvedValue([]);
    const { container } = montar();
    await waitFor(() => expect(comandos.lista).toHaveBeenCalled());
    expect(container.textContent).toBe("");
  });

  it("rejeitada mostra o motivo e permite tentar sem CPF; incerta manda chamar o gerente", async () => {
    comandos.lista.mockResolvedValue([
      pendencia({ venda: "V1", motivo: "rejeitada", mensagem: "Cadastro incompleto.", erros: ["Sem NCM."], cpf: "52998224725" }),
      pendencia({ venda: "V2", motivo: "incerta", pode_tentar_de_novo: false, total: "20.00" }),
    ]);
    comandos.emitir.mockResolvedValue({ situacao: "autorizada", mensagem: null });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: /2 NFC-e precisam de atenção/ }));

    expect(await screen.findByText("Cadastro incompleto.")).toBeTruthy();
    expect(screen.getByText("Sem NCM.")).toBeTruthy();
    expect(screen.getByText(/NÃO emita de novo/)).toBeTruthy();
    // incerta não tem botão de tentar: só a rejeitada
    expect(screen.getAllByRole("button", { name: "Tentar de novo" })).toHaveLength(1);

    fireEvent.click(screen.getByRole("button", { name: "Sem CPF" }));
    await waitFor(() => expect(comandos.emitir).toHaveBeenCalledWith("V1", null, null));
  });

  it("tenta todas as que não saíram e mostra o resumo", async () => {
    comandos.lista.mockResolvedValue([pendencia({ venda: "V1" }), pendencia({ venda: "V2", motivo: "interrompida" }), pendencia({ venda: "V3", motivo: "rejeitada" })]);
    comandos.reenviar.mockResolvedValue({ tentadas: 2, emitidas: 2, rejeitadas: 0, falharam: 0, interrompido: false, mensagem: "2 emitida(s)" });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: /3 NFC-e precisam de atenção/ }));
    fireEvent.click(await screen.findByRole("button", { name: "Tentar todas que não saíram" }));
    await waitFor(() => expect(comandos.reenviar).toHaveBeenCalledTimes(1));
  });

  it("só rejeitadas e incertas: o botão de tentar todas fica desligado", async () => {
    comandos.lista.mockResolvedValue([pendencia({ motivo: "rejeitada" })]);
    montar();
    fireEvent.click(await screen.findByRole("button", { name: /1 NFC-e precisa de atenção/ }));
    const botao = (await screen.findByRole("button", { name: "Tentar todas que não saíram" })) as HTMLButtonElement;
    expect(botao.disabled).toBe(true);
  });

  it("venda sem NFC-e: mostra a idade, vira urgente depois de 20 horas e entra no reenvio em massa", async () => {
    expect(textoDaIdade(0)).toBe("agora há pouco");
    expect(textoDaIdade(5)).toBe("há 5 horas");
    expect(textoDaIdade(72)).toBe("há 3 dias");
    expect(ehUrgente(pendencia({ motivo: "sem_nota", horas: 19 }))).toBe(false);
    expect(ehUrgente(pendencia({ motivo: "sem_nota", horas: 21 }))).toBe(true);
    expect(ehUrgente(pendencia({ motivo: "incerta", horas: 99 }))).toBe(false);

    comandos.lista.mockResolvedValue([pendencia({ motivo: "sem_nota", horas: 26, total: "10.00" })]);
    comandos.reenviar.mockResolvedValue({ tentadas: 1, emitidas: 1, rejeitadas: 0, falharam: 0, interrompido: false, mensagem: "1 emitida(s)" });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: /mais de 20 horas/ }));
    expect(await screen.findByText("Venda sem NFC-e")).toBeTruthy();
    expect(screen.getByText("Urgente")).toBeTruthy();
    expect(screen.getByText(/há 1 dia|há 26 horas/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Tentar todas que não saíram" }));
    await waitFor(() => expect(comandos.reenviar).toHaveBeenCalledTimes(1));
  });

  it("certificado vencido e token inválido orientam sobre o sistema, não sobre o cadastro", () => {
    expect(orientacaoDaPendencia(pendencia({ motivo: "rejeitada", codigo: "nfce_certificado" }))).toContain("certificado digital");
    expect(orientacaoDaPendencia(pendencia({ motivo: "rejeitada", codigo: "nfce_token_invalido" }))).toContain("suporte");
    expect(orientacaoDaPendencia(pendencia({ motivo: "rejeitada", codigo: "nfce_dados_invalidos" }))).toContain("A SEFAZ recusou");
  });
});
