import { z } from "zod";

import type { ConfiguracaoNfce, DadosDaConfiguracaoNfce } from "@/lib/comandos";

const inteiro = (rotulo: string, maximo: number) =>
  z
    .string()
    .trim()
    .regex(/^\d+$/, `${rotulo}: use apenas números.`)
    .refine((texto) => Number(texto) >= 1 && Number(texto) <= maximo, `${rotulo}: informe de 1 a ${maximo.toLocaleString("pt-BR")}.`);

// Desligada, só o interruptor importa; ligada, tudo é obrigatório (o CSC só se ainda não estiver guardado).
export function esquemaDaNfce(cscJaGuardado: boolean) {
  return z
    .object({
      ativo: z.boolean(),
      serie: z.string(),
      proximo_numero: z.string(),
      csc_id: z.string().trim().max(10, "O ID do CSC pode ter no máximo 10 caracteres."),
      csc: z.string().trim(),
    })
    .superRefine((dados, contexto) => {
      if (!dados.ativo) return;
      const verificar = (campo: "serie" | "proximo_numero", rotulo: string, maximo: number, vazio: string) => {
        if (dados[campo].trim() === "") {
          contexto.addIssue({ code: "custom", path: [campo], message: vazio });
          return;
        }
        const resultado = inteiro(rotulo, maximo).safeParse(dados[campo]);
        if (!resultado.success) contexto.addIssue({ code: "custom", path: [campo], message: resultado.error.issues[0].message });
      };
      verificar("serie", "Série", 999, "Informe a série da NFC-e.");
      verificar("proximo_numero", "Próximo número", 999_999_999, "Informe o próximo número da NFC-e.");
      if (dados.csc_id === "") contexto.addIssue({ code: "custom", path: ["csc_id"], message: "Informe o ID do CSC da NFC-e." });
      if (dados.csc === "" && !cscJaGuardado) {
        contexto.addIssue({ code: "custom", path: ["csc"], message: "Informe o CSC da NFC-e (pegue no portal da SEFAZ do seu estado)." });
      }
    });
}

export type FormularioDaNfce = z.infer<ReturnType<typeof esquemaDaNfce>>;

export const paraFormulario = (configuracao: ConfiguracaoNfce): FormularioDaNfce => ({
  ativo: configuracao.ativo,
  serie: configuracao.serie?.toString() ?? "",
  proximo_numero: configuracao.proximo_numero?.toString() ?? "",
  csc_id: configuracao.csc_id ?? "",
  csc: "",
});

export const paraDados = (formulario: FormularioDaNfce): DadosDaConfiguracaoNfce => ({
  ativo: formulario.ativo,
  serie: formulario.serie.trim() === "" ? null : Number(formulario.serie),
  proximo_numero: formulario.proximo_numero.trim() === "" ? null : Number(formulario.proximo_numero),
  csc_id: formulario.csc_id.trim() === "" ? null : formulario.csc_id.trim(),
  csc: formulario.csc.trim() === "" ? null : formulario.csc.trim(),
});

export const ROTULO_DO_AMBIENTE = { homologacao: "Homologação (teste)", producao: "Produção" } as const;
