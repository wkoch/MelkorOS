// As portas usam IST. A CPU salva SS, RSP, RFLAGS, CS e RIP.
// Normalizamos o erro antes do vetor para formar o Fault de sete palavras.
.section .rodata
.p2align 3
.global melkor_vectors
melkor_vectors:

.text
.altmacro
.macro vector n
    .pushsection .rodata
    .quad .Lentry\n
    .popsection
.Lentry\n:
    .if \n < 32
        .if (({error_mask} >> \n) & 1) == 0
            push 0
        .endif
    .else
        push 0
    .endif
    push \n
    jmp .Lfatal
.endm
.set number, 0
.rept 256
    vector %number
    .set number, number+1
.endr
.noaltmacro

.Lfatal:
    cld
    mov rsi, cr2
    // Só o primeiro evento desenha o diagnóstico. Sem retorno ou locks.
    mov al, 1
    xchg byte ptr [rip + .Lentered], al
    test al, al
    jnz .Lstop
    mov rdi, rsp
    and rsp, -16
    call {handler}
.Lstop:
    cli
    hlt
    jmp .Lstop

.bss
.Lentered:
    .byte 0
