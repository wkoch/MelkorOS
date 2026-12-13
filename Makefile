TARGET := x86_64-unknown-uefi
BARE := x86_64-unknown-none
KERNEL := $(BARE)/release/melkor-kernel
IMAGE := $(TARGET)/release/melkor.efi
RAM ?= 256

.PHONY: check kernel kernel-test efi smoke run verify
kernel kernel-test: DIR = $(if $(filter kernel-test,$@),target/qemu,target)
kernel kernel-test:
	cargo build --locked --release -p melkor-kernel --target $(BARE) --target-dir $(DIR) $(if $(filter kernel-test,$@),--features qemu)
	objcopy -O binary $(DIR)/$(KERNEL) $(DIR)/kernel.bin

check: kernel-test
	python3 tools/haiku.py
	python3 tools/test_haiku.py
	cargo fmt --all -- --check
	cargo clippy --locked -p melkor-boot --all-targets -- -D warnings
	cargo clippy --locked -p melkor-kernel --target $(BARE) --features qemu -- -D warnings
	MELKOR_KERNEL="$(CURDIR)/target/qemu/kernel.bin" cargo clippy --locked -p melkor-uefi --target $(TARGET) --features qemu -- -D warnings
	cargo test --locked

efi: kernel
	MELKOR_KERNEL="$(CURDIR)/target/kernel.bin" cargo build --locked --release -p melkor-uefi --target $(TARGET)
	install -Dm644 target/$(IMAGE) target/esp/EFI/BOOT/BOOTX64.EFI

smoke: kernel-test
	MELKOR_KERNEL="$(CURDIR)/target/qemu/kernel.bin" cargo build --locked --release -p melkor-uefi --target $(TARGET) --features qemu --target-dir target/qemu
	python3 tools/qemu.py target/qemu/$(IMAGE) $(RAM)

run: efi
	python3 tools/qemu.py target/esp/EFI/BOOT/BOOTX64.EFI $(RAM) --interactive

verify: check efi smoke
