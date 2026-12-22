//! Fluxo completo contra um servidor falso que confere a assinatura como a API.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde_json::json;
use tauri::async_runtime::block_on;

use serde_json::Value;

use crate::{
    ativacao::{
        Dispositivo, TokenGuardado, ativar, atualizar, desvincular, estado, mensagem_do_token,
    },
    banco::Banco,
    cofre::Cofre,
    erro::{Erro, Resultado},
    sessao,
};

const RELOGIO_DO_SERVIDOR: i64 = 1_000;

#[derive(Default)]
struct CofreEmMemoria(Mutex<Option<String>>);

impl Cofre for CofreEmMemoria {
    fn guardar(&self, segredo: &str) -> Resultado<()> {
        *self.0.lock().unwrap() = Some(segredo.into());
        Ok(())
    }

    fn ler(&self) -> Resultado<String> {
        self.0
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| Erro::novo("cofre_indisponivel", "vazio"))
    }

    fn apagar(&self) -> Resultado<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Servidor {
    chave_publica: Option<[u8; 32]>,
    revogado: bool,
    /// Quando ligado, o próximo pedido com cursor recebe `410 catalogo_reiniciar` (e desliga).
    expirar_cursor: bool,
}

impl Servidor {
    fn responder(&mut self, rota: &str, corpo: Value) -> (u16, Value) {
        match rota {
            "GET /api/pdv/v1/status" => (
                200,
                json!({"servico": "clickfinancas-pdv", "protocolo": 1, "protocolo_minimo": 1}),
            ),
            "POST /api/pdv/v1/ativacoes" if corpo["codigo"] == "K7QF-3MZP" => {
                let publica = STANDARD
                    .decode(corpo["chave_publica"].as_str().unwrap())
                    .unwrap();
                self.chave_publica = Some(publica.try_into().unwrap());
                (
                    201,
                    json!({"dispositivo_id": "01abc", "terminal": {"id": 1, "codigo": "principal", "nome": "Caixa 1"}, "chave_publica_servidor": "x"}),
                )
            }
            "POST /api/pdv/v1/ativacoes" => (
                422,
                json!({"codigo": "codigo_invalido", "message": "Código inválido."}),
            ),
            "POST /api/pdv/v1/dispositivos/tokens" => {
                if self.revogado {
                    return (
                        403,
                        json!({"codigo": "dispositivo_revogado", "message": "Revogado."}),
                    );
                }
                let instante = corpo["instante_ms"].as_i64().unwrap();
                let assinatura = STANDARD
                    .decode(corpo["assinatura"].as_str().unwrap())
                    .unwrap();
                VerifyingKey::from_bytes(&self.chave_publica.unwrap())
                    .unwrap()
                    .verify(
                        mensagem_do_token("01abc", instante).as_bytes(),
                        &Signature::from_slice(&assinatura).unwrap(),
                    )
                    .expect("assinatura confere");
                if instante != RELOGIO_DO_SERVIDOR {
                    return (
                        401,
                        json!({"codigo": "instante_invalido", "message": "Relógio.", "agora_ms": RELOGIO_DO_SERVIDOR}),
                    );
                }
                (201, json!({"token": "t"}))
            }
            "GET /api/pdv/v1/operadores" => (
                200,
                json!({"operadores": [{"id": 7, "nome": "Maria", "email": "maria@loja.com"}]}),
            ),
            "POST /api/pdv/v1/sessoes"
                if corpo["password"] == "certa" || corpo["password"] == "gerente" =>
            {
                let gerente = corpo["password"] == "gerente";
                (
                    201,
                    json!({
                        "token": "op", "operador": {"id": 7, "nome": "Maria"},
                        "permissoes": {"administrador": false, "aplicar_desconto": true, "cancelar_venda": false, "configurar_pdv": gerente},
                        "desconto_maximo_percentual": "10.00"
                    }),
                )
            }
            "GET /api/pdv/v1/configuracoes-pdv/opcoes" => (
                200,
                json!({
                    "centros": [{"id": 1, "nome": "Loja principal"}],
                    "planos_entrada": [{"id": 40, "codigo": "1.1.01", "nome": "Vendas", "rotulo": "1.1.01 - Vendas"}]
                }),
            ),
            "POST /api/pdv/v1/sessoes" => (
                422,
                json!({"codigo": "credenciais_invalidas", "message": "E-mail ou senha incorretos."}),
            ),
            "DELETE /api/pdv/v1/dispositivos" => (204, Value::Null),
            "DELETE /api/pdv/v1/sessoes" => (204, Value::Null),
            "POST /api/pdv/v1/operacoes/lote" => {
                let resultados: Vec<Value> = corpo["operacoes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|op| json!({"id": op["id"], "situacao": "confirmada", "servidor": {"caixa_id": 99}, "divergencias": [], "erro": null}))
                    .collect();
                (200, json!({"operacoes": resultados}))
            }
            r if r.starts_with("GET /api/pdv/v1/catalogo") => match r.split_once("&cursor=") {
                None => (
                    200,
                    json!({"cursor": "1-2", "tem_mais": true, "itens": [
                        {"tipo": "produto", "id": 12, "removido": false, "dados": {"nome": "Jogo de copos", "codigo": "1001", "codigo_barras": "7896603440960", "estoque_inteiro": true, "preco": "45.90000"}},
                        {"tipo": "produto", "id": 31, "removido": false, "dados": {"nome": "Vaso"}},
                        {"tipo": "forma_pagamento", "id": 3, "removido": false, "dados": {"nome": "Dinheiro", "tipo": "DINHEIRO", "somente_avista": true, "parcelamentos": [{"id": 8, "grupo": "Padrão", "numero_parcelas": 1, "taxa": "0.00", "acrescimo": "0.00", "prazo_recebimento": 0}]}}
                    ]}),
                ),
                Some(_) if self.expirar_cursor => {
                    self.expirar_cursor = false;
                    (410, json!({"codigo": "catalogo_reiniciar", "message": "Recomece."}))
                }
                Some(_) => (
                    200,
                    json!({"cursor": "2-9", "tem_mais": false, "itens": [
                        {"tipo": "produto", "id": 31, "removido": true, "dados": null},
                        {"tipo": "vendedor", "id": 5, "removido": false, "dados": {"nome": "Maria"}}
                    ]}),
                ),
            },
            "GET /api/pdv/v1/terminal" => (
                200,
                json!({
                    "terminal": {"id": 1, "codigo": "principal", "nome": "Balcão", "removido": false, "centro_custo_id": 1},
                    "configurado": true,
                    "opcoes": {"modo_busca": "pesquisa", "desconto_maximo_percentual": 15},
                    "impressao": {"comprovante": "CLIQUE", "nota_promissoria": "DESATIVADO", "nfce": "nfc_perguntar"}
                }),
            ),
            _ => (404, json!({})),
        }
    }
}

fn subir(servidor: Arc<Mutex<Servidor>>) -> String {
    let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", ouvinte.local_addr().unwrap());

    std::thread::spawn(move || {
        for conexao in ouvinte.incoming() {
            let mut conexao = conexao.unwrap();
            let mut leitor = BufReader::new(conexao.try_clone().unwrap());
            let (mut primeira, mut tamanho) = (String::new(), 0);
            leitor.read_line(&mut primeira).unwrap();
            loop {
                let mut linha = String::new();
                leitor.read_line(&mut linha).unwrap();
                if let Some(valor) = linha.to_ascii_lowercase().strip_prefix("content-length:") {
                    tamanho = valor.trim().parse().unwrap();
                }
                if linha == "\r\n" {
                    break;
                }
            }
            let mut corpo = vec![0; tamanho];
            leitor.read_exact(&mut corpo).unwrap();
            let rota = primeira.rsplit_once(' ').unwrap().0;
            let (status, resposta) = servidor
                .lock()
                .unwrap()
                .responder(rota, serde_json::from_slice(&corpo).unwrap_or(Value::Null));
            let texto = resposta.to_string();
            write!(conexao, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{texto}", texto.len()).unwrap();
        }
    });

    url
}

fn chave_para(url: &str, codigo: &str) -> String {
    format!(
        "CFPDV1.{}",
        URL_SAFE_NO_PAD.encode(json!({"url": url, "codigo": codigo}).to_string())
    )
}

#[test]
fn ativa_baixa_os_dados_e_reconhece_a_revogacao() {
    let servidor = Arc::new(Mutex::new(Servidor::default()));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());

    let mut token = TokenGuardado::default();

    block_on(async {
        assert!(estado(&banco).unwrap().is_none());

        ativar(
            &banco,
            &cofre,
            &chave_para(&url, "K7QF-3MZP"),
            "PC do balcão",
            true,
        )
        .await
        .unwrap();
        let repetida = ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await;
        assert_eq!(repetida.unwrap_err().codigo, "ja_ativado");

        atualizar(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap();
        let atual = estado(&banco).unwrap().unwrap();
        assert_eq!(atual.terminal.nome, "Balcão");
        assert_eq!(atual.dados.unwrap()["configurado"], true);

        servidor.lock().unwrap().revogado = true;
        // Sem token guardado, o pedido do próximo revela a revogação.
        token = TokenGuardado::default();
        let erro = atualizar(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(erro.codigo, "dispositivo_revogado");
        assert!(estado(&banco).unwrap().unwrap().revogado);
    });
}

#[test]
fn codigo_recusado_nao_deixa_o_computador_vinculado() {
    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());

    let erro = block_on(ativar(
        &banco,
        &cofre,
        &chave_para(&url, "ERRADO"),
        "PC",
        true,
    ))
    .unwrap_err();

    assert_eq!(erro.codigo, "codigo_invalido");
    assert!(estado(&banco).unwrap().is_none());
}

#[test]
fn lista_os_operadores_entra_com_a_senha_e_sai() {
    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };

        let operadores = sessao::operadores(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(operadores[0].nome, "Maria");

        let recusada =
            sessao::entrar(&banco, &mut dispositivo, &operadores[0].email, "errada").await;
        assert_eq!(recusada.err().unwrap().codigo, "credenciais_invalidas");
        let vazia = sessao::entrar(&banco, &mut dispositivo, &operadores[0].email, "").await;
        assert_eq!(vazia.err().unwrap().codigo, "senha_vazia");

        let aberta = sessao::entrar(&banco, &mut dispositivo, &operadores[0].email, "certa")
            .await
            .unwrap();
        assert_eq!(aberta.operador.operador.id, 7);
        sessao::sair(&banco, &mut dispositivo, &aberta)
            .await
            .unwrap();
    });
}

