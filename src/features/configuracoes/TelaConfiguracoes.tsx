import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { ArrowLeft, Loader2, Plus, RefreshCw, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useId, useState } from "react";
import { type Control, Controller, type FieldErrors, type FieldPath, useFieldArray, useForm } from "react-hook-form";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { consultaDaAbertura } from "@/features/caixa/consultas";
import { VersaoDoPdv } from "@/features/atualizacao/VersaoDoPdv";
import { ConfiguracaoDaImpressoraTermica } from "@/features/impressora/ConfiguracaoDaImpressora";
import { ConfiguracaoDaNfce } from "@/features/nfce/ConfiguracaoDaNfce";
import { mensagemDeErro, type OpcoesPdv, salvarConfiguracaoPdv } from "@/lib/comandos";

import { consultaDaConfiguracao, consultaDasOpcoes } from "./consultas";
import { CENTRO_DO_PDV, esquemaConfiguracao, type FormularioConfiguracao, paraConfiguracao, paraFormulario } from "./esquema";

type Escolhas = { valor: string; rotulo: string }[];

/** A lista do servidor pode não trazer o valor salvo (sem internet ou conta desativada): mantém o número para não perder a escolha. */
function comAtual(escolhas: Escolhas, atual: string, rotulo: string): Escolhas {
  if (!atual || atual === CENTRO_DO_PDV || escolhas.some((escolha) => escolha.valor === atual)) return escolhas;
  return [...escolhas, { valor: atual, rotulo: `${rotulo} ${atual} (carregue a lista para trocar)` }];
}

function listarMensagens(erros: unknown): string[] {
  if (!erros || typeof erros !== "object") return [];
  if ("message" in erros && typeof erros.message === "string") return [erros.message];
  return Object.values(erros).flatMap(listarMensagens);
}

type CampoControlado = { control: Control<FormularioConfiguracao>; name: FieldPath<FormularioConfiguracao> };

function Interruptor({ control, name, rotulo, ajuda }: CampoControlado & { rotulo: string; ajuda?: string }) {
  const id = useId();
  return (
    <Controller
      control={control}
      name={name}
      render={({ field }) => (
        <div className="flex items-center justify-between gap-4 py-3">
          <div>
            <Label htmlFor={id}>{rotulo}</Label>
            {ajuda && <p className="text-xs text-muted-foreground">{ajuda}</p>}
          </div>
          <Switch id={id} checked={Boolean(field.value)} onCheckedChange={field.onChange} disabled={field.disabled} />
        </div>
      )}
    />
  );
}

function Texto({
  control,
  name,
  rotulo,
  ajuda,
  inputMode,
  placeholder,
  disabled,
}: CampoControlado & { rotulo: string; ajuda?: string; inputMode?: "numeric" | "decimal"; placeholder?: string; disabled?: boolean }) {
  const id = useId();
  return (
    <Controller
      control={control}
      name={name}
      render={({ field }) => (
        <div className="flex flex-col gap-1.5 py-2">
          <Label htmlFor={id}>{rotulo}</Label>
          <Input
            id={id}
            value={String(field.value ?? "")}
            onChange={field.onChange}
            onBlur={field.onBlur}
            inputMode={inputMode}
            placeholder={placeholder}
            disabled={disabled}
            autoComplete="off"
          />
          {ajuda && <p className="text-xs text-muted-foreground">{ajuda}</p>}
        </div>
      )}
    />
  );
}

