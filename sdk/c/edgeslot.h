/*
 * edgeslot.h - single-header C client for Edgeslot plugins (protocol 3).
 *
 * In exactly one .c file:   #define _GNU_SOURCE   (before any #include)
 *                           #define EDGESLOT_IMPLEMENTATION
 *                           #include "edgeslot.h"
 * Linux only; needs GCC/Clang __atomic builtins. No allocation after
 * es_init. See docs/PROTOCOL.md for the wire format.
 *
 *   es_client c;
 *   if (es_init(&c) != 0) ...             // handshake, receives devices
 *   es_topic t;
 *   es_subscribe(&c, "sensor/raw", &t);   // or es_publish(...)
 *   unsigned char buf[64];
 *   int n = es_recv(&t, buf, sizeof buf, -1);   // wait forever
 *   int fd = es_device_fd(&c, ES_SERIAL, "/dev/ttyS1");
 *   int sock = es_connect(&c, "broker:1883");
 *
 * Functions return 0 / a non-negative value on success and -1 on error
 * with errno set (EACCES: not in the manifest, ENOENT: unknown topic,
 * ECONNREFUSED: peer unreachable, EPROTO: protocol error).
 */
#ifndef EDGESLOT_H
#define EDGESLOT_H

#include <stddef.h>
#include <stdint.h>

#define ES_PROTOCOL_VERSION 3
#define ES_MAX_DEVICES 16
#define ES_NAME_MAX 128

enum es_device_kind { ES_SERIAL = 0, ES_I2C = 1, ES_GPIO = 2 };

typedef struct {
    int kind;
    int backend; /* 0 kernel, 1 in-memory fake */
    char name[ES_NAME_MAX];
    int fd;      /* -1 once taken */
} es_device;

typedef struct {
    int sock;
    char name[ES_NAME_MAX];
    int ndevices;
    es_device devices[ES_MAX_DEVICES];
} es_client;

typedef struct {
    uint32_t record_size, capacity;
    size_t ring_len, signal_len;
    unsigned char *ring;
    unsigned char *signal;
    uint64_t next; /* subscriber: next sequence number */
    uint64_t lost; /* subscriber: records overwritten before read */
} es_topic;

int es_init(es_client *c);
/* Takes ownership of a device fd declared in the manifest (once). */
int es_device_fd(es_client *c, int kind, const char *name);
int es_publish(es_client *c, const char *topic, es_topic *t);
int es_subscribe(es_client *c, const char *topic, es_topic *t);
/* Publishes len <= record_size bytes; returns 0. */
int es_send(es_topic *t, const void *data, size_t len);
/* Copies the next record (truncated to cap) and returns its length;
 * waits up to timeout_ms (-1 = forever); returns -1 with errno EAGAIN on
 * timeout. */
int es_recv(es_topic *t, void *buf, size_t cap, int timeout_ms);
/* TCP connection to a peer listed under needs.connect; returns the fd. */
int es_connect(es_client *c, const char *addr);
void es_close(es_topic *t);

#ifdef EDGESLOT_IMPLEMENTATION

#include <errno.h>
#include <limits.h>
#include <linux/futex.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

#define ES__MAX_FRAME 4096
#define ES__HEADER 128
#define ES__OFF_WRITE_SEQ 64

enum { ES__HELLO = 1, ES__WELCOME = 2, ES__OPEN = 3, ES__GRANTED = 4,
       ES__ERROR = 5, ES__DEVICE = 6, ES__CONNECT = 7, ES__CONNECTED = 8 };

typedef struct { const unsigned char *p; size_t n; int bad; } es__dec;

static uint32_t es__le(const unsigned char *p, int bytes) {
    uint32_t v = 0;
    for (int i = bytes - 1; i >= 0; i--) v = (v << 8) | p[i];
    return v;
}
static const unsigned char *es__take(es__dec *d, size_t n) {
    if (d->bad || d->n < n) { d->bad = 1; return NULL; }
    const unsigned char *p = d->p; d->p += n; d->n -= n; return p;
}
static uint32_t es__u(es__dec *d, int bytes) {
    const unsigned char *p = es__take(d, (size_t)bytes);
    return p ? es__le(p, bytes) : 0;
}
static uint64_t es__u64(es__dec *d) {
    uint64_t lo = es__u(d, 4); return lo | ((uint64_t)es__u(d, 4) << 32);
}
static void es__str(es__dec *d, char *out, size_t cap) {
    size_t n = es__u(d, 2);
    const unsigned char *p = es__take(d, n);
    if (!p) { if (cap) out[0] = 0; return; }
    if (n >= cap) n = cap - 1;
    memcpy(out, p, n); out[n] = 0;
}

