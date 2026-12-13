# MelkorOS

Reescrita incremental do Haiku em Rust para x86-64. O primeiro alvo físico é o [HP ProBook x360 435 G7, 18Z98LA](https://www.hp.com/br-pt/shop/probook-x360-435-g7-18z98la.html).

**Terceiro marco — diagnóstico de exceções.** Após a transição do UEFI, o kernel Rust instala suas tabelas de descritores e quatro pilhas de emergência. No boot normal, verifica uma página física de 4 KiB e mostra o resultado. Em caso de exceção, exibe o motivo e para a CPU. O QEMU já exercita falta de página, instrução inválida e falha dupla. Interrupções de dispositivos, drivers, aplicações e validação no HP seguem pendentes.

![Boot no QEMU com 16 GiB de RAM virtual](docs/boot.png)

## Por que Melkor?

O nome vem de *O Silmarillion*, de J. R. R. Tolkien. Na música que dá origem ao mundo, Melkor resolve tocar sua própria melodia.

Do [Melkor Linux](https://melkor.wkoch.com.br/) herdamos o nome e o mascote, um tanuki com jeito de guaxinim, lenço vermelho e gosto pelo caos. Na gravura do projeto anterior, ele toca uma harpa cujas cordas viram montanhas.

*E se eu puxar esta corda aqui?*

## Executar

Em Linux x86-64, use rustup, um compilador C, GNU Make, binutils (objcopy), Python 3.11+, QEMU x86 e OVMF. O arquivo `rust-toolchain.toml` fixa o Rust e os alvos do carregador e do kernel. Em Debian ou Ubuntu, os pacotes do emulador são `qemu-system-x86` e `ovmf`.

```sh
make kernel            # gera o ELF e target/kernel.bin
make verify            # formato, Clippy, vínculos, testes, imagem, boot e três exceções
make faults            # executa as três variantes de teste isoladas no QEMU
make fault-page        # salva target/fault-page-256.png com a RAM padrão
make run               # abre QEMU com a imagem sem instrumentação
make smoke RAM=16384   # testa 16 GiB e salva target/boot-16384.png
cargo bench --bench memory
```

Para outra distribuição, defina `OVMF_CODE` e `OVMF_VARS` com os caminhos de um par de arquivos de firmware. Os padrões são `/usr/share/OVMF/OVMF_CODE_4M.fd` e `/usr/share/OVMF/OVMF_VARS_4M.fd`. A VM usa uma cópia temporária das variáveis e do diretório de boot. Feche a janela ao fim do diagnóstico.

`make efi` gera `target/esp/EFI/BOOT/BOOTX64.EFI`. A imagem é experimental e sem assinatura. Requer modo GOP linear RGB ou BGR de 32 bits com pelo menos 640 × 400. Se o modo ativo for incompatível, devolve o controle ao firmware. O carregador exige NX, paginação em quatro níveis e uma PAT compatível. A imagem do kernel está embutida no EFI. O teste no QEMU não comprova compatibilidade física ou com Secure Boot.

## Como evoluir

- [Portar mudanças do Haiku](docs/portar.md) explica o mapa de componentes, o relatório de mudanças e a comparação contra o C++ original.
- [Memória e desempenho](docs/memoria.md) registra invariantes, diferenças e medições.
- [Exceções x86-64](docs/excecoes.md) descreve as pilhas de emergência, o diagnóstico e os testes no QEMU.
- [Plano para o ProBook](docs/probook.md) separa características anunciadas de recursos comprovados.

O núcleo em [boot](boot/src/lib.rs) usa `no_std` e proíbe `unsafe`. [platform/uefi](platform/uefi/src/main.rs) concentra a interação com o firmware. O [kernel](kernel/src/main.rs) controla a memória virtual e escreve diretamente no framebuffer. As referências e os créditos do Haiku estão em [upstream](upstream/NOTICE). Veja também os [avisos de dependências](docs/dependencias.txt).
