# One check command for the agent and CI.
check: lint test backlog

lint:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

test:
	cargo test

backlog:
	python3 scripts/check_project.py .

.PHONY: check lint test backlog
