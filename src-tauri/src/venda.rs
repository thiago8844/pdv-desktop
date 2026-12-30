//! Venda no balcão. Busca no catálogo local, refaz todas as contas aqui (a tela só mostra) e grava a venda na fila,
//! no formato que o servidor confere ao centavo (`docs/api-pdv/README.md`, `venda.registrar`).
//! Dinheiro e quantidade são inteiros: preço em 1/100.000 de real, quantidade em milésimos, total em centavos.

use chrono::{Datelike, Days, Local, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    api::Pessoa,
    banco::Banco,
    caixa,
    configuracao::{self, Operacao},
    dinheiro::{dividir, escalado, reais},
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
    /// Saldo de estoque informado pelo servidor na última sincronização. Só informativo; `None` sem estoque próprio.
    pub saldo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ItemDeEntrada {
    pub id: i64,
    pub quantidade: String,
    /// Só vale quando o produto não tem preço ou o PDV permite alterar o preço.
    pub valor_unitario: Option<String>,
    /// Desconto neste item: reais ("5,00") ou percentual ("10%").
    #[serde(default)]
    pub desconto: Option<String>,
}

/// O que o operador logado pode fazer com desconto: a permissão dele e o limite dele, que valem junto com os do PDV.
#[derive(Debug, Clone)]
pub struct Alcada {
    pub aplicar_desconto: bool,
    /// Percentual máximo, em texto ("10" ou "12.5").
    pub desconto_maximo: String,
}

impl Default for Alcada {
    /// Sem permissão de desconto.
    fn default() -> Self {
        Self { aplicar_desconto: false, desconto_maximo: "0".into() }
    }
}

/// Uma forma de pagamento da venda. A venda pode combinar várias.
#[derive(Debug, Deserialize)]
pub struct PagamentoDeEntrada {
    pub forma_id: i64,
    pub condicao_id: i64,
    /// Quanto dos itens esta forma cobre, sem o acréscimo da condição.
    pub valor: String,
    /// AAAA-MM-DD. Só vale para condição parcelada; vazio é daqui a um mês.
    #[serde(default)]
    pub primeiro_vencimento: Option<String>,
    /// Intervalo entre as parcelas, como no servidor ("P1M"). Só vale para condição parcelada; vazio é mensal.
    #[serde(default)]
    pub periodicidade: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EntradaDeVenda {
    pub itens: Vec<ItemDeEntrada>,
    pub pagamentos: Vec<PagamentoDeEntrada>,
    /// Dinheiro que o cliente entregou. Vazio quando recebe o valor exato, e sem uso se nada é pago em dinheiro.
    #[serde(default)]
    pub valor_entregue: Option<String>,
    /// Desconto no total da venda: reais ("5,00") ou percentual ("10%") do que sobra depois dos descontos dos itens.
    #[serde(default)]
    pub desconto: Option<String>,
    /// Vendedor do catálogo, para a comissão.
    #[serde(default)]
    pub vendedor_id: Option<i64>,
    #[serde(default)]
    pub observacao: Option<String>,
    #[serde(default)]
    pub cliente: Option<ClienteDeEntrada>,
}

/// Quem compra: um cliente que o servidor já conhece, ou um cadastrado aqui que ainda está na fila.
#[derive(Debug, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ClienteDeEntrada {
    Existente { id: i64 },
    Novo { operacao_id: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct PagamentoRegistrado {
    pub forma: String,
    /// Com o acréscimo da condição.
    pub valor: String,
    pub parcelas: i64,
    /// `true` quando as parcelas ficam em aberto para receber depois.
    pub a_prazo: bool,
    /// Vencimento e valor de cada parcela: a nota promissória precisa deles.
    pub parcelas_detalhe: Vec<ParcelaRegistrada>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParcelaRegistrada {
    pub numero: i64,
    pub valor: String,
    /// `AAAA-MM-DD`
    pub vencimento: String,
}

/// Uma linha do comprovante: o que foi vendido, com os valores já refeitos.
#[derive(Debug, Clone, Serialize)]
pub struct ItemDoComprovante {
    pub nome: String,
    pub quantidade: String,
    pub unidade: Option<String>,
    pub valor_unitario: String,
    pub desconto: String,
    pub subtotal: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VendaRegistrada {
    pub operacao_id: String,
    /// Número que o operador vê e o suporte usa para achar a venda antes de ela chegar ao servidor.
    pub numero_local: i64,
    /// Quando a venda aconteceu, no formato da fila.
    pub ocorrido_em: String,
    pub itens: Vec<ItemDoComprovante>,
    /// Soma dos itens antes dos descontos.
    pub bruto: String,
    /// Descontos dos itens mais o do total.
    pub descontos: String,
    /// Acréscimos das condições de pagamento.
    pub acrescimos: String,
    pub vendedor: Option<String>,
    pub observacao: Option<String>,
    pub total: String,
    pub pagamentos: Vec<PagamentoRegistrado>,
    /// Só quando parte da venda é paga em dinheiro.
    pub entregue: Option<String>,
    pub troco: Option<String>,
}

/// Contas dos pagamentos para a tela mostrar enquanto o operador escolhe. Quem decide é `registrar`.
#[derive(Debug, Clone, Serialize)]
pub struct Previa {
    /// Soma dos itens antes de qualquer desconto.
    pub bruto: String,
    /// Descontos dos itens mais o do total.
    pub descontos: String,
    /// O que os itens valem depois dos descontos: o que as formas de pagamento precisam cobrir.
    pub total_itens: String,
    pub acrescimos: String,
    /// O que o cliente paga: itens mais acréscimos.
    pub total: String,
    /// O que falta cobrir dos itens (negativo se passou).
    pub restante: String,
    /// Quanto da venda é pago em dinheiro, com acréscimo: a base do troco.
    pub dinheiro: String,
    pub a_prazo: String,
    /// Cada forma com as parcelas que a venda vai gerar, na ordem escolhida.
    pub pagamentos: Vec<PagamentoRegistrado>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Vendedor {
    pub id: i64,
    pub nome: String,
}

/// Vendedores do catálogo local, em ordem de nome.
pub fn vendedores(banco: &Banco) -> Resultado<Vec<Vendedor>> {
    banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT id, json_extract(dados, '$.nome') FROM catalogo WHERE tipo = 'vendedor' ORDER BY lower(json_extract(dados, '$.nome')), id",
        )?;
        consulta
            .query_map([], |linha| {
                Ok(Vendedor { id: linha.get(0)?, nome: linha.get::<_, Option<String>>(1)?.unwrap_or_default() })
            })?
            .collect()
    })
}

const MAXIMO_DA_OBSERVACAO: usize = 255;

#[derive(Debug, Clone, Serialize)]
pub struct Condicao {
    pub id: i64,
    pub grupo: String,
    pub parcelas: i64,
    /// Fica em aberto para receber depois: parcelado, ou boleto (e crediário) mesmo em uma vez.
    pub a_prazo: bool,
    /// Percentuais em texto, como no catálogo.
    pub taxa: String,
    pub acrescimo: String,
    #[serde(skip)]
    taxa_centesimos: i64,
    #[serde(skip)]
    acrescimo_centesimos: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Forma {
    pub id: i64,
    pub nome: String,
    pub tipo: String,
    pub condicoes: Vec<Condicao>,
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
        saldo: None,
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

    let linhas: Vec<(i64, String, Option<String>)> = banco.com(|conexao| {
        let mut consulta = conexao.prepare(
            "SELECT c.id, c.dados, s.saldo FROM catalogo c LEFT JOIN saldo s ON s.id = c.id
             WHERE c.tipo = 'produto'
               AND (json_extract(c.dados, '$.codigo_barras') = ?1
                    OR json_extract(c.dados, '$.codigo') = ?1
                    OR lower(json_extract(c.dados, '$.nome')) LIKE ?2 ESCAPE '\\')
             ORDER BY (json_extract(c.dados, '$.codigo_barras') = ?1 OR json_extract(c.dados, '$.codigo') = ?1) DESC,
                      lower(json_extract(c.dados, '$.nome'))
             LIMIT ?3",
        )?;
        let linhas = consulta.query_map((termo, &parte, MAXIMO_DE_RESULTADOS), |linha| {
            Ok((linha.get(0)?, linha.get(1)?, linha.get(2)?))
        })?;
        linhas.collect()
    })?;

    linhas
        .into_iter()
        .map(|(id, dados, saldo)| {
            let mut produto = produto_de(id, &serde_json::from_str(&dados)?);
            produto.saldo = saldo;
            Ok(produto)
        })
        .collect()
}

/// Formas que o balcão sabe receber. Boleto (inclui o crediário) entra como parcelas em aberto, como no PDV web. Cheque
/// precisa de registro próprio e fica de fora.
const TIPOS_ACEITOS: [&str; 5] = ["DINHEIRO", "CARTÃO", "CARTÃO DÉBITO", "PIX", "BOLETO"];

/// Formas de pagamento do catálogo local, só com as condições que este PDV pode usar: parcelar (deixar parcelas em
/// aberto) exige a configuração de venda a prazo, e formas somente à vista só têm a condição de uma parcela.
pub fn formas(banco: &Banco) -> Resultado<Vec<Forma>> {
    let permitir_prazo = configuracao::ler(banco)?.operacao.permitir_venda_prazo;
    let linhas: Vec<(i64, String)> = banco.com(|conexao| {
        let mut consulta =
            conexao.prepare("SELECT id, dados FROM catalogo WHERE tipo = 'forma_pagamento' ORDER BY id")?;
        consulta
            .query_map([], |linha| Ok((linha.get(0)?, linha.get(1)?)))?
            .collect()
    })?;

    let mut formas = Vec::new();
    for (id, dados) in linhas {
        let dados: Value = serde_json::from_str(&dados)?;
        let tipo = dados["tipo"].as_str().unwrap_or_default();
        if !TIPOS_ACEITOS.contains(&tipo) {
            continue;
        }
        let somente_avista = dados["somente_avista"].as_bool().unwrap_or(false);
        let mut condicoes = Vec::new();
        for condicao in dados["parcelamentos"].as_array().into_iter().flatten() {
            let (Some(id), Some(parcelas)) = (condicao["id"].as_i64(), condicao["numero_parcelas"].as_i64()) else {
                continue;
            };
            let taxa = condicao["taxa"].as_str().unwrap_or("0");
            let acrescimo = condicao["acrescimo"].as_str().unwrap_or("0");
            let (Some(taxa_centesimos), Some(acrescimo_centesimos)) = (escalado(taxa, 2), escalado(acrescimo, 2))
            else {
                continue;
            };
            // Boleto só entra como recebido na hora se o cadastro diz que a forma é somente à vista (como no PDV web).
            let a_prazo = parcelas > 1 || (tipo == "BOLETO" && !somente_avista);
            if parcelas < 1 || (parcelas > 1 && somente_avista) || (a_prazo && !permitir_prazo) {
                continue;
            }
            condicoes.push(Condicao {
                id,
                grupo: condicao["grupo"].as_str().unwrap_or_default().to_string(),
                parcelas,
                a_prazo,
                taxa: taxa.to_string(),
                acrescimo: acrescimo.to_string(),
                taxa_centesimos,
                acrescimo_centesimos,
            });
        }
        // Agrupa por bandeira (o `grupo` do cadastro), e dentro dela por número de parcelas.
        condicoes.sort_by(|a, b| (&a.grupo, a.parcelas, a.id).cmp(&(&b.grupo, b.parcelas, b.id)));
        if !condicoes.is_empty() {
            formas.push(Forma {
                id,
                nome: dados["nome"].as_str().unwrap_or_default().to_string(),
                tipo: tipo.to_string(),
                condicoes,
            });
        }
    }
    Ok(formas)
}

struct Itens {
    json: Vec<Value>,
    /// Soma de `quantidade × preço` antes dos descontos.
    bruto: i64,
    /// Descontos dos itens mais o do total.
    descontos: i64,
    /// Desconto no total da venda (`desconto_adicional`).
    adicional: i64,
    /// Itens depois de todos os descontos.
    total: i64,
    resumo: Vec<ItemDoComprovante>,
}

/// Lê um desconto em reais ("5,00") ou percentual ("10%") sobre `base` (centavos). Vazio é sem desconto.
fn desconto_de(texto: Option<&str>, base: i64, onde: &str) -> Resultado<i64> {
    let Some(texto) = texto.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(0) };
    let invalido = || {
        Erro::novo(
            "desconto_invalido",
            format!("Desconto inválido em {onde}. Use reais (5,00) ou percentual (10%)."),
        )
    };
    let valor = match texto.strip_suffix('%') {
        Some(percentual) => {
            let percentual = escalado(percentual.trim(), 2).filter(|&p| p <= 10_000).ok_or_else(invalido)?;
            dividir(base as i128 * percentual as i128, 10_000)
        }
        None => escalado(texto, 2).ok_or_else(invalido)?,
    };
    if valor > 0 && valor >= base {
        return Err(Erro::novo("desconto_invalido", format!("O desconto de {onde} precisa ser menor que o valor.")));
    }
    Ok(valor)
}

/// Confere cada item contra o catálogo e as regras de preço, e refaz subtotal e total em centavos.
fn conferir_itens(
    banco: &Banco,
    configuracao: &Operacao,
    alcada: &Alcada,
    entrada: &[ItemDeEntrada],
    desconto_do_total: Option<&str>,
) -> Resultado<Itens> {
    if entrada.is_empty() {
        return Err(Erro::novo("carrinho_vazio", "Inclua ao menos um produto."));
    }
    if entrada.len() > MAXIMO_ITENS {
        return Err(Erro::novo("itens_demais", format!("A venda aceita até {MAXIMO_ITENS} itens.")));
    }

    let mut json = Vec::new();
    let mut resumo = Vec::new();
    let mut total: i64 = 0;
    let mut descontos: i64 = 0;
    let mut bruto_e8: i128 = 0;
    let mut vistos = Vec::new();

    for item in entrada {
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
        let bruto_do_item = dividir(produto_e8, 1_000_000);
        let desconto = desconto_de(item.desconto.as_deref(), bruto_do_item, nome)?;
        let subtotal = bruto_do_item - desconto;
        bruto_e8 += produto_e8;
        descontos += desconto;
        total += subtotal;
        resumo.push(ItemDoComprovante {
            nome: produto.nome.clone(),
            quantidade: format!("{}.{:03}", quantidade / 1000, quantidade % 1000),
            unidade: produto.unidade.clone(),
            valor_unitario: preco_texto.clone(),
            desconto: reais(desconto),
            subtotal: reais(subtotal),
        });
        json.push(json!({
            "id": item.id,
            "quantidade": format!("{}.{:03}", quantidade / 1000, quantidade % 1000),
            "valor_unitario": preco_texto,
            "desconto": reais(desconto),
            "acrescimo": false,
            "subtotal": reais(subtotal),
        }));
    }
    if total <= 0 {
        return Err(Erro::novo("total_zerado", "O total da venda precisa ser maior que zero."));
    }
    let adicional = desconto_de(desconto_do_total, total, "toda a venda")?;
    descontos += adicional;
    let bruto = dividir(bruto_e8, 1_000_000);

    // Os limites valem para o desconto todo (itens e total) sobre o valor bruto: o menor entre o PDV e o operador.
    if descontos > 0 {
        if !configuracao.permitir_desconto || !alcada.aplicar_desconto {
            return Err(Erro::novo("desconto_proibido", "Você não pode dar desconto neste PDV."));
        }
        let limite = |texto: &str| escalado(texto, 2).unwrap_or(0);
        let maximo = limite(&configuracao.desconto_maximo_percentual).min(limite(&alcada.desconto_maximo));
        if descontos as i128 * 10_000 > maximo as i128 * bruto as i128 {
            return Err(Erro::novo(
                "desconto_acima_do_limite",
                format!("O desconto passa do limite de {}%.", reais(maximo).replace('.', ",")),
            ));
        }
    }
    Ok(Itens { json, bruto, descontos, adicional, total: total - adicional, resumo })
}

struct Cobranca {
    json: Value,
    forma: String,
    parcelas: i64,
    base: i64,
    /// Base mais o acréscimo da condição.
    total: i64,
    /// Parte já recebida: tudo nas formas à vista, nada nas parcelas em aberto.
    recebido: i64,
    dinheiro: bool,
    detalhe: Vec<ParcelaRegistrada>,
}

impl Cobranca {
    fn a_prazo(&self) -> bool {
        self.recebido < self.total
    }

    fn registrado(&self) -> PagamentoRegistrado {
        PagamentoRegistrado {
            forma: self.forma.clone(),
            valor: reais(self.total),
            parcelas: self.parcelas,
            a_prazo: self.a_prazo(),
            parcelas_detalhe: self.detalhe.clone(),
        }
    }
}

/// Intervalos entre parcelas que o servidor aceita: (meses, dias) somados a cada parcela.
fn intervalo(periodicidade: &str) -> Option<(u32, u64)> {
    match periodicidade {
        "P7D" => Some((0, 7)),
        "P15D" => Some((0, 15)),
        "P1M" => Some((1, 0)),
        "P2M" => Some((2, 0)),
        "P3M" => Some((3, 0)),
        "P6M" => Some((6, 0)),
        "P12M" => Some((12, 0)),
        _ => None,
    }
}

/// Uma forma de pagamento no formato do servidor. À vista entra paga hoje; a prazo (mais de uma parcela, ou boleto) as parcelas ficam em aberto, a primeira no mês seguinte e as outras de mês em mês, a menos que o operador
/// escolha outro primeiro vencimento ou intervalo. Os valores nunca são escolhidos: o que sobra da divisão em centavos vai para a última parcela.
fn cobrar(formas: &[Forma], pagamento: &PagamentoDeEntrada, hoje: NaiveDate) -> Resultado<Cobranca> {
    let forma = formas
        .iter()
        .find(|forma| forma.id == pagamento.forma_id)
        .ok_or_else(|| Erro::novo("forma_indisponivel", "Uma das formas de pagamento não está disponível."))?;
    let condicao = forma
        .condicoes
        .iter()
        .find(|condicao| condicao.id == pagamento.condicao_id)
        .ok_or_else(|| Erro::novo("condicao_indisponivel", format!("A condição escolhida em {} não está disponível.", forma.nome)))?;

    let base = escalado(&pagamento.valor, 2)
        .filter(|&valor| valor > 0)
        .ok_or_else(|| Erro::novo("valor_invalido", format!("Informe o valor de {} em reais, maior que zero.", forma.nome)))?;
    let total = base + dividir(base as i128 * condicao.acrescimo_centesimos as i128, 10_000);

    let quantidade = condicao.parcelas;
    let a_vista = !condicao.a_prazo;
    let preenchido = |texto: &Option<String>| texto.as_deref().map(str::trim).filter(|t| !t.is_empty() && !a_vista).map(str::to_string);
    let periodicidade = preenchido(&pagamento.periodicidade).unwrap_or_else(|| "P1M".to_string());
    let (meses, dias) = intervalo(&periodicidade)
        .ok_or_else(|| Erro::novo("intervalo_invalido", format!("Escolha um intervalo válido para as parcelas em {}.", forma.nome)))?;
    let primeira = match preenchido(&pagamento.primeiro_vencimento) {
        Some(texto) => NaiveDate::parse_from_str(&texto, "%Y-%m-%d")
            .ok()
            .filter(|data| *data >= hoje && data.year() <= 9999)
            .ok_or_else(|| Erro::novo("vencimento_invalido", format!("O 1º vencimento em {} não pode ser antes de hoje.", forma.nome)))?,
        None if a_vista => hoje,
        None => hoje.checked_add_months(Months::new(1)).unwrap_or(hoje),
    };
    let mut parcelas = Vec::new();
    let mut detalhe = Vec::new();
    for indice in 0..quantidade {
        let mut valor = total / quantidade;
        if indice == quantidade - 1 {
            valor += total % quantidade;
        }
        let receber = valor - dividir(valor as i128 * condicao.taxa_centesimos as i128, 10_000);
        // Sempre a partir da primeira: um dia 31 não vira 28 para as parcelas seguintes.
        let vencimento = primeira
            .checked_add_months(Months::new(indice as u32 * meses))
            .and_then(|data| data.checked_add_days(Days::new(indice as u64 * dias)))
            .ok_or_else(|| Erro::novo("vencimento_invalido", format!("Confira o 1º vencimento em {}.", forma.nome)))?;
        let mut parcela = json!({
            "numero_parcela": format!("{}/{quantidade}", indice + 1),
            "numero_documento": ulid::Ulid::new().to_string(),
            "valor": reais(valor), "valor_receber": reais(receber),
            "data_vencimento": vencimento.format("%Y-%m-%d").to_string(),
        });
        if a_vista {
            parcela["status"] = json!("QUITADO");
            parcela["valor_pago"] = json!(reais(valor));
            parcela["data_pagamento"] = json!(hoje.format("%Y-%m-%d").to_string());
        } else {
            parcela["status"] = json!("ABERTO");
            parcela["valor_pago"] = Value::Null;
            parcela["data_pagamento"] = Value::Null;
        }
        detalhe.push(ParcelaRegistrada { numero: indice + 1, valor: reais(valor), vencimento: vencimento.format("%Y-%m-%d").to_string() });
        parcelas.push(parcela);
    }

    Ok(Cobranca {
        json: json!({
            "codigo_identificacao": ulid::Ulid::new().to_string(),
            "forma_pagamento_id": forma.id,
            "parcelamento_id": condicao.id,
            "valor_base": reais(base), "valor_total": reais(total),
            "dia_vencimento": primeira.day().min(30), "periodicidade": periodicidade,
            "modalidade": if a_vista { "avista" } else { "parcelado" },
            "parcelas": parcelas,
        }),
        forma: forma.nome.clone(),
        parcelas: quantidade,
        base,
        total,
        recebido: if a_vista { total } else { 0 },
        dinheiro: forma.tipo == "DINHEIRO",
        detalhe,
    })
}

struct Cobrancas {
    lista: Vec<Cobranca>,
    base: i64,
    total: i64,
    dinheiro: i64,
    a_prazo: i64,
}

fn cobrar_todas(banco: &Banco, pagamentos: &[PagamentoDeEntrada]) -> Resultado<Cobrancas> {
    if pagamentos.is_empty() {
        return Err(Erro::novo("sem_pagamento", "Escolha ao menos uma forma de pagamento."));
    }
    if pagamentos.len() > 20 {
        return Err(Erro::novo("pagamentos_demais", "A venda aceita até 20 formas de pagamento."));
    }
    let formas = formas(banco)?;
    let hoje = Local::now().date_naive();
    let lista = pagamentos
        .iter()
        .map(|pagamento| cobrar(&formas, pagamento, hoje))
        .collect::<Resultado<Vec<_>>>()?;
    Ok(Cobrancas {
        base: lista.iter().map(|c| c.base).sum(),
        total: lista.iter().map(|c| c.total).sum(),
        dinheiro: lista.iter().filter(|c| c.dinheiro).map(|c| c.recebido).sum(),
        a_prazo: lista.iter().map(|c| c.total - c.recebido).sum(),
        lista,
    })
}

/// Valor bruto, descontos e o que sobra para cobrir, antes de escolher as formas de pagamento.
#[derive(Debug, Clone, Serialize)]
pub struct TotaisDosItens {
    pub bruto: String,
    pub descontos: String,
    pub liquido: String,
}

pub fn totais_dos_itens(
    banco: &Banco,
    alcada: &Alcada,
    itens: &[ItemDeEntrada],
    desconto: Option<&str>,
) -> Resultado<TotaisDosItens> {
    let configuracao = configuracao::ler(banco)?.operacao;
    let itens = conferir_itens(banco, &configuracao, alcada, itens, desconto)?;
    Ok(TotaisDosItens { bruto: reais(itens.bruto), descontos: reais(itens.descontos), liquido: reais(itens.total) })
}

/// Total com acréscimos, o que falta cobrir e a parte em dinheiro, para a tela acompanhar a escolha das formas.
pub fn previa(banco: &Banco, alcada: &Alcada, entrada: &EntradaDeVenda) -> Resultado<Previa> {
    let configuracao = configuracao::ler(banco)?.operacao;
    let itens = conferir_itens(banco, &configuracao, alcada, &entrada.itens, entrada.desconto.as_deref())?;
    let cobrancas = cobrar_todas(banco, &entrada.pagamentos)?;
    Ok(Previa {
        bruto: reais(itens.bruto),
        descontos: reais(itens.descontos),
        total_itens: reais(itens.total),
        acrescimos: reais(cobrancas.total - cobrancas.base),
        total: reais(itens.total + cobrancas.total - cobrancas.base),
        restante: reais(itens.total - cobrancas.base),
        dinheiro: reais(cobrancas.dinheiro),
        a_prazo: reais(cobrancas.a_prazo),
        pagamentos: cobrancas.lista.iter().map(Cobranca::registrado).collect(),
    })
}

/// O cliente no formato do servidor: `cliente_id` para quem ele já conhece, ou `cliente_operacao` para o que foi
/// cadastrado aqui e ainda está na fila (a venda passa a depender desse cadastro).
fn cliente_da_venda(banco: &Banco, cliente: Option<&ClienteDeEntrada>) -> Resultado<(Option<i64>, Option<String>)> {
    match cliente {
        None => Ok((None, None)),
        Some(ClienteDeEntrada::Existente { id }) => Ok((Some(*id), None)),
        Some(ClienteDeEntrada::Novo { operacao_id }) => {
            use rusqlite::OptionalExtension;
            let cadastro: Option<(String, String)> = banco.com(|conexao| {
                conexao
                    .query_row(
                        "SELECT json_extract(operacao, '$.tipo'), situacao FROM fila WHERE id = ?1",
                        [operacao_id],
                        |linha| Ok((linha.get(0)?, linha.get(1)?)),
                    )
                    .optional()
            })?;
            match cadastro {
                Some((tipo, situacao)) if tipo == "cliente.registrar" && situacao != "recusada" => {
                    Ok((None, Some(operacao_id.clone())))
                }
                Some((tipo, _)) if tipo == "cliente.registrar" => Err(Erro::novo(
                    "cliente_recusado",
                    "O servidor recusou o cadastro deste cliente. Cadastre-o de novo ou escolha outro.",
                )),
                _ => Err(Erro::novo("cliente_inexistente", "O cadastro do cliente não foi encontrado. Escolha o cliente de novo.")),
            }
        }
    }
}

/// Registra a venda: confere tudo, grava na fila numa só operação e devolve o recibo.
pub fn registrar(banco: &Banco, operador: &Pessoa, alcada: &Alcada, entrada: &EntradaDeVenda) -> Resultado<VendaRegistrada> {
    let configuracao = configuracao::ler(banco)?.operacao;

    if configuracao.exigir_cliente && entrada.cliente.is_none() {
        return Err(Erro::novo("cliente_obrigatorio", "Identifique o cliente: este PDV exige o cliente em toda venda."));
    }
    let (cliente_id, cliente_operacao) = cliente_da_venda(banco, entrada.cliente.as_ref())?;
    if let Some(id) = entrada.vendedor_id {
        if !vendedores(banco)?.iter().any(|vendedor| vendedor.id == id) {
            return Err(Erro::novo("vendedor_inexistente", "O vendedor escolhido não está no catálogo."));
        }
    }
    let observacao = entrada.observacao.as_deref().map(str::trim).filter(|t| !t.is_empty());
    if observacao.is_some_and(|texto| texto.chars().count() > MAXIMO_DA_OBSERVACAO) {
        return Err(Erro::novo("observacao_longa", format!("A observação aceita até {MAXIMO_DA_OBSERVACAO} caracteres.")));
    }
    let caixa = caixa::atual(banco)?;
    if configuracao.controlar_caixa && caixa.is_none() {
        return Err(Erro::novo("caixa_fechado", "Abra o caixa antes de vender."));
    }
    let itens = conferir_itens(banco, &configuracao, alcada, &entrada.itens, entrada.desconto.as_deref())?;
    let cobrancas = cobrar_todas(banco, &entrada.pagamentos)?;

    if cobrancas.base != itens.total {
        return Err(Erro::novo(
            "pagamento_nao_fecha",
            format!(
                "As formas de pagamento somam R$ {} e os itens, R$ {}. Ajuste os valores.",
                reais(cobrancas.base).replace('.', ","),
                reais(itens.total).replace('.', ",")
            ),
        ));
    }
    if cobrancas.a_prazo > 0 {
        // Deixar parcelas em aberto é venda a prazo.
        if configuracao.exigir_cliente_saldo_aberto && entrada.cliente.is_none() {
            return Err(Erro::novo(
                "cliente_obrigatorio",
                "Identifique o cliente: este PDV exige o cliente quando fica saldo em aberto.",
            ));
        }
        if !configuracao.permitir_venda_prazo {
            return Err(Erro::novo("venda_a_prazo_proibida", "Este PDV não permite venda a prazo."));
        }
    }

    // O troco só existe sobre o dinheiro: o que o cliente entregou menos a parte da venda paga em dinheiro.
    let entregue = if cobrancas.dinheiro > 0 {
        let informado = entrada.valor_entregue.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let entregue = match informado {
            None => cobrancas.dinheiro,
            Some(texto) => escalado(texto, 2).ok_or_else(|| {
                Erro::novo("valor_invalido", "Informe o dinheiro recebido em reais, por exemplo 50 ou 50,00.")
            })?,
        };
        if entregue < cobrancas.dinheiro {
            return Err(Erro::novo("valor_insuficiente", "O dinheiro recebido é menor que a parte paga em dinheiro."));
        }
        if !configuracao.permitir_troco && entregue != cobrancas.dinheiro {
            return Err(Erro::novo("troco_proibido", "Este PDV não permite troco: receba o valor exato."));
        }
        Some(entregue)
    } else {
        None
    };

    let acrescimos = cobrancas.total - cobrancas.base;
    let total = reais(itens.total + acrescimos);
    let dados = json!({
        "cliente_id": cliente_id, "cliente_operacao": cliente_operacao, "vendedor_id": entrada.vendedor_id, "observacao": observacao,
        "valor_bruto": reais(itens.bruto), "valor": total,
        "valor_entregue": entregue.map(reais),
        "desconto_adicional": reais(itens.adicional), "acrescimo_adicional": "0",
        "itens": itens.json,
        "pagamentos": cobrancas.lista.iter().map(|c| c.json.clone()).collect::<Vec<_>>(),
    });

    let cursor: Option<String> = banco.ler("catalogo_cursor")?;
    let (operacao_id, numero_local) = fila::enfileirar_dependendo(
        banco,
        "venda.registrar",
        operador.id,
        dados,
        caixa.as_ref().map(|c| c.operacao_id.as_str()),
        cursor.as_deref(),
        cliente_operacao.as_deref().as_slice(),
    )?;

    let ocorrido_em = Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
    let vendedor = match entrada.vendedor_id {
        Some(id) => vendedores(banco)?.into_iter().find(|vendedor| vendedor.id == id).map(|vendedor| vendedor.nome),
        None => None,
    };
    Ok(VendaRegistrada {
        operacao_id,
        numero_local,
        ocorrido_em,
        itens: itens.resumo,
        bruto: reais(itens.bruto),
        descontos: reais(itens.descontos),
        acrescimos: reais(acrescimos),
        vendedor,
        observacao: observacao.map(str::to_string),
        total,
        pagamentos: cobrancas.lista.iter().map(Cobranca::registrado).collect(),
        entregue: entregue.map(reais),
        troco: entregue.map(|entregue| reais(entregue - cobrancas.dinheiro)),
    })
}
