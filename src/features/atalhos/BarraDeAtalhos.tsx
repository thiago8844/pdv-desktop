import { useAcionar } from "./contexto";
import { ATALHOS, type IdDoAtalho } from "./mapa";
import { Tecla } from "./Tecla";

const DA_BARRA: readonly (readonly [IdDoAtalho, string])[] = [
  ["buscar", "Buscar"],
  ["quantidade", "Quantidade"],
  ["cliente", "Cliente"],
  ["vendedor", "Vendedor"],
  ["dinheiroRecebido", "Recebido"],
  ["finalizar", "Finalizar"],
  ["ajuda", "Todos os atalhos"],
];

// Rodapé da tela de venda: as teclas de todo dia, sempre à vista. Cada uma também funciona como botão.
export function BarraDeAtalhos() {
  const acionar = useAcionar();
  return (
    <nav aria-label="Atalhos do teclado" className="flex flex-wrap items-center gap-x-1 gap-y-1 border-t bg-background px-3 py-1.5">
      {DA_BARRA.map(([id, nome]) => (
        <button
          key={id}
          type="button"
          title={ATALHOS[id].rotulo}
          className="flex items-center gap-1.5 rounded-md px-2 py-1 text-xs text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          onClick={() => acionar(id)}
        >
          <Tecla id={id} />
          {nome}
        </button>
      ))}
    </nav>
  );
}
