//! Cancelamento de venda. Vale para as vendas do caixa aberto neste computador: o cancelamento vai para a fila como
//! `venda.cancelar`, preso à venda (que precisa chegar antes) e ao caixa, onde o servidor lança o estorno.
//! Quem pode: administrador, ou o operador com a permissão `cancelar_venda`, só nas próprias vendas (como no servidor).

use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    api::Pessoa,
    ativacao::Dispositivo,
    sessao::SessaoAberta,
    banco::Banco,
    caixa,
    erro::{Erro, Resultado},
    fila, nfce, vendas,
};

const MAXIMO_DO_MOTIVO: usize = 500;

#[derive(Debug, Clone, Serialize)]
pub struct VendaDoCaixa {
    pub operacao_id: String,
    pub numero_local: i64,
    pub ocorrido_em: String,
    pub total: String,
    /// Nome de cada forma de pagamento usada.
    pub formas: Vec<String>,
    /// `true` quando o servidor já recebeu a venda.
    pub enviada: bool,
    pub cancelada: bool,
    pub pode_cancelar: bool,
}

struct Registro {
    sequencia: i64,
    id: String,
    situacao: String,
    operacao: Value,
}

/// Operações do caixa aberto que o servidor não recusou, da mais nova para a mais antiga.
fn operacoes_do_caixa(banco: &Banco, caixa_id: &str) -> Resultado<Vec<Registro>> {
    let linhas: Vec<(i64, String, String, String)> = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT sequencia, id, situacao, operacao FROM fila
             WHERE situacao <> 'recusada' AND json_extract(operacao, '$.caixa') = ?1
             ORDER BY sequencia DESC",
        )?;
        consulta
            .query_map([caixa_id], |linha| Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?, linha.get(3)?)))?
            .collect()
    })?;
    linhas
        .into_iter()
        .map(|(sequencia, id, situacao, operacao)| {
            Ok(Registro { sequencia, id, situacao, operacao: serde_json::from_str(&operacao)? })
        })
        .collect()
}

/// Ids das vendas já canceladas (cancelamento ainda não recusado) no caixa.
pub fn canceladas(operacoes: &[Value]) -> HashSet<String> {
    operacoes
        .iter()
        .filter(|operacao| operacao["tipo"] == "venda.cancelar")
        .filter_map(|operacao| operacao["dados"]["venda"].as_str().map(str::to_string))
        .collect()
}

fn pode(administrador: bool, pode_cancelar: bool, operador: &Pessoa, dono: &Value) -> bool {
    administrador || (pode_cancelar && dono.as_u64() == Some(operador.id))
}

