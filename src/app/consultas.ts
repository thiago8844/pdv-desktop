import { QueryClient } from "@tanstack/react-query";

// `networkMode: "always"`: os comandos são locais e precisam rodar também sem internet.
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: { networkMode: "always", retry: false, refetchOnWindowFocus: false },
    mutations: { networkMode: "always" },
  },
});
