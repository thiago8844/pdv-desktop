//! Catálogo local do PDV: produtos, formas de pagamento e vendedores vindos de `GET /catalogo`.
//! Cada página é gravada junto com o seu cursor, na mesma transação: uma queda no meio nunca deixa
//! os itens e o cursor fora de sintonia.

use serde::Serialize;
use serde_json::Value;

use crate::{
    api::{Api, PaginaCatalogo},
    ativacao::{self, Dispositivo},
    banco::Banco,
    erro::Resultado,
};

const CHAVE_CURSOR: &str = "catalogo_cursor";
const LIMITE: u32 = 500;

#[derive(Debug, Clone, Serialize)]
pub struct Situacao {
    /// `false` enquanto nada foi baixado: a venda não pode começar.
    pub baixado: bool,
    pub produtos: i64,
    pub formas_pagamento: i64,
    pub vendedores: i64,
}

pub fn situacao(banco: &Banco) -> Resultado<Situacao> {
    let cursor: Option<String> = banco.ler(CHAVE_CURSOR)?;
    banco.com(|conexao| {
        let contar = |tipo: &str| -> rusqlite::Result<i64> {
            conexao.query_row("SELECT COUNT(*) FROM catalogo WHERE tipo = ?1", [tipo], |linha| {
                linha.get(0)
            })
        };
        Ok(Situacao {
            baixado: cursor.is_some(),
            produtos: contar("produto")?,
            formas_pagamento: contar("forma_pagamento")?,
            vendedores: contar("vendedor")?,
        })
    })
}

/// Baixa tudo o que mudou desde o último cursor gravado, página por página.
pub async fn sincronizar(banco: &Banco, dispositivo: &mut Dispositivo<'_>) -> Resultado<Situacao> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let mut ja_reiniciou = false;

    loop {
        let cursor: Option<String> = banco.ler(CHAVE_CURSOR)?;
        let pagina = dispositivo
            .chamar(banco, api, |token| {
                let cursor = cursor.clone();
                async move { api.catalogo(&token, cursor.as_deref(), LIMITE).await }
            })
            .await;

        match pagina {
            // O servidor perdeu o cursor (o centro de custo do PDV mudou): recomeça do zero, uma vez.
            Err(erro) if erro.codigo == "catalogo_reiniciar" && !ja_reiniciou => {
                ja_reiniciou = true;
                reiniciar(banco)?;
            }
            Err(erro) => return Err(erro),
            Ok(pagina) => {
                let tem_mais = pagina.tem_mais;
                aplicar(banco, &pagina)?;
                if !tem_mais {
                    break;
                }
            }
        }
    }

    situacao(banco)
}

/// Grava uma página: apaga o que veio removido, substitui o que veio com dados e guarda o cursor.
fn aplicar(banco: &Banco, pagina: &PaginaCatalogo) -> Resultado<()> {
    let cursor = serde_json::to_string(&pagina.cursor)?;
    banco.com(|conexao| {
        let transacao = conexao.transaction()?;
        for item in &pagina.itens {
            if item.removido {
                transacao.execute(
                    "DELETE FROM catalogo WHERE tipo = ?1 AND id = ?2",
                    (&item.tipo, item.id),
                )?;
            } else {
                let dados = item.dados.clone().unwrap_or(Value::Null).to_string();
                transacao.execute(
                    "INSERT INTO catalogo (tipo, id, dados) VALUES (?1, ?2, ?3)
                     ON CONFLICT (tipo, id) DO UPDATE SET dados = ?3",
                    (&item.tipo, item.id, dados),
                )?;
            }
        }
        transacao.execute(
            "INSERT INTO configuracao (chave, valor) VALUES (?1, ?2)
             ON CONFLICT (chave) DO UPDATE SET valor = ?2",
            (CHAVE_CURSOR, cursor),
        )?;
        transacao.commit()
    })
}

/// Apaga o catálogo e o cursor, na mesma transação, para baixar de novo sem cursor.
fn reiniciar(banco: &Banco) -> Resultado<()> {
    banco.com(|conexao| {
        let transacao = conexao.transaction()?;
        transacao.execute("DELETE FROM catalogo", [])?;
        transacao.execute("DELETE FROM configuracao WHERE chave = ?1", [CHAVE_CURSOR])?;
        transacao.commit()
    })
}

const CHAVE_SALDOS: &str = "saldos_calculado_em";
const LIMITE_DE_SALDOS: u32 = 1000;

/// Baixa os saldos de estoque (informativos) e troca os que estavam gravados. Só substitui depois de baixar tudo:
/// uma queda no meio mantém o saldo anterior. Devolve quantos produtos têm saldo.
pub async fn sincronizar_saldos(banco: &Banco, dispositivo: &mut Dispositivo<'_>) -> Resultado<i64> {
    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let mut todos: Vec<(i64, String)> = Vec::new();
    let mut apos: Option<i64> = None;
    let mut calculado_em = None;

    loop {
        let pagina = dispositivo
            .chamar(banco, api, |token| async move { api.saldos(&token, apos, LIMITE_DE_SALDOS).await })
            .await?;
        calculado_em = pagina.calculado_em.or(calculado_em);
        todos.extend(pagina.saldos.into_iter().map(|saldo| (saldo.id, saldo.saldo)));
        match pagina.proximo {
            Some(proximo) if Some(proximo) != apos => apos = Some(proximo),
            _ => break,
        }
    }

    let quantidade = todos.len() as i64;
    banco.com(|conexao| {
        let transacao = conexao.transaction()?;
        transacao.execute("DELETE FROM saldo", [])?;
        for (id, saldo) in &todos {
            transacao.execute("INSERT OR REPLACE INTO saldo (id, saldo) VALUES (?1, ?2)", (id, saldo))?;
        }
        transacao.commit()
    })?;
    if let Some(instante) = calculado_em {
        banco.gravar(CHAVE_SALDOS, &instante)?;
    }
    Ok(quantidade)
}
