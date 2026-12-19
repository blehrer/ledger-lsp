# syntax=docker/dockerfile:1
# Neovim integration test and VHS recording in one container.
#   docker build -f editors/nvim/test/Dockerfile -t ledger-nvim .
#   docker run --rm -v "$PWD/docs/media:/work/docs/media" ledger-nvim
# Expects target/release/ledger-lsp (a Linux x86_64 build) in the context.
FROM ghcr.io/charmbracelet/vhs:v0.10.0

# No apt: the base image's sources track Debian "stable", which moves between
# releases and breaks `apt-get update`. ADD fetches and checks the tarball.
# Bumping NVIM_VERSION means updating the checksum (and mise.toml).
ARG NVIM_VERSION=v0.11.5
ADD --checksum=sha256:b2f91117be5b5ea39edd7297156dc2a4a8df4add6c95a90809a8df19e7ab6f52 \
    https://github.com/neovim/neovim/releases/download/${NVIM_VERSION}/nvim-linux-x86_64.tar.gz /tmp/nvim.tar.gz
RUN tar -xzf /tmp/nvim.tar.gz -C /opt \
 && rm /tmp/nvim.tar.gz \
 && ln -s /opt/nvim-linux-x86_64/bin/nvim /usr/local/bin/nvim

WORKDIR /work
COPY target/release/ledger-lsp /usr/local/bin/ledger-lsp
COPY editors/nvim editors/nvim
COPY tests/fixtures tests/fixtures
ENV LEDGER_LSP=/usr/local/bin/ledger-lsp
ENTRYPOINT ["editors/nvim/test/run.sh"]
