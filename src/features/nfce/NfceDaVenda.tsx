import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Loader2, XCircle } from "lucide-react";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { emitirNfce, mensagemDeErro, type NotaDaVenda, notaDaVenda, type PoliticaNfce } from "@/lib/comandos";

import { BotaoDoDanfe } from "./BotaoDoDanfe";
import { erroDoDocumento, erroDoEmail, mascararDocumento } from "./documento";

const MOTIVO_SUGERIDO = "Emissor sem resposta no momento da venda (mais de 30 segundos).";

const chaveDaConsulta = (venda: string) => ["nfce", venda] as const;

/** Chave de acesso em blocos de 4 dígitos, como aparece no cupom. */
export const chaveEmBlocos = (chave: string) => chave.replace(/(\d{4})(?=\d)/g, "$1 ");

/**
 * Emite a NFC-e e guarda o desfecho mesmo que o diálogo da venda já tenha sido fechado: o aviso sai por toast.
 */
function usarEmissao(venda: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ cpf, email, motivo = null }: { cpf: string | null; email: string | null; motivo?: string | null }) => {
      try {
        const nota = await emitirNfce(venda, cpf, email, motivo);
        queryClient.setQueryData(chaveDaConsulta(venda), nota);
        if (nota.situacao === "rejeitada") toast.error(`NFC-e rejeitada: ${nota.mensagem ?? "veja o motivo na venda."}`);
        else if (nota.situacao === "contingencia") toast.warning(`NFC-e ${nota.numero} emitida em contingência.`);
        else toast.success(`NFC-e ${nota.numero} autorizada.`);
        return nota;
      } catch (erro) {
        // O núcleo já guardou o que aconteceu: a tela relê.
        await queryClient.invalidateQueries({ queryKey: chaveDaConsulta(venda) });
        toast.error(mensagemDeErro(erro));
        throw erro;
      }
    },
  });
}

function Resultado({ nota }: { nota: NotaDaVenda }) {
  const identificacao = nota.numero !== null ? `NFC-e ${nota.numero}, série ${nota.serie}` : "NFC-e";
  switch (nota.situacao) {
    case "autorizada":
      return (
        <div role="status" className="flex gap-2 rounded-md border border-green-600 p-3 text-sm text-green-800">
          <CheckCircle2 className="mt-0.5 size-4 shrink-0" aria-hidden />
          <div>
            <p className="font-medium">{identificacao} autorizada.</p>
            {nota.chave && <p className="break-all font-mono text-xs">{chaveEmBlocos(nota.chave)}</p>}
            {nota.cpf && <p className="text-xs">Documento na nota: {mascararDocumento(nota.cpf)}</p>}
            <div className="mt-2">
              <BotaoDoDanfe venda={nota.venda} atalho />
            </div>
          </div>
        </div>
      );
    case "contingencia":
      return (
        <div role="status" className="flex gap-2 rounded-md border border-amber-500 bg-amber-50 p-3 text-sm text-amber-900">
          <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden />
          <div>
            <p className="font-medium">{identificacao} emitida em contingência.</p>
            <p>{nota.mensagem}</p>
            <div className="mt-2">
              <BotaoDoDanfe venda={nota.venda} atalho />
            </div>
          </div>
        </div>
      );
    case "cancelada":
      return (
        <p role="status" className="rounded-md border p-3 text-sm">
          {identificacao} cancelada.
        </p>
      );
    case "incerta":
      return (
        <div role="alert" className="flex gap-2 rounded-md border border-destructive p-3 text-sm text-destructive">
          <XCircle className="mt-0.5 size-4 shrink-0" aria-hidden />
          <div>
            <p className="font-medium">Não dá para saber se a NFC-e saiu.</p>
            <p>{nota.mensagem}</p>
            <p className="text-xs">Não emita por outro caminho: a nota pode já existir.</p>
          </div>
        </div>
      );
    case "rejeitada":
      return (
        <div role="alert" className="flex gap-2 rounded-md border border-destructive p-3 text-sm text-destructive">
          <XCircle className="mt-0.5 size-4 shrink-0" aria-hidden />
          <div>
            <p className="font-medium">NFC-e não emitida.</p>
            <p>{nota.mensagem}</p>
            {nota.erros.length > 0 && (
              <ul className="mt-1 list-disc pl-4 text-xs">
                {nota.erros.map((erro) => (
                  <li key={erro}>{erro}</li>
                ))}
              </ul>
            )}
          </div>
        </div>
      );
    default:
      return null;
  }
}

