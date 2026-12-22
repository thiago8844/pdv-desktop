// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ConfiguracaoNfce } from "@/lib/comandos";

const comandos = vi.hoisted(() => ({ ler: vi.fn(), salvar: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<typeof import("@/lib/comandos")>()),
  lerConfiguracaoNfce: comandos.ler,
  salvarConfiguracaoNfce: comandos.salvar,
}));

import { ConfiguracaoDaNfce } from "./ConfiguracaoDaNfce";

vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const completa: ConfiguracaoNfce = {
  modulo_ativo: true,
  ativo: true,
  serie: 1,
  proximo_numero: 500,
  csc_id: "1",
  csc_preenchido: true,
  csc_final: "1234",
  ambiente: "homologacao",
  token_configurado: true,
  certificado: { nome: null, validade: null, dias_restantes: null, situacao: "desconhecida" },
  politica: "nfc_perguntar",
  simulado: true,
  pronto: true,
  pendencias: [],
  pode_editar: true,
};

const montar = () =>
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      {/* O diálogo vive dentro do formulário de configurações: o submit dele não pode subir. */}
      <form onSubmit={(evento) => { evento.preventDefault(); salvouOFormularioDePai(); }}>
        <ConfiguracaoDaNfce />
      </form>
    </QueryClientProvider>,
  );
const salvouOFormularioDePai = vi.fn();

describe("ConfiguracaoDaNfce", () => {
  it("mostra o resumo, o aviso de ambiente simulado e o CSC só pelo final", async () => {
    comandos.ler.mockResolvedValue(completa);
    montar();
    expect(await screen.findByText("NFC-e pronta para emitir.")).toBeTruthy();
    expect(screen.getByText(/emissor é simulado/)).toBeTruthy();
    expect(screen.getByText("ID 1 · termina em 1234")).toBeTruthy();
    expect(screen.getByText("Homologação (teste)")).toBeTruthy();
  });

  it("lista o que falta quando a configuração não está pronta", async () => {
    comandos.ler.mockResolvedValue({ ...completa, pronto: false, pendencias: ["Informe o CSC e o ID do CSC da NFC-e."], csc_preenchido: false });
    montar();
    expect(await screen.findByText("Informe o CSC e o ID do CSC da NFC-e.")).toBeTruthy();
    expect(screen.getByText("Não informado")).toBeTruthy();
  });

  it("sem conexão diz o que houve e deixa tentar de novo", async () => {
    comandos.ler.mockRejectedValue({ codigo: "sem_conexao", mensagem: "Não foi possível falar com o ClickFinanças. Confira a internet." });
    montar();
    expect(await screen.findByText(/Confira a internet/)).toBeTruthy();
    expect(screen.getByRole("button", { name: /Tentar de novo/ })).toBeTruthy();
  });

  it("confere antes de enviar, salva sem o CSC em branco e não aciona o formulário de fora", async () => {
    comandos.ler.mockResolvedValue(completa);
    comandos.salvar.mockResolvedValue({ ...completa, serie: 2, proximo_numero: 700 });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: "Configurar NFC-e" }));

    const serie = await screen.findByLabelText("Série");
    fireEvent.change(serie, { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "Salvar NFC-e" }));
    expect(await screen.findByText("Informe a série da NFC-e.")).toBeTruthy();
    expect(comandos.salvar).not.toHaveBeenCalled();

    fireEvent.change(serie, { target: { value: "2" } });
    fireEvent.change(screen.getByLabelText("Próximo número"), { target: { value: "700" } });
    fireEvent.click(screen.getByRole("button", { name: "Salvar NFC-e" }));
    await waitFor(() => expect(comandos.salvar).toHaveBeenCalledWith({ ativo: true, serie: 2, proximo_numero: 700, csc_id: "1", csc: null }));
    expect(salvouOFormularioDePai).not.toHaveBeenCalled();
  });

  it("mostra a recusa do servidor dentro do diálogo", async () => {
    comandos.ler.mockResolvedValue(completa);
    comandos.salvar.mockRejectedValue({ codigo: "dados_invalidos", mensagem: "A última nota desta série já usou o número 20. Informe 21 ou mais." });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: "Configurar NFC-e" }));
    fireEvent.click(await screen.findByRole("button", { name: "Salvar NFC-e" }));
    expect(await screen.findByText(/já usou o número 20/)).toBeTruthy();
  });

  it("quem não tem permissão fiscal só vê", async () => {
    comandos.ler.mockResolvedValue({ ...completa, pode_editar: false });
    montar();
    fireEvent.click(await screen.findByRole("button", { name: "Configurar NFC-e" }));
    expect(await screen.findByText(/pode ver, mas não alterar/)).toBeTruthy();
    expect((screen.getByRole("button", { name: "Salvar NFC-e" }) as HTMLButtonElement).disabled).toBe(true);
  });
});
