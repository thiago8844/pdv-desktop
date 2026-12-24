import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  redirect,
} from "@tanstack/react-router";

import { useQuery } from "@tanstack/react-query";

import { queryClient } from "@/app/consultas";
import { consultaDoBloqueio } from "@/features/bloqueio/consultas";
import { TelaBloqueada } from "@/features/bloqueio/TelaBloqueada";
import { VigiaDoBloqueio } from "@/features/bloqueio/VigiaDoBloqueio";
import { AvisoDeAtualizacao } from "@/features/atualizacao/AvisoDeAtualizacao";
import { FaixaDePendencias } from "@/features/nfce/CentralDePendencias";
import { FaixaDeContingencia } from "@/features/nfce/CentralDeContingencia";
import { TelaAtivacao } from "@/features/ativacao/TelaAtivacao";
import { consultaDaSessao } from "@/features/login/consultas";
import { TelaAbrirCaixa } from "@/features/caixa/TelaAbrirCaixa";
import { consultaDaAbertura, consultaDoCaixa } from "@/features/caixa/consultas";
import { TelaConfiguracoes } from "@/features/configuracoes/TelaConfiguracoes";
import { TelaLogin } from "@/features/login/TelaLogin";
import { TelaMenu } from "@/features/pdv/TelaMenu";
import { TelaPdv } from "@/features/pdv/TelaPdv";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { mensagemDeErro } from "@/lib/comandos";

// Depois do login, a faixa de contingência aparece no topo de qualquer tela.
function Raiz() {
  const { data: sessao } = useQuery(consultaDaSessao);
  const { data: bloqueio } = useQuery(consultaDoBloqueio);
  // Bloqueado: só esta tela existe. Sem rotas, sem atalhos de teclado, sem como vender.
  if (bloqueio) {
    return (
      <>
        <VigiaDoBloqueio bloqueado />
        <TelaBloqueada bloqueio={bloqueio} />
      </>
    );
  }
  return (
    <>
      <VigiaDoBloqueio bloqueado={false} />
      <AvisoDeAtualizacao />
      {sessao && <FaixaDeContingencia />}
      {sessao && <FaixaDePendencias />}
      <Outlet />
    </>
  );
}

const raiz = createRootRoute({
  component: Raiz,
  errorComponent: ({ error }) => (
    <main className="flex min-h-screen items-center justify-center p-6">
      <p role="alert" className="text-destructive">
        {mensagemDeErro(error)}
      </p>
    </main>
  ),
});

const liberado = async () => {
  const estado = await queryClient.fetchQuery(consultaDoTerminal);
  return estado !== null && !estado.revogado;
};

// Depois do login: o menu do PDV. Vender é a tela "/venda", que o botão "Iniciar vendas" abre.
const menu = createRoute({
  getParentRoute: () => raiz,
  path: "/",
  beforeLoad: async () => {
    if (!(await liberado())) throw redirect({ to: "/ativacao" });
    if (!(await queryClient.fetchQuery(consultaDaSessao))) throw redirect({ to: "/login" });
  },
  component: TelaMenu,
});

const pdv = createRoute({
  getParentRoute: () => raiz,
  path: "/venda",
  beforeLoad: async () => {
    if (!(await liberado())) throw redirect({ to: "/ativacao" });
    if (!(await queryClient.fetchQuery(consultaDaSessao))) throw redirect({ to: "/login" });
    // Sem caixa aberto, a primeira tela é a de abertura (quando o controle de caixa está ligado).
    const abertura = await queryClient.fetchQuery(consultaDaAbertura);
    if (abertura.controlar_caixa && (await queryClient.fetchQuery(consultaDoCaixa)) === null) {
      throw redirect({ to: "/abrir-caixa" });
    }
  },
  component: TelaPdv,
});

const login = createRoute({
  getParentRoute: () => raiz,
  path: "/login",
  beforeLoad: async () => {
    if (!(await liberado())) throw redirect({ to: "/ativacao" });
    if (await queryClient.fetchQuery(consultaDaSessao)) throw redirect({ to: "/" });
  },
  component: TelaLogin,
});

const configuracoes = createRoute({
  getParentRoute: () => raiz,
  path: "/configuracoes",
  beforeLoad: async () => {
    if (!(await liberado())) throw redirect({ to: "/ativacao" });
    const sessao = await queryClient.fetchQuery(consultaDaSessao);
    if (!sessao) throw redirect({ to: "/login" });
    // Só o gerente: a tela e o núcleo conferem a mesma permissão.
    if (!sessao.permissoes.configurar_pdv) throw redirect({ to: "/" });
  },
  component: TelaConfiguracoes,
});

const abrirCaixa = createRoute({
  getParentRoute: () => raiz,
  path: "/abrir-caixa",
  beforeLoad: async () => {
    if (!(await liberado())) throw redirect({ to: "/ativacao" });
    if (!(await queryClient.fetchQuery(consultaDaSessao))) throw redirect({ to: "/login" });
    const abertura = await queryClient.fetchQuery(consultaDaAbertura);
    if (!abertura.controlar_caixa || (await queryClient.fetchQuery(consultaDoCaixa)) !== null) throw redirect({ to: "/" });
  },
  component: TelaAbrirCaixa,
});

const ativacao = createRoute({
  getParentRoute: () => raiz,
  path: "/ativacao",
  beforeLoad: async () => {
    if (await liberado()) throw redirect({ to: "/" });
  },
  component: TelaAtivacao,
});

export const router = createRouter({
  routeTree: raiz.addChildren([menu, pdv, login, configuracoes, abrirCaixa, ativacao]),
  // O aplicativo não tem barra de endereço: o histórico fica em memória.
  history: createMemoryHistory({ initialEntries: ["/"] }),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
