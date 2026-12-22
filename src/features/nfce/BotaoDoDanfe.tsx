import { useMutation } from "@tanstack/react-query";
import { Loader2, Printer } from "lucide-react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { imprimirDanfe, mensagemDeErro } from "@/lib/comandos";

/**
 * Abre o DANFE da NFC-e no leitor de PDF do sistema, de onde o operador imprime. O arquivo fica guardado no
 * computador desde a emissão, então reimprimir funciona sem internet.
 */
export function BotaoDoDanfe({ venda, atalho = false, tamanho = "default" }: { venda: string; atalho?: boolean; tamanho?: "default" | "sm" }) {
  const abrir = useMutation({
    mutationFn: () => imprimirDanfe(venda),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
  });
  useAtalho("imprimirDanfe", () => abrir.mutate(), { ativo: atalho && !abrir.isPending, emDialogo: true });

  return (
    <Button type="button" variant="outline" size={tamanho} disabled={abrir.isPending} onClick={() => abrir.mutate()}>
      {abrir.isPending ? <Loader2 className="animate-spin" aria-hidden /> : <Printer aria-hidden />}
      Imprimir DANFE {atalho && <Tecla id="imprimirDanfe" />}
    </Button>
  );
}
