// Leitura de teclas, sem React: transforma um evento do teclado numa combinação como "Alt+V" ou "F12".

/** Combinação no formato "Ctrl+Alt+Shift+Tecla". Letras e dígitos vêm da posição física (`code`), não do caractere. */
export type Combinacao = string;

export type EventoDeTecla = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">;

const NOMEADAS = new Map([
  ["Enter", "Enter"],
  ["Escape", "Escape"],
  ["Delete", "Delete"],
  ["Backspace", "Backspace"],
  ["ArrowUp", "ArrowUp"],
  ["ArrowDown", "ArrowDown"],
  ["ArrowLeft", "ArrowLeft"],
  ["ArrowRight", "ArrowRight"],
  ["Tab", "Tab"],
  ["PageUp", "PageUp"],
  ["PageDown", "PageDown"],
  ["Home", "Home"],
  ["End", "End"],
  [" ", "Space"],
]);

/** Símbolos que mudam de lugar conforme o teclado (o "+" do ABNT2 é Shift+=): valem pelo caractere, sem olhar o Shift. */
const SIMBOLOS = new Set(["+", "-", "*"]);

function teclaPrincipal(evento: EventoDeTecla): string | null {
  if (/^F([1-9]|1[0-2])$/.test(evento.key)) return evento.key;
  if (SIMBOLOS.has(evento.key)) return evento.key;
  if (evento.code === "NumpadEnter") return "Enter";
  // Com Alt, o macOS troca a letra por outro caractere; a posição da tecla não muda.
  const letra = /^Key([A-Z])$/.exec(evento.code);
  if (letra) return letra[1];
  const digito = /^(?:Digit|Numpad)([0-9])$/.exec(evento.code);
  if (digito) return digito[1];
  return NOMEADAS.get(evento.key) ?? null;
}

/** `null` para teclas que não entram em atalho (só um modificador, tecla morta, etc.). */
export function combinacaoDoEvento(evento: EventoDeTecla): Combinacao | null {
  const principal = teclaPrincipal(evento);
  if (!principal) return null;
  const partes: string[] = [];
  if (evento.ctrlKey || evento.metaKey) partes.push("Ctrl");
  if (evento.altKey) partes.push("Alt");
  if (evento.shiftKey && !SIMBOLOS.has(principal)) partes.push("Shift");
  partes.push(principal);
  return partes.join("+");
}

const partesDe = (combinacao: Combinacao) => combinacao.split(/\+(?=.)/);

/** Teclas soltas (sem Ctrl/Alt e sem ser F1–F12 ou Esc) disputam com a digitação: só valem fora de campos de texto. */
export function soForaDeCampo(combinacao: Combinacao): boolean {
  const partes = partesDe(combinacao);
  const principal = partes[partes.length - 1];
  if (partes.length > 1) return false;
  return !/^F\d+$/.test(principal) && principal !== "Escape";
}

const TIPOS_SEM_TEXTO = new Set(["button", "checkbox", "radio", "submit", "reset", "range", "color", "file", "image"]);

/** O foco está num lugar onde o operador digita texto. */
export function estaDigitando(alvo: EventTarget | null): boolean {
  if (!(alvo instanceof HTMLElement)) return false;
  if (alvo.isContentEditable) return true;
  if (alvo instanceof HTMLTextAreaElement) return !alvo.readOnly;
  if (alvo instanceof HTMLInputElement) return !alvo.readOnly && !TIPOS_SEM_TEXTO.has(alvo.type);
  return false;
}

/** Diálogo, confirmação ou lista de seleção abertos: quem manda no teclado é ele. */
const JANELA_ABERTA =
  '[role="dialog"][data-state="open"], [role="alertdialog"][data-state="open"], [data-slot="select-content"][data-state="open"]';
export const temJanelaAberta = () => document.querySelector(JANELA_ABERTA) !== null;

const NOMES_NA_TELA = new Map([
  ["ArrowUp", "↑"],
  ["ArrowDown", "↓"],
  ["ArrowLeft", "←"],
  ["ArrowRight", "→"],
  ["Escape", "Esc"],
  ["Delete", "Del"],
  ["Backspace", "⌫"],
  ["Space", "Espaço"],
]);

/** As partes de uma combinação como aparecem nas teclas desenhadas: "Ctrl+Enter" vira ["Ctrl", "Enter"]. */
export const partesNaTela = (combinacao: Combinacao): string[] =>
  partesDe(combinacao).map((parte) => NOMES_NA_TELA.get(parte) ?? parte);