function Escolha({
  control,
  name,
  rotulo,
  escolhas,
  ajuda,
}: CampoControlado & { rotulo: string; escolhas: Escolhas; ajuda?: string }) {
  const id = useId();
  return (
    <Controller
      control={control}
      name={name}
      render={({ field }) => (
        <div className="flex flex-col gap-1.5 py-2">
          <Label htmlFor={id}>{rotulo}</Label>
          <Select value={String(field.value ?? "")} onValueChange={field.onChange}>
            <SelectTrigger id={id} className="w-full">
              <SelectValue placeholder="Selecione" />
            </SelectTrigger>
            <SelectContent>
              {escolhas.map((escolha) => (
                <SelectItem key={escolha.valor} value={escolha.valor}>
                  {escolha.rotulo}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {ajuda && <p className="text-xs text-muted-foreground">{ajuda}</p>}
        </div>
      )}
    />
  );
}

function Secao({ titulo, descricao, children }: { titulo: string; descricao?: string; children: ReactNode }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle className="text-lg">{titulo}</CardTitle>
        {descricao && <CardDescription>{descricao}</CardDescription>}
      </CardHeader>
      <CardContent className="flex flex-col divide-y">{children}</CardContent>
    </Card>
  );
}

const MODOS_BUSCA = [
  { valor: "autocomplete", rotulo: "Sugestões enquanto digita" },
  { valor: "memoria", rotulo: "Pela memória de produtos" },
  { valor: "pesquisa", rotulo: "Pesquisa detalhada" },
];
const COMPROVANTES = [
  { valor: "DESATIVADO", rotulo: "Não imprimir" },
  { valor: "CLIQUE", rotulo: "Perguntar se quer imprimir" },
  { valor: "AUTOMATICA", rotulo: "Imprimir automaticamente" },
];
const NOTAS = [
  { valor: "DESATIVADO", rotulo: "Desativada" },
  { valor: "CLIQUE", rotulo: "Permitir (perguntar nas vendas a prazo)" },
];
/** O interruptor é a própria política do PDV: desligado é `nfc_nao`; ligado começa perguntando. */
function NfceAtivada({ control }: { control: Control<FormularioConfiguracao> }) {
  const id = useId();
  return (
    <Controller
      control={control}
      name="nfce"
      render={({ field }) => (
        <div className="flex items-center justify-between gap-4 py-3">
          <Label htmlFor={id}>NFC-e ativada</Label>
          <Switch
            id={id}
            checked={field.value !== undefined && field.value !== "nfc_nao"}
            onCheckedChange={(ligada) => field.onChange(ligada ? "nfc_perguntar" : "nfc_nao")}
          />
        </div>
      )}
    />
  );
}

const POLITICAS_NFCE = [
  { valor: "nfc_perguntar", rotulo: "Perguntar se quer emitir" },
  { valor: "nfc_automatica", rotulo: "Emitir automaticamente" },
];

export function TelaConfiguracoes() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [salvoEm, setSalvoEm] = useState<string | null>(null);

  const configuracao = useQuery(consultaDaConfiguracao);
  const opcoes = useQuery(consultaDasOpcoes);
  const lista: OpcoesPdv = opcoes.data ?? { centros: [], planos_entrada: [] };

  const formulario = useForm<FormularioConfiguracao>({ resolver: zodResolver(esquemaConfiguracao) });
  const { control, watch, handleSubmit, reset, formState } = formulario;
  const turnos = useFieldArray({ control, name: "operacao.turnos" });
  const turnosHabilitados = watch("operacao.turnos_habilitados");
  const politicaNfce = watch("nfce");
  const nfceAtivada = politicaNfce !== undefined && politicaNfce !== "nfc_nao";

  useEffect(() => {
    if (configuracao.data) reset(paraFormulario(configuracao.data));
  }, [configuracao.data, reset]);

  const salvar = useMutation({
    mutationFn: (dados: FormularioConfiguracao) => salvarConfiguracaoPdv(paraConfiguracao(dados)),
    onMutate: () => setSalvoEm(null),
    onSuccess: async () => {
      toast.success("Configurações salvas com sucesso.", { id: "configuracoes-salvas", duration: 2000 });
      setSalvoEm(new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }));
      await queryClient.invalidateQueries(consultaDaConfiguracao);
      // As telas de venda leem daqui se a NFC-e está ativada.
      await queryClient.invalidateQueries(consultaDaAbertura);
    },
  });

  if (configuracao.error) {
    return (
      <main className="flex min-h-screen items-center justify-center p-6">
        <p role="alert" className="text-destructive">
          {mensagemDeErro(configuracao.error)}
        </p>
      </main>
    );
  }
  if (!configuracao.data) {
    return (
      <main className="flex min-h-screen items-center justify-center">
        <Loader2 className="animate-spin" aria-label="Carregando configurações" />
      </main>
    );
  }

  const centros = comAtual(
    lista.centros.map((centro) => ({ valor: String(centro.id), rotulo: centro.nome })),
    formulario.getValues("centro_custo_id"),
    "Centro",
  );
  const planos = comAtual(
    lista.planos_entrada.map((plano) => ({ valor: String(plano.id), rotulo: plano.rotulo })),
    formulario.getValues("plano_contas_id"),
    "Plano",
  );
  const centrosDoCaixa: Escolhas = [{ valor: CENTRO_DO_PDV, rotulo: "Usar o centro do PDV" }, ...centros];
  const erros = listarMensagens(formState.errors as FieldErrors);

  return (
    <form onSubmit={handleSubmit((dados) => salvar.mutate(dados))} className="flex min-h-screen flex-col bg-muted" noValidate>
      <header className="sticky top-0 z-10 flex items-center gap-3 border-b bg-background px-4 py-3">
        <Button type="button" variant="ghost" onClick={() => navigate({ to: "/" })}>
          <ArrowLeft aria-hidden />
          Voltar ao PDV
        </Button>
        <div>
          <p className="font-semibold">Configurações do PDV</p>
          <p className="text-xs text-muted-foreground">Valem só para este computador.</p>
        </div>
      </header>

      <div className="mx-auto flex w-full max-w-3xl flex-1 flex-col gap-4 p-4">
        {opcoes.error && (
          <div role="status" className="flex items-center justify-between gap-3 rounded-md border p-3 text-sm">
            <span>Sem conexão: centros e planos não foram atualizados. Os valores salvos continuam válidos.</span>
            <Button type="button" variant="outline" size="sm" onClick={() => opcoes.refetch()} disabled={opcoes.isFetching}>
              <RefreshCw className={opcoes.isFetching ? "animate-spin" : undefined} aria-hidden />
              Tentar de novo
            </Button>
          </div>
        )}
        {erros.length > 0 && (
          <div role="alert" className="rounded-md border border-destructive p-3 text-sm text-destructive">
            <p className="mb-1 font-medium">Confira antes de salvar:</p>
            <ul className="list-disc pl-5">
              {erros.map((erro) => (
                <li key={erro}>{erro}</li>
              ))}
            </ul>
          </div>
        )}
        {salvar.error && (
          <p role="alert" className="text-sm text-destructive">
            {mensagemDeErro(salvar.error)}
          </p>
        )}

        <Secao titulo="Caixa deste computador" descricao="O código vem do cadastro do caixa e não muda aqui.">
          <div className="py-2">
            <p className="text-sm text-muted-foreground">Código do caixa</p>
            <p className="font-mono">{configuracao.data.caixa.codigo}</p>
          </div>
          <Texto control={control} name="caixa.nome" rotulo="Nome do caixa" />
          <Escolha control={control} name="caixa.centro_custo_id" rotulo="Centro de custo deste caixa" escolhas={centrosDoCaixa} />
        </Secao>

        <Secao titulo="Vendas e cadastro">
          <Escolha control={control} name="centro_custo_id" rotulo="Centro de custo do PDV" escolhas={centros} />
          <Escolha control={control} name="plano_contas_id" rotulo="Plano de contas das vendas" escolhas={planos} />
          <Escolha control={control} name="operacao.modo_busca" rotulo="Busca de produtos" escolhas={MODOS_BUSCA} />
          <Interruptor control={control} name="operacao.validar_estoque" rotulo="Validar estoque na venda" />
          <Interruptor control={control} name="operacao.exigir_cliente" rotulo="Exigir cliente em toda venda" />
          <Interruptor
            control={control}
            name="operacao.exigir_cliente_saldo_aberto"
            rotulo="Exigir cliente só com saldo em aberto"
          />
          <Interruptor control={control} name="operacao.permitir_venda_prazo" rotulo="Permitir venda a prazo" />
        </Secao>

        <Secao titulo="Caixa e turnos">
          <Interruptor control={control} name="operacao.controlar_caixa" rotulo="Controlar abertura e fechamento de caixa" />
          <Interruptor
            control={control}
            name="operacao.turnos_habilitados"
            rotulo="Usar turnos"
            ajuda="Exige o controle de caixa ligado."
          />
          <div className="flex flex-col gap-2 py-3">
            {turnos.fields.map((campo, indice) => (
              <div key={campo.id} className="grid grid-cols-[1fr_6.5rem_6.5rem_auto] items-end gap-2">
                <Texto control={control} name={`operacao.turnos.${indice}.nome`} rotulo="Turno" disabled={!turnosHabilitados} />
                <Texto
                  control={control}
                  name={`operacao.turnos.${indice}.inicio`}
                  rotulo="Início"
                  placeholder="08:00"
                  disabled={!turnosHabilitados}
                />
                <Texto control={control} name={`operacao.turnos.${indice}.fim`} rotulo="Fim" placeholder="12:00" disabled={!turnosHabilitados} />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  aria-label="Remover turno"
                  onClick={() => turnos.remove(indice)}
                  disabled={!turnosHabilitados}
                >
                  <Trash2 aria-hidden />
                </Button>
              </div>
            ))}
            <Button
              type="button"
              variant="outline"
              className="self-start"
              onClick={() => turnos.append({ nome: "", inicio: "08:00", fim: "12:00" })}
              disabled={!turnosHabilitados}
            >
              <Plus aria-hidden />
              Adicionar turno
            </Button>
          </div>
          <Interruptor control={control} name="operacao.permitir_sangria" rotulo="Permitir sangria" />
          <Interruptor control={control} name="operacao.permitir_suprimento" rotulo="Permitir suprimento" />
          <Interruptor control={control} name="operacao.exigir_motivo_movimentacao" rotulo="Exigir motivo nas movimentações" />
          <Interruptor
            control={control}
            name="operacao.exigir_justificativa_diferenca"
            rotulo="Exigir justificativa para diferença no fechamento"
          />
          <Interruptor
            control={control}
            name="operacao.conferencia_cega"
            rotulo="Conferência cega"
            ajuda="O operador não vê o saldo esperado ao fechar."
          />
          <Texto
            control={control}
            name="operacao.alerta_saldo_maximo"
            rotulo="Alerta de saldo máximo em dinheiro (R$)"
            inputMode="decimal"
            placeholder="Vazio desliga o alerta"
          />
        </Secao>

        <Secao titulo="Preços e descontos">
          <Interruptor control={control} name="operacao.permitir_alterar_preco" rotulo="Permitir alterar o preço no cupom" />
          <Interruptor control={control} name="operacao.permitir_desconto" rotulo="Permitir desconto" />
          <Texto
            control={control}
            name="operacao.desconto_maximo_percentual"
            rotulo="Limite de desconto (%)"
            inputMode="decimal"
            ajuda="Vale o menor entre este limite e o do operador."
          />
          <Interruptor control={control} name="operacao.permitir_troco" rotulo="Calcular troco" />
          <Interruptor control={control} name="operacao.permitir_cupons_espera" rotulo="Permitir suspender atendimentos" />
          <Interruptor control={control} name="operacao.operador_pode_cancelar" rotulo="Operador pode cancelar as próprias vendas" />
        </Secao>

        <Secao titulo="Impressão">
          <Escolha control={control} name="comprovante" rotulo="Comprovante da venda" escolhas={COMPROVANTES} />
          <Escolha control={control} name="nota_promissoria" rotulo="Nota promissória" escolhas={NOTAS} />
          <ConfiguracaoDaImpressoraTermica />
        </Secao>

        <Secao titulo="Atualização do PDV" descricao="O PDV procura versão nova sozinho e confere a assinatura antes de instalar.">
          <VersaoDoPdv />
        </Secao>

        <Secao titulo="NFC-e" descricao="Desativada, o PDV não mostra nada de nota fiscal nas vendas.">
          <NfceAtivada control={control} />
          {nfceAtivada && (
            <>
              <Escolha control={control} name="nfce" rotulo="NFC-e depois da venda" escolhas={POLITICAS_NFCE} />
              <Texto
                control={control}
                name="caixa.serie_nfce"
                rotulo="Série da NFC-e"
                inputMode="numeric"
                placeholder="Ex.: 2"
                ajuda="Guardada neste caixa para a contingência sem internet. A emissão normal usa a série e o número da empresa (abaixo)."
              />
              <Texto control={control} name="caixa.numero_nfce" rotulo="Próximo número da NFC-e" inputMode="numeric" placeholder="Ex.: 15" />
            </>
          )}
        </Secao>

        {nfceAtivada && (
          <Secao titulo="NFC-e da empresa" descricao="Guardada no servidor e usada por todos os caixas. Só aparece com conexão.">
            <ConfiguracaoDaNfce />
          </Secao>
        )}
      </div>

      <footer className="sticky bottom-0 flex items-center justify-between gap-4 border-t bg-background px-4 py-3">
        <p className="text-sm text-muted-foreground" role="status">
          {salvoEm ? `Salvo às ${salvoEm}` : ""}
        </p>
        <Button type="submit" size="lg" disabled={salvar.isPending}>
          {salvar.isPending && <Loader2 className="animate-spin" aria-hidden />}
          {salvar.isPending ? "Salvando…" : "Salvar configurações"}
        </Button>
      </footer>
    </form>
  );
}
