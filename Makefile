.PHONY: all quick fmt fmt-check clippy clippy-no-default \
	    check-default check-no-default check-ely check-fabric check-quilt check-neoforge check-forge check-all check check-ci \
	    check-gui check-windows gui-shots \
	    check-variants build build-windows dist-linux dist-windows dist clean help

# As in CI: a warning in any combination of features is an error
export CARGO_BUILD_WARNINGS = deny

all: check

quick:
	@sh scripts/quick.sh "$(T)" $(F)

fmt:
	cargo fmt

fmt-check:
	cargo fmt --check

clippy:
	cargo clippy --all-targets -- -D warnings

clippy-no-default:
	cargo clippy --all-targets --no-default-features -- -D warnings

check-default:
	cargo check --all-targets

check-no-default:
	cargo check --all-targets --no-default-features

check-ely:
	cargo check --all-targets --no-default-features --features ely

check-fabric:
	cargo check --all-targets --no-default-features --features fabric

check-quilt:
	cargo check --all-targets --no-default-features --features quilt

check-neoforge:
	cargo check --all-targets --no-default-features --features neoforge

check-forge:
	cargo check --all-targets --no-default-features --features forge

check-all: check-default check-no-default check-ely check-fabric check-quilt check-neoforge check-forge
	for feature in profiles instances instances,fabric instances,quilt instances,neoforge instances,forge instances,modrinth modrinth curseforge instances,curseforge resman resman-mods resman-resourcepacks resman-shaders resman-worlds instances,resman-worlds resman-screenshots instances,resman-screenshots resman-servers instances,resman-servers resman-plugins server,resman-plugins server,modrinth server tui tui,fabric tui,quilt tui,neoforge tui,forge tui,ely gui; do cargo check --all-targets --no-default-features --features "$$feature" || exit 1; done

# What is released besides the default, which is the command line alone, and the
# one with everything (see check-gui)
check-variants:
	cargo clippy --all-targets --features tui -- -D warnings
	cargo clippy --all-targets --features gui -- -D warnings

# Alone and with everything
check-gui:
	cargo clippy --all-targets --no-default-features --features gui -- -D warnings
	cargo clippy --all-targets --all-features -- -D warnings

# Pages of the graphical interface as pictures, to compare with the mockups
gui-shots:
	RML_GUI_SHOTS="$(CURDIR)/target/gui-shots" cargo test --features gui gui::tests
	@echo "Pictures in target/gui-shots/"

check: fmt-check clippy clippy-no-default
	cargo clippy --all-targets --all-features -- -D warnings
	cargo test --all-features
	# Not to leave a binary with fewer features in target/debug
	cargo build

check-ci: fmt-check clippy clippy-no-default check-variants check-gui check-all
	cargo test --all-features
	cargo test
	cargo test --no-default-features
	cargo test --no-default-features --features tui
	cargo test --no-default-features --features gui
	# Not to leave a binary with fewer features in target/debug
	cargo build

check-windows:
	cargo check --all-targets --target x86_64-pc-windows-gnu
	cargo check --all-targets --no-default-features --features gui --target x86_64-pc-windows-gnu
	cargo check --all-targets --all-features --target x86_64-pc-windows-gnu

build:
	cargo build --release

build-windows:
	cargo build --release --target x86_64-pc-windows-gnu

# rml-cli, rml-tui, rml-gui and rml-all: the default features and those named.
# TARGET is for a target directory set elsewhere
TARGET ?= target
variants = \
	mkdir -p dist; \
	for variant in cli: tui:tui gui:gui all:tui,gui; do \
		cargo build --release $(1) --features "$${variant\#*:}" || exit 1; \
		cp "$(2)" "dist/rml-$${variant%%:*}$(3)" || exit 1; \
	done

dist-linux:
	$(call variants,,$(TARGET)/release/rml,)

dist-windows:
	$(call variants,--target x86_64-pc-windows-gnu,$(TARGET)/x86_64-pc-windows-gnu/release/rml.exe,.exe)

dist: dist-linux dist-windows
	@echo "Artifacts in dist/:"
	@ls -la dist/

clean:
	cargo clean
	rm -rf dist

help:
	@echo "Usage: make <target>"
	@echo ""
	@echo "  quick             fmt-check, clippy and the tests matching T: make quick T=completion"
	@echo "                    (all features; others with F=\"--features ...\")"
	@echo ""
	@echo "  fmt               Format code"
	@echo "  fmt-check         Check formatting"
	@echo "  clippy            Clippy (default features, -D warnings)"
	@echo "  clippy-no-default Clippy (no features, -D warnings)"
	@echo ""
	@echo "  check-default     cargo check (default: everything but tui and gui)"
	@echo "  check-no-default  cargo check --no-default-features"
	@echo "  check-ely         cargo check with only 'ely'"
	@echo "  check-fabric      cargo check with only 'fabric'"
	@echo "  check-quilt       cargo check with only 'quilt'"
	@echo "  check-neoforge    cargo check with only 'neoforge'"
	@echo "  check-forge       cargo check with only 'forge'"
	@echo "  check-all         run all of the above check-* targets"
	@echo "  check             fmt-check + three clippys + test --all-features + build"
	@echo "  check-ci          full matrix, as in CI: both clippys, check-all, check-gui, 5 test runs, build"
	@echo ""
	@echo "  check-variants    Clippy with the default features and 'tui' or 'gui'"
	@echo "  check-gui         Clippy with only 'gui' and with all features"
	@echo "  gui-shots         draw the pages of rml gui into target/gui-shots/, without a window"
	@echo ""
	@echo "  check-windows     cargo check --target x86_64-pc-windows-gnu, also with gui alone and everything"
	@echo "                    (requires rustup target add x86_64-pc-windows-gnu + mingw-w64)"
	@echo ""
	@echo "  build             cargo build --release (Linux)"
	@echo "  build-windows     cargo build --release --target x86_64-pc-windows-gnu"
	@echo "                    (the command line alone; more with cargo build --release --features tui,gui)"
	@echo "  dist-linux        dist/rml-cli, rml-tui, rml-gui and rml-all"
	@echo "  dist-windows      the same for Windows, as .exe"
	@echo "  dist              both"
	@echo "  clean             cargo clean + rm -rf dist"
	@echo "  help              Show this help"
