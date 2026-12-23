# Stage the viewer as a separate package. The console supplies the unifont
# layer and vtium-fonts supplies and activates the 9x16 face.
.PHONY: stage
stage:
	@test -n "$(DESTDIR)" && test "$$(realpath -m -- "$(DESTDIR)")" != / || { echo 'Set DESTDIR to a staging directory.' >&2; exit 1; }
	@test -f "$(BIN)" && test -s "$(LICENSE_FILE)" && test -d "$(PX437)" || { echo 'Set BIN, LICENSE_FILE and PX437 as described in README.md.' >&2; exit 1; }
	cd "$(PX437)" && sha256sum -c "$(abspath fonts.sha256)"
	install -Dm755 "$(BIN)" "$(DESTDIR)/usr/bin/vtium-ansi"
	install -Dm644 -t "$(DESTDIR)/etc/vtium/fonts/classic" frits/*.vtfrit
	install -Dm644 -t "$(DESTDIR)/usr/share/fonts/vtium" \
	    "$(PX437)/Px437_IBM_EGA_8x8.ttf" "$(PX437)/Px437_IBM_EGA_8x14.ttf" "$(PX437)/Px437_IBM_VGA_8x16.ttf"
	install -Dm644 -t "$(DESTDIR)/usr/share/vtium/batch.d" vtium-ansi.conf
	install -Dm644 "$(LICENSE_FILE)" "$(DESTDIR)/usr/share/licenses/vtium-ansi/CC-BY-SA-4.0.txt"
	install -Dm644 -t "$(DESTDIR)/usr/share/licenses/vtium-ansi" NOTICES.txt ../../COPYING ../../LICENSE
