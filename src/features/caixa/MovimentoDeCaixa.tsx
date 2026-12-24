import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2 } from "lucide-react";
import { useId, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { mensagemDeErro, movimentarCaixa, type Movimento } from "@/lib/comandos";

import { consultaDaFila, consultaDaAbertura, consultaDoResumo } from "./consultas";

const TEXTOS = {
  sangria: { botao: "Sangria", titulo: "Sangria", descricao: "Retirada de dinheiro da gaveta, por exemplo para o cofre.", ok: "Registrar sangria" },
  suprimento: { botao: "Suprimento", titulo: "Suprimento", descricao: "Entrada de dinheiro na gaveta, por exemplo troco.", ok: "Registrar suprimento" },
} as const;

// Sangria e suprimento: o núcleo confere as regras e grava na fila.
export function MovimentoDeCaixa({ tipo, className }: { tipo: Movimento; className?: string }) {
  const texto = TEXTOS[tipo];
  const queryClient = useQueryClient();
  const idValor = useId();
  const idMotivo = useId();
  const [aberto, setAberto] = useState(false);
  const [valor, setValor] = useState("");
  const [motivo, setMotivo] = useState("");

  const { data: abertura } = useQuery(consultaDaAbertura);
  const { data: resumo } = useQuery(consultaDoResumo);
  const permitido = tipo === "sangria" ? abertura?.permitir_sangria : abertura?.permitir_suprimento;
  const exigeMotivo = abertura?.exigir_motivo_movimentacao ?? false;

  const registro = useMutation({
    mutationFn: () => movimentarCaixa(tipo, valor, motivo),
    onSuccess: async () => {
      await queryClient.invalidateQueries(consultaDoResumo);
      await queryClient.invalidateQueries(consultaDaFila);
      setAberto(false);
    },
  });

  const mudar = (abrir: boolean) => {
    if (registro.isPending) return;
    if (abrir) {
      setValor("");
      setMotivo("");
      registro.reset();
    }
    setAberto(abrir);
  };
  useAtalho(tipo, () => mudar(true), { ativo: permitido !== false });

  if (permitido === false) return null;

  const enviar = (evento: FormEvent) => {
    evento.preventDefault();
    registro.mutate();
  };

  return (
    <Dialog
      open={aberto}
      onOpenChange={mudar}
    >
      <DialogTrigger asChild>
        <Button variant="outline" className={className}>
          {texto.botao} <Tecla id={tipo} />
        </Button>
      </DialogTrigger>
      <DialogContent showCloseButton={false}>
        <form onSubmit={enviar} className="flex flex-col gap-4" noValidate>
          <DialogHeader>
            <DialogTitle>{texto.titulo}</DialogTitle>
            <DialogDescription>
              {texto.descricao}
              {resumo?.valores && ` Saldo atual da gaveta: R$ ${resumo.valores.saldo.replace(".", ",")}.`}
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-2">
            <Label htmlFor={idValor}>Valor (R$)</Label>
            <Input
              id={idValor}
              inputMode="decimal"
              autoFocus
              placeholder="0,00"
              className="h-12 text-right text-lg"
              value={valor}
              disabled={registro.isPending}
              onChange={(evento) => setValor(evento.target.value)}
            />
          </div>
          <div className="flex flex-col gap-2">
            <Label htmlFor={idMotivo}>Motivo{exigeMotivo ? "" : " (opcional)"}</Label>
            <Textarea id={idMotivo} value={motivo} disabled={registro.isPending} onChange={(evento) => setMotivo(evento.target.value)} />
          </div>
          {registro.error && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(registro.error)}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="ghost" disabled={registro.isPending} onClick={() => setAberto(false)}>
              Cancelar
            </Button>
            <Button type="submit" disabled={registro.isPending}>
              {registro.isPending && <Loader2 className="animate-spin" aria-hidden />}
              {texto.ok}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
