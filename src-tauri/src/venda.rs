//! Venda em dinheiro no balcão. Busca no catálogo local, refaz todas as contas aqui (a tela só mostra) e grava a
//! venda na fila, no formato que o servidor confere ao centavo (`docs/api-pdv/README.md`, `venda.registrar`).
//! Dinheiro e quantidade são inteiros: preço em 1/100.000 de real, quantidade em milésimos, total em centavos.

use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    api::Pessoa,
    banco::Banco,
    caixa, configuracao,
    erro::{Erro, Resultado},
    fila,
};

const MAXIMO_ITENS: usize = 300;
const MAXIMO_DE_RESULTADOS: i64 = 30;

#[derive(Debug, Clone, Serialize)]
pub struct Produto {
    pub id: i64,
    pub nome: String,
    pub codigo: Option<String>,
    pub codigo_barras: Option<String>,
    pub unidade: Option<String>,
    pub estoque_inteiro: bool,
    /// Texto decimal do catálogo; `None` quando o produto não tem preço (só vende se o operador puder informar).
    pub preco: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ItemDeEntrada {
    pub id: i64,
    pub quantidade: String,
    /// Só vale quando o produto não tem preço ou o PDV permite alterar o preço.
    pub valor_unitario: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EntradaDeVenda {
    pub itens: Vec<ItemDeEntrada>,
    /// Dinheiro que o cliente entregou.
    pub valor_entregue: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VendaRegistrada {
    pub operacao_id: String,
    /// Número que o operador vê e o suporte usa para achar a venda antes de ela chegar ao servidor.
    pub numero_local: i64,
    pub total: String,
    pub entregue: String,
    pub troco: String,
}

fn produto_de(id: i64, dados: &Value) -> Produto {
    let texto = |campo: &str| dados[campo].as_str().filter(|t| !t.is_empty()).map(str::to_string);
    Produto {
        id,
        nome: texto("nome").unwrap_or_default(),
        codigo: texto("codigo"),
        codigo_barras: texto("codigo_barras"),
        unidade: texto("unidade"),
        estoque_inteiro: dados["estoque_inteiro"].as_bool().unwrap_or(false),
        preco: texto("preco"),
    }
}

fn do_catalogo(banco: &Banco, id: i64) -> Resultado<Option<Produto>> {
    use rusqlite::OptionalExtension;
    let dados: Option<String> = banco.com(|conexao| {
        conexao
            .query_row(
                "SELECT dados FROM catalogo WHERE tipo = 'produto' AND id = ?1",
                [id],
                |linha| linha.get(0),
            )
            .optional()
    })?;
    Ok(dados
        .map(|texto| serde_json::from_str::<Value>(&texto))
        .transpose()?
        .map(|dados| produto_de(id, &dados)))
}

/// Procura no catálogo local por código de barras, código ou parte do nome. O que bate exato vem primeiro.
pub fn buscar(banco: &Banco, termo: &str) -> Resultado<Vec<Produto>> {
    let termo = termo.trim();
    if termo.is_empty() {
        return Ok(Vec::new());
    }
    let parte = format!(
        "%{}%",
        termo
            .to_lowercase()
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );

    let linhas: Vec<(i64, String)> = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT id, dados FROM catalogo
             WHERE tipo = 'produto'
               AND (json_extract(dados, '$.codigo_barras') = ?1
                    OR json_extract(dados, '$.codigo') = ?1
                    OR lower(json_extract(dados, '$.nome')) LIKE ?2 ESCAPE '\\')
             ORDER BY (json_extract(dados, '$.codigo_barras') = ?1 OR json_extract(dados, '$.codigo') = ?1) DESC,
                      lower(json_extract(dados, '$.nome'))
             LIMIT ?3",
        )?;
        let linhas = consulta.query_map((termo, &parte, MAXIMO_DE_RESULTADOS), |linha| {
            Ok((linha.get(0)?, linha.get(1)?))
        })?;
        linhas.collect()
    })?;

    linhas
        .into_iter()
        .map(|(id, dados)| Ok(produto_de(id, &serde_json::from_str(&dados)?)))
        .collect()
}

