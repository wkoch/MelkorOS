# Alvo físico — HP ProBook x360 435 G7

A [ficha brasileira do SKU 18Z98LA](https://www.hp.com/br-pt/shop/probook-x360-435-g7-18z98la.html) descreve a configuração de fábrica. A unidade física ainda precisa de inventário. Não deduza IDs PCI, ACPI, controladores internos ou versão de firmware apenas pelo nome comercial.

| Área | Especificação anunciada ou necessidade | Critério de validação física |
| --- | --- | --- |
| CPU e RAM | Ryzen 5 4500U, 6 núcleos, 16 GB DDR4-3200 | Conferir mapa UEFI e reservas, ativar APIC, temporizador e depois os seis núcleos |
| Vídeo | Radeon integrada, tela 1920 × 1080 sensível ao toque | Registrar modo e stride GOP, testar saída nativa, brilho e retomada |
| Disco | SSD PCIe NVMe de 256 GB | Enumerar via PCI, identificar namespace e validar leitura em mídia de teste antes de implementar escrita |
| Entrada | Teclado, clickpad multitoque, toque, modo conversível | Descobrir transportes ACPI, USB ou I²C e validar eventos, rotação e modo tablet |
| Rede | Intel AX200 Wi-Fi 6 e Bluetooth 5 | Verificar IDs e firmware, inicialização de cada função e reconexão |
| Energia e periféricos | ACPI, bateria, tampa, USB, áudio e câmera | Inventariar dispositivos e testar estados de energia, áudio, captura e suspensão |

## Próximas entregas

1. Localizar a RSDP pelo UEFI, validar a XSDT e ler a MADT para identificar processadores e controladores de interrupções. Conferir a topologia no QEMU antes de habilitar o APIC e o temporizador. Os [testes de exceções](excecoes.md) já cobrem a CPU inicial no emulador.
2. Coletar no HP a versão do firmware, modo GOP, tabelas ACPI e IDs de hardware. Remover números de série e endereços identificadores dos registros compartilhados. Preparar uma mídia removível de diagnóstico compatível com a política de boot da máquina.
3. Levar interrupções, temporização, SMP, PCI, USB e armazenamento até um sistema de arquivos de teste. Registrar evidência por dispositivo.
4. Acompanhar as interfaces do Haiku por subsistema. Priorizar processos, chamadas de sistema, IPC, VFS/BFS, kits e servidores gráficos. Testar compatibilidade de API, ABI e formatos separadamente.

Uma tela no OVMF comprova apenas a transição inicial no emulador. A integração com o hardware e a compatibilidade com aplicativos Haiku seguem em aberto.
