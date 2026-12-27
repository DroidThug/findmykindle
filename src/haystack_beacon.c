#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include "derive_p224.h"

static volatile sig_atomic_t running = 1;
static void on_sig(int s) { (void)s; running = 0; }

static int read_battery_pct(void) {
    DIR *dir = opendir("/sys/class/power_supply");
    if (!dir) return -1;
    struct dirent *ent;
    int pct = -1;
    while ((ent = readdir(dir)) != NULL) {
        if (ent->d_name[0] == '.') continue;
        char path[256], buf[32];
        snprintf(path, sizeof(path), "/sys/class/power_supply/%s/type", ent->d_name);
        FILE *ft = fopen(path, "r");
        if (!ft) continue;
        int is_bat = (fgets(buf, sizeof(buf), ft) && strncmp(buf, "Battery", 7) == 0);
        fclose(ft);
        if (!is_bat) continue;

        snprintf(path, sizeof(path), "/sys/class/power_supply/%s/capacity", ent->d_name);
        FILE *fc = fopen(path, "r");
        if (!fc) continue;
        if (fgets(buf, sizeof(buf), fc)) pct = atoi(buf);
        fclose(fc);
        if (pct >= 0) break;
    }
    closedir(dir);
    return pct;
}

static uint8_t battery_status_byte(int pct) {
    if (pct < 0) return 0x00;
    if (pct >= 60) return 0x00; // Full
    if (pct >= 30) return 0x40; // Medium
    if (pct >= 10) return 0x80; // Low
    return 0xC0;                // Critical
}

static int hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static int b64_val(char c) {
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return c - 'a' + 26;
    if (c >= '0' && c <= '9') return c - '0' + 52;
    if (c == '+' || c == '-') return 62;
    if (c == '/' || c == '_') return 63;
    return -1;
}

static int decode_key(const char *in, uint8_t out[28]) {
    char clean[128];
    size_t n = 0;
    for (size_t i = 0; in[i] && n + 1 < sizeof(clean); i++) {
        char c = in[i];
        if (c == ' ' || c == '\t' || c == '\r' || c == '\n' || c == ':') continue;
        clean[n++] = c;
    }
    clean[n] = '\0';

    if (n == 56) {
        for (size_t i = 0; i < 28; i++) {
            int hi = hex_val(clean[i * 2]);
            int lo = hex_val(clean[i * 2 + 1]);
            if (hi < 0 || lo < 0) return -1;
            out[i] = (uint8_t)((hi << 4) | lo);
        }
        return 0;
    }

    // Base64 (28 bytes -> 38 chars unpadded or 40 chars with '=')
    if (n >= 38 && n <= 40) {
        uint32_t acc = 0;
        int bits = 0;
        size_t idx = 0;
        for (size_t i = 0; i < n; i++) {
            if (clean[i] == '=') break;
            int v = b64_val(clean[i]);
            if (v < 0) return -1;
            acc = (acc << 6) | (uint32_t)v;
            bits += 6;
            if (bits >= 8) {
                bits -= 8;
                if (idx >= 28) return -1;
                out[idx++] = (uint8_t)((acc >> bits) & 0xFF);
            }
        }
        return (idx == 28) ? 0 : -1;
    }
    return -1;
}

static int read_key_file(const char *path, uint8_t out[28]) {
    FILE *f = fopen(path, "r");
    if (!f) return -1;
    char buf[128] = {0};
    size_t r = fread(buf, 1, sizeof(buf) - 1, f);
    fclose(f);
    if (r == 0) return -1;
    return decode_key(buf, out);
}

struct key_slot {
    time_t ts;
    uint8_t key[28];
};

static size_t read_rolling_file(const char *path, struct key_slot **out_slots) {
    FILE *f = fopen(path, "r");
    if (!f) return 0;
    size_t cap = 256, count = 0;
    struct key_slot *slots = malloc(cap * sizeof(*slots));
    if (!slots) { fclose(f); return 0; }
    char line[160];
    while (fgets(line, sizeof(line), f)) {
        long long ts_val = 0;
        char kstr[128] = {0};
        if (sscanf(line, "%lld %127s", &ts_val, kstr) != 2) continue;
        uint8_t decoded[28];
        if (decode_key(kstr, decoded) < 0) continue;
        if (count == cap) {
            cap *= 2;
            struct key_slot *tmp = realloc(slots, cap * sizeof(*slots));
            if (!tmp) break;
            slots = tmp;
        }
        slots[count].ts = (time_t)ts_val;
        memcpy(slots[count].key, decoded, 28);
        count++;
    }
    fclose(f);
    *out_slots = slots;
    return count;
}

