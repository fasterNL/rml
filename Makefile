.PHONY: all quick fmt fmt-check clippy clippy-no-default \
	    check-default check-no-default check-ely check-fabric check-quilt check-neoforge check-all check check-ci \
	    check-gui check-windows gui-shots \
	    build build-windows dist clean help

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

check-all: check-default check-no-default check-ely check-fabric check-quilt check-neoforge
	for feature in profiles instances instances,fabric instances,quilt instances,neoforge instances,modrinth modrinth resman resman-mods resman-resourcepacks resman-shaders resman-worlds instances,resman-worlds resman-screenshots instances,resman-screenshots resman-servers instances,resman-servers resman-plugins server,resman-plugins server,modrinth server tui tui,fabric tui,quilt tui,neoforge tui,ely gui; do cargo check --all-targets --no-default-features --features "$$feature" || exit 1; done

# Alone and with everything
check-gui:
	cargo clippy --all-targets --no-default-features --features gui -- -D warnings
	cargo clippy --all-targets --all-features -- -D warnings

# Pages of the graphical interface as pictures, to compare with the mockups
gui-shots:
	RML_GUI_SHOTS="$(CURDIR)/target/gui-shots" cargo test --features gui gui::tests
	@echo "Pictures in target/gui-shots/"

check: fmt-check clippy clippy-no-default
	cargo test --all-features
	# Not to leave a binary with fewer features in target/debug
	cargo build

check-ci: fmt-check clippy clippy-no-default check-gui check-all
	cargo test --all-features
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

dist: build build-windows
	mkdir -p dist
	cp target/release/rml dist/rml
	cp target/x86_64-pc-windows-gnu/release/rml.exe dist/rml.exe
	@echo "Artifacts in dist/:"
	@ls -la dist/

clean:
	cargo clean
	rm -rf dist

help:
	@echo "Usage: make <target>"
	@echo ""
	@echo "  quick             fmt-check, clippy and the tests matching T: make quick T=completion"
	@echo "                    (extra cargo flags: F=\"--features ...\")"
	@echo ""
	@echo "  fmt               Format code"
	@echo "  fmt-check         Check formatting"
	@echo "  clippy            Clippy (default features, -D warnings)"
	@echo "  clippy-no-default Clippy (no features, -D warnings)"
	@echo ""
	@echo "  check-default     cargo check (default: ely + fabric + quilt + neoforge)"
	@echo "  check-no-default  cargo check --no-default-features"
	@echo "  check-ely         cargo check with only 'ely'"
	@echo "  check-fabric      cargo check with only 'fabric'"
	@echo "  check-quilt       cargo check with only 'quilt'"
	@echo "  check-neoforge    cargo check with only 'neoforge'"
	@echo "  check-all         run all of the above check-* targets"
	@echo "  check             fmt-check + both clippys + test --all-features + build"
	@echo "  check-ci          full matrix, as in CI: both clippys, check-all, check-gui, 4 test runs, build"
	@echo ""
	@echo "  check-gui         Clippy with only 'gui' and with all features"
	@echo "  gui-shots         draw the pages of rml gui into target/gui-shots/, without a window"
	@echo ""
	@echo "  check-windows     cargo check --target x86_64-pc-windows-gnu, also with gui alone and everything"
	@echo "                    (requires rustup target add x86_64-pc-windows-gnu + mingw-w64)"
	@echo ""
	@echo "  build             cargo build --release (Linux)"
	@echo "  build-windows     cargo build --release --target x86_64-pc-windows-gnu"
	@echo "  dist              build + build-windows, then copy into dist/"
	@echo "  clean             cargo clean + rm -rf dist"
	@echo "  help              Show this help"
