import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  redirect,
} from "@tanstack/react-router";

import { queryClient } from "@/app/consultas";
import { TelaAtivacao } from "@/features/ativacao/TelaAtivacao";
import { consultaDaSessao } from "@/features/login/consultas";
import { TelaLogin } from "@/features/login/TelaLogin";
import { TelaPdv } from "@/features/pdv/TelaPdv";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { mensagemDeErro } from "@/lib/comandos";

const raiz = createRootRoute({
  component: Outlet,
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

const pdv = createRoute({
  getParentRoute: () => raiz,
  path: "/",
  beforeLoad: async () => {
    if (!(await liberado())) throw redirect({ to: "/ativacao" });
    if (!(await queryClient.fetchQuery(consultaDaSessao))) throw redirect({ to: "/login" });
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

const ativacao = createRoute({
  getParentRoute: () => raiz,
  path: "/ativacao",
  beforeLoad: async () => {
    if (await liberado()) throw redirect({ to: "/" });
  },
  component: TelaAtivacao,
});

export const router = createRouter({
  routeTree: raiz.addChildren([pdv, login, ativacao]),
  // O aplicativo não tem barra de endereço: o histórico fica em memória.
  history: createMemoryHistory({ initialEntries: ["/"] }),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
