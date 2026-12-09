# Código inline

Cada mensagem tem seu arquivo em `mensagens/`, por exemplo `janeiro.json`, com o corpo em `corpo.html`.

| Campo | Para que serve |
|---|---|
| `dia` | Dia do mês do envio |
| `remetente` | Chave de `contatos/remetentes.json` |
| `texto` | Versão sem formatação; use `\n` para quebrar linha |

```python
def ola(nome: str) -> str:
    return f"olá, {nome}"  # comentário
```

Depois do bloco.
