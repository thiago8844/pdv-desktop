// CPF/CNPJ do consumidor na nota: máscara enquanto digita e conferência dos dígitos verificadores
// (a mesma regra do núcleo; o servidor confere de novo).

const PESOS_CPF = [10, 9, 8, 7, 6, 5, 4, 3, 2];
const PESOS_CNPJ = [5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];

const digito = (numeros: number[], pesos: number[]) => {
  const resto = numeros.reduce((soma, numero, indice) => soma + numero * pesos[indice], 0) % 11;
  return resto < 2 ? 0 : 11 - resto;
};

export const soDigitos = (texto: string) => texto.replace(/\D/g, "");

export function documentoConfere(texto: string): boolean {
  const digitos = soDigitos(texto);
  if (digitos.length !== 11 && digitos.length !== 14) return false;
  const numeros = [...digitos].map(Number);
  if (numeros.every((numero) => numero === numeros[0])) return false;
  const corpo = numeros.length === 11 ? 9 : 12;
  const primeiro = digito(numeros.slice(0, corpo), numeros.length === 11 ? PESOS_CPF : PESOS_CNPJ);
  const segundo = digito(numeros.slice(0, corpo + 1), numeros.length === 11 ? [11, ...PESOS_CPF] : [6, ...PESOS_CNPJ]);
  return numeros[corpo] === primeiro && numeros[corpo + 1] === segundo;
}

/** `000.000.000-00` até 11 dígitos; acima disso, `00.000.000/0000-00`. */
export function mascararDocumento(texto: string): string {
  const d = soDigitos(texto).slice(0, 14);
  if (d.length <= 11) {
    return d
      .replace(/^(\d{3})(\d)/, "$1.$2")
      .replace(/^(\d{3})\.(\d{3})(\d)/, "$1.$2.$3")
      .replace(/^(\d{3})\.(\d{3})\.(\d{3})(\d)/, "$1.$2.$3-$4");
  }
  return d
    .replace(/^(\d{2})(\d)/, "$1.$2")
    .replace(/^(\d{2})\.(\d{3})(\d)/, "$1.$2.$3")
    .replace(/^(\d{2})\.(\d{3})\.(\d{3})(\d)/, "$1.$2.$3/$4")
    .replace(/^(\d{2})\.(\d{3})\.(\d{3})\/(\d{4})(\d)/, "$1.$2.$3/$4-$5");
}

/** Mensagem de erro do documento digitado, ou `null` se estiver vazio (a nota sai sem CPF) ou correto. */
export function erroDoDocumento(texto: string): string | null {
  const digitos = soDigitos(texto);
  if (digitos === "") return null;
  if (digitos.length !== 11 && digitos.length !== 14) return "O documento precisa ser um CPF (11 dígitos) ou CNPJ (14).";
  return documentoConfere(digitos) ? null : "O CPF ou CNPJ informado não é válido. Confira os números.";
}

export function erroDoEmail(texto: string): string | null {
  const email = texto.trim();
  if (email === "") return null;
  const valido = email.length <= 60 && /^[^\s@]+@[^\s@]+\.[^\s@.]+$/.test(email);
  return valido ? null : "O e-mail informado não parece válido (máximo de 60 caracteres).";
}
