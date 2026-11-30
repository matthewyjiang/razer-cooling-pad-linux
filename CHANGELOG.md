# Changelog

## [0.5.0](https://github.com/matthewyjiang/razer-cooling-pad-linux/compare/v0.4.0...v0.5.0) (2026-11-30)


### Features

* **gui:** add a system tray icon with live temperature and preset switching ([443ffce](https://github.com/matthewyjiang/razer-cooling-pad-linux/commit/443ffceed3f6db1bdd6bc8bbeffe6791b85637ba))

## [0.4.0](https://github.com/matthewyjiang/razer-cooling-pad-linux/compare/v0.3.0...v0.4.0) (2026-11-30)


### ⚠ BREAKING CHANGES

* razer-coolingpad.service is now a user unit. Upgrading stops and disables the old system service; enable the new one with `systemctl --user enable --now razer-coolingpad.service`. The udev rule no longer makes the pad world-writable (MODE=0666), only accessible to the logged-in seat user. A GUI package older than this one now conflicts with it.

### Features

* run the daemon as a systemd user service so nothing needs root ([735dafe](https://github.com/matthewyjiang/razer-cooling-pad-linux/commit/735dafedb4228ade489deae2551d6e2ad21cf558))

## [0.3.0](https://github.com/matthewyjiang/razer-cooling-pad-linux/compare/v0.2.0...v0.3.0) (2026-11-27)


### Features

* **cli:** add apply-config and validate configs before installing them ([32ee100](https://github.com/matthewyjiang/razer-cooling-pad-linux/commit/32ee100fac38e1712045ff84852bd1a6fc34bcf9))
* **fedora:** add RPM spec and Fedora publish workflow ([a2275de](https://github.com/matthewyjiang/razer-cooling-pad-linux/commit/a2275defe6e08c9b3f54d8cc370e8e41fc36e23c))
* **gui:** add a desktop GUI built with Rune ([5c31983](https://github.com/matthewyjiang/razer-cooling-pad-linux/commit/5c31983dd4c76d2a51dafa9333af5401b62bda58))
