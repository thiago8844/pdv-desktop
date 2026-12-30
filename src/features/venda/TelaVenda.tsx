import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, Search, Trash2 } from "lucide-react";
import { Fragment, useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { useAtalho } from "@/features/atalhos/contexto";
import { mensagemFiscalDoProduto } from "@/features/nfce/AvisoFiscalDoProduto";
import { consultaDaImpressora } from "@/features/impressora/consultas";
import { deveAbrirAGaveta } from "@/features/impressora/termico";
import { AvisosDoItem } from "./AvisosDoItem";
import { consultaDosProdutosIncompletos } from "@/features/nfce/consultas";
import { NfceDaVenda } from "@/features/nfce/NfceDaVenda";
import { Tecla } from "@/features/atalhos/Tecla";
import { estaDigitando, temJanelaAberta } from "@/features/atalhos/teclas";
import { consultaDaAbertura, consultaDaFila, consultaDasVendasDoCaixa, consultaDoResumo } from "@/features/caixa/consultas";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import {
  buscarProdutos,
  abrirGaveta,
  mensagemDeErro,
  previaDaVenda,
  registrarVenda,
  totaisDaVenda,
  type ClienteDaVenda,
  type ItemDaVenda,
  type ProdutoDoCatalogo,
} from "@/lib/comandos";

import {
  centavosDe,
  emReais,
  emTexto,
  escalar,
  menosUm,
  condicaoPadrao,
  pagamentosDaVenda,
  precoDaLinha,
  somarQuantidades,
  subtotalDaLinha,
  totalDaVenda,
  valoresDasFormas,
  type Linha,
  type LinhaDePagamento,
} from "./calculos";
import { analisarBusca } from "./busca";
import { ClienteDaVendaCampo } from "./ClienteDaVenda";
import { type ReciboDaVenda } from "./Comprovante";
import { ImpressoesDaVenda } from "./ImpressoesDaVenda";
import { consultaDasFormas, consultaDosVendedores } from "./consultas";
import { PagamentoDaVenda } from "./PagamentoDaVenda";

/** Saldo do servidor ("19.00000") sem zeros que sobram: "19" ou "2,5". */
const quantidadeEmTexto = (saldo: string) => Number(saldo).toLocaleString("pt-BR", { maximumFractionDigits: 3 });

/** Aviso apenas informativo: quem decide se a venda cabe é o servidor. */
const passaDoSaldo = (linha: Linha) => {
  const quantidade = escalar(linha.quantidade, 3);
  return linha.produto.saldo !== null && quantidade !== null && Number(quantidade) / 1000 > Number(linha.produto.saldo);
};

const dinheiro = (texto: string) => emReais(centavosDe(texto));

const plural = (quantidade: number, singular: string, mais: string) => `${quantidade} ${quantidade === 1 ? singular : mais}`;

type CampoDaLinha = "quantidade" | "preco" | "desconto";

// Venda no balcão: busca no catálogo local, carrinho e pagamento em uma ou mais formas, com troco sobre o dinheiro.
export function TelaVenda() {
  const queryClient = useQueryClient();
  const idBusca = useId();
  const idEntregue = useId();
  const idDesconto = useId();
  const idVendedor = useId();
  const idObservacao = useId();
  const campoDeBusca = useRef<HTMLInputElement>(null);
  const campoDoDescontoDaVenda = useRef<HTMLInputElement>(null);
  const campoDaObservacao = useRef<HTMLInputElement>(null);
  const campoDoDinheiro = useRef<HTMLInputElement>(null);
  const tabela = useRef<HTMLDivElement>(null);

  const [termo, setTermo] = useState("");
  const [linhas, setLinhas] = useState<Linha[]>([]);
  const [formasEscolhidas, setFormasEscolhidas] = useState<LinhaDePagamento[]>([]);
  const [descontoDoTotal, setDescontoDoTotal] = useState("");
  const [vendedor, setVendedor] = useState("nenhum");
  const [observacao, setObservacao] = useState("");
  const [cliente, setCliente] = useState<ClienteDaVenda | null>(null);
  const [entregue, setEntregue] = useState("");
  const [recibo, setRecibo] = useState<ReciboDaVenda | null>(null);
  // Item da lista sobre o qual agem F3, F6, + e -; e produto realçado na lista da busca (↑ ↓ e Enter).
  const [selecionado, setSelecionado] = useState<number | null>(null);
  const [destaque, setDestaque] = useState(0);
  const [vendedorAberto, setVendedorAberto] = useState(false);
  const [limpando, setLimpando] = useState(false);

  // Aviso, nunca bloqueio: a venda segue e a nota é que seria rejeitada.
  const { data: incompletos = [] } = useQuery(consultaDosProdutosIncompletos);
  const { data: impressora } = useQuery(consultaDaImpressora);
  const { data: formas = [] } = useQuery(consultaDasFormas);
  const { data: vendedores = [] } = useQuery(consultaDosVendedores);
  // Começa sempre com uma forma (dinheiro, se houver), também depois de cada venda.
  useEffect(() => {
    const inicial = formas.find((forma) => forma.tipo === "DINHEIRO") ?? formas[0];
    if (formasEscolhidas.length === 0 && inicial) {
      setFormasEscolhidas([{ chave: 1, forma_id: inicial.id, condicao_id: condicaoPadrao(inicial), valor: "" }]);
    }
  }, [formas, formasEscolhidas.length]);

  // "3*código" pede três unidades: a quantidade fica de lado e só o resto é buscado.
  const { quantidade: multiplicador, termo: busca } = analisarBusca(termo);
  const { data: achados = [] } = useQuery({
    queryKey: ["produtos", busca],
    queryFn: () => buscarProdutos(busca),
    enabled: busca.length > 0,
  });
  const indiceDestacado = Math.min(destaque, Math.max(achados.length - 1, 0));
  useEffect(() => setDestaque(0), [busca]);

  const total = totalDaVenda(linhas);
  const itensDaVenda: ItemDaVenda[] = linhas.map(({ produto, quantidade, preco, desconto }) => ({
    id: produto.id,
    quantidade,
    valor_unitario: produto.preco === null ? preco : null,
    desconto: desconto.trim() || null,
  }));
  const desconto = descontoDoTotal.trim() || null;

  // Desconto só aparece para quem pode: o PDV permite e o operador tem a permissão. O núcleo confere os limites.
  const { data: abertura } = useQuery(consultaDaAbertura);
  const { data: sessao } = useQuery(consultaDaSessao);
  const { data: terminal } = useQuery(consultaDoTerminal);
  const comDesconto = abertura?.permitir_desconto === true && sessao?.permissoes.aplicar_desconto === true;

  // Quanto sobra para cobrir depois dos descontos: quem calcula é o núcleo.
  const { data: totais, error: erroDosTotais } = useQuery({
    queryKey: ["totais-da-venda", itensDaVenda, desconto],
    queryFn: () => totaisDaVenda(itensDaVenda, desconto),
    enabled: total !== null,
    placeholderData: keepPreviousData,
    retry: false,
  });
  const liquido = total !== null && totais ? centavosDe(totais.liquido) : null;
  const descontos = total !== null && totais ? centavosDe(totais.descontos) : 0n;
  const valoresDasFormasEscolhidas = valoresDasFormas(formasEscolhidas, liquido);
  const pagamentos = pagamentosDaVenda(formasEscolhidas, valoresDasFormasEscolhidas);

  // O núcleo faz as contas (acréscimo da condição, o que falta cobrir, a parte em dinheiro); a tela só mostra.
  const consultaDaPrevia = total !== null && pagamentos !== null;
  const { data: previa, error: erroDaPrevia } = useQuery({
    queryKey: ["previa-da-venda", itensDaVenda, pagamentos, desconto],
    queryFn: () => previaDaVenda(itensDaVenda, pagamentos ?? [], desconto),
    enabled: consultaDaPrevia,
    placeholderData: keepPreviousData,
    retry: false,
  });
  const atual = consultaDaPrevia ? previa : undefined;

  const emDinheiro = atual ? centavosDe(atual.dinheiro) : 0n;
  const restante = atual ? centavosDe(atual.restante) : null;
  const aPrazo = atual ? centavosDe(atual.a_prazo) : 0n;
  const recebido = entregue.trim() === "" ? emDinheiro : escalar(entregue, 2);
  const troco = recebido !== null ? recebido - emDinheiro : null;
  const podeFinalizar = atual !== undefined && restante === 0n && (emDinheiro === 0n || (troco !== null && troco >= 0n));

  const reiniciar = () => {
    setLinhas([]);
    setSelecionado(null);
    setFormasEscolhidas([]);
    setCliente(null);
    setDescontoDoTotal("");
    setVendedor("nenhum");
    setObservacao("");
    setEntregue("");
  };

  const venda = useMutation({
    mutationFn: () => registrarVenda({
        itens: itensDaVenda,
        pagamentos: pagamentos ?? [],
        valorEntregue: emDinheiro > 0n ? entregue : null,
        desconto,
        vendedorId: vendedor === "nenhum" ? null : Number(vendedor),
        observacao: observacao.trim() || null,
        cliente,
      }),
    onSuccess: (registrada) => {
      const empresa = terminal?.dados?.empresa;
      setRecibo({
        ...registrada,
        cliente: cliente?.nome ?? null,
        clienteDocumento: cliente?.documento ?? null,
        operador: sessao?.operador.nome ?? "",
        empresa: empresa?.nome_fantasia ?? empresa?.razao_social ?? null,
        documento: empresa?.cnpj ?? null,
      });
      // Gaveta: abre na hora, sem esperar o diálogo. Falha (impressora desligada) vira aviso, nunca trava a venda.
      if (impressora && impressora.conexao.tipo !== "nenhuma" && deveAbrirAGaveta(impressora.abrir_gaveta, registrada)) {
        abrirGaveta().catch((erro) => toast.error(mensagemDeErro(erro)));
      }
      reiniciar();
      void queryClient.invalidateQueries(consultaDaFila);
      void queryClient.invalidateQueries(consultaDoResumo);
      void queryClient.invalidateQueries(consultaDasVendasDoCaixa);
    },
  });

  const adicionar = (produto: ProdutoDoCatalogo, quantidade = "1", digitado = termo) => {
    setLinhas((atuais) =>
      atuais.some((linha) => linha.produto.id === produto.id)
        ? atuais.map((linha) =>
            linha.produto.id === produto.id ? { ...linha, quantidade: somarQuantidades(linha.quantidade, quantidade) } : linha,
          )
        : [...atuais, { produto, quantidade, preco: "", desconto: "" }],
    );
    setSelecionado(produto.id);
    // Se o leitor já começou a digitar o código seguinte, não apaga o que veio depois.
    setTermo((atual) => (atual === digitado ? "" : atual));
    venda.reset();
    campoDeBusca.current?.focus();
  };

  // Enter na busca: o leitor de código de barras termina com Enter, muitas vezes antes de a lista chegar.
  const confirmarBusca = async () => {
    const digitado = termo;
    const { quantidade, termo: texto } = analisarBusca(digitado);
    if (texto === "") return;
    try {
      let escolhido: ProdutoDoCatalogo | undefined =
        texto === busca && achados.length > 0 ? achados[indiceDestacado] : undefined;
      if (!escolhido) {
        const lista = await queryClient.fetchQuery({ queryKey: ["produtos", texto], queryFn: () => buscarProdutos(texto) });
        escolhido = lista[0];
      }
      if (!escolhido) {
        toast.error(`Nenhum produto com "${texto}".`, { id: "produto-nao-encontrado" });
        campoDeBusca.current?.select();
        return;
      }
      adicionar(escolhido, quantidade ?? "1", digitado);
    } catch (erro) {
      toast.error(mensagemDeErro(erro));
    }
  };

  const alterar = (id: number, mudanca: Partial<Pick<Linha, "quantidade" | "preco" | "desconto">>) =>
    setLinhas((atuais) => atuais.map((linha) => (linha.produto.id === id ? { ...linha, ...mudanca } : linha)));

  const fecharRecibo = () => {
    setRecibo(null);
    // O foco volta para a busca pelo `data-foco-padrao`, quando o diálogo termina de fechar.
    toast.success("Venda concluída com sucesso.", { id: "venda-concluida", duration: 2000 });
  };

  // --- Teclado: seleção do item e ações sobre ele
  const mover = (passo: 1 | -1) => {
    if (linhas.length === 0) return;
    const atual = linhas.findIndex((linha) => linha.produto.id === selecionado);
    const proximo = atual === -1 ? (passo === 1 ? 0 : linhas.length - 1) : Math.min(Math.max(atual + passo, 0), linhas.length - 1);
    setSelecionado(linhas[proximo].produto.id);
  };

  const removerLinha = (id: number) => {
    const indice = linhas.findIndex((linha) => linha.produto.id === id);
    const restantes = linhas.filter((linha) => linha.produto.id !== id);
    setLinhas(restantes);
    if (selecionado === id) setSelecionado(restantes[Math.min(indice, restantes.length - 1)]?.produto.id ?? null);
  };

  const itemDaTecla = () => selecionado ?? linhas[linhas.length - 1]?.produto.id ?? null;

  const focarNaLinha = (campo: CampoDaLinha, id = selecionado) => {
    const alvo = id === null ? null : tabela.current?.querySelector<HTMLInputElement>(`[data-campo="${campo}-${id}"]`);
    if (!alvo) return false;
    alvo.focus();
    alvo.select();
    return true;
  };

  // Nos campos da lista: Enter e Esc voltam para a busca; ↑ ↓ passam para o mesmo campo da linha vizinha.
  const aoTeclarNaLinha = (evento: KeyboardEvent<HTMLInputElement>, id: number, campo: CampoDaLinha) => {
    if (evento.key === "Enter" || evento.key === "Escape") {
      evento.preventDefault();
      campoDeBusca.current?.focus();
    } else if (evento.key === "ArrowDown" || evento.key === "ArrowUp") {
      evento.preventDefault();
      const vizinha = linhas[linhas.findIndex((linha) => linha.produto.id === id) + (evento.key === "ArrowDown" ? 1 : -1)];
      if (vizinha) {
        setSelecionado(vizinha.produto.id);
        focarNaLinha(campo, vizinha.produto.id);
      }
    }
  };

  const ocupado = venda.isPending;
  const semItem = () => {
    toast.info("Selecione um item da venda primeiro.", { id: "sem-item" });
  };
  const semDesconto = () => {
    toast.info("O desconto não está liberado para este operador.", { id: "sem-desconto" });
  };
  const focar = (campo: HTMLInputElement | null) => {
    campo?.focus();
    campo?.select();
  };

  // Por que a venda ainda não pode ser finalizada, em linguagem de balcão. `null` quando pode.
  const impedimento = (): string | null => {
    if (linhas.length === 0) return "Adicione um produto para vender.";
    if (total === null) return "Corrija a quantidade ou o preço destacados na lista.";
    if (erroDosTotais) return mensagemDeErro(erroDosTotais);
    if (pagamentos === null) return "Informe o valor de cada forma de pagamento.";
    if (erroDaPrevia) return mensagemDeErro(erroDaPrevia);
    if (!atual) return "Calculando a venda…";
    if (restante !== null && restante > 0n) return `Falta cobrir ${emReais(restante)}.`;
    if (restante !== null && restante < 0n) return `As formas passam ${emReais(-restante)} dos itens.`;
    if (emDinheiro > 0n && (troco === null || troco < 0n)) return "O dinheiro recebido é menor que a parte em dinheiro.";
    return null;
  };

  const finalizar = () => {
    if (ocupado) return;
    const motivo = impedimento();
    if (motivo || !podeFinalizar) {
      toast.warning(motivo ?? "A venda ainda não pode ser finalizada.", { id: "impedimento" });
      return;
    }
    venda.mutate();
  };

  useAtalho("buscar", () => focar(campoDeBusca.current));
  useAtalho("quantidade", () => void (focarNaLinha("quantidade", itemDaTecla()) || semItem()), { ativo: !ocupado });
  useAtalho(
    "descontoDoItem",
    () => {
      if (!comDesconto) semDesconto();
      else if (!focarNaLinha("desconto", itemDaTecla())) semItem();
    },
    { ativo: !ocupado },
  );
  useAtalho(
    "descontoDaVenda",
    () => {
      if (comDesconto) focar(campoDoDescontoDaVenda.current);
      else semDesconto();
    },
    { ativo: !ocupado },
  );
  useAtalho("observacao", () => focar(campoDaObservacao.current), { ativo: !ocupado });
  useAtalho(
    "vendedor",
    () => {
      if (vendedores.length > 0) setVendedorAberto(true);
      else toast.info("O catálogo não tem vendedores.", { id: "sem-vendedor" });
    },
    { ativo: !ocupado },
  );
  useAtalho(
    "dinheiroRecebido",
    () => {
      if (emDinheiro > 0n) focar(campoDoDinheiro.current);
      else toast.info("Nenhuma parte da venda está em dinheiro.", { id: "sem-dinheiro" });
    },
    { ativo: !ocupado },
  );
  useAtalho("finalizar", finalizar);
  useAtalho("itemAnterior", () => mover(-1));
  useAtalho("proximoItem", () => mover(1));
  useAtalho("maisUm", () => {
    const id = itemDaTecla();
    if (id === null) return false;
    setSelecionado(id);
    alterar(id, { quantidade: somarQuantidades(linhas.find((linha) => linha.produto.id === id)?.quantidade ?? "0", "1") });
  }, { ativo: !ocupado });
  useAtalho("menosUm", () => {
    const id = itemDaTecla();
    if (id === null) return false;
    setSelecionado(id);
    alterar(id, { quantidade: menosUm(linhas.find((linha) => linha.produto.id === id)?.quantidade ?? "1") });
  }, { ativo: !ocupado });
  useAtalho(
    "removerItem",
    () => {
      if (selecionado === null) return false;
      removerLinha(selecionado);
    },
    { ativo: !ocupado },
  );
  useAtalho(
    "limparVenda",
    () => {
      if (linhas.length === 0) return false;
      setLimpando(true);
    },
    { ativo: !ocupado },
  );
  // O leitor de código de barras "digita" o código: se o foco estiver fora de um campo, a primeira tecla leva o foco à
  // busca (e ainda é digitada lá).
  useEffect(() => {
    const capturar = (evento: globalThis.KeyboardEvent) => {
      if (evento.defaultPrevented || evento.ctrlKey || evento.altKey || evento.metaKey) return;
      if (!/^[\p{L}\p{N}]$/u.test(evento.key) || estaDigitando(evento.target) || temJanelaAberta()) return;
      campoDeBusca.current?.focus();
    };
    window.addEventListener("keydown", capturar);
    return () => window.removeEventListener("keydown", capturar);
  }, []);

  useEffect(() => {
    if (selecionado !== null) document.getElementById(`linha-${selecionado}`)?.scrollIntoView?.({ block: "nearest" });
  }, [selecionado, linhas.length]);
  useEffect(() => {
    document.getElementById(`${idBusca}-opcao-${indiceDestacado}`)?.scrollIntoView?.({ block: "nearest" });
  }, [indiceDestacado, idBusca, achados.length]);

  return (
    <main className="grid flex-1 grid-cols-[1fr_22rem] gap-4 overflow-hidden bg-muted p-4">
      <section className="flex flex-col gap-3 overflow-hidden">
        <div className="relative">
          <Label htmlFor={idBusca} className="sr-only">
            Buscar produto
          </Label>
          <Search className="absolute top-3.5 left-3 size-5 text-muted-foreground" aria-hidden />
          <Input
            id={idBusca}
            ref={campoDeBusca}
            data-foco-padrao
            autoFocus
            autoComplete="off"
            role="combobox"
            aria-expanded={busca !== "" && achados.length > 0}
            aria-controls={`${idBusca}-lista`}
            aria-activedescendant={busca !== "" && achados.length > 0 ? `${idBusca}-opcao-${indiceDestacado}` : undefined}
            placeholder="Código de barras, código ou nome do produto"
            className="h-12 bg-background pr-28 pl-10 text-base"
            value={termo}
            onChange={(evento) => setTermo(evento.target.value)}
            onKeyDown={(evento) => {
              if (evento.ctrlKey || evento.altKey || evento.metaKey) return;
              const comLista = busca !== "" && achados.length > 0;
              switch (evento.key) {
                case "ArrowDown":
                case "ArrowUp": {
                  // Com a lista aberta, escolhe o produto; sem ela, escolhe o item da venda.
                  evento.preventDefault();
                  const passo = evento.key === "ArrowDown" ? 1 : -1;
                  if (comLista) setDestaque(Math.min(Math.max(indiceDestacado + passo, 0), achados.length - 1));
                  else mover(passo);
                  break;
                }
                case "Enter":
                  if (busca !== "") {
                    evento.preventDefault();
                    void confirmarBusca();
                  }
                  break;
                case "Escape":
                  if (termo !== "") {
                    evento.preventDefault();
                    setTermo("");
                  }
                  break;
                case "Delete":
                  if (termo === "" && selecionado !== null) {
                    evento.preventDefault();
                    removerLinha(selecionado);
                  }
                  break;
              }
            }}
          />
          <div className="pointer-events-none absolute top-3 right-3 flex items-center">
            {multiplicador ? (
              <span className="rounded-md bg-primary px-2 py-0.5 text-sm font-semibold text-primary-foreground">{multiplicador} ×</span>
            ) : (
              termo === "" && <Tecla id="buscar" />
            )}
          </div>
          {busca && (
            <ul
              id={`${idBusca}-lista`}
              role="listbox"
              aria-label="Produtos encontrados"
              className="absolute z-10 mt-1 max-h-72 w-full overflow-auto rounded-md border bg-background shadow-md"
            >
              {achados.length === 0 && <li className="px-3 py-2 text-sm text-muted-foreground">Nenhum produto encontrado.</li>}
              {achados.map((produto, indice) => (
                <li key={produto.id} role="presentation">
                  <button
                    type="button"
                    role="option"
                    id={`${idBusca}-opcao-${indice}`}
                    aria-selected={indice === indiceDestacado}
                    tabIndex={-1}
                    className={`flex w-full items-center justify-between gap-4 px-3 py-2 text-left hover:bg-muted ${indice === indiceDestacado ? "bg-muted" : ""}`}
                    onClick={() => adicionar(produto, multiplicador ?? "1")}
                  >
                    <span>
                      {produto.nome}
                      <span className="ml-2 text-xs text-muted-foreground">{produto.codigo_barras ?? produto.codigo}</span>
                    </span>
                    <span className="text-right text-sm">
                      {produto.preco ? dinheiro(produto.preco.slice(0, -3)) : "sem preço"}
                      {produto.saldo !== null && (
                        <span className="block text-xs text-muted-foreground">estoque {quantidadeEmTexto(produto.saldo)}</span>
                      )}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div ref={tabela} className="flex-1 overflow-auto rounded-md border bg-background">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Produto</TableHead>
                <TableHead className="w-32">
                  <span className="flex items-center gap-1.5">
                    Quantidade <Tecla id="quantidade" />
                  </span>
                </TableHead>
                <TableHead className="w-32 text-right">Preço</TableHead>
                {comDesconto && (
                  <TableHead className="w-32">
                    <span className="flex items-center gap-1.5">
                      Desconto <Tecla id="descontoDoItem" />
                    </span>
                  </TableHead>
                )}
                <TableHead className="w-32 text-right">Subtotal</TableHead>
                <TableHead className="w-12" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {linhas.length === 0 && (
                <TableRow>
                  <TableCell colSpan={comDesconto ? 6 : 5} className="py-10 text-center text-muted-foreground">
                    Passe o código de barras ou busque um produto para começar a venda.
                  </TableCell>
                </TableRow>
              )}
              {linhas.map((linha) => {
                const subtotal = subtotalDaLinha(linha);
                const preco = precoDaLinha(linha);
                const id = linha.produto.id;
                const mensagemFiscal = mensagemFiscalDoProduto(id, incompletos);
                return (
                  <TableRow
                    key={id}
                    id={`linha-${id}`}
                    data-selecionada={selecionado === id ? "" : undefined}
                    className="cursor-default data-[selecionada]:bg-muted data-[selecionada]:shadow-[inset_3px_0_0_var(--color-primary)]"
                    onClick={() => setSelecionado(id)}
                    onFocusCapture={() => setSelecionado(id)}
                  >
                    <TableCell className="w-full max-w-0 whitespace-normal break-words">
                      <span className="inline-flex max-w-full items-start">
                        <span className="min-w-0 break-words [overflow-wrap:anywhere]">{linha.produto.nome}</span>
                        <AvisosDoItem
                          rotulo={linha.produto.nome}
                          mensagens={[
                            ...(passaDoSaldo(linha)
                              ? [`Acima do saldo informado (${quantidadeEmTexto(linha.produto.saldo ?? "0")}). A venda segue, mas confira o estoque.`]
                              : []),
                            ...(mensagemFiscal ? [mensagemFiscal] : []),
                          ]}
                        />
                      </span>
                      {linha.produto.unidade && <span className="ml-2 text-xs text-muted-foreground">{linha.produto.unidade}</span>}
                    </TableCell>
                    <TableCell>
                      <Input
                        inputMode="decimal"
                        aria-label={`Quantidade de ${linha.produto.nome}`}
                        aria-invalid={subtotal === null}
                        className="h-9 text-right"
                        data-campo={`quantidade-${id}`}
                        value={linha.quantidade}
                        onChange={(evento) => alterar(id, { quantidade: evento.target.value })}
                        onKeyDown={(evento) => aoTeclarNaLinha(evento, id, "quantidade")}
                      />
                    </TableCell>
                    <TableCell className="text-right">
                      {linha.produto.preco !== null ? (
                        preco !== null && emReais(preco / 1000n)
                      ) : (
                        <Input
                          inputMode="decimal"
                          aria-label={`Preço de ${linha.produto.nome}`}
                          aria-invalid={preco === null}
                          placeholder="0,00"
                          className="h-9 text-right"
                          data-campo={`preco-${id}`}
                          value={linha.preco}
                          onChange={(evento) => alterar(id, { preco: evento.target.value })}
                          onKeyDown={(evento) => aoTeclarNaLinha(evento, id, "preco")}
                        />
                      )}
                    </TableCell>
                    {comDesconto && (
                      <TableCell>
                        <Input
                          aria-label={`Desconto em ${linha.produto.nome}`}
                          placeholder="R$ ou %"
                          className="h-9 text-right"
                          data-campo={`desconto-${id}`}
                          value={linha.desconto}
                          onChange={(evento) => alterar(id, { desconto: evento.target.value })}
                          onKeyDown={(evento) => aoTeclarNaLinha(evento, id, "desconto")}
                        />
                      </TableCell>
                    )}
                    <TableCell className="text-right font-medium">{subtotal !== null ? emReais(subtotal) : "—"}</TableCell>
                    <TableCell>
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Remover ${linha.produto.nome}`}
                        onClick={() => removerLinha(id)}
                      >
                        <Trash2 aria-hidden />
                      </Button>
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </div>
      </section>

      <aside className="flex flex-col gap-4 overflow-auto rounded-md border bg-background p-4">
        <div>
          <p className="text-sm text-muted-foreground">Total</p>
          <p className="text-4xl font-semibold" aria-live="polite">
            {emReais(atual ? centavosDe(atual.total) : (liquido ?? total ?? 0n))}
          </p>
          {descontos > 0n && (
            <p className="text-sm text-muted-foreground">
              Itens {emReais(centavosDe(totais?.bruto ?? "0.00"))} − descontos {emReais(descontos)}
            </p>
          )}
          {atual && centavosDe(atual.acrescimos) > 0n && (
            <p className="text-sm text-muted-foreground">
              Itens {dinheiro(atual.total_itens)} + acréscimos {dinheiro(atual.acrescimos)}
            </p>
          )}
        </div>

        <form
          className="flex flex-col gap-3"
          onSubmit={(evento) => {
            evento.preventDefault();
            finalizar();
          }}
          noValidate
        >
          {comDesconto && (
            <div className="flex flex-col gap-1">
              <Label htmlFor={idDesconto} className="justify-between">
                Desconto na venda (R$ ou %) <Tecla id="descontoDaVenda" />
              </Label>
              <Input
                id={idDesconto}
                ref={campoDoDescontoDaVenda}
                placeholder="0,00 ou 10%"
                className="text-right"
                value={descontoDoTotal}
                disabled={venda.isPending}
                onChange={(evento) => setDescontoDoTotal(evento.target.value)}
              />
            </div>
          )}
          {erroDosTotais && total !== null && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(erroDosTotais)}
            </p>
          )}
          {vendedores.length > 0 && (
            <div className="flex flex-col gap-1">
              <Label htmlFor={idVendedor} className="justify-between">
                Vendedor <Tecla id="vendedor" />
              </Label>
              <Select
                value={vendedor}
                onValueChange={setVendedor}
                open={vendedorAberto}
                onOpenChange={setVendedorAberto}
                disabled={venda.isPending}
              >
                <SelectTrigger id={idVendedor} aria-label="Vendedor" className="h-10">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="nenhum">Sem vendedor</SelectItem>
                  {vendedores.map((opcao) => (
                    <SelectItem key={opcao.id} value={String(opcao.id)}>
                      {opcao.nome}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
          <ClienteDaVendaCampo cliente={cliente} desabilitado={venda.isPending} onChange={setCliente} />
          <div className="flex flex-col gap-1">
            <Label htmlFor={idObservacao} className="justify-between">
              Observação (opcional) <Tecla id="observacao" />
            </Label>
            <Input
              id={idObservacao}
              ref={campoDaObservacao}
              maxLength={255}
              value={observacao}
              disabled={venda.isPending}
              onChange={(evento) => setObservacao(evento.target.value)}
            />
          </div>
          <PagamentoDaVenda
            formas={formas}
            linhas={formasEscolhidas}
            valores={valoresDasFormasEscolhidas}
            previa={atual?.pagamentos}
            desabilitado={venda.isPending}
            onChange={setFormasEscolhidas}
          />
          {formas.length === 0 && (
            <p className="text-sm text-destructive">O catálogo não tem formas de pagamento. Aguarde a sincronização.</p>
          )}
          {total !== null && pagamentos === null && (
            <p className="text-sm text-destructive">Informe o valor de cada forma de pagamento.</p>
          )}
          {restante !== null && restante > 0n && (
            <p className="text-sm text-destructive">Falta cobrir {emReais(restante)}.</p>
          )}
          {restante !== null && restante < 0n && (
            <p className="text-sm text-destructive">As formas passam {emReais(-restante)} dos itens.</p>
          )}
          {erroDaPrevia && consultaDaPrevia && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(erroDaPrevia)}
            </p>
          )}
          {aPrazo > 0n && (
            <p className="text-sm text-muted-foreground">
              {emReais(aPrazo)} ficam em parcelas em aberto, para receber depois.
            </p>
          )}

          {emDinheiro > 0n && (
            <>
              <Label htmlFor={idEntregue} className="justify-between">
                <span>Dinheiro recebido (R$) · {emReais(emDinheiro)} em dinheiro</span> <Tecla id="dinheiroRecebido" />
              </Label>
              <Input
                id={idEntregue}
                ref={campoDoDinheiro}
                inputMode="decimal"
                placeholder={emTexto(emDinheiro)}
                className="h-12 text-right text-lg"
                value={entregue}
                aria-invalid={entregue !== "" && recebido === null}
                disabled={venda.isPending}
                onChange={(evento) => setEntregue(evento.target.value)}
              />
              <Button type="button" variant="outline" disabled={venda.isPending} onClick={() => setEntregue(emTexto(emDinheiro))}>
                Valor exato
              </Button>
              <div className="flex items-baseline justify-between">
                <span className="text-sm text-muted-foreground">Troco</span>
                <span className="text-2xl font-semibold">{troco !== null && troco >= 0n ? emReais(troco) : "—"}</span>
              </div>
              {troco !== null && troco < 0n && (
                <p className="text-sm text-destructive">O dinheiro recebido é menor que a parte em dinheiro.</p>
              )}
            </>
          )}

          {linhas.length > 0 && total === null && (
            <p className="text-sm text-destructive">Corrija a quantidade ou o preço destacados na lista.</p>
          )}
          {venda.error && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(venda.error)}
            </p>
          )}

          <Button
            type="submit"
            size="lg"
            className="h-12 text-base aria-disabled:opacity-60"
            // Mesmo bloqueado, o clique e o atalho explicam o que falta (toast) em vez de não fazer nada.
            aria-disabled={!podeFinalizar || venda.isPending}
            data-pode-finalizar={podeFinalizar}
          >
            {venda.isPending && <Loader2 className="animate-spin" aria-hidden />}
            {venda.isPending ? "Registrando…" : "Finalizar venda"}
            {!venda.isPending && <Tecla id="finalizar" className="border-primary-foreground/30 bg-primary-foreground/15 text-primary-foreground" />}
          </Button>
          <Button
            type="button"
            variant="ghost"
            disabled={linhas.length === 0 || venda.isPending}
            onClick={() => setLimpando(true)}
          >
            Limpar venda <Tecla id="limparVenda" />
          </Button>
        </form>
      </aside>

      <Dialog open={limpando} onOpenChange={setLimpando}>
        <DialogContent showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>Limpar a venda?</DialogTitle>
            <DialogDescription>
              {plural(linhas.length, "item sai", "itens saem")} da venda ({emReais(liquido ?? total ?? 0n)}) e nada é registrado.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button autoFocus variant="outline" onClick={() => setLimpando(false)}>
              Manter a venda
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                reiniciar();
                venda.reset();
                setLimpando(false);
              }}
            >
              Limpar venda
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={recibo !== null} onOpenChange={(abrir) => !abrir && fecharRecibo()}>
        <DialogContent showCloseButton={false}>
          <DialogHeader>
            <DialogTitle>Venda registrada</DialogTitle>
            <DialogDescription>Número local {recibo?.numero_local}. Ela segue para o servidor assim que houver conexão.</DialogDescription>
          </DialogHeader>
          {recibo && (
            <dl className="grid grid-cols-2 gap-y-2 text-lg">
              <dt className="text-muted-foreground">Total</dt>
              <dd className="text-right">{dinheiro(recibo.total)}</dd>
              {recibo.pagamentos.map((pagamento, indice) => (
                <Fragment key={indice}>
                  <dt className="text-muted-foreground">
                    {pagamento.forma}
                    {pagamento.parcelas > 1 && ` em ${pagamento.parcelas}x`}
                    {pagamento.a_prazo && " (em aberto)"}
                  </dt>
                  <dd className="text-right">{dinheiro(pagamento.valor)}</dd>
                </Fragment>
              ))}
              {recibo.entregue !== null && recibo.troco !== null && (
                <>
                  <dt className="text-muted-foreground">Dinheiro recebido</dt>
                  <dd className="text-right">{dinheiro(recibo.entregue)}</dd>
                  <dt className="text-2xl font-semibold">Troco</dt>
                  <dd className="text-right text-2xl font-semibold">{dinheiro(recibo.troco)}</dd>
                </>
              )}
            </dl>
          )}
          {recibo && (
            <NfceDaVenda
              venda={recibo.operacao_id}
              politica={abertura?.nfce ?? "nfc_nao"}
              documentoDoCliente={recibo.clienteDocumento}
            />
          )}
          {recibo && (
            <ImpressoesDaVenda
              key={recibo.operacao_id}
              recibo={recibo}
              comprovante={abertura?.comprovante ?? "DESATIVADO"}
              promissoria={abertura?.nota_promissoria ?? "DESATIVADO"}
              termica={impressora ?? null}
            />
          )}
          <DialogFooter>
            <Button autoFocus onClick={fecharRecibo}>
              Nova venda
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </main>
  );
}
