KINDLE_HOST ?= root@192.168.0.242
KINDLE_PORT ?= 2222
ZIG ?= zig

.PHONY: all clean test deploy install-upstart

all: haystack_beacon

haystack_beacon: src/haystack_beacon.c src/derive_p224.c src/derive_p224.h
	$(ZIG) cc -target arm-linux-musleabihf -static -Wall -Wextra -O2 \
		src/haystack_beacon.c src/derive_p224.c -o haystack_beacon

test: tests/test_derive.c src/derive_p224.c src/derive_p224.h
	cc -O2 -Wall -Wextra tests/test_derive.c src/derive_p224.c -o test_derive
	@echo "Built ./test_derive <master_key_hex> <skn_hex> <index>"

deploy: haystack_beacon
	scp -P $(KINDLE_PORT) haystack_beacon $(KINDLE_HOST):/mnt/us/haystack_beacon
	scp -r -P $(KINDLE_PORT) extensions/kindle_findmy $(KINDLE_HOST):/mnt/us/extensions/

install-upstart:
	scp -P $(KINDLE_PORT) upstart/findmykindle.conf $(KINDLE_HOST):/tmp/findmykindle.conf
	ssh -p $(KINDLE_PORT) $(KINDLE_HOST) \
		"mntroot rw && cp /tmp/findmykindle.conf /etc/upstart/findmykindle.conf && chmod 644 /etc/upstart/findmykindle.conf && mntroot ro && rm -f /tmp/findmykindle.conf"

clean:
	rm -f haystack_beacon test_derive
