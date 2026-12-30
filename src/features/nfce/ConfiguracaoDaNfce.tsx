import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Loader2, RefreshCw } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { type ConfiguracaoNfce, mensagemDeErro, salvarConfiguracaoNfce, type SituacaoDoCertificado } from "@/lib/comandos";

import { consultaDaConfiguracaoNfce } from "./consultas";
import { esquemaDaNfce, type FormularioDaNfce, paraDados, paraFormulario, ROTULO_DO_AMBIENTE } from "./esquema";

const CERTIFICADO: Record<SituacaoDoCertificado, string> = {
  valido: "Válido",
  vencendo: "Vencendo",
  vencido: "Vencido",
  desconhecida: "Validade não registrada",
};

function Linha({ rotulo, children }: { rotulo: string; children: React.ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 py-2 text-sm">
      <span className="text-muted-foreground">{rotulo}</span>
      <span className="text-right">{children}</span>
    </div>
  );
}

function descreverCertificado({ situacao, validade, dias_restantes }: ConfiguracaoNfce["certificado"]) {
  const data = validade ? new Date(`${validade}T12:00:00`).toLocaleDateString("pt-BR") : null;
  if (situacao === "vencido") return `Vencido em ${data}. Ninguém emite até renovar (no sistema web).`;
  if (situacao === "vencendo") return `Vence em ${dias_restantes} dia(s), em ${data}. Providencie a renovação.`;
  if (situacao === "valido") return `${CERTIFICADO.valido} até ${data}`;
  return CERTIFICADO.desconhecida;
}

// Resumo do que o servidor tem para a NFC-e e o diálogo para o gerente acertar série, número e CSC.
// Ambiente, token e certificado só mudam no sistema web.
export function ConfiguracaoDaNfce() {
  const configuracao = useQuery(consultaDaConfiguracaoNfce);

  if (configuracao.isPending) {
    return <p className="py-3 text-sm text-muted-foreground">Consultando a configuração da NFC-e no servidor…</p>;
  }
  if (configuracao.error) {
    return (
      <div role="status" className="flex items-center justify-between gap-3 py-3 text-sm">
        <span>{mensagemDeErro(configuracao.error)} A configuração da NFC-e só pode ser vista com conexão.</span>
        <Button type="button" variant="outline" size="sm" onClick={() => configuracao.refetch()} disabled={configuracao.isFetching}>
          <RefreshCw className={configuracao.isFetching ? "animate-spin" : undefined} aria-hidden />
          Tentar de novo
        </Button>
      </div>
    );
  }

  const dados = configuracao.data;
  return (
    <div className="flex flex-col py-2">
      {dados.simulado && (
        <p role="note" className="mb-2 flex items-center gap-2 rounded-md border border-amber-500 bg-amber-50 p-2 text-sm text-amber-900">
          <AlertTriangle className="size-4 shrink-0" aria-hidden />
          Servidor de desenvolvimento: o emissor é simulado e as notas não têm valor fiscal.
        </p>
      )}
      <div
        role="status"
        className={`mb-1 flex items-start gap-2 rounded-md border p-2 text-sm ${dados.pronto ? "border-green-600 text-green-800" : "border-destructive text-destructive"}`}
      >
        {dados.pronto ? <CheckCircle2 className="mt-0.5 size-4 shrink-0" aria-hidden /> : <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden />}
        {dados.pronto ? (
          <span>NFC-e pronta para emitir.</span>
        ) : (
          <ul className="list-disc pl-4">
            {dados.pendencias.map((pendencia) => (
              <li key={pendencia}>{pendencia}</li>
            ))}
          </ul>
        )}
      </div>
      <div className="divide-y">
        <Linha rotulo="Ambiente">{dados.ambiente ? ROTULO_DO_AMBIENTE[dados.ambiente] : "Não escolhido"}</Linha>
        <Linha rotulo="Série e próximo número">
          {dados.serie ?? "—"} · {dados.proximo_numero ?? "—"}
        </Linha>
        <Linha rotulo="CSC">
          {dados.csc_preenchido ? `ID ${dados.csc_id ?? "—"} · termina em ${dados.csc_final ?? "—"}` : "Não informado"}
        </Linha>
        <Linha rotulo="Certificado digital">{descreverCertificado(dados.certificado)}</Linha>
      </div>
      <div className="pt-3">
        <FormularioDaNfceEmDialogo configuracao={dados} />
      </div>
    </div>
  );
}

