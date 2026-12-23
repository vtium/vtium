# Active resources and the trust rule

Installing a font makes it available to applications. Activating the font lets vtium use it on the console, including at the login prompt. The file must also pass an [ownership check](#the-trust-rule). A user who can change a font in their home folder cannot change the system copy that vtium reads.

## Resources

A resource is a file vtium uses to render the screen. There are five kinds.

| Kind | What it is | Where it usually lives | How to use it |
|---|---|---|---|
| font | a bitmap or outline font file used by a font set | `/usr/share/fonts`, `/usr/local/share/fonts`, vtium's own `/usr/share/vtium/fonts`, and kbd's console-font folders | [Active fonts](../fonts.md#active-fonts) |
| color scheme | a palette file, `NAME.palette`, which sets the 16 ANSI colors and the default colors | `/usr/share/vtium/palettes` and `/etc/vtium/palettes` | [Color schemes](../palettes.md) |
| color map | a `.cube` file, a color table that a vtlook's `cube` filter reads | `/etc/vtium/looks` | [Color tables from .cube files](../looks.md#color-tables-from-cube-files) |
| shader | a `.vtshader` file for the spatial filters, such as scanlines | `/usr/share/vtium/shaders` and `/etc/vtium/shaders` | [Spatial filters](../looks.md#spatial-filters) |
| pointer theme | vtium's own pointer pictures, or a desktop cursor theme's folder | `/usr/share/vtium/pointers.svg`, `/usr/share/icons` and `/usr/local/share/icons` | the `pointer-theme` key in [Configuration keys](../config.md#keyboard-and-mouse) |

A vtlook's spatial filters draw only from active shaders, so a shader of your own in `/etc/vtium/shaders` draws once you activate it.

vtium.conf, the frits and the vtlooks are not resources. They are settings, and vtium reads them under the check that [Security](security.md#a-configuration-only-root-can-change) describes for vtium.conf.

## The list of active resources

The system combines `/etc/vtium/batch.conf` with lists from two directories.

- Packages install their lists in `/usr/share/vtium/batch.d`. For example, `vtium-fonts.conf` adds the fonts supplied by `vtium-fonts`. Removing the package removes its list.
- Administrators can add lists in `/etc/vtium/batch.d`. A local file with the same name as a package list replaces it. An empty replacement disables the package list.

Each line contains one absolute path. Lines beginning with `#` are comments. In `batch.conf` only, prefix a path with `-` to disable it even if another list includes it. For a pointer theme, list the directory, such as `/usr/share/icons/Adwaita`. That activates the files inside it.

vtium ignores a list that fails the ownership check. It treats inactive resources as missing.

- Font family searches consider only active files. If a character is missing, vtium tries the remaining fonts in the set, then its built-in font. The built-in font is always available.
- If a look's color scheme is missing, vtium tries the global scheme and finally `legacy`.
- If an effect needs a missing color map, vtium uses **No filter**.
- If a pointer theme is missing, vtium uses its built-in pointer images.

## What a fresh install activates

The package installs no `batch.conf`. While the file does not exist, vtium uses the list of a fresh install:

- the built-in font;
- the font files that vtium installs in `/usr/share/vtium/fonts`: Terminus in nine sizes from 12 to 32 pixels, regular and bold, GNU Unifont, and Cullet Mono's regular and bold faces;
- the console font that `FONT=` names in `/etc/vconsole.conf`, found in kbd's console-font folders;
- every color scheme in `/usr/share/vtium/palettes`;
- every shader in `/usr/share/vtium/shaders`;
- vtium's pointer pictures, `/usr/share/vtium/pointers.svg`.

So the default font sets, `cullet-mono` and `terminus`, the color schemes vtium installs, and the preset vtlooks that use its shaders, such as `crt`, work with no setup. The list holds no color map and no other font, though the packages' lists can add fonts to it. `vtium check-config` notes that the file is missing.

vtium also uses the list of a fresh install when `batch.conf` fails the owner check that vtium.conf passes, holds more than 64 KiB, or cannot be read. A list that someone other than root could have written says nothing about what root chose. `vtium check-config` names the file and says why vtium ignores it.

Once `batch.conf` exists, vtium uses the paths it lists, and the lists in the two folders add to them. vtium-config writes the file the first time you save or install a change to what is active. It starts from the list of a fresh install and applies your change, so the default fonts stay active. A file you write by hand replaces that list, so list the fonts, color schemes and pointer file that vtium installs too. vtium-config never copies a package's list into `batch.conf`. To deactivate a path that a list names, it writes a `-` line for that path. [Active fonts](../fonts.md#active-fonts) shows the commands.

## After an upgrade

An upgrade can install new resources, such as a shader and the preset vtlooks that use it. While `batch.conf` does not exist, vtium uses them at once, because the list of a fresh install reads the package's folders. Once `batch.conf` exists, it lists only what was active when it was written. So after each upgrade the package runs `vtium-config activate-shipped` as root, which adds to `batch.conf` each file the new version ships and the one before did not.

A resource you deactivated stays inactive: it was shipped before, so the upgrade does not count it as new. A path that `batch.conf` turns off with a `-` line stays off too. The new lines go at the end of the file, under a comment that names the version. The earlier file is kept as `/etc/vtium/batch.conf.bak`, so you can undo the change:

```
# cp /etc/vtium/batch.conf.bak /etc/vtium/batch.conf
```

To tell what is new, vtium-config keeps the list of the files the package shipped in `/var/lib/vtium/shipped.conf`. On a machine upgraded from 0.1.0-alpha.13 or earlier, which has no such list, the files 0.1.0-alpha.13 shipped count as known, and the shaders that came later are added.

## The trust rule

Listing a file is not enough. vtium also opens each resource under the trust rule, which asks four things:

- Root owns the file and every folder above it.
- Neither the group nor other users can write the file or any of those folders.
- Neither the file nor any folder on its path is a symbolic link.
- The filesystem that holds the file is mounted at boot and stays mounted while the system runs.

The last check fails a network filesystem, such as NFS or SMB, and a FUSE filesystem, which a program serves. It also fails an automounted filesystem and a removable disk. vtium counts a disk as removable when the kernel marks it so, or when it sits on a USB bus. A disk that holds the root filesystem is the exception, as on a machine that boots from a USB stick. Its other filesystems, such as `/home` on the same stick, pass too.

A desktop cursor theme holds symbolic links, such as Adwaita's `xterm`, which points to `text`. Inside a theme's folder, vtium follows a link that stays inside that folder, and refuses a link that leaves it.

vtium checks the file it actually opened, so nobody can swap the file between the check and the read. A file that fails any check counts as a file that does not exist, just like a file the list leaves out. vtium logs the file and the check it failed, and `vtium check-config` reports both. When you run vtium by hand as your own user, as the tests do, vtium accepts your files as well as root's.

## Why vtium has the rule

The same font can appear at the login prompt and in several users' sessions. If vtium loaded it directly from your home folder, another program running as you could replace it for everyone. A file on a removable drive or a network share could disappear between logins.

The ownership check limits who can change a resource. Activation lets the administrator select which trusted resources vtium may load. The [font helper](security.md#root-for-the-console-fewer-rights-for-the-helpers) parses only those fonts, inside a sandbox.

## When a change takes effect

vtium reads the active lists at startup, on reload, and when a session ends before the next login. When you save on a vtium console, the editor asks running VTs to reload. Over SSH or in a desktop terminal, the changes wait for the next login on each VT. If you edit the files by hand, run `vtium reload --vt N` as root for each affected VT.

When the list changes, the font helpers pick up the new list and vtium renders glyphs again. vtium rereads color schemes on demand, reapplies effects, and reloads affected pointer themes. A reload keeps sessions running. Some settings in `vtium.conf` wait for the next login or restart. See [When settings take effect](../configure.md#the-file).

## Activating a resource

In `vtium config tui`, press Space to activate or deactivate the selected resource in your draft. Save the draft with Ctrl+S to apply the change to the system.

- **Fonts** lets you activate a family or an individual style. Press `A` to activate installed, trusted fonts that the configuration needs. This skips files explicitly disabled with a `-` line.
- **Effects** manages color maps and shaders.
- **Looks** manages color schemes and pointer themes. Creating or copying a color scheme also activates it.

If the font is in your home folder, vtium-config offers to install it for everyone. Review the destination before you agree. When you save, vtium-config uses sudo to create a root-owned copy under `/usr/local/share/fonts` and activates that copy. See [Choose a font](../fonts.md#choosing-a-font-with-vtium-config).

Hiding a font with `h` only changes your lists in vtium-config. It leaves the font active and any font sets that use it intact. Unlike activation, this preference goes straight to `vtium-config.conf`.

On the command line, use `vtium config active` to inspect the list and `vtium config activate` or `vtium config deactivate` to edit your draft. You can also edit `batch.conf` as root. Run `vtium check-config` to find paths that vtium cannot use.

See [Change vtium's configuration](../change-the-configuration.md), [Choosing what vtium may use](../install.md#choosing-what-vtium-may-use), and [the trust rule issue](https://github.com/vtium/vtium/issues/438).
