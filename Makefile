# vtium's task runner. Each recipe is thin over cargo or a script in tools/;
# `make help` lists the targets. The VT review is described in
# docs/vt-review.md.

.DEFAULT_GOAL := menu

# The x86_64 build links against the bookworm sysroot (below), so the binaries
# a release ships need at most glibc 2.36.
X86_TARGET := x86_64-unknown-linux-gnu

# The target make install-tree builds its binaries for, and with it make
# minspec, make config-release, make font-helper-release, make image-release
# and make clipboard-release: x86_64 by default, or
# aarch64-unknown-linux-gnu for a build for an aarch64 machine (make
# install-tree INSTALL_TARGET=aarch64-unknown-linux-gnu). The builds link
# through tools/arm's wrappers against the target's bookworm sysroot,
# INSTALL_ARCH, and make install-tree checks that each binary it stages is a
# program for INSTALL_MACHINE, the machine readelf -h names in the binary's
# header. The variable is read from make's command line; one exported in the
# shell builds nothing different, as for FEATURES.
INSTALL_TARGET := $(X86_TARGET)
ifeq ($(INSTALL_TARGET),$(X86_TARGET))
INSTALL_ARCH := amd64
INSTALL_ENV := X86_64_UNKNOWN_LINUX_GNU
INSTALL_MACHINE := Advanced Micro Devices X86-64
else ifeq ($(INSTALL_TARGET),aarch64-unknown-linux-gnu)
INSTALL_ARCH := arm64
INSTALL_ENV := AARCH64_UNKNOWN_LINUX_GNU
INSTALL_MACHINE := AArch64
else
$(error INSTALL_TARGET is $(X86_TARGET) or aarch64-unknown-linux-gnu, not '$(INSTALL_TARGET)')
endif

# This machine keeps vtium's builds on a volume of their own, BUILD_VOLUME: a
# btrfs file system that is compressed and never snapshotted, whose own timer
# keeps its size in check. Each checkout builds under
# BUILD_VOLUME/vtium/CHECKOUT, where CHECKOUT is the name of the checkout's
# directory, such as vtium-integration, so two worktrees never share a build
# directory. make gates builds in its gates/ directory, and tools/ci-local/run,
# which names the same volume, in its ci-local/ directory. On a machine without
# the volume, such as CI's runner, VTIUM_BUILDS is empty and the builds stay in
# the checkout's target/.
BUILD_VOLUME := /data/1/cargo
VTIUM_BUILDS := $(if $(wildcard $(BUILD_VOLUME)/.),$(BUILD_VOLUME)/vtium/$(notdir $(CURDIR)))

# Cargo writes a build's final artifacts to its target directory and its
# intermediate files to its build directory, which a build.build-dir in
# cargo's own configuration can set for every build of the checkout. Each
# cargo command here that names a target directory of its own, with
# --target-dir DIR, starts with $(call build-dir,DIR), which makes DIR its
# build directory too. No two of those builds then share intermediate files
# or wait on one lock. Rust 1.91 and later read CARGO_BUILD_BUILD_DIR; older
# ones, as make msrv runs, ignore it and keep both in the target directory.
build-dir = CARGO_BUILD_BUILD_DIR=$(1)
# The same for a sub-make that builds in DIR: both directories on its command
# line, so its cargo commands build there.
own-dirs = CARGO_TARGET_DIR=$(1) CARGO_BUILD_BUILD_DIR=$(1)

# Every cargo build this file starts goes through sccache when it is
# installed. sccache keeps each compiled crate in a cache that every vtium
# checkout shares, under $XDG_CACHE_HOME/vtium/sccache, up to
# SCCACHE_CACHE_SIZE, so a fresh worktree or
# a gate's fresh target directory takes the crates it already compiled from
# the cache. sccache skips the crates cargo builds incrementally, the
# workspace's own crates in a debug build, and binaries and proc macros; it
# caches the dependencies, and every crate of a release build. A build
# without sccache works the same, only slower. A RUSTC_WRAPPER set by the
# caller wins, so `make gates RUSTC_WRAPPER=` builds without sccache.
# SCCACHE_DIR and SCCACHE_CACHE_SIZE from the environment win over the
# defaults here.
SCCACHE_VERSION = 0.20.1
SCCACHE_INSTALL = cargo install --locked sccache@$(SCCACHE_VERSION)
SCCACHE := $(if $(filter undefined,$(origin RUSTC_WRAPPER)),$(shell command -v sccache 2>/dev/null))
ifneq ($(SCCACHE),)
export RUSTC_WRAPPER := $(SCCACHE)
export SCCACHE_DIR ?= $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/vtium/sccache
export SCCACHE_CACHE_SIZE ?= 100G
endif
# make gates names the install command when sccache is missing.
define sccache-note
@$(if $(SCCACHE)$(filter-out undefined,$(origin RUSTC_WRAPPER)),:,echo "note: sccache is not installed, so the gates compile every crate themselves. Install it with: $(SCCACHE_INSTALL)")
endef

