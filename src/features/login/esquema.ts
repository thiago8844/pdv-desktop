import { z } from "zod";

export const esquemaDoLogin = z.object({
  email: z.string().min(1, "Selecione o usuário."),
  // A senha vai como foi digitada: espaços podem fazer parte dela.
  senha: z.string().min(1, "Informe a senha."),
});
