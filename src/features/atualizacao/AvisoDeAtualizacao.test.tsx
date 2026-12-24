// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const comandos = vi.hoisted(() => ({ verificar: vi.fn(), instalar: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<object>()),
  verificarAtualizacao: comandos.verificar,
  instalarAtualizacao: comandos.instalar,
  versaoDoAplicativo: () => Promise.resolve("0.1.0"),
}));

import { AvisoDeAtualizacao } from "./AvisoDeAtualizacao";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const oferta = (extra = {}) => ({
  versao: "0.2.0",
  notas: "Impressora térmica",
  publicada_em: null,
  url: "http://x/arquivo/1",
  nome_do_arquivo: "pdv.AppImage",
  tamanho: 3_145_728,
  obrigatoria: false,
  ...extra,
});

const montar = () =>
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AvisoDeAtualizacao />
    </QueryClientProvider>,
  );

describe("aviso de atualização", () => {
  it("em dia ou sem internet: não mostra nada", async () => {
    comandos.verificar.mockResolvedValue(null);
    const { container } = montar();
    await waitFor(() => expect(comandos.verificar).toHaveBeenCalled());
    expect(container.textContent).toBe("");
    cleanup();
    comandos.verificar.mockRejectedValue({ codigo: "sem_conexao", mensagem: "sem internet" });
    const outro = montar();
    await waitFor(() => expect(comandos.verificar).toHaveBeenCalledTimes(2));
    expect(outro.container.textContent).toBe("");
  });

  it("opcional: faixa que pede confirmação antes de instalar e pode ser adiada", async () => {
    comandos.verificar.mockResolvedValue(oferta());
    comandos.instalar.mockResolvedValue({ resultado: "reiniciando" });
    montar();
    await screen.findByText(/Nova versão 0.2.0 disponível/);
    expect(screen.getByText("Impressora térmica")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /^Atualizar$/ }));
    expect(comandos.instalar).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Atualizar agora" }));
    await waitFor(() => expect(comandos.instalar).toHaveBeenCalledTimes(1));
    await screen.findByText(/vai fechar e abrir sozinho/);
  });

  it("depois: some até a próxima versão", async () => {
    comandos.verificar.mockResolvedValue(oferta());
    montar();
    await screen.findByText(/Nova versão 0.2.0/);
    fireEvent.click(screen.getByRole("button", { name: "Depois" }));
    expect(screen.queryByText(/Nova versão 0.2.0/)).toBeNull();
  });

  it("obrigatória: toma a tela, sem adiar, e instala direto", async () => {
    comandos.verificar.mockResolvedValue(oferta({ obrigatoria: true }));
    comandos.instalar.mockResolvedValue({ resultado: "manual", arquivo: "/tmp/pdv.AppImage" });
    montar();
    await screen.findByText("Atualização obrigatória");
    expect(screen.queryByRole("button", { name: "Depois" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Atualizar agora" }));
    await screen.findByText(/Conclua a instalação/);
  });

  it("falha na instalação aparece em palavras e permite tentar de novo", async () => {
    comandos.verificar.mockResolvedValue(oferta({ obrigatoria: true }));
    comandos.instalar.mockRejectedValue({ codigo: "assinatura_invalida", mensagem: "A assinatura da atualização não confere." });
    montar();
    await screen.findByText("Atualização obrigatória");
    fireEvent.click(screen.getByRole("button", { name: "Atualizar agora" }));
    await screen.findByText(/assinatura da atualização não confere/);
    expect(screen.getByRole("button", { name: "Atualizar agora" })).toBeTruthy();
  });
});