#[test]
fn desvincula_o_computador_e_permite_liberar_de_novo() {
    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        desvincular(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap();

        assert!(estado(&banco).unwrap().is_none());
        assert!(cofre.ler().is_err());
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
    });
}

#[test]
fn sem_conexao_o_computador_continua_vinculado() {
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();
    let url = subir(Arc::new(Mutex::new(Servidor::default())));

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        // Porta sem ninguém ouvindo, como uma queda de rede.
        let mut vinculo = crate::ativacao::vinculo(&banco).unwrap();
        vinculo.url = "http://127.0.0.1:1".into();
        banco.gravar("vinculo", &vinculo).unwrap();

        let erro = desvincular(
            &banco,
            &mut Dispositivo {
                cofre: &cofre,
                token: &mut token,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(erro.codigo, "sem_conexao");
        assert!(estado(&banco).unwrap().is_some());
    });
}

#[test]
fn so_o_gerente_le_salva_e_consulta_as_configuracoes_do_pdv() {
    use crate::configuracao::{
        self, Caixa, Comprovante, ConfiguracaoPdv, ModoBusca, NotaPromissoria, Operacao,
        PoliticaNfce,
    };
    use crate::sessao::{entrar, exigir_gerente, opcoes};

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };

        // Os valores iniciais vêm do GET /terminal, e o plano de contas fica para o gerente escolher.
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let inicial = configuracao::ler(&banco).unwrap();
        assert_eq!(inicial.centro_custo_id, Some(1));
        assert_eq!(inicial.plano_contas_id, None);
        assert_eq!(inicial.comprovante, Comprovante::Clique);
        assert_eq!(inicial.operacao.modo_busca, ModoBusca::Pesquisa);

        // Operador comum não passa do gate.
        let comum = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa")
            .await
            .unwrap();
        assert_eq!(
            exigir_gerente(Some(&comum)).err().unwrap().codigo,
            "sem_permissao"
        );
        assert_eq!(exigir_gerente(None).err().unwrap().codigo, "nao_logado");

        // Gerente consulta as listas e salva.
        let gerente = entrar(&banco, &mut dispositivo, "maria@loja.com", "gerente")
            .await
            .unwrap();
        exigir_gerente(Some(&gerente)).unwrap();
        let listas = opcoes(&banco, &mut dispositivo, &gerente).await.unwrap();
        assert_eq!(listas.planos_entrada[0].codigo, "1.1.01");

        let nova = ConfiguracaoPdv {
            centro_custo_id: Some(1),
            plano_contas_id: Some(40),
            comprovante: Comprovante::Automatica,
            nota_promissoria: NotaPromissoria::Desativado,
            nfce: PoliticaNfce::Automatica,
            caixa: Caixa {
                codigo: "principal".into(),
                nome: "Caixa 2".into(),
                centro_custo_id: None,
                serie_nfce: Some(2),
                numero_nfce: Some(15),
            },
            operacao: Operacao::default(),
        };
        configuracao::salvar(&banco, &nova).unwrap();
        assert_eq!(configuracao::ler(&banco).unwrap(), nova);

        // Uma configuração recusada não altera a que está salva.
        let invalida = ConfiguracaoPdv {
            plano_contas_id: None,
            ..nova.clone()
        };
        assert_eq!(
            configuracao::salvar(&banco, &invalida).unwrap_err().codigo,
            "configuracao_invalida"
        );
        assert_eq!(configuracao::ler(&banco).unwrap(), nova);
    });
}

