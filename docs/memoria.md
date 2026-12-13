# Inventário físico x86-64

Referências na revisão `08065e7274cf8df4f54412143a7ff3e7991fc0ba` do Haiku

- [arch_mmu_post_efi_setup](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/platform/efi/arch/x86_64/arch_mmu.cpp#L81-L152) define tipos, limites, reservas e ordenação.
- [kernel_args.cpp](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/loader/kernel_args.cpp#L40-L284) insere, remove, soma e ordena intervalos.
- [arch_start.cpp](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/platform/efi/arch/x86_64/arch_start.cpp#L94-L130) trata a transição do firmware. O MelkorOS usa [uefi-rs](https://docs.rs/uefi/0.42.0/uefi/boot/fn.exit_boot_services.html) nessa fronteira.

## Contrato de physical_memory

A entrada é uma sequência finita e repetível de descritores em páginas de 4 KiB. O mapa começa vazio. A primeira passagem une memória convencional, código e dados do carregador e dos serviços de boot. A segunda retira qualquer outro tipo, inclusive tipos desconhecidos. Reservas prevalecem mesmo que apareçam primeiro. O resultado contém somente bytes em [1 MiB, 512 GiB).

Os intervalos [início, fim) são positivos, ordenados e separados. Inserir une adjacências. Remover pode dividir uma região em duas. Um descritor de zero páginas alinhado não muda o mapa. Desalinhamento, estouro aritmético, capacidade insuficiente em qualquer passo ou mapa vazio geram erro sem publicar RAM parcial. O limite atual é de 256 intervalos intermediários. A ordem pode influenciar o pico de capacidade necessário.

**RAM inventariada ainda inclui memória ocupada.** Antes de entregar páginas a um alocador, é preciso reservar a imagem, pilha, mapa, tabelas de páginas, framebuffer e demais estruturas vivas. Não implementamos o mapa separado de alocações do Haiku nem sua transição de memória virtual. O valor exibido em MiB é truncado.

## Decisões e evidências

O C++ usa um vetor sem ordem durante as inserções e ordena no final. O Rust mantém a ordem. Uma entrada crescente pode ser anexada ou fundida com a última em tempo constante. Para entradas fora de ordem usamos duas buscas binárias e deslocamos a cauda no máximo uma vez por operação. Inserções em ordem inversa ainda podem custar tempo quadrático no total. O armazenamento é fixo, sem heap no algoritmo.

- O modelo de seis páginas confere 4.096 combinações de RAM e reservas em duas ordens. Ao remover a subtração de reservas numa cópia de teste, três dos quatro testes de memória falharam.
- A comparação contra o C++ passou em 9.180 casos alinhados e com capacidade suficiente. As políticas de erro do Rust são verificadas à parte.
- Em QEMU/OVMF com 256 MiB e 16 GiB, o mapa indicou 249 MiB em sete regiões e 16.377 MiB em oito regiões. São observações locais. A versão do firmware afeta esses números.

## Medição local

`cargo bench --locked --bench memory` mede a mediana de 11 lotes de 1.000 mapas sintéticos por caso, sem E/S. Amostra em Intel Core Ultra 5 245KF, Rust 1.96.0, 256 descritores, ns por mapa. O custo inclui a criação do mapa.

| Distribuição | Antes do caminho crescente | Com o caminho crescente |
| --- | ---: | ---: |
| Contígua crescente | 1.112 | 389 |
| Fragmentada crescente | 4.291 | 416 |
| Fragmentada decrescente | 7.354 | 7.343 |

Para repetir a referência, mantenha o mesmo benchmark e use a versão de `boot/src/ranges.rs` de `eab3f69` em uma cópia de trabalho. Os valores comparam duas versões Rust em um único host. Falta medir no Ryzen e comparar tempos com o Haiku em condições equivalentes.
