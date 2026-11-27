//! Caixa do PDV: um por computador. Quem entra no terminal continua o caixa aberto; sair do login não o fecha.

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    api::Pessoa,
    banco::Banco,
    configuracao::{self, Turno},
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
