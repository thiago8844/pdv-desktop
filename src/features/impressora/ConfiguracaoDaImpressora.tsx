import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, Printer } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  abrirGaveta,
  type ConexaoDaImpressora,
  type ConfiguracaoDaImpressora,
  type ImpressoraDoSistema,
  impressorasDoSistema,
  mensagemDeErro,
  type QuandoAbrirAGaveta,
  salvarConfiguracaoDaImpressora,
  testarImpressora,
} from "@/lib/comandos";

import { consultaDaImpressora } from "./consultas";

const CAMPO = "h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs";

type Tipo = ConexaoDaImpressora["tipo"];

export const ROTULO_DA_CONEXAO: Record<Tipo, string> = {
  nenhuma: "Sem impressora térmica",
  sistema: "Impressora instalada neste computador",
  rede: "Rede (IP e porta 9100)",
  compartilhada: "Compartilhada em um PC Windows",
  cups: "Fila do sistema (CUPS, Linux e macOS)",
  dispositivo: "USB ou serial (dispositivo)",
};

const AJUDA: Record<Tipo, string> = {
  sistema:
    "Imprime direto, sem abrir diálogo, na impressora instalada no sistema: a padrão do computador ou a que você escolher aqui. Funciona no Windows, Linux e macOS.",
  nenhuma: "O comprovante sai pela impressão comum do sistema.",
  rede: "Impressora com cabo de rede ou Wi-Fi. Imprima o autoteste da impressora para ver o IP. Funciona em qualquer sistema.",
  compartilhada:
    "A impressora está ligada a um PC Windows e compartilhada. Informe o nome do PC (ou IP) e o nome do compartilhamento. Fora do Windows é preciso o pacote `smbclient`; se o PC pedir usuário e senha, informe-os.",
  cups: "A impressora já aparece na lista de impressoras do sistema. Informe o nome da fila; o PDV envia os dados em modo cru, sem driver.",
  dispositivo: "Linux: /dev/usb/lp0 (o usuário precisa do grupo lp) ou /dev/ttyUSB0. Windows: COM3.",
};

const NOVA: Record<Tipo, ConexaoDaImpressora> = {
  sistema: { tipo: "sistema", nome: null },
  nenhuma: { tipo: "nenhuma" },
  rede: { tipo: "rede", endereco: "", porta: 9100 },
  compartilhada: { tipo: "compartilhada", servidor: "", nome: "", usuario: null },
  cups: { tipo: "cups", fila: "" },
  dispositivo: { tipo: "dispositivo", caminho: "" },
};

export const resumoDaImpressora = (configuracao: ConfiguracaoDaImpressora) => {
  const { conexao } = configuracao;
  switch (conexao.tipo) {
    case "nenhuma":
      return ROTULO_DA_CONEXAO.nenhuma;
    case "rede":
      return `Rede: ${conexao.endereco}:${conexao.porta}`;
    case "compartilhada":
      return `Windows: \\\\${conexao.servidor}\\${conexao.nome}`;
    case "sistema":
      return conexao.nome ? `Impressora: ${conexao.nome}` : "Impressora padrão do sistema";
    case "cups":
      return `Fila do sistema: ${conexao.fila}`;
    case "dispositivo":
      return `Dispositivo: ${conexao.caminho}`;
  }
};

// O rótulo envolve o campo: assim ele é clicável e leitores de tela associam os dois.
function Campo({ rotulo, children }: { rotulo: string; children: React.ReactNode }) {
  return (
    <label className="flex flex-col gap-1.5 text-sm font-medium">
      {rotulo}
      {children}
    </label>
  );
}

