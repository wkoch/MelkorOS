# MelkorOS

Reescrita incremental do Haiku em Rust para x86-64. O primeiro alvo físico é o [HP ProBook x360 435 G7, 18Z98LA](https://www.hp.com/br-pt/shop/probook-x360-435-g7-18z98la.html).

**Primeiro marco — diagnóstico de boot.** A imagem UEFI encerra os serviços de boot, reconstrói o inventário de RAM com a política do Haiku, escreve diretamente no framebuffer e para a CPU. Hoje termina nessa tela. Ainda faltam um kernel independente, drivers, aplicações e validação no HP.

![Boot real no QEMU com 16 GiB de RAM virtual](docs/boot.png)

## Por que Melkor?

O nome vem de *O Silmarillion*, de J. R. R. Tolkien. Na música que dá origem ao mundo, Melkor resolve tocar sua própria melodia.

Do [Melkor Linux](https://melkor.wkoch.com.br/) herdamos o nome e o mascote, um tanuki com jeito de guaxinim, lenço vermelho e gosto pelo caos. Na gravura do projeto anterior, ele toca uma harpa cujas cordas viram montanhas.

*E se eu puxar esta corda aqui?*

## Executar

Em Linux x86-64, use rustup, um compilador C, GNU Make, Python 3.11+, QEMU x86 e OVMF. O arquivo `rust-toolchain.toml` fixa o Rust e o alvo UEFI. Em Debian ou Ubuntu, os pacotes do emulador são `qemu-system-x86` e `ovmf`.

```sh
make verify            # formato, Clippy, vínculos, testes, imagem e boot sem janela
make run               # abre QEMU com a imagem sem instrumentação
make smoke RAM=16384   # testa 16 GiB e salva target/boot-16384.png
cargo bench --bench memory
```

Para outra distribuição, defina `OVMF_CODE` e `OVMF_VARS` com os caminhos de um par de arquivos de firmware. Os padrões são `/usr/share/OVMF/OVMF_CODE_4M.fd` e `/usr/share/OVMF/OVMF_VARS_4M.fd`. A VM usa uma cópia temporária das variáveis e do diretório de boot. Feche a janela ao fim do diagnóstico.

`make efi` gera `target/esp/EFI/BOOT/BOOTX64.EFI`. A imagem é experimental e sem assinatura. Requer modo GOP linear RGB ou BGR de 32 bits com pelo menos 640 × 400. Se o modo ativo for incompatível, devolve o controle ao firmware. A imagem mantém a pilha e as tabelas de páginas herdadas. O teste no QEMU não comprova compatibilidade física ou com Secure Boot.

## Como evoluir

- [Portar mudanças do Haiku](docs/portar.md) explica o mapa de componentes, o relatório de mudanças e a comparação contra o C++ original.
- [Memória e desempenho](docs/memoria.md) registra invariantes, diferenças e medições.
- [Plano para o ProBook](docs/probook.md) separa características anunciadas de recursos comprovados.

O núcleo em [boot](boot/src/lib.rs) usa `no_std` e proíbe `unsafe`. [platform/uefi](platform/uefi/src/main.rs) concentra firmware, MMIO e instruções privilegiadas. As referências e os créditos do Haiku estão em [upstream](upstream/NOTICE). Veja também os [avisos de dependências](docs/dependencias.txt).