static int decode_hex_exact(const char *hex, uint8_t *out, size_t n) {
    for (size_t i = 0; i < n; i++) {
        int hi = hex_val(hex[i * 2]);
        int lo = hex_val(hex[i * 2 + 1]);
        if (hi < 0 || lo < 0) return -1;
        out[i] = (uint8_t)((hi << 4) | lo);
    }
    return 0;
}

static int read_seed_file(const char *path, time_t *paired_at,
                          uint8_t master_key[28], uint8_t skn[32]) {
    FILE *f = fopen(path, "r");
    if (!f) return -1;
    long long ts_val = 0;
    char mk_hex[80] = {0}, skn_hex[80] = {0};
    int ok = (fscanf(f, "%lld %79s %79s", &ts_val, mk_hex, skn_hex) == 3);
    fclose(f);
    if (!ok || strlen(mk_hex) != 56 || strlen(skn_hex) != 64) return -1;
    if (decode_hex_exact(mk_hex, master_key, 28) < 0) return -1;
    if (decode_hex_exact(skn_hex, skn, 32) < 0) return -1;
    *paired_at = (time_t)ts_val;
    return 0;
}

static size_t pick_slot(const struct key_slot *slots, size_t count, time_t now) {
    size_t idx = 0;
    for (size_t i = 0; i < count; i++) {
        if (slots[i].ts <= now) idx = i;
        else break;
    }
    return idx;
}

static int send_hci(int fd, const uint8_t *cmd, size_t len, const char *label) {
    if (write(fd, cmd, len) != (ssize_t)len) {
        fprintf(stderr, "[%s] write failed: %s\n", label, strerror(errno));
        return -1;
    }
    uint16_t expected = (uint16_t)cmd[1] | ((uint16_t)cmd[2] << 8);
    for (int attempt = 0; attempt < 5; attempt++) {
        struct pollfd pfd = { .fd = fd, .events = POLLIN, .revents = 0 };
        int pr = poll(&pfd, 1, 2000);
        if (pr == 0) {
            fprintf(stderr, "[%s] timeout waiting for HCI event\n", label);
            return -1;
        }
        if (pr < 0) {
            if (errno == EINTR && running) continue;
            fprintf(stderr, "[%s] poll failed: %s\n", label, strerror(errno));
            return -1;
        }
        uint8_t buf[64];
        ssize_t r = read(fd, buf, sizeof(buf));
        if (r < 0) {
            fprintf(stderr, "[%s] read failed: %s\n", label, strerror(errno));
            return -1;
        }
        printf("[%s] rx (%zd):", label, r);
        for (ssize_t i = 0; i < r; i++) printf(" %02X", buf[i]);
        printf("\n");
        if (r >= 7 && buf[0] == 0x04 && buf[1] == 0x0E) {
            uint16_t op = (uint16_t)buf[4] | ((uint16_t)buf[5] << 8);
            if (op == expected) {
                printf("  -> status: 0x%02X (%s)\n", buf[6], buf[6] == 0 ? "OK" : "ERR");
                return buf[6] == 0 ? 0 : -1;
            }
        }
    }
    return -1;
}

static int program_key_and_enable(int fd, const uint8_t key[28], long units, uint8_t status_byte, int disable_first) {
    if (disable_first) {
        const uint8_t cmd_off[] = { 0x01, 0x0A, 0x20, 0x01, 0x00 };
        send_hci(fd, cmd_off, sizeof(cmd_off), "ADV_ENABLE_OFF");
    }

    uint8_t mac_msb = (uint8_t)(key[0] | 0xC0);
    const uint8_t cmd_addr[] = {
        0x01, 0x05, 0x20, 0x06,
        key[5], key[4], key[3], key[2], key[1], mac_msb
    };
    if (send_hci(fd, cmd_addr, sizeof(cmd_addr), "SET_RAND_ADDR") < 0) return -1;

    if (!disable_first) {
        const uint8_t cmd_params[] = {
            0x01, 0x06, 0x20, 0x0F,
            (uint8_t)(units & 0xFF), (uint8_t)((units >> 8) & 0xFF),
            (uint8_t)(units & 0xFF), (uint8_t)((units >> 8) & 0xFF),
            0x03, 0x01, 0x00, 0, 0, 0, 0, 0, 0, 0x07, 0x00
        };
        if (send_hci(fd, cmd_params, sizeof(cmd_params), "SET_ADV_PARAMS") < 0) return -1;
    }

    uint8_t cmd_data[36] = {
        0x01, 0x08, 0x20, 0x20,
        0x1F, 0x1E, 0xFF, 0x4C, 0x00, 0x12, 0x19, status_byte
    };
    memcpy(&cmd_data[12], &key[6], 22);
    cmd_data[34] = (uint8_t)((key[0] >> 6) & 0x03);
    cmd_data[35] = 0x00;
    if (send_hci(fd, cmd_data, sizeof(cmd_data), "SET_ADV_DATA") < 0) return -1;

    const uint8_t cmd_on[] = { 0x01, 0x0A, 0x20, 0x01, 0x01 };
    if (send_hci(fd, cmd_on, sizeof(cmd_on), "ADV_ENABLE_ON") < 0) return -1;
    return 0;
}