// Impressora térmica e gaveta deste computador. Só o gerente altera. Salvar antes de testar: o teste usa o que está salvo.
export function ConfiguracaoDaImpressoraTermica() {
  const queryClient = useQueryClient();
  const { data: salva } = useQuery(consultaDaImpressora);
  const [aberto, setAberto] = useState(false);
  const [formulario, setFormulario] = useState<ConfiguracaoDaImpressora | null>(null);
  const [senha, setSenha] = useState("");
  const [apagarSenha, setApagarSenha] = useState(false);
  const [sistema, setSistema] = useState<ImpressoraDoSistema[] | null>(null);
  const [sujo, setSujo] = useState(false);

  useEffect(() => {
    if (aberto && salva) {
      setFormulario(salva);
      setSenha("");
      setApagarSenha(false);
      setSujo(false);
      setSistema(null);
    }
  }, [aberto, salva]);

  const listar = useMutation({
    mutationFn: impressorasDoSistema,
    onSuccess: setSistema,
    onError: (erro) => toast.error(mensagemDeErro(erro)),
  });

  const tipoAtual = formulario?.conexao.tipo;
  useEffect(() => {
    if (aberto && tipoAtual === "sistema" && sistema === null && !listar.isPending) listar.mutate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [aberto, tipoAtual]);

  const alterar = (mudanca: Partial<ConfiguracaoDaImpressora>) => {
    setFormulario((atual) => (atual ? { ...atual, ...mudanca } : atual));
    setSujo(true);
  };
  const alterarConexao = (conexao: ConexaoDaImpressora) => alterar({ conexao });

  const salvar = useMutation({
    mutationFn: () => salvarConfiguracaoDaImpressora(formulario!, apagarSenha ? "" : senha === "" ? undefined : senha),
    onSuccess: async () => {
      setSujo(false);
      setSenha("");
      await queryClient.invalidateQueries(consultaDaImpressora);
      toast.success("Impressora salva com sucesso.", { id: "impressora-salva", duration: 2000 });
    },
  });
  const testar = useMutation({
    mutationFn: testarImpressora,
    onSuccess: () => toast.success("Página de teste enviada. Confira se saiu certa."),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
  });
  const gaveta = useMutation({
    mutationFn: abrirGaveta,
    onSuccess: () => toast.success("Pulso enviado à gaveta."),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
  });

  const enviar = (evento: FormEvent) => {
    evento.preventDefault();
    evento.stopPropagation();
    salvar.mutate();
  };

  const conexao = formulario?.conexao;
  const ocupado = salvar.isPending || testar.isPending || gaveta.isPending;
  const semConexao = !conexao || conexao.tipo === "nenhuma";

  return (
    <div className="flex items-center justify-between gap-3 py-3 text-sm">
      <div>
        <p className="font-medium">Impressora térmica e gaveta</p>
        <p className="text-muted-foreground">{salva ? resumoDaImpressora(salva) : "Consultando…"}</p>
      </div>
      <Dialog open={aberto} onOpenChange={(abrir) => !ocupado && setAberto(abrir)}>
        <DialogTrigger asChild>
          <Button type="button" variant="outline" size="sm" disabled={!salva}>
            <Printer aria-hidden /> Configurar
          </Button>
        </DialogTrigger>
        <DialogContent className="max-w-xl" onKeyDown={(evento) => evento.stopPropagation()}>
          <DialogHeader>
            <DialogTitle>Impressora térmica e gaveta</DialogTitle>
            <DialogDescription>
              Vale só para este computador. A gaveta liga na impressora (cabo RJ11) e abre por ela. O PDV não precisa estar no mesmo computador
              da impressora, nem no Windows.
            </DialogDescription>
          </DialogHeader>

          {formulario && conexao && (
            <form onSubmit={enviar} noValidate className="flex flex-col gap-3">
              <Campo rotulo="Como a impressora está ligada">
                <select
                  className={CAMPO}
                  value={conexao.tipo}
                  onChange={(e) => {
                    alterarConexao(NOVA[e.target.value as Tipo]);
                    setSistema(null);
                  }}
                >
                  {(Object.keys(ROTULO_DA_CONEXAO) as Tipo[]).map((tipo) => (
                    <option key={tipo} value={tipo}>
                      {ROTULO_DA_CONEXAO[tipo]}
                    </option>
                  ))}
                </select>
              </Campo>
              <p className="text-xs text-muted-foreground">{AJUDA[conexao.tipo]}</p>

              {conexao.tipo === "rede" && (
                <div className="grid grid-cols-3 gap-3">
                  <div className="col-span-2">
                    <Campo rotulo="Endereço (IP ou nome)">
                      <Input value={conexao.endereco} placeholder="192.168.0.50" onChange={(e) => alterarConexao({ ...conexao, endereco: e.target.value })} />
                    </Campo>
                  </div>
                  <Campo rotulo="Porta">
                    <Input inputMode="numeric" value={conexao.porta || ""} onChange={(e) => alterarConexao({ ...conexao, porta: Number(e.target.value.replace(/\D/g, "")) })} />
                  </Campo>
                </div>
              )}

              {conexao.tipo === "compartilhada" && (
                <div className="grid grid-cols-2 gap-3">
                  <Campo rotulo="Computador (nome ou IP)">
                    <Input value={conexao.servidor} placeholder="PC-CAIXA" onChange={(e) => alterarConexao({ ...conexao, servidor: e.target.value })} />
                  </Campo>
                  <Campo rotulo="Nome do compartilhamento">
                    <Input value={conexao.nome} placeholder="EPSON" onChange={(e) => alterarConexao({ ...conexao, nome: e.target.value })} />
                  </Campo>
                  <Campo rotulo="Usuário do PC (opcional)">
                    <Input value={conexao.usuario ?? ""} onChange={(e) => alterarConexao({ ...conexao, usuario: e.target.value || null })} />
                  </Campo>
                  <Campo rotulo={formulario.tem_senha && !apagarSenha ? "Senha (guardada; digite para trocar)" : "Senha do usuário"}>
                    <Input type="password" autoComplete="off" value={senha} onChange={(e) => { setSenha(e.target.value); setSujo(true); }} />
                  </Campo>
                  {formulario.tem_senha && (
                    <label className="col-span-2 flex items-center gap-2 text-xs">
                      <input type="checkbox" checked={apagarSenha} onChange={(e) => { setApagarSenha(e.target.checked); setSujo(true); }} /> Apagar a senha guardada
                    </label>
                  )}
                </div>
              )}

              {conexao.tipo === "sistema" && (
                <>
                  <Campo rotulo="Impressora">
                    <select className={CAMPO} value={conexao.nome ?? ""} onChange={(e) => alterarConexao({ tipo: "sistema", nome: e.target.value || null })}>
                      <option value="">Padrão do sistema{sistema?.find((i) => i.padrao) ? ` (${sistema.find((i) => i.padrao)!.nome})` : ""}</option>
                      {sistema?.map((impressora) => (
                        <option key={impressora.nome} value={impressora.nome}>
                          {impressora.nome}
                          {impressora.padrao ? " (padrão)" : ""}
                        </option>
                      ))}
                      {conexao.nome && !sistema?.some((i) => i.nome === conexao.nome) && <option value={conexao.nome}>{conexao.nome}</option>}
                    </select>
                  </Campo>
                  <div className="flex items-center gap-2 text-xs text-muted-foreground">
                    <Button type="button" variant="outline" size="sm" disabled={listar.isPending} onClick={() => listar.mutate()}>
                      {listar.isPending && <Loader2 className="animate-spin" aria-hidden />} Atualizar lista
                    </Button>
                    {sistema?.length === 0 && <span>Nenhuma impressora instalada foi encontrada.</span>}
                  </div>
                </>
              )}

              {conexao.tipo === "cups" && (
                <>
                  <Campo rotulo="Nome da fila">
                    <Input value={conexao.fila} placeholder="EPSON_TM_T20" onChange={(e) => alterarConexao({ ...conexao, fila: e.target.value })} />
                  </Campo>
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    <Button type="button" variant="outline" size="sm" disabled={listar.isPending} onClick={() => listar.mutate()}>
                      {listar.isPending && <Loader2 className="animate-spin" aria-hidden />} Ver impressoras do sistema
                    </Button>
                    {sistema?.length === 0 && <span className="text-muted-foreground">Nenhuma impressora encontrada no sistema.</span>}
                    {sistema?.map(({ nome }) => (
                      <Button key={nome} type="button" variant="ghost" size="sm" onClick={() => alterarConexao({ ...conexao, fila: nome })}>
                        {nome}
                      </Button>
                    ))}
                  </div>
                </>
              )}

              {conexao.tipo === "dispositivo" && (
                <Campo rotulo="Dispositivo">
                  <Input value={conexao.caminho} placeholder="/dev/usb/lp0" onChange={(e) => alterarConexao({ ...conexao, caminho: e.target.value })} />
                </Campo>
              )}

              {!semConexao && (
                <>
                  <div className="grid grid-cols-3 gap-3">
                    <Campo rotulo="Largura do papel">
                      <select className={CAMPO} value={formulario.colunas} onChange={(e) => alterar({ colunas: Number(e.target.value) })}>
                        <option value={32}>58 mm (32 colunas)</option>
                        <option value={42}>80 mm (42 colunas)</option>
                        <option value={48}>80 mm (48 colunas)</option>
                      </select>
                    </Campo>
                    <Campo rotulo="Gaveta abre">
                      <select className={CAMPO} value={formulario.abrir_gaveta} onChange={(e) => alterar({ abrir_gaveta: e.target.value as QuandoAbrirAGaveta })}>
                        <option value="nunca">Nunca</option>
                        <option value="dinheiro">Em vendas com dinheiro</option>
                        <option value="sempre">Em toda venda</option>
                      </select>
                    </Campo>
                    <Campo rotulo="Pino da gaveta">
                      <select className={CAMPO} value={formulario.pino_da_gaveta} onChange={(e) => alterar({ pino_da_gaveta: Number(e.target.value) })}>
                        <option value={0}>Pino 2 (padrão)</option>
                        <option value={1}>Pino 5</option>
                      </select>
                    </Campo>
                  </div>
                  <div className="grid grid-cols-3 gap-3">
                    <Campo rotulo="Página de códigos (PC850)">
                      <Input inputMode="numeric" value={formulario.pagina_de_codigos} onChange={(e) => alterar({ pagina_de_codigos: Number(e.target.value.replace(/\D/g, "")) || 0 })} />
                    </Campo>
                    <label className="col-span-2 flex items-center gap-2 self-end pb-2 text-sm">
                      <Switch checked={formulario.cortar} onCheckedChange={(cortar) => alterar({ cortar })} aria-label="Cortar o papel no fim" />
                      Cortar o papel no fim
                    </label>
                  </div>
                  <p className="text-xs text-muted-foreground">
                    Se os acentos saírem trocados no teste, mude a página de códigos (2 é a comum; algumas impressoras usam 3).
                  </p>
                </>
              )}

              {salvar.error && (
                <p role="alert" className="text-sm text-destructive">
                  {mensagemDeErro(salvar.error)}
                </p>
              )}
              <DialogFooter className="flex-wrap gap-2">
                <Button type="button" variant="outline" disabled={ocupado || sujo || semConexao || !salva?.conexao || salva.conexao.tipo === "nenhuma"} onClick={() => testar.mutate()}>
                  {testar.isPending && <Loader2 className="animate-spin" aria-hidden />} Testar impressão
                </Button>
                <Button type="button" variant="outline" disabled={ocupado || sujo || semConexao || !salva?.conexao || salva.conexao.tipo === "nenhuma"} onClick={() => gaveta.mutate()}>
                  {gaveta.isPending && <Loader2 className="animate-spin" aria-hidden />} Abrir gaveta
                </Button>
                <Button type="submit" disabled={ocupado}>
                  {salvar.isPending && <Loader2 className="animate-spin" aria-hidden />} Salvar
                </Button>
              </DialogFooter>
              {sujo && !semConexao && <p className="text-right text-xs text-muted-foreground">Salve antes de testar: o teste usa o que está salvo.</p>}
            </form>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