/* Encodes tag + payload behind a length prefix and sends it. */
static int es__send(int sock, unsigned char *frame, size_t len) {
    uint32_t rest = (uint32_t)(len - 4);
    for (int i = 0; i < 4; i++) frame[i] = (unsigned char)(rest >> (8 * i));
    ssize_t r;
    do r = send(sock, frame, len, MSG_NOSIGNAL); while (r < 0 && errno == EINTR);
    return r == (ssize_t)len ? 0 : -1;
}
static size_t es__put_str(unsigned char *f, size_t at, const char *s) {
    size_t n = strlen(s);
    if (n > ES__MAX_FRAME - at - 2) n = ES__MAX_FRAME - at - 2;
    f[at] = (unsigned char)n; f[at + 1] = (unsigned char)(n >> 8);
    memcpy(f + at + 2, s, n);
    return at + 2 + n;
}

/* Receives one message; returns its tag and fills fds (up to 4). */
static int es__recv(int sock, unsigned char *buf, es__dec *d, int *fds, int *nfds) {
    char ctl[CMSG_SPACE(4 * sizeof(int))];
    struct iovec iov = { buf, ES__MAX_FRAME };
    struct msghdr m;
    memset(&m, 0, sizeof m);
    m.msg_iov = &iov; m.msg_iovlen = 1;
    m.msg_control = ctl; m.msg_controllen = sizeof ctl;
    ssize_t n;
    do n = recvmsg(sock, &m, MSG_CMSG_CLOEXEC); while (n < 0 && errno == EINTR);
    if (n <= 0) { if (n == 0) errno = EPIPE; return -1; }
    *nfds = 0;
    for (struct cmsghdr *c = CMSG_FIRSTHDR(&m); c; c = CMSG_NXTHDR(&m, c)) {
        if (c->cmsg_level == SOL_SOCKET && c->cmsg_type == SCM_RIGHTS) {
            int k = (int)((c->cmsg_len - CMSG_LEN(0)) / sizeof(int));
            for (int i = 0; i < k && *nfds < 4; i++)
                memcpy(&fds[(*nfds)++], CMSG_DATA(c) + i * sizeof(int), sizeof(int));
        }
    }
    d->p = buf; d->n = (size_t)n; d->bad = 0;
    if (es__u(d, 4) != (uint32_t)n - 4) { errno = EPROTO; return -1; }
    return (int)es__u(d, 1);
}

static int es__error(es__dec *d) {
    uint32_t code = es__u(d, 2);
    errno = code == 3 ? EACCES : code == 4 ? ENOENT : code == 6 ? ECONNREFUSED : EPROTO;
    return -1;
}

int es_init(es_client *c) {
    memset(c, 0, sizeof *c);
    const char *fd = getenv("EDGESLOT_CONTROL_FD");
    if (!fd) { errno = ENOTCONN; return -1; }
    c->sock = atoi(fd);
    unsigned char f[ES__MAX_FRAME];
    f[4] = ES__HELLO;
    for (int i = 0; i < 4; i++) f[5 + i] = (unsigned char)(ES_PROTOCOL_VERSION >> (8 * i));
    if (es__send(c->sock, f, 9) != 0) return -1;
    es__dec d; int fds[4], nfds;
    int tag = es__recv(c->sock, f, &d, fds, &nfds);
    if (tag < 0) return -1;
    if (tag == ES__ERROR) return es__error(&d);
    if (tag != ES__WELCOME) { errno = EPROTO; return -1; }
    es__u(&d, 4);
    es__str(&d, c->name, sizeof c->name);
    int ndev = (int)es__u(&d, 2);
    for (int i = 0; i < ndev; i++) {
        tag = es__recv(c->sock, f, &d, fds, &nfds);
        if (tag < 0) return -1;
        if (tag != ES__DEVICE || nfds != 1) { errno = EPROTO; return -1; }
        if (c->ndevices == ES_MAX_DEVICES) { close(fds[0]); continue; }
        es_device *dv = &c->devices[c->ndevices++];
        dv->kind = (int)es__u(&d, 1);
        dv->backend = (int)es__u(&d, 1);
        es__str(&d, dv->name, sizeof dv->name);
        dv->fd = fds[0];
    }
    return 0;
}

