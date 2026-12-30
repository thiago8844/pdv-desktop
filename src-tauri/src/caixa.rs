//! Caixa do PDV: um por computador. Quem entra no terminal continua o caixa aberto; sair do login não o fecha.

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    api::Pessoa,
    banco::Banco,
    configuracao::{self, Turno},
    dinheiro::{escalado, reais},
    erro::{Erro, Resultado},
    fila,
};

const CHAVE: &str = "caixa_atual";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaixaAberto {
    /// Id da operação `caixa.abrir`. É o `caixa` de todas as operações deste caixa.
    pub operacao_id: String,
    pub aberto_por: Pessoa,
    pub turno: Option<String>,
    pub valor_abertura: String,
    /// Instante da abertura, com o fuso do computador.
    pub aberto_em: String,
    /// Preenchido quando o servidor confirma a abertura.
    pub servidor_caixa_id: Option<u64>,
}

/// O que a tela de abertura precisa saber. Não depende de ser gerente.
#[derive(Debug, Clone, Serialize)]
pub struct Abertura {
    pub controlar_caixa: bool,
    pub turnos_habilitados: bool,
    pub turnos: Vec<Turno>,
    pub permitir_sangria: bool,
    pub permitir_suprimento: bool,
    pub exigir_motivo_movimentacao: bool,
    /// Na conferência cega o operador conta o dinheiro sem ver o saldo esperado.
    pub conferencia_cega: bool,
    pub exigir_justificativa_diferenca: bool,
    /// O PDV permite desconto (o operador ainda precisa da permissão dele).
    pub permitir_desconto: bool,
    /// Quando imprimir o comprovante da venda.
    pub comprovante: configuracao::Comprovante,
    /// Nota promissória das vendas a prazo: desativada ou pedida no diálogo da venda.
    pub nota_promissoria: configuracao::NotaPromissoria,
    /// Quando emitir a NFC-e da venda: nunca, perguntando ou sempre.
    pub nfce: configuracao::PoliticaNfce,
}

pub fn atual(banco: &Banco) -> Resultado<Option<CaixaAberto>> {
    banco.ler(CHAVE)
}

pub fn opcoes_de_abertura(banco: &Banco) -> Resultado<Abertura> {
    let configuracao = configuracao::ler(banco)?;
    let operacao = configuracao.operacao;
    Ok(Abertura {
        controlar_caixa: operacao.controlar_caixa,
        turnos_habilitados: operacao.turnos_habilitados,
        turnos: operacao.turnos,
        permitir_sangria: operacao.permitir_sangria,
        permitir_suprimento: operacao.permitir_suprimento,
        exigir_motivo_movimentacao: operacao.exigir_motivo_movimentacao,
        conferencia_cega: operacao.conferencia_cega,
        exigir_justificativa_diferenca: operacao.exigir_justificativa_diferenca,
        permitir_desconto: operacao.permitir_desconto,
        comprovante: configuracao.comprovante,
        nota_promissoria: configuracao.nota_promissoria,
        nfce: configuracao.nfce,
    })
}

/// Abre o caixa do computador. Só cabe um por vez: se já há um, quem entrar continua por ele.
pub fn abrir(
    banco: &Banco,
    operador: &Pessoa,
    valor: &str,
    turno: Option<&str>,
) -> Resultado<CaixaAberto> {
    if let Some(aberto) = atual(banco)? {
        return Err(Erro::novo(
            "caixa_ja_aberto",
            format!(
                "O caixa já está aberto por {}. Continue por ele.",
                aberto.aberto_por.nome
            ),
        ));
    }

    let configuracao = configuracao::ler(banco)?;
    if !configuracao.operacao.controlar_caixa {
        return Err(Erro::novo(
            "caixa_desligado",
            "O controle de caixa está desligado nas configurações do PDV.",
        ));
    }

    let valor = valor_em_reais(valor)?;
    let turno = if configuracao.operacao.turnos_habilitados {
        let escolhido =
            turno.filter(|nome| configuracao.operacao.turnos.iter().any(|t| t.nome == *nome));
        Some(
            escolhido
                .ok_or_else(|| Erro::novo("turno_invalido", "Escolha o turno que está começando."))?
                .to_string(),
        )
    } else {
        None
    };

    let operacao_id = fila::enfileirar(
        banco,
        "caixa.abrir",
        operador.id,
        json!({ "valor": valor, "turno": turno }),
    )?;
    let caixa = CaixaAberto {
        operacao_id,
        aberto_por: operador.clone(),
        turno,
        valor_abertura: valor,
        aberto_em: Local::now().to_rfc3339(),
        servidor_caixa_id: None,
    };
    banco.gravar(CHAVE, &caixa)?;

    Ok(caixa)
}

