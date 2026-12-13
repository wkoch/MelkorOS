TARGET := x86_64-unknown-uefi
BUILD := cargo build --locked --release -p melkor-uefi --target $(TARGET)
IMAGE := target/$(TARGET)/release/melkor.efi
RAM ?= 256

.PHONY: check efi smoke run verify
check:
	python3 tools/haiku.py
	python3 tools/test_haiku.py
	cargo fmt --all -- --check
	cargo clippy --locked -p melkor-boot --all-targets -- -D warnings
	cargo clippy --locked -p melkor-uefi --target $(TARGET) --features qemu -- -D warnings
	cargo test --locked

efi:
	$(BUILD)
	install -Dm644 $(IMAGE) target/esp/EFI/BOOT/BOOTX64.EFI

smoke:
	$(BUILD) --features qemu --target-dir target/qemu
	python3 tools/qemu.py target/qemu/$(TARGET)/release/melkor.efi $(RAM)

run: efi
	python3 tools/qemu.py target/esp/EFI/BOOT/BOOTX64.EFI $(RAM) --interactive

verify: check efi smoke
