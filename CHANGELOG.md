# Changelog

## [0.8.0](https://github.com/blehrer/speckit-ls/compare/speckit-ls-v0.7.0...speckit-ls-v0.8.0) (2026-12-27)


### ⚠ BREAKING CHANGES

* rename ledger-lsp to speckit-ls ([#53](https://github.com/blehrer/speckit-ls/issues/53))

### Features

* rename ledger-lsp to speckit-ls ([#53](https://github.com/blehrer/speckit-ls/issues/53)) ([fde2fcb](https://github.com/blehrer/speckit-ls/commit/fde2fcb2c51709b510685fa9144f80b7e11b6bf3))

## [0.7.0](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.6.0...ledger-lsp-v0.7.0) (2026-12-27)


### Features

* copy a question about what a change could affect ([#51](https://github.com/blehrer/ledger-lsp/issues/51)) ([77afe24](https://github.com/blehrer/ledger-lsp/commit/77afe244b34fd2665396eb5ff117cb839af78cdf))
* follow a specs link to another repository ([#47](https://github.com/blehrer/ledger-lsp/issues/47)) ([528b095](https://github.com/blehrer/ledger-lsp/commit/528b095ff788b19384137affe7d61a6eb73c7010))
* list the places that may depend on an item without citing it ([#50](https://github.com/blehrer/ledger-lsp/issues/50)) ([14f6eb6](https://github.com/blehrer/ledger-lsp/commit/14f6eb605445d1fa47318c33bfa55f3ed8dfd6ad))
* read paths to contract files as references ([#52](https://github.com/blehrer/ledger-lsp/issues/52)) ([c3c4811](https://github.com/blehrer/ledger-lsp/commit/c3c48114f83fce8880c18c2b768e36737fbb6eca))

## [0.6.0](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.5.2...ledger-lsp-v0.6.0) (2026-12-26)


### Features

* walk from a whole feature, and `ledger-lsp walk` for several steps ([#41](https://github.com/blehrer/ledger-lsp/issues/41)) ([abd0687](https://github.com/blehrer/ledger-lsp/commit/abd06873edea0a0b0a012663363003294a833d44))
* walk what cites an item, and what it cites, step by step ([#40](https://github.com/blehrer/ledger-lsp/issues/40)) ([c4d2725](https://github.com/blehrer/ledger-lsp/commit/c4d2725ad80f89f8d21b54cd0601b0bae3217d46))

## [0.5.2](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.5.1...ledger-lsp-v0.5.2) (2026-12-26)


### Bug Fixes

* read a line about a checkbox task as a citation, not a definition ([#39](https://github.com/blehrer/ledger-lsp/issues/39)) ([fba15ca](https://github.com/blehrer/ledger-lsp/commit/fba15caa6dc4d48998a4bd100822bc8b7131d96c))

## [0.5.1](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.5.0...ledger-lsp-v0.5.1) (2026-12-26)


### Bug Fixes

* find story-id headings, ranges and code citations ([#36](https://github.com/blehrer/ledger-lsp/issues/36)) ([80e2c02](https://github.com/blehrer/ledger-lsp/commit/80e2c02cbb68ba39ab0769ee692014c81edbe155))

## [0.5.0](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.4.0...ledger-lsp-v0.5.0) (2026-12-26)


### Features

* find references in TypeScript comments and strings ([#28](https://github.com/blehrer/ledger-lsp/issues/28)) ([33fb617](https://github.com/blehrer/ledger-lsp/commit/33fb617a11aa19a1cc2bea64864ef00bd58108f0))

## [0.4.0](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.3.0...ledger-lsp-v0.4.0) (2026-12-23)


### Features

* find an id by name, and benchmark Claude Code's LSP tool ([#24](https://github.com/blehrer/ledger-lsp/issues/24)) ([ab5e177](https://github.com/blehrer/ledger-lsp/commit/ab5e177a781e0b56a7a9ecf0ef07e0cf41e65fd1))


### Bug Fixes

* **hook:** report a file directly under specs/ ([#22](https://github.com/blehrer/ledger-lsp/issues/22)) ([46c7485](https://github.com/blehrer/ledger-lsp/commit/46c74854e943c01bf5eac5804320f6ef6365854c))

## [0.3.0](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.2.0...ledger-lsp-v0.3.0) (2026-12-21)


### Features

* ledger-lsp for agents, queries and edit hook (spec 004) ([#14](https://github.com/blehrer/ledger-lsp/issues/14)) ([8ee2b69](https://github.com/blehrer/ledger-lsp/commit/8ee2b694c733fa1c9a1e7822c65e54d8acd3e671))

## [0.2.0](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.1.1...ledger-lsp-v0.2.0) (2026-12-20)


### Features

* complete entity references (spec 002) ([#9](https://github.com/blehrer/ledger-lsp/issues/9)) ([a2e894d](https://github.com/blehrer/ledger-lsp/commit/a2e894db9781585ffacc3cbb81c0786a9a621201))

## [0.1.1](https://github.com/blehrer/ledger-lsp/compare/ledger-lsp-v0.1.0...ledger-lsp-v0.1.1) (2026-12-20)


### Bug Fixes

* **ci:** squash-merge the release PR ([#7](https://github.com/blehrer/ledger-lsp/issues/7)) ([7af45ef](https://github.com/blehrer/ledger-lsp/commit/7af45ef8b133b59e385ff10996c09394fb566660))
* **release:** build on Windows, and allow finishing a release by hand ([cdd2a9b](https://github.com/blehrer/ledger-lsp/commit/cdd2a9b8510a0ec295d510f335244ca4a01f9118))
* **release:** build on Windows, and allow finishing a release by hand ([3372bbd](https://github.com/blehrer/ledger-lsp/commit/3372bbd3fa406afc11d34ad2c022c1fe21fb6abb))

## [0.1.0](https://github.com/blehrer/ledger-lsp/commits/ledger-lsp-v0.1.0) (2026-12-19)


### Features

* check command, corpus eval, and real-world definition forms ([66f484a](https://github.com/blehrer/ledger-lsp/commit/66f484abfaadae90ffe9cf488267c4253eebc783))
* **check:** add --strict to fail on warnings; lint:specs uses it ([307f37b](https://github.com/blehrer/ledger-lsp/commit/307f37b4c61765b8a30770c949dfce8bd327256c))
* ledger-lsp core, SpecKit scaffolding and stdio e2e tests ([0ec4ad0](https://github.com/blehrer/ledger-lsp/commit/0ec4ad0a1f3a419b75b1fc10a4e27c455c02cfd3))
* ledger-lsp, a language server for Spec Kit references, with Neovim and VS Code clients ([30f6f72](https://github.com/blehrer/ledger-lsp/commit/30f6f72da2c4096e95cb5e98cc297195d8ee4fdb))
* **nvim:** Neovim plugin, headless e2e, container and VHS demo ([f044f3c](https://github.com/blehrer/ledger-lsp/commit/f044f3c71cb9269f0acb23fd41f56ad09cf8bf8f))
* **vscode:** VS Code extension with an extension-host e2e test ([354572e](https://github.com/blehrer/ledger-lsp/commit/354572e14de0cc9836084a4bc8f4a4e1466d4678))


### Bug Fixes

* **ci:** fetch neovim with ADD instead of apt in the e2e image ([d0cdfc0](https://github.com/blehrer/ledger-lsp/commit/d0cdfc04f716afb44ddadd9ad34c11df9cfdca10))
* **ci:** give the changes job read access to contents ([ec578e1](https://github.com/blehrer/ledger-lsp/commit/ec578e15a7d51645a6d9347901feec9ccd5b0590))
* **ci:** keep .env, .secrets and .vars out of local act runs ([9fa1928](https://github.com/blehrer/ledger-lsp/commit/9fa192822254ee0ef2989fa85902286eafbdea8e))
* **nvim:** use specs/ as a root marker ([1a91e9b](https://github.com/blehrer/ledger-lsp/commit/1a91e9b8f13374a250745eb327f03c4d0cf7dccd))
* **server:** keep file changes that arrive during the first scan ([1a2d98c](https://github.com/blehrer/ledger-lsp/commit/1a2d98c6db1a381625b4bea877fd1c69945d8c3e))
* **syntax:** inline triple backticks no longer open a fence ([cc63d17](https://github.com/blehrer/ledger-lsp/commit/cc63d172b249f023c43125fb948b7456726ef778))
* **test:** fail clearly when test:nvim --container runs off x86_64 Linux ([bac0738](https://github.com/blehrer/ledger-lsp/commit/bac0738a00a05f73d1b36abc139b818683b90d5b))


### Documentation

* explain releases, and force the first release to 0.1.0 ([d5e760a](https://github.com/blehrer/ledger-lsp/commit/d5e760a074de727d8a1b29d76d3671ceff09dc0f))
