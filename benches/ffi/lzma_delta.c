/* FFI anchor for the confidence audit: liblzma's delta filter, from the
 * vendored external/xz submodule.
 *
 * The measured code is the vendored source, included verbatim:
 *   - delta/delta_decoder.c::decode_buffer
 *   - delta/delta_encoder.c::copy_and_encode
 * Only liblzma's filter-chain lifecycle glue (which those files reference
 * from common.c and which the chain would drive) is stubbed here. The loops
 * themselves are driven directly, after the same init the chain performs
 * (delta_common.c's lzma_delta_coder_init: distance set, pos and history
 * zeroed).
 */

#include "delta_decoder.c"
#include "delta_encoder.c"
#include "delta_private.h"

/* Chain glue that the vendored init functions reference; not on the
 * measured path (never called). Kept as loud aborts rather than silent
 * no-ops. */
void *lzma_alloc(size_t size, const lzma_allocator *allocator) {
	(void)size; (void)allocator;
	abort();
}
void lzma_free(void *ptr, const lzma_allocator *allocator) {
	(void)ptr; (void)allocator;
	abort();
}
uint64_t lzma_delta_coder_memusage(const void *options) {
	(void)options;
	abort();
}
lzma_ret lzma_next_filter_update(lzma_next_coder *next,
		const lzma_allocator *allocator,
		const lzma_filter *reversed_filters) {
	(void)next; (void)allocator; (void)reversed_filters;
	abort();
}
lzma_ret lzma_delta_coder_init(lzma_next_coder *next,
		const lzma_allocator *allocator,
		const lzma_filter_info *filters) {
	(void)next; (void)allocator; (void)filters;
	abort();
}

/* Decode run: `buffer[i] += coder->history[...]` in place (vendored loop). */
void lzma_delta_decode_buf(size_t distance, uint8_t *buffer, size_t size) {
	lzma_delta_coder coder;
	coder.distance = distance;
	coder.pos = 0;
	memzero(coder.history, LZMA_DELTA_DIST_MAX);
	decode_buffer(&coder, buffer, size);
}

/* Encode run, in -> out (vendored loop; its real streaming path for the
 * last filter in a chain). */
void lzma_delta_encode_buf(size_t distance, const uint8_t *restrict in,
		uint8_t *restrict out, size_t size) {
	lzma_delta_coder coder;
	coder.distance = distance;
	coder.pos = 0;
	memzero(coder.history, LZMA_DELTA_DIST_MAX);
	copy_and_encode(&coder, in, out, size);
}
