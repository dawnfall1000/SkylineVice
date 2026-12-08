// Oracle shim: Kyty assertion macros abort the harness with the failed condition.
#ifndef KYTY_COMMON_ASSERT_H_
#define KYTY_COMMON_ASSERT_H_
#include <cstdio>
#include <cstdlib>
#include "common/logging/log.h"
#define EXIT(...) (std::fprintf(stderr, __VA_ARGS__), std::abort())
#define EXIT_IF(x) ((x) ? (std::fprintf(stderr, "EXIT_IF %s at %s:%d\n", #x, __FILE__, __LINE__), std::abort()) : (void)0)
#define EXIT_NOT_IMPLEMENTED(x) EXIT_IF(x)
#endif