/// Vendas do caixa aberto, da mais nova para a mais antiga, com o que o operador pode cancelar.
pub fn listar(banco: &Banco, operador: &Pessoa, administrador: bool, pode_cancelar: bool) -> Resultado<Vec<VendaDoCaixa>> {
    let Some(caixa) = caixa::atual(banco)? else { return Ok(Vec::new()) };
    let registros = operacoes_do_caixa(banco, &caixa.operacao_id)?;
    let cancelamentos = canceladas(&registros.iter().map(|r| r.operacao.clone()).collect::<Vec<_>>());

    let formas: HashMap<i64, String> = banco.com(|conexao| {
        let mut consulta = conexao
            .prepare("SELECT id, json_extract(dados, '$.nome') FROM catalogo WHERE tipo = 'forma_pagamento'")?;
        consulta
            .query_map([], |linha| Ok((linha.get(0)?, linha.get::<_, Option<String>>(1)?.unwrap_or_default())))?
            .collect()
    })?;

    // Cancelada pelo sistema web: só se sabe depois de sincronizar as vendas.
    let mut no_web = HashSet::new();
    for registro in &registros {
        if vendas::no_servidor(banco, &registro.id)?.cancelada {
            no_web.insert(registro.id.clone());
        }
    }

    Ok(registros
        .into_iter()
        .filter(|registro| registro.operacao["tipo"] == "venda.registrar")
        .map(|registro| {
            let dados = &registro.operacao["dados"];
            let cancelada = cancelamentos.contains(&registro.id) || no_web.contains(&registro.id);
            VendaDoCaixa {
                numero_local: registro.sequencia,
                ocorrido_em: registro.operacao["ocorrido_em"].as_str().unwrap_or_default().to_string(),
                total: dados["valor"].as_str().unwrap_or("0.00").to_string(),
                formas: dados["pagamentos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|pagamento| pagamento["forma_pagamento_id"].as_i64())
                    .filter_map(|id| formas.get(&id).cloned())
                    .collect(),
                enviada: registro.situacao == "confirmada",
                cancelada,
                pode_cancelar: !cancelada && pode(administrador, pode_cancelar, operador, &registro.operacao["operador_id"]),
                operacao_id: registro.id,
            }
        })
        .collect())
}

/// Confere tudo o que impede o cancelamento, sem gravar nada. Devolve o id do caixa aberto.
/// Roda antes de cancelar a NFC-e, para não deixar a nota cancelada e a venda de pé por uma regra que já se sabia.
pub fn conferir(
    banco: &Banco,
    operador: &Pessoa,
    administrador: bool,
    pode_cancelar: bool,
    venda_id: &str,
    motivo: &str,
) -> Resultado<String> {
    let caixa = caixa::atual(banco)?.ok_or_else(|| Erro::novo("caixa_fechado", "Abra o caixa para cancelar vendas."))?;
    let motivo = motivo.trim();
    if motivo.is_empty() {
        return Err(Erro::novo("motivo_obrigatorio", "Informe o motivo do cancelamento."));
    }
    if motivo.chars().count() > MAXIMO_DO_MOTIVO {
        return Err(Erro::novo("motivo_longo", format!("O motivo aceita até {MAXIMO_DO_MOTIVO} caracteres.")));
    }

    let registros = operacoes_do_caixa(banco, &caixa.operacao_id)?;
    let venda = registros
        .iter()
        .find(|registro| registro.id == venda_id && registro.operacao["tipo"] == "venda.registrar")
        .ok_or_else(|| {
            Erro::novo(
                "venda_inexistente",
                "A venda não está no caixa aberto, ou o servidor a recusou. Só vendas do caixa atual podem ser canceladas aqui.",
            )
        })?;
    if !pode(administrador, pode_cancelar, operador, &venda.operacao["operador_id"]) {
        return Err(Erro::novo("sem_permissao_cancelar", "Você não pode cancelar esta venda."));
    }
    let operacoes: Vec<Value> = registros.iter().map(|registro| registro.operacao.clone()).collect();
    if canceladas(&operacoes).contains(venda_id) {
        return Err(Erro::novo("venda_ja_cancelada", "Esta venda já foi cancelada."));
    }

    Ok(caixa.operacao_id)
}

/// Grava o cancelamento de uma venda do caixa aberto. O dinheiro dela sai do saldo da gaveta.
/// Venda com NFC-e em vigor não passa: a nota é cancelada antes (o servidor recusaria a venda).
pub fn cancelar(
    banco: &Banco,
    operador: &Pessoa,
    administrador: bool,
    pode_cancelar: bool,
    venda_id: &str,
    motivo: &str,
) -> Resultado<()> {
    let caixa = conferir(banco, operador, administrador, pode_cancelar, venda_id, motivo)?;
    if let Some(nota) = nfce::da_venda(banco, venda_id)? {
        if let Some(impedimento) = nfce::impedimento_do_cancelamento(nota.situacao) {
            return Err(impedimento);
        }
    }
    fila::enfileirar_dependendo(
        banco,
        "venda.cancelar",
        operador.id,
        json!({ "venda": venda_id, "motivo": motivo.trim() }),
        Some(&caixa),
        None,
        &[venda_id],
    )?;
    Ok(())
}

/// Cancela a venda e, se ela tem NFC-e autorizada e o operador pediu, a nota antes (o servidor só aceita cancelar a venda
/// depois). Confere tudo o que se sabe de antemão antes de mexer na nota, para não deixar a nota cancelada e a venda de pé.
/// Se a nota foi cancelada e a venda não (rede, por exemplo), repetir cancela só a venda.
#[allow(clippy::too_many_arguments)]
pub async fn cancelar_com_nota(
    banco: &Banco,
    dispositivo: &mut Dispositivo<'_>,
    sessao: &SessaoAberta,
    pasta: &Path,
    operador: &Pessoa,
    administrador: bool,
    pode_cancelar: bool,
    venda_id: &str,
    motivo: &str,
    cancelar_nota: bool,
) -> Resultado<()> {
    conferir(banco, operador, administrador, pode_cancelar, venda_id, motivo)?;
    if let Some(nota) = nfce::da_venda(banco, venda_id)? {
        if nota.situacao == nfce::Situacao::Autorizada && cancelar_nota {
            nfce::cancelar(banco, dispositivo, sessao, venda_id, motivo).await?;
            nfce::guardar_arquivos(banco, dispositivo, sessao, pasta, venda_id).await;
        }
    }
    cancelar(banco, operador, administrador, pode_cancelar, venda_id, motivo)
}
