// Única porta de entrada para o núcleo Rust: as telas não chamam `invoke` direto.
import { invoke } from "@tauri-apps/api/core";

export type Erro = { codigo: string; mensagem: string };

export type DadosDoTerminal = {
  configurado: boolean;
  empresa: {
    razao_social: string;
    nome_fantasia: string | null;
    cnpj: string | null;
    cidade: string | null;
    uf: string | null;
  } | null;
};

export type EstadoDoTerminal = {
  url: string;
  terminal: { id: number; codigo: string; nome: string; removido: boolean };
  revogado: boolean;
  dados: DadosDoTerminal | null;
};

export type Operador = { id: number; nome: string; email: string };

export type OperadorLogado = {
  operador: { id: number; nome: string };
  permissoes: { administrador: boolean; aplicar_desconto: boolean; cancelar_venda: boolean };
  desconto_maximo_percentual: string;
};

export const estadoDoTerminal = () => invoke<EstadoDoTerminal | null>("estado_do_terminal");
export const ativarTerminal = (chave: string) => invoke<void>("ativar_terminal", { chave });
export const atualizarTerminal = () => invoke<void>("atualizar_terminal");

export const desvincularTerminal = () => invoke<void>("desvincular_terminal");
export const listarOperadores = () => invoke<Operador[]>("listar_operadores");
export const entrar = (email: string, senha: string) => invoke<OperadorLogado>("entrar", { email, senha });
export const operadorLogado = () => invoke<OperadorLogado | null>("operador_logado");
export const sair = () => invoke<void>("sair");

export function mensagemDeErro(erro: unknown): string {
  if (typeof erro === "object" && erro && "mensagem" in erro) return String(erro.mensagem);
  return String(erro);
}
