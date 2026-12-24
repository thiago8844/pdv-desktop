// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const comandos = vi.hoisted(() => ({ verificar: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({ ...(await original<object>()), verificarBloqueio: comandos.verificar }));

import { TelaBloqueada } from "./TelaBloqueada";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const montar = () =>
  render(
    <QueryClientProvider client={new QueryClient()}>
      <TelaBloqueada bloqueio={{ mensagem: "x", desde_ms: Date.UTC(2026, 11, 24, 15, 30) }} />
    </QueryClientProvider>,
  );

describe("tela de cliente bloqueado", () => {
  it("diz que o cliente está bloqueado e manda procurar o suporte", () => {
    montar();
    expect(screen.getByText("Cliente bloqueado")).toBeTruthy();
    expect(screen.getByText("Entre em contato com o suporte.")).toBeTruthy();
    expect(screen.getByText(/vendas já feitas estão guardadas/)).toBeTruthy();
  });

  it("conferir agora pergunta ao servidor e avisa quando foi liberado", async () => {
    comandos.verificar.mockResolvedValue(null);
    montar();
    fireEvent.click(screen.getByRole("button", { name: /Conferir agora/ }));
    await waitFor(() => expect(comandos.verificar).toHaveBeenCalledTimes(1));
    await screen.findByText("Acesso liberado.");
  });

  it("conferir e continuar bloqueado não mostra liberado", async () => {
    comandos.verificar.mockResolvedValue({ mensagem: "x", desde_ms: 1 });
    montar();
    fireEvent.click(screen.getByRole("button", { name: /Conferir agora/ }));
    await waitFor(() => expect(comandos.verificar).toHaveBeenCalled());
    expect(screen.queryByText("Acesso liberado.")).toBeNull();
  });
});