#[test]
fn abre_o_caixa_uma_vez_e_o_envio_confirma_o_id_do_servidor() {
    use crate::{caixa, fila, sessao::entrar};

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let maria = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa")
            .await
            .unwrap();
        let operador = maria.operador.operador.clone();

        assert_eq!(
            caixa::abrir(&banco, &operador, "-1", None)
                .err()
                .unwrap()
                .codigo,
            "valor_invalido"
        );
        assert_eq!(
            caixa::abrir(&banco, &operador, "1,234", None)
                .err()
                .unwrap()
                .codigo,
            "valor_invalido"
        );

        let aberto = caixa::abrir(&banco, &operador, "50,5", None).unwrap();
        assert_eq!(aberto.valor_abertura, "50.50");
        assert_eq!(aberto.servidor_caixa_id, None);
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 1);

        // A sessão vai embora (o operador deslogou), mas o caixa continua aberto para quem entrar depois.
        drop(maria);
        assert_eq!(
            caixa::abrir(&banco, &operador, "10", None)
                .err()
                .unwrap()
                .codigo,
            "caixa_ja_aberto"
        );
        assert_eq!(
            caixa::atual(&banco).unwrap().unwrap().operacao_id,
            aberto.operacao_id
        );

        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        let confirmado = caixa::atual(&banco).unwrap().unwrap();
        assert_eq!(confirmado.servidor_caixa_id, Some(99));
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}

