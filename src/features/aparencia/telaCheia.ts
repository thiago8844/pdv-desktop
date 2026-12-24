import { getCurrentWindow } from "@tauri-apps/api/window";

const CHAVE = "pdv-tela-cheia";

/** Só existe dentro do aplicativo; no navegador (testes, `vite` puro) não há janela para ampliar. */
const dentroDoTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function estaEmTelaCheia(): Promise<boolean> {
  return dentroDoTauri() ? getCurrentWindow().isFullscreen() : false;
}

/** Liga ou desliga a tela cheia (Windows e Linux) e lembra a escolha para a próxima abertura. */
export async function definirTelaCheia(ligada: boolean): Promise<void> {
  if (!dentroDoTauri()) return;
  await getCurrentWindow().setFullscreen(ligada);
  try {
    localStorage.setItem(CHAVE, ligada ? "1" : "0");
  } catch {
    // Não guardar não impede de usar.
  }
}

/** Reaplica a escolha da última vez. Roda uma vez por abertura do aplicativo. */
let reaplicada = false;
export async function reaplicarTelaCheia(): Promise<void> {
  if (reaplicada || !dentroDoTauri()) return;
  reaplicada = true;
  try {
    if (localStorage.getItem(CHAVE) === "1") await getCurrentWindow().setFullscreen(true);
  } catch {
    // Sem permissão ou sem armazenamento: segue em janela.
  }
}