// Bloco "NFC-e" do diálogo da venda registrada, conforme a política do PDV: nunca, perguntando ou sempre.
// A emissão só começa depois que o servidor recebe a venda (o núcleo sobe a fila antes de pedir a nota).
export function NfceDaVenda({ venda, politica, documentoDoCliente }: { venda: string; politica: PoliticaNfce; documentoDoCliente: string | null }) {
  const idCpf = useId();
  const idEmail = useId();
  const idMotivo = useId();
  const { data: nota } = useQuery({ queryKey: chaveDaConsulta(venda), queryFn: () => notaDaVenda(venda) });
  const [cpf, setCpf] = useState(() => mascararDocumento(documentoDoCliente ?? ""));
  const [email, setEmail] = useState("");
  const [erros, setErros] = useState<{ cpf?: string; email?: string }>({});
  const emissao = usarEmissao(venda);
  const emitindo = emissao.isPending || nota?.situacao === "emitindo";
  const jaTemNota = nota !== undefined && nota !== null && ["autorizada", "contingencia", "cancelada", "incerta"].includes(nota.situacao);

  const [motivo, setMotivo] = useState(MOTIVO_SUGERIDO);
  const [erroDoMotivo, setErroDoMotivo] = useState<string | null>(null);
  // O emissor não respondeu a tempo: só então se oferece a contingência (a SEFAZ pode estar fora do ar).
  const semResposta = !emissao.isPending && emissao.error !== null && (emissao.error as { codigo?: string }).codigo === "sem_resposta";

  const emitirEmContingencia = () => {
    const tamanho = motivo.trim().length;
    if (tamanho < 15 || tamanho > 255) {
      setErroDoMotivo("Descreva o motivo com 15 a 255 caracteres.");
      return;
    }
    setErroDoMotivo(null);
    emissao.mutate({ cpf: cpf.trim() === "" ? null : cpf, email: email.trim() === "" ? null : email.trim(), motivo: motivo.trim() });
  };

  const emitir = (documento: string, enderecoDeEmail: string) => {
    const erroCpf = erroDoDocumento(documento);
    const erroEmail = erroDoEmail(enderecoDeEmail);
    setErros({ cpf: erroCpf ?? undefined, email: erroEmail ?? undefined });
    if (erroCpf || erroEmail) return;
    emissao.mutate({ cpf: documento.trim() === "" ? null : documento, email: enderecoDeEmail.trim() === "" ? null : enderecoDeEmail.trim() });
  };

  // Política automática: emite assim que a venda é registrada, uma vez só, com o documento do cliente se houver.
  const disparou = useRef(false);
  useEffect(() => {
    if (politica === "nfc_automatica" && nota === null && !disparou.current) {
      disparou.current = true;
      emitir(cpf, email);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [politica, nota]);

  useAtalho("emitirNfce", () => emitir(cpf, email), { ativo: politica !== "nfc_nao" && !emitindo && !jaTemNota, emDialogo: true });

  if (politica === "nfc_nao") return null;

  const enviar = (evento: FormEvent) => {
    evento.preventDefault();
    evento.stopPropagation();
    emitir(cpf, email);
  };

  return (
    <section aria-label="NFC-e" className="flex flex-col gap-3 border-t pt-3">
      <p className="text-sm font-medium">NFC-e</p>
      {nota && !emitindo && <Resultado nota={nota} />}
      {emissao.error && !emitindo && nota?.situacao !== "incerta" && (
        <p role="alert" className="rounded-md border border-destructive p-3 text-sm text-destructive">
          {mensagemDeErro(emissao.error)}
        </p>
      )}
      {emitindo && (
        <p role="status" className="flex items-center gap-2 text-sm">
          <Loader2 className="size-4 animate-spin" aria-hidden />
          Emitindo a NFC-e… pode levar alguns segundos. Se a internet cair, a venda continua salva e a nota não duplica.
        </p>
      )}
      {semResposta && (
        <div className="flex flex-col gap-2 rounded-md border border-amber-500 bg-amber-50 p-3 text-sm text-amber-900">
          <p className="font-medium">O emissor não respondeu. A SEFAZ pode estar fora do ar.</p>
          <p>
            Tente de novo ou emita em contingência: a nota sai agora, com o DANFE para o cliente, e é transmitida à SEFAZ depois.
          </p>
          <Label htmlFor={idMotivo}>Motivo da contingência</Label>
          <Textarea id={idMotivo} value={motivo} onChange={(e) => setMotivo(e.target.value)} rows={2} />
          {erroDoMotivo && (
            <p role="alert" className="text-xs text-destructive">
              {erroDoMotivo}
            </p>
          )}
          <Button type="button" variant="outline" className="self-start" onClick={emitirEmContingencia}>
            Emitir em contingência
          </Button>
        </div>
      )}
      {!emitindo && !jaTemNota && (
        <form onSubmit={enviar} className="flex flex-col gap-3" noValidate>
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={idCpf}>CPF/CNPJ na nota (opcional)</Label>
              <Input id={idCpf} inputMode="numeric" value={cpf} onChange={(e) => setCpf(mascararDocumento(e.target.value))} placeholder="000.000.000-00" />
              {erros.cpf && (
                <p role="alert" className="text-xs text-destructive">
                  {erros.cpf}
                </p>
              )}
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={idEmail}>E-mail (opcional)</Label>
              <Input id={idEmail} type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
              {erros.email && (
                <p role="alert" className="text-xs text-destructive">
                  {erros.email}
                </p>
              )}
            </div>
          </div>
          <Button type="submit" variant="outline" className="self-start">
            {nota?.situacao === "rejeitada" || emissao.error ? "Tentar emitir de novo" : "Emitir NFC-e"} <Tecla id="emitirNfce" />
          </Button>
        </form>
      )}
    </section>
  );
}