#[test]
fn com_turnos_ligados_o_turno_precisa_existir() {
    use crate::{
        api::Pessoa,
        caixa,
        configuracao::{
            self, Caixa, Comprovante, ConfiguracaoPdv, NotaPromissoria, Operacao, PoliticaNfce,
        },
    };

    let banco = Banco::em_memoria().unwrap();
    let operacao = Operacao {
        turnos_habilitados: true,
        ..Operacao::default()
    };
    configuracao::salvar(
        &banco,
        &ConfiguracaoPdv {
            centro_custo_id: Some(1),
            plano_contas_id: Some(40),
            comprovante: Comprovante::Desativado,
            nota_promissoria: NotaPromissoria::Desativado,
            nfce: PoliticaNfce::Nao,
            caixa: Caixa {
                codigo: "principal".into(),
                nome: "Caixa 1".into(),
                centro_custo_id: None,
                serie_nfce: None,
                numero_nfce: None,
            },
            operacao,
        },
    )
    .unwrap();
    let operador = Pessoa {
        id: 7,
        nome: "Maria".into(),
    };

    assert_eq!(
        caixa::abrir(&banco, &operador, "50", None)
            .err()
            .unwrap()
            .codigo,
        "turno_invalido"
    );
    assert_eq!(
        caixa::abrir(&banco, &operador, "50", Some("Noite"))
            .err()
            .unwrap()
            .codigo,
        "turno_invalido"
    );
    let aberto = caixa::abrir(&banco, &operador, "50", Some("Manhã")).unwrap();
    assert_eq!(aberto.turno.as_deref(), Some("Manhã"));
}

