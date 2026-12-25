#include "derive_p224.h"
#include <string.h>

/* ---------------- SHA-256 (FIPS 180-4) ---------------- */

typedef struct {
    uint32_t state[8];
    uint64_t bitlen;
    uint8_t data[64];
    uint32_t datalen;
} sha256_ctx;

static const uint32_t K256[64] = {
    0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
    0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
    0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
    0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
    0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
    0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
    0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
    0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2
};

static uint32_t rotr(uint32_t x, uint32_t n) { return (x >> n) | (x << (32 - n)); }

static void sha256_transform(sha256_ctx *ctx, const uint8_t d[64]) {
    uint32_t m[64];
    for (int i = 0; i < 16; i++)
        m[i] = ((uint32_t)d[i*4] << 24) | ((uint32_t)d[i*4+1] << 16) |
               ((uint32_t)d[i*4+2] << 8) | d[i*4+3];
    for (int i = 16; i < 64; i++) {
        uint32_t s0 = rotr(m[i-15], 7) ^ rotr(m[i-15], 18) ^ (m[i-15] >> 3);
        uint32_t s1 = rotr(m[i-2], 17) ^ rotr(m[i-2], 19) ^ (m[i-2] >> 10);
        m[i] = m[i-16] + s0 + m[i-7] + s1;
    }
    uint32_t a=ctx->state[0], b=ctx->state[1], c=ctx->state[2], dd=ctx->state[3];
    uint32_t e=ctx->state[4], f=ctx->state[5], g=ctx->state[6], h=ctx->state[7];
    for (int i = 0; i < 64; i++) {
        uint32_t S1 = rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25);
        uint32_t ch = (e & f) ^ ((~e) & g);
        uint32_t t1 = h + S1 + ch + K256[i] + m[i];
        uint32_t S0 = rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22);
        uint32_t maj = (a & b) ^ (a & c) ^ (b & c);
        uint32_t t2 = S0 + maj;
        h = g; g = f; f = e; e = dd + t1; dd = c; c = b; b = a; a = t1 + t2;
    }
    ctx->state[0]+=a; ctx->state[1]+=b; ctx->state[2]+=c; ctx->state[3]+=dd;
    ctx->state[4]+=e; ctx->state[5]+=f; ctx->state[6]+=g; ctx->state[7]+=h;
}

static void sha256_init(sha256_ctx *ctx) {
    ctx->datalen = 0;
    ctx->bitlen = 0;
    ctx->state[0]=0x6a09e667; ctx->state[1]=0xbb67ae85;
    ctx->state[2]=0x3c6ef372; ctx->state[3]=0xa54ff53a;
    ctx->state[4]=0x510e527f; ctx->state[5]=0x9b05688c;
    ctx->state[6]=0x1f83d9ab; ctx->state[7]=0x5be0cd19;
}

static void sha256_update(sha256_ctx *ctx, const uint8_t *data, size_t len) {
    for (size_t i = 0; i < len; i++) {
        ctx->data[ctx->datalen++] = data[i];
        if (ctx->datalen == 64) {
            sha256_transform(ctx, ctx->data);
            ctx->bitlen += 512;
            ctx->datalen = 0;
        }
    }
}

static void sha256_final(sha256_ctx *ctx, uint8_t hash[32]) {
    uint32_t i = ctx->datalen;
    ctx->data[i++] = 0x80;
    if (i > 56) {
        while (i < 64) ctx->data[i++] = 0x00;
        sha256_transform(ctx, ctx->data);
        i = 0;
    }
    while (i < 56) ctx->data[i++] = 0x00;
    ctx->bitlen += (uint64_t)ctx->datalen * 8;
    for (int j = 0; j < 8; j++)
        ctx->data[56 + j] = (uint8_t)(ctx->bitlen >> (56 - 8 * j));
    sha256_transform(ctx, ctx->data);
    for (int j = 0; j < 8; j++) {
        hash[j*4]   = (uint8_t)(ctx->state[j] >> 24);
        hash[j*4+1] = (uint8_t)(ctx->state[j] >> 16);
        hash[j*4+2] = (uint8_t)(ctx->state[j] >> 8);
        hash[j*4+3] = (uint8_t)(ctx->state[j]);
    }
}

