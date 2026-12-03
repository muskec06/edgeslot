/* Example C plugin. `counter pub <topic> <interval-us>` publishes u64
 * 0, 1, 2, ... forever; `counter sub <topic> <n>` reads n records and
 * prints a summary line. Build: cc -O2 -I sdk/c -o counter examples/c/counter.c */
#define _GNU_SOURCE
#define EDGESLOT_IMPLEMENTATION
#include "edgeslot.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "usage: counter pub <topic> <interval-us> | sub <topic> <n>\n");
        return 2;
    }
    setvbuf(stdout, NULL, _IOLBF, 0);
    es_client c;
    if (es_init(&c) != 0) { perror("es_init"); return 1; }
    es_topic t;
    if (strcmp(argv[1], "pub") == 0) {
        if (es_publish(&c, argv[2], &t) != 0) { perror("es_publish"); return 1; }
        printf("ready c pub %s\n", c.name);
        unsigned interval = (unsigned)atoi(argv[3]);
        for (uint64_t i = 0;; i++) {
            es_send(&t, &i, sizeof i);
            usleep(interval);
        }
    }
    if (es_subscribe(&c, argv[2], &t) != 0) { perror("es_subscribe"); return 1; }
    printf("ready c sub %s\n", c.name);
    long n = atol(argv[3]);
    uint64_t first = 0, prev = 0, v = 0, gaps = 0;
    for (long i = 0; i < n; i++) {
        if (es_recv(&t, &v, sizeof v, -1) < 0) { perror("es_recv"); return 1; }
        if (i == 0) first = v;
        else if (v != prev + 1) gaps++;
        prev = v;
    }
    printf("summary c n=%ld first=%" PRIu64 " last=%" PRIu64 " gaps=%" PRIu64 " lost=%" PRIu64 "\n",
           n, first, prev, gaps, t.lost);
    for (;;) pause();
}
