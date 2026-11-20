/*
 * Servo study: what APE lacks for SpiderMonkey and its kin, forced into every
 * compile (-include). Each entry is a gap of APE, noted for the report; the
 * real fix belongs into the tree's APE (sys/src/ape), not here.
 */
#ifndef PLAN9COMPAT_H
#define PLAN9COMPAT_H
#if defined(__plan9__) && !defined(__ASSEMBLER__)	/* also in .S files (CFLAGS) */
#include <stddef.h>
#include <stdint.h>	/* glibc's unistd.h brings intptr_t (POSIX); APE's does not */
#include <stdlib.h>

/* memalign (obsolete, but mozalloc and memory/build name it): APE has posix_memalign */
static inline void *
memalign(size_t align, size_t n)
{
	void *p;

	return posix_memalign(&p, align, n) == 0 ? p : NULL;
}
#endif
#endif