function FormularioDaNfceEmDialogo({ configuracao }: { configuracao: ConfiguracaoNfce }) {
  const queryClient = useQueryClient();
  const [aberto, setAberto] = useState(false);
  const [formulario, setFormulario] = useState<FormularioDaNfce>(() => paraFormulario(configuracao));
  const [erros, setErros] = useState<Partial<Record<keyof FormularioDaNfce, string>>>({});
  const ids = { serie: useId(), numero: useId(), cscId: useId(), csc: useId() };

  const salvar = useMutation({
    mutationFn: () => salvarConfiguracaoNfce(paraDados(formulario)),
    onSuccess: async (nova) => {
      queryClient.setQueryData(consultaDaConfiguracaoNfce.queryKey, nova);
      setAberto(false);
      toast.success("Configuração da NFC-e salva com sucesso.", { id: "nfce-salva", duration: 2000 });
    },
  });

  const mudar = (abrir: boolean) => {
    if (salvar.isPending) return;
    if (abrir) {
      setFormulario(paraFormulario(configuracao));
      setErros({});
      salvar.reset();
    }
    setAberto(abrir);
  };

  const alterar = <C extends keyof FormularioDaNfce>(campo: C, valor: FormularioDaNfce[C]) =>
    setFormulario((atual) => ({ ...atual, [campo]: valor }));

  const enviar = (evento: FormEvent) => {
    evento.preventDefault();
    // O diálogo fica dentro do formulário de configurações do PDV: sem isto o submit subiria e salvaria aquele também.
    evento.stopPropagation();
    const resultado = esquemaDaNfce(configuracao.csc_preenchido).safeParse(formulario);
    if (!resultado.success) {
      const achados: Partial<Record<keyof FormularioDaNfce, string>> = {};
      for (const problema of resultado.error.issues) {
        const campo = problema.path[0] as keyof FormularioDaNfce;
        achados[campo] ??= problema.message;
      }
      setErros(achados);
      return;
    }
    setErros({});
    salvar.mutate();
  };

  const bloqueado = salvar.isPending || !configuracao.pode_editar;
  return (
    <Dialog open={aberto} onOpenChange={mudar}>
      <DialogTrigger asChild>
        <Button type="button" variant="outline">
          Configurar NFC-e
        </Button>
      </DialogTrigger>
      <DialogContent showCloseButton={false}>
        <form onSubmit={enviar} className="flex flex-col gap-4" noValidate>
          <DialogHeader>
            <DialogTitle>Configuração da NFC-e</DialogTitle>
            <DialogDescription>
              Vale para a empresa toda, não só para este caixa. Ambiente, token e certificado são alterados no sistema web.
            </DialogDescription>
          </DialogHeader>
          {!configuracao.pode_editar && (
            <p role="note" className="rounded-md border p-2 text-sm">
              Seu usuário pode ver, mas não alterar as configurações fiscais. Peça a um gerente.
            </p>
          )}
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label htmlFor="nfce-ativa">Emitir NFC-e</Label>
              <p className="text-xs text-muted-foreground">Desligada, nenhuma NFC-e sai, nem pelo PDV web.</p>
            </div>
            <Switch id="nfce-ativa" checked={formulario.ativo} disabled={bloqueado} onCheckedChange={(valor) => alterar("ativo", valor)} />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <Campo id={ids.serie} rotulo="Série" erro={erros.serie}>
              <Input id={ids.serie} inputMode="numeric" value={formulario.serie} disabled={bloqueado || !formulario.ativo} onChange={(e) => alterar("serie", e.target.value)} />
            </Campo>
            <Campo id={ids.numero} rotulo="Próximo número" erro={erros.proximo_numero} ajuda="Nunca menor que o da última nota emitida na série.">
              <Input
                id={ids.numero}
                inputMode="numeric"
                value={formulario.proximo_numero}
                disabled={bloqueado || !formulario.ativo}
                onChange={(e) => alterar("proximo_numero", e.target.value)}
              />
            </Campo>
          </div>
          <Campo id={ids.cscId} rotulo="ID do CSC" erro={erros.csc_id}>
            <Input id={ids.cscId} value={formulario.csc_id} disabled={bloqueado} onChange={(e) => alterar("csc_id", e.target.value)} />
          </Campo>
          <Campo
            id={ids.csc}
            rotulo="CSC"
            erro={erros.csc}
            ajuda={configuracao.csc_preenchido ? `Em branco mantém o atual (termina em ${configuracao.csc_final ?? "—"}).` : "Código de segurança do contribuinte, do portal da SEFAZ."}
          >
            <Input
              id={ids.csc}
              type="password"
              autoComplete="off"
              value={formulario.csc}
              disabled={bloqueado}
              onChange={(e) => alterar("csc", e.target.value)}
            />
          </Campo>
          {salvar.error && (
            <p role="alert" className="text-sm text-destructive">
              {mensagemDeErro(salvar.error)}
            </p>
          )}
          <DialogFooter>
            <Button type="button" variant="ghost" disabled={salvar.isPending} onClick={() => setAberto(false)}>
              Cancelar
            </Button>
            <Button type="submit" disabled={bloqueado}>
              {salvar.isPending && <Loader2 className="animate-spin" aria-hidden />}
              Salvar NFC-e
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function Campo({ id, rotulo, erro, ajuda, children }: { id: string; rotulo: string; erro?: string; ajuda?: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={id}>{rotulo}</Label>
      {children}
      {erro ? (
        <p role="alert" className="text-xs text-destructive">
          {erro}
        </p>
      ) : (
        ajuda && <p className="text-xs text-muted-foreground">{ajuda}</p>
      )}
    </div>
  );
}
