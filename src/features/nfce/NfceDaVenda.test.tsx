// @vitest-environment jsdom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { AtalhosProvider } from "@/features/atalhos/AtalhosProvider";
import type { NotaDaVenda } from "@/lib/comandos";

const comandos = vi.hoisted(() => ({ emitir: vi.fn(), nota: vi.fn(), danfe: vi.fn() }));
vi.mock("@/lib/comandos", async (original) => ({
  ...(await original<typeof import("@/lib/comandos")>()),
  emitirNfce: comandos.emitir,
  notaDaVenda: comandos.nota,
  imprimirDanfe: comandos.danfe,
}));
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn(), warning: vi.fn() } }));

import { NfceDaVenda, chaveEmBlocos } from "./NfceDaVenda";

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const nota = (extra: Partial<NotaDaVenda>): NotaDaVenda => ({
  venda: "V1",
  situacao: "autorizada",
  nfce_id: 31,
  numero: 500,
  serie: 1,
  chave: "3".repeat(44),
  imprimivel: true,
  codigo: null,
  mensagem: null,
  erros: [],
  cpf: null,
  email: null,
  tentativas: 1,
  atualizado_em: "",
  ...extra,
});

const montar = (politica: "nfc_nao" | "nfc_perguntar" | "nfc_automatica", documento: string | null = null) =>
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
      <AtalhosProvider>
        <NfceDaVenda venda="V1" politica={politica} documentoDoCliente={documento} />
      </AtalhosProvider>
    </QueryClientProvider>,
  );

