// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

const estado = vi.hoisted(() => ({ caixa: null as unknown, controlar: true, gerente: true }));
const navegar = vi.hoisted(() => vi.fn());
vi.mock("@tanstack/react-router", () => ({ useNavigate: () => navegar }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<object>()),
  versaoDoAplicativo: () => Promise.resolve("0.2.0"),
  sair: vi.fn(),
}));
vi.mock("@/features/caixa/consultas", async () => {
  const { queryOptions } = await import("@tanstack/react-query");
  return {
    consultaDoCaixa: queryOptions({ queryKey: ["caixa"], queryFn: async () => estado.caixa }),
    consultaDaAbertura: queryOptions({ queryKey: ["abertura"], queryFn: async () => ({ controlar_caixa: estado.controlar }) }),
    consultaDaFila: queryOptions({ queryKey: ["fila"], queryFn: async () => ({ pendentes: 2, aviso: null }) }),
    consultaDoResumo: queryOptions({ queryKey: ["resumo"], queryFn: async () => null }),
    consultaDasVendasDoCaixa: queryOptions({ queryKey: ["vendas"], queryFn: async () => [] }),
  };
});
vi.mock("@/features/login/consultas", async () => {
  const { queryOptions } = await import("@tanstack/react-query");
  return {
    consultaDaSessao: queryOptions({
      queryKey: ["sessao"],
      queryFn: async () => ({ operador: { nome: "Maria" }, permissoes: { configurar_pdv: estado.gerente } }),
    }),
  };
});
vi.mock("@/features/terminal/consultas", async () => {
  const { queryOptions } = await import("@tanstack/react-query");
  return {
    consultaDoTerminal: queryOptions({
      queryKey: ["terminal"],
      queryFn: async () => ({ terminal: { nome: "Caixa 1" }, dados: { empresa: { nome_fantasia: "Loja do Zé" } } }),
    }),
  };
});
vi.mock("./sincronizacao", () => ({ useSincronizacaoDoPdv: () => undefined }));
vi.mock("@/features/aparencia/BotaoTelaCheia", () => ({ BotaoTelaCheia: () => <button>Tela cheia</button> }));
vi.mock("@/features/caixa/FecharCaixa", () => ({ FecharCaixa: () => <button>Fechar caixa</button> }));
vi.mock("@/features/caixa/MovimentoDeCaixa", () => ({ MovimentoDeCaixa: ({ tipo }: { tipo: string }) => <button>{tipo}</button> }));
vi.mock("@/features/clientes/ClientesDoPdv", () => ({ ClientesDoPdv: () => <button>Clientes</button> }));
vi.mock("@/features/venda/VendasDoCaixa", () => ({ VendasDoCaixa: () => <button>Vendas</button> }));

import { TelaMenu } from "./TelaMenu";

beforeAll(() => {
  (globalThis as { ResizeObserver?: unknown }).ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
});
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  estado.caixa = null;
  estado.controlar = true;
  estado.gerente = true;
});

const montar = () =>
  render(
    <QueryClientProvider client={new QueryClient()}>
      <TelaMenu />
    </QueryClientProvider>,
  );

describe("menu principal do PDV", () => {
  it("com o caixa aberto: Iniciar vendas e os botões do caixa", async () => {
    estado.caixa = { aberto_em: "2026-12-24T10:00:00-03:00", aberto_por: { nome: "Maria" } };
    montar();
    expect(await screen.findByRole("button", { name: /Iniciar vendas/ })).toBeTruthy();
    for (const nome of ["Vendas", "sangria", "suprimento", "Fechar caixa", "Clientes", "Configurações", "Sair"]) {
      expect(screen.getByRole("button", { name: new RegExp(nome) }), nome).toBeTruthy();
    }
    expect(screen.getByText("Loja do Zé")).toBeTruthy();
    expect(screen.getByText(/2 operações aguardando envio/)).toBeTruthy();
  });

  it("sem o caixa aberto (e controle ligado): oferece abrir o caixa em vez de vender", async () => {
    montar();
    expect(await screen.findByRole("button", { name: /Abrir o caixa/ })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Iniciar vendas/ })).toBeNull();
    expect(screen.queryByRole("button", { name: "Fechar caixa" })).toBeNull();
  });

  it("sem controle de caixa: vende direto, e só o gerente vê Configurações", async () => {
    estado.controlar = false;
    estado.gerente = false;
    montar();
    expect(await screen.findByRole("button", { name: /Iniciar vendas/ })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Configurações/ })).toBeNull();
  });
});
