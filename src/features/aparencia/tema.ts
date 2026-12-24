export type Tema = "claro" | "escuro";

const CHAVE = "pdv-tema";

/** O que o operador escolheu; sem escolha, acompanha o tema do sistema. */
export function temaSalvo(): Tema {
  try {
    const guardado = localStorage.getItem(CHAVE);
    if (guardado === "claro" || guardado === "escuro") return guardado;
  } catch {
    // Sem armazenamento: vale o do sistema.
  }
  return typeof matchMedia === "function" && matchMedia("(prefers-color-scheme: dark)").matches ? "escuro" : "claro";
}

/** Branco e verde (claro) ou preto e verde (escuro): troca a classe `dark`, que muda toda a paleta. */
export function aplicarTema(tema: Tema, guardar = true) {
  document.documentElement.classList.toggle("dark", tema === "escuro");
  if (!guardar) return;
  try {
    localStorage.setItem(CHAVE, tema);
  } catch {
    // Não guardar não impede de usar.
  }
}