describe("NfceDaVenda", () => {
  it("não aparece quando a política é não emitir", () => {
    comandos.nota.mockResolvedValue(null);
    const { container } = montar("nfc_nao");
    expect(container.textContent).toBe("");
  });

  it("perguntando: emite com o CPF digitado e mostra a nota autorizada", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockResolvedValue(nota({ cpf: "52998224725" }));
    montar("nfc_perguntar");
    fireEvent.change(await screen.findByLabelText(/CPF\/CNPJ/), { target: { value: "52998224725" } });
    fireEvent.click(screen.getByRole("button", { name: /Emitir NFC-e/ }));
    expect(await screen.findByText("NFC-e 500, série 1 autorizada.")).toBeTruthy();
    expect(comandos.emitir).toHaveBeenCalledWith("V1", "529.982.247-25", null, null);
    expect(screen.getByText("Documento na nota: 529.982.247-25")).toBeTruthy();
  });

  it("CPF inválido não chega ao núcleo e a nota sai sem CPF quando o campo fica vazio", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockResolvedValue(nota({}));
    montar("nfc_perguntar");
    fireEvent.change(await screen.findByLabelText(/CPF\/CNPJ/), { target: { value: "11111111111" } });
    fireEvent.click(screen.getByRole("button", { name: /Emitir NFC-e/ }));
    expect(await screen.findByText(/não é válido/)).toBeTruthy();
    expect(comandos.emitir).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText(/CPF\/CNPJ/), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: /Emitir NFC-e/ }));
    await waitFor(() => expect(comandos.emitir).toHaveBeenCalledWith("V1", null, null, null));
  });

  it("recusa do emissor mostra o motivo e deixa tentar de novo", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockResolvedValue(
      nota({ situacao: "rejeitada", numero: null, chave: null, mensagem: "Há produto com cadastro fiscal incompleto.", erros: ["O produto Café não possui um código NCM."] }),
    );
    montar("nfc_perguntar");
    fireEvent.click(await screen.findByRole("button", { name: /Emitir NFC-e/ }));
    expect(await screen.findByText("Há produto com cadastro fiscal incompleto.")).toBeTruthy();
    expect(screen.getByText("O produto Café não possui um código NCM.")).toBeTruthy();
    expect(screen.getByRole("button", { name: /Tentar emitir de novo/ })).toBeTruthy();
  });

  it("falha de rede mostra a orientação e permite repetir", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockRejectedValue({ codigo: "sem_conexao", mensagem: "Sem resposta do servidor. A venda está salva e a nota não será duplicada: tente emitir de novo." });
    montar("nfc_perguntar");
    fireEvent.click(await screen.findByRole("button", { name: /Emitir NFC-e/ }));
    expect(await screen.findByText(/não será duplicada/)).toBeTruthy();
    expect(screen.getByRole("button", { name: /Tentar emitir de novo/ })).toBeTruthy();
  });

  it("contingência avisa que a nota será transmitida depois", async () => {
    comandos.nota.mockResolvedValue(nota({ situacao: "contingencia", mensagem: "Emitida em contingência: será transmitida à SEFAZ." }));
    montar("nfc_perguntar");
    expect(await screen.findByText("NFC-e 500, série 1 emitida em contingência.")).toBeTruthy();
    expect(screen.getByText(/será transmitida/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Emitir NFC-e/ })).toBeNull();
  });

  it("resultado incerto manda chamar o gerente e não oferece nova emissão", async () => {
    comandos.nota.mockResolvedValue(nota({ situacao: "incerta", mensagem: "Chame o gerente: ele confere no emissor." }));
    montar("nfc_perguntar");
    expect(await screen.findByText("Não dá para saber se a NFC-e saiu.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Emitir NFC-e|Tentar emitir/ })).toBeNull();
  });

  it("automática: emite sozinha, uma vez, com o documento do cliente", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockResolvedValue(nota({}));
    montar("nfc_automatica", "529.982.247-25");
    await waitFor(() => expect(comandos.emitir).toHaveBeenCalledWith("V1", "529.982.247-25", null, null));
    expect(await screen.findByText("NFC-e 500, série 1 autorizada.")).toBeTruthy();
    expect(comandos.emitir).toHaveBeenCalledTimes(1);
  });

  it("sem resposta do emissor oferece a contingência, com motivo de pelo menos 15 caracteres", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir
      .mockRejectedValueOnce({ codigo: "sem_resposta", mensagem: "O emissor não respondeu a tempo." })
      .mockResolvedValueOnce(nota({ situacao: "contingencia", mensagem: "Emitida em contingência." }));
    montar("nfc_perguntar");
    fireEvent.click(await screen.findByRole("button", { name: /Emitir NFC-e/ }));
    expect(await screen.findByText("Não foi possível emitir a NFC-e agora. Deseja emitir em contingência?")).toBeTruthy();

    fireEvent.change(screen.getByLabelText("Motivo da contingência"), { target: { value: "curto" } });
    fireEvent.click(screen.getByRole("button", { name: "Sim, emitir em contingência" }));
    expect(await screen.findByText("Descreva o motivo com 15 a 255 caracteres.")).toBeTruthy();
    expect(comandos.emitir).toHaveBeenCalledTimes(1);

    fireEvent.change(screen.getByLabelText("Motivo da contingência"), { target: { value: "SEFAZ fora do ar desde as 10h" } });
    fireEvent.click(screen.getByRole("button", { name: "Sim, emitir em contingência" }));
    expect(await screen.findByText("NFC-e 500, série 1 emitida em contingência.")).toBeTruthy();
    expect(comandos.emitir).toHaveBeenLastCalledWith("V1", null, null, "SEFAZ fora do ar desde as 10h");
  });

  it("não quis contingência: a nota fica pendente e o aviso aponta a lista de pendências", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockRejectedValue({ codigo: "sem_resposta", mensagem: "O emissor não respondeu a tempo." });
    montar("nfc_automatica");
    fireEvent.click(await screen.findByRole("button", { name: "Não, deixar pendente" }));
    expect(await screen.findByText(/A NFC-e ficou pendente/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Sim, emitir em contingência" })).toBeNull();
  });

  it("perguntando: dá para não emitir e depois emitir mesmo assim", async () => {
    comandos.nota.mockResolvedValue(null);
    montar("nfc_perguntar");
    expect(await screen.findByText("Emitir a NFC-e desta venda?")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Não emitir" }));
    expect(await screen.findByText("NFC-e não emitida nesta venda.")).toBeTruthy();
    expect(comandos.emitir).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Emitir mesmo assim" }));
    expect(await screen.findByRole("button", { name: /Emitir NFC-e/ })).toBeTruthy();
  });

  it("falha de rede comum não oferece contingência", async () => {
    comandos.nota.mockResolvedValue(null);
    comandos.emitir.mockRejectedValue({ codigo: "sem_conexao", mensagem: "Sem resposta do servidor." });
    montar("nfc_perguntar");
    fireEvent.click(await screen.findByRole("button", { name: /Emitir NFC-e/ }));
    await screen.findByText(/a contingência também depende dele/);
    expect(screen.queryByRole("button", { name: "Sim, emitir em contingência" })).toBeNull();
  });

  it("imprime o DANFE da nota autorizada e avisa quando não dá", async () => {
    comandos.nota.mockResolvedValue(nota({}));
    comandos.danfe.mockResolvedValueOnce("/dados/nfce/x.pdf").mockRejectedValueOnce({ codigo: "sem_conexao", mensagem: "Sem conexão para buscar o DANFE." });
    montar("nfc_perguntar");
    const botao = await screen.findByRole("button", { name: /Imprimir DANFE/ });
    fireEvent.click(botao);
    await waitFor(() => expect(comandos.danfe).toHaveBeenCalledWith("V1"));
    fireEvent.click(botao);
    await waitFor(() => expect(comandos.danfe).toHaveBeenCalledTimes(2));
  });

  it("formata a chave em blocos de quatro dígitos", () => {
    expect(chaveEmBlocos("123456789012")).toBe("1234 5678 9012");
  });
});
