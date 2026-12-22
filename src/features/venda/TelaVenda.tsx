import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, Search, Trash2 } from "lucide-react";
import { useId, useRef, useState } from "react";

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
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { consultaDaFila, consultaDoResumo } from "@/features/caixa/consultas";
import {
  buscarProdutos,
  mensagemDeErro,
  registrarVenda,
  type ProdutoDoCatalogo,
  type VendaRegistrada,
} from "@/lib/comandos";

import { emReais, escalar, maisUm, precoDaLinha, subtotalDaLinha, totalDaVenda, type Linha } from "./calculos";

const emTexto = (centavos: bigint) => (Number(centavos) / 100).toFixed(2).replace(".", ",");
const dinheiro = (texto: string) => emReais(BigInt(texto.replace(".", "")));

// Venda em dinheiro: busca no catálogo local, carrinho e recebimento com troco.
export function TelaVenda() {
  const queryClient = useQueryClient();
  const idBusca = useId();
  const idEntregue = useId();
  const campoDeBusca = useRef<HTMLInputElement>(null);

  const [termo, setTermo] = useState("");
  const [linhas, setLinhas] = useState<Linha[]>([]);
  const [entregue, setEntregue] = useState("");
  const [recibo, setRecibo] = useState<VendaRegistrada | null>(null);

  const busca = termo.trim();
  const { data: achados = [] } = useQuery({
    queryKey: ["produtos", busca],
    queryFn: () => buscarProdutos(busca),
    enabled: busca.length > 0,
  });

  const total = totalDaVenda(linhas);
  const recebido = escalar(entregue, 2);
  const troco = total !== null && recebido !== null ? recebido - total : null;
  const podeFinalizar = total !== null && total > 0n && troco !== null && troco >= 0n;

  const venda = useMutation({
    mutationFn: () =>
      registrarVenda(
        linhas.map(({ produto, quantidade, preco }) => ({
          id: produto.id,
          quantidade,
          valor_unitario: produto.preco === null ? preco : null,
        })),
        entregue,
      ),
    onSuccess: (registrada) => {
      setRecibo(registrada);
      setLinhas([]);
      setEntregue("");
      void queryClient.invalidateQueries(consultaDaFila);
      void queryClient.invalidateQueries(consultaDoResumo);
    },
  });

  const adicionar = (produto: ProdutoDoCatalogo) => {
    setLinhas((atuais) =>
      atuais.some((linha) => linha.produto.id === produto.id)
        ? atuais.map((linha) => (linha.produto.id === produto.id ? { ...linha, quantidade: maisUm(linha.quantidade) } : linha))
        : [...atuais, { produto, quantidade: "1", preco: "" }],
    );
    setTermo("");
    venda.reset();
    campoDeBusca.current?.focus();
  };

  const alterar = (id: number, mudanca: Partial<Pick<Linha, "quantidade" | "preco">>) =>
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
                    <span className="text-sm">{produto.preco ? dinheiro(produto.preco.slice(0, -3)) : "sem preço"}</span>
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
                <TableHead className="w-32 text-right">Subtotal</TableHead>
                <TableHead className="w-12" />
              </TableRow>
            </TableHeader>
            <TableBody>
              {linhas.length === 0 && (
                <TableRow>
                  <TableCell colSpan={5} className="py-10 text-center text-muted-foreground">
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

      <aside className="flex flex-col gap-4 rounded-md border bg-background p-4">
        <div>
          <p className="text-sm text-muted-foreground">Total</p>
          <p className="text-4xl font-semibold" aria-live="polite">
            {emReais(total ?? 0n)}
          </p>
        </div>

        <form
          className="flex flex-col gap-3"
          onSubmit={(evento) => {
            evento.preventDefault();
            if (podeFinalizar) venda.mutate();
          }}
          noValidate
        >
          <Label htmlFor={idEntregue}>Dinheiro recebido (R$)</Label>
          <Input
            id={idEntregue}
            inputMode="decimal"
            placeholder="0,00"
            className="h-12 text-right text-lg"
            value={entregue}
            aria-invalid={entregue !== "" && recebido === null}
            disabled={venda.isPending}
            onChange={(evento) => setEntregue(evento.target.value)}
          />
          <Button
            type="button"
            variant="outline"
            disabled={total === null || venda.isPending}
            onClick={() => total !== null && setEntregue(emTexto(total))}
          >
            Valor exato
          </Button>

          <div className="flex items-baseline justify-between">
            <span className="text-sm text-muted-foreground">Troco</span>
            <span className="text-2xl font-semibold">{troco !== null && troco >= 0n ? emReais(troco) : "—"}</span>
          </div>
          {troco !== null && troco < 0n && <p className="text-sm text-destructive">O dinheiro recebido é menor que o total.</p>}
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
              <dt className="text-muted-foreground">Recebido</dt>
              <dd className="text-right">{dinheiro(recibo.entregue)}</dd>
              <dt className="text-2xl font-semibold">Troco</dt>
              <dd className="text-right text-2xl font-semibold">{dinheiro(recibo.troco)}</dd>
            </dl>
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