static void x963_kdf(const uint8_t *key, size_t key_len, const char *label,
                     uint8_t *out, size_t out_len) {
    size_t label_len = strlen(label);
    uint32_t counter = 1;
    while (out_len > 0) {
        uint8_t be[4] = {
            (uint8_t)(counter >> 24), (uint8_t)(counter >> 16),
            (uint8_t)(counter >> 8),  (uint8_t)counter
        };
        uint8_t digest[32];
        sha256_ctx ctx;
        sha256_init(&ctx);
        sha256_update(&ctx, key, key_len);
        sha256_update(&ctx, be, 4);
        sha256_update(&ctx, (const uint8_t *)label, label_len);
        sha256_final(&ctx, digest);
        size_t take = out_len > 32 ? 32 : out_len;
        memcpy(out, digest, take);
        out += take;
        out_len -= take;
        counter++;
    }
}

/* ---------------- secp224r1 (7 x uint32_t little-endian limbs) ---------------- */

typedef struct { uint32_t v[7]; } u224;

static const u224 P224_P = {{
    0x00000001, 0x00000000, 0x00000000, 0xffffffff,
    0xffffffff, 0xffffffff, 0xffffffff
}};

static const u224 SECP224_N = {{
    0x5c5c2a3dU, 0x13dd2945U, 0xe0b8f03eU, 0xffff16a2U,
    0xffffffffU, 0xffffffffU, 0xffffffffU
}};

static const u224 SECP224_N_MINUS_1 = {{
    0x5c5c2a3cU, 0x13dd2945U, 0xe0b8f03eU, 0xffff16a2U,
    0xffffffffU, 0xffffffffU, 0xffffffffU
}};

static const u224 SECP224_GX = {{
    0x115c1d21U, 0x343280d6U, 0x56c21122U, 0x4a03c1d3U,
    0x321390b9U, 0x6bb4bf7fU, 0xb70e0cbdU
}};

static const u224 SECP224_GY = {{
    0x85007e34U, 0x44d58199U, 0x5a074764U, 0xcd4375a0U,
    0x4c22dfe6U, 0xb5f723fbU, 0xbd376388U
}};

static int u224_cmp(const u224 *a, const u224 *b) {
    for (int i = 6; i >= 0; i--) {
        if (a->v[i] != b->v[i]) return a->v[i] < b->v[i] ? -1 : 1;
    }
    return 0;
}

static int u224_is_zero(const u224 *a) {
    uint32_t x = 0;
    for (int i = 0; i < 7; i++) x |= a->v[i];
    return x == 0;
}

static uint32_t u224_add_raw(u224 *r, const u224 *a, const u224 *b) {
    uint64_t carry = 0;
    for (int i = 0; i < 7; i++) {
        uint64_t s = (uint64_t)a->v[i] + b->v[i] + carry;
        r->v[i] = (uint32_t)s;
        carry = s >> 32;
    }
    return (uint32_t)carry;
}

static uint32_t u224_sub_raw(u224 *r, const u224 *a, const u224 *b) {
    int64_t borrow = 0;
    for (int i = 0; i < 7; i++) {
        int64_t d = (int64_t)a->v[i] - b->v[i] - borrow;
        if (d < 0) { d += ((int64_t)1 << 32); borrow = 1; }
        else borrow = 0;
        r->v[i] = (uint32_t)d;
    }
    return (uint32_t)borrow;
}

static void mod_add(u224 *r, const u224 *a, const u224 *b, const u224 *m) {
    uint32_t c = u224_add_raw(r, a, b);
    if (c || u224_cmp(r, m) >= 0) u224_sub_raw(r, r, m);
}

static void mod_sub(u224 *r, const u224 *a, const u224 *b, const u224 *m) {
    if (u224_sub_raw(r, a, b)) u224_add_raw(r, r, m);
}

static void mod_mul_bit(u224 *r, const u224 *a, const u224 *b, const u224 *m) {
    u224 acc = {{0}}, add = *a;
    for (int i = 0; i < 7; i++) {
        uint32_t w = b->v[i];
        for (int bit = 0; bit < 32; bit++) {
            if (w & 1U) mod_add(&acc, &acc, &add, m);
            mod_add(&add, &add, &add, m);
            w >>= 1;
        }
    }
    *r = acc;
}

