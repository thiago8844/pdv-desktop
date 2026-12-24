import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import React from "react";
import ReactDOM from "react-dom/client";

import { queryClient } from "@/app/consultas";
import { router } from "@/app/rotas";
import { Toaster } from "@/components/ui/sonner";
import { AtalhosProvider } from "@/features/atalhos/AtalhosProvider";

import { aplicarTema, temaSalvo } from "@/features/aparencia/tema";

import "./index.css";

// Antes de desenhar qualquer coisa, para não piscar o tema errado.
aplicarTema(temaSalvo(), false);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <AtalhosProvider>
        <RouterProvider router={router} />
      </AtalhosProvider>
      <Toaster position="top-center" richColors />
    </QueryClientProvider>
  </React.StrictMode>,
);
