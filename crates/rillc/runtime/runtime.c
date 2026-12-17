#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct { int tag; int64_t data; const unsigned char *bytes; size_t length; } RillValue;
typedef struct {
    RillValue (*add)(RillValue, RillValue);
    RillValue (*sub)(RillValue, RillValue);
    RillValue (*mul)(RillValue, RillValue);
    RillValue (*div)(RillValue, RillValue);
    RillValue (*rem)(RillValue, RillValue);
    int (*equals)(RillValue, RillValue);
    int (*compare)(RillValue, RillValue);
    RillValue (*print)(RillValue);
} RillType;
enum { RILL_UNIT, RILL_I64, RILL_BOOL, RILL_STR, RILL_RECORD };
static RillValue rill_unit(void) { return (RillValue){ RILL_UNIT, 0, NULL, 0 }; }
static RillValue rill_int(int64_t n) { return (RillValue){ RILL_I64, n, NULL, 0 }; }
static RillValue rill_bool(int b) { return (RillValue){ RILL_BOOL, b != 0, NULL, 0 }; }
static RillValue rill_str(const unsigned char *bytes, size_t length) { return (RillValue){ RILL_STR, 0, bytes, length }; }
static void rill_fail(const char *message) { fprintf(stderr, "rill: %s\n", message); exit(1); }
typedef struct RillAllocation {
    struct RillAllocation *next;
    RillValue fields[];
} RillAllocation;
static RillAllocation *rill_allocations = NULL;
static void rill_cleanup(void) {
    while (rill_allocations) {
        RillAllocation *next = rill_allocations->next;
        free(rill_allocations);
        rill_allocations = next;
    }
}
static RillValue rill_record_new(size_t count) {
    if (count > (SIZE_MAX - sizeof(RillAllocation)) / sizeof(RillValue)) rill_fail("record too large");
    RillAllocation *allocation = malloc(sizeof(RillAllocation) + count * sizeof(RillValue));
    if (!allocation) rill_fail("out of memory");
    allocation->next = rill_allocations;
    rill_allocations = allocation;
    return (RillValue){ RILL_RECORD, 0, (const unsigned char *)allocation, count };
}
static void rill_record_set(RillValue record, size_t index, RillValue value) {
    ((RillAllocation *)record.bytes)->fields[index] = value;
}
static RillValue rill_record_get(RillValue record, size_t index) {
    return ((const RillAllocation *)record.bytes)->fields[index];
}
static RillValue rill_record_copy(RillValue record) {
    RillValue copy = rill_record_new(record.length);
    memcpy(((RillAllocation *)copy.bytes)->fields, ((const RillAllocation *)record.bytes)->fields,
           record.length * sizeof(RillValue));
    return copy;
}
static RillValue rill_print(RillValue v) {
    if (v.tag == RILL_I64) printf("%" PRId64 "\n", v.data);
    else if (v.tag == RILL_BOOL) puts(v.data ? "true" : "false");
    else if (v.tag == RILL_STR) { fwrite(v.bytes, 1, v.length, stdout); putchar('\n'); }
    else puts("()");
    return rill_unit();
}
static int rill_equals(RillValue a, RillValue b) { return a.data == b.data; }
static int rill_compare(RillValue a, RillValue b) { return (a.data > b.data) - (a.data < b.data); }
static int rill_str_compare(RillValue a, RillValue b) {
    size_t length = a.length < b.length ? a.length : b.length;
    int result = memcmp(a.bytes, b.bytes, length);
    return result ? (result > 0) - (result < 0) : (a.length > b.length) - (a.length < b.length);
}
static int rill_str_equals(RillValue a, RillValue b) { return rill_str_compare(a, b) == 0; }
static RillValue rill_add(RillValue a, RillValue b) {
    int64_t out; if (__builtin_add_overflow(a.data, b.data, &out)) rill_fail("integer overflow"); return rill_int(out);
}
static RillValue rill_sub(RillValue a, RillValue b) {
    int64_t out; if (__builtin_sub_overflow(a.data, b.data, &out)) rill_fail("integer overflow"); return rill_int(out);
}
static RillValue rill_mul(RillValue a, RillValue b) {
    int64_t out; if (__builtin_mul_overflow(a.data, b.data, &out)) rill_fail("integer overflow"); return rill_int(out);
}
static RillValue rill_div(RillValue a, RillValue b) {
    if (b.data == 0) rill_fail("division by zero");
    if (a.data == INT64_MIN && b.data == -1) rill_fail("integer overflow");
    return rill_int(a.data / b.data);
}
static RillValue rill_rem(RillValue a, RillValue b) {
    if (b.data == 0) rill_fail("division by zero");
    if (a.data == INT64_MIN && b.data == -1) rill_fail("integer overflow");
    return rill_int(a.data % b.data);
}
static RillValue rill_neg(RillValue a) {
    if (a.data == INT64_MIN) rill_fail("integer overflow"); return rill_int(-a.data);
}
static const RillType rill_type_i64 = { rill_add, rill_sub, rill_mul, rill_div, rill_rem, rill_equals, rill_compare, rill_print };
static const RillType rill_type_bool = { NULL, NULL, NULL, NULL, NULL, rill_equals, rill_compare, rill_print };
static const RillType rill_type_unit = { NULL, NULL, NULL, NULL, NULL, rill_equals, rill_compare, rill_print };
static const RillType rill_type_str = { NULL, NULL, NULL, NULL, NULL, rill_str_equals, rill_str_compare, rill_print };
