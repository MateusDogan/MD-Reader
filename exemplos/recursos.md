---
title: Recursos do Leitor MD
autor: exemplo
tags: [teste, markdown]
---

# Recursos

Página para testar busca, sumário, links e imagens. Veja [a seção de tarefas](#tarefas)
ou abra o [segundo arquivo](segundo.md).

## Imagem local

![logo](imagem.svg)

## Tarefas

- [x] Busca com Ctrl+F
- [x] Sumário dos títulos
- [ ] Algo ainda por fazer

## Código

```python
def ola(nome: str) -> str:
    return f"olá, {nome}"  # comentário
```

## Notas

Texto com nota de rodapé[^1] e um link por [referência][doc].

### Subseção

Mais texto para a busca encontrar: recursos, recursos.

[^1]: A nota.

[doc]: https://commonmark.org

## Alertas

> [!NOTE]
> Alertas do GitHub viram caixas coloridas.

> [!TIP]
> Também vale escrever `[!DICA]`, em português.

> [!IMPORTANT]
> Informação importante.

> [!WARNING]
> Cuidado com isto.

> [!CAUTION]
> Ação perigosa.