int es_device_fd(es_client *c, int kind, const char *name) {
    for (int i = 0; i < c->ndevices; i++) {
        es_device *d = &c->devices[i];
        if (d->kind == kind && strcmp(d->name, name) == 0) {
            if (d->fd < 0) { errno = EBUSY; return -1; }
            int fd = d->fd; d->fd = -1; return fd;
        }
    }
    errno = EACCES;
    return -1;
}

static int es__open(es_client *c, int kind, const char *topic, es_topic *t) {
    unsigned char f[ES__MAX_FRAME];
    f[4] = ES__OPEN; f[5] = (unsigned char)kind;
    if (es__send(c->sock, f, es__put_str(f, 6, topic)) != 0) return -1;
    es__dec d; int fds[4], nfds;
    int tag = es__recv(c->sock, f, &d, fds, &nfds);
    if (tag < 0) return -1;
    if (tag == ES__ERROR) return es__error(&d);
    if (tag != ES__GRANTED || nfds != 2) { errno = EPROTO; return -1; }
    char name[ES_NAME_MAX];
    es__u(&d, 1); es__str(&d, name, sizeof name);
    memset(t, 0, sizeof *t);
    t->record_size = es__u(&d, 4);
    t->capacity = es__u(&d, 4);
    t->ring_len = (size_t)es__u64(&d);
    t->signal_len = (size_t)es__u64(&d);
    size_t stride = (16 + t->record_size + 63) / 64 * 64;
    if (d.bad || !t->record_size || !t->capacity || t->signal_len < 64 ||
        t->ring_len < ES__HEADER + t->capacity * stride) {
        close(fds[0]); close(fds[1]); errno = EPROTO; return -1;
    }
    int prot = kind == 0 ? PROT_READ | PROT_WRITE : PROT_READ;
    void *ring = mmap(NULL, t->ring_len, prot, MAP_SHARED, fds[0], 0);
    void *sig = mmap(NULL, t->signal_len, PROT_READ | PROT_WRITE, MAP_SHARED, fds[1], 0);
    close(fds[0]); close(fds[1]);
    if (ring == MAP_FAILED || sig == MAP_FAILED) {
        if (ring != MAP_FAILED) munmap(ring, t->ring_len);
        if (sig != MAP_FAILED) munmap(sig, t->signal_len);
        return -1;
    }
    t->ring = ring; t->signal = sig;
    t->next = __atomic_load_n((uint64_t *)(t->ring + ES__OFF_WRITE_SEQ), __ATOMIC_ACQUIRE);
    return 0;
}

int es_publish(es_client *c, const char *topic, es_topic *t) { return es__open(c, 0, topic, t); }
int es_subscribe(es_client *c, const char *topic, es_topic *t) { return es__open(c, 1, topic, t); }

static unsigned char *es__slot(es_topic *t, uint64_t seq) {
    size_t stride = (16 + t->record_size + 63) / 64 * 64;
    return t->ring + ES__HEADER + (size_t)(seq % t->capacity) * stride;
}
#define ES__WSEQ(t) ((uint64_t *)((t)->ring + ES__OFF_WRITE_SEQ))
#define ES__NOTIFY(t) ((uint32_t *)((t)->signal))
#define ES__WAITERS(t) ((uint32_t *)((t)->signal + 4))

int es_send(es_topic *t, const void *data, size_t len) {
    if (len > t->record_size) { errno = EMSGSIZE; return -1; }
    uint64_t seq = __atomic_load_n(ES__WSEQ(t), __ATOMIC_RELAXED);
    unsigned char *s = es__slot(t, seq);
    __atomic_store_n((uint64_t *)s, 2 * seq + 1, __ATOMIC_RELAXED);
    __atomic_thread_fence(__ATOMIC_RELEASE);
    uint32_t l = (uint32_t)len;
    memcpy(s + 8, &l, 4);
    memcpy(s + 16, data, len);
    __atomic_store_n((uint64_t *)s, 2 * seq + 2, __ATOMIC_RELEASE);
    __atomic_store_n(ES__WSEQ(t), seq + 1, __ATOMIC_SEQ_CST);
    __atomic_fetch_add(ES__NOTIFY(t), 1, __ATOMIC_SEQ_CST);
    if (__atomic_load_n(ES__WAITERS(t), __ATOMIC_SEQ_CST) > 0)
        syscall(SYS_futex, ES__NOTIFY(t), FUTEX_WAKE, INT_MAX, NULL, NULL, 0);
    return 0;
}

