import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Loader2, Unlink } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { consultaDaSessao, consultaDosOperadores } from "@/features/login/consultas";
import { desvincularTerminal, mensagemDeErro } from "@/lib/comandos";

import { consultaDoTerminal } from "./consultas";

export function DesvincularCaixa() {
  const [aberto, setAberto] = useState(false);
  const queryClient = useQueryClient();
  const navigate = useNavigate();

  const desvinculo = useMutation({
    mutationFn: desvincularTerminal,
    onSuccess: async () => {
      // O que está em cache era do caixa anterior.
      queryClient.removeQueries(consultaDosOperadores);
      queryClient.setQueryData(consultaDaSessao.queryKey, null);
      queryClient.setQueryData(consultaDoTerminal.queryKey, null);
      await navigate({ to: "/ativacao" });
    },
  });

  return (
    <Dialog
      open={aberto}
      onOpenChange={(abrir) => {
        if (desvinculo.isPending) return;
        desvinculo.reset();
        setAberto(abrir);
      }}
    >
      <DialogTrigger asChild>
        <Button variant="ghost" size="sm" className="text-muted-foreground">
          <Unlink aria-hidden />
          Desvincular caixa
        </Button>
      </DialogTrigger>
      <DialogContent showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>Desvincular este caixa?</DialogTitle>
          <DialogDescription>
            Este computador deixa de operar o caixa. Para voltar a usar, será preciso gerar uma nova chave no
            ClickFinanças.
          </DialogDescription>
        </DialogHeader>
        {desvinculo.error && (
          <p role="alert" className="text-sm text-destructive">
            {mensagemDeErro(desvinculo.error)}
          </p>
        )}
        <DialogFooter>
          <DialogClose asChild>
            <Button variant="outline" size="lg" disabled={desvinculo.isPending}>
              Cancelar
            </Button>
          </DialogClose>
          <Button variant="destructive" size="lg" onClick={() => desvinculo.mutate()} disabled={desvinculo.isPending}>
            {desvinculo.isPending && <Loader2 className="animate-spin" aria-hidden />}
            Desvincular
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