/// Lê um número decimal não negativo, com vírgula ou ponto, e devolve-o multiplicado por 10^casas.
/// Recusa mais casas do que as permitidas (zeros à direita são aceitos: o catálogo traz `45.90000`).
fn escalado(texto: &str, casas: u32) -> Option<i64> {
    let limpo = texto.trim().replace(',', ".");
    let (inteiro, fracao) = limpo.split_once('.').unwrap_or((&limpo, ""));
    if (inteiro.is_empty() && fracao.is_empty())
        || !inteiro.chars().chain(fracao.chars()).all(|c| c.is_ascii_digit())
        || inteiro.len() > 9
    {
        return None;
    }
    let casas = casas as usize;
    if fracao.len() > casas && fracao[casas..].chars().any(|c| c != '0') {
        return None;
    }
    let fracao = format!("{:0<casas$}", &fracao[..fracao.len().min(casas)]);
    let inteiro: i64 = if inteiro.is_empty() { 0 } else { inteiro.parse().ok()? };
    let fracao: i64 = if fracao.is_empty() { 0 } else { fracao.parse().ok()? };
    Some(inteiro * 10_i64.pow(casas as u32) + fracao)
}

/// Divisão com arredondamento para o mais próximo (metade para cima), para valores não negativos.
fn dividir(numerador: i128, denominador: i128) -> i64 {
    ((numerador * 2 + denominador) / (2 * denominador)) as i64
}

fn reais(centavos: i64) -> String {
    format!("{}.{:02}", centavos / 100, centavos % 100)
}

/// Forma de pagamento "DINHEIRO" do catálogo e a condição à vista sem acréscimo.
struct Dinheiro {
    forma_id: i64,
    condicao_id: i64,
    /// Taxa da condição em centésimos de por cento (3,50% = 350).
    taxa: i64,
}

fn forma_dinheiro(banco: &Banco) -> Resultado<Dinheiro> {
    let formas: Vec<(i64, String)> = banco.com(|conexao| {
        let mut consulta =
            conexao.prepare("SELECT id, dados FROM catalogo WHERE tipo = 'forma_pagamento' ORDER BY id")?;
        consulta
            .query_map([], |linha| Ok((linha.get(0)?, linha.get(1)?)))?
            .collect()
    })?;

    let sem_forma = || {
        Erro::novo(
            "sem_forma_dinheiro",
            "O catálogo não tem a forma de pagamento Dinheiro à vista. Baixe o catálogo de novo.",
        )
    };
    let mut melhor: Option<Dinheiro> = None;
    for (forma_id, dados) in formas {
        let dados: Value = serde_json::from_str(&dados)?;
        if dados["tipo"].as_str() != Some("DINHEIRO") {
            continue;
        }
        for condicao in dados["parcelamentos"].as_array().into_iter().flatten() {
            let (Some(id), Some(parcelas)) = (condicao["id"].as_i64(), condicao["numero_parcelas"].as_i64())
            else {
                continue;
            };
            let acrescimo = escalado(condicao["acrescimo"].as_str().unwrap_or("0"), 2);
            let taxa = escalado(condicao["taxa"].as_str().unwrap_or("0"), 2);
            let (Some(0), Some(taxa)) = (acrescimo, taxa) else { continue };
            if parcelas != 1 {
                continue;
            }
            if melhor.as_ref().is_none_or(|atual| taxa < atual.taxa) {
                melhor = Some(Dinheiro { forma_id, condicao_id: id, taxa });
            }
        }
    }
    melhor.ok_or_else(sem_forma)
}