#[test]
fn baixa_o_catalogo_por_paginas_e_recomeca_quando_o_cursor_expira() {
    use crate::catalogo;

    let servidor = Arc::new(Mutex::new(Servidor::default()));
    let url = subir(servidor.clone());
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true)
            .await
            .unwrap();
        let mut dispositivo = Dispositivo {
            cofre: &cofre,
            token: &mut token,
        };
        atualizar(&banco, &mut dispositivo).await.unwrap();

        assert!(!catalogo::situacao(&banco).unwrap().baixado);

        // Duas páginas: a segunda remove o vaso (id 31) e acrescenta uma vendedora.
        let situacao = catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        assert!(situacao.baixado);
        assert_eq!(
            (situacao.produtos, situacao.formas_pagamento, situacao.vendedores),
            (1, 1, 1)
        );

        // O servidor perde o cursor: o computador apaga o catálogo e baixa tudo de novo.
        servidor.lock().unwrap().expirar_cursor = true;
        let refeito = catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        assert!(!servidor.lock().unwrap().expirar_cursor);
        assert_eq!(
            (refeito.produtos, refeito.formas_pagamento, refeito.vendedores),
            (1, 1, 1)
        );
    });
}

#[test]
fn vende_em_dinheiro_refazendo_as_contas_e_enfileirando_no_formato_do_servidor() {
    use crate::{
        caixa, catalogo, fila,
        sessao::entrar,
        venda::{self, EntradaDeVenda, ItemDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    let item = |id, quantidade: &str| ItemDeEntrada { id, quantidade: quantidade.into(), valor_unitario: None };
    let entrada = |itens, entregue: &str| EntradaDeVenda { itens, valor_entregue: entregue.into() };

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let maria = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap();
        let operador = maria.operador.operador.clone();

        // A busca acha por código de barras, por código e por parte do nome (sem diferenciar maiúsculas).
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();
        for termo in ["7896603440960", "1001", "COPOS", " copo "] {
            let achados = venda::buscar(&banco, termo).unwrap();
            assert_eq!(achados.len(), 1, "{termo}");
            assert_eq!(achados[0].id, 12);
        }
        assert!(venda::buscar(&banco, "%").unwrap().is_empty());
        assert!(venda::buscar(&banco, "  ").unwrap().is_empty());

        let erro = |resultado: Resultado<venda::VendaRegistrada>| resultado.err().unwrap().codigo;
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(12, "1")], "50"))), "caixa_fechado");

        caixa::abrir(&banco, &operador, "50", None).unwrap();
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![], "50"))), "carrinho_vazio");
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(99, "1")], "50"))), "produto_inexistente");
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(12, "1,5")], "100"))), "quantidade_fracionada");
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(12, "0")], "100"))), "quantidade_invalida");
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(12, "1"), item(12, "1")], "100"))), "item_repetido");
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(12, "2")], "91,79"))), "valor_insuficiente");
        assert_eq!(erro(venda::registrar(&banco, &operador, &entrada(vec![item(12, "2")], "abc"))), "valor_invalido");
        let com_preco = ItemDeEntrada { id: 12, quantidade: "1".into(), valor_unitario: Some("1,00".into()) };
        // O padrão permite alterar o preço, então um preço informado vale.
        assert!(venda::registrar(&banco, &operador, &entrada(vec![com_preco], "1")).is_ok());
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 2);

        // Duas unidades a 45,90 = 91,80, pagas com 100: troco de 8,20.
        let recibo = venda::registrar(&banco, &operador, &entrada(vec![item(12, "2")], "100")).unwrap();
        assert_eq!((recibo.total.as_str(), recibo.entregue.as_str(), recibo.troco.as_str()), ("91.80", "100.00", "8.20"));
        assert_eq!(recibo.numero_local, 3);

        let operacao: Value = {
            let texto: String = banco
                .com(|c| c.query_row("SELECT operacao FROM fila WHERE id = ?1", [&recibo.operacao_id], |l| l.get(0)))
                .unwrap();
            serde_json::from_str(&texto).unwrap()
        };
        let caixa_id = caixa::atual(&banco).unwrap().unwrap().operacao_id;
        assert_eq!(operacao["tipo"], "venda.registrar");
        assert_eq!(operacao["caixa"], caixa_id.as_str());
        assert_eq!(operacao["depende_de"], json!([caixa_id]));
        assert_eq!(operacao["catalogo_cursor"], "2-9");
        let dados = &operacao["dados"];
        assert_eq!((dados["valor"].as_str(), dados["valor_bruto"].as_str(), dados["valor_entregue"].as_str()), (Some("91.80"), Some("91.80"), Some("100.00")));
        assert_eq!(dados["itens"][0]["valor_unitario"], "45.90000");
        assert_eq!(dados["itens"][0]["quantidade"], "2.000");
        assert_eq!(dados["itens"][0]["subtotal"], "91.80");
        let pagamento = &dados["pagamentos"][0];
        assert_eq!((pagamento["forma_pagamento_id"].as_i64(), pagamento["parcelamento_id"].as_i64()), (Some(3), Some(8)));
        assert_eq!(pagamento["valor_total"], "91.80");
        assert_eq!(pagamento["parcelas"][0]["status"], "QUITADO");
        assert_eq!(pagamento["parcelas"][0]["valor_pago"], "91.80");

        // Abertura, a venda com preço informado e esta: tudo sai em ordem e sem pendência.
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 3);
        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}

