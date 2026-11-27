import { z } from "zod";

import type { ConfiguracaoPdv } from "@/lib/comandos";

/** Valor do select quando o caixa usa o centro de custo do PDV. Radix não aceita valor vazio. */
export const CENTRO_DO_PDV = "padrao";

const horario = z.string().regex(/^([01]\d|2[0-3]):[0-5]\d$/, "Use o formato HH:MM.");

const numeroOpcional = (minimo: number, maximo: number, mensagem: string) =>
  z
    .string()
    .refine((texto) => texto.trim() === "" || (/^\d+$/.test(texto) && Number(texto) >= minimo && Number(texto) <= maximo), mensagem);

const percentual = z
  .string()
  .refine((texto) => texto.trim() !== "" && Number(texto) >= 0 && Number(texto) <= 100, "Informe um limite entre 0 e 100%.");

const formulario = z
  .object({
    caixa: z.object({
      codigo: z.string(),
      nome: z.string().trim().min(1, "Informe o nome do caixa.").max(100, "Use até 100 caracteres."),
      centro_custo_id: z.string(),
      serie_nfce: numeroOpcional(1, 999, "A série da NFC-e deve estar entre 1 e 999."),
      numero_nfce: numeroOpcional(1, 999999999, "O número da NFC-e deve estar entre 1 e 999999999."),
    }),
    centro_custo_id: z.string().min(1, "Escolha o centro de custo do PDV."),
    plano_contas_id: z.string().min(1, "Escolha o plano de contas das vendas."),
    comprovante: z.enum(["DESATIVADO", "CLIQUE", "AUTOMATICA"]),
    nota_promissoria: z.enum(["DESATIVADO", "CLIQUE"]),
    nfce: z.enum(["nfc_nao", "nfc_perguntar", "nfc_automatica"]),
    operacao: z.object({
      modo_busca: z.enum(["autocomplete", "memoria", "pesquisa"]),
      validar_estoque: z.boolean(),
      controlar_caixa: z.boolean(),
      turnos_habilitados: z.boolean(),
      turnos: z.array(
        z.object({
          nome: z.string().trim().min(1, "Informe o nome do turno.").max(100, "Use até 100 caracteres."),
          inicio: horario,
          fim: horario,
        }),
      ),
      permitir_sangria: z.boolean(),
      permitir_suprimento: z.boolean(),
      exigir_motivo_movimentacao: z.boolean(),
      conferencia_cega: z.boolean(),
      exigir_justificativa_diferenca: z.boolean(),
      alerta_saldo_maximo: z.string(),
      exigir_cliente: z.boolean(),
      exigir_cliente_saldo_aberto: z.boolean(),
      permitir_venda_prazo: z.boolean(),
      permitir_alterar_preco: z.boolean(),
      permitir_desconto: z.boolean(),
      desconto_maximo_percentual: percentual,
      permitir_troco: z.boolean(),
      permitir_cupons_espera: z.boolean(),
      operador_pode_cancelar: z.boolean(),
    }),
  })
  .superRefine((dados, contexto) => {
    const { operacao } = dados;

    if (operacao.alerta_saldo_maximo.trim() !== "" && !(Number(operacao.alerta_saldo_maximo) > 0)) {
      contexto.addIssue({ code: "custom", path: ["operacao", "alerta_saldo_maximo"], message: "O alerta deve ser maior que zero." });
    }
    if (operacao.turnos_habilitados && !operacao.controlar_caixa) {
      contexto.addIssue({ code: "custom", path: ["operacao", "turnos_habilitados"], message: "Ative o controle de caixa para usar turnos." });
    }
    if (operacao.turnos_habilitados && operacao.turnos.length === 0) {
      contexto.addIssue({ code: "custom", path: ["operacao", "turnos"], message: "Cadastre ao menos um turno." });
    }
    operacao.turnos.forEach((turno, indice) => {
      if (turno.inicio === turno.fim) {
        contexto.addIssue({
          code: "custom",
          path: ["operacao", "turnos", indice, "fim"],
          message: "Informe um horário final diferente do inicial.",
        });
      }
      if (operacao.turnos.findIndex((outro) => outro.nome.trim() === turno.nome.trim()) !== indice) {
        contexto.addIssue({
          code: "custom",
          path: ["operacao", "turnos", indice, "nome"],
          message: "Já existe um turno com esse nome.",
        });
      }
    });
  });

export const esquemaConfiguracao = formulario;
export type FormularioConfiguracao = z.infer<typeof formulario>;

const opcional = (texto: string) => (texto.trim() === "" ? null : Number(texto));

/** Valores do formulário, no formato dos campos (textos). */
export function paraFormulario(configuracao: ConfiguracaoPdv): FormularioConfiguracao {
  const { caixa, operacao } = configuracao;

  return {
    caixa: {
      codigo: caixa.codigo,
      nome: caixa.nome,
      centro_custo_id: caixa.centro_custo_id === null ? CENTRO_DO_PDV : String(caixa.centro_custo_id),
      serie_nfce: caixa.serie_nfce === null ? "" : String(caixa.serie_nfce),
      numero_nfce: caixa.numero_nfce === null ? "" : String(caixa.numero_nfce),
    },
    centro_custo_id: configuracao.centro_custo_id === null ? "" : String(configuracao.centro_custo_id),
    plano_contas_id: configuracao.plano_contas_id === null ? "" : String(configuracao.plano_contas_id),
    comprovante: configuracao.comprovante,
    nota_promissoria: configuracao.nota_promissoria,
    nfce: configuracao.nfce,
    operacao: {
      ...operacao,
      alerta_saldo_maximo: operacao.alerta_saldo_maximo ?? "",
      desconto_maximo_percentual: operacao.desconto_maximo_percentual,
    },
  };
}

/** Converte o formulário validado para o que o núcleo recebe. */
export function paraConfiguracao(dados: FormularioConfiguracao): ConfiguracaoPdv {
  const { caixa, operacao } = dados;
  const centroDoCaixa = caixa.centro_custo_id === CENTRO_DO_PDV ? null : Number(caixa.centro_custo_id);

  return {
    centro_custo_id: Number(dados.centro_custo_id),
    plano_contas_id: Number(dados.plano_contas_id),
    comprovante: dados.comprovante,
    nota_promissoria: dados.nota_promissoria,
    nfce: dados.nfce,
    caixa: {
      codigo: caixa.codigo,
      nome: caixa.nome.trim(),
      centro_custo_id: centroDoCaixa,
      serie_nfce: opcional(caixa.serie_nfce),
      numero_nfce: opcional(caixa.numero_nfce),
    },
    operacao: {
      ...operacao,
      alerta_saldo_maximo: operacao.alerta_saldo_maximo.trim() === "" ? null : operacao.alerta_saldo_maximo.trim(),
      desconto_maximo_percentual: operacao.desconto_maximo_percentual.trim(),
      turnos: operacao.turnos.map((turno) => ({ nome: turno.nome.trim(), inicio: turno.inicio, fim: turno.fim })),
    },
  };
}