int main(int argc, char **argv) {
    const char *key_arg = NULL;
    const char *rolling_path = NULL;
    const char *seed_path = NULL;
    long seconds = 0;
    long interval_ms = 100;

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "--seconds") == 0 && i + 1 < argc) {
            seconds = strtol(argv[++i], NULL, 10);
        } else if (strcmp(argv[i], "--interval-ms") == 0 && i + 1 < argc) {
            interval_ms = strtol(argv[++i], NULL, 10);
        } else if (strcmp(argv[i], "--key") == 0 && i + 1 < argc) {
            key_arg = argv[++i];
        } else if (strcmp(argv[i], "--rolling") == 0 && i + 1 < argc) {
            rolling_path = argv[++i];
        } else if (strcmp(argv[i], "--seed") == 0 && i + 1 < argc) {
            seed_path = argv[++i];
        } else if (argv[i][0] != '-' && !key_arg) {
            key_arg = argv[i];
        } else {
            fprintf(stderr, "Usage: %s [hex_or_b64_key] [--seed PATH] [--rolling PATH] [--seconds N] [--interval-ms N]\n", argv[0]);
            return 2;
        }
    }

    int use_p224 = 0;
    time_t paired_at = 0;
    uint8_t master_key[28], cur_seed[32];
    uint32_t p224_idx = 0;
    struct key_slot *slots = NULL;
    size_t slot_count = 0;
    uint8_t static_key[28];

    if (seed_path) {
        if (read_seed_file(seed_path, &paired_at, master_key, cur_seed) < 0) {
            fprintf(stderr, "Failed to load seed file %s\n", seed_path);
            return 2;
        }
        use_p224 = 1;
    } else if (rolling_path) {
        slot_count = read_rolling_file(rolling_path, &slots);
        if (slot_count == 0) {
            fprintf(stderr, "Failed to load rolling keys from %s\n", rolling_path);
            return 2;
        }
    } else if (key_arg) {
        if (decode_key(key_arg, static_key) < 0) {
            fprintf(stderr, "Invalid 28-byte key (expect 56 hex chars or base64)\n");
            return 2;
        }
    } else if (read_seed_file("/mnt/us/findmy_seed.txt", &paired_at, master_key, cur_seed) == 0) {
        use_p224 = 1;
    } else {
        slot_count = read_rolling_file("/mnt/us/haystack_rolling.keys", &slots);
        if (slot_count == 0 && read_key_file("/mnt/us/haystack.key", static_key) < 0) {
            fprintf(stderr, "Failed to read findmy_seed.txt, haystack_rolling.keys, or haystack.key\n");
            return 2;
        }
    }

    long units = (interval_ms * 16 + 5) / 10;
    if (units < 0x0020) units = 0x0020;
    if (units > 0x4000) units = 0x4000;

    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_handler = on_sig;
    sigaction(SIGINT, &sa, NULL);
    sigaction(SIGTERM, &sa, NULL);

    int fd = open("/dev/stpbt", O_RDWR | O_NOCTTY);
    if (fd < 0) {
        perror("open /dev/stpbt");
        free(slots);
        return 1;
    }

    const uint8_t cmd_reset[] = { 0x01, 0x03, 0x0C, 0x00 };
    if (send_hci(fd, cmd_reset, sizeof(cmd_reset), "RESET") < 0) {
        close(fd);
        free(slots);
        return 1;
    }

    size_t active_idx = 0;
    uint8_t active_key[28];
    if (use_p224) {
        time_t now = time(NULL);
        uint32_t raw_idx = (now > paired_at) ? (uint32_t)((now - paired_at) / 900) : 0;
        if (raw_idx > 50000U) {
            fprintf(stderr, "Clock jump too large (idx=%lu > 50000); refusing to ratchet\n",
                    (unsigned long)raw_idx);
            close(fd);
            return 1;
        }
        p224_idx = raw_idx;
        for (uint32_t k = 0; k < p224_idx; k++) findmy_ratchet_seed(cur_seed);
        if (findmy_derive_from_seed(master_key, cur_seed, active_key) < 0) {
            fprintf(stderr, "P-224 key derivation failed\n");
            close(fd);
            return 1;
        }
    } else if (slot_count > 0) {
        active_idx = pick_slot(slots, slot_count, time(NULL));
        memcpy(active_key, slots[active_idx].key, 28);
    } else {
        memcpy(active_key, static_key, 28);
    }

    int batt_pct = read_battery_pct();
    uint8_t status_byte = battery_status_byte(batt_pct);
    if (program_key_and_enable(fd, active_key, units, status_byte, 0) < 0) {
        close(fd);
        free(slots);
        return 1;
    }

    uint8_t mac_msb = (uint8_t)(active_key[0] | 0xC0);
    printf("Broadcasting %s MAC %02X:%02X:%02X:%02X:%02X:%02X (idx %lu, interval %ld ms, duration %lds, batt %d%% -> 0x%02X)...\n",
           use_p224 ? "FindMy on-device P-224" : (slot_count ? "FindMy rolling" : "OpenHaystack static"),
           mac_msb, active_key[1], active_key[2], active_key[3], active_key[4], active_key[5],
           (unsigned long)(use_p224 ? p224_idx : active_idx), interval_ms, seconds, batt_pct, status_byte);
    fflush(stdout);

    for (long i = 0; running && (seconds == 0 || i < seconds); i++) {
        sleep(1);
        if (!running) break;
        if (i > 0 && (i % 15) == 0) {
            int new_pct = read_battery_pct();
            uint8_t new_status = battery_status_byte(new_pct);
            int rotated = 0;
            if (use_p224) {
                time_t now = time(NULL);
                uint32_t target = (now > paired_at) ? (uint32_t)((now - paired_at) / 900) : 0;
                if (target > p224_idx && (target - p224_idx) <= 50000U) {
                    while (p224_idx < target) {
                        findmy_ratchet_seed(cur_seed);
                        p224_idx++;
                    }
                    if (findmy_derive_from_seed(master_key, cur_seed, active_key) == 0) {
                        rotated = 1;
                    }
                }
            } else if (slot_count) {
                size_t new_idx = pick_slot(slots, slot_count, time(NULL));
                if (new_idx != active_idx) {
                    active_idx = new_idx;
                    memcpy(active_key, slots[active_idx].key, 28);
                    rotated = 1;
                }
            }
            if (rotated) {
                status_byte = new_status;
                if (program_key_and_enable(fd, active_key, units, status_byte, 1) == 0) {
                    uint8_t m = (uint8_t)(active_key[0] | 0xC0);
                    printf("Rotated to idx %lu MAC %02X:%02X:%02X:%02X:%02X:%02X (batt %d%% -> 0x%02X)\n",
                           (unsigned long)(use_p224 ? p224_idx : active_idx),
                           m, active_key[1], active_key[2], active_key[3], active_key[4], active_key[5],
                           new_pct, status_byte);
                    fflush(stdout);
                }
            } else if (new_status != status_byte) {
                status_byte = new_status;
                uint8_t cmd_data[36] = {
                    0x01, 0x08, 0x20, 0x20,
                    0x1F, 0x1E, 0xFF, 0x4C, 0x00, 0x12, 0x19, status_byte
                };
                memcpy(&cmd_data[12], &active_key[6], 22);
                cmd_data[34] = (uint8_t)((active_key[0] >> 6) & 0x03);
                cmd_data[35] = 0x00;
                send_hci(fd, cmd_data, sizeof(cmd_data), "UPDATE_ADV_DATA");
            }
        }
    }

    const uint8_t cmd_off[] = { 0x01, 0x0A, 0x20, 0x01, 0x00 };
    send_hci(fd, cmd_off, sizeof(cmd_off), "ADV_ENABLE_OFF");
    close(fd);
    free(slots);
    return 0;
}
