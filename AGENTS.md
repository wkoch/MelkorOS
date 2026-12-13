# MelkorOS

- Para cada porte ou extensão, siga [docs/portar.md](docs/portar.md). Registre em [upstream/haiku.toml](upstream/haiku.toml) revisão, símbolos, arquivos, testes e diferenças. Não avance revisões de componentes que não foram examinados.
- Separe regras testáveis no host de firmware, arquitetura e drivers. Use Rust seguro por padrão. Justifique cada bloco unsafe com as condições que o tornam válido. Evite dependências do HP no núcleo genérico.
- Explicite o contrato observável, teste a paridade e documente desvios. Mudanças de desempenho precisam de uma medição comparável. Diferencie teste no host, QEMU e hardware real.
- Rode make verify e os testes diferenciais aplicáveis. Mantenha imagens de teste isoladas das imagens para hardware.