# The binary the VT review runs. It runs as root, so it is named in this file
# or on make's command line (make vt-accept VTIUM_BIN=PATH), never taken from a
# stale export in the shell. The default is the minspec build, which the vt
# targets build first; another binary is run as it is. make vt-install's
# default is the development console, the minspec build made to start its
# font helper at VTIUM_DEV_HELPER, in a target directory of its own so that
# it never replaces the minspec build. The font helper, VTIUM_HELPER_BIN, is
# the release build of vtium-font-helper unless named: make vt-install
# installs it, and the review runs copy it into /run/vtium-vt/ and run vtium
# with --font-helper naming the copy, so each run starts the helper built
# with it. vtium-config, VTIUM_CONFIG_BIN, is the release build of
# vtium-config unless named: the review runs copy it beside the font helper
# as /run/vtium-vt/vtium-config, which the acceptance pass's pages that walk
# vtium-config's TUI run.
# With images in FEATURES, make vt-install's console also starts its image
# helper at VTIUM_DEV_IMAGE, and the helper make vt-install installs there,
# VTIUM_IMAGE_BIN, is the release build of vtium-image unless named.
# make vt-accept's walk draws the test card's screens and its title cards with
# the specimens binary, VTIUM_SPECIMENS_BIN, the release build of
# tools/specimens' specimens unless named: the run copies it beside the
# helpers as /run/vtium-vt/specimens (ADR-1517 D3).
VTIUM_MINSPEC := $(or $(CARGO_TARGET_DIR),target)/$(INSTALL_TARGET)/minspec/vtium
VTIUM_DEV_DIR := $(or $(CARGO_TARGET_DIR),target)/vt-dev
VTIUM_DEV := $(VTIUM_DEV_DIR)/$(X86_TARGET)/minspec/vtium
VTIUM_DEV_HELPER := /usr/local/bin/vtium-dev-font-helper
VTIUM_DEV_IMAGE := /usr/local/bin/vtium-dev-image
# The line only a build with images carries, by which make vt-install tells a
# console with images: tools/vt/vt-install.sh names it.
VT_IMAGES_MARKER = $(shell sed -n "s/^images_marker='\(.*\)'$$/\1/p" tools/vt/vt-install.sh)
CONFIG_RELEASE := $(or $(CARGO_TARGET_DIR),target)/$(INSTALL_TARGET)/release/vtium-config
FONT_HELPER_RELEASE := $(or $(CARGO_TARGET_DIR),target)/$(INSTALL_TARGET)/release/vtium-font-helper
IMAGE_RELEASE := $(or $(CARGO_TARGET_DIR),target)/$(INSTALL_TARGET)/release/vtium-image
CLIPBOARD_RELEASE := $(or $(CARGO_TARGET_DIR),target)/$(INSTALL_TARGET)/release/vtium-clipboard
SPECIMENS_RELEASE := $(or $(CARGO_TARGET_DIR),target)/release/specimens
VT_GOALS := vt-accept vt-login vt-check vt-shell
VT_INSTALL_GOALS := vt-install vt-uninstall
ifneq ($(filter $(VT_GOALS) $(VT_INSTALL_GOALS),$(MAKECMDGOALS)),)
ifneq ($(filter environment%,$(origin VTIUM_BIN)),)
$(error VTIUM_BIN is set in the environment; the vt targets run it as root, so name it on make's command line: make $(firstword $(MAKECMDGOALS)) VTIUM_BIN=PATH)
endif
ifneq ($(filter environment%,$(origin VTIUM_HELPER_BIN)),)
$(error VTIUM_HELPER_BIN is set in the environment; the vt targets give it to vtium, which starts it from root, so name it on make's command line: make $(firstword $(MAKECMDGOALS)) VTIUM_HELPER_BIN=PATH)
endif
ifneq ($(filter environment%,$(origin VTIUM_CONFIG_BIN)),)
$(error VTIUM_CONFIG_BIN is set in the environment; the vt targets copy it into root's /run/vtium-vt, so name it on make's command line: make $(firstword $(MAKECMDGOALS)) VTIUM_CONFIG_BIN=PATH)
endif
ifneq ($(filter environment%,$(origin VTIUM_IMAGE_BIN)),)
$(error VTIUM_IMAGE_BIN is set in the environment; make vt-install installs it for vtium, which starts it from root, so name it on make's command line: make $(firstword $(MAKECMDGOALS)) VTIUM_IMAGE_BIN=PATH)
endif
ifneq ($(filter environment%,$(origin VTIUM_SPECIMENS_BIN)),)
$(error VTIUM_SPECIMENS_BIN is set in the environment; the vt targets copy it into root's /run/vtium-vt, so name it on make's command line: make $(firstword $(MAKECMDGOALS)) VTIUM_SPECIMENS_BIN=PATH)
endif
endif
# CONF names the vtium.conf that vtium, as root, reads in a review run, and
# that file's login line is a command vtium runs. Other tools export a
# variable of that name too, so the targets that read CONF take it only from
# make's command line.
ifneq ($(filter vt-login vt-shell vt-check,$(MAKECMDGOALS)),)
ifneq ($(filter environment%,$(origin CONF)),)
$(error CONF is set in the environment; the review run gives the file to vtium, which runs as root, so name it on make's command line: make $(firstword $(MAKECMDGOALS)) CONF=PATH)
endif
endif
# Simply expanded, so the recipes' $(value VTIUM_BIN) is the path itself.
ifeq ($(origin VTIUM_BIN),undefined)
VTIUM_BIN := $(if $(filter vt-install,$(MAKECMDGOALS)),$(VTIUM_DEV),$(VTIUM_MINSPEC))
endif
ifeq ($(origin VTIUM_HELPER_BIN),undefined)
VTIUM_HELPER_BIN := $(FONT_HELPER_RELEASE)
endif
ifeq ($(origin VTIUM_CONFIG_BIN),undefined)
VTIUM_CONFIG_BIN := $(CONFIG_RELEASE)
endif
ifeq ($(origin VTIUM_IMAGE_BIN),undefined)
VTIUM_IMAGE_BIN := $(IMAGE_RELEASE)
endif
ifeq ($(origin VTIUM_SPECIMENS_BIN),undefined)
VTIUM_SPECIMENS_BIN := $(SPECIMENS_RELEASE)
endif
vt_build := $(if $(filter $(VTIUM_MINSPEC),$(VTIUM_BIN)),minspec)
vt_helper_build := $(if $(filter $(FONT_HELPER_RELEASE),$(VTIUM_HELPER_BIN)),font-helper-release)
# config-release builds vtium-font-helper beside vtium-config, so a review run
# that builds vtium-config takes both from that one build.
vt_config_build := $(if $(filter $(CONFIG_RELEASE),$(VTIUM_CONFIG_BIN)),config-release)
vt_helpers_build := $(or $(vt_config_build),$(vt_helper_build))
vt_specimens_build := $(if $(filter $(SPECIMENS_RELEASE),$(VTIUM_SPECIMENS_BIN)),specimens-release)
# These two read IMAGES, from FEATURES, below, so they expand where they are
# used.
vt_image_build = $(if $(and $(IMAGES),$(filter $(IMAGE_RELEASE),$(VTIUM_IMAGE_BIN))),image-release)
vt_dev_build = $(if $(filter $(VTIUM_DEV),$(VTIUM_BIN)),vt-dev-console) $(vt_helper_build) $(vt_image_build)

.PHONY: menu help
menu:
	@printf '%s\n' \
	  'Build and try vtium' \
	  '  cargo build --workspace       Build the console, editor and tools' \
	  '  make tui-demo                 Try vtium-config with a temporary home' \
	  '  make docs-serve               Preview the docs at http://localhost:8000' \
	  '' \
	  'Check a change' \
	  '  make tui-test CASE=looks/     Test Looks locally without a VM' \
	  '  make test-default             Run workspace tests and doctests' \
	  '  make conformance              Compare terminal behavior with baselines' \
	  '  make tier2                    Compare rendered screens pixel by pixel' \
	  '  make docs                     Build the site and check links' \
	  '  make gates                    Run the full set of local checks' \
	  '' \
	  'Test on a console' \
	  '  make font-files cullet-mono   Prepare console fonts once' \
	  '  make tier3                    Run the default tests in a KVM guest' \
	  '  make tier3 CASE=looks/        Test Looks in the guest' \
	  '  make vt-accept                Review on a real virtual terminal (sudo)' \
	  '' \
	  'Use make help for all targets or make help TOPIC=tui for one group.'

help: ## List targets and options. TOPIC limits the list to names starting with that prefix.
	@awk 'BEGIN { FS = ":.*## "; prefix = ENVIRON["TOPIC"] } \
	  /^[a-zA-Z0-9_-]+:.*## / && index($$1, prefix) == 1 { \
	    printf "%s\n    %s\n", $$1, $$2; found = 1 \
	  } \
	  END { if (!found) print "No matching targets. Run make help to list them all." }' \
	  $(MAKEFILE_LIST) | fmt -s -w 78

# The minspec console binary links with packed relative relocations
# (DT_RELR), which saves 65,848 B (vtium/vtium#143's floor: glibc 2.36 reads
# them; the linker needs binutils 2.38 or lld 15). cargo rustc hands the flag
# to the vtium binary's link alone, so the default dev build, cargo test and
# the other crates' links stay as they are.
RELR_LINK := -C link-arg=-Wl,-z,pack-relative-relocs

# The minspec console binary also links with identical code folding: the
# linker keeps one copy of each set of functions whose machine code and
# relocations are the same, and points every caller at that copy. Generic
# code instantiated for types of the same layout folds this way, and the
# binary shrinks by about 42 KB, which keeps it under the 4,456,448-byte
# budget that tier 3 holds the minspec binary to. The mode is all, not safe:
# safe folds only functions whose address no code takes, and rustc emits no
# address-significance table to tell the linker which those are, so safe
# folds nothing. Folding gives two functions one address, so code that
# compares function addresses could see two functions as one; no code in the
# minspec binary or the crates it links compares them. The flag needs lld,
# which the tools/arm wrappers link through, so it goes to the minspec
# builds that link through those wrappers: make minspec, make install-tree,
# make vt-dev-console and make arm. make install-build links with the host's
# linker, which may be GNU ld, and GNU ld has no --icf, so it links without
# folding.
#
# References:
# - ADR-1200 D19: the minspec binary's size budget.
ICF_LINK := -C link-arg=-Wl,--icf=all

# The minspec builds also shorten the source paths that rustc writes into
# the binary. A panic message names the file and line it comes from, so the
# binary holds the path of each dependency's source file that can panic,
# such as ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/calloop-0.14.4/src/sys.rs.
# The first --remap-path-prefix writes the cargo home, such as a git
# checkout of a dependency, under /cargo. The second writes the crates.io
# sources as cargo's own trim-paths option does, from the crate's directory
# on, as calloop-0.14.4/src/sys.rs. rustc applies the last prefix that
# matches a path, so the crates.io prefix, the more specific one, comes
# last and wins over the cargo home's. The binary shrinks
# by about 2.6 KB, which counts against the 4,456,448-byte budget that tier
# 3 holds the minspec binary to, and its size no longer depends on where
# the cargo home is. vtium's own sources already appear as paths relative
# to the workspace, such as crates/vtium/src/main.rs. The flags go to every
# crate of the build through cargo's build.rustflags, which a RUSTFLAGS in
# the environment replaces, so check-paths fails a build that lost them.
# The directory name of the crates.io sources is the hash cargo gives
# crates.io, so check-paths also fails when a new cargo names it otherwise.
#
# References:
# - ADR-1200 D19: the minspec binary's size budget.
CARGO_HOME_DIR := $(or $(CARGO_HOME),$(HOME)/.cargo)
CRATES_IO_SRC := $(CARGO_HOME_DIR)/registry/src/index.crates.io-1949cf8c6b5b557f
REMAP_PATHS := --config 'build.rustflags = ["--remap-path-prefix=$(CARGO_HOME_DIR)=/cargo", "--remap-path-prefix=$(CRATES_IO_SRC)/="]'

# check-paths FILE fails when FILE holds the path of a crate's source in a
# cargo registry, so the shortened paths cannot drop silently.
define check-paths
! grep -qaF '/registry/src/' $(1) || { echo "$(1) holds the path of a crate's source in the cargo registry: the minspec build lost --remap-path-prefix (is RUSTFLAGS set?), or cargo names the crates.io sources' directory otherwise than $(CRATES_IO_SRC)" >&2; exit 1; }
endef

# check-relr FILE fails unless the dynamic section of FILE carries DT_RELR, so
# the flag cannot drop silently.
define check-relr
readelf -d $(1) | grep -q '(RELR)' || { echo "$(1) carries no DT_RELR: the minspec link lost -z pack-relative-relocs" >&2; exit 1; }
endef

# vtium/vtium#143: a shipped binary needs at most glibc GLIBC_FLOOR, the
# release Debian 12 carries. check-glibc FILE reads the highest GLIBC_ version
# FILE requires and fails above the floor.
GLIBC_FLOOR := 2.36
define check-glibc
top=$$(readelf -V $(1) | grep -o 'GLIBC_[0-9][0-9.]*' | sort -Vu | tail -n1); \
echo "$(1): highest required $${top:-no GLIBC_ version}"; \
[ "$$(printf '%s\nGLIBC_$(GLIBC_FLOOR)\n' "$$top" | sort -V | tail -n1)" = GLIBC_$(GLIBC_FLOOR) ] || { echo "$(1) needs $$top, over the floor GLIBC_$(GLIBC_FLOOR)" >&2; exit 1; }
endef

# The install tree's builds link through tools/arm's wrappers against
# INSTALL_TARGET's bookworm sysroot, and make vt-dev-console's through the
# x86_64 ones, as the ARM targets do; the wrappers are named for these
# targets alone, so the default build and cargo test use the host's
# toolchain.
ARM_WRAP := $(CURDIR)/tools/arm
INSTALL_BINS := minspec config-release font-helper-release image-release clipboard-release
INSTALL_GOALS := install-tree $(INSTALL_BINS)
.PHONY: sysroot-amd64 sysroot-arm64
sysroot-amd64 sysroot-arm64:
	tools/arm/sysroot fetch $(@:sysroot-%=%)

$(INSTALL_BINS): sysroot-$(INSTALL_ARCH)
vt-dev-console: sysroot-amd64
$(INSTALL_GOALS): export CARGO_TARGET_$(INSTALL_ENV)_LINKER = $(ARM_WRAP)/$(INSTALL_TARGET)-cc
$(INSTALL_GOALS): export PKG_CONFIG_$(subst -,_,$(INSTALL_TARGET)) = $(ARM_WRAP)/$(INSTALL_TARGET)-pkg-config
vt-dev-console: export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER = $(ARM_WRAP)/$(X86_TARGET)-cc
vt-dev-console: export PKG_CONFIG_x86_64_unknown_linux_gnu = $(ARM_WRAP)/$(X86_TARGET)-pkg-config
# The sysroot's directory, which moves when its pins change, so the
# pkg-config crate reruns a build script whose search path it would leave,
# as the arm targets' do below. Only reuse an amd64 path computed here.
SYSROOT_amd64 :=
ifneq ($(filter $(INSTALL_GOALS) $(VT_GOALS) vt-install,$(MAKECMDGOALS)),)
SYSROOT_$(INSTALL_ARCH) := $(shell tools/arm/sysroot dir $(INSTALL_ARCH))
$(INSTALL_GOALS): export PKG_CONFIG_SYSROOT_DIR_$(subst -,_,$(INSTALL_TARGET)) := $(SYSROOT_$(INSTALL_ARCH))
endif
ifneq ($(filter vt-dev-console vt-install,$(MAKECMDGOALS)),)
vt-dev-console: export PKG_CONFIG_SYSROOT_DIR_x86_64_unknown_linux_gnu := $(or $(SYSROOT_amd64),$(shell tools/arm/sysroot dir amd64))
endif
# The VT review, make vt-install and tier 3 run the binaries on this
# machine or in tier 3's x86_64 guest, so they take no other target.
ifneq ($(filter $(VT_GOALS) $(VT_INSTALL_GOALS) tier3% demo-video,$(MAKECMDGOALS)),)
ifneq ($(INSTALL_TARGET),$(X86_TARGET))
$(error $(firstword $(filter $(VT_GOALS) $(VT_INSTALL_GOALS) tier3% demo-video,$(MAKECMDGOALS))) runs its binaries on $(X86_TARGET), so it takes no INSTALL_TARGET=$(INSTALL_TARGET))
endif
endif

# check-machine FILE fails unless FILE is a program for INSTALL_MACHINE, so
# make install-tree never stages a binary built for another target.
define check-machine
readelf -h $(1) | grep -q '^ *Machine: *$(INSTALL_MACHINE)$$' || { echo "$(1) is not a program for $(INSTALL_MACHINE), the machine of $(INSTALL_TARGET)" >&2; exit 1; }
endef

# The vtium crate's features the console binary is built with, named on
# make's command line (make install-tree FEATURES='images logind'). None, the
# default, builds the minspec console, the only binary tier 3's budget judges
# (ADR-1200 D19). The assignment here outranks the environment, so a
# FEATURES exported in the shell builds nothing different.
FEATURES :=
# The acceptance pass shows every page by default (ADR-1501 D5): make
# vt-accept builds the console with images, bidi, filters, scroll-pan, and
# session-processes, which builds split too, the features of the packaged
# console, and with smooth-scroll, so a
# tour's configuration can turn smooth scrolling on, unless make's command line
# names FEATURES, so make vt-accept FEATURES= is a pass of the minspec build. A
# binary named with VTIUM_BIN is run as it is, so its features are the ones
# it was built with: images when it carries the line only a build with
# images carries (VT_IMAGES_MARKER), else none, and the run gives it the
# image helper only when it has pictures.
#
# RENDER_PATH chooses the path the pass judges: cpu, the default, runs
# vtium with --no-hwaccel, and gpu runs it with --hwaccel, so that one batch
# gets a pass on each path (AGENTS.md, V3). The variable is named on make's
# command line; one exported in the shell is not read. RENDER_PATH=gpu adds
# gpu to the default features and refuses FEATURES named without it. A
# binary named with VTIUM_BIN is run as it is, and vtium shows a notice
# when it lacks the GPU path that --hwaccel asks for.
#
# LOOK names a vtlook the pass runs with (make vt-accept RENDER_PATH=gpu
# LOOK=crt): run-vt.sh writes vtlook = LOOK into the pass's vtium.conf, so
# every head draws that look, and the pass's record names it. On the CPU
# path vtium draws the look's color filters, and scanlines and mask from the
# package's shader files, and skips its other spatial filters (ADR-1304
# D3). Before sudo, vt.sh checks with vtium check-config that vtium can draw
# the look. LOOK is named on make's command line, as RENDER_PATH is, and
# needs filters in FEATURES. Unnamed, the pass runs with the review's
# vtium.conf as it is.
comma := ,
ifneq ($(filter vt-accept,$(MAKECMDGOALS)),)
ifneq ($(origin RENDER_PATH),command line)
RENDER_PATH := cpu
endif
ifeq ($(filter cpu gpu,$(RENDER_PATH)),)
$(error vt-accept: RENDER_PATH is gpu or cpu, not '$(RENDER_PATH)')
endif
ifneq ($(word 2,$(RENDER_PATH)),)
$(error vt-accept: RENDER_PATH is gpu or cpu, not '$(RENDER_PATH)')
endif
ifneq ($(origin LOOK),command line)
LOOK :=
endif
ifneq ($(word 2,$(LOOK)),)
$(error vt-accept: LOOK names one vtlook, not '$(LOOK)')
endif
ifneq ($(origin FEATURES),command line)
ifeq ($(filter $(VTIUM_MINSPEC),$(VTIUM_BIN)),)
FEATURES := $(if $(shell grep -qaF -- '$(VT_IMAGES_MARKER)' '$(VTIUM_BIN)' 2>/dev/null && echo images),images)
else
FEATURES := images bidi filters scroll-pan session-processes smooth-scroll$(if $(filter gpu,$(RENDER_PATH)), gpu)
endif
else
ifeq ($(RENDER_PATH),gpu)
ifeq ($(filter gpu,$(subst $(comma), ,$(FEATURES))),)
$(error vt-accept: RENDER_PATH=gpu needs the GPU path in the console: name gpu in FEATURES, or leave FEATURES out)
endif
endif
ifneq ($(strip $(LOOK)),)
ifeq ($(filter filters,$(subst $(comma), ,$(FEATURES))),)
$(error vt-accept: LOOK needs the frame filters in the console: name filters in FEATURES, or leave FEATURES out)
endif
endif
endif
endif

.PHONY: minspec
minspec: ## Build the minspec binary for INSTALL_TARGET (default x86_64-unknown-linux-gnu) against its glibc 2.36 sysroot, target/INSTALL_TARGET/minspec/vtium, with FEATURES='...', HWACCEL=on|off, DISPLAY_BUFFERS=1|2|3 and DEFAULT_FONT=cullet-mono|terminus when named (needs clang)
	$(build_settings)VTIUM_REVISION=$(or $(shell git describe --always --dirty 2>/dev/null),unknown) cargo rustc --profile minspec $(REMAP_PATHS) -p vtium --bin vtium --target $(INSTALL_TARGET) $(if $(strip $(FEATURES)),--features '$(strip $(FEATURES))') -- $(RELR_LINK) $(ICF_LINK)
	$(call check-relr,$(VTIUM_MINSPEC))
	$(call check-paths,$(VTIUM_MINSPEC))
	$(call check-glibc,$(VTIUM_MINSPEC))

# vtium as a system installs it, staged under DESTDIR: the console binary,
# built with the minspec profile and FEATURES, vtium-config with its short
# name vtcfg, a link to it, and its completion scripts for zsh, bash and fish
# in /usr/share (ADR-1407 D8, D9), the clipboard
# program vtium-clipboard and its short name vticlip, a link to it
# (ADR-1007 D1), with images in
# FEATURES the image helper vtium-image and its sysusers file, which creates
# its account for the login prompt (ADR-1101 D1, D2), the VT unit
# vtium@.service and its getty fallback vtium-getty@.service, generated by
# tools/vt/units.sh as make install generates them (ADR-1500 D3), the
# compiled terminfo entry, the example configuration
# /etc/vtium/vtium.conf.example beside the file vtium reads,
# /etc/vtium/vtium.conf (ADR-1500 D3, D4), the font sets FRITS names in
# their category folders under /etc/vtium/fonts and the layers FRIT_LAYERS
# names in /etc/vtium/fonts/layers (ADR-1204 D9), the example udev rules
# and hwdb fragment, which are documentation and never active (ADR-1401
# D4), with images in
# FEATURES the picture gallery tool as vtium-gallery (ADR-1500 D8), and with
# libseat and logind in FEATURES seat mode's unit vtium-seat@.service and the
# PAM file /etc/pam.d/vtium (ADR-1400 D3), with split as well seat mode's
# second unit vtium-seat-split@.service, with split in FEATURES the sysusers
# file that makes the accounts of the privilege split (ADR-1400 D4), the man
# pages in /usr/share/man,
# and the package data install-package-data names: the color schemes, their
# license texts, the preset vtlooks and, with filters, the shader files.
# Tier 3 installs this tree in its guest.
# DESTDIR's default is install-tree's alone: make install refuses it below.
DESTDIR ?= target/install-tree
VTIUM_INSTALL := crates/vtium/install
# The image helper ships only with a console built with images: a minspec
# build installs none (ADR-1101 D1). FEATURES may separate its features
# with commas or spaces, as cargo's --features does (comma, above).
IMAGES := $(filter images,$(subst $(comma), ,$(FEATURES)))
# A console built with split runs as a root process and a drawing process
# that runs as the account vtium (ADR-1400 D4), and one built with
# session-processes, which builds split too, also runs a session process for
# each console as the account vtium-session. So with split or
# session-processes in FEATURES, make install and make install-tree stage
# the sysusers file vtium-split.conf, from which systemd-sysusers makes the
# accounts vtium and vtium-session, and only then. A minspec build leaves
# the split out and needs neither account.
SPLIT := $(filter split session-processes,$(subst $(comma), ,$(FEATURES)))
# A console built with filters draws a vtlook's filters, and reads the
# shader files of its spatial filters from /usr/share/vtium/shaders. So with
# filters in FEATURES, make install and make install-tree stage those files,
# and only then (ADR-1304 D10).
FILTERS := $(filter filters,$(subst $(comma), ,$(FEATURES)))
# A console built with libseat and logind runs in direct mode through
# vtium@.service, or in seat mode through vtium-seat@.service, which opens a
# PAM session of vtium's own that libseat's logind backend takes the seat
# from (ADR-1400 D3). vtium console enable picks the mode for each VT
# (ADR-1500 D7). So with both features make install and make install-tree
# generate vtium-seat@.service beside vtium@.service, with units.sh --seat,
# and stage the PAM file /etc/pam.d/vtium, and only then. A console built
# with libseat alone is for seatd: it opens no PAM session, and its logins
# run as in the default build. PAM reads /etc/pam.d whatever PREFIX is.
# With split in FEATURES as well, they generate seat mode's second unit,
# vtium-seat-split@.service, with units.sh --split: vtium under the
# privilege split in seat mode, whose root process opens the drawing
# process's greeter session through the same PAM file (ADR-1400 D4, "Seat
# mode under the split").
PAM_SESSION := $(and $(filter libseat,$(subst $(comma), ,$(FEATURES))),$(filter logind,$(subst $(comma), ,$(FEATURES))))
SEAT_UNITS := $(if $(PAM_SESSION), --seat$(if $(SPLIT), --split))
# The font sets (frits) make install and make install-tree stage into
# /etc/vtium/fonts, each in its category's folder, and the layers they add
# in /etc/vtium/fonts/layers (ADR-1204 D9, ADR-1500 D8). Each set is
# NAME.vtfrit in a category folder of data/font-sets, and each layer
# NAME.vtlayer in its layers folder. The default is the vtium
# package's: the two sets for text, terminus and cullet-mono, then
# jetbrains-mono and the small panels' two sets, and
# FRIT_LAYERS names the layers those sets add. Every console package, the
# minspec ones included, ships these lists. FRITS='' stages no set, and
# FRIT_LAYERS='' no layer. A set names its fonts.
FRIT_ROOT := data/font-sets
FRIT_CATEGORIES := console classic code nerd scripts small
FRIT_DIRS := $(addprefix $(FRIT_ROOT)/,$(FRIT_CATEGORIES))
CONSOLE_FRITS := terminus cullet-mono jetbrains-mono unifont-icons unscii-icons
CONSOLE_FRIT_LAYERS := nerd-symbols nerd-symbols-small noto-emoji noto-emoji-small unifont
FRITS := $(CONSOLE_FRITS)
FRIT_LAYERS := $(CONSOLE_FRIT_LAYERS)
# The sets and layers the optional vtium-fonts package ships beside the
# fonts they name, which make install-fonts stages: the rest of the catalog.
# It leaves out every set and layer a console package can ship, so that
# pacman can install vtium-fonts beside any console package without two
# packages owning one file.
#
# make install-fonts also writes the package's list of the fonts it
# activates, share/vtium/batch.d/vtium-fonts.conf under PREFIX, where
# vtium reads it beside batch.conf. tools/fonts/list writes it from the
# whole catalog, the console packages' sets included, and
# tools/fonts/packages.tsv, which names each font's Arch package and files.
#
# References:
# - ADR-1204 D9: vtium-fonts ships the catalog beside the fonts it names.
# - ADR-1205 D4, as amended on 2026-11-27: vtium-fonts activates every font
#   file the catalog's sets and layers name, through a list it installs.
FONTS_FRITS := $(filter-out $(CONSOLE_FRITS),$(sort $(basename $(notdir $(wildcard $(addsuffix /*.vtfrit,$(FRIT_DIRS)))))))
FONTS_LAYERS := $(filter-out $(CONSOLE_FRIT_LAYERS),$(sort $(basename $(notdir $(wildcard $(FRIT_ROOT)/layers/*.vtlayer)))))
FONT_LIST := share/vtium/batch.d/vtium-fonts.conf
FONT_LIST_SETS := $(sort $(wildcard $(addsuffix /*.vtfrit,$(FRIT_DIRS)) $(FRIT_ROOT)/layers/*.vtlayer))
frit_paths = $(foreach f,$(1),$(or $(firstword $(wildcard $(addsuffix /$(f).vtfrit,$(FRIT_DIRS)))),$(error no frit $(f) in $(FRIT_DIRS))))
layer_paths = $(foreach l,$(1),$(or $(wildcard $(FRIT_ROOT)/layers/$(l).vtlayer),$(error no layer $(l) in $(FRIT_ROOT)/layers)))
frit_files = $(call frit_paths,$(FRITS))
# The command that stages the sets $(1) in their category folders and the
# layers $(2) in the layers folder, under DESTDIR. frit_commands starts
# each install with &&, and install_frits drops the first &&, so with
# neither sets nor layers the command is empty and make runs nothing.
frit_commands = $(strip $(foreach c,$(FRIT_CATEGORIES),$(if $(filter $(FRIT_ROOT)/$(c)/%,$(1)),&& install -Dm644 -t $(DESTDIR)/etc/vtium/fonts/$(c) $(filter $(FRIT_ROOT)/$(c)/%,$(1)))) $(if $(strip $(2)),&& install -Dm644 -t $(DESTDIR)/etc/vtium/fonts/layers $(2)))
install_frits = $(call drop_first,$(call frit_commands,$(1),$(2)))
drop_first = $(wordlist 2,$(words $(1)),$(1))
# A frit vtium does not hold stops the install as make reads this file,
# before anything is built.
ifneq ($(filter install install-build install-tree,$(MAKECMDGOALS)),)
_frits := $(frit_files) $(call layer_paths,$(FRIT_LAYERS))
endif
ifneq ($(filter install-fonts,$(MAKECMDGOALS)),)
_fonts_frits := $(call frit_paths,$(FONTS_FRITS)) $(call layer_paths,$(FONTS_LAYERS))
endif
# The font files every build installs in /usr/share/vtium/fonts, minspec
# builds included: bitmap Terminus 4.49.1's eighteen BDF files, gzipped,
# GNU Unifont's all-planes .hex file, and Cullet Mono's two faces, with
# Cullet Mono's notices and the license texts they name in the package's
# license directory. make font-files stages the Terminus and Unifont files
# in FONT_FILES from a pinned archive, and make cullet-mono builds the
# faces in CULLET_MONO_OUT. make install and make install-tree check every
# file against its pin first, and stop with a line that names the target
# that stages a missing file. tools/fonts/README.md describes the files and
# their pins.
#
# References:
# - ADR-1204 D2: every build installs the Terminus, Unifont and Cullet Mono
#   files, and make install writes the package's prefix into the paths
#   the font sets name.
# - ADR-1204 D8: vtium installs these fonts itself.
FONT_FILES := $(or $(CARGO_TARGET_DIR),target)/font-files
# The script that stages and checks them; the tests name a stand-in.
FONT_FILES_TOOL := tools/fonts/files
FONT_FILE_NAMES := $(foreach h,12 14 16 18 20 22 24 28 32,ter-u$(h)n.bdf.gz ter-u$(h)b.bdf.gz) unifont_all-17.0.03.hex
CULLET_MONO_FACES := CulletMono-Regular.ttf CulletMono-Bold.ttf
CULLET_MONO_NOTICES := $(sort $(wildcard tools/cullet-mono/notices/*))
# install-font-files,FONTS,LICENSES stages the font files in FONTS and
# Cullet Mono's notices in LICENSES/cullet-mono.
define install-font-files
install -Dm644 -t $(1) $(addprefix $(FONT_FILES)/,$(FONT_FILE_NAMES)) $(addprefix $(CULLET_MONO_OUT)/,$(CULLET_MONO_FACES))
install -Dm644 -t $(2)/cullet-mono $(CULLET_MONO_NOTICES)
endef

# The picture gallery tool, which a console with images ships as
# vtium-gallery (ADR-1500 D8).
GALLERY := tools/gallery/gallery

.PHONY: config-release
config-release: ## Build vtium-config, the configuration tool, and vtium-font-helper, the font helper, for INSTALL_TARGET (default x86_64-unknown-linux-gnu) against its glibc 2.36 sysroot, target/INSTALL_TARGET/release/vtium-config and vtium-font-helper
	$(config_settings)cargo build --release -p vtium-config -p vtium-font-helper --target $(INSTALL_TARGET)
	$(call check-glibc,$(CONFIG_RELEASE))
	$(call check-glibc,$(FONT_HELPER_RELEASE))

.PHONY: font-helper-release
font-helper-release: ## Build vtium-font-helper, the font helper, alone for INSTALL_TARGET (default x86_64-unknown-linux-gnu) against its glibc 2.36 sysroot, target/INSTALL_TARGET/release/vtium-font-helper
	$(build_settings)cargo build --release -p vtium-font-helper --target $(INSTALL_TARGET)
	$(call check-glibc,$(FONT_HELPER_RELEASE))

.PHONY: image-release
image-release: ## Build vtium-image, the image helper, for INSTALL_TARGET (default x86_64-unknown-linux-gnu) against its glibc 2.36 sysroot, target/INSTALL_TARGET/release/vtium-image
	$(build_settings)cargo build --release -p vtium-image-helper --target $(INSTALL_TARGET)
	$(call check-glibc,$(IMAGE_RELEASE))

.PHONY: specimens-release
specimens-release: ## Build the specimens binary that make vt-accept stages for its walk, target/release/specimens, which draws the test card's screens and the title cards on the VT
	cargo build --release -p vtium-specimens --bin specimens

.PHONY: clipboard-release
clipboard-release: ## Build vtium-clipboard, the program that copies text to the console's clipboard, for INSTALL_TARGET (default x86_64-unknown-linux-gnu) against its glibc 2.36 sysroot, target/INSTALL_TARGET/release/vtium-clipboard
	cargo build --release -p vtium-clipboard --target $(INSTALL_TARGET)
	$(call check-glibc,$(CLIPBOARD_RELEASE))

# The color schemes every build ships, each NAME.palette in Ghostty's theme
# format, the license text of each scheme's family, the preset vtlooks, and
# with filters in FEATURES the shader files of the spatial filters.
# install-package-data,SHARE,LICENSES stages the schemes in SHARE/palettes,
# the presets in SHARE/looks, the shaders in SHARE/shaders and the license
# texts in LICENSES/palettes, where SHARE is the package's data folder,
# /usr/share/vtium for a system. The presets and the shaders are taken by
# wildcard, and an empty folder stages none. Each shader file states its
# own license in its header. A console without filters reads no shader, so
# its package stages none. A console with filters and without gpu stages
# them too, because its CPU path reads the headers of the package's
# scanlines and mask shaders and draws those two filters.
#
# References:
# - ADR-1205 D10: the package's color schemes in /usr/share/vtium/palettes,
#   each scheme's license text installed with the package's other notices.
# - ADR-1304 D4, its note of 2026-11-19: the package's preset vtlooks in
#   /usr/share/vtium/looks.
# - ADR-1304 D10, its note of 2026-11-30: the package installs
#   /usr/share/vtium/shaders in every build with filters.
PACKAGE_PALETTES := $(sort $(wildcard $(VTIUM_INSTALL)/palettes/*.palette))
PALETTE_LICENSES := $(sort $(wildcard $(VTIUM_INSTALL)/palettes/licenses/*))
PACKAGE_LOOKS := $(sort $(wildcard $(VTIUM_INSTALL)/looks/*.vtlook))
PACKAGE_SHADERS := $(sort $(wildcard $(VTIUM_INSTALL)/shaders/*.vtshader))
define install-package-data
install -Dm644 -t $(1)/palettes $(PACKAGE_PALETTES)
install -Dm644 -t $(2)/palettes $(PALETTE_LICENSES)
$(if $(PACKAGE_LOOKS),install -Dm644 -t $(1)/looks $(PACKAGE_LOOKS))
$(if $(and $(FILTERS),$(PACKAGE_SHADERS)),install -Dm644 -t $(1)/shaders $(PACKAGE_SHADERS))
endef

# install-man,DIR installs the man pages every build ships under DIR, the
# man directory, with vticlip.1 a link to vtium-clipboard.1 as vticlip is to
# vtium-clipboard, and vtcfg.1 a link to vtium-config.1 as vtcfg is to
# vtium-config. The gallery's page goes with the gallery.
define install-man
install -Dm644 -t $(1)/man8 $(MAN_DIR)/vtium.8
install -Dm644 -t $(1)/man1 $(MAN_DIR)/vtium-config.1 $(MAN_DIR)/vtium-clipboard.1
ln -sfn vtium-clipboard.1 $(1)/man1/vticlip.1
ln -sfn vtium-config.1 $(1)/man1/vtcfg.1
install -Dm644 -t $(1)/man5 $(MAN_DIR)/vtium.conf.5
endef

# install-completions,SHARE installs vtium-config's completion scripts under
# SHARE, the data folder, /usr/share for a system, where zsh, bash and fish
# look for the completions packages ship. The scripts are committed under
# crates/vtium-config/completions/, because a cross-built package cannot
# run the binary it builds, and a test fails when one differs from what
# vtium-config completion SHELL prints. zsh reads every name a script
# lists on its #compdef line, while bash and fish load a command's
# completion from a file named after the command, so bash's and fish's
# script is linked under vtcfg too.
#
# References:
# - ADR-1407 D8, "Where the scripts go".
# - ADR-1407 D9: the second name vtcfg, whose completion the scripts give.
COMPLETIONS := crates/vtium-config/completions
define install-completions
install -Dm644 $(COMPLETIONS)/_vtium-config $(1)/zsh/site-functions/_vtium-config
install -Dm644 $(COMPLETIONS)/vtium-config.bash $(1)/bash-completion/completions/vtium-config
ln -sfn vtium-config $(1)/bash-completion/completions/vtcfg
install -Dm644 $(COMPLETIONS)/vtium-config.fish $(1)/fish/vendor_completions.d/vtium-config.fish
ln -sfn vtium-config.fish $(1)/fish/vendor_completions.d/vtcfg.fish
endef

.PHONY: install-tree
install-tree: font-files-check minspec config-release clipboard-release $(if $(IMAGES),image-release) ## Stage vtium's install tree under DESTDIR (default target/install-tree), its binaries built for INSTALL_TARGET (default x86_64-unknown-linux-gnu, or aarch64-unknown-linux-gnu), its console with FEATURES='...' and its frits FRITS='...' when named (needs tic, and the font files make font-files and make cullet-mono stage)
	install -Dm755 $(VTIUM_MINSPEC) $(DESTDIR)/usr/bin/vtium
	$(call check-relr,$(DESTDIR)/usr/bin/vtium)
	$(call check-machine,$(DESTDIR)/usr/bin/vtium)
	$(call check-glibc,$(DESTDIR)/usr/bin/vtium)
	install -Dm755 $(CONFIG_RELEASE) $(DESTDIR)/usr/bin/vtium-config
	$(call check-machine,$(DESTDIR)/usr/bin/vtium-config)
	$(call check-glibc,$(DESTDIR)/usr/bin/vtium-config)
	ln -sfn vtium-config $(DESTDIR)/usr/bin/vtcfg
	$(call install-completions,$(DESTDIR)/usr/share)
	install -Dm755 $(FONT_HELPER_RELEASE) $(DESTDIR)/usr/bin/vtium-font-helper
	$(call check-machine,$(DESTDIR)/usr/bin/vtium-font-helper)
	$(call check-glibc,$(DESTDIR)/usr/bin/vtium-font-helper)
	install -Dm755 $(CLIPBOARD_RELEASE) $(DESTDIR)/usr/bin/vtium-clipboard
	$(call check-machine,$(DESTDIR)/usr/bin/vtium-clipboard)
	$(call check-glibc,$(DESTDIR)/usr/bin/vtium-clipboard)
	ln -sfn vtium-clipboard $(DESTDIR)/usr/bin/vticlip
	tools/vt/units.sh --name vtium --exec /usr/bin/vtium --by 'make install-tree' --conflicts 'kmsconvt@%i.service'$(SEAT_UNITS) $(DESTDIR)/usr/lib/systemd/system
	install -dm755 $(DESTDIR)/usr/share/terminfo
	tic -x -o $(DESTDIR)/usr/share/terminfo $(VTIUM_INSTALL)/xterm-vtium.ti
	tic -x -o $(DESTDIR)/usr/share/terminfo $(VTIUM_INSTALL)/kmscon.ti
	install -Dm644 crates/vtium-settings/templates/vtium.conf.example $(DESTDIR)/etc/vtium/vtium.conf.example
	$(call install_frits,$(frit_files),$(call layer_paths,$(FRIT_LAYERS)))
	install -Dm644 -t $(DESTDIR)/usr/share/doc/vtium/examples $(VTIUM_INSTALL)/examples/71-vtium-local.rules $(VTIUM_INSTALL)/examples/vtium.hwdb
	install -Dm644 $(VTIUM_INSTALL)/pointers.svg $(DESTDIR)/usr/share/vtium/pointers.svg
	$(call install-font-files,$(DESTDIR)/usr/share/vtium/fonts,$(DESTDIR)/usr/share/licenses/vtium)
	$(call install-package-data,$(DESTDIR)/usr/share/vtium,$(DESTDIR)/usr/share/licenses/vtium)
	install -Dm644 -t $(DESTDIR)/usr/share/licenses/vtium $(LICENSE_FILES)
	$(call install-man,$(DESTDIR)/usr/share/man)
ifneq ($(IMAGES),)
	install -Dm755 $(IMAGE_RELEASE) $(DESTDIR)/usr/bin/vtium-image
	$(call check-machine,$(DESTDIR)/usr/bin/vtium-image)
	$(call check-glibc,$(DESTDIR)/usr/bin/vtium-image)
	install -Dm644 $(VTIUM_INSTALL)/vtium-image.conf $(DESTDIR)/usr/lib/sysusers.d/vtium-image.conf
	install -Dm755 $(GALLERY) $(DESTDIR)/usr/bin/vtium-gallery
	install -Dm644 $(MAN_DIR)/vtium-gallery.1 $(DESTDIR)/usr/share/man/man1/vtium-gallery.1
endif
ifneq ($(PAM_SESSION),)
	install -Dm644 $(VTIUM_INSTALL)/vtium.pam $(DESTDIR)/etc/pam.d/vtium
endif
ifneq ($(SPLIT),)
	install -Dm644 $(VTIUM_INSTALL)/vtium-split.conf $(DESTDIR)/usr/lib/sysusers.d/vtium-split.conf
endif

# vtium as a package ships it, staged under DESTDIR with PREFIX, so that a
# package's build can be one call: make install DESTDIR="$pkgdir"
# PREFIX=/usr PKGNAME="$pkgname" (ADR-1500 D1, D3). packaging/arch's AUR
# recipes call this target and install-terminfo, and the vtium-fonts
# recipe calls install-fonts. make install stages the console, built with the
# minspec profile and FEATURES and made to start its font helper at
# PREFIX/bin/vtium-font-helper and to run PREFIX/bin/vtium-config for
# vtium config, the font helper, the configuration tool with its short name
# PREFIX/bin/vtcfg, a link to it, and its completion scripts for zsh, bash
# and fish in PREFIX/share (ADR-1407 D8, D9), the clipboard program
# PREFIX/bin/vtium-clipboard and its short name PREFIX/bin/vticlip, a link to
# it (ADR-1007 D1), with images in FEATURES the image helper, which the
# console starts at PREFIX/bin/vtium-image, its sysusers file in
# PREFIX/lib/sysusers.d, which creates the helper's account for the login
# prompt (ADR-1101 D1, D2), and the picture gallery tool as
# PREFIX/bin/vtium-gallery (ADR-1500 D8), the VT unit vtium@.service and its
# getty fallback vtium-getty@.service, generated by tools/vt/units.sh, the
# example configuration /etc/vtium/vtium.conf.example, the font sets FRITS
# names in their category folders under /etc/vtium/fonts and the layers
# FRIT_LAYERS names in /etc/vtium/fonts/layers, all of which stay in /etc
# whatever PREFIX is, because vtium reads its configuration and its font
# sets from /etc/vtium alone (ADR-1204 D9, ADR-1500 D3, D4, D8), the example
# udev rules and hwdb fragment as documentation,
# LICENSE_FILES under PKGNAME's name, the man pages in PREFIX/share/man, the
# color schemes, preset vtlooks and, with filters in FEATURES, shader files
# in PREFIX/share/vtium with the schemes'
# license texts in PKGNAME's license folder, and with libseat and logind in
# FEATURES seat mode's unit vtium-seat@.service and the PAM file
# /etc/pam.d/vtium (ADR-1400 D3), with split as well seat mode's second unit
# vtium-seat-split@.service, and with split in FEATURES the sysusers
# file vtium-split.conf in PREFIX/lib/sysusers.d, which makes the accounts of
# the privilege split (ADR-1400 D4).
# HWACCEL and DISPLAY_BUFFERS set the defaults of hwaccel and
# display-buffers that both builds read from the key table (ADR-1500 D8),
# and DEFAULT_FONT the font sets the console draws when no font is named.
# make install-terminfo stages vtium's terminfo entry, compiled under its
# name xterm-vtium and its alias vtium, with LICENSE and COPYING, for the
# package that holds the terminfo entry alone. Neither target stages a file
# an installed kmscon's packages own: nothing under /etc/kmscon, no terminfo
# entry named kmscon and no kmsconvt@ unit. The builds use the host's
# toolchain, as a distribution's package builds do, in a target directory
# of their own, INSTALL_TARGET_DIR.
# CARGO_BUILD_FLAGS goes to each cargo call, as --frozen for a package build
# that fetched its crates first.
PREFIX := /usr/local
PKGNAME := vtium
# The license files make install and make install-tree stage in the
# package's license directory: vtium's LICENSE, COPYING, which holds the
# notices for the third-party code and data vtium builds in, and the two
# license texts COPYING points to, the SIL Open Font License of the Unifont
# font and the license of X.Org's color names. make install-terminfo stages
# LICENSE and COPYING alone, because the terminfo entry holds neither the
# font nor the color names. tiny-skia's BSD-3-Clause notice goes with the
# font helper, which draws SVG pointer files with it (ADR-1309).
LICENSE_FILES := LICENSE COPYING crates/vtium-font/data/OFL-1.1.txt crates/vtium-term/gen-color-names/src/rgb-license.txt crates/vtium-font-helper/licenses/tiny-skia-LICENSE
INSTALL_TARGET_DIR := $(or $(CARGO_TARGET_DIR),target)/install
CARGO_BUILD_FLAGS :=
# make install stages the package's font files, color schemes, preset
# vtlooks, shader files and pointer file under PREFIX/share/vtium, so make install-build builds the console
# and vtium-config to read them from there, and the list of a fresh install
# names the folder the fonts really are in. At PREFIX=/usr these are the
# folders both read when the variables are unset.
package_folders = VTIUM_PACKAGE_FONTS=$(PREFIX)/share/vtium/fonts VTIUM_PACKAGE_PALETTES=$(PREFIX)/share/vtium/palettes VTIUM_PACKAGE_LOOKS=$(PREFIX)/share/vtium/looks VTIUM_PACKAGE_SHADERS=$(PREFIX)/share/vtium/shaders VTIUM_PACKAGE_POINTERS=$(PREFIX)/share/vtium/pointers.svg
UNITDIR := $(PREFIX)/lib/systemd/system
TERMINFO_SRC := $(VTIUM_INSTALL)/xterm-vtium.ti
# The build settings a package names for three defaults (ADR-1500 D8):
# HWACCEL, on or off, DISPLAY_BUFFERS, 1, 2 or 3, and DEFAULT_FONT,
# cullet-mono or terminus. Each target that builds the console or a helper
# hands each setting named to its builds as VTIUM_HWACCEL,
# VTIUM_DISPLAY_BUFFERS and VTIUM_DEFAULT_FONT. Those targets are make
# install-build, make minspec, make vt-dev-console, make config-release,
# make font-helper-release and make image-release. The review targets, make
# vt-install, make install-tree and the tier 3 runs build through them, so
# their builds take the settings too. The key table makes each of the first
# two the key's default. DEFAULT_FONT chooses the font sets the console draws when
# no font is named: cullet-mono, then terminus where it cannot use
# cullet-mono, or terminus alone. Unnamed, the key table's own defaults
# stand, and the console draws cullet-mono first in a build with features
# and terminus alone in the minspec build, so that cargo build --profile
# minspec gives terminus too (ADR-1204 D2).
#
# make reads a setting named on its command line, and one exported in the
# shell. An exported HWACCEL, DISPLAY_BUFFERS or DEFAULT_FONT therefore
# reaches tier 3's install tree as well. make checks each value for every
# target that builds.
#
# A review target or make vt-install given a binary with VTIUM_BIN builds
# no console. It refuses each of the settings named on make's command line,
# because it could not give that setting to the binary.
build_settings = $(if $(HWACCEL),VTIUM_HWACCEL=$(HWACCEL) )$(if $(DISPLAY_BUFFERS),VTIUM_DISPLAY_BUFFERS=$(DISPLAY_BUFFERS) )$(if $(DEFAULT_FONT),VTIUM_DEFAULT_FONT=$(DEFAULT_FONT) )
# vtium-config builds separately, without the console's features.
# Pass the minspec order on a build with no explicit font or features.
config_settings = $(build_settings)$(if $(strip $(DEFAULT_FONT) $(FEATURES)),,VTIUM_DEFAULT_FONT=terminus )
SETTINGS_GOALS := install install-build install-tree minspec vt-dev-console config-release font-helper-release image-release $(VT_GOALS) vt-install tier3 tier3-minimal tier3-images tier3-nosystemd
ifneq ($(filter $(SETTINGS_GOALS),$(MAKECMDGOALS)),)
ifneq ($(and $(HWACCEL),$(filter-out on off,$(HWACCEL))$(word 2,$(HWACCEL))),)
$(error HWACCEL is on or off, not '$(HWACCEL)')
endif
ifneq ($(and $(DISPLAY_BUFFERS),$(filter-out 1 2 3,$(DISPLAY_BUFFERS))$(word 2,$(DISPLAY_BUFFERS))),)
$(error DISPLAY_BUFFERS is 1, 2 or 3, not '$(DISPLAY_BUFFERS)')
endif
ifneq ($(and $(DEFAULT_FONT),$(filter-out cullet-mono terminus,$(DEFAULT_FONT))$(word 2,$(DEFAULT_FONT))),)
$(error DEFAULT_FONT is cullet-mono or terminus, not '$(DEFAULT_FONT)')
endif
endif
# The console a review target or make vt-install builds, or none when
# VTIUM_BIN names one already built.
vt_console_build := $(strip $(vt_build) $(if $(filter vt-install,$(MAKECMDGOALS)),$(filter $(VTIUM_DEV),$(VTIUM_BIN))))
ifneq ($(filter $(VT_GOALS) vt-install,$(MAKECMDGOALS)),)
ifeq ($(vt_console_build),)
ifneq ($(strip $(filter command line,$(origin HWACCEL)) $(filter command line,$(origin DISPLAY_BUFFERS)) $(filter command line,$(origin DEFAULT_FONT))),)
$(error $(firstword $(filter $(VT_GOALS) vt-install,$(MAKECMDGOALS))): HWACCEL, DISPLAY_BUFFERS and DEFAULT_FONT set the defaults a build bakes into the console, and VTIUM_BIN=$(VTIUM_BIN) is built already; leave them out, or leave VTIUM_BIN out so the console is built with them)
endif
endif
endif
# Each of these targets stages under DESTDIR alone: DESTDIR is not empty
# and not the machine's own root, so none of them writes a file over the
# packaged vtium's or beside it in /usr/local. make install, make
# install-terminfo and make install-fonts also need DESTDIR named, while
# make install-tree stages under its own default, target/install-tree.
STAGE_GOALS := install install-terminfo install-fonts install-tree
stage_goal = $(firstword $(filter $(STAGE_GOALS),$(MAKECMDGOALS)))
ifneq ($(filter $(STAGE_GOALS),$(MAKECMDGOALS)),)
ifneq ($(filter install install-terminfo install-fonts,$(MAKECMDGOALS)),)
ifeq ($(origin DESTDIR),file)
$(error $(firstword $(filter install install-terminfo install-fonts,$(MAKECMDGOALS))): name DESTDIR=DIR, the directory it stages the files under; it never installs onto this machine)
endif
endif
ifeq ($(strip $(DESTDIR)),)
$(error $(stage_goal): DESTDIR is empty, which would install onto this machine; name the directory it stages the files under)
endif
ifeq ($(shell readlink -m -- '$(DESTDIR)'),/)
$(error $(stage_goal): DESTDIR=$(DESTDIR) is this machine's root; name the directory it stages the files under)
endif
endif
# make install writes PREFIX into the font sets with sed, where &, | and \
# have a meaning of their own, so it refuses a PREFIX that holds one.
ifneq ($(filter install,$(MAKECMDGOALS)),)
ifneq ($(findstring &,$(PREFIX))$(findstring |,$(PREFIX))$(findstring \,$(PREFIX)),)
$(error install: PREFIX=$(PREFIX) holds &, | or \, which make install cannot write into the font sets; name a PREFIX without them)
endif
endif

.PHONY: install-build
install-build: ## Build what make install stages, for PREFIX (default /usr/local), with FEATURES='...', HWACCEL=on|off, DISPLAY_BUFFERS=1|2|3, DEFAULT_FONT=cullet-mono|terminus and CARGO_BUILD_FLAGS='...' when named
	$(build_settings)$(package_folders) VTIUM_FONT_HELPER=$(PREFIX)/bin/vtium-font-helper VTIUM_CONFIG_TOOL=$(PREFIX)/bin/vtium-config $(if $(IMAGES),VTIUM_IMAGE=$(PREFIX)/bin/vtium-image) VTIUM_REVISION=$(or $(shell git describe --always --dirty 2>/dev/null),unknown) $(call build-dir,$(INSTALL_TARGET_DIR)) cargo rustc $(CARGO_BUILD_FLAGS) --profile minspec -p vtium --bin vtium --target-dir $(INSTALL_TARGET_DIR) $(if $(strip $(FEATURES)),--features '$(strip $(FEATURES))') -- $(RELR_LINK)
	$(call check-relr,$(INSTALL_TARGET_DIR)/minspec/vtium)
	grep -qaF '$(PREFIX)/bin/vtium-font-helper' $(INSTALL_TARGET_DIR)/minspec/vtium || { echo "$(INSTALL_TARGET_DIR)/minspec/vtium does not start its helper at $(PREFIX)/bin/vtium-font-helper" >&2; exit 1; }
	grep -qaF '$(PREFIX)/bin/vtium-config' $(INSTALL_TARGET_DIR)/minspec/vtium || { echo "$(INSTALL_TARGET_DIR)/minspec/vtium does not run vtium-config at $(PREFIX)/bin/vtium-config" >&2; exit 1; }
# At PREFIX=/usr this path is also the one vtium is built with when
# VTIUM_IMAGE is unset, so there the check passes whether or not VTIUM_IMAGE
# reached the build, and the console is right either way. It still catches
# a console left from a build for another prefix, which lacks the path.
ifneq ($(IMAGES),)
	grep -qaF '$(PREFIX)/bin/vtium-image' $(INSTALL_TARGET_DIR)/minspec/vtium || { echo "$(INSTALL_TARGET_DIR)/minspec/vtium does not start its image helper at $(PREFIX)/bin/vtium-image" >&2; exit 1; }
endif
	$(config_settings)$(package_folders) $(call build-dir,$(INSTALL_TARGET_DIR)) cargo build $(CARGO_BUILD_FLAGS) --release -p vtium-config -p vtium-font-helper -p vtium-clipboard $(if $(IMAGES),-p vtium-image-helper) --target-dir $(INSTALL_TARGET_DIR)

.PHONY: install
install: font-files-check install-build ## Stage what the vtium package ships under DESTDIR=DIR, for PREFIX (default /usr/local), PKGNAME (default vtium) and FRITS='...' (default terminus cullet-mono jetbrains-mono unifont-icons unscii-icons), with the font files make font-files and make cullet-mono stage: make install DESTDIR=DIR PREFIX=/usr
	install -Dm755 $(INSTALL_TARGET_DIR)/minspec/vtium $(DESTDIR)$(PREFIX)/bin/vtium
	install -Dm755 $(INSTALL_TARGET_DIR)/release/vtium-config $(DESTDIR)$(PREFIX)/bin/vtium-config
	ln -sfn vtium-config $(DESTDIR)$(PREFIX)/bin/vtcfg
	$(call install-completions,$(DESTDIR)$(PREFIX)/share)
	install -Dm755 $(INSTALL_TARGET_DIR)/release/vtium-font-helper $(DESTDIR)$(PREFIX)/bin/vtium-font-helper
	install -Dm755 $(INSTALL_TARGET_DIR)/release/vtium-clipboard $(DESTDIR)$(PREFIX)/bin/vtium-clipboard
	ln -sfn vtium-clipboard $(DESTDIR)$(PREFIX)/bin/vticlip
ifneq ($(IMAGES),)
	install -Dm755 $(INSTALL_TARGET_DIR)/release/vtium-image $(DESTDIR)$(PREFIX)/bin/vtium-image
	install -Dm644 $(VTIUM_INSTALL)/vtium-image.conf $(DESTDIR)$(PREFIX)/lib/sysusers.d/vtium-image.conf
	install -Dm755 $(GALLERY) $(DESTDIR)$(PREFIX)/bin/vtium-gallery
	install -Dm644 $(MAN_DIR)/vtium-gallery.1 $(DESTDIR)$(PREFIX)/share/man/man1/vtium-gallery.1
endif
	$(call install-man,$(DESTDIR)$(PREFIX)/share/man)
	tools/vt/units.sh --name vtium --exec $(PREFIX)/bin/vtium --by 'make install' --conflicts 'kmsconvt@%i.service'$(SEAT_UNITS) $(DESTDIR)$(UNITDIR)
ifneq ($(PAM_SESSION),)
	install -Dm644 $(VTIUM_INSTALL)/vtium.pam $(DESTDIR)/etc/pam.d/vtium
endif
ifneq ($(SPLIT),)
	install -Dm644 $(VTIUM_INSTALL)/vtium-split.conf $(DESTDIR)$(PREFIX)/lib/sysusers.d/vtium-split.conf
endif
	install -Dm644 crates/vtium-settings/templates/vtium.conf.example $(DESTDIR)/etc/vtium/vtium.conf.example
	$(call install_frits,$(frit_files),$(call layer_paths,$(FRIT_LAYERS)))
# The sets and layers name the font files by their path under /usr, so for
# another PREFIX make install rewrites that path in each one it staged. With
# no set and no layer staged there is no folder to rewrite in.
ifneq ($(PREFIX),/usr)
	$(if $(strip $(FRITS) $(FRIT_LAYERS)),find $(DESTDIR)/etc/vtium/fonts -type f \( -name '*.vtfrit' -o -name '*.vtlayer' \) -exec sed -i 's|/usr/share/vtium/fonts/|$(PREFIX)/share/vtium/fonts/|g' {} +)
endif
	install -Dm644 -t $(DESTDIR)$(PREFIX)/share/doc/vtium/examples $(VTIUM_INSTALL)/examples/71-vtium-local.rules $(VTIUM_INSTALL)/examples/vtium.hwdb
	install -Dm644 $(VTIUM_INSTALL)/pointers.svg $(DESTDIR)$(PREFIX)/share/vtium/pointers.svg
	$(call install-font-files,$(DESTDIR)$(PREFIX)/share/vtium/fonts,$(DESTDIR)$(PREFIX)/share/licenses/$(PKGNAME))
	$(call install-package-data,$(DESTDIR)$(PREFIX)/share/vtium,$(DESTDIR)$(PREFIX)/share/licenses/$(PKGNAME))
	install -Dm644 -t $(DESTDIR)$(PREFIX)/share/licenses/$(PKGNAME) $(LICENSE_FILES)

.PHONY: install-fonts
install-fonts: ## Stage the font sets and layers the vtium-fonts package ships, FONTS_FRITS='...' and FONTS_LAYERS='...' (default the catalog but the sets and layers a console package ships), in /etc/vtium/fonts under DESTDIR=DIR, and the package's list of the fonts it activates, every font the catalog names, in share/vtium/batch.d/vtium-fonts.conf under PREFIX (default /usr/local; the vtium-fonts recipe names PREFIX=/usr)
	$(call install_frits,$(call frit_paths,$(FONTS_FRITS)),$(call layer_paths,$(FONTS_LAYERS)))
	install -dm755 $(DESTDIR)$(PREFIX)/$(dir $(FONT_LIST))
	tools/fonts/list write $(DESTDIR)$(PREFIX)/$(FONT_LIST) $(FONT_LIST_SETS)

.PHONY: install-terminfo
install-terminfo: ## Stage vtium's terminfo entry, compiled as xterm-vtium and its alias vtium, under DESTDIR=DIR for PREFIX and PKGNAME (default vtium-terminfo) (needs tic)
	@[ -f '$(TERMINFO_SRC)' ] || { echo "install-terminfo: no $(TERMINFO_SRC), the entry it compiles" >&2; exit 1; }
	install -dm755 $(DESTDIR)$(PREFIX)/share/terminfo
	tic -x -e xterm-vtium -o $(DESTDIR)$(PREFIX)/share/terminfo $(TERMINFO_SRC)
	@[ -f '$(DESTDIR)$(PREFIX)/share/terminfo/x/xterm-vtium' ] && [ -f '$(DESTDIR)$(PREFIX)/share/terminfo/v/vtium' ] && [ -z "$$(find '$(DESTDIR)$(PREFIX)/share/terminfo' -type f ! -path '*/x/xterm-vtium' ! -path '*/v/vtium')" ] || { echo "install-terminfo: tic did not compile xterm-vtium and its alias vtium alone" >&2; exit 1; }
	install -Dm644 -t $(DESTDIR)$(PREFIX)/share/licenses/$(if $(filter command line,$(origin PKGNAME)),$(PKGNAME),vtium-terminfo) LICENSE COPYING

# The vendor archive each GitHub release carries: the source of the outside
# crates Cargo.lock names, for a package manager that builds with no network
# (ADR-1500 D9). tools/vendor/archive's header describes the archive, how it
# stays byte-identical for a commit and how the check builds offline.
# VENDOR_VERSION names the version in the file name; without it the script
# takes HEAD's tag, or git describe. The check copies Cullet Mono's faces
# for make install from CULLET_MONO_OUT when make cullet-mono has built them
# there, and builds them itself when it has not.
VENDOR_DIR = $(or $(CARGO_TARGET_DIR),target)/vendor-archive

.PHONY: vendor-archive
vendor-archive: export VTIUM_VENDOR_VERSION = $(value VENDOR_VERSION)
vendor-archive: ## Write the release files for the commit HEAD names into VENDOR_DIR: the source archives vtium-VERSION.tar.gz and .zip from git archive, the vendor archive vtium-VERSION-vendor.tar.zst with the source of every crate Cargo.lock names, its .sha256, the manifest of its crates, vtium-VERSION-dependencies.tsv, and SHA256SUMS over them all (VENDOR_DIR=DIR, VENDOR_VERSION=VERSION)
	tools/vendor/archive pack '$(VENDOR_DIR)'

.PHONY: vendor-archive-check
vendor-archive-check: export VTIUM_VENDOR_VERSION = $(value VENDOR_VERSION)
vendor-archive-check: export VTIUM_VENDOR_CULLET_MONO = $(abspath $(CULLET_MONO_OUT))
vendor-archive-check: vendor-archive ## Write the release files, check them against SHA256SUMS and the source archives against the commit, then build the workspace and make install from a clean copy of HEAD with the archive unpacked over it, offline and --locked, and fail if it does not build or if the manifest does not list the archive's crates (stages the font files first: needs the network once, and FontForge 20251009 unless make cullet-mono has built the faces)
	tools/vendor/archive check '$(VENDOR_DIR)'

# The ARM single-board computers minspec is judged against
# (docs/architecture.md): each target links against a pinned Debian sysroot
# and runs its tests under qemu-user, through tools/arm's wrappers
# (tools/arm/README.md). The sysroots live in a cache every checkout shares.
# The wrappers are named here, for these targets alone, so a native build on
# an ARM machine uses its own toolchain.
ARM_TARGETS      ?= aarch64-unknown-linux-gnu armv7-unknown-linux-gnueabihf
ARM_TEST_TARGETS ?= aarch64-unknown-linux-gnu
arm arm-test arm-memory: export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER = $(ARM_WRAP)/aarch64-unknown-linux-gnu-cc
arm arm-test arm-memory: export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER = $(ARM_WRAP)/aarch64-unknown-linux-gnu-run
arm arm-test arm-memory: export PKG_CONFIG_aarch64_unknown_linux_gnu = $(ARM_WRAP)/aarch64-unknown-linux-gnu-pkg-config
arm arm-test arm-memory: export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER = $(ARM_WRAP)/armv7-unknown-linux-gnueabihf-cc
arm arm-test arm-memory: export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_RUNNER = $(ARM_WRAP)/armv7-unknown-linux-gnueabihf-run
arm arm-test arm-memory: export PKG_CONFIG_armv7_unknown_linux_gnueabihf = $(ARM_WRAP)/armv7-unknown-linux-gnueabihf-pkg-config
# Each target's sysroot directory, which moves when its pins change. The
# pkg-config crate reruns a build script when this changes, so libudev-sys
# never keeps a search path into a sysroot the pins have left. It is
# expanded once, when make reads the line: a recursively expanded variable
# re-expands inside its own $(shell) and overflows make's stack.
ifneq ($(filter arm arm-test arm-memory,$(MAKECMDGOALS)),)
ARM64_SYSROOT := $(shell tools/arm/sysroot dir arm64)
ARMHF_SYSROOT := $(shell tools/arm/sysroot dir armhf)
arm arm-test arm-memory: export PKG_CONFIG_SYSROOT_DIR_aarch64_unknown_linux_gnu := $(ARM64_SYSROOT)
arm arm-test arm-memory: export PKG_CONFIG_SYSROOT_DIR_armv7_unknown_linux_gnueabihf := $(ARMHF_SYSROOT)
endif

.PHONY: arm-sysroot
arm-sysroot: ## Fetch and verify the Debian sysroots the ARM targets link against (VTIUM_ARM_SYSROOTS=DIR)
	tools/arm/sysroot fetch arm64 armhf

# The oldest Rust vtium builds on: the rust-version Cargo.toml declares. The
# build has a target directory of its own, msrv under the target directory
# in use, so the other builds keep theirs; under make gates that is in the
# gate's own directory.
ifneq ($(filter msrv,$(MAKECMDGOALS)),)
MSRV := $(shell sed -n 's/^rust-version = "\(.*\)"$$/\1/p' Cargo.toml)
endif
MSRV_DIR = $(or $(CARGO_TARGET_DIR),target)/msrv

# make deny, a gate, checks the license and the source of every crate that a
# lock file of vtium's names, and runs cargo-deny's bans check on them, against
# deny.toml, which says which lock files and why. make advisories checks the
# workspace's crates against the RustSec advisory database, which cargo-deny
# downloads, so it is no gate: CI runs it as the job advisories. Both need
# cargo-deny at DENY_VERSION, the version CI installs, so that the gate judges
# the same way on every machine.
DENY_VERSION   = 0.20.2
DENY_INSTALL   = cargo install --locked cargo-deny --version $(DENY_VERSION)
DENY_MANIFESTS = Cargo.toml tools/shader-timing/Cargo.toml tools/scroll-timing/Cargo.toml $(sort $(wildcard crates/*/fuzz/Cargo.toml crates/*/gen-*/Cargo.toml tools/gen-*/Cargo.toml))
define deny-version
@v=$$(cargo deny --version 2>/dev/null) || v=; [ "$$v" = "cargo-deny $(DENY_VERSION)" ] || { echo "$@ needs cargo-deny $(DENY_VERSION), and this machine has $${v:-no cargo-deny}. Install it with: $(DENY_INSTALL)" >&2; exit 1; }
endef

# make test-all-features and make test-default, two gates, run the
# workspace's tests with every feature and with the default build. They run
# the tests with cargo-nextest, which runs each test in a process of its own
# and as many at once as the machine has cores, where cargo test runs one test
# binary after another. nextest runs no doctests, so each target then runs
# them with cargo test --doc. Both commands run to the end, so one failing
# test binary never hides another. Both targets need cargo-nextest at
# NEXTEST_VERSION, the version CI installs, so that the gates judge the same
# way on every machine.
NEXTEST_VERSION = 0.9.151
NEXTEST_INSTALL = cargo install --locked cargo-nextest@$(NEXTEST_VERSION)
define nextest-version
@v=$$(cargo nextest --version 2>/dev/null | sed -n '1s/^cargo-nextest \([^ ]*\).*/\1/p'); [ "$$v" = "$(NEXTEST_VERSION)" ] || { echo "$@ needs cargo-nextest $(NEXTEST_VERSION), and this machine has $${v:+cargo-nextest }$${v:-no cargo-nextest}. Install it with: $(NEXTEST_INSTALL)" >&2; exit 1; }
endef
# The workspace's tests under nextest, then its doctests, with the cargo
# flags $(1), and a failure if either failed.
workspace-tests = status=0; cargo nextest run --workspace $(1) --no-fail-fast || status=1; cargo test --doc --workspace $(1) || status=1; exit $$status

.PHONY: test-all-features
test-all-features: ## Run the workspace's tests and doctests with every feature, the tests with cargo-nextest (needs cargo-nextest at NEXTEST_VERSION)
	$(nextest-version)
	$(call workspace-tests,--all-features)

.PHONY: test-default
test-default: ## Run the workspace's tests and doctests in the default build, the tests with cargo-nextest (needs cargo-nextest at NEXTEST_VERSION)
	$(nextest-version)
	$(call workspace-tests,)

.PHONY: keymaps
keymaps: ## Compile the keyboard tests' keymap fixtures again from this machine's xkeyboard-config with xkbcli, and record its version (needs xkbcli)
	tools/keymaps/compile

.PHONY: deny
deny: ## Check the license and the source of every crate that a lock file of vtium's names against deny.toml (needs cargo-deny at DENY_VERSION)
	$(deny-version)
	@status=0; for m in $(DENY_MANIFESTS); do echo "deny: $$m"; cargo deny --locked --manifest-path "$$m" --workspace check bans licenses sources || status=1; done; exit $$status

.PHONY: advisories
advisories: ## Check the workspace's crates against the RustSec advisory database, which cargo-deny downloads (needs the network and cargo-deny at DENY_VERSION)
	$(deny-version)
	cargo deny --locked check advisories

.PHONY: msrv
msrv: ## Build the workspace, its tests and the minspec profile with the oldest Rust vtium builds on, Cargo.toml's rust-version, in target/msrv or CARGO_TARGET_DIR/msrv (rustup installs that Rust when it is missing)
	@[ -n "$(MSRV)" ] || { echo "msrv: Cargo.toml declares no rust-version" >&2; exit 1; }
	@rustup run $(MSRV) rustc --version >/dev/null 2>&1 || rustup toolchain install $(MSRV) --profile minimal --no-self-update
	$(call build-dir,$(MSRV_DIR)) cargo +$(MSRV) build --workspace --all-features --all-targets --locked --target-dir $(MSRV_DIR)
	$(call build-dir,$(MSRV_DIR)) cargo +$(MSRV) build --profile minspec --locked --target-dir $(MSRV_DIR)

.PHONY: arm
arm: arm-sysroot ## Build the minspec profile for each ARM target, target/TRIPLE/minspec (ARM_TARGETS='...'; needs clang)
	VTIUM_REVISION=$(or $(shell git describe --always --dirty 2>/dev/null),unknown) cargo build --profile minspec $(REMAP_PATHS) $(addprefix --target ,$(ARM_TARGETS))
	for t in $(ARM_TARGETS); do \
		VTIUM_REVISION=$(or $(shell git describe --always --dirty 2>/dev/null),unknown) cargo rustc --profile minspec $(REMAP_PATHS) -p vtium --bin vtium --target $$t -- $(RELR_LINK) $(ICF_LINK) || exit 1; \
		$(call check-relr,$(or $(CARGO_TARGET_DIR),target)/$$t/minspec/vtium) || exit 1; \
		$(call check-paths,$(or $(CARGO_TARGET_DIR),target)/$$t/minspec/vtium) || exit 1; \
		$(call check-glibc,$(or $(CARGO_TARGET_DIR),target)/$$t/minspec/vtium) || exit 1; \
	done

.PHONY: arm-test
arm-test: arm-sysroot ## Run the workspace's tests for each ARM target under qemu-user (ARM_TEST_TARGETS='...'; needs clang, qemu-user)
	cargo test --workspace --all-features --no-fail-fast $(addprefix --target ,$(ARM_TEST_TARGETS))

# vtium-term's memory bounds on a 32-bit target, a gate: tests/memory.rs pins
# the 32-bit figures beside the 64-bit ones, so a change that moves either
# fails on its own target. aarch64 runs the whole suite natively in CI's
# arm-native job. Only the library's tests and tests/memory.rs run, in a
# release build, because vtium-term's whole debug suite under qemu-user takes
# more than ten minutes. They run once without images and once with every
# feature, and the second run goes ahead when the first fails.
.PHONY: arm-memory
arm-memory: arm-sysroot ## Run vtium-term's library tests and tests/memory.rs for armv7 under qemu-user, in a release build, without images and with every feature (needs clang, qemu-user)
	@status=0; for features in '' --all-features; do \
		echo "arm-memory: vtium-term $${features:-without images}"; \
		cargo test --release -p vtium-term --target armv7-unknown-linux-gnueabihf $$features --no-fail-fast --lib --test memory || status=1; \
	done; exit $$status

# vtium-term's standing write benchmarks (crates/vtium-term/examples/
# write_bench.rs): the CPU time the terminal takes to interpret a full-screen
# redraw, a scroll flood, a run of clusters and plain text, with no renderer.
# It is no gate. BENCH='redraw cat' picks benchmarks, BENCH_REPS sets the
# repetitions, and BENCH_FEATURES passes features, for example images.
BENCH          ?=
BENCH_REPS     ?= 15
BENCH_FEATURES ?=
.PHONY: bench
bench: ## Time vtium-term's write benchmarks: ms a frame and a MiB, median with the fastest and slowest of BENCH_REPS runs (BENCH='redraw tui scroll clusters cat')
	cargo run --release -p vtium-term --example write_bench $(if $(BENCH_FEATURES),--features $(BENCH_FEATURES)) -- --reps $(BENCH_REPS) $(BENCH)

# vtium-render's drawing benchmark (crates/vtium-render/examples/
# draw_bench.rs): the CPU time the renderer takes to redraw a whole screen of
# text into memory, with font-ligatures off and on, and to draw the frame
# after a scroll or a write at 1024×768 and 1920×1080, in the redraw way, the
# copy and the pan. It is no gate. DRAW_BENCH='text scroll' picks benchmarks,
# 'scrolls' picks every scroll benchmark, and BENCH_REPS sets the repetitions.
# DRAW_BENCH_FEATURES sets vtium-render's features; without scroll-pan, the
# build the minspec console uses, the scroll benchmarks draw the redraw way
# alone.
DRAW_BENCH ?=
DRAW_BENCH_FEATURES ?= bidi,scroll-pan
.PHONY: draw-bench
draw-bench: ## Time a full CPU redraw of a 240×67 screen of text, and the frame after a scroll, a scroll in margins or on the alternate screen, IL, DL, one row or every row rewritten, at 1024×768 and 1920×1080 in the redraw way, the copy and the pan (DRAW_BENCH='text spaced underlined crt scrolls')
	cargo run --release -p vtium-render --features $(DRAW_BENCH_FEATURES) --example draw_bench -- --reps $(BENCH_REPS) $(DRAW_BENCH)

# The Boing benchmark (crates/vtium-gpu/examples/boing_bench.rs): the time a
# frame shaped like the browser demo's Boing takes on the GPU path on Mesa's
# llvmpipe, the part of it inside the GL, the renderer's own, and the quads
# it sent. It is no gate. BOING_BENCH='cpu' draws the same frames on the CPU
# path, and 'blank' leaves the grid under the picture blank.
BOING_BENCH ?=
.PHONY: boing-bench
boing-bench: ## Time a frame shaped like the demo's Boing on the GPU path on llvmpipe: a new opaque picture each frame over a grid of text (BOING_BENCH='gpu', 'cpu' or 'blank')
	cargo run --release -p vtium-gpu --example boing_bench -- $(BOING_BENCH)

# The GPU scroll benchmark (crates/vtium-gpu/examples/scroll_bench.rs): the
# scroll benchmarks of draw-bench on the GPU path on Mesa's llvmpipe, at
# 1024×768 and 1920×1080: the time a frame takes, the part of it inside the
# GL, the renderer's own, and the draws and quads it sent. It is no gate.
# GPU_SCROLL_BENCH='scroll region' picks benchmarks, and '--frames N' sets the
# frames. LP_NUM_THREADS sets llvmpipe's drawing threads; 0, the default
# here, draws on the calling thread.
GPU_SCROLL_BENCH ?=
LP_NUM_THREADS   ?= 0
.PHONY: gpu-scroll-bench
gpu-scroll-bench: ## Time the frame after a scroll, a scroll in margins or on the alternate screen, IL, DL, one row or every row rewritten, on the GPU path on llvmpipe at 1024×768 and 1920×1080 (GPU_SCROLL_BENCH='scroll region alternate il dl one-row every-row')
	LP_NUM_THREADS=$(LP_NUM_THREADS) cargo run --release -p vtium-gpu --example scroll_bench -- $(GPU_SCROLL_BENCH)

# Tier 1 and the capability probes, against the baselines and probes in
# tools/conformance/.
ifneq ($(filter conformance-scenarios-write,$(MAKECMDGOALS)),)
$(if $(NAMES),,$(error conformance-scenarios-write needs NAMES='scenario ...'))
endif
REPLAY_FLAGS := --features images,bidi,smooth-scroll --bins
REPLAY_GOALS := conformance conformance-probes conformance-testcases-write conformance-scenarios-write
.PHONY: conformance-build $(REPLAY_GOALS) conformance-issues
$(REPLAY_GOALS) conformance-issues: conformance-build
conformance-build:
	cargo build --release -p vtium-conformance $(if $(filter $(REPLAY_GOALS),$(MAKECMDGOALS)),$(REPLAY_FLAGS),--bin conformance)

conformance: ## Judge vtium against tier 1's baselines
	$(or $(CARGO_TARGET_DIR),target)/release/conformance run

conformance-probes: ## Run the capability probes through vtium-replay
	$(or $(CARGO_TARGET_DIR),target)/release/conformance probes

# Writes tier 1's state baselines of the test repository's test cases from
# vtium's output, into tools/testcases/baselines/tier1/; not a gate.
conformance-testcases-write: ## Write tier 1's state baselines of the test cases IDS='attributes/strike ...' (default: each without one), listed as unapproved; REPLACE=1 rewrites existing ones
	$(or $(CARGO_TARGET_DIR),target)/release/conformance testcases --write $(if $(REPLACE),--replace) --date $$(date +%F) $(IDS)

# Writes the transcript of each behaviour scenario that NAMES names, from
# vtium's output, and lists it as unapproved; not a gate. make bless runs
# it for each behaviour scenario that has no transcript.
conformance-scenarios-write: ## Write the transcript of each behaviour scenario NAMES='key-cursor-decckm ...' names, listed as unapproved; it refuses a scenario whose transcript exists
	$(or $(CARGO_TARGET_DIR),target)/release/conformance scenarios --write $(NAMES)

# Records real programs through a pty with this machine's bash, less, vim
# and tmux; not a gate.
.PHONY: conformance-record
conformance-record: ## Record the corpus's programs into OUT=DIR, each <name>.bin and <name>.cuts (NAMES='prog-shell ...', default all)
	$(if $(OUT),,$(error conformance-record needs OUT=DIR))
	cargo build --release -p vtium-conformance --features record --bin conformance-record
	$(or $(CARGO_TARGET_DIR),target)/release/conformance-record $(OUT) $(NAMES)

conformance-issues: ## Check ADR-1000's issue column and the capability list against GitHub's issue states (needs gh)
	$(or $(CARGO_TARGET_DIR),target)/release/conformance issues

.PHONY: test-tools
# The workspace tests cover the Rust tools. Here the font tests also
# need the console's build without deflate and the staged font files.
# shellcheck gates at warning: its info notes differ between versions, and
# the scripts' `A && B || die` is deliberate.
test-tools: gate-line-check specimens-cullet test-build-settings ## Test the VT and VM drivers, configuration tools, build and release scripts, font packages and gate checks
	python3 -I tools/vt/tests/test_vt.py
	python3 -I tools/vt/tests/test_accept.py
	python3 -I -B tools/vt/tests/test_shot.py
	python3 -I -B tools/vt/tests/test_kvm.py
	python3 -I tools/vt/tests/test_typepad.py
	python3 -I -B tools/vt/tests/test_vim_vt510.py
	cargo build -q -p vtium-config --bin vtium-config --features vtium-config-core/test-hooks
	python3 -I -B tools/vt/tests/test_locale.py
	python3 -I -B tools/tier3/test_t3img.py
	python3 -I -B tools/tier3/test_t3.py
	python3 -I -B tools/ci-local/test_run.py
	python3 -I -B tools/gallery/tests/test_gallery.py
	python3 -I -B tools/fuzz/test_run.py
	python3 -I -B tools/gates/test_run.py
	python3 -I -B tools/gates/test_status.py
	python3 -I -B tools/gates/test_features.py
	python3 -I -B tools/gates/test_ci_parity.py
	python3 -I -B docs/scripts/test_fork_refs.py
	python3 -I -B docs/scripts/test_prose.py
	python3 -I -B docs/scripts/test_claims.py
	python3 -I -B docs/scripts/test_coverage.py
	python3 -I -B tools/arm/test_sysroot.py
	python3 -I -B tools/stage/test_check.py
	python3 -I -B tools/ci/test_pages.py
	python3 -I -B tools/ci/test_nightly.py
	python3 -I -B tools/vendor/test_manifest.py
	python3 -I -B tools/vendor/test_archive.py
	python3 -I -B tools/release/test_check.py
	python3 -I -B tools/fonts/test_files.py
	python3 -I -B tools/fonts/test_list.py
	cargo test -q -p vtium-font --test set
	$(FONT_FILES_TOOL) fetch $(FONT_FILES)
	VTIUM_FONT_FILES=$(FONT_FILES) VTIUM_CULLET_MONO=$(CULLET_MONO_OUT) cargo test -q -p vtium-specimens --lib tiers
	$(call build-dir,$(CULLET_MONO_TARGET)) cargo test -q --manifest-path tools/cullet-mono/Cargo.toml --target-dir $(CULLET_MONO_TARGET)
	$(call build-dir,$(SHADER_TIMING_TARGET)) cargo test -q --locked --manifest-path tools/shader-timing/Cargo.toml --target-dir $(SHADER_TIMING_TARGET)
	$(call build-dir,$(SCROLL_TIMING_TARGET)) cargo test -q --locked --manifest-path tools/scroll-timing/Cargo.toml --target-dir $(SCROLL_TIMING_TARGET)
	@if cargo tree -p vtium --target $(X86_TARGET) -e no-dev,features -i vtium-font | grep -q 'feature "deflate"'; then echo "the console enables vtium-font's deflate feature, which only vtium-config takes (ADR-1200 D19)" >&2; exit 1; else echo "the console links no deflate"; fi
	@if command -v shellcheck >/dev/null; then shellcheck -S warning -x tools/vt/*.sh tools/vt/checks/*.sh tools/vt/sections/*.sh tools/vt/locale/*.sh tools/tier3/fetch-image.sh tools/tier3/fetch-debian.sh tools/tier3/showcase.sh tools/gallery/gallery tools/tier3/guest/setup tools/tier3/guest/t3 tools/tier3/guest/t3-agent tools/tier3/guest/t3-use-cases tools/tier3/guest/t3-use-cases-agent tools/tier3/guest/t3-novt tools/tier3/guest/tier3-install tools/tier3/guest-sysvinit/setup tools/tier3/guest-sysvinit/tier3-install tools/tier3/guest-sysvinit/t3-console tools/arm/sysroot tools/arm/wrap tools/vendor/archive tools/fonts/files tools/fonts/list && echo "shellcheck: clean at warning"; else echo "shellcheck: not installed, skipped"; fi

# ADR-1500 D8. Keep this build apart from the workspace tests, which
# exercise the source defaults. The package uses the same key table for
# the console, vtium-config get and the Settings tab.
BUILD_SETTINGS_TARGET = $(or $(CARGO_TARGET_DIR),target)/build-settings
.PHONY: test-build-settings
test-build-settings: ## Check the package defaults in the console and vtium-config and keep them out of the generated documentation
	VTIUM_HWACCEL=on VTIUM_DISPLAY_BUFFERS=3 $(call build-dir,$(BUILD_SETTINGS_TARGET)) \
		cargo test -q --target-dir $(BUILD_SETTINGS_TARGET) -p vtium --features gpu --lib -- \
		--include-ignored --exact \
		config::tests::package_defaults_hold_until_vtium_conf_overrides_them \
		check::tests::a_clean_configuration_exits_zero \
		config::doc::tests::generated_files_match_the_table \
		config::doc::tests::the_example_parses_to_the_defaults \
		video::tests::the_count_the_build_names_comes_first \
		app::tests::display_buffers_reaches_the_count_each_display_keeps
	VTIUM_HWACCEL=on VTIUM_DISPLAY_BUFFERS=3 $(call build-dir,$(BUILD_SETTINGS_TARGET)) \
		cargo test -q --target-dir $(BUILD_SETTINGS_TARGET) -p vtium-config-core --lib -- \
		--include-ignored --exact \
		commands::tests::package_defaults_hold_until_vtium_conf_overrides_them

.PHONY: fuzz
# FUZZ_TARGETS and FUZZ_TIME reach tools/fuzz/run through the environment;
# its docstring describes the run, the corpus and the rows it appends.
fuzz: export FUZZ_TARGETS := $(value FUZZ_TARGETS)
fuzz: export FUZZ_TIME := $(value FUZZ_TIME)
fuzz: ## Run each fuzz target for 60 s, or FUZZ_TIME=N, and append a row per target to crates/CRATE/fuzz/runs.tsv (FUZZ_TARGETS='crate:target ...'; needs nightly and cargo-fuzz)
	tools/fuzz/run

# The review targets block until the run ends, then print its answers. Their
# variables reach tools/vt/vt.sh through the environment, unexpanded, never as
# recipe text: VT=N picks the VT, DEMO_ARGS='...' passes vtium options (split
# like shell words, quotes honoured, nothing expanded), DRY_RUN=1 prints the
# commands without running them, and VT_DEBUG=1 runs vtium with --debug and
# copies the kernel's DRM state beside the log.
$(VT_GOALS): export VTIUM_VT_BIN = $(value VTIUM_BIN)
$(VT_GOALS): export VTIUM_VT_HELPER = $(value VTIUM_HELPER_BIN)
$(VT_GOALS): export VTIUM_VT_CONFIG_TOOL = $(value VTIUM_CONFIG_BIN)
$(VT_GOALS): export VTIUM_VT_NR = $(value VT)
$(VT_GOALS): export VTIUM_VT_ARGS = $(value DEMO_ARGS)
$(VT_GOALS): export VTIUM_VT_DRY_RUN = $(value DRY_RUN)
$(VT_GOALS): export VTIUM_VT_DEBUG = $(value VT_DEBUG)
$(VT_GOALS): export VTIUM_VT_FEATURES = $(value FEATURES)
# With pictures, the image helper built with the console, which run-vt.sh
# gives vtium as it gives it the glyph helper.
$(VT_GOALS): export VTIUM_VT_IMAGE = $(if $(IMAGES),$(value VTIUM_IMAGE_BIN))
# GUIDE and GUIDE_STEPS are make vt-check's; one exported in the shell does
# not reach the others.
$(VT_GOALS): export VTIUM_VT_GUIDE =
$(VT_GOALS): export VTIUM_VT_STEPS =
# CONF is make vt-login's, make vt-shell's and make vt-check's.
$(VT_GOALS): export VTIUM_VT_CONF =
# RENDER_PATH and LOOK are make vt-accept's; the others run vtium as
# DEMO_ARGS and CONF say.
$(VT_GOALS): export VTIUM_VT_RENDER_PATH =
$(VT_GOALS): export VTIUM_VT_LOOK =
# SHOTS is make vt-accept's.
$(VT_GOALS): export VTIUM_VT_SHOTS =
# The specimens binary is make vt-accept's, whose walk runs it.
$(VT_GOALS): export VTIUM_VT_SPECIMENS =

.PHONY: vt-accept
vt-accept: export VTIUM_VT_SESSION = accept
vt-accept: export VTIUM_VT_RENDER_PATH = $(value RENDER_PATH)
vt-accept: export VTIUM_VT_LOOK = $(value LOOK)
vt-accept: export VTIUM_VT_PAGES = $(value PAGES)
vt-accept: export VTIUM_VT_SHOTS = $(value SHOTS)
vt-accept: export VTIUM_VT_SPECIMENS = $(value VTIUM_SPECIMENS_BIN)
vt-accept: $(vt_build) $(vt_helpers_build) $(vt_image_build) $(vt_specimens_build) ## Run the acceptance pass on the development VT or a free VT, with pictures and bidi unless FEATURES is named, on the CPU path or the GPU path, every page answered and the pass recorded, then print the pass; LOOK runs it with that vtlook, which the record names; PAGES walks only those pages, and the record says the pass is not a full pass; SHOTS=1 saves a PNG of each page's screen beside the record (RENDER_PATH=cpu|gpu, LOOK=crt, PAGES='card 56-glyph-fit', SHOTS=1, VT=N, FEATURES='...', DEMO_ARGS='...', DRY_RUN=1, VT_DEBUG=1)
	tools/vt/vt.sh

.PHONY: vt-login
vt-login: export VTIUM_VT_SESSION = login
vt-login: export VTIUM_VT_CONF = $(value CONF)
vt-login: $(vt_build) $(vt_helpers_build) $(vt_image_build) ## Run vtium with a login prompt on the development VT or a free VT, until the first logout, with the image helper when FEATURES has images and CONF in place of the review's vtium.conf when named (VT=N, CONF=PATH, FEATURES='...', DEMO_ARGS='...', VT_DEBUG=1)
	tools/vt/vt.sh

.PHONY: vt-shell
vt-shell: export VTIUM_VT_SESSION = shell
vt-shell: export VTIUM_VT_CONF = $(value CONF)
vt-shell: $(vt_build) $(vt_helpers_build) $(vt_image_build) ## Run your login shell, as you, in vtium on the development VT or a free VT; exit it to end the run; with the image helper when FEATURES has images and CONF in place of the review's vtium.conf when named (VT=N, CONF=PATH, FEATURES='...', DEMO_ARGS='...', VT_DEBUG=1)
	tools/vt/vt.sh

# Without GUIDE it fails before the build, naming the guides.
ifneq ($(filter vt-check,$(MAKECMDGOALS)),)
ifeq ($(GUIDE),)
$(error vt-check: GUIDE=NAME, a guide in tools/vt/checks: $(basename $(notdir $(wildcard tools/vt/checks/*.guide))))
endif
endif
.PHONY: vt-check
vt-check: export VTIUM_VT_SESSION = guide
vt-check: export VTIUM_VT_GUIDE = $(value GUIDE)
vt-check: export VTIUM_VT_STEPS = $(value GUIDE_STEPS)
vt-check: export VTIUM_VT_CONF = $(value CONF)
vt-check: $(vt_build) $(vt_helpers_build) $(vt_image_build) ## Run a guide's checks on the development VT or a free VT, with the image helper when FEATURES has images and CONF in place of the review's vtium.conf when named; the operator answers (GUIDE=NAME, GUIDE_STEPS='2 3', CONF=PATH, FEATURES='...', VT_DEBUG=1)
	tools/vt/vt.sh

# What the display shows now, as a PNG at its own size (tools/vt/shot.sh):
# OUT names the file, CARD a DRM card in place of the first whose kmsgrab
# opens, and PLAIN=1 takes the plain download without trying VAAPI. They
# reach the script through the environment, never as recipe text. ffmpeg runs
# through sudo, which asks for a password in this terminal.
ifneq ($(filter vt-shot,$(MAKECMDGOALS)),)
ifeq ($(OUT),)
$(error vt-shot: OUT=FILE names the PNG it writes)
endif
endif
.PHONY: vt-shot
vt-shot: export VTIUM_SHOT_OUT = $(value OUT)
vt-shot: export VTIUM_SHOT_CARD = $(value CARD)
vt-shot: export VTIUM_SHOT_PLAIN = $(value PLAIN)
vt-shot: ## Capture what the display shows now as a PNG at its own size, with ffmpeg's kmsgrab through sudo, detiled through VAAPI when it is there; fails on a blank frame (OUT=FILE, CARD=/dev/dri/cardN, PLAIN=1)
	tools/vt/shot.sh --out="$$VTIUM_SHOT_OUT" $${VTIUM_SHOT_CARD:+--card="$$VTIUM_SHOT_CARD"} $${VTIUM_SHOT_PLAIN:+--plain}

# A development build of vtium as the console of one VT, across reboots,
# under names of its own, vtium-dev@ and /usr/local/bin/vtium-dev, beside the
# packaged vtium (docs/vt-review.md, "Installing vtium on a VT"): VT=N names
# it, and DRY_RUN=1 prints the units and every command without running any.
# Their variables reach tools/vt/vt-install.sh through the environment, never
# as recipe text. Run as root, the build would leave root's files in target/,
# and the script asks sudo for each step that needs root, so root is refused
# before anything is built. The tests, whose stand-ins write only under their
# own root (VTIUM_VT_STANDINS), may run as root, but make vt-install then
# needs the binary and the helpers named with VTIUM_BIN, VTIUM_HELPER_BIN
# and, with images in FEATURES, VTIUM_IMAGE_BIN, so that no build runs as
# root.
ifneq ($(filter $(VT_INSTALL_GOALS),$(MAKECMDGOALS)),)
ifeq ($(shell id -u),0)
ifeq ($(VTIUM_VT_STANDINS),)
$(error $(firstword $(filter $(VT_INSTALL_GOALS),$(MAKECMDGOALS))): run it as yourself, not as root or under sudo; it asks sudo for each step that needs root)
endif
ifneq ($(and $(filter vt-install,$(MAKECMDGOALS)),$(strip $(vt_build) $(vt_dev_build))),)
$(error vt-install: as root under the tests' stand-ins, name the binary and the helper with VTIUM_BIN=PATH VTIUM_HELPER_BIN=PATH, and with images in FEATURES the image helper with VTIUM_IMAGE_BIN=PATH, so that no build runs as root and leaves root's files in target/)
endif
endif
endif
$(VT_INSTALL_GOALS): export VTIUM_VT_BIN = $(value VTIUM_BIN)
$(VT_INSTALL_GOALS): export VTIUM_VT_NR = $(value VT)
$(VT_INSTALL_GOALS): export VTIUM_VT_FONT_HELPER = $(value VTIUM_HELPER_BIN)
$(VT_INSTALL_GOALS): export VTIUM_VT_IMAGE = $(value VTIUM_IMAGE_BIN)
$(VT_INSTALL_GOALS): export VTIUM_VT_DRY_RUN = $(value DRY_RUN)

# The development console: the minspec build, with FEATURES, made to start
# its helper at VTIUM_DEV_HELPER and, with images in FEATURES, its image
# helper at VTIUM_DEV_IMAGE, which vt-install installs. The console carries
# VT_IMAGES_MARKER exactly when it is built with images, as vt-install reads
# it.
.PHONY: vt-dev-console
vt-dev-console: ## Build the console make vt-install installs, target/vt-dev/x86_64-unknown-linux-gnu/minspec/vtium, with FEATURES='...', HWACCEL=on|off, DISPLAY_BUFFERS=1|2|3 and DEFAULT_FONT=cullet-mono|terminus when named (needs clang)
	$(build_settings)VTIUM_FONT_HELPER=$(VTIUM_DEV_HELPER) $(if $(IMAGES),VTIUM_IMAGE=$(VTIUM_DEV_IMAGE)) VTIUM_REVISION=$(or $(shell git describe --always --dirty 2>/dev/null),unknown) $(call build-dir,$(VTIUM_DEV_DIR)) cargo rustc --profile minspec $(REMAP_PATHS) -p vtium --bin vtium --target $(X86_TARGET) --target-dir $(VTIUM_DEV_DIR) $(if $(strip $(FEATURES)),--features '$(strip $(FEATURES))') -- $(RELR_LINK) $(ICF_LINK)
	$(call check-relr,$(VTIUM_DEV))
	$(call check-paths,$(VTIUM_DEV))
	$(call check-glibc,$(VTIUM_DEV))
ifneq ($(IMAGES),)
	grep -qaF '$(VTIUM_DEV_IMAGE)' $(VTIUM_DEV) || { echo "$(VTIUM_DEV) does not start its image helper at $(VTIUM_DEV_IMAGE)" >&2; exit 1; }
	grep -qaF '$(VT_IMAGES_MARKER)' $(VTIUM_DEV) || { echo "$(VTIUM_DEV) is built with images but lacks the line '$(VT_IMAGES_MARKER)' that vt-install tells such a build by (tools/vt/vt-install.sh)" >&2; exit 1; }
else
	! grep -qaF '$(VT_IMAGES_MARKER)' $(VTIUM_DEV) || { echo "$(VTIUM_DEV) is built without images but carries the line '$(VT_IMAGES_MARKER)' that vt-install tells a build with images by (tools/vt/vt-install.sh)" >&2; exit 1; }
endif

.PHONY: vt-install
vt-install: $(vt_build) $(vt_dev_build) ## Install a development build as vtium-dev on VT N in place of its getty, started at every boot (VT=N, DRY_RUN=1, FEATURES='...', HWACCEL=on|off, DISPLAY_BUFFERS=1|2|3, DEFAULT_FONT=cullet-mono|terminus)
	@case "$$VTIUM_VT_DRY_RUN" in '') tools/vt/vt-install.sh install "$$VTIUM_VT_NR" ;; 1) tools/vt/vt-install.sh install --dry-run "$$VTIUM_VT_NR" ;; *) echo "DRY_RUN=$$VTIUM_VT_DRY_RUN: 1 or nothing" >&2; exit 1 ;; esac

.PHONY: vt-uninstall
vt-uninstall: ## Undo make vt-install on VT N: vtium-dev off, its getty back, the files it wrote removed (VT=N, DRY_RUN=1)
	@case "$$VTIUM_VT_DRY_RUN" in '') tools/vt/vt-install.sh uninstall "$$VTIUM_VT_NR" ;; 1) tools/vt/vt-install.sh uninstall --dry-run "$$VTIUM_VT_NR" ;; *) echo "DRY_RUN=$$VTIUM_VT_DRY_RUN: 1 or nothing" >&2; exit 1 ;; esac

# Mesa keeps its shader cache in files that every GL program of the user
# shares, in ~/.cache by default, and maps those files into memory. When
# another program rewrites a file that a run has mapped, the run dies with
# SIGBUS, as make tier2 did while other GL runs drew. Each target that
# starts GL therefore keeps a cache of its own in the cargo target
# directory, which only its own runs use; a gate of make gates has a target
# directory of its own, so it has its own cache too. The cache stays between
# runs, so a run compiles only the shaders the last one did not, and cargo
# clean removes it. arm-test runs the sysroot's older Mesa, so its cache
# stays apart from the host Mesa's as well.
MESA_CACHES = $(abspath $(or $(CARGO_TARGET_DIR),target))/mesa-shader-cache
tier2 arm-test test-tools gates: export MESA_SHADER_CACHE_DIR = $(MESA_CACHES)/$@

# Tier 2 against its baselines in tools/tier2/baselines, then each test case of tools/testcases in each
# of tier 2's test configurations against its baseline in tools/testcases/baselines/tier2. The report
# names this checkout's commit, as tier 3's does (T3_REV). tier2 runs tier2-fonts first, which fetches
# the outline fonts the outline screens draw with into $XDG_CACHE_HOME/vtium/tier2/fonts, and Adwaita's
# default cursor file the pointer-file-adwaita screen draws into $XDG_CACHE_HOME/vtium/tier2/pointers,
# and checks each against its SHA-256; once they are cached, it fetches nothing. tier2-record draws each
# test case's baseline that is missing and lists it as unapproved, with REASON or the day's date.
.PHONY: tier2 tier2-fonts tier2-record
tier2: tier2-fonts ## Draw tier 2's screens and the test cases in each test configuration, and judge them against their baselines
	T2_VTIUM_REV=$(T3_REV) $(or $(CARGO_TARGET_DIR),target)/release/tier2 run

tier2-record: tier2-fonts ## Draw each test case's missing tier 2 baseline into tools/testcases/baselines/tier2 and list it as unapproved (REASON=TEXT)
	$(or $(CARGO_TARGET_DIR),target)/release/tier2 record --reason "$(or $(REASON),drawn by tier 2 on $(shell date +%F); waits for the maintainer's eye)"

tier2-fonts: ## Fetch tier 2's pinned outline fonts and its pinned Adwaita cursor file into the cache, checking each SHA-256
	cargo build --release -p vtium-tier2 --features gpu --bins
	$(or $(CARGO_TARGET_DIR),target)/release/tier2 fetch-fonts

# The demonstration set (vtium/vtium#142): the test card drawn for each
# display profile into docs/specimens/, and judged against what is committed.
# The profiles drawn from font sets draw the glyphs vtium-font-helper's
# engine generates from the pinned fonts specimens-fonts keeps in
# $XDG_CACHE_HOME/vtium/specimens/fonts. The specimens binary links that
# engine, so it starts no helper program. The profiles a default install
# draws take Cullet Mono's faces, which specimens-fonts copies there from
# what make cullet-mono builds, and builds when neither has them.
# specimens-check runs specimens-fonts first, so the gate make specimens-check
# fetches the fonts on its first run and finds them in the cache after that.
SPECIMENS_FONTS = $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/vtium/specimens/fonts
.PHONY: specimens specimens-check specimens-fonts specimens-build specimens-cullet
specimens-cullet:
	@(for f in $(CULLET_MONO_FACES); do [ -f $(SPECIMENS_FONTS)/$$f ] || [ -f $(CULLET_MONO_OUT)/$$f ] || exit 1; done) || $(MAKE) cullet-mono

specimens specimens-fonts: specimens-build
specimens-build:
	cargo build --release -p vtium-specimens --bins

specimens: ## Draw the test card for each display profile into docs/specimens (REVIEW=DIR copies each collage there)
	$(or $(CARGO_TARGET_DIR),target)/release/specimens draw $(if $(REVIEW),--review $(REVIEW))

specimens-check: specimens-fonts ## Draw the specimens again, after make specimens-fonts: an accepted profile that moved fails, an unapproved one reports drift
	$(or $(CARGO_TARGET_DIR),target)/release/specimens check
	cargo test --locked --release -p vtium-specimens --example spectrum -- --include-ignored

specimens-fonts: specimens-cullet ## Fetch the profiles' pinned fonts into the cache, checking each SHA-256, with Cullet Mono's faces copied from make cullet-mono, which runs when neither the cache nor its folder has them, and Terminus's files from make font-files, which runs when neither has them
	@(for f in $(filter ter-%,$(FONT_FILE_NAMES)); do [ -f $(SPECIMENS_FONTS)/$$f ] || [ -f $(FONT_FILES)/$$f ] || exit 1; done) || $(FONT_FILES_TOOL) fetch $(FONT_FILES)
	$(or $(CARGO_TARGET_DIR),target)/release/specimens fetch-fonts --cullet-mono $(CULLET_MONO_OUT) --font-files $(FONT_FILES)

# Cullet Mono, vtium's outline Terminus with Nerd Fonts' icons, built from
# the sources that tools/cullet-mono/pins.tsv pins. Not a gate: it needs
# the network once, which fetches the sources into
# $XDG_CACHE_HOME/vtium/cullet-mono. FontForge runs in the pinned image of
# tools/cullet-mono/Containerfile when docker or podman answers, and on the
# host otherwise, which then needs FontForge 20251009 and Python.
# CULLET_MONO_RUN=host or CULLET_MONO_RUN=container chooses one. The build
# fails unless each face has the SHA-256 that pins.tsv pins.
# cullet-mono-check checks the faces that cullet-mono built, without
# building them again.
#
# References:
# - ADR-1204 D2: the sources, the name and the icon sets.
# - ADR-1204 D2's note of 2026-12-02, later: the pinned container.
CULLET_MONO_TARGET = $(or $(CARGO_TARGET_DIR),target)/cullet-mono-tool
CULLET_MONO := $(call build-dir,$(CULLET_MONO_TARGET)) cargo run --release --manifest-path tools/cullet-mono/Cargo.toml --target-dir $(CULLET_MONO_TARGET) --
CULLET_MONO_OUT := $(or $(CARGO_TARGET_DIR),target)/cullet-mono
.PHONY: font-files font-files-check
font-files: ## Stage the Terminus and Unifont files every build installs in target/font-files: Terminus 4.49.1's archive fetched once into the cache, and each file checked against tools/fonts/pins.tsv (needs curl and the network once)
	$(FONT_FILES_TOOL) fetch $(FONT_FILES)

font-files-check: ## Check the font files make install stages, in target/font-files and target/cullet-mono, against their pins
	$(FONT_FILES_TOOL) check $(FONT_FILES) $(CULLET_MONO_OUT)

.PHONY: cullet-mono cullet-mono-check
cullet-mono: ## Build Cullet Mono from its pinned sources into target/cullet-mono, and check each face against its pinned SHA-256: FontForge runs in a pinned image when docker or podman answers, and on the host otherwise, CULLET_MONO_RUN=host|container to choose (needs the network once)
	$(CULLET_MONO) build --out $(CULLET_MONO_OUT) $(if $(CULLET_MONO_RUN),--run $(CULLET_MONO_RUN))

cullet-mono-check: ## Check the Cullet Mono faces in target/cullet-mono against pins.tsv, without building them again
	$(CULLET_MONO) check $(CULLET_MONO_OUT)

# The shader timing harness, which times spatial shaders off-screen on a
# GPU's render node through EGL, with no DRM master. Not a gate: its numbers
# belong to the machine that runs it. DEVICE picks the GPU: surfaceless (the
# default, the GPU Mesa picks), software (llvmpipe) or a render node such as
# /dev/dri/renderD128. ARGS passes more options, such as ARGS='--frames 7'.
# The rows go to target/shader-timing/DEVICE.tsv as well as to the terminal.
#
# References:
# - ADR-1304 D18, "measuring first": what the harness measures, and why.
SHADER_TIMING_TARGET = $(or $(CARGO_TARGET_DIR),target)/shader-timing-tool
SHADER_TIMING := $(call build-dir,$(SHADER_TIMING_TARGET)) cargo run --release --locked --manifest-path tools/shader-timing/Cargo.toml --target-dir $(SHADER_TIMING_TARGET) --
SHADER_TIMING_OUT := $(or $(CARGO_TARGET_DIR),target)/shader-timing
.PHONY: shader-timing
shader-timing: ## Time the spatial shaders of ADR-1304 D18 off-screen on DEVICE (surfaceless, software or a render node; default surfaceless) at 1920x1080 and 3840x2160, into target/shader-timing/DEVICE.tsv; ARGS='...' passes more options
	@mkdir -p $(SHADER_TIMING_OUT)
	$(SHADER_TIMING) run --device '$(or $(DEVICE),surfaceless)' --tsv '$(SHADER_TIMING_OUT)/$(notdir $(or $(DEVICE),surfaceless)).tsv' $(ARGS)

# The scroll timing tool, which times three ways to scroll the CPU path's
# display on a KMS device: the copy from a ring in system memory, the move
# of rows within the display's buffer and the pan over a taller buffer,
# beside today's redraw. Not a gate: its numbers belong to the machine that
# runs it. The tool takes DRM master, so it never runs on a desktop that is
# showing. DEVICE=tier3, the default, runs it in tier 3's 1-vCPU guest, once
# at 1920x1080 and once at 1366x768, into target/tier3/scroll-timing/. A
# card's path, such as DEVICE=/dev/dri/card1, runs it on that card at its
# preferred mode, into target/scroll-timing/cardN.tsv, as a user who may
# take DRM master, from a text console nobody else draws on. ARGS passes
# more options to the tool, such as ARGS='--frames 60'.
#
# References:
# - ADR-1310 D6, "The measurement": what the tool measures, and why.
SCROLL_TIMING_TARGET := $(or $(CARGO_TARGET_DIR),target)/scroll-timing-tool
SCROLL_TIMING_OUT := $(or $(CARGO_TARGET_DIR),target)/scroll-timing
.PHONY: scroll-timing
scroll-timing: ## Time ADR-1310 D6's three ways to scroll on DEVICE (default tier3, the 1-vCPU guest; or a card such as /dev/dri/card1, which takes DRM master); ARGS='...' passes more options
	@if [ '$(or $(DEVICE),tier3)' = tier3 ]; then \
		$(MAKE) --no-print-directory tier3-image && $(T3_PY) tools/tier3/t3_scrolltiming.py -- $(ARGS); \
	else \
		$(call build-dir,$(SCROLL_TIMING_TARGET)) cargo build --release --locked --manifest-path tools/scroll-timing/Cargo.toml --target-dir $(SCROLL_TIMING_TARGET) && \
		mkdir -p $(SCROLL_TIMING_OUT) && \
		$(SCROLL_TIMING_TARGET)/release/scroll-timing run --device '$(DEVICE)' --tsv '$(SCROLL_TIMING_OUT)/$(notdir $(DEVICE)).tsv' $(ARGS); \
	fi

# What the maintainer reviews tier 1's baselines on (ADR-1505, V3); not a
# gate. tier1-shots replays every case of the corpus and of vtium's own
# cases, and every behaviour scenario, through vtium-replay's code, checks
# each against its baselines, and draws the terminal through vtium's renderer
# into PNGs with a manifest (tools/conformance/README.md, "Tier 1's
# pictures"). A screen that shows Arabic draws in tier 2's scripts font
# set, which make tier2-fonts fetches. OUT must be new, empty or an earlier run's output.
# tier1-play is each picture's live path: it plays one case or scenario in
# this terminal from the same replay, one screen at a time, so a vtium
# console draws each screen itself.
TIER1_SHOTS := $(or $(OUT),$(or $(CARGO_TARGET_DIR),target)/tier1-shots)
.PHONY: tier1-shots tier1-play
tier1-shots: ## Draw every tier 1 baseline as a PNG through vtium's renderer in unifont, and Arabic in tier 2's scripts fonts, with manifest.json, into OUT=DIR (default target/tier1-shots)
	cargo build --release -p vtium-tier1-shots --features draw --bins
	$(or $(CARGO_TARGET_DIR),target)/release/tier1-shots $(TIER1_SHOTS)

tier1-play: ## Play one tier 1 case (CASE=NAME) or scenario (SCENARIO=NAME) in this terminal, one screen at a time from the replay its pictures come from; q stops
	@if [ -n "$(CASE)" ] && [ -z "$(SCENARIO)" ]; then :; elif [ -z "$(CASE)" ] && [ -n "$(SCENARIO)" ]; then :; else echo "make tier1-play takes CASE=NAME or SCENARIO=NAME" >&2; exit 2; fi
	cargo build --release -p vtium-tier1-shots --features draw --bins
	$(or $(CARGO_TARGET_DIR),target)/release/tier1-play $(if $(CASE),case $(CASE),scenario $(SCENARIO))

# What the maintainer reviews vtium-config's TUI screen baselines and the
# design notes book on (tools/tui-review/README.md); none is a gate.
# tui-shots plays the bytes the baseline tests capture through vtium's
# renderer into PNGs; tui-demo opens the TUI on the baselines' fixtures or the
# book's laptop in a throwaway home that tools/tui-review/demo removes
# afterwards; tui-macro plays a macro with no terminal and writes each
# screenshot as text, as the book's screens were drawn.
TUI_SHOTS := $(or $(OUT),$(or $(CARGO_TARGET_DIR),target)/tui-shots)
TUI_MACRO_OUT := $(or $(OUT),$(or $(CARGO_TARGET_DIR),target)/tui-macro/$(basename $(notdir $(MACRO))))
.PHONY: tui-shots tui-demo tui-macro tui-test
tui-test: export VTIUM_USE_CASE := $(if $(filter command line,$(origin CASE)),$(value CASE))
tui-test: ## Run the vtium-config acceptance cases locally. Use CASE=looks/ or a full case name to narrow the run.
	cargo build -p vtium-font-helper
	cargo test -p vtium-config --test scenarios every_use_case -- --nocapture

tui-shots: ## Draw every TUI screen baseline as a PNG through vtium's renderer in unifont, into OUT=DIR (default target/tui-shots), the unapproved ones included and marked
	rm -rf $(TUI_SHOTS)/bytes
	VTIUM_CONFIG_SHOTS=$(abspath $(TUI_SHOTS))/bytes cargo test -p vtium-config --test screens
	cargo build --release -p vtium-tui-review --bin tui-shots
	$(or $(CARGO_TARGET_DIR),target)/release/tui-shots crates/vtium-config/tests/screens $(TUI_SHOTS)/bytes $(TUI_SHOTS)

tui-demo: ## Try vtium-config in a temporary home with sample data. Choose FIXTURE=draft (default), large or book.
	cargo build -p vtium-config -p vtium-tui-review --bins
	tools/tui-review/demo $(or $(FIXTURE),draft) $(or $(CARGO_TARGET_DIR),target)/debug/tui-demo $(or $(CARGO_TARGET_DIR),target)/debug/vtium-config

tui-macro: ## Play MACRO=FILE with no terminal on the design notes book's laptop (or MACHINE=screenmap, large or fresh) at SIZE=100x30, and write each screenshot as text into OUT=DIR, a folder that does not exist yet (default target/tui-macro/NAME, emptied first); CONSOLE=vtium answers as a vtium console, and ARGS='...' passes tui-macro's other options
	@[ -n "$(MACRO)" ] || { echo "make tui-macro takes MACRO=FILE" >&2; exit 2; }
	cargo build -p vtium-tui-review --bin tui-macro
	$(if $(OUT),,rm -rf '$(TUI_MACRO_OUT)')
	$(or $(CARGO_TARGET_DIR),target)/debug/tui-macro --macro '$(MACRO)' --out '$(TUI_MACRO_OUT)' $(if $(MACHINE),--machine $(MACHINE)) $(if $(SIZE),--size $(SIZE)) $(if $(CONSOLE),--console $(CONSOLE)) $(ARGS)

# The documentation site (ADR-1502): Zensical, pinned with hashes in
# tools/site/requirements.txt, installed into a virtual environment under
# target/ and run from there. Its first run needs Python 3.11 or later and the
# network. None of these targets is a gate; CI's docs job runs the same strict
# build. After the build, make docs runs make site-social, tools/site's ignored
# test of the built site, which checks that every page carries the social card,
# the preview a shared link shows, with the home page's hero as its image. CI's
# docs job runs make site-social too. A filter that matches no test passes in
# cargo, so make site-social names the test exactly and fails unless the run
# reports that one test passed.
SITE_VENV := target/site-venv
SITE_SOCIAL_TEST := social::the_built_site_carries_the_social_card_on_every_page
$(SITE_VENV)/installed: tools/site/requirements.txt
	python3 -m venv $(SITE_VENV)
	$(SITE_VENV)/bin/pip install --quiet --require-hashes -r tools/site/requirements.txt
	touch $@

.PHONY: docs docs-serve site-social showcase showcase-grid
docs: $(SITE_VENV)/installed ## Build the documentation site into target/site in strict mode, which fails on a broken link or anchor, and check each page's social card
	$(SITE_VENV)/bin/zensical build --strict --clean
	$(MAKE) site-social

site-social: ## Check that each page of the site in target/site carries the social card (run make docs first)
	@out=$$(cargo test -q -p vtium-site --lib -- --ignored --exact $(SITE_SOCIAL_TEST) 2>&1); \
	status=$$?; printf '%s\n' "$$out"; \
	[ $$status -eq 0 ] || exit $$status; \
	printf '%s\n' "$$out" | grep -q '^test result: ok\. 1 passed;' || \
	  { echo "make site-social: no test named $(SITE_SOCIAL_TEST) ran" >&2; exit 1; }

docs-serve: $(SITE_VENV)/installed ## Serve the documentation site at http://localhost:8000 and rebuild it as you edit; it checks no links, so run make docs too
	$(SITE_VENV)/bin/zensical serve

showcase: ## Make the showcase screens in docs/showcase (tier 3, QEMU/KVM)
	tools/tier3/showcase.sh

showcase-grid: ## Make docs/showcase/grid.png again from the screens already in docs/showcase, with no VM; make showcase makes it too
	python3 -I -B tools/tier3/t3_showcase.py grid

# The crates' interfaces (ADR-1508 D1): rustdoc for each crate under crates/
# that has a library, on the pinned toolchain, written to target/doc. The
# flags turn every rustdoc warning into an error, a broken intra-doc link
# included, so the build is the check of rustdoc's links, which the site's
# strict build cannot see. make api first removes target/doc, so the
# reference holds only what this build writes, and no page that an earlier
# cargo doc left there. make site-api copies the reference into the built
# site under /api/, and make site builds the whole site that way.
#
# make api is a gate of the gate line. The docs workflow runs make site-api
# after Zensical builds the site, so the published site serves the reference
# under /api/, beside the pages Zensical builds from docs/api/.
API_DOC_DIR = $(or $(CARGO_TARGET_DIR),target)/doc
API_PACKAGES = $(foreach c,$(patsubst crates/%/src/lib.rs,%,$(wildcard crates/*/src/lib.rs)),-p $(c))
API_RUSTDOCFLAGS = -D warnings -D rustdoc::broken_intra_doc_links

.PHONY: api site-api site release-notes
api: ## Build the crates' interfaces with rustdoc into target/doc, failing on any rustdoc warning or broken intra-doc link
	rm -rf $(API_DOC_DIR)
	RUSTDOCFLAGS="$(API_RUSTDOCFLAGS)" cargo doc --no-deps --all-features --lib $(API_PACKAGES)

# make features-check runs clippy and rustdoc on each crate under crates/
# that declares cargo features, once with no feature and once with each
# feature alone, through tools/gates/features. The gate line's clippy and make
# api build every crate with every feature on, so they never see an import
# or a doc link that only a build with fewer features breaks. rustdoc runs
# with make api's flags. make features-check is a gate of the gate line.
.PHONY: features-check
features-check: ## Run clippy and rustdoc on each crate with no feature and with each feature alone, failing on any warning and naming the crate and the features
	RUSTDOCFLAGS="$(API_RUSTDOCFLAGS)" python3 -I -B tools/gates/features

# make strings-check runs the words check of ADR-1514, tools/strings, on
# the crates tools/strings/crates.tsv lists. It fails, naming each
# path:line, on a string of more than one word outside a words.rs, a words
# item that no code outside tests uses, a words item or a words.rs without
# its comment, an unnamed placeholder or a line break in a text, a test that
# repeats a text, and a word that tools/strings/forbidden.tsv forbids. In
# the crates and tables that tools/strings/reworded.tsv lists, it also
# fails on a sentence of more than 25 words, a sentence that opens with
# "It", or with "This" or "That" before a verb, and a word that
# tools/strings/dictionary.tsv lists as one not to use. The
# tool lexes every .rs file under crates/ and tools/ and builds no crate,
# so the check takes well under a second once the tool is built. It is a
# gate of the gate line, and docs/contributing/strings.md gives the loop of
# a person who edits the words.
#
# References:
# - ADR-1514 D5: the check, its seven kinds of failure, and its place in
#   the gate line.
# - ADR-1520 D5 and D6 item 2: the three rules of the rewording, held
#   only where reworded.tsv says.
.PHONY: strings-check
strings-check: ## Check the words of the crates tools/strings/crates.tsv lists: each string of more than one word in a words.rs, each words item used and documented, its placeholders named, its text on one line and free of the words forbidden.tsv lists, and no test repeating a text; in what reworded.tsv lists, no sentence over 25 words or opening with "It", and no word the dictionary rules out
	cargo run -q --release -p vtium-strings -- check

# make strings-review writes the strings review, a page that lists every
# words item of the crates tools/strings/crates.tsv lists, to
# target/strings-review/index.html, or under OUT=DIR. The page groups the
# items by crate and by words.rs, with a search and a crate filter, and
# shows each item's text, its doc comment, its file and line, the code that
# shows it, and a line of a snapshot where the text appears. It is a way to
# find a text: a person edits the words.rs in an editor, as the guides in
# docs/contributing/ describe. tools/strings reads the source as the words
# check does, so the page always matches the code it was made from. It is
# not a gate.
STRINGS_REVIEW := $(or $(OUT),target/strings-review)
.PHONY: strings-review
strings-review: ## Write a page of every words item, with its text, its file and line, and where it shows, to target/strings-review/index.html, to find a text to edit (OUT=DIR)
	cargo run -q --release -p vtium-strings -- review --out $(STRINGS_REVIEW)/index.html

# make strings-export writes every text of the words items that make
# strings-review lists, and of the text columns of ADR-1403's key table and
# ADR-1407's command and option tables, into one CSV file: a row for each
# text, with its identifier, its doc comment, the text, an empty
# replacement and criteria, and its file and line. The file is a snapshot
# of the commit the tree has checked out: it goes to
# target/strings/strings-<commit>.csv, or to OUT=FILE, and the export
# prints the commit. A person fills in the replacements in a spreadsheet,
# and make strings-import FILE=... writes them back into the words.rs files
# and the tables. The import reads the commit from the file's name, or
# from COMMIT=, and first prints which words.rs files and tables changed
# since that commit. It refuses a row whose text has changed since the
# export or whose replacement drops or renames a {placeholder}, applies
# the rest, and then runs the words check. It exits 1 on a refused row or
# a finding, and it moves no snapshot or baseline. The import takes
# COMMIT only from the command line or the environment, and not from make
# stage-check's default of HEAD below. docs/contributing/strings.md gives
# the cycle.
#
# References:
# - ADR-1514 D4: the export and import that the maintainer asked for on
#   2026-12-16.
.PHONY: strings-export
strings-export: ## Write every text that vtium shows a person into one CSV file, a row each with an empty replacement column, to edit in a spreadsheet, named for the commit it is exported from (OUT=FILE, default target/strings/strings-<commit>.csv)
	cargo run -q --release -p vtium-strings -- export $(if $(OUT),--out $(OUT))

.PHONY: strings-import
strings-import: ## Write the replacements of FILE, a CSV file from make strings-export, into the words.rs files and tables, after saying which of them changed since the export's commit, refusing a row whose text changed or whose placeholders differ, then run the words check (FILE=..., COMMIT=... when FILE's name does not name it)
	@[ -n "$(FILE)" ] || { echo "make strings-import takes FILE=..., the CSV file that make strings-export wrote" >&2; exit 2; }
	cargo run -q --release -p vtium-strings -- import $(FILE) $(if $(filter command line environment,$(origin COMMIT)),--commit $(COMMIT))

# make bless writes the baselines of every store again from vtium's output
# in one pass, with each store's own step: vtium-config's tests with
# VTIUM_CONFIG_BLESS=1 in one cargo-nextest run, and tier 1's writers of
# missing baselines. It lists each baseline that moved and that the step
# did not list as unapproved, with REASON or a reason of its own, and
# prints, store by store, the files that moved and the rows each list
# gained. It never takes a row off a list. STORES names the stores to run;
# the specimens and tier 2's test cases, which fetch fonts the first time,
# run only when STORES names them. The output of each build is in
# target/bless/. tools/unapproved/src/bin/bless/stores.rs lists the stores.
.PHONY: bless
bless: export BLESS_REASON = $(value REASON)
bless: ## Write each store's baselines again from vtium's output in one pass, list each moved baseline as unapproved, and print what moved in each store (STORES='tab-flow screens ...', REASON=TEXT); the specimens and tier 2's test cases run only when STORES names them
	$(nextest-version)
	cargo run -q -p vtium-unapproved --bin bless -- --date $$(date +%F) --reason "$$BLESS_REASON" $(STORES)

# make picture-sheet writes the picture sheet on which the maintainer
# approves vtium's baselines at V3: a card for every baseline that an
# unapproved list names, and for every baseline that moved or was added
# between BASE and HEAD, from every store of tools/picture-sheet's table:
# tier 1's state baselines and transcripts, tier 2's, vtium-render's, the
# specimens' and tier 3's pictures, and vtium-config's text screens and
# snapshots. A text screen is drawn by vtium itself in unifont, each screen
# of a snapshot under its caption, and tier 1's baselines show as text. A
# moved picture shows its picture at BASE, its picture at HEAD, and a
# picture of the pixels that changed, in red on black, with their count in
# its heading. The tool warns of each list row that names no baseline. The
# cards stand under a heading for each tier, store, crate, specimen profile
# and tier 3 variant, linked from the top of the page. Every picture is at
# 1:1, each card has Approved and Not approved radios and a note box, and
# each heading a button that approves its unmarked cards. The page's Copy
# verdicts button puts the picks on the clipboard as text for the session,
# ending with the rows to take off the unapproved lists, and Download
# approvals saves those rows as a file. A row goes only when every card it
# names is approved. The text under a card is the baseline's row in NOTES,
# a TSV of a baseline's path and the text; without a row, an unapproved
# baseline's text is its list's reason, and any other baseline's the
# subject of the last commit that touched it. ONLY=tier3, or a
# comma-separated list of tier1, tier2, render, specimens, tier3, screens
# and snapshots, limits the sheet to those sources, for a sheet too large
# to publish at once. The tool, tools/picture-sheet, reads the baselines
# through git, so the working tree does not matter. It writes
# OUT/index.html, the pictures under OUT/img/, and OUT/files.json, the list
# of files that the steering session publishes as the sheet.
#
# make picture-sheet APPLY=FILE takes the approved rows that FILE names off
# their unapproved lists in the working tree, and warns of each row a list
# does not hold; FILE may be the page's approvals file or its whole verdict
# text. The values reach the tool through the environment, never as recipe
# text.
#
# References:
# - ADR-1503 D10: only the maintainer approves a pixel baseline, by eye.
# - ADR-1505: V3, the maintainer's verdict on the picture sheet.
.PHONY: picture-sheet
picture-sheet: export PICTURE_SHEET_BASE = $(value BASE)
picture-sheet: export PICTURE_SHEET_HEAD = $(or $(value HEAD),HEAD)
picture-sheet: export PICTURE_SHEET_NOTES = $(value NOTES)
picture-sheet: export PICTURE_SHEET_OUT = $(or $(value OUT),target/picture-sheet)
picture-sheet: export PICTURE_SHEET_ONLY = $(value ONLY)
picture-sheet: export PICTURE_SHEET_APPLY = $(value APPLY)
picture-sheet: export PICTURE_SHEET_CHANGED = $(value CHANGED)
picture-sheet: ## Write the V3 picture sheet of every unapproved baseline and every baseline that moved or was added between BASE and HEAD, each at 1:1 with an approval form, to target/picture-sheet/index.html, and the files to publish to files.json beside it (BASE=COMMIT, HEAD=COMMIT, NOTES=TSV, OUT=DIR, ONLY=tier1,tier2,render,specimens,tier3,screens,snapshots, CHANGED=1 for the moved and added baselines alone); APPLY=FILE takes the page's approved rows off the unapproved lists instead
	cargo build -q --release -p vtium-picture-sheet
	@if [ -n "$$PICTURE_SHEET_APPLY" ]; then \
		$(or $(CARGO_TARGET_DIR),target)/release/picture-sheet --apply "$$PICTURE_SHEET_APPLY"; \
	else \
		test -n "$$PICTURE_SHEET_BASE" || { echo "make picture-sheet needs BASE=<commit>, or APPLY=<file>" >&2; exit 2; }; \
		$(or $(CARGO_TARGET_DIR),target)/release/picture-sheet --base "$$PICTURE_SHEET_BASE" --head "$$PICTURE_SHEET_HEAD" --out "$$PICTURE_SHEET_OUT" $${PICTURE_SHEET_NOTES:+--notes "$$PICTURE_SHEET_NOTES"} $${PICTURE_SHEET_ONLY:+--only "$$PICTURE_SHEET_ONLY"} $${PICTURE_SHEET_CHANGED:+--changed}; \
	fi

# make words-review reviews the baselines that a bulk rewording moved, so
# the maintainer need not look at each one. WORDS is the CSV of the
# rewording, as make strings-export wrote it and the maintainer edited it,
# and that CSV is the review of the words. The tool reads every baseline
# that moved between BASE and HEAD. A text screen whose every change is
# one of the CSV's new texts, and whose layout holds, is words-only: no
# line wider than the screen, no border moved, no new … or cut text, no
# block with another count of lines, no line gone, and the footer and the
# key hints on their rows. It writes OUT/approvals.tsv with the unapproved
# rows of the words-only baselines, OUT/index.html and OUT/report.txt with
# the flagged screens, a sample of up to ten words-only ones and the rest,
# and OUT/classes.tsv with every moved baseline's class. The sample's seed
# is HEAD's hash unless SEED= names one, and the report prints it. A
# picture needs eyes, because its text grid cannot be read. The tool
# applies nothing: once the maintainer has looked at the flagged screens
# and the sample, make picture-sheet APPLY=OUT/approvals.tsv applies the
# rows, and make picture-sheet BASE=... CHANGED=1 shows the rest. Without
# WORDS, no change is words-only.
#
# References:
# - ADR-1521 D5: a bulk rewording carries its own verdict.
.PHONY: words-review
words-review: export WORDS_REVIEW_BASE = $(value BASE)
words-review: export WORDS_REVIEW_HEAD = $(or $(value HEAD),HEAD)
words-review: export WORDS_REVIEW_WORDS = $(value WORDS)
words-review: export WORDS_REVIEW_SEED = $(value SEED)
words-review: export WORDS_REVIEW_OUT = $(or $(value OUT),target/words-review)
words-review: ## Sort the baselines that a bulk rewording moved between BASE and HEAD into words-only, flagged and the rest, by the CSV of WORDS and a layout check, and write the approvals file of the words-only ones and a report of the flagged ones and a seeded sample to target/words-review/ (BASE=COMMIT, HEAD=COMMIT, WORDS=CSV, SEED=N, OUT=DIR); it applies nothing
	cargo build -q --release -p vtium-picture-sheet
	@test -n "$$WORDS_REVIEW_BASE" || { echo "make words-review needs BASE=<commit>, the commit the CSV was exported from" >&2; exit 2; }
	$(or $(CARGO_TARGET_DIR),target)/release/picture-sheet --words-check --base "$$WORDS_REVIEW_BASE" --head "$$WORDS_REVIEW_HEAD" --out "$$WORDS_REVIEW_OUT" $${WORDS_REVIEW_WORDS:+--words "$$WORDS_REVIEW_WORDS"} $${WORDS_REVIEW_SEED:+--seed "$$WORDS_REVIEW_SEED"}

# make unused runs the unused-code check of ADR-1515, tools/unused. It
# lists, as path:line: kind: name, every pub item of a workspace library
# crate that no code outside tests names, every allow(dead_code) and
# expect(dead_code) outside tests, and every row of tools/unused/exempt.tsv
# that no item matches, then a table of the findings by crate and kind. It
# fails when it finds any. It reads the source with the words check's lexer
# and builds no crate, so it takes about half a second once the tool is
# built. It is a gate of the gate line, after make strings-check, and
# docs/contributing/unused.md says what to do with each finding.
#
# References:
# - ADR-1515 D1: the check and its findings.
# - ADR-1515 D5: the order, a count, the deletion, then the gate.
.PHONY: unused
unused: ## List the pub items of the library crates that no code outside tests names, and each allow(dead_code) or expect(dead_code) outside tests, with a count by crate and kind
	cargo run -q --release -p vtium-unused -- --counts

site-api: api ## Copy the crates' interfaces into the built site under target/site/api (run make docs first)
	@test -f target/site/index.html || { echo "target/site has no built site: run make docs first" >&2; exit 1; }
	mkdir -p target/site/api
	cp -R $(API_DOC_DIR)/. target/site/api/

site: docs ## Build the documentation site with the crates' interfaces under /api/
	$(MAKE) site-api

# A release's notes (ADR-1508 D3): docs/releases/VERSION.md is the one text,
# and this writes the GitHub release's body from it, with each link to a page
# of the site turned into the page's full address. The release's steps pass
# the file to gh release create --notes-file. The file goes to
# target/release-notes/ in the checkout even when CARGO_TARGET_DIR points
# elsewhere, because the release's steps name that path.
release-notes: ## Write the GitHub release body for VERSION=V from docs/releases/V.md to target/release-notes/V.md
	@test -n "$(VERSION)" || { echo "name the release: make release-notes VERSION=0.1.0-alpha.9" >&2; exit 1; }
	cargo run -q -p vtium-site --bin release-notes -- --out target/release-notes/$(VERSION).md $(VERSION)

# vtium's man pages, committed in man/. tools/man generates them in roff:
# vtium.conf(5)'s settings from the key table, each command's options from
# that command's own list, and the prose from tools/man/templates. make man
# writes them, and make man-check, a gate of the gate line, fails when a
# committed page differs from what the generator writes, or when mandoc's
# lint reports a warning or worse on one; a style note passes. make install
# and make install-tree install them in PREFIX/share/man, the gallery's page
# only with images in FEATURES, as its program.
#
# man-check runs the mandoc it finds on PATH. When there is none, as on an
# Arch desktop that keeps man-db, it runs the same lint in docker: it builds
# tools/man/mandoc.Dockerfile once as MANDOC_IMAGE, with Ubuntu 24.04's
# mandoc like CI's, and reuses that image afterwards. The container has no
# network, runs as the invoking user, and mounts only man/, read-only.
# mandoc's exit status passes through docker run, so a warning still fails
# the gate. MANDOC_DOCKER=0 turns the docker fallback off.
MAN_DIR := man
MAN_PAGES := vtium.8 vtium-config.1 vtium.conf.5 vtium-clipboard.1 vtium-gallery.1
MAN_LINT := mandoc -T lint -W warning $(addprefix $(MAN_DIR)/,$(MAN_PAGES))
MANDOC_DOCKER ?= 1
MANDOC_IMAGE := vtium-mandoc:1

.PHONY: man man-check
man: ## Write vtium's man pages into man/ from the key table, the commands' option lists and tools/man's templates
	cargo run -q -p vtium-man -- write $(MAN_DIR)

man-check: ## Fail when a man page in man/ is stale or mandoc -T lint finds a warning or worse in one (needs mandoc, or docker when mandoc is missing)
	cargo run -q -p vtium-man -- check $(MAN_DIR)
	@if command -v mandoc >/dev/null; then \
		echo "man-check: linting the man pages with $$(command -v mandoc)"; \
		$(MAN_LINT); \
	elif [ "$(MANDOC_DOCKER)" != 0 ] && docker info >/dev/null 2>&1; then \
		echo "man-check: mandoc is not installed, so man-check lints the man pages in the docker image $(MANDOC_IMAGE)"; \
		docker image inspect $(MANDOC_IMAGE) >/dev/null 2>&1 \
			|| docker build -t $(MANDOC_IMAGE) - < tools/man/mandoc.Dockerfile \
			|| { echo "man-check: cannot build the docker image $(MANDOC_IMAGE) from tools/man/mandoc.Dockerfile." >&2; exit 1; }; \
		docker run --rm --network=none --user "$$(id -u):$$(id -g)" \
			-v "$(CURDIR)/$(MAN_DIR):/vtium/$(MAN_DIR):ro" -w /vtium \
			$(MANDOC_IMAGE) $(MAN_LINT); \
	else \
		echo "man-check: mandoc is not installed and docker is not available, so man-check cannot lint the man pages. Install mandoc, or make docker available." >&2; \
		exit 1; \
	fi

# Tier 3: vtium's install tree in a QEMU/KVM guest with a real kernel VT and
# KMS device, its screens captured and compared with the baselines in
# tools/tier3/baselines (tools/tier3/README.md). QEMU runs headless as the invoking user. Each
# variant boots the machine tools/tier3/t3_scenario.py names; JOBS=N runs up to
# N variants at once, and with JOBS above 1, T3_DEADLINE=S stops a variant
# still running after S seconds. The default, JOBS=auto, runs as many at once
# as the host's cores and memory hold for the run's largest machine, which
# tools/tier3/t3.py works out; JOBS=1 runs them one after another, as the
# figures in tools/tier3/README.md want. GL variants never run together.
T3_DIR      := tools/tier3
T3_VM       := target/tier3/vm
T3_PY       := python3 -I -B
JOBS        ?= auto
T3_DEADLINE ?= 1800
# The guest images: a cache every vtium checkout shares, which
# target/tier3/vm/images links to, and where tier3-image fetches the pristine
# image and builds the base image.
T3_IMAGES   ?= $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/vtium/tier3/images

# The pinned guest: the official Arch Linux cloud image, verified against the
# arch-boxes signing key, and the Arch Linux Archive snapshot its packages
# come from, so a rerun installs the same package versions.
T3_IMAGE_VER    := 20261015.611680
T3_IMAGE        := Arch-Linux-x86_64-cloudimg-$(T3_IMAGE_VER).qcow2
T3_IMAGE_URL    := https://geo.mirror.pkgbuild.com/images/v$(T3_IMAGE_VER)
T3_IMAGE_SHA256 := 08754e28d91b1680086c6211ef4df13559e766fff7cdb4006489b14b5d281f08
T3_IMAGE_KEY    := 1B9A16984A4E8CB448712D2AE0B78BF4326C6F8F
T3_ARCHIVE      := 2026/10/20

# What a report records it measured and ran on: this checkout's commit, with
# +dirty for uncommitted changes, and the guest's pins.
T3_REV = $(shell git rev-parse --short HEAD 2>/dev/null)$(if $(shell git status --porcelain --untracked-files=no 2>/dev/null),+dirty)
# FEATURES, when make's command line names it, even empty, names the
# features the tree's console is built with, or was built with for
# tier3-run; the budget judges a tree built without any. tier3-run on the
# last run's tree takes them from that run's record and refuses a FEATURES
# that differs.
T3_FEATURES = $(if $(filter command line,$(origin FEATURES)),--features '$(strip $(FEATURES))')
T3_RUN = T3_VTIUM_REV=$(T3_REV) T3_IMAGE=$(T3_IMAGE) T3_IMAGE_SHA256=$(T3_IMAGE_SHA256) \
	T3_ARCHIVE=$(T3_ARCHIVE) $(T3_PY) $(T3_DIR)/t3.py run --jobs $(JOBS) \
	--deadline $(T3_DEADLINE) $(T3_FEATURES)

.PHONY: tier3-image
tier3-image: ## Fetch, verify and provision tier 3's guest image, unless the cache holds one built from the same inputs (T3_IMAGES=DIR)
	$(T3_PY) $(T3_DIR)/t3.py provision --image $(T3_IMAGE) --archive $(T3_ARCHIVE) \
		--url $(T3_IMAGE_URL) --sha256 $(T3_IMAGE_SHA256) --key $(T3_IMAGE_KEY) \
		--images $(T3_IMAGES)

# tier3 and tier3-minimal name the tree's target for t3.py, which builds it
# under the run lock, so a second run cannot rebuild the tree under a running
# one. The recipes hold no $(MAKE), so `make -n` runs nothing.
# CASE selects the existing use-cases variant. Keep its prefix out of the
# shell and leave other targets that take CASE alone.
ifneq ($(and $(filter tier3,$(MAKECMDGOALS)),$(filter command line,$(origin CASE))),)
ifneq ($(filter-out undefined,$(origin VARIANTS) $(origin T3_USE_CASE)),)
$(error make tier3 takes CASE on its own or VARIANTS with optional T3_USE_CASE)
endif
tier3: VARIANTS := use-cases
tier3: export T3_USE_CASE := $(value CASE)
endif
.PHONY: tier3
tier3: tier3-image ## Run the five default KVM variants. Select other variants with VARIANTS="..." or run vtium-config cases by name or prefix with CASE=looks/. JOBS=N sets concurrency and FEATURES="..." selects build features.
	$(T3_RUN) --tree-target install-tree $(VARIANTS)

.PHONY: tier3-minimal
tier3-minimal: tier3-image ## Tier 3 on the minspec machine, 1 vCPU and 512 MB: unifont, a PSF font, the 320x240 and 640x480 displays, vtium with nothing installed, the default font sets at 16, 24 and 40 pixels and the fallback from cullet-mono to terminus, and vtium-config apply as root
	$(T3_RUN) --tree-target install-tree $(or $(VARIANTS),2d-potato-min 2d-potato-min-psf 2d-320x240-psf8 2d-640x480-psf16 2d-640x480-frit 2d-640x480-frit-held default-font-16 default-font-24 default-font-40 cullet-mono-16 cullet-mono-24 cullet-mono-40 cullet-mono-removed-16 builtin-font apply-root)

# vtium's pictures on tier 3: the tree's console built with images, and with
# any other features FEATURES names, then the images variants, which draw
# sixel and kitty pictures and pictures the image helper decodes, and check
# the helper's account before login.
.PHONY: tier3-images
tier3-images: T3_FEATURES = --features '$(sort images $(subst $(comma), ,$(FEATURES)))'
tier3-images: tier3-image ## Tier 3's pictures: the install tree built with images, then the images variants on the minspec machine at 640x480
	$(T3_RUN) --tree-target install-tree $(or $(VARIANTS),images-640x480 images-640x480-nobody)

# The checks of ADR-1400 D4 (tools/tier3/README.md, "The checks the split
# rests on"): the probe in tools/tier3/probes, run in the guest as root
# and as a system account. SEATD_SRC=DIR, an unpacked seatd source tree, adds
# check 3's run with a libseat built with its builtin backend.
.PHONY: tier3-rootchecks
tier3-rootchecks: tier3-image ## Measure ADR-1400 D4's checks in the tier 3 guest, answers in target/tier3/rootchecks/answers.txt (SEATD_SRC=DIR for the builtin backend)
	$(T3_PY) $(T3_DIR)/t3_rootchecks.py $(if $(SEATD_SRC),--seatd-source $(SEATD_SRC))

.PHONY: tier3-run
tier3-run: ## Tier 3 on a tree built already: the last run's, or TREE=DIR (VARIANTS=, JOBS= as for tier3; FEATURES= the TREE was built with)
	$(T3_RUN) $(if $(TREE),--tree $(TREE)) $(VARIANTS)

# A demonstration video of one of vtium-config's use cases (tools/tier3/README.md,
# "Demonstration videos"): the install tree built for the use-cases variant,
# which boots once and plays the case CASE on a real vtium console, captured
# by QMP screendump. MODE=steps keeps a settled frame after each step, each
# shown a second; MODE=live captures RATE frames a second while the case
# plays. The guest's displays are SIZE, 1280x800 by default, or 1920x1080 as
# SIZE=1920x1080. ffmpeg writes OUT/NAME.webm, VP9 at the display's size, and
# the first settled frame as OUT/NAME.png. It takes tier 3's run lock.
.PHONY: demo-video
demo-video: tier3-image ## Play one use case on a real vtium console in tier 3's guest and write it as a WebM video with a poster PNG (CASE=looks/NAME, MODE=steps or live, SIZE=WxH, default 1280x800, OUT=DIR, default target/demo-video, NAME=, RATE= for live)
	@test -n '$(CASE)' || { echo "demo-video: CASE names the use case, such as CASE=looks/make-a-look-and-use-it-on-the-console" >&2; exit 2; }
	$(T3_PY) $(T3_DIR)/t3_demo.py --case '$(CASE)' --mode '$(or $(MODE),steps)' \
		--out '$(or $(OUT),target/demo-video)' $(if $(NAME),--name '$(NAME)') \
		$(if $(RATE),--rate '$(RATE)') $(if $(SIZE),--size '$(SIZE)') --tree-target install-tree

# Tier 3 on the guest without systemd (tools/tier3/README.md, docs/systemd.md):
# Debian 13's generic cloud image, pinned by its build and SHA-256, with its
# packages from snapshot.debian.org at a pinned time and sysvinit as PID 1.
# Debian signs no cloud image; the SHA-256 is of the image whose SHA-512
# matched the build's SHA512SUMS. Its base image is a second one, beside the
# Arch guest's, so the run is beside tier3-minimal's.
T3SV_IMAGE_VER    := 20261015-2632
T3SV_IMAGE        := debian-13-generic-amd64-$(T3SV_IMAGE_VER).qcow2
T3SV_IMAGE_URL    := https://cloud.debian.org/images/cloud/trixie/$(T3SV_IMAGE_VER)
T3SV_IMAGE_SHA256 := 1010eb3215be632548cfb6793b53bd8243064d8820b5106f2becfcd179099b2f
T3SV_SNAPSHOT     := 20261016T000000Z

.PHONY: tier3-image-nosystemd
tier3-image-nosystemd: ## Fetch, verify and provision tier 3's guest without systemd, unless the cache holds it (T3_IMAGES=DIR)
	$(T3_PY) $(T3_DIR)/t3.py provision --guest sysvinit --image $(T3SV_IMAGE) \
		--archive $(T3SV_SNAPSHOT) --url $(T3SV_IMAGE_URL) --sha256 $(T3SV_IMAGE_SHA256) \
		--images $(T3_IMAGES)

.PHONY: tier3-nosystemd
tier3-nosystemd: tier3-image-nosystemd ## Tier 3 on the guest without systemd: vtium under sysvinit, without udev, and its power keys
	T3_VTIUM_REV=$(T3_REV) T3_IMAGE=$(T3SV_IMAGE) T3_IMAGE_SHA256=$(T3SV_IMAGE_SHA256) \
		T3_ARCHIVE=$(T3SV_SNAPSHOT) $(T3_PY) $(T3_DIR)/t3.py run --jobs $(JOBS) \
		--deadline $(T3_DEADLINE) $(T3_FEATURES) --tree-target install-tree $(or $(VARIANTS),sysvinit-640x480 sysvinit-two-vts sysvinit-no-udev sysvinit-reboot sysvinit-restart sysvinit-power-off busybox-power-off)

# AGENTS.md's gate line, one gate per line, in its order; make test-tools
# fails when the two differ (check-gate-line).
define GATE_LINE
cargo fmt --all --check
cargo clippy --workspace --all-features --all-targets -- -D warnings
make test-all-features
make test-default
cargo build --profile minspec
make msrv
make deny
docs/scripts/adr lint --check
docs/scripts/adr cite --check
docs/scripts/issue-refs
docs/scripts/fork-refs
docs/scripts/claims
docs/scripts/notices
docs/scripts/prose --check
docs/scripts/coverage
make strings-check
make unused
make api
make features-check
make man-check
make test-tools
make conformance
make conformance-probes
make conformance-issues
make tier2
make specimens-check
make arm
make arm-memory
endef
export GATE_LINE

# check-gate-line reads the first fenced sh block under "## The gates" in
# AGENTS.md, one gate per line without its `&&` and `\`, and
# fails unless it is GATE_LINE, which reaches awk through the environment.
define check-gate-line
awk 'f && /^```/ { f = 0; done = 1 } f { sub(/^ *(&& )?/, ""); sub(/ \\$$/, ""); got = got $$0 "\n" } /^## The gates$$/ { g = 1 } g && !done && /^```sh$$/ { f = 1 } END { want = ENVIRON["GATE_LINE"] "\n"; if (got == "" || got != want) { printf "make gates runs another gate line than AGENTS.md lists.\nAGENTS.md:\n%sGATE_LINE:\n%s", got, want > "/dev/stderr"; exit 1 } print "make gates runs AGENTS.md'"'"'s gate line" }' AGENTS.md
endef

# gate-line-check runs check-gate-line and builds nothing, so the Docs
# workflow can run it on a change to AGENTS.md alone (tools/ci/pages.tsv),
# and make test-tools runs it too. It then runs tools/gates/ci-parity, which
# fails when GitHub's CI workflow, ci.yml, and GATE_LINE check different
# things: a gate that no job of ci.yml runs, or a check of ci.yml that is no
# gate, unless the script's table of exemptions gives the reason.
.PHONY: gate-line-check
gate-line-check: ## Check that make gates runs the gate line AGENTS.md lists and that ci.yml runs the same checks, building nothing
	@$(check-gate-line)
	@python3 -I -B tools/gates/ci-parity

# make gates runs the gate line's gates through tools/gates/run, up to
# JOBS=N at once: half the machine's cores, and at least 8, unless JOBS is
# set on the command line or in the environment; the file's own JOBS is tier
# 3's. Each gate builds in a directory of its own, VTIUM_GATES_DIR/NAME,
# which is both its cargo target directory and its build directory, and
# writes its output to $(GATES_DIR)/logs/NN-NAME.log; the script's docstring
# describes the run and its report. VTIUM_GATES_DIR is
# $(BUILD_VOLUME)/vtium/CHECKOUT/gates on the build volume, and
# $(GATES_DIR), in the checkout's target/, on a machine without the volume
# or when the caller sets CARGO_TARGET_DIR. A VTIUM_GATES_DIR from the
# command line or the environment wins. The directories stay between runs,
# so each run builds only what changed. After each run, the script removes
# the directories under VTIUM_GATES_DIR that no gate of the run owns, and
# keeps minspec-size; the volume's own timer keeps its size in check. The
# gates that took longest in the last run start first. No gate needs the
# machine to itself. A CARGO_TARGET_DIR or VTIUM_GATES_DIR set by the caller
# must not be shared by worktrees whose sources differ (AGENTS.md, "The
# gates").
#
# After the gates, make gates builds the minspec binary with make minspec,
# in VTIUM_GATES_DIR/minspec-size, and tools/gates/minspec-size prints its size
# against tier 3's budget. make minspec builds the binary that tier 3
# measures, and the gate cargo build --profile minspec builds another one,
# without the minspec link flags. The report is not a gate: a binary over
# the budget prints a warning, and make gates exits as the gates decided.
# make tier3-minimal is the check that fails on that binary. The sub-make
# gets make's command line through MAKEFLAGS, so the build names FEATURES,
# HWACCEL, DISPLAY_BUFFERS, DEFAULT_FONT, and CARGO_TARGET_DIR itself: make gates
# FEATURES=images still measures the minspec binary, in its own directory.
# The report follows each run in which the gates ran, passed or failed. An
# interrupted run and a usage error of tools/gates/run skip it.
#
# A run in which every gate passed on a clean working tree records HEAD's
# tree in $(GATES_RECORD), and make gates-status posts that pass on GitHub
# as the commit status `gates (local)`, which a pull request merges on;
# tools/gates/run and tools/gates/status describe the two. make gates
# passes the record file only when it runs the gate line as this file
# defines it: GATE_LINE comes from this file, and the command line sets no
# variable but those GATES_RECORD_ALLOWS names, which choose where the gates
# build and how many run at once. A run with another gate line, or with
# FEATURES or another variable that the gates' own makes would read, tests
# something else, so it records nothing and make gates says why.
#
# References:
# - ADR-1200 D19: the minspec binary's size budget.
# - ADR-1505, its note of 2026-12-10: the gates' result, posted as a commit
#   status, is what a pull request merges on.
GATES_JOBS = $(if $(filter command line environment,$(origin JOBS)),$(JOBS),$(shell n=$$(nproc 2>/dev/null || echo 8); echo $$(( n / 2 > 8 ? n / 2 : 8 ))))
GATES_DIR  = $(abspath $(or $(CARGO_TARGET_DIR),target))/gates
VTIUM_GATES_DIR ?= $(if $(and $(VTIUM_BUILDS),$(if $(CARGO_TARGET_DIR),,yes)),$(VTIUM_BUILDS)/gates,$(GATES_DIR))
GATES_RECORD = $(GATES_DIR)/passed.tsv
GATES_RECORD_ALLOWS = JOBS CARGO_TARGET_DIR VTIUM_GATES_DIR BUILD_VOLUME RUSTC_WRAPPER
GATES_OVERRIDES = $(strip $(foreach v,$(MAKEOVERRIDES),$(if $(filter $(GATES_RECORD_ALLOWS),$(firstword $(subst =, ,$(v)))),,$(v))))
GATES_RECORD_WHY = $(if $(filter-out file,$(origin GATE_LINE)),GATE_LINE comes from the $(origin GATE_LINE),$(if $(GATES_OVERRIDES),the command line sets $(GATES_OVERRIDES)))
GATES_RECORD_ARG = $(if $(GATES_RECORD_WHY),,--record $(GATES_RECORD))
GATES_RECORD_NOTE = note: $(GATES_RECORD_WHY), so a pass of this run records no tested tree for make gates-status
GATES_SIZE_DIR = $(abspath $(VTIUM_GATES_DIR))/minspec-size
GATES_SIZE_LOG = $(GATES_DIR)/logs/minspec-size.log
# The recipe names make through this variable rather than as $(MAKE): make
# runs a recipe line that names $(MAKE) even under make -n, and make -n gates
# must print the gates' line without running the gates.
GATES_SIZE_BUILD = $(MAKE) --no-print-directory minspec $(call own-dirs,$(GATES_SIZE_DIR)) \
	FEATURES= HWACCEL= DISPLAY_BUFFERS= DEFAULT_FONT=

# The gates' debug builds keep only line tables, the file and line of each
# instruction, in place of full debug information. A panic's backtrace
# still names each file and line, and the test gates' target directories
# take about half the space, and link faster. A CARGO_PROFILE_DEV_DEBUG from
# the caller wins.
gates: export CARGO_PROFILE_DEV_DEBUG ?= line-tables-only

.PHONY: gates
gates: ## Run every local gate and report the results and minspec binary size. JOBS=N sets concurrency (default half the cores, at least 8). VTIUM_GATES_DIR sets the build directory.
	$(sccache-note)
	@$(if $(GATES_RECORD_WHY),echo "$(GATES_RECORD_NOTE)";)python3 -I -B tools/gates/run --jobs $(GATES_JOBS) --dir $(GATES_DIR) --build-root $(abspath $(VTIUM_GATES_DIR)) --keep minspec-size $(GATES_RECORD_ARG); code=$$?; \
	[ $$code -eq 0 ] || [ $$code -eq 1 ] || exit $$code; \
	echo; echo "==> make minspec, for the size of the binary tier 3 measures (log: $(GATES_SIZE_LOG))"; \
	if $(GATES_SIZE_BUILD) >$(GATES_SIZE_LOG) 2>&1 </dev/null; then \
		python3 -I -B tools/gates/minspec-size $(GATES_SIZE_DIR)/$(X86_TARGET)/minspec/vtium; \
	else \
		echo "warning: make minspec failed, so make gates cannot report the minspec binary's size. Its log is $(GATES_SIZE_LOG)."; \
	fi; \
	exit $$code

.PHONY: gates-status
gates-status: ## Post the recorded pass of make gates on COMMIT's tree (default HEAD, pushed to GitHub) as its GitHub commit status `gates (local)`; refuse when no pass of that tree is recorded (needs gh and the network)
	@python3 -I -B tools/gates/status --record $(GATES_RECORD) '$(COMMIT)'

# make ci-local runs the tests in a container with the userland of CI's
# runner, Ubuntu 24.04, so a test that only fails there shows up before a
# push; tools/ci-local/run describes the run. It builds in
# $(BUILD_VOLUME)/vtium/CHECKOUT/ci-local on the build volume, and keeps the
# rest of its cache, and its builds on a machine without the volume, under
# $XDG_CACHE_HOME/vtium/ci-local, never in target/.
BUILDS ?= all-features default

.PHONY: ci-local
ci-local: ## Run the workspace's tests under cargo-nextest and its doctests, with every feature and with the default build, in a container matching CI's Ubuntu 24.04 runner, building in /data/1/cargo/vtium/CHECKOUT/ci-local when that volume exists (needs podman or docker; BUILDS='all-features default', TEST_ARGS='-p CRATE ...')
	@tools/ci-local/run --builds '$(BUILDS)' $(TEST_ARGS)

# The steering session runs this before it moves stage to a commit of
# integration (docs/contributing/steering.md, step 7). It fetches main from
# origin and fails unless COMMIT descends from it, which happens when a stage
# pull request has merged into main and main has not been merged back into
# integration since.
COMMIT ?= HEAD

.PHONY: stage-check
stage-check: ## Fetch main from origin and fail unless COMMIT (default HEAD) descends from it, before stage moves to COMMIT
	@tools/stage/check '$(COMMIT)'
