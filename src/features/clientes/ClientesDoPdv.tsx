import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, UserPlus, Users } from "lucide-react";
import { useEffect, useId, useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { consultaDaFila } from "@/features/caixa/consultas";
import {
  buscarClientes,
  cadastrarCliente,
  mensagemDeErro,
  type CadastroDeCliente,
} from "@/lib/comandos";

import { consultaDosCadastrosDeClientes } from "./consultas";

const MINIMO_DA_BUSCA = 3;

const dataEHora = (instante: string) =>
  new Date(instante).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" });

const situacao = (cadastro: CadastroDeCliente) => {
  if (cadastro.situacao === "enviado") return "Enviado";
  if (cadastro.situacao === "recusado") return "Recusado pelo servidor";
  return cadastro.mensagem ? "Aguardando nova tentativa" : "Aguardando envio";
};

// Cadastro de cliente fora da venda: consulta o servidor (precisa de conexão) e cadastra com o mínimo (nome e
// documento), que vale também sem conexão. A venda depois acha o cliente pela busca.
export function ClientesDoPdv({ className }: { className?: string } = {}) {
  const queryClient = useQueryClient();
  const [aberto, setAberto] = useState(false);
  const idBusca = useId();
  const idNome = useId();
  const idDocumento = useId();

  const [termo, setTermo] = useState("");
  const [buscado, setBuscado] = useState("");
  const [nome, setNome] = useState("");
  const [documento, setDocumento] = useState("");
  const [cadastrado, setCadastrado] = useState<string | null>(null);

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

  const { data: cadastros = [] } = useQuery({ ...consultaDosCadastrosDeClientes, enabled: aberto });

  const cadastro = useMutation({
    mutationFn: () => cadastrarCliente(nome, documento),
    onSuccess: async (novo) => {
      setCadastrado(novo.nome);
      setNome("");
      setDocumento("");
      await Promise.all([
        queryClient.invalidateQueries(consultaDosCadastrosDeClientes),
        queryClient.invalidateQueries(consultaDaFila),
      ]);
    },
  });

  const fechar = (abrir: boolean) => {
    if (cadastro.isPending) return;
    setAberto(abrir);
    if (!abrir) {
      setTermo("");
      setBuscado("");
      setNome("");
      setDocumento("");
      setCadastrado(null);
      cadastro.reset();
    }
  };

  useAtalho("clientes", () => fechar(true));

  return (
    <Dialog open={aberto} onOpenChange={fechar}>
      <DialogTrigger asChild>
        <Button variant="outline" className={className}>
          <Users aria-hidden />
          Clientes <Tecla id="clientes" />
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Clientes</DialogTitle>
          <DialogDescription>
            Consulte os clientes da empresa ou cadastre um novo, com nome e, se quiser, CPF ou CNPJ. Os dados
            completos (telefone, endereço) são preenchidos depois, no sistema.
          </DialogDescription>
        </DialogHeader>

        <form
          className="flex flex-col gap-2"
          noValidate
          onSubmit={(evento) => {
            evento.preventDefault();
            // O diálogo é filho do formulário da tela na árvore do React: sem isto, o envio chega nele.
            evento.stopPropagation();
            setCadastrado(null);
            cadastro.mutate();
          }}
        >
          <p className="text-sm font-medium">Novo cliente</p>
          <Label htmlFor={idNome}>Nome</Label>
          <Input
            id={idNome}
            autoFocus
            autoComplete="off"
            value={nome}
            disabled={cadastro.isPending}
            onChange={(evento) => setNome(evento.target.value)}
          />
          <Label htmlFor={idDocumento}>CPF ou CNPJ (opcional)</Label>
          <Input
            id={idDocumento}
            inputMode="numeric"
            autoComplete="off"
            value={documento}
            disabled={cadastro.isPending}
            onChange={(evento) => setDocumento(evento.target.value)}
          />
          {cadastro.error && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(cadastro.error)}
            </p>
          )}
          {cadastrado && (
            <p role="status" className="text-sm text-muted-foreground">
              {cadastrado} cadastrado. O envio ao servidor é automático.
            </p>
          )}
          <div className="flex justify-end">
            <Button type="submit" disabled={nome.trim() === "" || cadastro.isPending}>
              {cadastro.isPending ? <Loader2 className="animate-spin" aria-hidden /> : <UserPlus aria-hidden />}
              Cadastrar cliente
            </Button>
          </div>
        </form>

        <div className="flex flex-col gap-2 border-t pt-4">
          <p className="text-sm font-medium">Cadastros feitos neste computador</p>
          {cadastros.length === 0 ? (
            <p className="text-sm text-muted-foreground">Nenhum cadastro feito aqui ainda.</p>
          ) : (
            <ul className="max-h-48 divide-y overflow-auto rounded-md border">
              {cadastros.map((item) => (
                <li key={item.operacao_id} className="flex items-start justify-between gap-4 px-3 py-2">
                  <div className="min-w-0">
                    <p className="truncate font-medium">{item.nome}</p>
                    <p className="text-xs text-muted-foreground">
                      {item.documento ?? "sem documento"} · {dataEHora(item.ocorrido_em)}
                    </p>
                    {item.mensagem && item.situacao !== "enviado" && (
                      <p className="text-xs text-destructive">{item.mensagem}</p>
                    )}
                  </div>
                  <span
                    className={
                      item.situacao === "recusado"
                        ? "shrink-0 text-xs text-destructive"
                        : "shrink-0 text-xs text-muted-foreground"
                    }
                  >
                    {situacao(item)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="flex flex-col gap-2 border-t pt-4">
          <Label htmlFor={idBusca}>Consultar clientes da empresa</Label>
          <Input
            id={idBusca}
            autoComplete="off"
            placeholder="Nome, CPF ou CNPJ (ao menos 3 caracteres)"
            value={termo}
            onChange={(evento) => setTermo(evento.target.value)}
          />
          {isFetching && <p className="text-sm text-muted-foreground">Buscando…</p>}
          {erroDaBusca && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(erroDaBusca)} A consulta precisa de conexão; o cadastro funciona sem ela.
            </p>
          )}
          {achados && achados.length === 0 && (
            <p className="text-sm text-muted-foreground">Nenhum cliente encontrado.</p>
          )}
          {achados && achados.length > 0 && (
            <ul className="max-h-48 divide-y overflow-auto rounded-md border">
              {achados.map((achado) => (
                <li key={achado.id} className="flex items-center justify-between gap-4 px-3 py-2">
                  <span>{achado.nome}</span>
                  <span className="text-xs text-muted-foreground">{achado.documento ?? "sem documento"}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
