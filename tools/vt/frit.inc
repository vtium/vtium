# shellcheck shell=bash

# Print each font path in the given font set. Only kbd: needs a search.
# Use the first file of that name in the same order as the font helper: kbd's
# own folder, Debian's console-setup folder and the Red Hat family's folder
# (CONSOLE_FONT_FOLDERS in crates/vtium/src/check/frits.rs). A kbd: source
# with no file is kbd:NAME. font: and builtin: sources name no file the walk can
# check. ACCEPT_FONT_ROOT stands in for / in the kbd: lookup, for the tests.
frit_files() {
	local line value d s found
	while IFS= read -r line || [ -n "$line" ]; do
		[[ $line =~ ^(source|script-source|strike)=(outline|file|bdf|hex|kbd):(.+)$ ]] || continue
		value=${BASH_REMATCH[3]}
		if [ "${BASH_REMATCH[2]}" != kbd ]; then
			printf '%s\n' "$value"
			continue
		fi
		found=
		for d in /usr/share/kbd/consolefonts /usr/share/consolefonts /usr/lib/kbd/consolefonts; do
			d=${ACCEPT_FONT_ROOT:-}$d
			for s in '' .psf .psfu .psf.gz .psfu.gz; do
				[ -n "$found" ] || [ ! -f "$d/$value$s" ] || found=$d/$value$s
			done
		done
		printf '%s\n' "${found:-kbd:$value}"
	done <"$1"
}
