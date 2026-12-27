#ifndef DERIVE_P224_H
#define DERIVE_P224_H

#include <stdint.h>

/*
 * Derive the 28-byte Apple Find My (secp224r1) primary public key X-coordinate
 * for the given 900-second rotation index, starting from master_key and skn.
 * Returns 0 on success, -1 on error.
 */
int findmy_derive_key(const uint8_t master_key[28],
                      const uint8_t skn[32],
                      uint32_t index,
                      uint8_t out_x[28]);

/* Ratchet a 32-byte seed forward by one step via ANSI X9.63 KDF ("update"). */
void findmy_ratchet_seed(uint8_t seed[32]);

/* Derive the 28-byte public key X-coordinate directly from an already-ratcheted seed. */
int findmy_derive_from_seed(const uint8_t master_key[28],
                            const uint8_t seed[32],
                            uint8_t out_x[28]);

#endif
