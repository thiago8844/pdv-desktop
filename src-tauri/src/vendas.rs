//! Vendas do caixa vistas por dentro: o detalhe de cada uma (lido da fila deste computador) e a situação delas no
//! servidor, onde a NFC-e pode ter sido emitida ou cancelada pelo sistema web.

use std::collections::HashMap;

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    api::Api,
    ativacao::{self, Dispositivo},
    banco::Banco,
    dinheiro::{escalado, reais},
    erro::{Erro, Resultado},
    fila, nfce,
    sessao::SessaoAberta,
    venda::{ItemDoComprovante, PagamentoRegistrado, ParcelaRegistrada, VendaRegistrada},
};

const POR_CHAMADA: usize = 200;

/// O que o servidor sabe de uma venda e este computador não.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NoServidor {
    pub cancelada: bool,
    pub cliente: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DetalhesDaVenda {
    #[serde(flatten)]
    pub venda: VendaRegistrada,
    /// Nome de quem comprou, quando dá para saber (cadastrado aqui, ou já sincronizado).
    pub cliente: Option<String>,
}

fn chave(venda: &str) -> String {
    format!("venda_no_servidor:{venda}")
}

pub fn no_servidor(banco: &Banco, venda: &str) -> Resultado<NoServidor> {
    Ok(banco.ler(&chave(venda))?.unwrap_or_default())
}

/// Nome e um campo a mais de cada registro de um tipo do catálogo local.
fn do_catalogo(banco: &Banco, tipo: &str, campo: &str) -> Resultado<HashMap<i64, (String, String)>> {
    let linhas: Vec<(i64, String)> = banco.com(|conexao| {
        let mut consulta = conexao.prepare("SELECT id, dados FROM catalogo WHERE tipo = ?1")?;
        consulta.query_map([tipo], |linha| Ok((linha.get(0)?, linha.get(1)?)))?.collect()
    })?;
    linhas
        .into_iter()
        .map(|(id, dados)| {
            let dados: Value = serde_json::from_str(&dados)?;
            let texto = |campo: &str| dados[campo].as_str().unwrap_or_default().to_string();
            Ok((id, (texto("nome"), texto(campo))))
        })
        .collect()
}