/// O servidor aceitou a abertura: guarda o id do caixa dele.
pub fn confirmar(
    banco: &Banco,
    operacao_id: &str,
    servidor_caixa_id: Option<u64>,
) -> Resultado<()> {
    if let (Some(mut caixa), Some(servidor)) = (
        atual(banco)?.filter(|c| c.operacao_id == operacao_id),
        servidor_caixa_id,
    ) {
        caixa.servidor_caixa_id = Some(servidor);
        banco.gravar(CHAVE, &caixa)?;
    }
    Ok(())
}

/// O servidor recusou a abertura: o caixa não existe.
pub fn recusar(banco: &Banco, operacao_id: &str) -> Resultado<()> {
    if atual(banco)?.is_some_and(|c| c.operacao_id == operacao_id) {
        banco.apagar(CHAVE)?;
    }
    Ok(())
}

/// Aceita `50`, `50,5` ou `50.50`; até duas casas; nunca negativo. Devolve no formato do lote: `50.50`.
fn valor_em_reais(texto: &str) -> Resultado<String> {
    let invalido = || {
        Erro::novo(
            "valor_invalido",
            "Informe o dinheiro inicial em reais, por exemplo 50 ou 50,00.",
        )
    };
    let limpo = texto.trim().replace(',', ".");
    let casas = limpo
        .split_once('.')
        .map_or(0, |(_, decimal)| decimal.len());

    if limpo.is_empty() || casas > 2 || !limpo.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(invalido());
    }
    let valor: f64 = limpo.parse().map_err(|_| invalido())?;
    if valor > 999_999.99 {
        return Err(invalido());
    }

    Ok(format!("{valor:.2}"))
}

/// Reais com sinal, para diferenças: `-2.50`.
fn reais_com_sinal(centavos: i64) -> String {
    format!("{}{}", if centavos < 0 { "-" } else { "" }, reais(centavos.abs()))
}

