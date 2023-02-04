SHELL := /bin/zsh
CARGO := cargo
BIN := target/release/runway-weave
TSC := $(shell command -v tsc 2>/dev/null || echo /Users/aneeshkrishna/.local/share/dev-toolkit/npm/bin/tsc)
PYTHON := python3
DOT := dot

.PHONY: all bootstrap doctor build test demo portfolio-demo acceptance verify \
        neg-controls docs loc-audit release clean

all: build

bootstrap:
	@echo "Checking required toolchains..."
	@$(CARGO) --version
	@rustc --version
	@$(PYTHON) --version
	@node --version
	@test -x "$(TSC)" || (echo "TypeScript compiler tsc not found" && exit 1)
	@command -v $(DOT) >/dev/null || (echo "Graphviz dot not found" && exit 1)
	@echo "Bootstrap checks complete."

doctor: build
	@$(BIN) doctor

build:
	@$(CARGO) build --workspace --release
	@if [ -d web/src ]; then "$(TSC)" -p web/tsconfig.json; fi

test:
	@$(CARGO) test --workspace

demo: build
	@echo "Starting Runway Weave interactive operations studio on http://127.0.0.1:8790 ..."
	@$(BIN) serve --host 127.0.0.1 --port 8790 --web-dir web

portfolio-demo: build
	@$(BIN) portfolio-demo --out-dir evidence/portfolio_demo

acceptance: build
	@$(BIN) acceptance --out-dir evidence/acceptance_bundle

verify: build
	@$(BIN) verify --bundle evidence/acceptance_bundle --out evidence/verification_report.json

neg-controls: build
	@$(BIN) neg-controls --bundle evidence/acceptance_bundle --out evidence/neg_controls_report.json

docs:
	@$(PYTHON) scripts/render_diagrams.py
	@$(PYTHON) scripts/lint_docs.py

loc-audit:
	@$(PYTHON) scripts/loc_audit.py

release: verify neg-controls docs
	@echo "Release bundle verified and documentation checks passed."

clean:
	@$(CARGO) clean
	@rm -rf web/dist
