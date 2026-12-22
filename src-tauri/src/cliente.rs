//! Cliente da venda: busca no servidor (só com conexão, o terminal não guarda cadastro de clientes) e cadastro
//! mínimo, que vai para a fila como `cliente.registrar` e vale também sem conexão.

use serde::Serialize;
use serde_json::json;

use crate::{
    api::{Api, ClienteBuscado, Pessoa},
    ativacao::{self, Dispositivo},
    banco::Banco,
    erro::{Erro, Resultado},
    fila,
    sessao::SessaoAberta,
};

const MINIMO_DA_BUSCA: usize = 3;

/// Cliente cadastrado aqui, ainda na fila. A venda o cita pela operação até o servidor devolver o id.
#[derive(Debug, Clone, Serialize)]
pub struct ClienteNovo {
    pub operacao_id: String,
    pub nome: String,
    pub documento: Option<String>,
}

pub async fn buscar(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    termo: &str,
) -> Resultado<Vec<ClienteBuscado>> {
    let termo = termo.trim();
    if termo.chars().count() < MINIMO_DA_BUSCA {
        return Err(Erro::novo("busca_curta", format!("Digite ao menos {MINIMO_DA_BUSCA} letras ou números.")));
    }
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    dispositivo
        .chamar(banco, api, |token| async move { api.clientes(&token, operador, termo).await })
        .await
}

/// CPF (11 dígitos) ou CNPJ (14), com ou sem pontuação, no formato `000.000.000-00` / `00.000.000/0000-00`.
fn formatar_documento(texto: &str) -> Resultado<Option<String>> {
    let digitos: String = texto.chars().filter(char::is_ascii_digit).collect();
    let parte = |de: usize, ate: usize| &digitos[de..ate];
    match digitos.len() {
        0 => Ok(None),
        11 => Ok(Some(format!("{}.{}.{}-{}", parte(0, 3), parte(3, 6), parte(6, 9), parte(9, 11)))),
        14 => Ok(Some(format!(
            "{}.{}.{}/{}-{}",
            parte(0, 2),
            parte(2, 5),
            parte(5, 8),
            parte(8, 12),
            parte(12, 14)
        ))),
        _ => Err(Erro::novo("documento_invalido", "O documento precisa ser um CPF (11 dígitos) ou CNPJ (14).")),
    }
}

/// Cadastro mínimo: nome e, se houver, CPF ou CNPJ. Se o documento já existir no servidor, a venda vai para o
/// cliente que já estava cadastrado.
pub fn cadastrar(banco: &Banco, operador: &Pessoa, nome: &str, documento: &str) -> Resultado<ClienteNovo> {
    let nome = nome.trim();
    if nome.is_empty() || nome.chars().count() > 255 {
        return Err(Erro::novo("nome_invalido", "Informe o nome do cliente, com até 255 caracteres."));
    }
    let documento = formatar_documento(documento)?;
    let operacao_id = fila::enfileirar(
        banco,
        "cliente.registrar",
        operador.id,
        json!({ "nome": nome, "documento": documento }),
    )?;
    Ok(ClienteNovo { operacao_id, nome: nome.to_string(), documento })
}
