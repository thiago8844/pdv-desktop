//! Configurações do PDV deste computador. Espelham as do PDV web (Configurações > PDV) e ficam só aqui: uma alteração
//! feita no desktop não sobe para o web, e vice-versa. Quem altera é o gerente, conferido no núcleo.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::erro::{Erro, Resultado};

pub const CHAVE: &str = "configuracao_pdv";
const DADOS_DO_TERMINAL: &str = "dados_do_terminal";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Comprovante {
    Desativado,
    Clique,
    Automatica,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NotaPromissoria {
    Desativado,
    Clique,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PoliticaNfce {
    #[serde(rename = "nfc_nao")]
    Nao,
    #[serde(rename = "nfc_perguntar")]
    Perguntar,
    #[serde(rename = "nfc_automatica")]
    Automatica,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModoBusca {
    Autocomplete,
    Memoria,
    Pesquisa,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turno {
    pub nome: String,
    /// `HH:MM`
    pub inicio: String,
    pub fim: String,
}

/// O caixa deste computador. O código vem do cadastro e não muda aqui.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caixa {
    pub codigo: String,
    pub nome: String,
    pub centro_custo_id: Option<u64>,
    /// Série e número da NFC-e deste caixa. Ainda não usados na emissão: a série segue a da empresa.
    pub serie_nfce: Option<u32>,
    pub numero_nfce: Option<u32>,
}

/// Regras de operação. Mesmos nomes do PDV web (`operacao` em `configuracao_pdv`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Operacao {
    pub modo_busca: ModoBusca,
    pub validar_estoque: bool,
    pub controlar_caixa: bool,
    pub turnos_habilitados: bool,
    pub turnos: Vec<Turno>,
    pub permitir_sangria: bool,
    pub permitir_suprimento: bool,
    pub exigir_motivo_movimentacao: bool,
    pub conferencia_cega: bool,
    pub exigir_justificativa_diferenca: bool,
    /// Texto decimal; `None` desliga o alerta.
    #[serde(deserialize_with = "texto_ou_numero_opcional")]
    pub alerta_saldo_maximo: Option<String>,
    pub exigir_cliente: bool,
    pub exigir_cliente_saldo_aberto: bool,
    pub permitir_venda_prazo: bool,
    pub permitir_alterar_preco: bool,
    pub permitir_desconto: bool,
    #[serde(deserialize_with = "texto_ou_numero")]
    pub desconto_maximo_percentual: String,
    pub permitir_troco: bool,
    pub permitir_cupons_espera: bool,
    pub operador_pode_cancelar: bool,
}

impl Default for Operacao {
    fn default() -> Self {
        Self {
            modo_busca: ModoBusca::Autocomplete,
            validar_estoque: true,
            controlar_caixa: true,
            turnos_habilitados: false,
            turnos: vec![
                Turno {
                    nome: "Manhã".into(),
                    inicio: "08:00".into(),
                    fim: "12:00".into(),
                },
                Turno {
                    nome: "Tarde".into(),
                    inicio: "12:00".into(),
                    fim: "18:00".into(),
                },
            ],
            permitir_sangria: true,
            permitir_suprimento: true,
            exigir_motivo_movimentacao: true,
            conferencia_cega: false,
            exigir_justificativa_diferenca: true,
            alerta_saldo_maximo: None,
            exigir_cliente: false,
            exigir_cliente_saldo_aberto: false,
            permitir_venda_prazo: true,
            permitir_alterar_preco: true,
            permitir_desconto: true,
            desconto_maximo_percentual: "100".into(),
            permitir_troco: true,
            permitir_cupons_espera: true,
            operador_pode_cancelar: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfiguracaoPdv {
    pub centro_custo_id: Option<u64>,
    /// Plano de contas de entrada que recebe as vendas deste computador.
    pub plano_contas_id: Option<u64>,
    pub comprovante: Comprovante,
    pub nota_promissoria: NotaPromissoria,
    pub nfce: PoliticaNfce,
    pub caixa: Caixa,
    pub operacao: Operacao,
}

fn texto_ou_numero<'de, D: Deserializer<'de>>(entrada: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(entrada)? {
        Value::String(texto) => texto,
        Value::Number(numero) => numero.to_string(),
        _ => "0".into(),
    })
}

fn texto_ou_numero_opcional<'de, D: Deserializer<'de>>(
    entrada: D,
) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(entrada)? {
        Value::String(texto) if !texto.is_empty() => Some(texto),
        Value::Number(numero) => Some(numero.to_string()),
        _ => None,
    })
}

fn invalida(mensagem: impl Into<String>) -> Erro {
    Erro::novo("configuracao_invalida", mensagem)
}

/// `HH:MM` com horas de 00 a 23 e minutos de 00 a 59.
fn horario(texto: &str) -> Option<u32> {
    let (hora, minuto) = texto.split_once(':')?;
    if hora.len() != 2
        || minuto.len() != 2
        || !hora
            .bytes()
            .chain(minuto.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let (hora, minuto): (u32, u32) = (hora.parse().ok()?, minuto.parse().ok()?);
    (hora < 24 && minuto < 60).then_some(hora * 60 + minuto)
}

fn percentual_valido(texto: &str) -> bool {
    texto
        .parse::<f64>()
        .is_ok_and(|valor| (0.0..=100.0).contains(&valor))
}

impl ConfiguracaoPdv {
    /// Confere o que o PDV não pode operar sem. Mesmas regras do formulário web.
    pub fn validar(&self) -> Resultado<()> {
        if self.centro_custo_id.is_none() {
            return Err(invalida("Escolha o centro de custo do PDV."));
        }
        if self.plano_contas_id.is_none() {
            return Err(invalida("Escolha o plano de contas das vendas."));
        }

        let nome = self.caixa.nome.trim();
        if nome.is_empty() || nome.chars().count() > 100 {
            return Err(invalida("O nome do caixa deve ter de 1 a 100 caracteres."));
        }
        if self
            .caixa
            .serie_nfce
            .is_some_and(|serie| !(1..=999).contains(&serie))
        {
            return Err(invalida("A série da NFC-e deve estar entre 1 e 999."));
        }
        if self
            .caixa
            .numero_nfce
            .is_some_and(|numero| !(1..=999_999_999).contains(&numero))
        {
            return Err(invalida(
                "O número da NFC-e deve estar entre 1 e 999999999.",
            ));
        }

        let operacao = &self.operacao;
        if !percentual_valido(&operacao.desconto_maximo_percentual) {
            return Err(invalida("O limite de desconto deve estar entre 0 e 100%."));
        }
        if let Some(alerta) = &operacao.alerta_saldo_maximo {
            let valor: f64 = alerta
                .parse()
                .map_err(|_| invalida("O alerta de saldo máximo precisa ser um valor."))?;
            if valor <= 0.0 || valor > 999_999_999.99 {
                return Err(invalida(
                    "O alerta de saldo máximo deve ser maior que zero.",
                ));
            }
        }
        if operacao.turnos_habilitados {
            if !operacao.controlar_caixa {
                return Err(invalida("Ative o controle de caixa para usar turnos."));
            }
            if operacao.turnos.is_empty() {
                return Err(invalida("Cadastre ao menos um turno."));
            }
        }

        let mut nomes = Vec::new();
        for turno in &operacao.turnos {
            let nome = turno.nome.trim();
            if nome.is_empty() || nome.chars().count() > 100 {
                return Err(invalida(
                    "Cada turno precisa de um nome com até 100 caracteres.",
                ));
            }
            if nomes.contains(&nome) {
                return Err(invalida(format!("Há mais de um turno chamado \"{nome}\".")));
            }
            nomes.push(nome);
            match (horario(&turno.inicio), horario(&turno.fim)) {
                (Some(inicio), Some(fim)) if inicio != fim => {}
                (Some(_), Some(_)) => {
                    return Err(invalida(format!(
                        "O turno \"{nome}\" precisa de horários diferentes."
                    )));
                }
                _ => {
                    return Err(invalida(format!(
                        "Informe os horários do turno \"{nome}\" como HH:MM."
                    )));
                }
            }
        }

        Ok(())
    }

    /// Valores iniciais: o que o servidor já tem para este caixa (`GET /terminal`) ou os padrões do web.
    pub fn do_servidor(dados: &Value, codigo: &str, nome: &str) -> Self {
        let impressao = &dados["impressao"];
        let operacao = serde_json::from_value(dados["opcoes"].clone()).unwrap_or_default();

        Self {
            centro_custo_id: dados["terminal"]["centro_custo_id"].as_u64(),
            plano_contas_id: None,
            comprovante: serde_json::from_value(impressao["comprovante"].clone())
                .unwrap_or(Comprovante::Desativado),
            nota_promissoria: serde_json::from_value(impressao["nota_promissoria"].clone())
                .unwrap_or(NotaPromissoria::Desativado),
            nfce: serde_json::from_value(impressao["nfce"].clone()).unwrap_or(PoliticaNfce::Nao),
            caixa: Caixa {
                codigo: codigo.into(),
                nome: nome.into(),
                centro_custo_id: None,
                serie_nfce: None,
                numero_nfce: None,
            },
            operacao,
        }
    }
}

/// O que está salvo, ou os valores iniciais a partir do último `GET /terminal`. Não grava nada.
pub fn ler(banco: &crate::banco::Banco) -> Resultado<ConfiguracaoPdv> {
    if let Some(salva) = banco.ler::<ConfiguracaoPdv>(CHAVE)? {
        return Ok(salva);
    }
    let vinculo = crate::ativacao::vinculo(banco)?;
    let dados = banco
        .ler::<Value>(DADOS_DO_TERMINAL)?
        .unwrap_or(Value::Null);
    Ok(ConfiguracaoPdv::do_servidor(
        &dados,
        &vinculo.terminal.codigo,
        &vinculo.terminal.nome,
    ))
}

/// Confere e grava. Só chega aqui quem já foi conferido como gerente.
pub fn salvar(banco: &crate::banco::Banco, configuracao: &ConfiguracaoPdv) -> Resultado<()> {
    configuracao.validar()?;
    banco.gravar(CHAVE, configuracao)
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    fn completa() -> ConfiguracaoPdv {
        ConfiguracaoPdv {
            centro_custo_id: Some(1),
            plano_contas_id: Some(40),
            comprovante: Comprovante::Clique,
            nota_promissoria: NotaPromissoria::Desativado,
            nfce: PoliticaNfce::Perguntar,
            caixa: Caixa {
                codigo: "principal".into(),
                nome: "Caixa 2".into(),
                centro_custo_id: None,
                serie_nfce: Some(2),
                numero_nfce: Some(15),
            },
            operacao: Operacao::default(),
        }
    }

    #[test]
    fn aceita_a_configuracao_completa() {
        assert!(completa().validar().is_ok());
    }

    #[test]
    fn exige_centro_plano_e_nome_do_caixa() {
        let mut c = completa();
        c.centro_custo_id = None;
        assert!(
            c.validar()
                .unwrap_err()
                .mensagem
                .contains("centro de custo")
        );

        let mut c = completa();
        c.plano_contas_id = None;
        assert!(
            c.validar()
                .unwrap_err()
                .mensagem
                .contains("plano de contas")
        );

        let mut c = completa();
        c.caixa.nome = "   ".into();
        assert!(c.validar().is_err());
    }

    #[test]
    fn confere_serie_numero_e_desconto() {
        let mut c = completa();
        c.caixa.serie_nfce = Some(0);
        assert!(c.validar().unwrap_err().mensagem.contains("série"));

        let mut c = completa();
        c.caixa.numero_nfce = Some(0);
        assert!(c.validar().unwrap_err().mensagem.contains("número"));

        let mut c = completa();
        c.operacao.desconto_maximo_percentual = "101".into();
        assert!(c.validar().unwrap_err().mensagem.contains("desconto"));
    }

    #[test]
    fn turnos_dependem_do_controle_de_caixa_e_nao_podem_repetir_ou_ter_horario_igual() {
        let mut c = completa();
        c.operacao.turnos_habilitados = true;
        c.operacao.controlar_caixa = false;
        assert!(
            c.validar()
                .unwrap_err()
                .mensagem
                .contains("controle de caixa")
        );

        let mut c = completa();
        c.operacao.turnos_habilitados = true;
        c.operacao.turnos[1].nome = c.operacao.turnos[0].nome.clone();
        assert!(
            c.validar()
                .unwrap_err()
                .mensagem
                .contains("mais de um turno")
        );

        let mut c = completa();
        c.operacao.turnos_habilitados = true;
        c.operacao.turnos[0].fim = c.operacao.turnos[0].inicio.clone();
        assert!(
            c.validar()
                .unwrap_err()
                .mensagem
                .contains("horários diferentes")
        );

        let mut c = completa();
        c.operacao.turnos_habilitados = true;
        c.operacao.turnos[0].inicio = "25:00".into();
        assert!(c.validar().unwrap_err().mensagem.contains("HH:MM"));
    }

    #[test]
    fn os_valores_iniciais_vem_do_servidor_com_padroes_quando_falta_algo() {
        let dados = json!({
            "terminal": {"centro_custo_id": 7},
            "opcoes": {"modo_busca": "pesquisa", "desconto_maximo_percentual": 15, "alerta_saldo_maximo": 500},
            "impressao": {"comprovante": "AUTOMATICA", "nota_promissoria": null, "nfce": "nfc_automatica"}
        });

        let c = ConfiguracaoPdv::do_servidor(&dados, "principal", "Caixa 1");

        assert_eq!(c.centro_custo_id, Some(7));
        assert_eq!(c.plano_contas_id, None);
        assert_eq!(c.comprovante, Comprovante::Automatica);
        assert_eq!(c.nota_promissoria, NotaPromissoria::Desativado);
        assert_eq!(c.nfce, PoliticaNfce::Automatica);
        assert_eq!(c.operacao.modo_busca, ModoBusca::Pesquisa);
        assert_eq!(c.operacao.desconto_maximo_percentual, "15");
        assert_eq!(c.operacao.alerta_saldo_maximo.as_deref(), Some("500"));
        assert!(c.operacao.permitir_troco, "campo ausente vem do padrão");
        assert_eq!(c.operacao.turnos.len(), 2);
    }
}
