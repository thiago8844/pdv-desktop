//! Fila de envio: cada ação do caixa é gravada aqui antes de ir ao servidor, em ordem, e só sai da fila depois
//! da resposta. Sem conexão, nada se perde: a operação espera o próximo envio.

use rusqlite::OptionalExtension;
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    api::Api,
    ativacao::{self, Dispositivo},
    banco::Banco,
    caixa,
    erro::Resultado,
};

/// Limite de operações por lote, conforme a API.
const LOTE: i64 = 50;

#[derive(Debug, Clone, Serialize)]
pub struct Resumo {
    pub pendentes: usize,
    /// Mensagem da última operação que o servidor não aceitou ainda, para mostrar ao operador.
    pub aviso: Option<String>,
}

/// Grava uma operação na fila com o próximo número de sequência e devolve o seu id.
pub fn enfileirar(banco: &Banco, tipo: &str, operador_id: u64, dados: Value) -> Resultado<String> {
    Ok(enfileirar_no_caixa(banco, tipo, operador_id, dados, None, None)?.0)
}

/// Como `enfileirar`, para operações de um caixa: `caixa` é o id da operação `caixa.abrir` (e a operação passa a
/// depender dela) e `catalogo_cursor` é a versão do catálogo usada. Devolve o id e a sequência da operação.
pub fn enfileirar_no_caixa(
    banco: &Banco,
    tipo: &str,
    operador_id: u64,
    dados: Value,
    caixa: Option<&str>,
    catalogo_cursor: Option<&str>,
) -> Resultado<(String, i64)> {
    enfileirar_dependendo(banco, tipo, operador_id, dados, caixa, catalogo_cursor, &[])
}

/// Como `enfileirar_no_caixa`, com outras operações da fila de que esta também depende (o cadastro de um cliente
/// feito offline, por exemplo).
pub fn enfileirar_dependendo(
    banco: &Banco,
    tipo: &str,
    operador_id: u64,
    dados: Value,
    caixa: Option<&str>,
    catalogo_cursor: Option<&str>,
    tambem: &[&str],
) -> Resultado<(String, i64)> {
    let id = ulid::Ulid::new().to_string();
    let ocorrido_em = chrono::Local::now()
        .format("%Y-%m-%dT%H:%M:%S%:z")
        .to_string();

    let sequencia = banco.com(|conexao| {
        let sequencia: i64 = conexao.query_row(
            "SELECT COALESCE(MAX(sequencia), 0) + 1 FROM fila",
            [],
            |linha| linha.get(0),
        )?;
        let mut operacao = json!({
            "id": id,
            "tipo": tipo,
            "versao": 1,
            "sequencia": sequencia,
            "operador_id": operador_id,
            "ocorrido_em": ocorrido_em,
            "depende_de": caixa.into_iter().chain(tambem.iter().copied()).collect::<Vec<_>>(),
            "dados": dados,
        });
        if let Some(caixa) = caixa {
            operacao["caixa"] = json!(caixa);
        }
        if let Some(cursor) = catalogo_cursor {
            operacao["catalogo_cursor"] = json!(cursor);
        }
        conexao.execute(
            "INSERT INTO fila (sequencia, id, operacao, situacao) VALUES (?1, ?2, ?3, 'pendente')",
            (sequencia, &id, operacao.to_string()),
        )?;
        Ok(sequencia)
    })?;

    Ok((id, sequencia))
}

pub fn resumo(banco: &Banco) -> Resultado<Resumo> {
    banco.com(|conexao| {
        let pendentes: i64 = conexao.query_row("SELECT COUNT(*) FROM fila WHERE situacao = 'pendente'", [], |linha| linha.get(0))?;
        let ultimo: Option<String> = conexao
            .query_row(
                "SELECT resposta FROM fila WHERE situacao <> 'confirmada' AND resposta IS NOT NULL ORDER BY sequencia DESC LIMIT 1",
                [],
                |linha| linha.get(0),
            )
            .optional()?;
        let aviso = ultimo
            .and_then(|texto| serde_json::from_str::<Value>(&texto).ok())
            .and_then(|resposta| resposta["erro"]["mensagem"].as_str().map(str::to_string));

        Ok(Resumo { pendentes: pendentes as usize, aviso })
    })
}

fn pendentes(banco: &Banco) -> Resultado<Vec<Value>> {
    let textos: Vec<String> = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT operacao FROM fila WHERE situacao = 'pendente' ORDER BY sequencia LIMIT ?1",
        )?;
        let linhas = consulta.query_map([LOTE], |linha| linha.get::<_, String>(0))?;
        linhas.collect::<rusqlite::Result<Vec<String>>>()
    })?;

    Ok(textos
        .iter()
        .map(|texto| serde_json::from_str(texto))
        .collect::<Result<_, _>>()?)
}

fn gravar_situacao(banco: &Banco, id: &str, situacao: &str, resposta: &Value) -> Resultado<()> {
    banco.com(|conexao| {
        conexao.execute(
            "UPDATE fila SET situacao = ?2, resposta = ?3 WHERE id = ?1",
            (id, situacao, resposta.to_string()),
        )?;
        Ok(())
    })
}

/// Operação que continua pendente (conflito, dependência ou erro do servidor): guarda a resposta para o aviso.
fn gravar_aviso(banco: &Banco, id: &str, resposta: &Value) -> Resultado<()> {
    banco.com(|conexao| {
        conexao.execute(
            "UPDATE fila SET resposta = ?2 WHERE id = ?1",
            (id, resposta.to_string()),
        )?;
        Ok(())
    })
}

/// Envia o que está pendente. Sem conexão, devolve erro e mantém tudo na fila.
pub async fn enviar(banco: &Banco, dispositivo: &mut Dispositivo<'_>) -> Resultado<Resumo> {
    let lote = pendentes(banco)?;
    if !lote.is_empty() {
        let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
        let respostas = dispositivo
            .chamar(banco, api, |token| {
                let lote = lote.clone();
                async move { api.lote(&token, &lote).await }
            })
            .await?;

        for resposta in respostas {
            let Some(id) = resposta["id"].as_str() else {
                continue;
            };
            match resposta["situacao"].as_str() {
                Some("confirmada" | "confirmada_com_divergencia") => {
                    gravar_situacao(banco, id, "confirmada", &resposta)?;
                    caixa::confirmar(banco, id, resposta["servidor"]["caixa_id"].as_u64())?;
                }
                Some("rejeitada") => {
                    gravar_situacao(banco, id, "recusada", &resposta)?;
                    caixa::recusar(banco, id)?;
                }
                // Conflito, dependência pendente ou erro do servidor: fica na fila para tentar de novo.
                _ => gravar_aviso(banco, id, &resposta)?,
            }
        }
    }

    resumo(banco)
}