#[test]
fn sangria_suprimento_e_fechamento_fecham_o_saldo_da_gaveta() {
    use crate::{
        api::Pessoa,
        caixa::{self, Movimento},
        catalogo, fila,
        sessao::entrar,
        venda::{self, EntradaDeVenda, ItemDeEntrada},
    };

    let url = subir(Arc::new(Mutex::new(Servidor::default())));
    let (banco, cofre) = (Banco::em_memoria().unwrap(), CofreEmMemoria::default());
    let mut token = TokenGuardado::default();

    block_on(async {
        ativar(&banco, &cofre, &chave_para(&url, "K7QF-3MZP"), "PC", true).await.unwrap();
        let mut dispositivo = Dispositivo { cofre: &cofre, token: &mut token };
        atualizar(&banco, &mut dispositivo).await.unwrap();
        let operador = entrar(&banco, &mut dispositivo, "maria@loja.com", "certa").await.unwrap().operador.operador.clone();
        catalogo::sincronizar(&banco, &mut dispositivo).await.unwrap();

        let codigo = |resultado: Resultado<()>| resultado.err().unwrap().codigo;
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "10", Some("troco"))), "caixa_fechado");

        caixa::abrir(&banco, &operador, "50", None).unwrap();
        let venda = EntradaDeVenda {
            itens: vec![ItemDeEntrada { id: 12, quantidade: "2".into(), valor_unitario: None }],
            valor_entregue: "100".into(),
        };
        venda::registrar(&banco, &operador, &venda).unwrap(); // 91,80 em dinheiro (o troco não fica na gaveta)

        let saldo = |banco: &Banco| caixa::resumo(banco).unwrap().unwrap().valores.unwrap().saldo;
        assert_eq!(saldo(&banco), "141.80");

        // Regras de quem pode e do que é exigido.
        let outra = Pessoa { id: 8, nome: "João".into() };
        assert_eq!(codigo(caixa::movimentar(&banco, &outra, false, Movimento::Suprimento, "10", Some("x"))), "caixa_de_outro_operador");
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "10", Some("  "))), "motivo_obrigatorio");
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "0", Some("x"))), "valor_invalido");
        assert_eq!(codigo(caixa::movimentar(&banco, &operador, false, Movimento::Sangria, "141,81", Some("cofre"))), "sangria_maior_que_saldo");
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 2); // só a abertura e a venda

        caixa::movimentar(&banco, &operador, false, Movimento::Suprimento, "20", Some("troco")).unwrap();
        caixa::movimentar(&banco, &outra, true, Movimento::Sangria, "30,50", Some("cofre")).unwrap(); // administrador pode
        assert_eq!(saldo(&banco), "131.30");

        // Contou 130: falta de 1,30, que exige justificativa.
        let erro = caixa::fechar(&banco, &operador, false, "130", None).err().unwrap();
        assert_eq!(erro.codigo, "justificativa_obrigatoria");
        assert!(caixa::atual(&banco).unwrap().is_some());
        assert_eq!(codigo(caixa::fechar(&banco, &outra, false, "130", Some("x")).map(|_| ())), "caixa_de_outro_operador");

        let fechamento = caixa::fechar(&banco, &operador, false, "130", Some("troco errado")).unwrap();
        assert_eq!((fechamento.esperado.as_str(), fechamento.contado.as_str(), fechamento.diferenca.as_str()), ("131.30", "130.00", "-1.30"));
        assert!(caixa::atual(&banco).unwrap().is_none());
        assert!(caixa::resumo(&banco).unwrap().is_none());

        // Tudo sai na ordem, preso ao caixa que foi aberto.
        let tipos: Vec<(String, Value)> = banco
            .com(|c| {
                let mut q = c.prepare("SELECT operacao FROM fila ORDER BY sequencia")?;
                q.query_map([], |l| l.get::<_, String>(0))?
                    .map(|t| Ok::<_, rusqlite::Error>((String::new(), serde_json::from_str::<Value>(&t?).unwrap())))
                    .collect()
            })
            .unwrap();
        let nomes: Vec<&str> = tipos.iter().map(|(_, o)| o["tipo"].as_str().unwrap()).collect();
        assert_eq!(nomes, ["caixa.abrir", "venda.registrar", "caixa.suprimento", "caixa.sangria", "caixa.fechar"]);
        let abertura = tipos[0].1["id"].as_str().unwrap();
        assert_eq!(tipos[4].1["caixa"], abertura);
        assert_eq!(tipos[4].1["dados"], json!({"valor_contado": "130.00", "motivo": "troco errado"}));
        assert_eq!(tipos[3].1["operador_id"], 8); // quem fez a sangria (o administrador)
        assert_eq!(tipos[3].1["dados"], json!({"valor": "30.50", "motivo": "cofre"}));

        fila::enviar(&banco, &mut dispositivo).await.unwrap();
        assert_eq!(fila::resumo(&banco).unwrap().pendentes, 0);
    });
}