/// Registra a venda em dinheiro: confere tudo, grava na fila numa só operação e devolve o recibo.
pub fn registrar(banco: &Banco, operador: &Pessoa, entrada: &EntradaDeVenda) -> Resultado<VendaRegistrada> {
    let configuracao = configuracao::ler(banco)?.operacao;

    if configuracao.exigir_cliente {
        return Err(Erro::novo(
            "cliente_obrigatorio",
            "Este PDV exige o cliente em toda venda, e a escolha do cliente ainda não existe no desktop.",
        ));
    }
    let caixa = caixa::atual(banco)?;
    if configuracao.controlar_caixa && caixa.is_none() {
        return Err(Erro::novo("caixa_fechado", "Abra o caixa antes de vender."));
    }
    if entrada.itens.is_empty() {
        return Err(Erro::novo("carrinho_vazio", "Inclua ao menos um produto."));
    }
    if entrada.itens.len() > MAXIMO_ITENS {
        return Err(Erro::novo("itens_demais", format!("A venda aceita até {MAXIMO_ITENS} itens.")));
    }

    let mut itens = Vec::new();
    let mut total_centavos: i64 = 0;
    let mut bruto_e8: i128 = 0;
    let mut vistos = Vec::new();

    for item in &entrada.itens {
        if vistos.contains(&item.id) {
            return Err(Erro::novo("item_repetido", "Cada produto entra uma vez só: some as quantidades."));
        }
        vistos.push(item.id);

        let produto = do_catalogo(banco, item.id)?
            .ok_or_else(|| Erro::novo("produto_inexistente", "Um dos produtos não está no catálogo."))?;
        let nome = &produto.nome;

        let quantidade = escalado(&item.quantidade, 3)
            .filter(|&q| q > 0 && q < 1_000_000_000)
            .ok_or_else(|| Erro::novo("quantidade_invalida", format!("Quantidade inválida em {nome}.")))?;
        if produto.estoque_inteiro && quantidade % 1000 != 0 {
            return Err(Erro::novo("quantidade_fracionada", format!("{nome} só vende em unidades inteiras.")));
        }

        // O preço do catálogo vale; outro só se o PDV permitir alterar o preço (vale também para produto sem preço).
        let informado = item.valor_unitario.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let texto_do_preco = match (produto.preco.as_deref(), informado) {
            (Some(catalogo), None) => catalogo,
            (Some(catalogo), Some(texto)) if escalado(catalogo, 5) == escalado(texto, 5) => catalogo,
            (_, Some(texto)) if configuracao.permitir_alterar_preco => texto,
            (_, Some(_)) => {
                return Err(Erro::novo("preco_fixo", format!("O preço de {nome} não pode ser alterado.")));
            }
            (None, None) => {
                return Err(Erro::novo("sem_preco", format!("{nome} não tem preço. Informe o preço.")));
            }
        };
        let preco = escalado(texto_do_preco, 5)
            .ok_or_else(|| Erro::novo("preco_invalido", format!("Preço inválido em {nome}.")))?;
        let preco_texto = format!("{}.{:05}", preco / 100_000, preco % 100_000);

        let produto_e8 = quantidade as i128 * preco as i128;
        let subtotal = dividir(produto_e8, 1_000_000);
        bruto_e8 += produto_e8;
        total_centavos += subtotal;
        itens.push(json!({
            "id": item.id,
            "quantidade": format!("{}.{:03}", quantidade / 1000, quantidade % 1000),
            "valor_unitario": preco_texto,
            "desconto": "0",
            "acrescimo": false,
            "subtotal": reais(subtotal),
        }));
    }
    if total_centavos <= 0 {
        return Err(Erro::novo("total_zerado", "O total da venda precisa ser maior que zero."));
    }
    let bruto = dividir(bruto_e8, 1_000_000);

    let entregue = escalado(&entrada.valor_entregue, 2)
        .ok_or_else(|| Erro::novo("valor_invalido", "Informe o dinheiro recebido em reais, por exemplo 50 ou 50,00."))?;
    if entregue < total_centavos {
        return Err(Erro::novo("valor_insuficiente", "O dinheiro recebido é menor que o total da venda."));
    }
    if !configuracao.permitir_troco && entregue != total_centavos {
        return Err(Erro::novo("troco_proibido", "Este PDV não permite troco: receba o valor exato."));
    }

    let dinheiro = forma_dinheiro(banco)?;
    let receber = total_centavos - dividir(total_centavos as i128 * dinheiro.taxa as i128, 10_000);
    let hoje = Local::now();
    let data = hoje.format("%Y-%m-%d").to_string();
    let total = reais(total_centavos);
    let dados = json!({
        "cliente_id": null, "cliente_operacao": null, "vendedor_id": null, "observacao": null,
        "valor_bruto": reais(bruto), "valor": total, "valor_entregue": reais(entregue),
        "desconto_adicional": "0", "acrescimo_adicional": "0",
        "itens": itens,
        "pagamentos": [{
            "codigo_identificacao": ulid::Ulid::new().to_string(),
            "forma_pagamento_id": dinheiro.forma_id,
            "parcelamento_id": dinheiro.condicao_id,
            "valor_base": total, "valor_total": total,
            "dia_vencimento": hoje.day(), "periodicidade": "P1M", "modalidade": "avista",
            "parcelas": [{
                "numero_parcela": "1/1", "numero_documento": ulid::Ulid::new().to_string(),
                "valor": total, "valor_receber": reais(receber),
                "data_vencimento": data, "status": "QUITADO", "valor_pago": total, "data_pagamento": data,
            }],
        }],
    });

    let cursor: Option<String> = banco.ler("catalogo_cursor")?;
    let (operacao_id, numero_local) = fila::enfileirar_no_caixa(
        banco,
        "venda.registrar",
        operador.id,
        dados,
        caixa.as_ref().map(|c| c.operacao_id.as_str()),
        cursor.as_deref(),
    )?;

    Ok(VendaRegistrada {
        operacao_id,
        numero_local,
        total,
        entregue: reais(entregue),
        troco: reais(entregue - total_centavos),
    })
}
