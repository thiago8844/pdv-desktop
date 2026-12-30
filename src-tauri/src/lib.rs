mod api;
mod atualizacao;
mod ativacao;
mod banco;
mod caixa;
mod cancelamento;
mod catalogo;
mod chave;
mod cliente;
mod cofre;
mod comandos;
mod configuracao;
mod dinheiro;
mod erro;
mod fila;
mod impressora;
mod nfce;
mod pdf;
mod sessao;
mod venda;
mod vendas;
#[cfg(test)]
mod testes;

use std::sync::Arc;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Duas instâncias disputariam o mesmo banco e a mesma identidade do dispositivo.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _pasta| {
            if let Some(janela) = app.get_webview_window("main") {
                let _ = janela.unminimize();
                let _ = janela.set_focus();
            }
        }))
        .setup(|app| {
            let pasta = app.path().app_data_dir()?;
            std::fs::create_dir_all(&pasta)?;
            let banco = banco::Banco::abrir(&pasta.join("pdv.sqlite3"))?;
            app.manage(comandos::Aplicacao {
                banco: Arc::new(banco),
                memoria: Default::default(),
                pasta: pasta.clone(),
            });
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            comandos::estado_do_terminal,
            comandos::ativar_terminal,
            comandos::atualizar_terminal,
            comandos::desvincular_terminal,
            comandos::listar_operadores,
            comandos::entrar,
            comandos::operador_logado,
            comandos::sair,
            comandos::ler_configuracao_pdv,
            comandos::salvar_configuracao_pdv,
            comandos::buscar_opcoes_pdv,
            comandos::ler_configuracao_nfce,
            comandos::salvar_configuracao_nfce,
            comandos::emitir_nfce,
            comandos::imprimir_danfe,
            comandos::salvar_danfe,
            comandos::salvar_pdf,
            comandos::situacao_da_contingencia,
            comandos::transmitir_contingencia,
            comandos::consultar_contingencia,
            comandos::nota_da_venda,
            comandos::consultar_nfce,
            comandos::cancelar_nfce,
            comandos::ler_configuracao_impressora,
            comandos::salvar_configuracao_impressora,
            comandos::imprimir_termico,
            comandos::abrir_gaveta,
            comandos::testar_impressora,
            comandos::impressoras_do_sistema,
            comandos::versao_do_aplicativo,
            comandos::situacao_do_bloqueio,
            comandos::verificar_bloqueio,
            comandos::verificar_atualizacao,
            comandos::instalar_atualizacao,
            comandos::produtos_fiscais_incompletos,
            comandos::estado_do_caixa,
            comandos::opcoes_de_abertura,
            comandos::abrir_caixa,
            comandos::sincronizar_fila,
            comandos::estado_da_fila,
            comandos::sincronizar_catalogo,
            comandos::estado_do_catalogo,
            comandos::buscar_produtos,
            comandos::formas_de_pagamento,
            comandos::previa_da_venda,
            comandos::totais_da_venda,
            comandos::vendedores_do_catalogo,
            comandos::buscar_clientes,
            comandos::vendas_do_caixa,
            comandos::detalhes_da_venda,
            comandos::sincronizar_vendas,
            comandos::pendencias_fiscais,
            comandos::reenviar_nfce_pendentes,
            comandos::cancelar_venda,
            comandos::cadastrar_cliente,
            comandos::cadastros_de_clientes,
            comandos::registrar_venda,
            comandos::resumo_do_caixa,
            comandos::movimentar_caixa,
            comandos::fechar_caixa,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o PDV");
}