static int es__try(es_topic *t, void *buf, size_t cap) {
    for (;;) {
        uint64_t w = __atomic_load_n(ES__WSEQ(t), __ATOMIC_ACQUIRE);
        if (t->next >= w) return -1;
        if (w - t->next > t->capacity) {
            t->lost += w - t->capacity - t->next;
            t->next = w - t->capacity;
        }
        unsigned char *s = es__slot(t, t->next);
        uint64_t expect = 2 * t->next + 2;
        if (__atomic_load_n((uint64_t *)s, __ATOMIC_ACQUIRE) != expect) {
            t->lost++; t->next++; continue;
        }
        uint32_t len;
        memcpy(&len, s + 8, 4);
        if (len > t->record_size) len = t->record_size;
        memcpy(buf, s + 16, len < cap ? len : cap);
        __atomic_thread_fence(__ATOMIC_ACQUIRE);
        if (__atomic_load_n((uint64_t *)s, __ATOMIC_RELAXED) != expect) {
            t->lost++; t->next++; continue;
        }
        t->next++;
        return (int)len;
    }
}

int es_recv(es_topic *t, void *buf, size_t cap, int timeout_ms) {
    struct timespec end;
    clock_gettime(CLOCK_MONOTONIC, &end);
    if (timeout_ms >= 0) {
        end.tv_sec += timeout_ms / 1000;
        end.tv_nsec += (long)(timeout_ms % 1000) * 1000000L;
        if (end.tv_nsec >= 1000000000L) { end.tv_sec++; end.tv_nsec -= 1000000000L; }
    }
    for (;;) {
        uint32_t seen = __atomic_load_n(ES__NOTIFY(t), __ATOMIC_SEQ_CST);
        int n = es__try(t, buf, cap);
        if (n >= 0) return n;
        /* At most 1 s asleep, then look again: the waiter count lives in
         * memory every subscriber can write, and one that miscounts must
         * not leave this one asleep for good. */
        struct timespec left = { 1, 0 };
        if (timeout_ms >= 0) {
            struct timespec now;
            clock_gettime(CLOCK_MONOTONIC, &now);
            left.tv_sec = end.tv_sec - now.tv_sec;
            left.tv_nsec = end.tv_nsec - now.tv_nsec;
            if (left.tv_nsec < 0) { left.tv_sec--; left.tv_nsec += 1000000000L; }
            if (left.tv_sec < 0) { errno = EAGAIN; return -1; }
            if (left.tv_sec >= 1) { left.tv_sec = 1; left.tv_nsec = 0; }
        }
        __atomic_fetch_add(ES__WAITERS(t), 1, __ATOMIC_SEQ_CST);
        if (__atomic_load_n(ES__WSEQ(t), __ATOMIC_SEQ_CST) <= t->next)
            syscall(SYS_futex, ES__NOTIFY(t), FUTEX_WAIT, seen, &left, NULL, 0);
        __atomic_fetch_sub(ES__WAITERS(t), 1, __ATOMIC_SEQ_CST);
    }
}

int es_connect(es_client *c, const char *addr) {
    unsigned char f[ES__MAX_FRAME];
    f[4] = ES__CONNECT;
    if (es__send(c->sock, f, es__put_str(f, 5, addr)) != 0) return -1;
    es__dec d; int fds[4], nfds;
    int tag = es__recv(c->sock, f, &d, fds, &nfds);
    if (tag < 0) return -1;
    if (tag == ES__ERROR) return es__error(&d);
    if (tag != ES__CONNECTED || nfds != 1) { errno = EPROTO; return -1; }
    return fds[0];
}

void es_close(es_topic *t) {
    if (t->ring) munmap(t->ring, t->ring_len);
    if (t->signal) munmap(t->signal, t->signal_len);
    t->ring = t->signal = NULL;
}

#endif /* EDGESLOT_IMPLEMENTATION */
#endif /* EDGESLOT_H */
