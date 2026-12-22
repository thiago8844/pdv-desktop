import { useMutation, useQuery } from "@tanstack/react-query";
import { Loader2, UserPlus, UserRound, X } from "lucide-react";
import { useEffect, useId, useState } from "react";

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
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { buscarClientes, cadastrarCliente, mensagemDeErro, type ClienteDaVenda } from "@/lib/comandos";

const MINIMO_DA_BUSCA = 3;

type Props = {
  cliente: ClienteDaVenda | null;
  desabilitado: boolean;
  onChange: (cliente: ClienteDaVenda | null) => void;
};

// Cliente da venda: busca no servidor (precisa de conexão) ou cadastro mínimo, que vale também sem conexão.
export function ClienteDaVendaCampo({ cliente, desabilitado, onChange }: Props) {
  const [aberto, setAberto] = useState(false);
  const idBusca = useId();
  const idNome = useId();
  const idDocumento = useId();

  const [termo, setTermo] = useState("");
  const [buscado, setBuscado] = useState("");
  const [nome, setNome] = useState("");
  const [documento, setDocumento] = useState("");

  // Espera o operador parar de digitar antes de consultar o servidor.
  useEffect(() => {
    const espera = window.setTimeout(() => setBuscado(termo.trim()), 300);
    return () => window.clearTimeout(espera);
  }, [termo]);

  const { data: achados, error: erroDaBusca, isFetching } = useQuery({
    queryKey: ["clientes", buscado],
    queryFn: () => buscarClientes(buscado),
    enabled: aberto && buscado.length >= MINIMO_DA_BUSCA,
    retry: false,
    staleTime: 30_000,
  });

  const cadastro = useMutation({
    mutationFn: () => cadastrarCliente(nome, documento),
    onSuccess: (novo) => escolher({ tipo: "novo", ...novo }),
  });

  // F4 também serve para trocar o cliente já escolhido.
  useAtalho("cliente", () => setAberto(true), { ativo: !desabilitado });

  const escolher = (escolhido: ClienteDaVenda) => {
    onChange(escolhido);
    setAberto(false);
    setTermo("");
    setBuscado("");
    setNome("");
    setDocumento("");
    cadastro.reset();
  };

  return (
    <div className="flex flex-col gap-2">
      <p className="flex items-center justify-between text-sm font-medium">
        Cliente <Tecla id="cliente" />
      </p>
      {cliente ? (
        <div className="flex items-center justify-between gap-2 rounded-md border p-2">
          <div className="min-w-0">
            <p className="truncate font-medium">{cliente.nome}</p>
            <p className="truncate text-xs text-muted-foreground">
              {cliente.documento ?? "sem documento"}
              {cliente.tipo === "novo" && " · cadastro novo"}
            </p>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            aria-label="Tirar o cliente da venda"
            disabled={desabilitado}
            onClick={() => onChange(null)}
          >
            <X aria-hidden />
          </Button>
        </div>
      ) : (
        <Button type="button" variant="outline" disabled={desabilitado} onClick={() => setAberto(true)}>
          <UserRound aria-hidden /> Identificar cliente
        </Button>
      )}

      <Dialog open={aberto} onOpenChange={setAberto}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Cliente da venda</DialogTitle>
            <DialogDescription>Busque pelo nome ou documento, ou cadastre um cliente novo.</DialogDescription>
          </DialogHeader>

          <div className="flex flex-col gap-2">
            <Label htmlFor={idBusca}>Buscar cliente</Label>
            <Input
              id={idBusca}
              autoFocus
              autoComplete="off"
              placeholder="Nome, CPF ou CNPJ (ao menos 3 caracteres)"
              value={termo}
              onChange={(evento) => setTermo(evento.target.value)}
            />
            {isFetching && <p className="text-sm text-muted-foreground">Buscando…</p>}
            {erroDaBusca && (
              <p role="alert" className="text-sm text-destructive">
                {mensagemDeErro(erroDaBusca)} Sem conexão, cadastre o cliente abaixo.
              </p>
            )}
            {achados && achados.length === 0 && (
              <p className="text-sm text-muted-foreground">Nenhum cliente encontrado. Cadastre-o abaixo.</p>
            )}
            {achados && achados.length > 0 && (
              <ul className="max-h-48 overflow-auto rounded-md border">
                {achados.map((achado) => (
                  <li key={achado.id}>
                    <button
                      type="button"
                      className="flex w-full items-center justify-between gap-4 px-3 py-2 text-left hover:bg-muted"
                      onClick={() => escolher({ tipo: "existente", ...achado })}
                    >
                      <span>{achado.nome}</span>
                      <span className="text-xs text-muted-foreground">{achado.documento ?? "sem documento"}</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>

          <form
            className="flex flex-col gap-2 border-t pt-4"
            noValidate
            onSubmit={(evento) => {
              evento.preventDefault();
              // O diálogo fica dentro do formulário da venda na árvore do React: sem isto, cadastrar finalizaria a venda.
              evento.stopPropagation();
              cadastro.mutate();
            }}
          >
            <p className="text-sm font-medium">Cadastrar cliente novo</p>
            <Label htmlFor={idNome}>Nome</Label>
            <Input id={idNome} autoComplete="off" value={nome} onChange={(evento) => setNome(evento.target.value)} />
            <Label htmlFor={idDocumento}>CPF ou CNPJ (opcional)</Label>
            <Input
              id={idDocumento}
              inputMode="numeric"
              autoComplete="off"
              value={documento}
              onChange={(evento) => setDocumento(evento.target.value)}
            />
            {cadastro.error && (
              <p role="alert" className="text-sm text-destructive">
                {mensagemDeErro(cadastro.error)}
              </p>
            )}
            <DialogFooter>
              <Button type="button" variant="ghost" onClick={() => setAberto(false)}>
                Cancelar
              </Button>
              <Button type="submit" disabled={nome.trim() === "" || cadastro.isPending}>
                {cadastro.isPending ? <Loader2 className="animate-spin" aria-hidden /> : <UserPlus aria-hidden />}
                Cadastrar e usar
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