static void fp_add(u224 *r, const u224 *a, const u224 *b) { mod_add(r, a, b, &P224_P); }
static void fp_sub(u224 *r, const u224 *a, const u224 *b) { mod_sub(r, a, b, &P224_P); }
static void fp_mul(u224 *r, const u224 *a, const u224 *b) { mod_mul_bit(r, a, b, &P224_P); }
static void fp_sqr(u224 *r, const u224 *a) { fp_mul(r, a, a); }

/* Fermat inverse: a^(p-2) mod p */
static void fp_inv(u224 *r, const u224 *a) {
    u224 exp = P224_P;
    u224 two = {{2}};
    u224_sub_raw(&exp, &exp, &two);
    u224 res = {{1}}, base = *a;
    for (int i = 0; i < 7; i++) {
        uint32_t w = exp.v[i];
        for (int bit = 0; bit < 32; bit++) {
            if (w & 1U) fp_mul(&res, &res, &base);
            fp_sqr(&base, &base);
            w >>= 1;
        }
    }
    *r = res;
}

static void u224_from_be28(u224 *r, const uint8_t be[28]) {
    for (int i = 0; i < 7; i++) {
        int off = (6 - i) * 4;
        r->v[i] = ((uint32_t)be[off] << 24) | ((uint32_t)be[off+1] << 16) |
                  ((uint32_t)be[off+2] << 8) | be[off+3];
    }
}

static void u224_to_be28(uint8_t be[28], const u224 *a) {
    for (int i = 0; i < 7; i++) {
        int off = (6 - i) * 4;
        be[off]   = (uint8_t)(a->v[i] >> 24);
        be[off+1] = (uint8_t)(a->v[i] >> 16);
        be[off+2] = (uint8_t)(a->v[i] >> 8);
        be[off+3] = (uint8_t)(a->v[i]);
    }
}

/* Reduce arbitrary big-endian byte string mod m using shift-add. */
static void be_mod(u224 *r, const uint8_t *be, size_t len, const u224 *m) {
    u224 acc = {{0}};
    for (size_t i = 0; i < len; i++) {
        uint8_t byte = be[i];
        for (int bit = 7; bit >= 0; bit--) {
            mod_add(&acc, &acc, &acc, m);
            if ((byte >> bit) & 1U) {
                u224 one = {{1}};
                mod_add(&acc, &acc, &one, m);
            }
        }
    }
    *r = acc;
}

/* Jacobian point */
typedef struct {
    u224 x, y, z;
    int inf;
} jac_pt;

static void jac_double(jac_pt *r, const jac_pt *p) {
    if (p->inf || u224_is_zero(&p->y)) {
        r->inf = 1;
        return;
    }
    u224 s, m, t, y2, z2, tmp;
    /* m = 3*(x - z^2)*(x + z^2) since a = -3 */
    fp_sqr(&z2, &p->z);
    fp_sub(&t, &p->x, &z2);
    fp_add(&tmp, &p->x, &z2);
    fp_mul(&m, &t, &tmp);
    fp_add(&t, &m, &m);
    fp_add(&m, &m, &t);

    /* s = 4*x*y^2 */
    fp_sqr(&y2, &p->y);
    fp_mul(&s, &p->x, &y2);
    fp_add(&s, &s, &s);
    fp_add(&s, &s, &s);

    /* x' = m^2 - 2*s */
    fp_sqr(&r->x, &m);
    fp_sub(&r->x, &r->x, &s);
    fp_sub(&r->x, &r->x, &s);

    /* y' = m*(s - x') - 8*y^4 */
    fp_sub(&t, &s, &r->x);
    fp_mul(&t, &m, &t);
    fp_sqr(&y2, &y2);
    fp_add(&y2, &y2, &y2);
    fp_add(&y2, &y2, &y2);
    fp_add(&y2, &y2, &y2);
    fp_sub(&r->y, &t, &y2);

    /* z' = 2*y*z */
    fp_mul(&r->z, &p->y, &p->z);
    fp_add(&r->z, &r->z, &r->z);
    r->inf = 0;
}

