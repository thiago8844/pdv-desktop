import { z } from "zod";

// Só o que dá para recusar sem falar com o núcleo; a validação completa é feita no Rust.
export const esquemaDaAtivacao = z.object({
  chave: z
    .string()
    .transform((texto) => texto.replace(/\s/g, ""))
    .pipe(
      z
        .string()
        .min(1, "Cole a chave de liberação.")
        .startsWith("CFPDV1.", "Isso não parece uma chave de liberação do PDV."),
    ),
});
