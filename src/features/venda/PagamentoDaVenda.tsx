import { Plus, Trash2 } from "lucide-react";
import { useId, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useAtalho } from "@/features/atalhos/contexto";
import { atalhoDaForma, type IdDoAtalho } from "@/features/atalhos/mapa";
import { Tecla } from "@/features/atalhos/Tecla";
import type { Condicao, FormaDePagamento, PagamentoRegistrado } from "@/lib/comandos";

import { condicaoPadrao, emTexto, type LinhaDePagamento } from "./calculos";
import { ParcelasDaForma } from "./ParcelasDaForma";

const semParcelamento = { primeiro_vencimento: undefined, periodicidade: undefined };

/** O `grupo` é a bandeira (ou banco) do cadastro, mostrado como no PDV web. */
const nomeDaCondicao = ({ grupo, parcelas, a_prazo, acrescimo }: Condicao) => {
  const rotulo = [grupo, a_prazo ? `${parcelas}x` : "À vista"].filter(Boolean).join(" · ");
  const juros = Number(acrescimo);
  return juros > 0 ? `${rotulo} · +${juros.toLocaleString("pt-BR")}%` : rotulo;
};

/** Alt+1 a Alt+9: um atalho por forma do catálogo, na ordem em que aparecem. */
function AtalhoDaForma({ id, aoApertar, ativo }: { id: IdDoAtalho; aoApertar: () => void; ativo: boolean }) {
  useAtalho(id, aoApertar, { ativo });
  return null;
}

type Props = {
  formas: FormaDePagamento[];
  linhas: LinhaDePagamento[];
  /** O que cada forma cobre dos itens, em centavos (a forma sem valor digitado mostra o que falta). */
  valores: (bigint | null)[];
  /** As parcelas calculadas pelo núcleo, na ordem das linhas. */
  previa?: PagamentoRegistrado[];
  desabilitado: boolean;
  onChange: (linhas: LinhaDePagamento[]) => void;
};

