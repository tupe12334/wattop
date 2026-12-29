# Changelog

## [0.7.0](https://github.com/tupe12334/wattop/compare/wattop-v0.6.6...wattop-v0.7.0) (2026-12-29)


### Features

* **app:** add one error type and a leveled logger to the menu-bar app ([#52](https://github.com/tupe12334/wattop/issues/52)) ([b659c8a](https://github.com/tupe12334/wattop/commit/b659c8a1171ac52a20ffc8ec46551780a1140327))

## [0.6.6](https://github.com/tupe12334/wattop/compare/wattop-v0.6.5...wattop-v0.6.6) (2026-12-28)


### Bug Fixes

* **app:** restart the menu-bar app when the sampler loop hangs ([#46](https://github.com/tupe12334/wattop/issues/46)) ([88d4715](https://github.com/tupe12334/wattop/commit/88d4715108d84b68f46156037953838c4cf14380)), closes [#41](https://github.com/tupe12334/wattop/issues/41)

## [0.6.5](https://github.com/tupe12334/wattop/compare/wattop-v0.6.4...wattop-v0.6.5) (2026-12-28)


### Bug Fixes

* **widget:** disambiguate cos call in LoopRing point ([#53](https://github.com/tupe12334/wattop/issues/53)) ([4ed3baf](https://github.com/tupe12334/wattop/commit/4ed3baf525e3bc9e9f470979db4df15d8721a0b1))

## [0.6.4](https://github.com/tupe12334/wattop/compare/wattop-v0.6.3...wattop-v0.6.4) (2026-12-28)


### Bug Fixes

* **widget:** close widget build and reload follow-ups from [#18](https://github.com/tupe12334/wattop/issues/18) ([#40](https://github.com/tupe12334/wattop/issues/40)) ([18f3287](https://github.com/tupe12334/wattop/commit/18f328741b3150c04fd32fa1b102fa239070a750))

## [0.6.3](https://github.com/tupe12334/wattop/compare/wattop-v0.6.2...wattop-v0.6.3) (2026-12-28)


### Bug Fixes

* **deps:** update serde_json to 1.0.157 for RUSTSEC-2026-0649/0650 ([#31](https://github.com/tupe12334/wattop/issues/31)) ([0152be8](https://github.com/tupe12334/wattop/commit/0152be8f9bbefced647decd9c1734442e53e8b99))

## [0.6.2](https://github.com/tupe12334/wattop/compare/wattop-v0.6.1...wattop-v0.6.2) (2026-12-28)


### Documentation

* add cross-link to related project moadim.io ([#11](https://github.com/tupe12334/wattop/issues/11)) ([69e1f51](https://github.com/tupe12334/wattop/commit/69e1f517bb623e30aa2c8e203aaf31da3292ec59))
* fix validation findings ([#10](https://github.com/tupe12334/wattop/issues/10)) ([e5a48b7](https://github.com/tupe12334/wattop/commit/e5a48b76801b08143d38665dd702f64446623414))
* list what the pre-push hook runs and say the sidecar is built once ([#30](https://github.com/tupe12334/wattop/issues/30)) ([78a4363](https://github.com/tupe12334/wattop/commit/78a43634820a9c243101fd46cc1c1784d98c96e5)), closes [#27](https://github.com/tupe12334/wattop/issues/27)

## [0.6.1](https://github.com/tupe12334/wattop/compare/wattop-v0.6.0...wattop-v0.6.1) (2026-12-28)


### Documentation

* say when a release PR waits for the next push, and how a release recovers ([#28](https://github.com/tupe12334/wattop/issues/28)) ([8b2c90d](https://github.com/tupe12334/wattop/commit/8b2c90db6d48f4e53fcf6ad6f5da05678be36adc)), closes [#24](https://github.com/tupe12334/wattop/issues/24)

## [0.6.0](https://github.com/tupe12334/wattop/compare/wattop-v0.5.0...wattop-v0.6.0) (2026-12-21)


### Features

* show one of three power views in the menu bar, with a native menu ([#35](https://github.com/tupe12334/wattop/issues/35)) ([23e5ab7](https://github.com/tupe12334/wattop/commit/23e5ab74d835154bb453d270cbad7622f233ec58))

## [0.5.0](https://github.com/tupe12334/wattop/compare/wattop-v0.4.1...wattop-v0.5.0) (2026-11-29)


### Features

* add the Power Flow desktop widget ([#18](https://github.com/tupe12334/wattop/issues/18)) ([5f3395c](https://github.com/tupe12334/wattop/commit/5f3395c0c2a6bd1dc8f7bcdc747a6236aaba84eb))
* draw the ports panel as an open laptop ([#17](https://github.com/tupe12334/wattop/issues/17)) ([a6c0e94](https://github.com/tupe12334/wattop/commit/a6c0e943997714f1cdbc457fbc3cf00032a911f8))


### Bug Fixes

* **ci:** find the release PR by its label before merging it ([#25](https://github.com/tupe12334/wattop/issues/25)) ([5287069](https://github.com/tupe12334/wattop/commit/5287069bf2fe1132874b35f141b99fb36ed72d66))


### Documentation

* add dashboard video and screenshots to the README ([#14](https://github.com/tupe12334/wattop/issues/14)) ([485e98e](https://github.com/tupe12334/wattop/commit/485e98e2ffdeb547e39c835264c6e23c97d868ec))

## [0.4.1](https://github.com/tupe12334/wattop/compare/wattop-v0.4.0...wattop-v0.4.1) (2026-11-12)


### Bug Fixes

* keep 0 W power-out ports out of the charger ports ([7d5d909](https://github.com/tupe12334/wattop/commit/7d5d909518bd17c7b942facb1c1ca9f164d453ea))

## [0.4.0](https://github.com/tupe12334/wattop/compare/wattop-v0.3.4...wattop-v0.4.0) (2026-11-12)


### Features

* show USB-C port power out, e.g. a charging phone ([eb22146](https://github.com/tupe12334/wattop/commit/eb22146f410c914ab80b5ec3be87e368a3816b15))

## [0.3.4](https://github.com/tupe12334/wattop/compare/wattop-v0.3.3...wattop-v0.3.4) (2026-11-08)


### Bug Fixes

* hide charger-too-weak warning while holding, build docs.rs for macOS ([276739e](https://github.com/tupe12334/wattop/commit/276739e4a081e839eb7f6bc165cb039caecd33ee))

## [0.3.3](https://github.com/tupe12334/wattop/compare/wattop-v0.3.2...wattop-v0.3.3) (2026-11-08)


### Bug Fixes

* hold state at full charge instead of flipping charge/discharge ([60757e4](https://github.com/tupe12334/wattop/commit/60757e496315f9a7182a67a3041a6d9e1b4091e7))

## [0.3.2](https://github.com/tupe12334/wattop/compare/wattop-v0.3.1...wattop-v0.3.2) (2026-11-07)


### Bug Fixes

* dmg background shows in Finder, light readable design ([e60b643](https://github.com/tupe12334/wattop/commit/e60b6431dbfc443578b6f9955f393282622abe05))


### Documentation

* Mac App Store readiness checklist and sandbox spike results ([6ed237f](https://github.com/tupe12334/wattop/commit/6ed237f4be3c326602b467b1c76f53d2e5749b11))

## [0.3.1](https://github.com/tupe12334/wattop/compare/wattop-v0.3.0...wattop-v0.3.1) (2026-11-07)


### Bug Fixes

* seal app bundle with ad-hoc signature, laid-out dmg ([3b0a003](https://github.com/tupe12334/wattop/commit/3b0a0036f23ec4c07fb5e2c70d2909fdd76804f3))

## [0.3.0](https://github.com/tupe12334/wattop/compare/wattop-v0.2.0...wattop-v0.3.0) (2026-11-07)


### Features

* battery bar as ▰▱ segments with forward/backward pulse ([d8cecd0](https://github.com/tupe12334/wattop/commit/d8cecd03e97a2ff00dfd89fbd158e72bd4704ff6))
* every install path gets the menu-bar app ([b18c325](https://github.com/tupe12334/wattop/commit/b18c32554ddcce249ba76d1c33cb86876aee921f))


### Documentation

* install guide, how it works, menu-bar app, releasing, contributing ([d139546](https://github.com/tupe12334/wattop/commit/d139546d2d7a2d229c14594bb0778f9f7646e39d))

## [0.2.0](https://github.com/tupe12334/wattop/compare/wattop-v0.1.1...wattop-v0.2.0) (2026-11-07)


### Features

* animated battery cell, pulse forward on charge, backward on drain ([e887340](https://github.com/tupe12334/wattop/commit/e887340ead542190121324b7937969ce68473bdc))
* bus-topology energy flow, cleaner port outline ([0bbc1f9](https://github.com/tupe12334/wattop/commit/0bbc1f943c47be839aad10592dca80454dc9ee3d))
* hybrid-car style terminal power dashboard for macOS ([39382b1](https://github.com/tupe12334/wattop/commit/39382b1d9ce4afdea02b88e064446009d336f8eb))
* live SMC power readings, adapter name fallback, adaptive layout ([c362df4](https://github.com/tupe12334/wattop/commit/c362df4a069a71d0c47c5f9748d7904993b651b4))
* menu-bar app, Mac port outline, clearer chart key ([b7101ff](https://github.com/tupe12334/wattop/commit/b7101ff0f250bcc0e6bbe4549a7b73df22fe66c1))
* one-line equal-size energy flow, power-only port outline ([9cb7138](https://github.com/tupe12334/wattop/commit/9cb71386f39e8da8ea57ec7fed450b423b9f7c7e))
* show Low Power Mode in TUI readouts and menu-bar app ([671b771](https://github.com/tupe12334/wattop/commit/671b77189424b5f6984aed852f0dd247c969fbf7))


### Documentation

* explain SMC live readings ([e66b958](https://github.com/tupe12334/wattop/commit/e66b9580eb6a4164b5317602d5483e1fd8744fab))
* install from crates.io ([77bee42](https://github.com/tupe12334/wattop/commit/77bee42b21bb1005268804ea076600dab9f9cb75))
