//! Comandos expostos à interface. A regra fica nos módulos de negócio.

use std::sync::Arc;

use tauri::{State, async_runtime::Mutex};

use crate::{
    ativacao::{self, EstadoDoTerminal},
    banco::Banco,
    cofre::CofreDoSistema,
    erro::{Erro, Resultado},
};

pub struct Aplicacao {
    pub banco: Arc<Banco>,
    /// Uma operação de ativação por vez: o código é de uso único e o instante assinado só pode crescer.
    pub dispositivo: Mutex<()>,
}

#[tauri::command]
pub fn estado_do_terminal(app: State<'_, Aplicacao>) -> Resultado<Option<EstadoDoTerminal>> {
    ativacao::estado(&app.banco)
}

#[tauri::command]
pub async fn ativar_terminal(app: State<'_, Aplicacao>, chave: String) -> Resultado<()> {
    let _vez = app.dispositivo.lock().await;
    let banco = app.banco.clone();
    let nome = gethostname::gethostname().to_string_lossy().into_owned();

    em_segundo_plano(async move {
        ativacao::ativar(
            &banco,
            &CofreDoSistema,
            &chave,
            &nome,
            cfg!(debug_assertions),
        )
        .await
    })
    .await
}

#[tauri::command]
pub async fn atualizar_terminal(app: State<'_, Aplicacao>) -> Resultado<()> {
    let _vez = app.dispositivo.lock().await;
    let banco = app.banco.clone();

    em_segundo_plano(async move { ativacao::atualizar(&banco, &CofreDoSistema).await }).await
}

/// O cofre do sistema bloqueia a thread, então a tarefa roda fora das threads do executor.
async fn em_segundo_plano<F>(tarefa: F) -> Resultado<()>
where
    F: std::future::Future<Output = Resultado<()>> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || tauri::async_runtime::block_on(tarefa))
        .await
        .map_err(|e| Erro::novo("falha_interna", format!("A operação foi interrompida: {e}")))?
}
