# Recording Demos

Each GIF in `docs/media/` is recorded by [VHS](https://github.com/charmbracelet/vhs)
from a script, its tape:

| GIF | Tape | Re-recorded by CI |
| --- | --- | --- |
| `nvim-demo.gif` | [`editors/nvim/test/demo.tape`](../editors/nvim/test/demo.tape) | yes, as the `nvim-demo` artifact |
| `walk-demo.gif` | [`docs/media/walk-demo.tape`](media/walk-demo.tape) | no |
| `walk-cli-demo.gif` | [`docs/media/walk-cli-demo.tape`](media/walk-cli-demo.tape) | no |
| `related-demo.gif` | [`docs/media/related-demo.tape`](media/related-demo.tape) | no |
| `prompt-demo.gif` | [`docs/media/prompt-demo.tape`](media/prompt-demo.tape) | no |
| `specs-link-demo.gif` | [`docs/media/specs-link-demo.tape`](media/specs-link-demo.tape) | no |
| `contracts-demo.gif` | [`docs/media/contracts-demo.tape`](media/contracts-demo.tape) | no |
| `contract-walk-demo.gif` | [`docs/media/contract-walk-demo.tape`](media/contract-walk-demo.tape) | no |
| `cli-demo.gif` | [`docs/media/cli-demo.tape`](media/cli-demo.tape) | no |

On an x86_64 Linux host with Docker, `mise run test:nvim --container` records
the Neovim one. Otherwise run `vhs <tape>` from the repository root, with
`vhs`, `ttyd`, `ffmpeg`, a release build of `ledger-lsp` and, for the Neovim
tape, `nvim` on `PATH`.

## In a cloud session

A Claude Code cloud session with the default network list can't pull the VHS
image, so install the tools directly. It already has Go, `ffmpeg` and Chromium.
Use the versions in [`editors/nvim/test`](../editors/nvim/test): VHS from
`Dockerfile`, Neovim and its checksum from the last line of `versions.txt`.

```sh
tools=/tmp/demo-tools && mkdir -p $tools/bin
GOBIN=$tools/bin go install github.com/charmbracelet/vhs@v0.10.0
apt-get update && apt-get install -y ttyd fonts-jetbrains-mono

read -r version sha < <(tail -n1 editors/nvim/test/versions.txt)
curl -fsSL -o $tools/nvim.tar.gz \
  "https://github.com/neovim/neovim/releases/download/$version/nvim-linux-x86_64.tar.gz"
echo "$sha  $tools/nvim.tar.gz" | sha256sum -c - && tar -xzf $tools/nvim.tar.gz -C $tools
ln -sf $tools/nvim-linux-x86_64/bin/nvim $tools/bin/nvim

cargo build --release --locked
export PATH="$tools/bin:$PWD/target/release:/opt/pw-browsers:$PATH"
export VHS_NO_SANDBOX=true   # the session runs as root, where Chromium's sandbox can't start
vhs docs/media/cli-demo.tape
vhs editors/nvim/test/demo.tape
```

## Before committing

- Look at the frames, one every 2 seconds on a single sheet:
  `ffmpeg -i docs/media/cli-demo.gif -vf "fps=1/2,scale=640:-1,tile=3x6" -frames:v 1 /tmp/sheet.png`
- Font size 18 to 20 at a width of 1280 can be read on a phone.

To show a GIF in a pull request description, push it and link the file at that
commit, so later recordings don't change it:
`![what it shows](https://raw.githubusercontent.com/blehrer/ledger-lsp/<commit sha>/docs/media/cli-demo.gif)`.