fn texto_ou_nada(texto: Option<&str>) -> Option<String> {
    texto.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

fn valor_positivo(texto: &str) -> Resultado<i64> {
    escalado(texto, 2)
        .filter(|&centavos| centavos > 0)
        .ok_or_else(|| Erro::novo("valor_invalido", "Informe o valor em reais, maior que zero, por exemplo 50 ou 50,00."))
}

/// O caixa aberto, se quem pede é quem o abriu ou um administrador (a mesma regra do servidor).
fn caixa_do_operador(banco: &Banco, operador: &Pessoa, administrador: bool) -> Resultado<CaixaAberto> {
    let caixa = atual(banco)?.ok_or_else(|| Erro::novo("caixa_fechado", "Não há caixa aberto."))?;
    if caixa.aberto_por.id != operador.id && !administrador {
        return Err(Erro::novo(
            "caixa_de_outro_operador",
            format!("Só quem abriu o caixa ({}) ou um administrador pode fazer isto.", caixa.aberto_por.nome),
        ));
    }
    Ok(caixa)
}

/// Dinheiro da gaveta, em centavos, derivado da fila: abertura + vendas em dinheiro + suprimentos − sangrias.
/// Operações recusadas pelo servidor não contam.
struct Totais {
    abertura: i64,
    vendas_em_dinheiro: i64,
    suprimentos: i64,
    sangrias: i64,
    quantidade_vendas: i64,
}

impl Totais {
    fn saldo(&self) -> i64 {
        self.abertura + self.vendas_em_dinheiro + self.suprimentos - self.sangrias
    }
}

fn totais(banco: &Banco, caixa: &CaixaAberto) -> Resultado<Totais> {
    let (formas, operacoes): (Vec<i64>, Vec<String>) = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT id FROM catalogo WHERE tipo = 'forma_pagamento' AND json_extract(dados, '$.tipo') = 'DINHEIRO'",
        )?;
        let formas = consulta.query_map([], |linha| linha.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        let mut consulta = conexao.prepare(
            "SELECT operacao FROM fila WHERE situacao <> 'recusada' AND json_extract(operacao, '$.caixa') = ?1 ORDER BY sequencia",
        )?;
        let operacoes = consulta
            .query_map([&caixa.operacao_id], |linha| linha.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok((formas, operacoes))
    })?;

    let mut totais = Totais {
        abertura: escalado(&caixa.valor_abertura, 2).unwrap_or(0),
        vendas_em_dinheiro: 0,
        suprimentos: 0,
        sangrias: 0,
        quantidade_vendas: 0,
    };
    let operacoes = operacoes
        .iter()
        .map(|texto| serde_json::from_str::<serde_json::Value>(texto))
        .collect::<Result<Vec<_>, _>>()?;
    // Venda cancelada deixa de contar: o servidor devolve o dinheiro dela à gaveta.
    let canceladas = crate::cancelamento::canceladas(&operacoes);
    for operacao in operacoes {
        let dados = &operacao["dados"];
        let valor = |campo: &str| dados[campo].as_str().and_then(|t| escalado(t, 2)).unwrap_or(0);
        match operacao["tipo"].as_str() {
            Some("caixa.suprimento") => totais.suprimentos += valor("valor"),
            Some("caixa.sangria") => totais.sangrias += valor("valor"),
            Some("venda.registrar") if operacao["id"].as_str().is_some_and(|id| canceladas.contains(id)) => {}
            Some("venda.registrar") => {
                totais.quantidade_vendas += 1;
                for pagamento in dados["pagamentos"].as_array().into_iter().flatten() {
                    if !pagamento["forma_pagamento_id"].as_i64().is_some_and(|id| formas.contains(&id)) {
                        continue;
                    }
                    for parcela in pagamento["parcelas"].as_array().into_iter().flatten() {
                        totais.vendas_em_dinheiro +=
                            parcela["valor_pago"].as_str().and_then(|t| escalado(t, 2)).unwrap_or(0);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(totais)
}

#[derive(Debug, Clone, Serialize)]
pub struct Valores {
    pub abertura: String,
    pub vendas_em_dinheiro: String,
    pub suprimentos: String,
    pub sangrias: String,
    pub quantidade_vendas: i64,
    /// Dinheiro que deveria estar na gaveta.
    pub saldo: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResumoDoCaixa {
    /// `None` na conferência cega: o operador não vê o que deveria haver na gaveta.
    pub valores: Option<Valores>,
    /// O saldo passou do limite de alerta das configurações: hora de uma sangria.
    pub acima_do_limite: bool,
}

pub fn resumo(banco: &Banco) -> Resultado<Option<ResumoDoCaixa>> {
    let Some(caixa) = atual(banco)? else { return Ok(None) };
    let operacao = configuracao::ler(banco)?.operacao;
    let totais = totais(banco, &caixa)?;
    let saldo = totais.saldo();
    let acima_do_limite = operacao
        .alerta_saldo_maximo
        .as_deref()
        .and_then(|limite| escalado(limite, 2))
        .is_some_and(|limite| saldo > limite);

    let valores = (!operacao.conferencia_cega).then(|| Valores {
        abertura: reais(totais.abertura),
        vendas_em_dinheiro: reais(totais.vendas_em_dinheiro),
        suprimentos: reais(totais.suprimentos),
        sangrias: reais(totais.sangrias),
        quantidade_vendas: totais.quantidade_vendas,
        saldo: reais_com_sinal(saldo),
    });
    Ok(Some(ResumoDoCaixa { valores, acima_do_limite }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Movimento {
    Sangria,
    Suprimento,
}

/// Retirada (sangria) ou entrada (suprimento) de dinheiro da gaveta, gravada na fila.
pub fn movimentar(
    banco: &Banco,
    operador: &Pessoa,
    administrador: bool,
    movimento: Movimento,
    valor: &str,
    motivo: Option<&str>,
) -> Resultado<()> {
    let operacao = configuracao::ler(banco)?.operacao;
    let caixa = caixa_do_operador(banco, operador, administrador)?;
    let (permitido, tipo, nome) = match movimento {
        Movimento::Sangria => (operacao.permitir_sangria, "caixa.sangria", "A sangria"),
        Movimento::Suprimento => (operacao.permitir_suprimento, "caixa.suprimento", "O suprimento"),
    };
    if !permitido {
        return Err(Erro::novo("movimentacao_desativada", format!("{nome} está desativada nas configurações do PDV.")));
    }

    let centavos = valor_positivo(valor)?;
    let motivo = texto_ou_nada(motivo);
    if operacao.exigir_motivo_movimentacao && motivo.is_none() {
        return Err(Erro::novo("motivo_obrigatorio", "Informe o motivo."));
    }
    if movimento == Movimento::Sangria && centavos > totais(banco, &caixa)?.saldo() {
        return Err(Erro::novo("sangria_maior_que_saldo", "A retirada é maior que o dinheiro que deveria estar no caixa."));
    }

    fila::enfileirar_no_caixa(
        banco,
        tipo,
        operador.id,
        json!({ "valor": reais(centavos), "motivo": motivo }),
        Some(&caixa.operacao_id),
        None,
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct Fechamento {
    /// `None` na conferência cega: quem fechou não vê; fica no relatório do sistema.
    pub esperado: Option<String>,
    pub contado: String,
    /// Contado menos esperado: negativo é falta, positivo é sobra. `None` na conferência cega.
    pub diferenca: Option<String>,
}

/// Fecha o caixa: grava `caixa.fechar` na fila e libera o computador para uma nova abertura.
pub fn fechar(
    banco: &Banco,
    operador: &Pessoa,
    administrador: bool,
    valor_contado: &str,
    motivo: Option<&str>,
) -> Resultado<Fechamento> {
    let operacao = configuracao::ler(banco)?.operacao;
    let caixa = caixa_do_operador(banco, operador, administrador)?;

    let contado = escalado(valor_contado, 2)
        .ok_or_else(|| Erro::novo("valor_invalido", "Informe o dinheiro contado em reais, por exemplo 350 ou 350,50."))?;
    let esperado = totais(banco, &caixa)?.saldo();
    let diferenca = contado - esperado;
    let motivo = texto_ou_nada(motivo);
    // Na conferência cega o operador não sabe se há diferença: a observação é sempre opcional.
    if !operacao.conferencia_cega && operacao.exigir_justificativa_diferenca && diferenca != 0 && motivo.is_none() {
        return Err(Erro::novo(
            "justificativa_obrigatoria",
            "O dinheiro contado não bate com o esperado. Informe o motivo da diferença.",
        ));
    }

    fila::enfileirar_no_caixa(
        banco,
        "caixa.fechar",
        operador.id,
        json!({ "valor_contado": reais(contado), "motivo": motivo }),
        Some(&caixa.operacao_id),
        None,
    )?;
    banco.apagar(CHAVE)?;

    let visivel = |valor| (!operacao.conferencia_cega).then(|| reais_com_sinal(valor));
    Ok(Fechamento { esperado: visivel(esperado), contado: reais(contado), diferenca: visivel(diferenca) })
}
