# Diagnóstico de exceções x86-64

Após assumir a paginação, a CPU inicial instala uma GDT com segmentos de código e dados, carrega a TSS e ativa uma IDT com 256 portas. O [código Rust seguro](../kernel/src/lib.rs) constrói os descritores. As [instruções privilegiadas](../kernel/src/exceptions.rs) ficam separadas das regras verificáveis no host.

**Limite durante a transição.** Entre a troca de CR3 e a execução de `lidt`, a IDT do firmware pode estar inacessível. Uma exceção ou uma interrupção não mascarável nesse intervalo pode reiniciar a máquina sem diagnóstico. A CPU mantém `IF=0` inclusive depois da instalação. Ainda não há tratamento de IRQs de dispositivos.

## O que acontece em uma falha

A TSS contém quatro endereços de topo de pilha na Interrupt Stack Table (IST). Cada pilha ocupa 32 KiB, com páginas de guarda sem mapeamento. A falha dupla usa IST1, as exceções comuns usam IST2, a interrupção não mascarável usa IST3 e a exceção de máquina usa IST4.

A [entrada em assembly](../kernel/src/entry.S) empilha zero quando a CPU não fornece código de erro. O quadro resultante contém, em ordem, vetor, erro, RIP, CS, RFLAGS, RSP e SS. O tratador captura também CR2 para localizar uma falta de página. A primeira entrada tenta desenhar o diagnóstico e para a CPU. Se outra exceção interromper o diagnóstico, o caminho de reentrada para a CPU e a tela pode ficar incompleta.

![Falta de página provocada na guarda da pilha principal no QEMU com 256 MiB](fault-page.png)

## Relação com o Haiku

- [InterruptDescriptor::Generate](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/kernel/arch/x86/64/descriptors.cpp#L336-L344) usa IST1 para falha dupla e permite a instrução de breakpoint em DPL3. Mantemos IST1, acrescentamos as outras três pilhas e usamos DPL0 em todas as portas enquanto o sistema executa apenas no kernel.
- [interrupts.S](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/kernel/arch/x86/64/interrupts.S#L140-L197) distingue vetores com e sem erro da CPU. O MelkorOS também reserva o erro fornecido pela CPU para os vetores 21, 29 e 30. O quadro mínimo só serve ao diagnóstico e não preserva o contexto completo para retorno.
- [x86_page_fault_exception](https://github.com/haiku/haiku/blob/08065e7274cf8df4f54412143a7ff3e7991fc0ba/src/system/kernel/arch/x86/arch_int.cpp#L287-L378) pode encaminhar uma falta ao gerenciador de memória virtual. No MelkorOS toda falta ainda é fatal.

## Como reproduzir

`make verify` inclui o boot normal e os três casos abaixo. `make -j4 smoke faults RAM=16384` repete os quatro boots com 16 GiB de RAM virtual. Cada variante usa seu próprio diretório em `target/`. A imagem de `make efi` não inclui os gatilhos nem a saída de depuração do QEMU.

| Comando | Evento provocado | Vetor | Erro | Pilha |
| --- | --- | ---: | --- | --- |
| `make fault-page` | Escrita no último byte da guarda abaixo da pilha principal | 14 (#PF) | 2 | IST2 |
| `make fault-opcode` | Execução de `ud2` | 6 (#UD) | 0 inserido pelo código de entrada | IST2 |
| `make fault-double` | Porta de #PF marcada ausente antes da mesma escrita, provocando #NP durante a entrega | 8 (#DF) | 0 da CPU | IST1 |

O [verificador](../tools/qemu.py) lê pelo monitor do QEMU as bases e os limites das tabelas, os registradores e as sete palavras na pilha. Compara o quadro com a mensagem emitida pelo kernel e verifica em qual pilha o tratador parou. Para #PF, exige também que CR2 seja `0xffffffff81ffffff`. Os três casos passaram com 256 MiB e 16 GiB no QEMU com OVMF. NMI, exceção de máquina, múltiplas CPUs e o ProBook físico continuam sem validação.
