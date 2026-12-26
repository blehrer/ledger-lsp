# Neovim integration test and VHS recording in one container.
#   NVIM_VERSION=v0.12.7 mise run test:nvim --container   (default: newest)
# Expects target/release/ledger-lsp (a Linux x86_64 build) in the context.
FROM ghcr.io/charmbracelet/vhs:v0.10.0

# No apt: the base image's sources track Debian "stable", which moves between
# releases and breaks `apt-get update`. ADD fetches the tarball; sha256sum
# checks it. Versions and checksums live in versions.txt; mise passes them.
ARG NVIM_VERSION
ARG NVIM_SHA256
ADD https://github.com/neovim/neovim/releases/download/${NVIM_VERSION}/nvim-linux-x86_64.tar.gz /tmp/nvim.tar.gz
RUN echo "${NVIM_SHA256}  /tmp/nvim.tar.gz" | sha256sum -c - \
 && tar -xzf /tmp/nvim.tar.gz -C /opt \
 && rm /tmp/nvim.tar.gz \
 && ln -s /opt/nvim-linux-x86_64/bin/nvim /usr/local/bin/nvim

WORKDIR /work
COPY target/release/ledger-lsp /usr/local/bin/ledger-lsp
COPY editors/nvim editors/nvim
COPY tests/fixtures tests/fixtures
COPY tests/walk tests/walk
ENV LEDGER_LSP=/usr/local/bin/ledger-lsp
# Isolates Neovim from any other config (constitution: Documentation
# Conventions); the host run sets the same name on its nvim command.
ENV NVIM_APPNAME=nvim.ledger-lsp
ENTRYPOINT ["editors/nvim/test/run.sh"]
