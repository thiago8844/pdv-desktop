//! Cliente da venda: busca no servidor (só com conexão, o terminal não guarda cadastro de clientes) e cadastro
//! mínimo, que vai para a fila como `cliente.registrar` e vale também sem conexão.

use serde::Serialize;
use serde_json::{Value, json};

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

const PESOS_CPF: [u32; 10] = [11, 10, 9, 8, 7, 6, 5, 4, 3, 2];
const PESOS_CNPJ: [u32; 13] = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];

/// Dígito verificador: soma dos dígitos vezes os pesos (os últimos da tabela), módulo 11; resto menor que 2 vira 0.
fn digito(digitos: &[u32], pesos: &[u32]) -> u32 {
    let pesos = &pesos[pesos.len() - digitos.len()..];
    let resto = digitos.iter().zip(pesos).map(|(d, p)| d * p).sum::<u32>() % 11;
    if resto < 2 { 0 } else { 11 - resto }
}

/// Confere os dois dígitos verificadores. Sequências de um dígito só (`111.111.111-11`) passam na conta, mas não existem.
pub(crate) fn documento_confere(digitos: &str) -> bool {
    let numeros: Vec<u32> = digitos.chars().filter_map(|c| c.to_digit(10)).collect();
    if numeros.windows(2).all(|par| par[0] == par[1]) {
        return false;
    }
    let (corpo, pesos): (usize, &[u32]) = if numeros.len() == 11 { (9, &PESOS_CPF) } else { (12, &PESOS_CNPJ) };
    numeros[corpo] == digito(&numeros[..corpo], pesos) && numeros[corpo + 1] == digito(&numeros[..=corpo], pesos)
}

/// CPF (11 dígitos) ou CNPJ (14), com ou sem pontuação, no formato `000.000.000-00` / `00.000.000/0000-00`.
fn formatar_documento(texto: &str) -> Resultado<Option<String>> {
    let digitos: String = texto.chars().filter(char::is_ascii_digit).collect();
    if matches!(digitos.len(), 11 | 14) && !documento_confere(&digitos) {
        return Err(Erro::novo("documento_invalido", "O CPF ou CNPJ informado não é válido. Confira os números."));
    }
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

/// Cadastro feito neste computador e o que aconteceu com ele no servidor.
#[derive(Debug, Clone, Serialize)]
pub struct CadastroDeCliente {
    pub operacao_id: String,
    pub nome: String,
    pub documento: Option<String>,
    pub ocorrido_em: String,
    /// `pendente` (esperando envio ou nova tentativa), `enviado` ou `recusado`.
    pub situacao: &'static str,
    /// Id do cliente no servidor, quando já foi enviado.
    pub cliente_id: Option<u64>,
    /// Por que o envio parou, quando o servidor respondeu com erro.
    pub mensagem: Option<String>,
}

const MAXIMO_DE_CADASTROS: i64 = 30;

/// Os últimos cadastros de cliente feitos aqui, do mais novo para o mais antigo.
pub fn cadastros(banco: &Banco) -> Resultado<Vec<CadastroDeCliente>> {
    let linhas: Vec<(String, String, Option<String>)> = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT operacao, situacao, resposta FROM fila
             WHERE json_extract(operacao, '$.tipo') = 'cliente.registrar'
             ORDER BY sequencia DESC LIMIT ?1",
        )?;
        let linhas = consulta.query_map([MAXIMO_DE_CADASTROS], |linha| Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?)))?;
        linhas.collect::<rusqlite::Result<Vec<_>>>()
    })?;

    linhas
        .into_iter()
        .map(|(operacao, situacao, resposta)| {
            let operacao: Value = serde_json::from_str(&operacao)?;
            let resposta: Value = resposta.and_then(|texto| serde_json::from_str(&texto).ok()).unwrap_or(Value::Null);
            let texto = |valor: &Value| valor.as_str().map(str::to_string);
            Ok(CadastroDeCliente {
                operacao_id: texto(&operacao["id"]).unwrap_or_default(),
                nome: texto(&operacao["dados"]["nome"]).unwrap_or_default(),
                documento: texto(&operacao["dados"]["documento"]),
                ocorrido_em: texto(&operacao["ocorrido_em"]).unwrap_or_default(),
                situacao: match situacao.as_str() {
                    "confirmada" => "enviado",
                    "recusada" => "recusado",
                    _ => "pendente",
                },
                cliente_id: resposta["servidor"]["cliente_id"].as_u64(),
                mensagem: texto(&resposta["erro"]["mensagem"]),
            })
        })
        .collect()
}
