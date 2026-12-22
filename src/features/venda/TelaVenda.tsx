import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, Printer, Search, Trash2 } from "lucide-react";
import { Fragment, useEffect, useId, useRef, useState } from "react";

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
import { consultaDaAbertura, consultaDaFila, consultaDasVendasDoCaixa, consultaDoResumo } from "@/features/caixa/consultas";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import {
  buscarProdutos,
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
  maisUm,
  pagamentosDaVenda,
  precoDaLinha,
  subtotalDaLinha,
  totalDaVenda,
  valoresDasFormas,
  type Linha,
  type LinhaDePagamento,
} from "./calculos";
import { ClienteDaVendaCampo } from "./ClienteDaVenda";
import { Comprovante, type ReciboDaVenda } from "./Comprovante";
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

// Venda no balcão: busca no catálogo local, carrinho e pagamento em uma ou mais formas, com troco sobre o dinheiro.
export function TelaVenda() {
  const queryClient = useQueryClient();
  const idBusca = useId();
  const idEntregue = useId();
  const idDesconto = useId();
  const idVendedor = useId();
  const idObservacao = useId();
  const campoDeBusca = useRef<HTMLInputElement>(null);

  const [termo, setTermo] = useState("");
  const [linhas, setLinhas] = useState<Linha[]>([]);
  const [formasEscolhidas, setFormasEscolhidas] = useState<LinhaDePagamento[]>([]);
  const [descontoDoTotal, setDescontoDoTotal] = useState("");
  const [vendedor, setVendedor] = useState("nenhum");
  const [observacao, setObservacao] = useState("");
  const [cliente, setCliente] = useState<ClienteDaVenda | null>(null);
  const [entregue, setEntregue] = useState("");
  const [recibo, setRecibo] = useState<ReciboDaVenda | null>(null);

  const { data: formas = [] } = useQuery(consultaDasFormas);
  const { data: vendedores = [] } = useQuery(consultaDosVendedores);
  // Começa sempre com uma forma (dinheiro, se houver), também depois de cada venda.
  useEffect(() => {
    const inicial = formas.find((forma) => forma.tipo === "DINHEIRO") ?? formas[0];
    if (formasEscolhidas.length === 0 && inicial) {
      setFormasEscolhidas([{ chave: 1, forma_id: inicial.id, condicao_id: inicial.condicoes[0].id, valor: "" }]);
    }
  }, [formas, formasEscolhidas.length]);

  const busca = termo.trim();
  const { data: achados = [] } = useQuery({
    queryKey: ["produtos", busca],
    queryFn: () => buscarProdutos(busca),
    enabled: busca.length > 0,
  });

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
        operador: sessao?.operador.nome ?? "",
        empresa: empresa?.nome_fantasia ?? empresa?.razao_social ?? null,
        documento: empresa?.cnpj ?? null,
      });
      setLinhas([]);
      setFormasEscolhidas([]);
      setCliente(null);
      setDescontoDoTotal("");
      setVendedor("nenhum");
      setObservacao("");
      setEntregue("");
      void queryClient.invalidateQueries(consultaDaFila);
      void queryClient.invalidateQueries(consultaDoResumo);
      void queryClient.invalidateQueries(consultaDasVendasDoCaixa);
    },
  });

  // Comprovante: depois da venda, imprime sozinho ou espera o clique, conforme a configuração do PDV.
  const imprimir = () => window.print();
  const impressao = abertura?.comprovante ?? "DESATIVADO";
  useEffect(() => {
    if (recibo && impressao === "AUTOMATICA") {
      const espera = window.setTimeout(imprimir, 150); // deixa o comprovante entrar na página
      return () => window.clearTimeout(espera);
    }
  }, [recibo, impressao]);

  const adicionar = (produto: ProdutoDoCatalogo) => {
    setLinhas((atuais) =>
      atuais.some((linha) => linha.produto.id === produto.id)
        ? atuais.map((linha) => (linha.produto.id === produto.id ? { ...linha, quantidade: maisUm(linha.quantidade) } : linha))
        : [...atuais, { produto, quantidade: "1", preco: "", desconto: "" }],
    );
    setTermo("");
    venda.reset();
    campoDeBusca.current?.focus();
  };

  const alterar = (id: number, mudanca: Partial<Pick<Linha, "quantidade" | "preco" | "desconto">>) =>
    setLinhas((atuais) => atuais.map((linha) => (linha.produto.id === id ? { ...linha, ...mudanca } : linha)));

  const fecharRecibo = () => {
    setRecibo(null);
    campoDeBusca.current?.focus();
  };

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
            autoFocus
            autoComplete="off"
            placeholder="Código de barras, código ou nome do produto"
            className="h-12 bg-background pl-10 text-base"
            value={termo}
            onChange={(evento) => setTermo(evento.target.value)}
            onKeyDown={(evento) => {
              // O leitor de código de barras termina com Enter: o que bate exato vem primeiro.
              if (evento.key === "Enter" && achados[0]) {
                evento.preventDefault();
                adicionar(achados[0]);
              }
            }}
          />
          {busca && (
            <ul className="absolute z-10 mt-1 max-h-72 w-full overflow-auto rounded-md border bg-background shadow-md">
              {achados.length === 0 && <li className="px-3 py-2 text-sm text-muted-foreground">Nenhum produto encontrado.</li>}
              {achados.map((produto) => (
                <li key={produto.id}>
                  <button
                    type="button"
                    className="flex w-full items-center justify-between gap-4 px-3 py-2 text-left hover:bg-muted"
                    onClick={() => adicionar(produto)}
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

        <div className="flex-1 overflow-auto rounded-md border bg-background">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Produto</TableHead>
                <TableHead className="w-28">Quantidade</TableHead>
                <TableHead className="w-32 text-right">Preço</TableHead>
                {comDesconto && <TableHead className="w-28">Desconto</TableHead>}
                <TableHead className="w-32 text-right">Subtotal</TableHead>
                <TableHead className="w-12" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {linhas.length === 0 && (
                <TableRow>
                  <TableCell colSpan={comDesconto ? 6 : 5} className="py-10 text-center text-muted-foreground">
                    Busque um produto para começar a venda.
                  </TableCell>
                </TableRow>
              )}
              {linhas.map((linha) => {
                const subtotal = subtotalDaLinha(linha);
                const preco = precoDaLinha(linha);
                return (
                  <TableRow key={linha.produto.id}>
                    <TableCell>
                      {linha.produto.nome}
                      {linha.produto.unidade && <span className="ml-2 text-xs text-muted-foreground">{linha.produto.unidade}</span>}
                      {passaDoSaldo(linha) && (
                        <span className="block text-xs text-amber-700" role="status">
                          Acima do saldo informado ({quantidadeEmTexto(linha.produto.saldo ?? "0")}). A venda segue, mas confira o estoque.
                        </span>
                      )}
                    </TableCell>
                    <TableCell>
                      <Input
                        inputMode="decimal"
                        aria-label={`Quantidade de ${linha.produto.nome}`}
                        aria-invalid={subtotal === null}
                        className="h-9 text-right"
                        value={linha.quantidade}
                        onChange={(evento) => alterar(linha.produto.id, { quantidade: evento.target.value })}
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
                          value={linha.preco}
                          onChange={(evento) => alterar(linha.produto.id, { preco: evento.target.value })}
                        />
                      )}
                    </TableCell>
                    {comDesconto && (
                      <TableCell>
                        <Input
                          aria-label={`Desconto em ${linha.produto.nome}`}
                          placeholder="R$ ou %"
                          className="h-9 text-right"
                          value={linha.desconto}
                          onChange={(evento) => alterar(linha.produto.id, { desconto: evento.target.value })}
                        />
                      </TableCell>
                    )}
                    <TableCell className="text-right font-medium">{subtotal !== null ? emReais(subtotal) : "—"}</TableCell>
                    <TableCell>
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Remover ${linha.produto.nome}`}
                        onClick={() => setLinhas((atuais) => atuais.filter((atual) => atual.produto.id !== linha.produto.id))}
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
            if (podeFinalizar) venda.mutate();
          }}
          noValidate
        >
          {comDesconto && (
            <div className="flex flex-col gap-1">
              <Label htmlFor={idDesconto}>Desconto na venda (R$ ou %)</Label>
              <Input
                id={idDesconto}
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
              <Label htmlFor={idVendedor}>Vendedor</Label>
              <Select value={vendedor} onValueChange={setVendedor} disabled={venda.isPending}>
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
            <Label htmlFor={idObservacao}>Observação (opcional)</Label>
            <Input
              id={idObservacao}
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
              <Label htmlFor={idEntregue}>Dinheiro recebido (R$) · {emReais(emDinheiro)} em dinheiro</Label>
              <Input
                id={idEntregue}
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

          <Button type="submit" size="lg" className="h-12 text-base" disabled={!podeFinalizar || venda.isPending}>
            {venda.isPending && <Loader2 className="animate-spin" aria-hidden />}
            {venda.isPending ? "Registrando…" : "Finalizar venda"}
          </Button>
          <Button
            type="button"
            variant="ghost"
            disabled={linhas.length === 0 || venda.isPending}
            onClick={() => {
              setLinhas([]);
              setFormasEscolhidas([]);
              setCliente(null);
              setDescontoDoTotal("");
              setVendedor("nenhum");
              setObservacao("");
              setEntregue("");
              venda.reset();
            }}
          >
            Limpar venda
          </Button>
        </form>
      </aside>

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
          <DialogFooter>
            {impressao !== "DESATIVADO" && (
              <Button variant="outline" onClick={imprimir}>
                <Printer aria-hidden /> {impressao === "AUTOMATICA" ? "Imprimir de novo" : "Imprimir comprovante"}
              </Button>
            )}
            <Button autoFocus onClick={fecharRecibo}>
              Nova venda
            </Button>
          </DialogFooter>
          {recibo && impressao !== "DESATIVADO" && <Comprovante recibo={recibo} />}
        </DialogContent>
      </Dialog>
    </main>
  );
}
