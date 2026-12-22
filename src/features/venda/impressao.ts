export type DocumentoImpresso = "comprovante" | "promissoria";

/** Imprime só o documento pedido: o CSS de impressão esconde o outro pelo atributo do `body`. */
export function imprimirDocumento(documento: DocumentoImpresso) {
  document.body.dataset.imprimindo = documento;
  const limpar = () => {
    delete document.body.dataset.imprimindo;
    window.removeEventListener("afterprint", limpar);
  };
  window.addEventListener("afterprint", limpar);
  window.print();
}