static void jac_add(jac_pt *r, const jac_pt *p, const jac_pt *q) {
    if (p->inf) { *r = *q; return; }
    if (q->inf) { *r = *p; return; }
    u224 z1z1, z2z2, u1, u2, s1, s2, h, rr, hh, hhh, v;
    fp_sqr(&z1z1, &p->z);
    fp_sqr(&z2z2, &q->z);
    fp_mul(&u1, &p->x, &z2z2);
    fp_mul(&u2, &q->x, &z1z1);
    fp_mul(&s1, &p->y, &q->z);
    fp_mul(&s1, &s1, &z2z2);
    fp_mul(&s2, &q->y, &p->z);
    fp_mul(&s2, &s2, &z1z1);
    if (u224_cmp(&u1, &u2) == 0) {
        if (u224_cmp(&s1, &s2) == 0) jac_double(r, p);
        else r->inf = 1;
        return;
    }
    fp_sub(&h, &u2, &u1);
    fp_sub(&rr, &s2, &s1);
    fp_sqr(&hh, &h);
    fp_mul(&hhh, &h, &hh);
    fp_mul(&v, &u1, &hh);

    fp_sqr(&r->x, &rr);
    fp_sub(&r->x, &r->x, &hhh);
    fp_sub(&r->x, &r->x, &v);
    fp_sub(&r->x, &r->x, &v);

    u224 t;
    fp_sub(&t, &v, &r->x);
    fp_mul(&t, &rr, &t);
    fp_mul(&s1, &s1, &hhh);
    fp_sub(&r->y, &t, &s1);

    fp_mul(&r->z, &p->z, &q->z);
    fp_mul(&r->z, &r->z, &h);
    r->inf = 0;
}

static void jac_mul_g(jac_pt *r, const u224 *k) {
    jac_pt g = { SECP224_GX, SECP224_GY, {{1}}, 0 };
    jac_pt acc;
    acc.inf = 1;
    for (int i = 6; i >= 0; i--) {
        uint32_t w = k->v[i];
        for (int bit = 31; bit >= 0; bit--) {
            jac_pt tmp;
            jac_double(&tmp, &acc);
            acc = tmp;
            if ((w >> bit) & 1U) {
                jac_add(&tmp, &acc, &g);
                acc = tmp;
            }
        }
    }
    *r = acc;
}

void findmy_ratchet_seed(uint8_t seed[32]) {
    uint8_t next[32];
    x963_kdf(seed, 32, "update", next, 32);
    memcpy(seed, next, 32);
}

int findmy_derive_from_seed(const uint8_t master_key[28],
                            const uint8_t seed[32],
                            uint8_t out_x[28]) {
    uint8_t at[72];
    x963_kdf(seed, 32, "diversify", at, 72);

    u224 u, v, d, p, one = {{1}};
    be_mod(&u, at, 36, &SECP224_N_MINUS_1);
    u224_add_raw(&u, &u, &one);
    be_mod(&v, at + 36, 36, &SECP224_N_MINUS_1);
    u224_add_raw(&v, &v, &one);
    u224_from_be28(&d, master_key);

    mod_mul_bit(&p, &u, &d, &SECP224_N);
    mod_add(&p, &p, &v, &SECP224_N);
    if (u224_is_zero(&p)) return -1;

    jac_pt pt;
    jac_mul_g(&pt, &p);
    if (pt.inf) return -1;

    u224 zinv, zinv2, x;
    fp_inv(&zinv, &pt.z);
    fp_sqr(&zinv2, &zinv);
    fp_mul(&x, &pt.x, &zinv2);
    u224_to_be28(out_x, &x);
    memset(at, 0, sizeof(at));
    return 0;
}

int findmy_derive_key(const uint8_t master_key[28],
                      const uint8_t skn[32],
                      uint32_t index,
                      uint8_t out_x[28]) {
    uint8_t seed[32];
    memcpy(seed, skn, 32);
    for (uint32_t i = 0; i < index; i++) {
        findmy_ratchet_seed(seed);
    }
    int rc = findmy_derive_from_seed(master_key, seed, out_x);
    memset(seed, 0, sizeof(seed));
    return rc;
}
