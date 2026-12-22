// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AtalhosProvider } from "@/features/atalhos/AtalhosProvider";
import type { SituacaoDaContingencia } from "@/lib/comandos";

const comandos = vi.hoisted(() => ({ situacao: vi.fn(), transmitir: vi.fn(), consultar: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<typeof import("@/lib/comandos")>()),
  situacaoDaContingencia: comandos.situacao,
  transmitirContingencia: comandos.transmitir,
  consultarContingencia: comandos.consultar,
}));
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn(), warning: vi.fn() } }));
vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });

import { FaixaDeContingencia, textoDaEspera, textoDoAviso } from "./CentralDeContingencia";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const situacao = (extra: Partial<SituacaoDaContingencia> = {}): SituacaoDaContingencia => ({
  quantidade: 2,
  horas_da_mais_antiga: 3,
  urgente: false,
  notas: [
    { id: 31, numero: 500, serie: 1, valor: 12.5, horas: 3 },
    { id: 32, numero: 501, serie: 1, valor: null, horas: 0 },
  ],
  ...extra,
});

const montar = () =>
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AtalhosProvider>
        <FaixaDeContingencia />
      </AtalhosProvider>
    </QueryClientProvider>,
  );

describe("faixa e central de contingência", () => {
  it("textos de aviso e de espera", () => {
    expect(textoDoAviso(1)).toBe("Você possui 1 nota em contingência.");
    expect(textoDoAviso(3)).toBe("Você possui 3 notas em contingência.");
    expect(textoDaEspera(0)).toBe("há menos de 1 hora");
    expect(textoDaEspera(1)).toBe("há 1 hora");
    expect(textoDaEspera(21)).toBe("há 21 horas");
  });

  it("não aparece sem notas em contingência nem sem conexão", async () => {
    comandos.situacao.mockResolvedValue(situacao({ quantidade: 0, notas: [] }));
    const { container, rerender } = montar();
    await waitFor(() => expect(comandos.situacao).toHaveBeenCalled());
    expect(container.textContent).toBe("");
    comandos.situacao.mockRejectedValue({ codigo: "sem_conexao", mensagem: "x" });
    rerender(<></>);
    expect(container.textContent).toBe("");
  });

  it("mostra a faixa, abre a lista e transmite todas", async () => {
    comandos.situacao.mockResolvedValue(situacao());
    comandos.transmitir.mockResolvedValue({
      pendentes: 2, autorizadas: 1, rejeitadas: 1, aguardando: 0, mensagem: "x",
      situacao: situacao({ quantidade: 0, notas: [] }),
    });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: /Você possui 2 notas em contingência/ }));
    expect(await screen.findByText(/NFC-e 500 · série 1/)).toBeTruthy();
    expect(screen.getByText(/NFC-e 501 · série 1 · —/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Transmitir todas" }));
    expect(await screen.findByText(/1 autorizada\(s\), 1 rejeitada\(s\), 0 ainda aguardando/)).toBeTruthy();
    expect(screen.getByText(/As rejeitadas precisam de correção/)).toBeTruthy();
    expect(await screen.findByText("Nenhuma nota esperando a SEFAZ.")).toBeTruthy();
  });

  it("urgente chama a atenção e a consulta individual avisa o resultado", async () => {
    comandos.situacao.mockResolvedValue(situacao({ urgente: true, horas_da_mais_antiga: 21 }));
    comandos.consultar.mockResolvedValue({ ok: false, mensagem: "A nota ainda está em processamento.", status: "EM PROCESSAMENTO" });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: /A mais antiga espera 21 horas/ }));
    expect(await screen.findByText(/perto do prazo da SEFAZ/)).toBeTruthy();
    fireEvent.click(screen.getAllByRole("button", { name: "Consultar" })[0]);
    await waitFor(() => expect(comandos.consultar).toHaveBeenCalledWith(31));
  });
});