/// Tudo o que foi vendido, remontado a partir da operação `venda.registrar` (serve também para reimprimir).
pub fn detalhes(banco: &Banco, venda: &str) -> Resultado<DetalhesDaVenda> {
    let linha: Option<(i64, String)> = banco.com(|conexao| {
        conexao
            .query_row("SELECT sequencia, operacao FROM fila WHERE id = ?1", [venda], |l| Ok((l.get(0)?, l.get(1)?)))
            .optional()
    })?;
    let (sequencia, operacao) = linha.ok_or_else(|| Erro::novo("venda_inexistente", "Esta venda não está neste computador."))?;
    let operacao: Value = serde_json::from_str(&operacao)?;
    if operacao["tipo"] != "venda.registrar" {
        return Err(Erro::novo("venda_inexistente", "Esta venda não está neste computador."));
    }
    let dados = &operacao["dados"];
    let produtos = do_catalogo(banco, "produto", "unidade")?;
    let formas = do_catalogo(banco, "forma_pagamento", "tipo")?;
    let vendedores = do_catalogo(banco, "vendedor", "nome")?;

    let texto = |valor: &Value| valor.as_str().unwrap_or("0.00").to_string();
    let centavos = |valor: &Value| valor.as_str().and_then(|t| escalado(t, 2)).unwrap_or(0);
    let lista = |valor: &Value| valor.as_array().cloned().unwrap_or_default();

    let itens = lista(&dados["itens"]);
    let descontos = itens.iter().map(|i| centavos(&i["desconto"])).sum::<i64>() + centavos(&dados["desconto_adicional"]);

    let mut acrescimos = 0;
    let mut em_dinheiro = 0;
    let mut pagamentos = Vec::new();
    for pagamento in lista(&dados["pagamentos"]) {
        let forma = pagamento["forma_pagamento_id"].as_i64().unwrap_or_default();
        let (nome, tipo) = formas.get(&forma).cloned().unwrap_or_else(|| ("Forma de pagamento".into(), String::new()));
        // A bandeira é o `grupo` da condição escolhida.
        let bandeira = banco
            .com(|conexao| {
                conexao
                    .query_row(
                        "SELECT json_extract(p.value, '$.grupo') FROM catalogo c, json_each(c.dados, '$.parcelamentos') p
                         WHERE c.tipo = 'forma_pagamento' AND c.id = ?1 AND json_extract(p.value, '$.id') = ?2",
                        (forma, pagamento["parcelamento_id"].as_i64()),
                        |l| l.get::<_, Option<String>>(0),
                    )
                    .optional()
            })?
            .flatten()
            .filter(|grupo| !grupo.is_empty());
        let parcelas = lista(&pagamento["parcelas"]);
        acrescimos += centavos(&pagamento["valor_total"]) - centavos(&pagamento["valor_base"]);
        if tipo == "DINHEIRO" {
            em_dinheiro += parcelas.iter().map(|p| centavos(&p["valor_pago"])).sum::<i64>();
        }
        pagamentos.push(PagamentoRegistrado {
            forma: bandeira.map_or_else(|| nome.clone(), |bandeira| format!("{nome} · {bandeira}")),
            valor: texto(&pagamento["valor_total"]),
            parcelas: parcelas.len() as i64,
            a_prazo: pagamento["modalidade"] == "parcelado",
            parcelas_detalhe: parcelas
                .iter()
                .enumerate()
                .map(|(indice, parcela)| ParcelaRegistrada {
                    numero: indice as i64 + 1,
                    valor: texto(&parcela["valor"]),
                    vencimento: parcela["data_vencimento"].as_str().unwrap_or_default().to_string(),
                })
                .collect(),
        });
    }

    let entregue = dados["valor_entregue"].as_str().and_then(|t| escalado(t, 2));
    let cliente = match dados["cliente_operacao"].as_str() {
        Some(cadastro) => banco.com(|conexao| {
            conexao
                .query_row("SELECT json_extract(operacao, '$.dados.nome') FROM fila WHERE id = ?1", [cadastro], |l| l.get(0))
                .optional()
        })?,
        None => no_servidor(banco, venda)?.cliente,
    };

    Ok(DetalhesDaVenda {
        cliente,
        venda: VendaRegistrada {
            operacao_id: venda.to_string(),
            numero_local: sequencia,
            ocorrido_em: operacao["ocorrido_em"].as_str().unwrap_or_default().to_string(),
            itens: itens
                .iter()
                .map(|item| {
                    let (nome, unidade) = item["id"]
                        .as_i64()
                        .and_then(|id| produtos.get(&id).cloned())
                        .unwrap_or_else(|| ("Produto fora do catálogo".into(), String::new()));
                    ItemDoComprovante {
                        nome,
                        quantidade: texto(&item["quantidade"]),
                        unidade: Some(unidade).filter(|u| !u.is_empty()),
                        valor_unitario: texto(&item["valor_unitario"]),
                        desconto: texto(&item["desconto"]),
                        subtotal: texto(&item["subtotal"]),
                    }
                })
                .collect(),
            bruto: texto(&dados["valor_bruto"]),
            descontos: reais(descontos),
            acrescimos: reais(acrescimos),
            vendedor: dados["vendedor_id"].as_i64().and_then(|id| vendedores.get(&id)).map(|v| v.0.clone()),
            observacao: dados["observacao"].as_str().map(str::to_string),
            total: texto(&dados["valor"]),
            pagamentos,
            entregue: entregue.map(reais),
            troco: entregue.map(|entregue| reais(entregue - em_dinheiro)),
        },
    })
}

/// Envia a fila e traz do servidor a situação das vendas pedidas: cancelamento, cliente e NFC-e.
pub async fn sincronizar(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    vendas: &[String],
) -> Resultado<()> {
    fila::enviar(banco, dispositivo).await?;
    let mut confirmadas = Vec::new();
    for venda in vendas {
        let confirmada: bool = banco.com(|conexao| {
            conexao.query_row(
                "SELECT COUNT(*) FROM fila WHERE id = ?1 AND situacao = 'confirmada'",
                [venda],
                |l| Ok(l.get::<_, i64>(0)? > 0),
            )
        })?;
        if confirmada {
            confirmadas.push(venda.as_str());
        }
    }
    if confirmadas.is_empty() {
        return Err(Erro::novo("venda_nao_enviada", "A venda ainda não foi recebida pelo servidor. Confira a conexão e tente de novo."));
    }

    let api = &Api::nova(&ativacao::vinculo(banco)?.url)?;
    let operador = sessao.token_do_operador();
    for lote in confirmadas.chunks(POR_CHAMADA) {
        let situacoes = dispositivo
            .chamar(banco, api, |token| async move { api.situacoes_das_vendas(&token, operador, lote).await })
            .await?;
        for situacao in situacoes.vendas {
            banco.gravar(&chave(&situacao.operacao_id), &NoServidor { cancelada: situacao.cancelada, cliente: situacao.cliente })?;
            if let Some(nota) = situacao.nota {
                nfce::receber_do_servidor(banco, &situacao.operacao_id, nota)?;
            }
        }
    }
    Ok(())
}
