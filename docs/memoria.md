# Inventário físico x86-64

Referências na revisão `08065e7274cf8df4f54412143a7ff3e7991fc0ba` do Haiku

- [arch_mmu_post_efi_setup](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/platform/efi/arch/x86_64/arch_mmu.cpp#L81-L152) define tipos, limites, reservas e ordenação.
- [kernel_args.cpp](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/loader/kernel_args.cpp#L40-L284) insere, remove, soma e ordena intervalos.
- [arch_start.cpp](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/platform/efi/arch/x86_64/arch_start.cpp#L94-L130) trata a transição do firmware. O MelkorOS usa [uefi-rs](https://docs.rs/uefi/0.42.0/uefi/boot/fn.exit_boot_services.html) nessa fronteira.

## Contrato de physical_memory

A entrada é uma sequência finita e repetível de descritores em páginas de 4 KiB. O mapa começa vazio. A primeira passagem une memória convencional, código e dados do carregador e dos serviços de boot. A segunda retira qualquer outro tipo, inclusive tipos desconhecidos. Reservas prevalecem mesmo que apareçam primeiro. O resultado contém somente bytes em [1 MiB, 512 GiB).

Os intervalos [início, fim) são positivos, ordenados e separados. Inserir une adjacências. Remover pode dividir uma região em duas. Um descritor de zero páginas alinhado não muda o mapa. Desalinhamento, estouro aritmético, capacidade insuficiente em qualquer passo ou mapa vazio geram erro sem publicar RAM parcial. O limite atual é de 256 intervalos intermediários. A ordem pode influenciar o pico de capacidade necessário.

**RAM inventariada ainda inclui memória ocupada.** Os valores na tela são truncados em MiB. Descritores marcados como runtime são tratados como reservados, inclusive quando o tipo sugere RAM convencional.

## Páginas livres e entrada no kernel

O [código de entrada do Haiku](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/boot/platform/efi/arch/x86_64/entry.S) troca a raiz da paginação, instala uma GDT e chama o kernel. No MelkorOS, o carregador troca a raiz e a pilha e faz a chamada SysV. O próprio kernel instala a GDT. A estrutura `BootInfo` é interna e versionada (versão 2), sem compatibilidade binária com `kernel_args`.

1. O linker posiciona o kernel em `0xffffffff80000000`. O carregador verifica o cabeçalho da imagem embutida, o endereço de entrada e os limites das seções. Isso valida o formato, sem autenticar a imagem.
2. Antes de sair do firmware, o carregador reserva um bloco contíguo de `LoaderData` abaixo de 4 GiB para a imagem, uma pilha de 64 KiB, quatro pilhas de emergência de 32 KiB cada, os argumentos e até 64 páginas de tabelas. O modo atual precisa de NX e paginação de quatro níveis. As entradas 0 e 3 da PAT devem ser WB e UC para RAM e vídeo, respectivamente. Veja a [referência AMD64, volume 2, capítulo 7](https://www.amd.com/content/dam/amd/en/documents/processor-tech-docs/programmer-references/24593.pdf).
3. Após `ExitBootServices`, [Frames](../boot/src/frames.rs) une somente regiões convencionais, retira sobreposições com todos os demais tipos e exclui explicitamente o bloco reservado e o framebuffer. Ainda não recupera páginas de serviços de boot. Cada retirada consome o último quadro de 4 KiB em tempo constante, sem devolução.
4. [Layout](../boot/src/paging.rs) separa código RX, constantes somente leitura e dados graváveis NX. As páginas adjacentes a cada pilha ficam sem mapeamento. O único mapeamento baixo cobre o salto que carrega CR3. O kernel remove o mapeamento e recarrega CR3 antes do teste.
5. O kernel mapeia o quadro retirado numa janela temporária, grava um padrão diferente em cada palavra de 64 bits, confere as 512 palavras, zera e desmapeia a página. Ela continua reservada. O vídeo ocupa até 64 MiB de mapeamento dedicado.

A CPU inicial mantém as interrupções mascaráveis desabilitadas. O kernel instala GDT, TSS e IDT antes de testar a página física. A [transição entre CR3 e a nova IDT](excecoes.md) ainda pode falhar sem diagnóstico. A validação de boot se limita ao emulador.

## Como verificar

`make verify` testa o alocador com 4.096 combinações de seis páginas e percorre as tabelas com uma implementação independente no host. No QEMU, o teste exige a mensagem do kernel e lê CR3, RIP, RSP, os bits NXE e WP e a primeira entrada da PML4 pelo monitor. `make smoke RAM=16384` também exercitou localmente um quadro acima de 4 GiB.

As propriedades e os defeitos usados para testar os verificadores ficam em [verify](../verify/ledger.tsv). Com a CLI 100x instalada, use `100x verify status` e `100x verify run`. Para repetir as doze mutações em cópias temporárias, execute o seguinte laço na raiz do projeto.

```sh
for id in frames paging kernel descriptors oracle exceptions; do
    100x verify mutate "$id" --edits "verify/edits/$id.json" --timeout 180 --min 100
done
```

A enumeração tem limites explícitos. Os testes de paginação e do sistema usam amostras. A comparação C++ abaixo cobre os intervalos, sem atestar equivalência do kernel inteiro.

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
