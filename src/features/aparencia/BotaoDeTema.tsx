import { Moon, Sun } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";

import { aplicarTema, type Tema, temaSalvo } from "./tema";

export function BotaoDeTema({ className }: { className?: string }) {
  const [tema, setTema] = useState<Tema>(() => (document.documentElement.classList.contains("dark") ? "escuro" : temaSalvo()));
  const alternar = () => {
    const novo: Tema = tema === "escuro" ? "claro" : "escuro";
    aplicarTema(novo);
    setTema(novo);
  };
  return (
    <Button type="button" variant="outline" size="sm" className={className} onClick={alternar} aria-label={tema === "escuro" ? "Mudar para o tema claro" : "Mudar para o tema escuro"}>
      {tema === "escuro" ? <Sun aria-hidden /> : <Moon aria-hidden />}
      {tema === "escuro" ? "Tema claro" : "Tema escuro"}
    </Button>
  );
}