// Uma ou mais formas de pagamento da venda: forma, condição (à vista ou parcelas) e quanto dos itens cada uma cobre.
export function PagamentoDaVenda({ formas, linhas, valores, previa, desabilitado, onChange }: Props) {
  const id = useId();
  const [condicaoAberta, setCondicaoAberta] = useState(false);
  // As teclas mexem na última linha: a que o operador acabou de acrescentar, ou a única.
  const ultima = linhas[linhas.length - 1];
  const formaDaUltima = formas.find((atual) => atual.id === ultima?.forma_id);

  const alterar = (chave: number, mudanca: Partial<LinhaDePagamento>) =>
    onChange(linhas.map((linha) => (linha.chave === chave ? { ...linha, ...mudanca } : linha)));

  const escolherForma = (forma: FormaDePagamento) => {
    if (ultima) alterar(ultima.chave, { forma_id: forma.id, condicao_id: condicaoPadrao(forma), ...semParcelamento });
  };

  const adicionar = () => {
    const forma = formas.find((atual) => atual.tipo !== "DINHEIRO") ?? formas[0];
    if (!forma) return;
    // As formas que estavam sem valor passam a ter o valor que mostravam, e a nova fica com o que sobrar.
    const fixas = linhas.map((linha, indice) =>
      linha.valor.trim() === "" && valores[indice] !== null ? { ...linha, valor: emTexto(valores[indice]) } : linha,
    );
    onChange([
      ...fixas,
      { chave: Math.max(0, ...linhas.map((linha) => linha.chave)) + 1, forma_id: forma.id, condicao_id: condicaoPadrao(forma), valor: "" },
    ]);
  };

  const teclado = !desabilitado && ultima !== undefined;
  useAtalho("combinarFormas", () => (formas.length === 0 ? false : adicionar()), { ativo: !desabilitado });
  useAtalho(
    "condicao",
    () => {
      if (!formaDaUltima || formaDaUltima.condicoes.length < 2) {
        toast.info("Esta forma de pagamento tem uma condição só.", { id: "condicao" });
        return;
      }
      setCondicaoAberta(true);
    },
    { ativo: teclado },
  );

  return (
    <fieldset className="flex flex-col gap-3" disabled={desabilitado}>
      <legend className="mb-1 text-sm font-medium">Pagamento</legend>
      {formas.slice(0, 9).map((forma, indice) => {
        const id = atalhoDaForma(indice + 1);
        return id && <AtalhoDaForma key={forma.id} id={id} ativo={teclado} aoApertar={() => escolherForma(forma)} />;
      })}
      {ultima && formas.length > 1 && (
        <div className="flex flex-wrap gap-1" role="group" aria-label="Escolha rápida da forma de pagamento">
          {formas.slice(0, 9).map((forma, indice) => (
            <Button
              key={forma.id}
              type="button"
              size="sm"
              variant={forma.id === ultima.forma_id ? "default" : "outline"}
              aria-pressed={forma.id === ultima.forma_id}
              onClick={() => escolherForma(forma)}
            >
              {forma.nome}
              <Tecla
                combinacao={`Alt+${indice + 1}`}
                className={forma.id === ultima.forma_id ? "border-primary-foreground/30 bg-primary-foreground/15 text-primary-foreground" : undefined}
              />
            </Button>
          ))}
        </div>
      )}
      {linhas.map((linha, indice) => {
        const forma = formas.find((atual) => atual.id === linha.forma_id);
        const valor = valores[indice];
        const eUltima = linha.chave === ultima?.chave;
        return (
          <div key={linha.chave} className="flex flex-col gap-2 rounded-md border p-2">
            <div className="flex gap-2">
              <Select
                value={String(linha.forma_id)}
                onValueChange={(escolhida) => {
                  const nova = formas.find((atual) => String(atual.id) === escolhida);
                  if (nova) alterar(linha.chave, { forma_id: nova.id, condicao_id: condicaoPadrao(nova), ...semParcelamento });
                }}
              >
                <SelectTrigger aria-label={`Forma de pagamento ${indice + 1}`} className="h-10 flex-1">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {formas.map((opcao) => (
                    <SelectItem key={opcao.id} value={String(opcao.id)}>
                      {opcao.nome}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {linhas.length > 1 && (
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  aria-label={`Remover ${forma?.nome ?? "forma de pagamento"}`}
                  onClick={() => onChange(linhas.filter((atual) => atual.chave !== linha.chave))}
                >
                  <Trash2 aria-hidden />
                </Button>
              )}
            </div>
            {forma && forma.condicoes.length > 1 && (
              <Select
                value={String(linha.condicao_id)}
                onValueChange={(escolhida) => alterar(linha.chave, { condicao_id: Number(escolhida) })}
                {...(eUltima ? { open: condicaoAberta, onOpenChange: setCondicaoAberta } : {})}
              >
                <SelectTrigger aria-label={`Condição de ${forma.nome}`} className="h-10 w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {forma.condicoes.map((condicao) => (
                    <SelectItem key={condicao.id} value={String(condicao.id)}>
                      {nomeDaCondicao(condicao)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
            <Input
              id={`${id}-${linha.chave}`}
              inputMode="decimal"
              aria-label={`Valor em ${forma?.nome ?? "forma de pagamento"}`}
              // Sem valor digitado nem itens (venda nova) não há erro a apontar.
              aria-invalid={valor === null && (linha.valor.trim() !== "" || linhas.length > 1)}
              placeholder={valor !== null ? emTexto(valor) : "0,00"}
              className="h-10 text-right"
              value={linha.valor}
              onChange={(evento) => alterar(linha.chave, { valor: evento.target.value })}
            />
            {forma && forma.condicoes.find(({ id }) => id === linha.condicao_id)?.a_prazo && (
              <ParcelasDaForma
                linha={linha}
                nome={[forma.nome, forma.condicoes.find(({ id }) => id === linha.condicao_id)?.grupo].filter(Boolean).join(" · ")}
                pagamento={previa?.[indice]}
                onChange={(mudanca) => alterar(linha.chave, mudanca)}
              />
            )}
          </div>
        );
      })}
      <Button type="button" variant="outline" size="sm" onClick={adicionar} disabled={formas.length === 0}>
        <Plus aria-hidden /> Combinar com outra forma <Tecla id="combinarFormas" />
      </Button>
    </fieldset>
  );
}
