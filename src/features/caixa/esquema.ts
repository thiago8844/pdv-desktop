import { z } from "zod";

// Até duas casas decimais, com vírgula ou ponto. Negativo não entra.
export const esquemaDaAbertura = z.object({
  valor: z
    .string()
    .trim()
    .regex(/^\d{1,6}([.,]\d{1,2})?$/, "Informe o dinheiro em reais, por exemplo 50 ou 50,00."),
  turno: z.string(),
});

export type FormularioDaAbertura = z.infer<typeof esquemaDaAbertura>;
