#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include "../src/derive_p224.h"

static void hex2bin(const char *hex, uint8_t *out, size_t n) {
    for (size_t i = 0; i < n; i++) {
        unsigned v = 0;
        sscanf(hex + i * 2, "%2x", &v);
        out[i] = (uint8_t)v;
    }
}

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "Usage: %s <master_key_hex_56> <skn_hex_64> <index>\n", argv[0]);
        return 2;
    }
    uint8_t mk[28], skn[32], x[28];
    hex2bin(argv[1], mk, 28);
    hex2bin(argv[2], skn, 32);
    uint32_t idx = (uint32_t)strtoul(argv[3], NULL, 10);
    if (findmy_derive_key(mk, skn, idx, x) != 0) return 1;
    for (int i = 0; i < 28; i++) printf("%02x", x[i]);
    printf("\n");
    return 0;
}
