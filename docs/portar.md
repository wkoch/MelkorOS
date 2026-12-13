# Acompanhar o Haiku

O contrato observável de cada componente orienta o porte. Um arquivo C++ pode corresponder a vários módulos Rust. Mantenha as diferenças explícitas, em especial onde o MelkorOS rejeita uma entrada que o Haiku aceita ou onde a implementação ainda é parcial.

## Encontrar o que mudou

[haiku.toml](../upstream/haiku.toml) registra revisão, arquivos, símbolos, implementação, testes e diferenças por componente. Um clone Git separado serve de referência. Ele não participa da compilação normal.

```sh
git clone --filter=blob:none --no-checkout https://github.com/haiku/haiku.git ../haiku
git -C ../haiku fetch origin master
python3 tools/haiku.py ../haiku --to origin/master
python3 tools/compare.py ../haiku
python3 tools/compare_descriptors.py ../haiku
```

O relatório lê objetos Git. Para cada componente, compara a revisão registrada com o destino e indica o código Rust e os testes afetados. Também lista alterações sem mapeamento dentro dos diretórios observados desde `baseline`. Uma renomeação aparece como remoção e adição. A ferramenta não altera o clone, não importa código e não interpreta equivalência semântica. Um clone raso precisa conter as duas revisões. Um clone parcial pode baixar objetos sob demanda.

A comparação diferencial precisa de C++17 e é executada à parte de `cargo test`. [compare.py](../tools/compare.py) verifica o SHA-256 do arquivo C++ da revisão de `ranges`, extrai as funções de intervalo e compila um executável temporário com tipos e macros mínimos. A cada caso, compara total, início e tamanho de todas as regiões ordenadas. São 255 máscaras de páginas, nove posições de corte e quatro comprimentos. O teste cobre essas funções, sem emular MMU, firmware ou o restante do Haiku.

[compare_descriptors.py](../tools/compare_descriptors.py) confere o SHA-256 de `descriptors.cpp` na revisão de `exceptions` antes de extrair e compilar os construtores do Haiku. O teste compara os descritores de 256 endereços de TSS e as 256 portas da IDT. Verifica os valores originais de DPL e IST antes de aplicar as [diferenças de política](excecoes.md). Ao atualizar o Haiku, revise também as rotinas de entrada em assembly e os vetores com código de erro. A comparação de descritores não executa essas rotinas.

## Integrar uma mudança

1. Leia a diferença completa com `git -C ../haiku diff REVISAO DESTINO -- CAMINHO`. Inspecione também chamadas, cabeçalhos, licenças e testes relacionados. Registre o comportamento esperado, dados inválidos e custo aceitável.
2. Crie um teste que diferencie o comportamento antigo do novo. Quando houver um oráculo C++, execute a referência anterior e revise as funções antes de mudar a revisão e o hash. Evite reproduzir erros por compatibilidade acidental.
3. Implemente a regra em Rust testável no host. Isole o acesso a hardware e as convenções externas. Preserve formatos, códigos de erro e ABI quando fizerem parte do contrato. Documente qualquer desvio.
4. Atualize somente as entradas avaliadas. Para funcionalidades novas do Haiku, acrescente caminhos a `watch` e uma entrada em `ports`. Se houver uma extensão exclusiva do MelkorOS, associe-a à interface que ela estende e descreva a diferença. Avance `baseline` apenas depois de classificar as mudanças sem mapeamento.
5. Rode `make verify`, a comparação aplicável e o benchmark da área. Registre evidências, limitações e a revisão completa no mesmo conjunto de mudanças.

O CI confere se cada arquivo Rust sob `src/` está associado a um componente, se os caminhos locais existem e se os hashes Git têm o formato esperado. A existência dos arquivos no Haiku é verificada com o clone. Nenhum desses controles garante por si só compatibilidade funcional ou binária.
