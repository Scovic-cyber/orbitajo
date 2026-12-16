.PHONY: test build demo frontend
test:
	cargo test
build:
	stellar contract build
# One-command seeded demo: deploy to testnet, seed 3 circles, write front-end data.
demo:
	bash scripts/seed-demo.sh
frontend:
	python3 -m http.server 8000 --directory frontend
