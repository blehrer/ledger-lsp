# Neovim integration test and VHS recording in one container.
#   docker build -f editors/nvim/test/Dockerfile -t ledger-nvim .
#   docker run --rm -v "$PWD/docs/media:/work/docs/media" ledger-nvim
# Expects target/release/ledger-lsp (a Linux x86_64 build) in the context.
FROM ghcr.io/charmbracelet/vhs:v0.10.0

ARG NVIM_VERSION=v0.11.5
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates \
 && curl -fsSL "https://github.com/neovim/neovim/releases/download/${NVIM_VERSION}/nvim-linux-x86_64.tar.gz" \
    | tar -xz -C /opt \
 && ln -s /opt/nvim-linux-x86_64/bin/nvim /usr/local/bin/nvim \
 && rm -rf /var/lib/apt/lists/*

WORKDIR /work
COPY target/release/ledger-lsp /usr/local/bin/ledger-lsp
COPY editors/nvim editors/nvim
COPY tests/fixtures tests/fixtures
ENV LEDGER_LSP=/usr/local/bin/ledger-lsp
ENTRYPOINT ["editors/nvim/test/run.sh"]
